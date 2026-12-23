// sv.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Verilog and SystemVerilog declarations and package analysis prerequisites.
//! Module instances bind at elaboration and do not introduce analysis edges.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::thread;

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use anyhow::ensure;
use sv_parser::Define;
use sv_parser::DefineText;
use sv_parser::Defines;
use sv_parser::Iter;
use sv_parser::RefNode;
use sv_parser::RefNodes;
use sv_parser::SyntaxTree;

use super::File;
use super::Language;

struct Name
{
	text: String,
	offset: usize,
	line: u32,
}

#[derive(Default)]
struct Declarations
{
	modules: Vec<Name>,
	parameters: BTreeSet<String>,
	packages: Vec<Name>,
	imports: Vec<Name>,
	scopes: Vec<Name>,
}

/// A matching module gives Some, even if it has no parameters. Only hardware
/// needs the names: unlike xelab, synthesis can silently ignore an override.
pub(super) fn dependencies(
	files: &[File],
	edges: &mut [BTreeMap<usize, String>],
	library: &str,
	top: &str,
	synthesis: bool,
) -> Result<Option<BTreeSet<String>>>
{
	if files.iter().all(|file| file.language == Language::Vhdl) {
		return Ok(None);
	}

	let mut declarations = scan_all(files, synthesis.then_some(top))?;
	let mut modules = BTreeMap::new();
	let mut packages = BTreeMap::new();
	for (i, units) in declarations.iter().enumerate() {
		for name in &units.modules {
			let key = (files[i].library.as_str(), name.text.as_str());
			if let Some(previous) = modules.insert(key, i) {
				anyhow::bail!(
					"duplicate module {}.{}: {} and {}",
					key.0,
					key.1,
					files[previous].label,
					files[i].label
				);
			}
		}
		// Package references don't name a logical library. Never let the
		// order of -L arguments decide between two selected definitions.
		for name in &units.packages {
			if let Some((previous, _)) = packages.insert(name.text.as_str(), (i, name.offset)) {
				anyhow::bail!(
					"duplicate package {}: {} and {}",
					name.text,
					files[previous].label,
					files[i].label
				);
			}
		}
	}

	for (i, units) in declarations.iter().enumerate() {
		let label = &files[i].label;
		for name in &units.imports {
			ensure!(
				packages.contains_key(name.text.as_str()) || name.text == "std",
				"{label}:{}: missing package {}",
				name.line,
				name.text
			);
		}
		for name in units.imports.iter().chain(&units.scopes) {
			// An expression such as P::bias may parse as a class scope.
			// Only selected packages constrain compilation in this case.
			let Some(&(file, offset)) = packages.get(name.text.as_str()) else {
				continue;
			};
			if file == i {
				ensure!(
					offset < name.offset,
					"{label}:{}: package {} must be declared before use in this file",
					name.line,
					name.text
				);
			} else {
				edges[i].insert(file, format!("{label}:{}: requires package {}", name.line, name.text));
			}
		}
	}
	let provider = modules.get(&(library, top)).copied();
	Ok(provider.map(|i| std::mem::take(&mut declarations[i].parameters)))
}

/// sv-parser tries the process working directory before its include list.
/// During single-threaded CLI planning use an empty directory, as xvlog will,
/// and restore the caller's directory before any other work (even on error).
fn scan_all(files: &[File], synthesis_top: Option<&str>) -> Result<Vec<Declarations>>
{
	let empty = tempfile::tempdir()
		.context("creating an empty directory for Verilog include resolution; check TMPDIR or TEMP")?;
	let original = env::current_dir()?;
	env::set_current_dir(empty.path())?;
	// The recursive parser needs more stack than the default on Windows.
	let parsed = thread::scope(|scope| {
		thread::Builder::new()
			.stack_size(32 * 1024 * 1024)
			.spawn_scoped(scope, || {
				files
					.iter()
					.map(|file| {
						if file.language == Language::Vhdl {
							Ok(Declarations::default())
						} else {
							scan(file, synthesis_top).with_context(|| {
								format!("parsing {} (use order = \"explicit\" to bypass inference)", file.label)
							})
						}
					})
					.collect::<Result<Vec<_>>>()
			})?
			.join()
			.map_err(|_| anyhow!("Verilog parser failed"))?
	});
	env::set_current_dir(original).context("restoring caller's directory")?;
	parsed
}

