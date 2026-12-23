// inputs.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Copy only selected design inputs. Do not recursively ship an include
//! directory: it can be the checkout itself or an unrelated dependency tree.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;
use sv_parser::IncludeCompilerDirective;
use sv_parser::RefNode;
use sv_parser_parser::Span;
use sv_parser_parser::SpanInfo;
use sv_parser_parser::pp_parser;

use crate::plan::Language;
use crate::plan::Plan;

/// Separate directories avoid basename collisions and allow the same file
/// to appear in different logical libraries. Keep generated run Tcl simple.
pub(in crate::vivado) fn stage_file(root: &Path, kind: &str, index: usize, source: &Path) -> Result<PathBuf>
{
	let dir = root.join(format!("{kind}-{index}"));
	fs::create_dir(&dir)?;
	let leaf = source.file_name().and_then(|x| x.to_str()).context("Vivado needs UTF-8 paths")?;
	let path = dir.join(leaf.replace(|c: char| !c.is_ascii_alphanumeric() && !" ._-".contains(c), "_"));
	fs::copy(source, &path).with_context(|| format!("copying {}", source.display()))?;
	Ok(path)
}

/// Remap the plan to local paths without changing the order of the include
/// directories. Reuse each distinct search directory across compilation units.
pub(in crate::vivado) fn stage_hdl(root: &Path, plan: &mut Plan) -> Result<()>
{
	fs::create_dir_all(root)?;
	let mut directories = BTreeMap::new();
	for (index, file) in plan.files.iter_mut().enumerate() {
		let path = stage_file(root, "hdl", index, &file.path)?;
		if file.language != Language::Vhdl {
			let mut search = Vec::new();
			for source in &mut file.include_dirs {
				let next = root.join(format!("include-{}", directories.len()));
				let dest = directories.entry(source.clone()).or_insert(next);
				fs::create_dir_all(&*dest)?;
				search.push((source.clone(), dest.clone()));
				source.clone_from(dest);
			}
			search.push((
				file.path.parent().unwrap().to_owned(),
				path.parent().unwrap().to_owned(),
			));
			stage_headers(&file.path, &path, &search)
				.with_context(|| format!("collecting includes for {}", file.label))?;
		}
		file.path = path;
	}
	Ok(())
}

/// Collect literal include candidates, not just tokens that survived macro
/// expansion. Empty headers and files containing only definitions matter.
/// Keep shadowed candidates in their own directories so Vivado chooses.
pub(super) fn stage_headers(source: &Path, copy: &Path, search: &[(PathBuf, PathBuf)]) -> Result<()>
{
	// A shared header may itself refer to a different source-local file
	// in each compilation unit. Walk it again with that unit's search list.
	let mut visited = BTreeSet::new();
	let mut pending = vec![(source.to_owned(), copy.to_owned())];
	while let Some((source, copy)) = pending.pop() {
		if !visited.insert(copy.clone()) {
			continue;
		}
		let local = (source.parent().unwrap().to_owned(), copy.parent().unwrap().to_owned());
		for name in includes(&fs::read_to_string(&copy)?).with_context(|| format!("reading {}", source.display()))? {
			let mut found = false;
			for (dir, dest) in search.iter().chain([&local]) {
				let path = dir.join(&name);
				if !path.try_exists()? {
					continue;
				}
				ensure!(
					path.is_file() && path.canonicalize()? == path,
					"invalid include: {}",
					path.display()
				);
				found = true;
				let target = dest.join(&name);
				if !target.try_exists()? {
					fs::create_dir_all(target.parent().unwrap())?;
					fs::copy(&path, &target)?;
				}
				pending.push((path, target));
			}
			ensure!(
				found,
				"missing XPR include '{}' in {}",
				name.display(),
				source.display()
			);
		}
	}
	Ok(())
}

/// Parse directives rather than matching strings or comments. This is
/// deliberately conservative across conditional branches, even in explicit order.
fn includes(text: &str) -> Result<Vec<PathBuf>>
{
	if !text.contains("`include") {
		return Ok(Vec::new());
	}
	let span = Span::new_extra(text, SpanInfo::default());
	let (rest, tree) = pp_parser(span).map_err(|_| anyhow::anyhow!("cannot parse include directives"))?;
	ensure!(rest.is_empty(), "incomplete include directive scan");
	let mut paths = Vec::new();
	for node in &tree {
		let RefNode::IncludeCompilerDirective(include) = node else {
			continue;
		};
		let literal = match include {
			IncludeCompilerDirective::DoubleQuote(x) => x.nodes.2.nodes.0.str(text),
			IncludeCompilerDirective::AngleBracket(x) => x.nodes.2.nodes.0.str(text),
			IncludeCompilerDirective::TextMacroUsage(_) => bail!("XPR export needs literal include names"),
		};
		let name = &literal[1..literal.len() - 1];
		ensure!(
			!name.is_empty()
				&& !name.contains(['\\', ':'])
				&& Path::new(name)
					.components()
					.all(|part| matches!(part, Component::Normal(_) | Component::CurDir)),
			"XPR export needs relative includes without '..': {name}"
		);
		paths.push(name.into());
	}
	Ok(paths)
}
