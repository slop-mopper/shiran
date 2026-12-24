// mod.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Machine-specific launcher selection. Discovery never changes a build's search path.

mod config;
mod discover;
mod libraries;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
pub(crate) use config::Local;
pub(crate) use discover::discover;

use crate::manifest::Project;
use crate::process;

const LOADER_VARIABLES: [&str; 2] = ["LD_PRELOAD", "LD_LIBRARY_PATH"];

impl Local
{
	/// Resolve just one simulator. Machine settings never select a test backend.
	pub(crate) fn simulator(&self, name: &str) -> Result<Launcher>
	{
		let variable = match name {
			"nvc" => "SHIRAN_NVC",
			"ghdl" => "SHIRAN_GHDL",
			_ => anyhow::bail!("unknown standalone simulator '{name}'"),
		};
		let binary = format!("{name}{}", std::env::consts::EXE_SUFFIX);
		let (path, origin) = process::resolve_executable(&binary, variable, self.simulator_path(name))?;
		Ok(Launcher {
			path,
			origin: origin.to_owned(),
			env: BTreeMap::new(),
			libraries: None,
		})
	}

	fn vendor(&self, pin: &str, file: &str, variable: &str, configured: Option<(&str, PathBuf)>) -> Result<Launcher>
	{
		let (path, origin) = process::resolve_executable(file, variable, configured)?;
		let env = self
			.environment(pin)
			.into_iter()
			.map(|(key, (_, value))| (key, value.to_owned()))
			.collect();
		Ok(Launcher { path, origin: origin.to_owned(), env, libraries: None })
	}

	/// Look up an installation without staging libraries for `tools list`
	/// or a Vitis sibling search.
	fn find_vivado(&self, pin: &str, upgrade: bool) -> Result<Launcher>
	{
		let variable = if upgrade {
			"SHIRAN_VIVADO_UPGRADE"
		} else {
			"SHIRAN_VIVADO"
		};
		let file = vendor_file("vivado");
		let configured = self.vivado_root(pin).map(|(origin, root)| (origin, root.join("bin").join(&file)));
		self.vendor(pin, &file, variable, configured)
	}

	/// Prepare only the selected release's libraries for a Vivado invocation.
	pub(crate) fn vivado(&self, pin: &str, upgrade: bool) -> Result<Launcher>
	{
		let mut launcher = self.find_vivado(pin, upgrade)?;
		if let Some((origin, files)) = self.library_files(pin) {
			launcher.libraries = files.stage().with_context(|| format!("Vivado {pin} library_files [{origin}]"))?;
		}
		Ok(launcher)
	}

	/// Prefer an explicit Vitis root, then a sibling of the selected Vivado.
	/// The software tool still has to report the expected release series.
	pub(crate) fn vitis(&self, pin: &str, name: &str, variable: &str) -> Result<Launcher>
	{
		let file = vendor_file(name);
		let configured = if let Some((origin, root)) = self.vitis_root(pin) {
			Some((origin, root.join("bin").join(&file)))
		} else if std::env::var_os(variable).is_some() {
			None
		} else {
			// Vivado is only a hint here: flash-targets can run with Vitis alone.
			self.find_vivado(pin, false)
				.ok()
				.and_then(|vivado| sibling_vitis_root(&vivado.path))
				.map(|root| root.join("bin").join(&file))
				.filter(|path| path.is_file())
				.map(|path| ("beside Vivado", path))
		};
		self.vendor(pin, &file, variable, configured)
	}
}

fn vendor_file(name: &str) -> String
{
	format!("{name}{}", if cfg!(windows) { ".bat" } else { "" })
}

/// Classic uses Vivado/RELEASE alongside Vitis/RELEASE; newer installations
/// put Vivado and Vitis directly under a shared release directory.
fn sibling_vitis_root(launcher: &Path) -> Option<PathBuf>
{
	let root = launcher.parent()?.parent()?;
	if root.ends_with("Vivado") {
		Some(root.with_file_name("Vitis"))
	} else if root.parent()?.ends_with("Vivado") {
		Some(root.parent()?.with_file_name("Vitis").join(root.file_name()?))
	} else {
		None
	}
}

