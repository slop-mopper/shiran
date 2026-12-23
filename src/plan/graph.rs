// graph.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Resolve design units before projecting their prerequisites onto whole files.

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;

use super::File;
use super::Language;
use super::Plan;
use super::Top;
use super::sv;
use super::vhdl;
use super::vhdl::Key;
use super::vhdl::Kind;
use super::vhdl::Unit;

/// File index and design unit position within that file.
#[derive(Clone, Copy)]
struct Provider
{
	file: usize,
	position: usize,
}

/// Resolve the top and put the files in a stable analysis order before any tool starts.
pub(super) fn order(plan: &mut Plan, wrappers: &BTreeSet<String>, synthesis: bool) -> Result<()>
{
	let files = &mut plan.files;
	let library = plan.library.as_str();
	let top = plan.unit.as_str();
	// File indices double as the tie-breaker for simultaneously ready nodes.
	files.sort_by(|a, b| a.project.cmp(&b.project).then(a.library.cmp(&b.library)).then(a.label.cmp(&b.label)));
	let mut libraries: BTreeSet<_> = files.iter().map(|file| file.library.clone()).collect();
	if !wrappers.is_empty() {
		libraries.insert(library.to_owned());
	}
	let units = files
		.iter()
		.map(|file| match file.language {
			Language::Vhdl => vhdl::scan(file, &libraries),
			_ => Ok(Vec::new()),
		})
		.collect::<Result<Vec<_>>>()?;
	let index = providers(files, &units)?;

	// A generated entity can satisfy a direct instantiation, but never a
	// package, a named architecture or a reference in another library.
	for key in index.keys() {
		ensure!(
			key.library != library || !wrappers.contains(&key.name),
			"duplicate provider for generated wrapper '{library}.{}'",
			key.name
		);
	}

	let mut edges = vec![BTreeMap::new(); files.len()];
	let module = sv::dependencies(files, &mut edges, library, top, synthesis)?;
	let folded = top.to_ascii_lowercase();
	let vhdl_top = units.iter().flatten().find(|unit| {
		let key = &unit.key;
		key.library == library && key.name == folded && matches!(key.kind, Kind::Entity | Kind::Configuration)
	});
	let vhdl = wrappers.contains(&folded) || vhdl_top.is_some();
	ensure!(
		module.is_some() || vhdl,
		"no entity, configuration or module provides top '{library}.{top}'"
	);
	ensure!(
		!(module.is_some() && vhdl),
		"ambiguous VHDL and Verilog top '{library}.{top}'"
	);

	for (file, declarations) in units.iter().enumerate() {
		for (position, unit) in declarations.iter().enumerate() {
			for (need, line) in &unit.needs {
				if need.kind == Kind::Entity && need.library == library && wrappers.contains(&need.name) {
					continue;
				}
				let provider = index.get(need).with_context(|| {
					format!(
						"{}:{line}: {} requires missing {:?} {need}",
						files[file].label, unit.key, need.kind
					)
				})?;

				// A compiler consumes each source in one pass. A backwards
				// reference within it cannot be fixed by sorting whole files.
				if provider.file == file {
					ensure!(
						provider.position < position,
						"{}:{line}: {need} must be declared before {} in this file",
						files[file].label,
						unit.key
					);
				} else {
					edges[file].insert(
						provider.file,
						format!("{}:{line}: {} requires {need}", files[file].label, unit.key),
					);
				}
			}
		}
	}

	*files = sort(files, edges)?;
	plan.top = if vhdl { Top::Vhdl } else { Top::Module };
	if synthesis {
		// Configurations and generated wrappers have no parsed entity header here.
		plan.top_parameters = match vhdl_top {
			Some(unit) if unit.key.kind == Kind::Entity => Some(unit.generics.clone()),
			_ => module,
		};
	}
	Ok(())
}

/// VHDL primary units share one namespace. Secondary units such as
/// architectures and package bodies must remain separate from their primary.
fn providers(files: &[File], units: &[Vec<Unit>]) -> Result<BTreeMap<Key, Provider>>
{
	let mut index = BTreeMap::new();
	let mut primary = BTreeMap::new();
	for (file, declarations) in units.iter().enumerate() {
		for (position, unit) in declarations.iter().enumerate() {
			let provider = Provider { file, position };
			let previous = index.insert(unit.key.clone(), provider);
			let conflict = match unit.key.kind {
				Kind::Body | Kind::Architecture(_) => previous,
				_ => primary.insert((&unit.key.library, &unit.key.name), provider),
			};
			if let Some(previous) = conflict {
				bail!(
					"duplicate provider for {}: {}:{} and {}:{}",
					unit.key,
					files[previous.file].label,
					units[previous.file][previous.position].line,
					files[file].label,
					unit.line
				);
			}
		}
	}
	Ok(index)
}

/// Remove satisfied edges in topological order. The remaining edges, if any,
/// carry the source locations needed to explain a file-level cycle.
fn sort(files: &[File], mut needs: Vec<BTreeMap<usize, String>>) -> Result<Vec<File>>
{
	let mut consumers = vec![Vec::new(); files.len()];
	let mut ready = BTreeSet::new();
	for (file, dependencies) in needs.iter().enumerate() {
		if dependencies.is_empty() {
			ready.insert(file);
		}
		for &provider in dependencies.keys() {
			consumers[provider].push(file);
		}
	}

	let mut result = Vec::with_capacity(files.len());
	while let Some(file) = ready.pop_first() {
		result.push(files[file].clone());
		for &consumer in &consumers[file] {
			needs[consumer].remove(&file);
			if needs[consumer].is_empty() {
				ready.insert(consumer);
			}
		}
	}

	if let Some(mut current) = needs.iter().position(|edges| !edges.is_empty()) {
		// Every remaining node has an unmet dependency. Follow one path until
		// it repeats, trimming any acyclic lead-in from the diagnostic.
		let mut path = Vec::new();
		let mut visited = BTreeMap::new();
		while let Some((&next, reason)) = needs[current].first_key_value() {
			if let Some(start) = visited.insert(current, path.len()) {
				bail!(
					"HDL compilation cycle (may require splitting a file):\n  {}",
					path[start..].join("\n  ")
				);
			}
			path.push(reason.as_str());
			current = next;
		}
	}
	Ok(result)
}
