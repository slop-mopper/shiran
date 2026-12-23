// load.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Resolve paths once at each project boundary. Fragments never change that boundary.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;
use serde::Deserialize;
use toml::Table;

use super::Project;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dependency
{
	path: PathBuf,
}

#[derive(Default)]
struct Loader
{
	loaded: BTreeMap<PathBuf, Rc<Project>>,
	active: BTreeSet<PathBuf>,
}

impl Project
{
	/// Load a complete project, rejecting cycles and conflicting definitions.
	pub fn load(manifest: &Path) -> Result<Self>
	{
		// Only dependencies can be shared after dropping the loader's cache.
		let project = Loader::default().load(manifest)?;
		Rc::into_inner(project).context("unexpected shared root project")
	}
}

impl Loader
{
	/// Cache by canonical manifest path, not alias, so diamonds share a project.
	fn load(&mut self, path: &Path) -> Result<Rc<Project>>
	{
		let file = path.canonicalize().with_context(|| format!("opening {}", path.display()))?;
		if let Some(project) = self.loaded.get(&file) {
			return Ok(Rc::clone(project));
		}
		ensure!(
			self.active.insert(file.clone()),
			"project dependency cycle at {}",
			file.display()
		);

		let project = self.read_project(&file).with_context(|| format!("loading {}", file.display()))?;
		self.active.remove(&file);
		let project = Rc::new(project);
		self.loaded.insert(file, Rc::clone(&project));
		Ok(project)
	}

	/// Resolve the project graph from root-only fields, then collect named
	/// definitions. Do not expand file lists for unselected tests.
	fn read_project(&mut self, file: &Path) -> Result<Project>
	{
		let root = file.parent().context("missing manifest directory")?;
		let mut config = read_table(file)?;
		ensure!(
			config.remove("schema").and_then(|v| v.as_integer()) == Some(1),
			"expected schema = 1"
		);
		let name: String = config.remove("name").context("missing project name")?.try_into()?;
		ensure!(!name.trim().is_empty(), "empty project name");
		let vivado = take(&mut config, "vivado").context("vivado must be a release string")?;

		let includes: Vec<String> = take(&mut config, "include")?;
		let paths: BTreeMap<String, Dependency> = take(&mut config, "dependencies")?;
		let mut dependencies = BTreeMap::new();
		let mut aliases = BTreeSet::new();
		for (alias, dep) in paths {
			check_name(&alias)?;
			ensure!(
				aliases.insert(alias.to_ascii_lowercase()),
				"duplicate project alias '{alias}'"
			);
			ensure!(
				dep.path.is_relative() && !dep.path.as_os_str().is_empty(),
				"expected relative path for dependency '{alias}'"
			);
			let manifest = root.join(dep.path).join("shiran.toml");
			let project = self.load(&manifest).with_context(|| format!("dependency '{alias}'"))?;
			dependencies.insert(alias, project);
		}

		let mut project = Project {
			root: root.to_owned(),
			local: Default::default(),
			vivado,
			profiles: BTreeMap::new(),
			ips: BTreeMap::new(),
			blocks: BTreeMap::new(),
			dependencies,
			sets: BTreeMap::new(),
			tests: BTreeMap::new(),
			targets: BTreeMap::new(),
			domains: BTreeMap::new(),
			apps: BTreeMap::new(),
			boots: BTreeMap::new(),
			defaults: Default::default(),
		};
		let mut origins = BTreeMap::new();
		merge(&mut project, config, file, &mut origins)?;

		let mut seen = BTreeSet::from([file.to_owned()]);
		for include in includes {
			ensure!(
				Path::new(&include).is_relative() && !include.contains('*'),
				"expected a relative fragment path: {include}"
			);
			let path = root
				.join(&include)
				.canonicalize()
				.with_context(|| format!("opening fragment {include}"))?;
			ensure!(seen.insert(path.clone()), "repeated fragment {include}");
			merge(&mut project, read_table(&path)?, &path, &mut origins)
				.with_context(|| format!("fragment {}", path.display()))?;
		}
		Ok(project)
	}
}

fn read_table(file: &Path) -> Result<Table>
{
	let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
	toml::from_str(&text).with_context(|| format!("parsing {}", file.display()))
}

/// Only a missing field takes its default. Malformed values are errors.
fn take<T: serde::de::DeserializeOwned + Default>(table: &mut Table, key: &str) -> Result<T>
{
	match table.remove(key) {
		Some(value) => value.try_into().with_context(|| format!("invalid {key}")),
		None => Ok(T::default()),
	}
}

fn check_name(name: &str) -> Result<()>
{
	ensure!(
		!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')),
		"invalid definition name '{name}': use letters, digits, '-' or '_'"
	);
	Ok(())
}

/// Collect whole definitions rather than recursively merging fields. This keeps
/// the meaning independent of fragment order and preserves both error locations.
fn merge(project: &mut Project, sections: Table, file: &Path, origins: &mut BTreeMap<String, PathBuf>) -> Result<()>
{
	let mut record = |key: &str| -> Result<()> {
		if let Some(previous) = origins.insert(key.to_ascii_lowercase(), file.to_owned()) {
			bail!("duplicate {key} in {} and {}", previous.display(), file.display());
		}
		Ok(())
	};

	for (kind, content) in sections {
		if kind == "simulation" {
			record("simulation")?;
			let mut settings: Table = content.try_into()?;
			project.defaults.simulators = take(&mut settings, "simulators")?;
			project.defaults.simulation_time = take(&mut settings, "simulation_time")?;
			project.defaults.xsim_pass = take(&mut settings, "xsim_pass")?;
			project.defaults.wall_time = take(&mut settings, "wall_time")?;
			project.defaults.delta_cycles = take(&mut settings, "delta_cycles")?;
			ensure!(
				settings.is_empty(),
				"unknown simulation settings: {:?}",
				settings.keys().collect::<Vec<_>>()
			);
			continue;
		}

		ensure!(
			matches!(
				kind.as_str(),
				"set" | "test" | "target" | "profile" | "ip" | "bd" | "domain" | "app" | "boot"
			),
			"unknown or root-only field '{kind}'"
		);
		let definitions: Table = content.try_into().with_context(|| format!("expected [{kind}.NAME]"))?;
		for (name, value) in definitions {
			check_name(&name)?;
			let key = format!("{kind}.{name}");
			record(&key)?;
			ensure!(value.is_table(), "expected a table for {key}");

			match kind.as_str() {
				"set" => {
					project.sets.insert(name, value.try_into().with_context(|| key)?);
				}
				"test" => {
					project.tests.insert(name, value.try_into().with_context(|| key)?);
				}
				"target" => {
					project.targets.insert(name, value.try_into().with_context(|| key)?);
				}
				"profile" => {
					project.profiles.insert(name, value.try_into().with_context(|| key)?);
				}
				"ip" => {
					project.ips.insert(name, value.try_into().with_context(|| key)?);
				}
				"bd" => {
					project.blocks.insert(name, value.try_into().with_context(|| key)?);
				}
				"domain" => {
					project.domains.insert(name, value.try_into().with_context(|| key)?);
				}
				"app" => {
					project.apps.insert(name, value.try_into().with_context(|| key)?);
				}
				"boot" => {
					project.boots.insert(name, value.try_into().with_context(|| key)?);
				}
				_ => bail!("unknown definition '{key}'"),
			}
		}
	}
	Ok(())
}
