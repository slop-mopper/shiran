// inspect.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Resolve hardware plans without staging a project, evaluating Tcl or
//! querying release-specific strategy definitions.

use std::collections::BTreeSet;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;

use super::Goal;
use super::script;
use super::select;
use crate::inspect;
use crate::manifest::Project;

const HANDOFF: Goal = Goal::ExportHw { allow_negative_slack: false };

/// Check every enabled hardware variant, parsing the HDL once per target.
/// A domain additionally requires a constrained block design for XSA export.
pub(crate) fn check(project: &Project) -> Result<usize>
{
	for (name, domain) in &project.domains {
		select(project, Some(&domain.target)).with_context(|| format!("domain '{name}'"))?;
	}

	let mut count = 0;
	for name in project.targets.keys() {
		let (_, target, release) = select(project, Some(name))?;
		let exports = target.exports(project).with_context(|| format!("target '{name}'"))?;
		let design = script::prepare(project, target, Goal::Synth, release, None, &exports)
			.with_context(|| format!("planning target '{name}'"))?;
		design
			.variant(project, target, None, Goal::Synth)
			.with_context(|| format!("target '{name}'"))?;
		count += 1;

		let mut seen = BTreeSet::new();
		for profile in &target.profiles {
			ensure!(seen.insert(profile), "target '{name}': duplicate profile '{profile}'");
			design
				.variant(project, target, Some(profile), Goal::Synth)
				.with_context(|| format!("target '{name}', profile '{profile}'"))?;
			count += 1;
		}
		for (key, domain) in &project.domains {
			if &domain.target == name {
				design
					.variant(project, target, domain.profile.as_deref(), HANDOFF)
					.with_context(|| format!("domain '{key}', target '{name}'"))?;
			}
		}
	}
	Ok(count)
}

/// Show synthesis inputs, requiring hand-off prerequisites for software plans.
pub(crate) fn preview(project: &Project, target: Option<&str>, profile: Option<&str>, goal: Goal) -> Result<()>
{
	let (name, target, release) = select(project, target)?;
	let exports = target.exports(project)?;
	let design = script::prepare(project, target, goal, release, None, &exports)?;
	let settings = design
		.variant(project, target, profile, goal)
		.with_context(|| format!("planning target '{name}'"))?;

	println!("Target: {name}");
	println!("  profile: {}", profile.unwrap_or("(base)"));
	println!("  vivado: {release}");
	println!("  part: {}", target.part);
	for (module, path) in &exports.ips {
		println!("  ip: {module} ({})", inspect::path(project, path));
	}
	for (block, path) in &exports.blocks {
		println!("  bd: {block} ({}) -> {block}_wrapper", inspect::path(project, path));
	}
	inspect::hdl(project, &design.hdl, &target.design.order);
	for (key, value) in settings.parameters {
		println!("  parameter: {key}={value}");
	}
	if settings.constraints.is_empty() {
		println!("  constraints: none (synthesis only)");
	}
	for file in settings.constraints {
		println!("  xdc: {file}");
	}

	let runs = &target.runs;
	if let Some(strategy) = &runs.synthesis_strategy {
		println!("  synthesis_strategy: {strategy}");
	}
	if let Some(strategy) = &runs.implementation_strategy {
		println!("  implementation_strategy: {strategy}");
	}
	for (stage, directive) in &runs.directives {
		println!("  directive: {stage}={directive}");
	}
	Ok(())
}
