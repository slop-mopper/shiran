// mod.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Select and order HDL files without consulting a simulator installation.

mod graph;
mod inputs;
mod sv;
mod vhdl;

use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::Result;
use anyhow::ensure;

use crate::manifest::Order;
use crate::manifest::Project;
use crate::manifest::Selection;
use crate::manifest::Source;

/// Expand root sets even in library-only projects. Without a consumer
/// there is no top, synthesis context or cross-set dependency order.
pub(crate) fn check_sets(project: &Project) -> Result<()>
{
	for name in project.sets.keys() {
		inputs::expand(project, &[Source::Set { project: None, set: name.clone() }])?;
	}
	Ok(())
}

/// Each Verilog-family source is a separate compilation unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Language
{
	Vhdl,
	Verilog,
	SystemVerilog,
}

/// Top-level namespace. Explicit mixed plans skip parsing, so only the
/// elaborator knows which language supplies the top in that case.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Top
{
	Vhdl,
	Module,
	Unresolved,
}

/// The source path passed to a compiler and its checkout-independent display name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct File
{
	project: Option<String>,
	pub library: String,
	pub path: PathBuf,
	pub label: String,
	pub language: Language,
	pub include_dirs: Vec<PathBuf>,
	pub defines: Vec<String>,
}

/// Analysis inputs and the unit to elaborate after all inputs have been analysed.
pub(crate) struct Plan
{
	pub files: Vec<File>,
	pub library: String,
	pub unit: String,
	pub top: Top,
	/// Parsed entity generics (folded) or module parameters (exact).
	/// An empty set rules out all overrides; None means no check is available.
	pub top_parameters: Option<BTreeSet<String>>,
}

impl Plan
{
	/// Whether the selected inputs require a Verilog compiler.
	pub fn has_verilog(&self) -> bool
	{
		self.files.iter().any(|file| file.language != Language::Vhdl)
	}
}

/// Resolve handwritten files. Vivado supplies the selected VHDL wrappers
/// before any of these files, in the library of the target's top.
pub(crate) fn compile_order(project: &Project, selected: Selection<'_>) -> Result<Plan>
{
	let (design, blocks, synthesis) = match selected {
		Selection::Test(test) => (&test.design, &[] as &[String], false),
		Selection::Target(target) => (&target.design, target.bd.as_slice(), true),
	};
	let (library, unit) = design.top.split_once('.').unwrap_or(("work", &design.top));
	let library = identifier(library)?;
	let folded = unit.to_ascii_lowercase();
	let mut wrappers = BTreeSet::new();
	for name in blocks {
		wrappers.insert(format!("{}_wrapper", identifier(name)?));
	}

	let files = if design.sources.is_empty() && wrappers.contains(&folded) {
		Vec::new()
	} else {
		inputs::expand(project, &design.sources)?
	};

	let top = if files.iter().all(|file| file.language == Language::Vhdl) {
		identifier(unit)?;
		Top::Vhdl
	} else {
		module_identifier(unit)?;
		if files.iter().any(|file| file.language == Language::Vhdl) {
			Top::Unresolved
		} else {
			Top::Module
		}
	};
	let mut plan = Plan {
		files,
		library,
		unit: unit.to_owned(),
		top,
		top_parameters: None,
	};
	if design.order == Order::Auto {
		graph::order(&mut plan, &wrappers, synthesis)?;
	}
	if plan.top == Top::Vhdl {
		plan.unit = folded;
	}
	Ok(plan)
}

/// Check a simple Verilog identifier without folding case.
pub(crate) fn module_identifier(name: &str) -> Result<()>
{
	ensure!(
		name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
			&& name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$')),
		"invalid Verilog identifier '{name}'"
	);
	Ok(())
}

/// Manifest identifiers also reach simulator arguments and working library paths.
/// Accept basic VHDL identifiers only at this boundary.
pub(crate) fn identifier(name: &str) -> Result<String>
{
	ensure!(
		name.starts_with(|c: char| c.is_ascii_alphabetic())
			&& name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
			&& !name.contains("__")
			&& !name.ends_with('_'),
		"invalid VHDL identifier '{name}'"
	);
	Ok(name.to_ascii_lowercase())
}
