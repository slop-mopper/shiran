// cache.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Project-local cache of immutable, pre-elaboration library trees.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use blake3::Hash;

use super::Job;
use super::Simulator;
use super::fingerprint;

/// A simulator whose installation could be identified for this invocation.
pub(super) struct Cache
{
	root: PathBuf,
	tool: Simulator,
	identity: Hash,
}

impl Cache
{
	/// Failure to identify the tool or create a local cache is non-fatal.
	pub(super) fn open(tool: Simulator, executable: &Path, output: &Path, run: &Path) -> Result<Self>
	{
		let identity = fingerprint::tool(tool, executable, run)?;
		let mut root = output.to_owned();
		for name in ["cache", "v1"] {
			root.push(name);
			fs::create_dir_all(&root)?;
			ensure!(
				root.symlink_metadata()?.is_dir(),
				"not a cache directory: {}",
				root.display()
			);
		}
		Ok(Self { root, tool, identity })
	}

	/// Address a whole plan, never an individual unit or an earlier generation.
	pub(super) fn entry(&self, executable: &Path, job: &Job<'_>, contents: &[Hash]) -> Entry
	{
		let key = fingerprint::analysis(self.tool, self.identity, executable, job, contents);
		Entry { path: self.root.join(key.to_hex().as_str()), key }
	}
}

/// One content-addressed directory, shared by concurrent invocations.
pub(super) struct Entry
{
	path: PathBuf,
	key: Hash,
}

impl Entry
{
	/// Bind the copied tree to this key so even a misplaced image is a miss.
	fn digest(&self, image: &Path) -> Result<Hash>
	{
		Ok(blake3::keyed_hash(
			self.key.as_bytes(),
			fingerprint::tree(image)?.as_bytes(),
		))
	}

	/// Install a verified private copy or leave the work path absent.
	pub(super) fn restore(&self, work: &Path) -> Result<bool>
	{
		match self.path.symlink_metadata() {
			Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
			Ok(meta) => ensure!(meta.is_dir(), "not a cache directory: {}", self.path.display()),
			Err(error) => return Err(error.into()),
		}

		let staging = tempfile::tempdir_in(work.parent().context("missing run directory")?)?;
		if let Err(error) = self.copy_verified(staging.path()) {
			// Move a broken entry out of the lookup path without ever editing
			// it in place. Never follow or recursively delete suspect inputs.
			let quarantine = tempfile::Builder::new()
				.prefix("invalid-")
				.tempdir_in(self.path.parent().context("missing cache root")?)?;
			fs::rename(&self.path, quarantine.path().join("entry"))?;
			let path = quarantine.keep();
			return Err(error.context(format!("invalid cache entry moved to {}", path.display())));
		}

		fs::rename(staging.path(), work)?;
		Ok(true)
	}

	fn copy_verified(&self, destination: &Path) -> Result<()>
	{
		let digest = self.path.join("digest");
		let meta = digest.symlink_metadata()?;
		ensure!(meta.is_file() && meta.len() == 32, "invalid digest");
		let expected = fs::read(digest)?;
		copy_tree(&self.path.join("image"), destination)?;
		ensure!(
			self.digest(destination)?.as_bytes() == expected.as_slice(),
			"analysis checksum mismatch"
		);
		Ok(())
	}

	/// Rename a complete sibling directory into place. If another writer
	/// finished first, discard our private staging directory, never merge.
	pub(super) fn publish(&self, work: &Path) -> Result<()>
	{
		let staging = tempfile::tempdir_in(self.path.parent().context("missing cache root")?)?;
		let image = staging.path().join("image");
		fs::create_dir(&image)?;
		copy_tree(work, &image)?;
		fs::write(staging.path().join("digest"), self.digest(&image)?.as_bytes())?;

		match fs::rename(staging.path(), &self.path) {
			Ok(()) => Ok(()),
			Err(_) if self.path.is_dir() => Ok(()),
			Err(error) => Err(error.into()),
		}
	}
}

/// Hard links would expose the template to writes during elaboration.
/// Copy ordinary artefacts and stage logs only, without following links.
pub(super) fn copy_tree(source: &Path, destination: &Path) -> Result<()>
{
	ensure!(
		source.symlink_metadata()?.is_dir(),
		"expected directory: {}",
		source.display()
	);
	for entry in fs::read_dir(source)? {
		let entry = entry?;
		let target = destination.join(entry.file_name());
		let kind = entry.file_type()?;
		if kind.is_dir() {
			fs::create_dir(&target)?;
			copy_tree(&entry.path(), &target)?;
		} else {
			ensure!(
				kind.is_file(),
				"unsupported analysis artefact: {}",
				entry.path().display()
			);
			fs::copy(entry.path(), &target).with_context(|| format!("copying {}", target.display()))?;
		}
	}
	Ok(())
}
