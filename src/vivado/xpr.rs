// xpr.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Deliver an editable project, not the temporary Vivado session that created it.

mod import;
mod inputs;
mod inventory;

use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
pub(crate) use import::import_xpr;
pub(super) use inputs::stage_file;
pub(super) use inputs::stage_hdl;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::Goal;
use super::Mode;
use super::script;
use crate::manifest::Project;

/// Create and reopen a standalone project before publishing a new directory
/// or ZIP. The optional destination is relative to the caller, not the manifest.
pub(crate) fn export_xpr(
	project: &Project,
	target: Option<&str>,
	profile: Option<&str>,
	output: Option<&Path>,
	zip: bool,
) -> Result<()>
{
	let (name, target, release) = super::select(project, target)?;
	if let Some(path) = output {
		check_destination(path)?;
	}
	let workspace = tempfile::Builder::new().prefix("shiran-xpr-").tempdir()?;
	let goal = Goal::ExportXpr;
	let script = script::generate(
		project,
		target,
		profile,
		goal,
		release,
		Some(workspace.path()),
		&target.exports(project)?,
	)
	.with_context(|| format!("planning target '{name}'"))?;
	println!("PLAN  {name} ({}, profile: {})", target.part, profile.unwrap_or("none"));

	super::launch(project, release, Mode::Batch, script, |dir| {
		super::verify_completion(dir, goal)?;
		let package = workspace.path().join("portable");
		super::verify_file(&package, "design.xpr", b"")?;
		let default = dir.join(if zip { "design.zip" } else { "project" });
		let path = output.unwrap_or(&default);
		publish(&package, path, zip).with_context(|| format!("writing {}", path.display()))?;
		if zip {
			println!("Archive: {}", path.display());
		} else {
			println!("Project: {}", path.join("design.xpr").display());
		}
		println!("PASS  {name} [{}]", goal.name());
		Ok(())
	})
}

fn check_destination(path: &Path) -> Result<()>
{
	ensure!(path.file_name().is_some(), "expected a new output path");
	match path.symlink_metadata() {
		Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
		Err(error) => Err(error.into()),
		Ok(_) => anyhow::bail!("output already exists: {}", path.display()),
	}
}

/// Never follow links out of the staging directory, or ship logs and generated
/// products alongside the sources. Preserve empty include directories too.
fn contents(root: &Path) -> Result<Vec<PathBuf>>
{
	let mut entries = Vec::new();
	let mut pending = vec![PathBuf::new()];
	while let Some(dir) = pending.pop() {
		for child in fs::read_dir(root.join(&dir))? {
			let child = child?;
			let path = dir.join(child.file_name());
			// Reopening also recreates design.cache and design.hw.
			if dir.as_os_str().is_empty() && !matches!(path.to_str(), Some("inputs" | "design.srcs" | "design.xpr")) {
				continue;
			}
			let kind = child.file_type()?;
			ensure!(
				kind.is_file() || kind.is_dir(),
				"invalid project entry: {}",
				path.display()
			);
			if kind.is_dir() {
				pending.push(path.clone());
			}
			entries.push(path);
		}
	}
	entries.sort();
	Ok(entries)
}

/// Stage delivery on the destination filesystem, including when the Vivado
/// scratch directory and the chosen output are on different drives.
fn publish(root: &Path, output: &Path, zip: bool) -> Result<()>
{
	let entries = contents(root)?;
	let parent = output.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or(Path::new("."));
	fs::create_dir_all(parent)?;
	if zip {
		let mut temp = tempfile::NamedTempFile::new_in(parent)?;
		let mut archive = ZipWriter::new(temp.as_file_mut());
		let options = SimpleFileOptions::default();
		for entry in entries {
			let path = root.join(&entry);
			let name = entry.to_str().context("ZIP needs UTF-8 paths")?.replace(std::path::MAIN_SEPARATOR, "/");
			if path.is_dir() {
				archive.add_directory(name, options)?;
			} else {
				archive.start_file(name, options)?;
				io::copy(&mut fs::File::open(path)?, &mut archive)?;
			}
		}
		archive.finish()?;
		temp.persist_noclobber(output)?;
	} else {
		let temp = tempfile::tempdir_in(parent)?;
		for entry in entries {
			let source = root.join(&entry);
			let dest = temp.path().join(&entry);
			if source.is_dir() {
				fs::create_dir(dest)?;
			} else {
				fs::copy(source, dest)?;
			}
		}
		check_destination(output)?;
		fs::rename(temp.path(), output)?;
	}
	Ok(())
}
