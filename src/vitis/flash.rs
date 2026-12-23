// flash.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Explicit Zynq-7000 QSPI programming. A build alone can never initiate a write.

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;

use super::Adapter;
use crate::manifest::Project;
use crate::process;

/// Show the vendor's names, which are distinct from Vivado Hardware Manager names.
pub(crate) fn flash_targets(project: &Project, server: &str) -> Result<()>
{
	let tool = Programmer::resolve(project, server)?;
	let root = project.root.join(".shiran");
	fs::create_dir_all(&root)?;
	let dir = tempfile::Builder::new().prefix("flash-").tempdir_in(root)?.keep();
	println!("Artefacts: {}", dir.display());
	print!("{}", tool.targets(&dir)?);
	Ok(())
}

/// Rebuild the named image, then match one live FPGA. Only an explicit write
/// may start the FSBL and erase flash. Never retry a failed operation.
pub(crate) fn flash(
	project: &Project,
	name: &str,
	server: &str,
	target: &str,
	flash_type: &str,
	offset: u32,
	write: bool,
) -> Result<()>
{
	ensure!(
		target.starts_with(|c: char| c.is_ascii_alphanumeric())
			&& target.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
			&& target.bytes().any(|c| c.is_ascii_alphabetic()),
		"expected an exact --target-name from flash-targets"
	);
	let tool = Programmer::resolve(project, server)?;
	let dir = super::boot(project, name, false)?;
	let size = dir.join("BOOT.BIN").metadata()?.len();
	ensure!(
		size <= (1_u64 << 32) - u64::from(offset),
		"image exceeds the 32-bit flash address range"
	);

	// The chain may have changed during the build. Query it immediately
	// before use and pass the name, never the transient numeric index.
	let device = super::record(&dir, "device.txt")?;
	ensure!(!device.is_empty(), "Vivado did not identify the FPGA");
	let listing = tool.targets(&dir)?;
	match_target(&listing, target, &device).with_context(|| {
		format!(
			"selecting flash target on {server}; see {}",
			dir.join("flash-targets.log").display()
		)
	})?;
	println!("FLASH  {server}  {target} ({device})  {flash_type}  {size} bytes at {offset:#x}");
	if !write {
		println!("Dry run: matched target; flash not written");
		return Ok(());
	}

	let mut command = Command::new(&tool.path);
	command
		.args(["-f", "BOOT.BIN", "-fsbl"])
		.arg(format!("board/sw/{}", tool.adapter.fsbl()))
		.args(["-flash_type", flash_type, "-offset", &format!("{offset:#x}")])
		.args(["-verify", "-target_name", target, "-url", &tool.url]);
	process::execute(command, &dir, "program_flash", Duration::from_secs(3600))
		.context("flash operation failed; flash contents may have changed")?;
	println!("Program Flash completed with verification requested: {target}");
	Ok(())
}

struct Programmer
{
	path: PathBuf,
	adapter: Adapter,
	url: String,
}

impl Programmer
{
	fn resolve(project: &Project, server: &str) -> Result<Self>
	{
		process::check_server(server)?;
		let pin = project.vivado.as_deref().context("pin vivado to a release in the root manifest")?;
		let (adapter, series) = Adapter::select(pin)?;
		let work = tempfile::tempdir()?;
		let (path, help) = super::companion(
			&adapter.launcher()?,
			series,
			work.path(),
			"program_flash",
			"SHIRAN_PROGRAM_FLASH",
			"Program Flash",
		)?;
		// An older utility without explicit selection could default to the
		// first device on the first cable. Do not fall back to that mode.
		for option in ["-jtagtargets", "-target_name", "-url", "-verify"] {
			ensure!(
				help.split_whitespace().any(|word| word == option),
				"program_flash does not advertise {option}"
			);
		}
		Ok(Self { path, adapter, url: format!("tcp:{server}") })
	}

	fn targets(&self, dir: &Path) -> Result<String>
	{
		let mut command = Command::new(&self.path);
		command.args(["-jtagtargets", "-url", &self.url]);
		process::capture(command, dir, "flash-targets", Duration::from_secs(60))
	}
}

/// Match the target name column and the device's `name` field on the
/// same row. Never infer identity from a name suffix, position or IDCODE.
fn match_target(listing: &str, target: &str, device: &str) -> Result<()>
{
	let mut matches = listing.lines().filter_map(|line| {
		let mut fields = line.split_whitespace();
		fields.next()?.parse::<u32>().ok()?;
		(fields.next()? == target).then_some(fields)
	});
	let mut row = matches
		.next()
		.with_context(|| format!("flash target '{target}' not found; run flash-targets"))?;
	ensure!(matches.next().is_none(), "ambiguous flash target '{target}'");
	let silicon = row.find(|field| field.trim_start_matches('(') == "name").and_then(|_| row.next());
	ensure!(
		silicon.is_some_and(|part| part.trim_end_matches(')').eq_ignore_ascii_case(device)),
		"flash target '{target}' does not identify the expected FPGA '{device}'"
	);
	Ok(())
}
