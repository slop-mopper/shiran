// discover.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Bounded filesystem discovery, separate from tool selection and version checks.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Result;
use anyhow::ensure;

use super::vendor_file;
use crate::process;

/// List candidate launchers without running files found in arbitrary directories.
/// Directories named after releases are hints, never evidence of a version.
pub(crate) fn discover(mut roots: Vec<PathBuf>) -> Result<()>
{
	let mut bins = BTreeSet::new();
	for directory in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
		if !directory.as_os_str().is_empty() {
			bins.insert(std::path::absolute(directory)?);
		}
	}
	if roots.is_empty() {
		let defaults = if cfg!(windows) {
			["C:/Xilinx", "C:/AMD", "C:/AMDDesignTools"]
		} else {
			["/opt/Xilinx", "/opt/AMD", "/opt/vivado"]
		};
		roots.extend(defaults.into_iter().map(PathBuf::from).filter(|root| root.is_dir()));
	}
	for root in roots {
		ensure!(root.is_dir(), "not an installation directory: {}", root.display());
		let root = std::path::absolute(root)?;
		bins.insert(root.clone());
		locations(&root, &mut bins);
		for release in releases(&root) {
			locations(&release, &mut bins);
		}
	}

	for name in ["vivado", "xsct", "vitis", "bootgen", "program_flash", "nvc", "ghdl"] {
		let file = match name {
			"nvc" | "ghdl" => format!("{name}{}", env::consts::EXE_SUFFIX),
			_ => vendor_file(name),
		};
		for dir in &bins {
			let path = dir.join(&file);
			if process::runnable(&path) {
				println!("{name}\t{}", path.display());
			}
		}
	}
	Ok(())
}

fn locations(root: &Path, bins: &mut BTreeSet<PathBuf>)
{
	bins.insert(root.join("bin"));
	for product in ["Vivado", "Vitis"] {
		let directory = root.join(product);
		bins.insert(directory.join("bin"));
		for release in releases(&directory) {
			bins.insert(release.join("bin"));
		}
	}
}

fn releases(root: &Path) -> impl Iterator<Item = PathBuf>
{
	fs::read_dir(root).into_iter().flatten().flatten().filter_map(|entry| {
		let name = entry.file_name();
		let (year, _) = name.to_str()?.split_once('.')?;
		(year.len() == 4 && year.bytes().all(|byte| byte.is_ascii_digit())).then(|| entry.path())
	})
}
