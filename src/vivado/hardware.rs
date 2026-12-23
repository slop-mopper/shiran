// hardware.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Explicit JTAG commands. Neither manifest data nor an earlier run can select a board.

use std::fmt::Write;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;

use super::Goal;
use super::Mode;
use super::script::path_word;
use super::script::word;
use crate::manifest::Project;

/// List hardware targets, or open one exact target to enumerate its JTAG chain.
/// Unlike programming, this does not require a buildable design.
pub(crate) fn devices(project: &Project, server: &str, cable: Option<&str>) -> Result<()>
{
	let release = project.vivado.as_deref().context("pin vivado to a release in the root manifest")?;
	let mut script = session(release, server)?;
	let action = if let Some(cable) = cable {
		writeln!(script, "set cable {}", selector("cable", cable)?)?;
		"devices"
	} else {
		"cables"
	};
	run(project, release, script, action)
}

/// Only explicit non-dry-run programming may reconfigure the FPGA.
pub(crate) enum JtagAction
{
	Program
	{
		dry_run: bool
	},
	Debug
	{
		build_dir: Option<PathBuf>
	},
}

/// Select one device on the live chain. Build from source unless attaching
/// the debugger to an explicitly identified bitstream and probe pair.
pub(crate) fn jtag(
	project: &Project,
	name: &str,
	profile: Option<&str>,
	server: &str,
	cable: &str,
	device: &str,
	request: JtagAction,
) -> Result<()>
{
	let (name, target, release) = super::select(project, Some(name))?;
	let mut script = session(release, server)?;
	writeln!(script, "set cable {}", selector("cable", cable)?)?;
	writeln!(script, "set device {}", selector("device", device)?)?;
	writeln!(script, "set part {}", word(&target.part)?)?;

	let action = match request {
		JtagAction::Program { dry_run: true } => "check",
		JtagAction::Program { dry_run: false } => "program",
		JtagAction::Debug { .. } => "debug",
	};
	println!("JTAG  {action}: {server}, {cable}, {device}");
	let dir = if let JtagAction::Debug { build_dir: Some(dir) } = request {
		let dir = dir.canonicalize().with_context(|| format!("opening build directory {}", dir.display()))?;
		let recorded = fs::read_to_string(dir.join("debug.txt"))
			.with_context(|| format!("no Shiran debug pair in {}", dir.display()))?;
		ensure!(
			recorded == probe_record(&dir, name, &target.part, profile, release)?,
			"debug build does not match the target, profile, part or release, or its bitstream or probes have changed"
		);
		dir
	} else {
		let goal = Goal::Build { allow_negative_slack: false };
		super::build(project, name, target, profile, release, goal)?.0
	};
	writeln!(script, "set bitstream {}", path_word(&dir.join("design.bit"))?)?;
	if action == "debug" {
		ensure!(
			dir.join("debug.txt").is_file(),
			"no debug probes in this build; include an ILA or VIO core"
		);
		writeln!(script, "set probes {}", path_word(&dir.join("design.ltx"))?)?;
		println!(
			"Opening Hardware Manager with {}. The FPGA will not be programmed.",
			dir.display()
		);
	}
	run(project, release, script, action)
}

/// Record the pair only after the build has passed artefact checks. This
/// guards against accidentally mixing files, not untrusted build directories.
pub(super) fn record_probes(dir: &Path, name: &str, part: &str, profile: Option<&str>, release: &str) -> Result<()>
{
	let record = probe_record(dir, name, part, profile, release)?;
	fs::write(dir.join("debug.txt"), record)?;
	println!("Probes: {}", dir.join("design.ltx").display());
	Ok(())
}

fn probe_record(dir: &Path, name: &str, part: &str, profile: Option<&str>, release: &str) -> Result<String>
{
	let profile = profile.unwrap_or_default();
	let mut record = format!("target: {name}\nprofile: {profile}\npart: {part}\nvivado: {release}\n");
	for file in ["design.bit", "design.ltx"] {
		super::verify_file(dir, file, b"")?;
		let hash = blake3::Hasher::new().update_reader(fs::File::open(dir.join(file))?)?.finalize();
		writeln!(record, "{file}: {hash}")?;
	}
	Ok(record)
}

fn selector(option: &str, value: &str) -> Result<String>
{
	ensure!(!value.trim().is_empty(), "empty --{option}");
	word(value)
}

fn session(release: &str, server: &str) -> Result<String>
{
	crate::process::check_server(server)?;
	Ok(format!(
		"set release {}\nset endpoint {}\n",
		word(release)?,
		word(server)?
	))
}

fn run(project: &Project, release: &str, mut script: String, action: &str) -> Result<()>
{
	writeln!(script, "set action {action}")?;
	script.push_str(include_str!("common.tcl"));
	let mode = if action == "debug" {
		script.push_str(include_str!("debug.tcl"));
		Mode::Debug
	} else {
		script.push_str(include_str!("program.tcl"));
		Mode::Hardware
	};
	script.push_str(include_str!("hardware.tcl"));
	super::launch(project, release, mode, script, |dir| {
		let completed = fs::read_to_string(dir.join("completed.txt")).context("missing hardware completion record")?;
		ensure!(completed.trim() == action, "wrong hardware completion record");
		print!("{}", fs::read_to_string(dir.join("result.txt"))?);
		Ok(())
	})
}
