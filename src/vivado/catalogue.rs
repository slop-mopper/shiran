// catalogue.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Standalone IP discovery and creation do not need a buildable design.

use std::fmt::Write;
use std::fs;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;

use super::Editor;
use super::Mode;
use super::script;
use crate::manifest::Project;
use crate::plan;

/// Print compatible visible HDL definitions, optionally filtered by a literal
/// substring. An empty result is distinct from a failed catalogue query.
pub(crate) fn list_ip(project: &Project, target: Option<&str>, filter: Option<&str>) -> Result<()>
{
	let (_, target, release) = super::select(project, target)?;
	let mut script = script::setup(target, release)?;
	script.push_str(include_str!("catalogue.tcl"));
	writeln!(script, "list_catalogue {}", script::word(filter.unwrap_or_default())?)?;

	super::launch(project, release, Mode::Catalogue, script, |dir| {
		let completed = fs::read_to_string(dir.join("completed.txt")).context("no completed IP catalogue query")?;
		ensure!(completed.trim() == "catalogue", "wrong catalogue completion record");
		print!("{}", fs::read_to_string(dir.join("catalogue.tsv"))?);
		Ok(())
	})
}

/// Ask Vivado to customise one exact definition. The GUI determines the
/// module name; export to a private candidate, never to a manifest input.
pub(crate) fn create_ip(project: &Project, target: Option<&str>, vlnv: &str) -> Result<()>
{
	let (name, target, release) = super::select(project, target)?;
	ensure!(
		vlnv.split(':').count() == 4
			&& vlnv.split(':').all(|field| !field.is_empty()
				&& field.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))),
		"expected an exact vendor:library:name:version from 'shiran ip list'"
	);
	let mut script = script::setup(target, release)?;
	script.push_str(include_str!("catalogue.tcl"));
	writeln!(script, "set new_vlnv {}", script::word(vlnv)?)?;
	writeln!(script, "set editing_bd false")?;
	script.push_str(include_str!("edit.tcl"));

	println!("CREATE  {vlnv} ({name}, {})", target.part);
	println!("Choose a module name, accept the dialogue, run shiran_export in the Tcl Console, then close Vivado.");
	super::launch(project, release, Mode::Editor(Editor::Ip), script, |dir| {
		let exported = fs::read_to_string(dir.join("exported.txt"))
			.context("no confirmed IP export; workspace retained, project unchanged")?;
		let (module, actual) = exported.trim().split_once(' ').context("invalid new IP export record")?;
		ensure!(actual == vlnv, "expected IP '{vlnv}', exported '{actual}'");
		plan::identifier(module).context("choose a basic VHDL identifier for the IP module name")?;
		super::verify_file(dir, "candidate.tcl", b"")?;
		println!("Review: {}", dir.join("candidate.tcl").display());
		println!("Module: {module} (use [ip.{module}] and enable it in [target.{name}].ip after review)");
		Ok(())
	})
}