/// A launcher and its release-specific child environment. Never mutate the
/// runner's environment: upgrade can use two releases in the same process.
pub(crate) struct Launcher
{
	pub path: PathBuf,
	/// Configuration file, override variable or search rule that selected this launcher.
	pub origin: String,
	env: BTreeMap<String, String>,
	libraries: Option<tempfile::TempDir>,
}

impl Launcher
{
	/// Use this installation's settings for one of its associated tools.
	pub(crate) fn companion(&self, path: PathBuf) -> Self
	{
		Self {
			path,
			origin: self.origin.clone(),
			env: self.env.clone(),
			libraries: None,
		}
	}

	/// Start with the inherited environment and apply only this release's settings.
	pub(crate) fn command(&self) -> Command
	{
		let mut command = Command::new(&self.path);
		command.envs(&self.env);
		command
	}

	/// Vivado-specific loader overrides take precedence over local settings.
	pub(crate) fn vivado_command(&self) -> Command
	{
		let mut command = self.command();
		for variable in LOADER_VARIABLES {
			if let Some(value) = std::env::var_os(format!("SHIRAN_VIVADO_{variable}")) {
				command.env(variable, value);
			}
		}
		if let Some(dir) = &self.libraries {
			libraries::prepend(&mut command, dir.path());
		}
		command
	}

	/// XSim's own banner omits hotfix suffixes. Query its adjacent Vivado instead.
	pub(crate) fn check_vivado(&self, expected: &str, dir: &Path, stage: &str) -> Result<()>
	{
		let mut command = self.vivado_command();
		command.arg("-version");
		let banner = process::capture(command, dir, stage, Duration::from_secs(30))?;
		let actual = banner
			.lines()
			.find_map(|line| {
				let mut words = line.split_whitespace();
				if words.next()?.eq_ignore_ascii_case("vivado") {
					return words.next()?.strip_prefix('v');
				}
				None
			})
			.with_context(|| format!("cannot identify Vivado release from {}", self.path.display()))?;
		println!("TOOL  Vivado {actual} ({}) [{}]", self.path.display(), self.origin);
		ensure!(actual == expected, "expected Vivado {expected}, found {actual}");
		Ok(())
	}
}

/// Show the paths that selection resolves, without validating banners or launching tools.
pub(crate) fn list(project: &Project, global: bool) -> Result<()>
{
	let local = Local::load(&project.root, global)?;
	local.describe(|_| true);
	let show = |name: &str, result: Result<Launcher>| match result {
		Ok(tool) => println!("{name}: {} [{}]", tool.path.display(), tool.origin),
		Err(error) => println!("{name}: unavailable ({error})"),
	};
	if let Some(pin) = &project.vivado {
		println!("Required release: {pin}");
		show("Vivado", local.find_vivado(pin, false));
		show("Vitis", crate::vitis::launcher(&local, pin));
	}
	for name in ["nvc", "ghdl"] {
		show(name, local.simulator(name));
	}
	Ok(())
}

/// Probe only the project's declared build and test chains in temporary storage.
pub(crate) fn doctor(project: &Project) -> Result<()>
{
	crate::inspect::check(project)?;
	project.local.describe(|pin| project.vivado.as_deref() == Some(pin));
	let scratch = tempfile::Builder::new()
		.prefix("shiran-doctor-")
		.tempdir()
		.context("check TMPDIR or TEMP")?;
	// Preserve logs referenced by failed commands, but leave no files after success.
	let result = probe(project, scratch.path());
	if result.is_err()
		&& fs::read_dir(scratch.path())?
			.any(|entry| entry.is_ok_and(|entry| entry.path().extension().is_some_and(|ext| ext == "log")))
	{
		eprintln!("Diagnostic logs: {}", scratch.keep().display());
	}
	result
}

fn probe(project: &Project, dir: &Path) -> Result<()>
{
	let checked_vivado = crate::sim::doctor(project, dir)?;
	if !checked_vivado && !project.targets.is_empty() {
		let pin = project.vivado.as_deref().context("missing Vivado pin")?;
		project.local.vivado(pin, false)?.check_vivado(pin, dir, "vivado-version")?;
	}
	if !project.domains.is_empty() {
		crate::vitis::doctor(project, dir)?;
	}
	println!("Project tool checks passed.");
	Ok(())
}
