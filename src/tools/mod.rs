// mod.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Checkout-specific launcher selection. Discovery never changes a build's search path.

mod discover;

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
pub(crate) use discover::discover;
use serde::Deserialize;

use crate::manifest::Project;
use crate::process;

const FILE: &str = "shiran.local.toml";

/// Optional settings beside the canonical root manifest, not a manifest fragment.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Local
{
	vivado: BTreeMap<String, Installation>,
	simulators: Simulators,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Installation
{
	path: PathBuf,
	vitis: Option<PathBuf>,
	#[serde(default)]
	env: BTreeMap<String, String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Simulators
{
	nvc: Option<PathBuf>,
	ghdl: Option<PathBuf>,
}

impl Local
{
	/// Read exactly one optional file. A missing file retains PATH-based operation.
	pub(crate) fn load(root: &Path) -> Result<Self>
	{
		let path = root.join(FILE);
		let text = match fs::read_to_string(&path) {
			Ok(text) => text,
			Err(error) if error.kind() == ErrorKind::NotFound && !path.is_symlink() => return Ok(Self::default()),
			Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
		};
		Self::parse(&text).with_context(|| format!("loading {}", path.display()))
	}

	fn parse(text: &str) -> Result<Self>
	{
		let local: Self = toml::from_str(text)?;
		let absolute = |path: &Path| {
			ensure!(path.is_absolute(), "expected an absolute path: {}", path.display());
			Ok(())
		};
		for path in [&local.simulators.nvc, &local.simulators.ghdl].into_iter().flatten() {
			absolute(path)?;
		}
		for (pin, installation) in &local.vivado {
			ensure!(!pin.is_empty() && pin.trim() == pin, "invalid Vivado release '{pin}'");
			absolute(&installation.path)?;
			if let Some(root) = &installation.vitis {
				absolute(root)?;
			}
			for (key, value) in &installation.env {
				ensure!(
					!key.is_empty()
						&& !key.contains(['=', '\0'])
						&& !key.to_ascii_uppercase().starts_with("SHIRAN_")
						&& !value.contains('\0'),
					"invalid or reserved environment setting '{key}' for {pin}"
				);
			}
		}
		Ok(local)
	}

	/// Resolve just one simulator. Local settings never select a test backend.
	pub(crate) fn simulator(&self, name: &str) -> Result<Launcher>
	{
		let (variable, path) = match name {
			"nvc" => ("SHIRAN_NVC", &self.simulators.nvc),
			"ghdl" => ("SHIRAN_GHDL", &self.simulators.ghdl),
			_ => anyhow::bail!("unknown standalone simulator '{name}'"),
		};
		let binary = format!("{name}{}", std::env::consts::EXE_SUFFIX);
		Ok(Launcher::new(
			process::executable(&binary, variable, path.as_deref())?,
			None,
		))
	}

	/// Resolve the exact pin, keeping the upgrade destination's override separate.
	pub(crate) fn vivado(&self, pin: &str, upgrade: bool) -> Result<Launcher>
	{
		let variable = if upgrade {
			"SHIRAN_VIVADO_UPGRADE"
		} else {
			"SHIRAN_VIVADO"
		};
		let file = vendor_file("vivado");
		let installation = self.vivado.get(pin);
		let configured = installation.map(|entry| entry.path.join("bin").join(&file));
		let path = process::executable(&file, variable, configured.as_deref())?;
		Ok(Launcher::new(path, installation))
	}

	/// Prefer an explicit Vitis root, then a sibling of the selected Vivado.
	/// The software tool still has to report the expected release series.
	pub(crate) fn vitis(&self, pin: &str, name: &str, variable: &str) -> Result<Launcher>
	{
		let file = vendor_file(name);
		let installation = self.vivado.get(pin);
		let configured = if let Some(root) = installation.and_then(|entry| entry.vitis.as_ref()) {
			Some(root.join("bin").join(&file))
		} else if std::env::var_os(variable).is_some() {
			None
		} else {
			// Vivado is only a hint here: flash-targets can run with Vitis alone.
			self.vivado(pin, false)
				.ok()
				.and_then(|vivado| vitis_root(&vivado.path))
				.map(|root| root.join("bin").join(&file))
				.filter(|path| path.is_file())
		};
		let path = process::executable(&file, variable, configured.as_deref())?;
		Ok(Launcher::new(path, installation))
	}
}

fn vendor_file(name: &str) -> String
{
	format!("{name}{}", if cfg!(windows) { ".bat" } else { "" })
}

/// Classic uses Vivado/RELEASE alongside Vitis/RELEASE; newer installations
/// put Vivado and Vitis directly under a shared release directory.
fn vitis_root(launcher: &Path) -> Option<PathBuf>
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
	env: BTreeMap<String, String>,
}

impl Launcher
{
	fn new(path: PathBuf, installation: Option<&Installation>) -> Self
	{
		Self {
			path,
			env: installation.map(|entry| entry.env.clone()).unwrap_or_default(),
		}
	}

	/// Use this installation's settings for one of its associated tools.
	pub(crate) fn companion(&self, path: PathBuf) -> Self
	{
		Self { path, env: self.env.clone() }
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
		for variable in ["LD_PRELOAD", "LD_LIBRARY_PATH"] {
			if let Some(value) = std::env::var_os(format!("SHIRAN_VIVADO_{variable}")) {
				command.env(variable, value);
			}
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
		println!("TOOL  Vivado {actual} ({})", self.path.display());
		ensure!(actual == expected, "expected Vivado {expected}, found {actual}");
		Ok(())
	}
}

/// Show the paths that selection resolves, without validating banners or launching tools.
pub(crate) fn list(project: &Project) -> Result<()>
{
	let local = Local::load(&project.root)?;
	let path = project.root.join(FILE);
	let state = if path.is_file() { "" } else { " (not present)" };
	println!("Local configuration: {}{state}", path.display());
	for (pin, entry) in &local.vivado {
		println!("Configured Vivado {pin}: {}", entry.path.display());
		if let Some(root) = &entry.vitis {
			println!("  Vitis: {}", root.display());
		}
	}
	let show = |name: &str, result: Result<PathBuf>| match result {
		Ok(path) => println!("{name}: {}", path.display()),
		Err(error) => println!("{name}: unavailable ({error})"),
	};
	if let Some(pin) = &project.vivado {
		println!("Required release: {pin}");
		show("Vivado", local.vivado(pin, false).map(|tool| tool.path));
		show("Vitis", crate::vitis::launcher(&local, pin).map(|tool| tool.path));
	}
	for name in ["nvc", "ghdl"] {
		show(name, local.simulator(name).map(|tool| tool.path));
	}
	Ok(())
}

/// Probe only the project's declared build and test chains in temporary storage.
pub(crate) fn doctor(project: &Project) -> Result<()>
{
	crate::inspect::check(project)?;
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