fn scan(file: &File, synthesis_top: Option<&str>) -> Result<Declarations>
{
	let mut defines = Defines::new();
	if synthesis_top.is_some() {
		// Vivado supplies this for synthesis, not simulation. Do not pass
		// an extra -verilog_define back to the tool.
		defines.insert("SYNTHESIS".to_owned(), None);
	}
	for option in &file.defines {
		let (key, value) = match option.split_once('=') {
			Some((key, value)) => (
				key,
				Some(Define::new(
					key.to_owned(),
					Vec::new(),
					Some(DefineText::new(value.to_owned(), None)),
				)),
			),
			None => (option.as_str(), None),
		};
		defines.insert(key.to_owned(), value);
	}

	// Match xvlog's fallback to the input file's directory after -i.
	let mut dirs = file.include_dirs.clone();
	dirs.push(file.path.parent().context("missing source directory")?.to_owned());
	let mut source = fs::read_to_string(&file.path)?;
	if file.language == Language::Verilog {
		// Identifiers such as `logic` were not reserved in Verilog-2001.
		source = format!("`begin_keywords \"1364-2001\"\n{source}\n`end_keywords\n");
	}
	let (tree, _) = sv_parser::parse_sv_str(&source, &file.path, &defines, &dirs, false, false)?;
	let mut result = Declarations::default();
	for node in &tree {
		match node {
			RefNode::ModuleDeclarationAnsi(x) => {
				result.module(&tree, first(&tree, &x.nodes.0.nodes.3)?, x, synthesis_top)?;
			}
			RefNode::ModuleDeclarationNonansi(x) => {
				result.module(&tree, first(&tree, &x.nodes.0.nodes.3)?, x, synthesis_top)?;
			}
			RefNode::ModuleDeclarationWildcard(x) => {
				result.module(&tree, first(&tree, &x.nodes.3)?, x, synthesis_top)?;
			}
			RefNode::PackageDeclaration(x) => result.packages.push(first(&tree, &x.nodes.3)?),
			RefNode::PackageImportItem(x) => result.imports.push(first(&tree, x)?),
			RefNode::PackageScopePackage(x) => result.scopes.push(first(&tree, x)?),
			RefNode::ClassScope(x) => result.scopes.push(first(&tree, x)?),
			_ => (),
		}
	}
	Ok(result)
}

impl Declarations
{
	fn module<'a>(
		&mut self,
		tree: &SyntaxTree,
		name: Name,
		declaration: impl Into<RefNodes<'a>>,
		synthesis_top: Option<&str>,
	) -> Result<()>
	{
		if synthesis_top == Some(&name.text) {
			// Both header parameters and old-style body declarations use
			// ParamAssignment. Vivado still decides legality and type.
			for item in Iter::new(declaration.into()) {
				if let RefNode::ParamAssignment(x) = item {
					self.parameters.insert(first(tree, &x.nodes.0)?.text);
				}
			}
		}
		self.modules.push(name);
		Ok(())
	}
}

/// Get only the identifier, not any following comments or scope punctuation.
/// Offsets are in the preprocessed stream, so they order included code too.
fn first<'a>(tree: &SyntaxTree, node: impl Into<RefNodes<'a>>) -> Result<Name>
{
	let token = Iter::new(node.into())
		.find_map(|node| match node {
			RefNode::Locate(token) => Some(token),
			_ => None,
		})
		.context("missing identifier")?;
	Ok(Name {
		text: tree.get_str(token).context("missing identifier text")?.to_owned(),
		offset: token.offset,
		line: token.line,
	})
}
