// config.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Machine settings are separate from the design. Keep the two files distinct
//! so diagnostics can identify the source of each effective setting.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use serde::Deserialize;

use super::libraries::LibraryFiles;

const CHECKOUT: &str = "shiran.local.toml";

/// Only use absolute bases. In particular, an empty or relative XDG path
/// must not turn the working directory into a trusted configuration root.
fn global_path() -> Option<PathBuf>
{
	let absolute = |name| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
	#[cfg(windows)]
	let base = absolute("APPDATA");
	#[cfg(not(windows))]
	let base = absolute("XDG_CONFIG_HOME").or_else(|| absolute("HOME").map(|home| home.join(".config")));
	Some(base?.join("shiran/config.toml"))
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings
{
	vivado: BTreeMap<String, Installation>,
	simulators: Simulators,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Installation
{
	path: Option<PathBuf>,
	vitis: Option<PathBuf>,
	library_files: Option<LibraryFiles>,
	#[serde(default)]
	env: BTreeMap<String, String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Simulators
{
	nvc: Option<PathBuf>,
	ghdl: Option<PathBuf>,
}

impl Settings
{
	fn parse(text: &str) -> Result<Self>
	{
		let settings: Self = toml::from_str(text)?;
		let absolute = |path: &Path| {
			ensure!(path.is_absolute(), "expected an absolute path: {}", path.display());
			Ok(())
		};
		for path in [&settings.simulators.nvc, &settings.simulators.ghdl].into_iter().flatten() {
			absolute(path)?;
		}
		for (pin, installation) in &settings.vivado {
			ensure!(!pin.is_empty() && pin.trim() == pin, "invalid Vivado release '{pin}'");
			for path in [&installation.path, &installation.vitis].into_iter().flatten() {
				absolute(path)?;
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
		Ok(settings)
	}
}

struct Layer
{
	origin: &'static str,
	path: PathBuf,
	settings: Option<Settings>,
}

impl Layer
{
	fn read(origin: &'static str, path: PathBuf) -> Result<Self>
	{
		let settings = match fs::read_to_string(&path) {
			Ok(text) => Some(Settings::parse(&text).with_context(|| format!("loading {}", path.display()))?),
			Err(error) if error.kind() == ErrorKind::NotFound && !path.is_symlink() => None,
			Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
		};
		Ok(Self { origin, path, settings })
	}
}

/// Optional per-user and checkout settings, in increasing precedence order.
#[derive(Default)]
pub(crate) struct Local
{
	layers: Vec<Layer>,
}

impl Local
{
	/// Read only the per-user file (unless disabled) and the file beside
	/// the root manifest or saved XPR. Neither file is ever created.
	pub(crate) fn load(root: &Path, global: bool) -> Result<Self>
	{
		let mut layers = Vec::new();
		if global && let Some(path) = global_path() {
			layers.push(Layer::read("global config.toml", path)?);
		}
		layers.push(Layer::read(CHECKOUT, root.join(CHECKOUT))?);
		Ok(Self { layers })
	}

	fn settings(&self) -> impl DoubleEndedIterator<Item = (&'static str, &Settings)>
	{
		self.layers.iter().filter_map(|layer| Some((layer.origin, layer.settings.as_ref()?)))
	}

	fn path(&self, select: impl Fn(&Settings) -> Option<&PathBuf>) -> Option<(&'static str, PathBuf)>
	{
		self.settings()
			.rev()
			.find_map(|(origin, settings)| Some((origin, select(settings)?.clone())))
	}

	pub(super) fn simulator_path(&self, name: &str) -> Option<(&'static str, PathBuf)>
	{
		self.path(|settings| match name {
			"nvc" => settings.simulators.nvc.as_ref(),
			"ghdl" => settings.simulators.ghdl.as_ref(),
			_ => None,
		})
	}

	pub(super) fn vivado_root(&self, pin: &str) -> Option<(&'static str, PathBuf)>
	{
		self.path(|settings| settings.vivado.get(pin)?.path.as_ref())
	}

	pub(super) fn vitis_root(&self, pin: &str) -> Option<(&'static str, PathBuf)>
	{
		self.path(|settings| settings.vivado.get(pin)?.vitis.as_ref())
	}

	/// The checkout can replace the entire list, including with an empty one.
	pub(super) fn library_files(&self, pin: &str) -> Option<(&'static str, &LibraryFiles)>
	{
		self.settings()
			.rev()
			.find_map(|(origin, settings)| Some((origin, settings.vivado.get(pin)?.library_files.as_ref()?)))
	}

	/// Overlay individual variables rather than replacing an entire environment.
	/// Windows treats environment names case-insensitively.
	pub(super) fn environment(&self, pin: &str) -> BTreeMap<String, (&'static str, &str)>
	{
		let mut env = BTreeMap::new();
		for (origin, settings) in self.settings() {
			if let Some(installation) = settings.vivado.get(pin) {
				for (key, value) in &installation.env {
					let key = if cfg!(windows) {
						key.to_ascii_uppercase()
					} else {
						key.clone()
					};
					env.insert(key, (origin, value.as_str()));
				}
			}
		}
		env
	}

	/// Explain configuration without printing environment values, which
	/// may include licence credentials. Doctor only needs the project's pin.
	pub(super) fn describe(&self, include: impl Fn(&str) -> bool)
	{
		for layer in &self.layers {
			let name = if layer.origin == CHECKOUT { "Local" } else { "Global" };
			let state = if layer.settings.is_some() { "" } else { " (not present)" };
			println!("{name} configuration: {}{state}", layer.path.display());
		}
		let pins: BTreeSet<_> = self.settings().flat_map(|(_, settings)| settings.vivado.keys()).collect();
		for pin in pins {
			if !include(pin) {
				continue;
			}
			println!("Configured Vivado {pin}:");
			if let Some((origin, path)) = self.vivado_root(pin) {
				println!("  path: {} [{origin}]", path.display());
			}
			if let Some((origin, path)) = self.vitis_root(pin) {
				println!("  Vitis: {} [{origin}]", path.display());
			}
			if let Some((origin, files)) = self.library_files(pin) {
				for (name, source) in &files.links {
					println!("  library_files: {name} -> {} [{origin}]", source.display());
				}
			}
			for (key, (origin, _)) in self.environment(pin) {
				println!("  env.{key} [{origin}]");
			}
		}
		for variable in super::LOADER_VARIABLES {
			let key = format!("SHIRAN_VIVADO_{variable}");
			if std::env::var_os(&key).is_some() {
				println!("Vivado-only override: {variable} [{key}]");
			}
		}
	}
}
