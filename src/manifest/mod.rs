// mod.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Configuration owned by one `shiran.toml`, independent of its fragments.

mod load;

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;
use serde::Deserialize;

/// A project and its direct, locally resolved dependencies.
pub(crate) struct Project
{
	pub root: PathBuf,
	/// Set once for tool operations on the root only. Never merged from dependencies.
	pub local: crate::tools::Local,
	pub vivado: Option<String>,
	pub profiles: BTreeMap<String, Profile>,
	ips: BTreeMap<String, Export>,
	blocks: BTreeMap<String, Export>,
	pub sets: BTreeMap<String, SourceSet>,
	pub tests: BTreeMap<String, Test>,
	pub targets: BTreeMap<String, Target>,
	pub domains: BTreeMap<String, Domain>,
	pub apps: BTreeMap<String, Application>,
	pub boots: BTreeMap<String, Boot>,
	pub defaults: Simulation,
	pub dependencies: BTreeMap<String, Rc<Project>>,
}

/// The same HDL may use different conditional branches in synthesis and simulation.
pub(crate) enum Selection<'a>
{
	Test(&'a Test),
	Target(&'a Target),
}

impl Project
{
	/// Select the design for `sources`, preserving its compilation context.
	pub fn select(&self, test: Option<&str>, target: Option<&str>) -> Result<Selection<'_>>
	{
		if let Some(name) = test {
			let test = self.tests.get(name).with_context(|| format!("unknown test '{name}'"))?;
			return Ok(Selection::Test(test));
		}
		if let Some(name) = target {
			let target = self.targets.get(name).with_context(|| format!("unknown target '{name}'"))?;
			return target.hdl_design(self);
		}

		let mut designs = self
			.tests
			.values()
			.map(|test| Ok(Selection::Test(test)))
			.chain(self.targets.values().map(|target| target.hdl_design(self)));
		match (designs.next(), designs.next()) {
			(Some(design), None) => design,
			(None, _) => bail!("no tests or targets defined"),
			_ => bail!("multiple designs: select --test NAME or --target NAME"),
		}
	}
}

/// One software environment on an explicit processor and hardware variant.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Domain
{
	pub target: String,
	pub profile: Option<String>,
	pub processor: String,
	pub os: String,
	#[serde(default)]
	pub bsp: toml::Table,
}

/// One C or C++ executable, with ordered inputs relative to the root manifest.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Application
{
	pub domain: String,
	pub sources: Vec<PathBuf>,
	#[serde(default)]
	pub include_dirs: Vec<PathBuf>,
	pub c_standard: Option<String>,
	pub cpp_standard: Option<String>,
	#[serde(default)]
	pub compiler_args: Vec<String>,
	#[serde(default)]
	pub linker_args: Vec<String>,
}

/// One boot image. The application selects the domain and all hardware inputs.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Boot
{
	pub app: String,
	pub fsbl: bool,
	pub bitstream: bool,
}

/// A group of files with a shared analysis context.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SourceSet
{
	pub language: Option<String>,
	pub library: Option<String>,
	pub files: Vec<String>,
	#[serde(default)]
	pub include_dirs: Vec<String>,
	#[serde(default)]
	pub defines: Vec<String>,
}

/// One entry in `sources`: a literal, glob, shorthand or explicit set reference.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum Source
{
	Text(String),
	Set
	{
		project: Option<String>,
		set: String,
	},
}

/// Inputs needed to plan a test or hardware target.
#[derive(Deserialize)]
pub(crate) struct Design
{
	pub top: String,
	pub sources: Vec<Source>,
	#[serde(default)]
	pub order: Order,
}

/// How to order the selected files after expansion.
#[derive(Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Order
{
	#[default]
	Auto,
	Explicit,
}

/// Named overrides applied only when explicitly selected for a hardware build.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile
{
	#[serde(default)]
	pub parameters: toml::Table,
	#[serde(default)]
	pub constraints: Vec<String>,
}

/// The Vivado export, not the manifest, owns the configuration of an IP or BD.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Export
{
	script: PathBuf,
}

/// Exact Vivado names and canonical script paths in the target's replay order.
pub(crate) struct Exports<'a>
{
	pub ips: Vec<(&'a str, PathBuf)>,
	pub blocks: Vec<(&'a str, PathBuf)>,
}

/// Optional Vivado run overrides. Only the selected release knows its presets.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Runs
{
	pub synthesis_strategy: Option<String>,
	pub implementation_strategy: Option<String>,
	#[serde(default)]
	pub directives: BTreeMap<String, String>,
}

/// Hardware design with its part, ordered constraints and available profiles.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Target
{
	#[serde(flatten)]
	pub design: Design,
	pub part: String,
	#[serde(default)]
	pub constraints: Vec<String>,
	#[serde(default)]
	pub profiles: Vec<String>,
	#[serde(default)]
	pub parameters: toml::Table,
	#[serde(default)]
	pub ip: Vec<String>,
	#[serde(default)]
	pub bd: Vec<String>,
	#[serde(default)]
	pub runs: Runs,
}

impl Target
{
	fn hdl_design(&self, project: &Project) -> Result<Selection<'_>>
	{
		self.exports(project)?;
		Ok(Selection::Target(self))
	}

	/// Resolve selected exports from the root without executing Tcl. The same
	/// script cannot provide two different modules, even across IP and BD lists.
	pub(crate) fn exports(&self, project: &Project) -> Result<Exports<'_>>
	{
		let mut seen = BTreeSet::new();
		let mut resolve = |kind: &str, name: &str, definitions: &BTreeMap<String, Export>| -> Result<PathBuf> {
			let export = definitions.get(name).with_context(|| format!("unknown {kind} '{name}'"))?;
			let path = &export.script;
			ensure!(
				path.is_relative() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("tcl")),
				"expected relative .tcl script for {kind} '{name}'"
			);
			let path = project
				.root
				.join(path)
				.canonicalize()
				.with_context(|| format!("opening {kind} '{name}' script {}", path.display()))?;
			ensure!(path.is_file(), "not a {kind} script: {}", path.display());
			ensure!(
				seen.insert(path.clone()),
				"duplicate {kind} script for '{name}': {}",
				path.display()
			);
			Ok(path)
		};

		let mut ips = Vec::new();
		let mut blocks = Vec::new();
		let mut modules = BTreeSet::new();
		for name in &self.ip {
			ips.push((name.as_str(), resolve("IP", name, &project.ips)?));
			modules.insert(name.to_ascii_lowercase());
		}
		for name in &self.bd {
			blocks.push((name.as_str(), resolve("block design", name, &project.blocks)?));
			let unit = name.to_ascii_lowercase();
			for generated in [format!("{unit}_wrapper"), unit] {
				ensure!(
					modules.insert(generated.clone()),
					"duplicate generated module '{generated}'"
				);
			}
		}
		Ok(Exports { ips, blocks })
	}
}

/// Test settings override project defaults, including an explicitly empty list.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Test
{
	#[serde(flatten)]
	pub design: Design,
	#[serde(flatten)]
	pub simulation: Simulation,
	#[serde(default)]
	pub generics: toml::Table,
	#[serde(default)]
	pub parameters: toml::Table,
	#[serde(default)]
	pub plusargs: Vec<String>,
}

/// Shared simulation options; absence differs from an invalid explicit value.
#[derive(Default, Deserialize)]
pub(crate) struct Simulation
{
	pub simulators: Option<Vec<String>>,
	pub simulation_time: Option<String>,
	pub wall_time: Option<String>,
	pub delta_cycles: Option<u32>,
	pub xsim_pass: Option<String>,
}
