// upgrade.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! A release change is a proposal, never a rewrite of the project pin.
//! Reconstruct with the old tool, migrate native copies with the new one,
//! then test its Tcl exports with the ordinary non-project synthesis flow.

use std::fmt::Write;
use std::fs;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;

use super::Goal;
use super::Mode;
use super::launch_in;
use super::script;
use super::session_result;
use super::verify_file;
use crate::manifest::Exports;
use crate::manifest::Project;
use crate::manifest::Target;
use crate::tools::Launcher;

/// Compare release series, not vendor hotfix labels. Both sessions still
/// have to match the full version string, including any suffix.
fn series(pin: &str) -> Result<(u16, u16)>
{
	let invalid = || format!("invalid Vivado release '{pin}'; expected year.release");
	let (year, rest) = pin.split_once('.').with_context(invalid)?;
	let minor = rest.split(['_', '.']).next().unwrap_or_default();
	ensure!(
		year.len() == 4
			&& year.bytes().all(|b| b.is_ascii_digit())
			&& !minor.is_empty()
			&& minor.bytes().all(|b| b.is_ascii_digit())
			&& rest.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-')),
		"{}",
		invalid()
	);
	Ok((year.parse()?, minor.parse().with_context(invalid)?))
}

/// Preserve the target's exact replay order while changing the inputs for
/// each release. Only resolve files declared by this target.
fn inputs(target: &Target, path: impl Fn(&str, &str) -> Result<PathBuf>) -> Result<Exports<'_>>
{
	Ok(Exports {
		ips: target
			.ip
			.iter()
			.map(|name| Ok((name.as_str(), path("ip", name)?)))
			.collect::<Result<_>>()?,
		blocks: target
			.bd
			.iter()
			.map(|name| Ok((name.as_str(), path("bd", name)?)))
			.collect::<Result<_>>()?,
	})
}

/// Vivado decides the native directory layout. Only accept paths relative
/// to the fresh copy, never an absolute reference into the first session.
fn native_input(original: &Path, native: &Path, kind: &str, name: &str) -> Result<PathBuf>
{
	let extension = if kind == "ip" { "xci" } else { "bd" };
	let file = format!("{name}.{extension}");
	let record = fs::read_to_string(original.join(format!("{file}.path")))
		.with_context(|| format!("missing native path for {file}"))?;
	let relative = record.trim_end();
	let path = Path::new(relative);
	ensure!(
		path.components().all(|part| matches!(part, Component::Normal(_))) && path.ends_with(&file),
		"invalid native path for {file}"
	);
	verify_file(native, relative, b"")?;
	Ok(native.join(path))
}

fn migrate(
	dir: &Path,
	target: &Target,
	old: &str,
	new: &str,
	original_tool: &Launcher,
	tool: &Launcher,
	exports: &Exports<'_>,
) -> Result<Option<String>>
{
	let original = dir.join("original");
	let migration = dir.join("migration");
	fs::create_dir(&original)?;
	fs::create_dir(&migration)?;
	// read_bd can split even a correctly quoted absolute path on spaces.
	// Discard all migrated native data before testing the exported Tcl.
	let native = match crate::process::vendor_scratch(&migration, "upgrade")? {
		Some(scratch) => scratch,
		None => tempfile::tempdir_in(&migration)?,
	};
	let mut driver = script::setup(target, old)?;
	writeln!(driver, "set native {}", script::path_word(native.path())?)?;
	script::export_lists(&mut driver, exports)?;
	driver.push_str(include_str!("reconstruct.tcl"));
	let copies = launch_in(&original, original_tool, old, Mode::Batch, driver, |dir| {
		if let Some(warning) = session_result(dir, "reconstruct")? {
			bail!("{warning}");
		}
		inputs(target, |kind, name| native_input(dir, native.path(), kind, name))
	})
	.context("reconstructing the pinned design")?;

	let mut driver = script::setup(target, new)?;
	script::export_lists(&mut driver, &copies)?;
	driver.push_str(include_str!("upgrade.tcl"));
	let warning = launch_in(&migration, tool, new, Mode::Batch, driver, |dir| {
		let mut warning = session_result(dir, "migrate")?;
		if warning.is_none() && dir.join("critical.txt").try_exists()? {
			warning = Some("Vivado reported critical warnings during migration".into());
		}
		for report in ["before.rpt", "after.rpt"] {
			verify_file(dir, report, b"")?;
		}
		for (kind, names) in [("ip", &target.ip), ("bd", &target.bd)] {
			for name in names {
				verify_file(dir, &format!("candidates/{kind}/{name}.tcl"), b"")?;
			}
		}
		Ok(warning)
	})
	.context("migrating native copies")?;
	native.close().context("removing temporary upgrade inputs")?;
	Ok(warning)
}

/// Prepare a new target's exports for manual review. Only a strict synthesis
/// with the requested release can publish the review directory. An RTL-only
/// target has no native artefacts to migrate, but can still test the new pin.
pub(crate) fn upgrade(project: &Project, target: Option<&str>, profile: Option<&str>, new: &str) -> Result<()>
{
	let (name, target, old) = super::select(project, target)?;
	ensure!(
		series(new)? > series(old)?,
		"expected a newer Vivado release series than {old}, got {new}"
	);
	let exports = target.exports(project)?;
	let native = !exports.ips.is_empty() || !exports.blocks.is_empty();
	let output = project.root.join(".shiran");
	fs::create_dir_all(&output)?;
	let workspace = tempfile::Builder::new().prefix("upgrade-").tempdir_in(output)?;
	let staging = workspace.path().join("migration/candidates");
	let replacement = inputs(target, |kind, name| Ok(staging.join(kind).join(format!("{name}.tcl"))))?;
	let script = script::generate(project, target, profile, Goal::Synth, new, None, &replacement)
		.with_context(|| format!("planning target '{name}'"))?;
	println!(
		"PLAN  {name} ({}, profile: {}): {old} -> {new}",
		target.part,
		profile.unwrap_or("none")
	);
	let tool = project.local.vivado(new, true)?;
	let dir = workspace.keep();
	let warning = if native {
		let original = project.local.vivado(old, false)?;
		migrate(&dir, target, old, new, &original, &tool, &exports)?
	} else {
		None
	};

	let synth = dir.join("synth");
	fs::create_dir(&synth)?;
	launch_in(&synth, &tool, new, Mode::Batch, script, |dir| {
		super::verify(dir, Goal::Synth, target, new)
	})
	.context("clean synthesis with the requested release")?;
	if let Some(warning) = warning {
		bail!(
			"clean synthesis succeeded but migration needs intervention: {warning}; see {}",
			dir.join("migration/vivado.log").display()
		);
	}

	if native {
		let review = dir.join("review");
		fs::rename(&staging, &review)?;
		for (kind, entries) in [("ip", exports.ips), ("bd", exports.blocks)] {
			for (module, original) in entries {
				let candidate = review.join(kind).join(format!("{module}.tcl"));
				println!("REVIEW  {} against {}", candidate.display(), original.display());
			}
		}
	}
	println!("PASS  {name} [upgrade: synthesis only]. No inputs changed.");
	println!("Review all affected targets before changing the project-wide vivado pin to \"{new}\".");
	Ok(())
}
