// inspect.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Read-only configuration inspection. The owning backends resolve the same
//! inputs as execution, stopping before tool discovery or workspace creation.

use std::path::Path;

use anyhow::Result;
use anyhow::bail;
use clap::Args;

use crate::manifest::Order;
use crate::manifest::Project;
use crate::plan;
use crate::plan::Language;
use crate::plan::Plan;
use crate::sim;
use crate::vitis;
use crate::vivado;

/// Select a single root operation. Only hardware and tests have independent
/// overrides: a software request always follows its declared chain.
#[derive(Args)]
#[command(group(clap::ArgGroup::new("selection").args(["target", "test", "domain", "app", "boot"])))]
pub(crate) struct Selection
{
	/// Hardware target. Omit the selector for a single test or target.
	#[arg(long)]
	target: Option<String>,
	/// One profile enabled by this target.
	#[arg(long, conflicts_with_all = ["test", "domain", "app", "boot"])]
	profile: Option<String>,
	/// One HDL test.
	#[arg(long)]
	test: Option<String>,
	/// Narrow the selected test to one of its declared simulators.
	#[arg(long, requires = "test")]
	simulator: Option<String>,
	/// Standalone platform and its hardware hand-off.
	#[arg(long)]
	domain: Option<String>,
	/// Application and its platform.
	#[arg(long)]
	app: Option<String>,
	/// Boot image and all its inputs.
	#[arg(long)]
	boot: Option<String>,
}

impl Selection
{
	/// Print one validated selection. Never infer a downstream product from a target.
	pub(crate) fn show(&self, project: &Project) -> Result<()>
	{
		if let Some(name) = &self.boot {
			return vitis::Request::Boot(name).preview(project);
		}
		if let Some(name) = &self.app {
			return vitis::Request::App(name).preview(project);
		}
		if let Some(name) = &self.domain {
			return vitis::Request::Domain(name).preview(project);
		}
		if let Some(name) = &self.test {
			return sim::preview(project, name, self.simulator.as_deref());
		}
		if self.target.is_none()
			&& self.profile.is_none()
			&& let Some((name, _)) = project.tests.first_key_value()
		{
			if project.targets.is_empty() && project.tests.len() == 1 {
				return sim::preview(project, name, None);
			}
			bail!("multiple designs: select --test NAME or --target NAME");
		}
		vivado::preview(
			project,
			self.target.as_deref(),
			self.profile.as_deref(),
			vivado::Goal::Synth,
		)
	}
}

/// Check all root plans, not every possible combination of definitions or
/// the independent tests and targets of a local dependency.
pub(crate) fn check(project: &Project) -> Result<()>
{
	plan::check_sets(project)?;
	let variants = vivado::check(project)?;
	sim::check(project)?;
	vitis::check(project)?;
	println!(
		"Checked: sets={}, hardware variants={variants}, tests={}, domains={}, applications={}, boot images={}",
		project.sets.len(),
		project.tests.len(),
		project.domains.len(),
		project.apps.len(),
		project.boots.len()
	);
	Ok(())
}

/// Prefer root-relative paths and identify include directories from local projects.
pub(crate) fn path(project: &Project, file: &Path) -> String
{
	if let Ok(local) = file.strip_prefix(&project.root) {
		if local.as_os_str().is_empty() {
			return ".".to_owned();
		}
		return local.display().to_string();
	}
	for (alias, dependency) in &project.dependencies {
		if let Ok(local) = file.strip_prefix(&dependency.root) {
			return format!("@{alias}:{}", local.display());
		}
	}
	file.display().to_string()
}

/// Show handwritten analysis inputs with their own preprocessing context.
pub(crate) fn hdl(project: &Project, plan: &Plan, order: &Order)
{
	println!("  top: {}.{}", plan.library, plan.unit);
	println!("  order: {}", if *order == Order::Auto { "auto" } else { "explicit" });
	for (index, file) in plan.files.iter().enumerate() {
		let language = match file.language {
			Language::Vhdl => "vhdl-2008",
			Language::Verilog => "verilog-2001",
			Language::SystemVerilog => "systemverilog",
		};
		println!("  {}. {} {} {}", index + 1, file.library, language, file.label);
		for directory in &file.include_dirs {
			println!("     include: {}", path(project, directory));
		}
		for define in &file.defines {
			println!("     define: {define}");
		}
	}
}
