// inputs.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Expand source selections in declaration order. Ordering by HDL dependencies comes later.

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;
use glob::Pattern;

use super::File;
use super::Language;
use super::identifier;
use crate::manifest::Project;
use crate::manifest::Source;
use crate::manifest::SourceSet;

/// Resolve set aliases from the consuming manifest, but paths from the supplying one.
pub(super) fn expand(project: &Project, sources: &[Source]) -> Result<Vec<File>>
{
	let mut inputs = Inputs::default();
	for (position, source) in sources.iter().enumerate() {
		let (alias, name) = match source {
			Source::Text(text) if text.starts_with('@') => {
				let reference = &text[1..];
				match reference.split_once(':') {
					Some((alias, name)) => (Some(alias), name),
					None => (None, reference),
				}
			}
			Source::Text(text) => {
				let origin = format!("sources[{position}]");
				inputs.add(&project.root, None, text, None, &origin)?;
				continue;
			}
			Source::Set { project, set } => (project.as_deref(), set.as_str()),
		};

		let owner = match alias {
			Some(key) => project
				.dependencies
				.get(key)
				.with_context(|| format!("unknown project alias '{key}'"))?
				.as_ref(),
			None => project,
		};
		let origin = format!("sources[{position}] set '{name}' in {}", owner.root.display());
		let set = owner.sets.get(name).with_context(|| format!("unknown {origin}"))?;
		ensure!(!set.files.is_empty(), "empty {origin}");
		for pattern in &set.files {
			inputs.add(&owner.root, alias, pattern, Some(set), &origin)?;
		}
	}

	ensure!(!inputs.files.is_empty(), "no HDL sources selected");
	Ok(inputs.files)
}

#[derive(Default)]
struct Inputs
{
	files: Vec<File>,
	origins: BTreeMap<(String, PathBuf), String>,
}

impl Inputs
{
	fn add(
		&mut self,
		root: &Path,
		alias: Option<&str>,
		pattern: &str,
		set: Option<&SourceSet>,
		origin: &str,
	) -> Result<()>
	{
		let library = identifier(set.and_then(|s| s.library.as_deref()).unwrap_or("work"))?;
		let mut include_dirs = Vec::new();
		let mut defines = Vec::new();
		if let Some(set) = set {
			for dir in &set.include_dirs {
				ensure!(
					Path::new(dir).is_relative() && !dir.is_empty(),
					"{origin}: expected a relative include directory"
				);
				let path = root.join(dir);
				ensure!(path.is_dir(), "{origin}: missing include directory {}", path.display());
				include_dirs.push(path.canonicalize()?);
			}
			let mut seen = std::collections::BTreeSet::new();
			for define in &set.defines {
				let (name, value) = define.split_once('=').unwrap_or((define, "1"));
				super::module_identifier(name).with_context(|| format!("{origin}: invalid define"))?;
				ensure!(seen.insert(name), "{origin}: duplicate define '{name}'");
				ensure!(
					!value.is_empty() && value.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.+-".contains(&c)),
					"{origin}: expected NAME or NAME=value with a simple macro value, got '{define}'"
				);
				defines.push(define.clone());
			}
		}

		let matches = paths(root, pattern).with_context(|| format!("{origin}: {pattern}"))?;
		for path in matches {
			let language = match set.and_then(|s| s.language.as_deref()) {
				Some("vhdl-2008") => Language::Vhdl,
				Some("verilog-2001") => Language::Verilog,
				Some("systemverilog") => Language::SystemVerilog,
				Some(other) => bail!("{origin}: unsupported language '{other}'"),
				None => match path
					.extension()
					.and_then(|e| e.to_str())
					.unwrap_or_default()
					.to_ascii_lowercase()
					.as_str()
				{
					"vhd" | "vhdl" => Language::Vhdl,
					"v" => Language::Verilog,
					"sv" => Language::SystemVerilog,
					_ => bail!("unsupported source {}: expected .vhd, .vhdl, .v or .sv", path.display()),
				},
			};
			ensure!(
				language != Language::Vhdl || (include_dirs.is_empty() && defines.is_empty()),
				"{origin}: VHDL does not support include_dirs or defines"
			);

			// Canonical paths catch a file selected by both a glob and a symlink.
			let absolute = path.canonicalize().with_context(|| format!("opening {}", path.display()))?;
			let key = (library.to_owned(), absolute.clone());
			if let Some(previous) = self.origins.insert(key, format!("{origin}: {pattern}")) {
				bail!(
					"duplicate source {} in '{library}': {previous} and {origin}: {pattern}",
					path.display()
				);
			}

			let relative = path.strip_prefix(root)?.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
			let label = match alias {
				Some(key) => format!("@{key}:{relative}"),
				None => relative,
			};
			self.files.push(File {
				project: alias.map(str::to_owned),
				library: library.to_owned(),
				path: absolute,
				label,
				language,
				include_dirs: include_dirs.clone(),
				defines: defines.clone(),
			});
		}
		Ok(())
	}
}

/// Escape the project directory separately: it may contain glob metacharacters.
fn paths(root: &Path, pattern: &str) -> Result<Vec<PathBuf>>
{
	ensure!(Path::new(pattern).is_relative(), "expected a relative source path");
	if !pattern.contains('*') {
		let file = root.join(pattern);
		ensure!(file.is_file(), "source file not found: {}", file.display());
		return Ok(vec![file]);
	}

	let base = Pattern::escape(root.to_str().context("non-UTF-8 project root")?);
	let expression = format!("{base}/{pattern}");
	let mut matches = Vec::new();
	for entry in glob::glob(&expression)? {
		let path = entry?;
		// A broad glob must not turn a previous project's exported HDL
		// (or our own generated wrappers) back into source inputs.
		if path.strip_prefix(root)?.iter().any(|part| part == ".shiran") {
			continue;
		}
		if path.is_file() {
			matches.push(path);
		}
	}
	ensure!(!matches.is_empty(), "glob matched no files under {}", root.display());
	matches.sort();
	Ok(matches)
}
