// fingerprint.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Content identities for complete VHDL analysis plans and their artefacts.

use std::env;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use blake3::Hash;
use blake3::Hasher;

use super::Job;
use super::Simulator;
use super::process;

/// Frame variable-length fields so paths and arguments cannot run together.
fn field(hash: &mut Hasher, bytes: &[u8])
{
	hash.update(&(bytes.len() as u64).to_le_bytes());
	hash.update(bytes);
}

/// Stream potentially large HDL sources or compiled objects.
pub(super) fn file(path: &Path) -> Result<Hash>
{
	let file = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
	let mut hash = Hasher::new();
	hash.update_reader(file).with_context(|| format!("reading {}", path.display()))?;
	Ok(hash.finalize())
}

/// Hash names as well as contents, independent of filesystem enumeration order.
/// Reject links and special files instead of following them out of the tree.
pub(super) fn tree(path: &Path) -> Result<Hash>
{
	let kind = path.symlink_metadata()?.file_type();
	if kind.is_file() {
		return file(path);
	}
	ensure!(kind.is_dir(), "unsupported cache input: {}", path.display());

	let mut entries = fs::read_dir(path)?.collect::<std::io::Result<Vec<_>>>()?;
	entries.sort_by_key(|entry| entry.file_name());
	let mut hash = Hasher::new_derive_key("shiran directory v1");
	for entry in entries {
		field(&mut hash, entry.file_name().as_encoded_bytes());
		hash.update(tree(&entry.path())?.as_bytes());
	}
	Ok(hash.finalize())
}

/// Include both the path passed to the launcher and its resolved destination.
fn dependency(hash: &mut Hasher, path: &Path) -> Result<()>
{
	ensure!(path.is_absolute(), "expected absolute cache input: {}", path.display());
	let resolved = path.canonicalize().with_context(|| format!("resolving {}", path.display()))?;
	field(hash, path.as_os_str().as_encoded_bytes());
	field(hash, resolved.as_os_str().as_encoded_bytes());
	hash.update(tree(&resolved)?.as_bytes());
	Ok(())
}

/// Discover installed VHDL libraries and GHDL's separate analysis executable.
/// An unknown layout disables persistence, not simulation.
fn installation(hash: &mut Hasher, tool: Simulator, executable: &Path, run: &Path) -> Result<()>
{
	let mut command = Command::new(executable);
	let heading = match tool {
		Simulator::Nvc => {
			command.arg("--help");
			"Library search paths:"
		}
		Simulator::Ghdl => {
			command.args(["--disp-config", "--std=08"]);
			"default library paths:"
		}
	};
	let config = process::configuration(command, run, tool.name())?;
	field(hash, config.as_bytes());

	if tool == Simulator::Ghdl {
		for compiler in config.lines().filter_map(|line| line.strip_prefix("compiler path:")) {
			dependency(hash, Path::new(compiler.trim()))?;
		}
	}

	let mut lines = config.lines();
	lines.find(|line| line.trim() == heading).context("unknown library configuration")?;
	let mut found = false;
	for line in lines.map(str::trim).take_while(|line| !line.is_empty()) {
		let path = Path::new(line);
		// NVC lists a user library directory even before it exists.
		if tool == Simulator::Nvc && path.is_absolute() && !path.try_exists()? {
			field(hash, b"absent");
			continue;
		}
		ensure!(path.is_dir(), "missing library directory: {}", path.display());
		dependency(hash, path)?;
		found = true;
	}
	ensure!(found, "no installed libraries identified");
	Ok(())
}

/// Resolve once per simulator and invocation. The environment is hashed in
/// memory only: never write variable names or values into cache metadata.
pub(super) fn tool(tool: Simulator, executable: &Path, run: &Path) -> Result<Hash>
{
	let mut hash = Hasher::new_derive_key("shiran VHDL tool v1");
	for value in [
		env!("CARGO_PKG_VERSION"),
		env::consts::OS,
		env::consts::ARCH,
		tool.name(),
	] {
		field(&mut hash, value.as_bytes());
	}

	let mut environment: Vec<_> = env::vars_os().collect();
	environment.sort();
	hash.update(&(environment.len() as u64).to_le_bytes());
	for (name, value) in environment {
		field(&mut hash, name.as_encoded_bytes());
		field(&mut hash, value.as_encoded_bytes());
	}

	dependency(&mut hash, executable)?;
	let banner = run.join(format!("{}-version.log", tool.name()));
	hash.update(file(&banner)?.as_bytes());

	// A script can select another binary or read options from other files.
	// Require the operator to identify its inputs rather than guessing.
	let variable = format!("SHIRAN_{}_CACHE_INPUTS", tool.name().to_ascii_uppercase());
	if let Some(paths) = env::var_os(&variable) {
		for path in env::split_paths(&paths) {
			dependency(&mut hash, &path)?;
		}
	} else {
		let mut magic = [0; 2];
		fs::File::open(executable)?.read_exact(&mut magic)?;
		ensure!(magic != *b"#!", "script launcher: declare its inputs in {variable}");
	}

	installation(&mut hash, tool, executable, run)?;
	Ok(hash.finalize())
}

/// Use the actual ordered analysis arguments, including standard, logical
/// libraries and absolute source paths. No elaboration or run options enter.
pub(super) fn analysis(tool: Simulator, identity: Hash, executable: &Path, job: &Job<'_>, contents: &[Hash]) -> Hash
{
	let mut hash = Hasher::new_derive_key("shiran VHDL analysis v1");
	hash.update(identity.as_bytes());
	hash.update(&job.options.wall.as_nanos().to_le_bytes());
	for (source, digest) in job.plan.files.iter().zip(contents) {
		let command = tool.analyse(executable, source);
		let args = command.get_args();
		hash.update(&(args.len() as u64).to_le_bytes());
		for arg in args {
			field(&mut hash, arg.as_encoded_bytes());
		}
		hash.update(digest.as_bytes());
	}
	hash.finalize()
}
