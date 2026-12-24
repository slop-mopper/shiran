// libraries.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Expose selected Linux libraries to Vivado without adding their entire
//! installation directories to the dynamic loader's search path.

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use serde::Deserialize;
use tempfile::TempDir;

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Entry
{
	Path(PathBuf),
	Named
	{
		source: PathBuf,
		target: String,
	},
}

/// A validated set of link names and absolute sources for one release.
#[derive(Deserialize)]
#[serde(try_from = "Vec<Entry>")]
pub(super) struct LibraryFiles
{
	pub(super) links: BTreeMap<String, PathBuf>,
}

impl TryFrom<Vec<Entry>> for LibraryFiles
{
	type Error = anyhow::Error;

	fn try_from(entries: Vec<Entry>) -> Result<Self>
	{
		ensure!(
			cfg!(target_os = "linux") || entries.is_empty(),
			"library_files requires Linux"
		);
		let mut links = BTreeMap::new();
		for entry in entries {
			let (source, target) = match entry {
				Entry::Path(source) => {
					let name = source
						.file_name()
						.and_then(|s| s.to_str())
						.context("missing library filename")?
						.to_owned();
					(source, name)
				}
				Entry::Named { source, target } => (source, target),
			};
			ensure!(
				source.is_absolute() && !source.as_os_str().as_encoded_bytes().contains(&0),
				"expected an absolute path for library source: {}",
				source.display()
			);
			// Check the original spelling: Path::components normalises away
			// trailing separators and internal `.` components.
			ensure!(
				!matches!(target.as_str(), "" | "." | "..") && !target.contains(['/', '\\', '\0']),
				"expected a single filename for library target: {target:?}"
			);
			ensure!(!links.contains_key(&target), "duplicate library target '{target}'");
			links.insert(target, source);
		}
		Ok(Self { links })
	}
}

impl LibraryFiles
{
	/// Check files only for a selected Vivado launch. The launcher owns the
	/// directory so the links survive through GUI sessions and subprocesses.
	pub(super) fn stage(&self) -> Result<Option<TempDir>>
	{
		if self.links.is_empty() {
			return Ok(None);
		}
		#[cfg(not(target_os = "linux"))]
		anyhow::bail!("library_files requires Linux");

		#[cfg(target_os = "linux")]
		{
			use std::fs;
			use std::os::unix::fs::PermissionsExt;
			use std::os::unix::fs::symlink;

			let dir = tempfile::Builder::new()
				.prefix("shiran-libs-")
				.permissions(fs::Permissions::from_mode(0o700))
				.tempdir()
				.context("creating a private library directory; check TMPDIR")?;
			// glibc accepts both separators and expands dynamic string tokens.
			// Never accidentally expose another directory via the temporary path.
			let path = dir.path().as_os_str().as_encoded_bytes();
			ensure!(
				dir.path().is_absolute() && !path.iter().any(|b| matches!(b, b':' | b';' | b'$')),
				"library_files requires an absolute temporary directory without ':', ';' or '$'; check TMPDIR"
			);
			for (name, source) in &self.links {
				let metadata = fs::metadata(source)
					.with_context(|| format!("checking library '{name}' from {}", source.display()))?;
				ensure!(metadata.is_file(), "expected a library file: {}", source.display());
				symlink(source, dir.path().join(name))
					.with_context(|| format!("linking library '{name}' to {}", source.display()))?;
			}
			Ok(Some(dir))
		}
	}
}

/// Prepend to the effective path after applying checkout and one-off
/// overrides. An empty element would put the current directory on the path.
pub(super) fn prepend(command: &mut Command, directory: &Path)
{
	const KEY: &str = "LD_LIBRARY_PATH";
	let base = command
		.get_envs()
		.find(|(key, _)| *key == KEY)
		.and_then(|(_, value)| value.map(ToOwned::to_owned))
		.or_else(|| std::env::var_os(KEY));
	let mut path = directory.as_os_str().to_owned();
	if let Some(base) = base.filter(|value| !value.is_empty()) {
		path.push(":");
		path.push(base);
	}
	command.env(KEY, path);
}
