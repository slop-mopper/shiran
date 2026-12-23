// options.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Resolve test defaults before starting any simulator.

use std::collections::BTreeSet;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;

use super::Backend;
use super::Simulator;
use crate::manifest::Simulation;
use crate::manifest::Test;
use crate::plan;
use crate::plan::Plan;
use crate::plan::Top;

/// Process limits and elaboration inputs shared by the simulators for one test.
pub(super) struct Options
{
	pub wall: Duration,
	pub simulation_time: Option<String>,
	pub delta_cycles: u32,
	pub generics: Vec<String>,
	pub plusargs: Vec<String>,
	pub xsim_pass: String,
}

impl Options
{
	/// Reject unsupported options rather than silently running a different test.
	pub fn resolve(test: &Test, defaults: &Simulation, plan: &Plan) -> Result<Self>
	{
		ensure!(
			test.generics.is_empty() || plan.top != Top::Module,
			"use parameters for a Verilog module top"
		);
		ensure!(
			test.parameters.is_empty() || plan.top != Top::Vhdl,
			"use generics for a VHDL top"
		);
		ensure!(
			test.generics.is_empty() || test.parameters.is_empty(),
			"cannot mix generics and parameters"
		);
		ensure!(
			test.plusargs.is_empty() || plan.has_verilog(),
			"plusargs require Verilog or SystemVerilog sources"
		);
		for arg in &test.plusargs {
			// XSim embeds these strings in a generated Tcl command.
			ensure!(
				arg.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
					&& arg.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.=+-:/".contains(&c)),
				"invalid plusarg '{arg}': use NAME or NAME=value without a leading +"
			);
		}
		let overrides = &test.simulation;
		let wall = overrides.wall_time.as_deref().or(defaults.wall_time.as_deref()).unwrap_or("30 s");
		let simulation_time = overrides.simulation_time.as_deref().or(defaults.simulation_time.as_deref());
		let delta_cycles = overrides.delta_cycles.or(defaults.delta_cycles).unwrap_or(10_000);
		ensure!(delta_cycles > 0, "delta_cycles must be positive");

		let mut generics = Vec::new();
		let mut names = BTreeSet::new();
		for (name, value) in &test.generics {
			ensure!(names.insert(plan::identifier(name)?), "duplicate generic '{name}'");
			let text = match value {
				toml::Value::String(text) => text.clone(),
				toml::Value::Boolean(_) | toml::Value::Integer(_) | toml::Value::Float(_) => value.to_string(),
				_ => bail!("expected a scalar value for generic '{name}'"),
			};
			generics.push(format!("{name}={text}"));
		}

		// XSim takes both top-level override kinds via --generic_top.
		// Unlike VHDL, module parameter names are case sensitive.
		for (name, value) in &test.parameters {
			plan::module_identifier(name)?;
			let text = match value {
				toml::Value::String(text) if !text.contains(['"', '\\']) && !text.contains(char::is_control) => {
					format!("\"{text}\"")
				}
				toml::Value::Boolean(value) => u8::from(*value).to_string(),
				toml::Value::Integer(n) => n.to_string(),
				toml::Value::Float(n) if n.is_finite() => value.to_string(),
				_ => bail!("expected a number, boolean or simple string for parameter '{name}'"),
			};
			generics.push(format!("{name}={text}"));
		}

		Ok(Self {
			plusargs: test.plusargs.clone(),
			wall: wall_duration(wall).context("invalid wall_time")?,
			simulation_time: simulation_time.map(hdl_duration).transpose().context("invalid simulation_time")?,
			delta_cycles,
			generics,
			xsim_pass: overrides
				.xsim_pass
				.as_deref()
				.or(defaults.xsim_pass.as_deref())
				.unwrap_or("SHIRAN_PASS")
				.to_owned(),
		})
	}
}

/// CLI filters can narrow a test matrix, but cannot supply a missing declaration.
pub(super) fn selected(test: &Test, defaults: &Simulation, filter: Option<&str>) -> Result<Vec<Backend>>
{
	let names = test.simulation.simulators.as_ref().or(defaults.simulators.as_ref());
	let Some(names) = names.filter(|list| !list.is_empty()) else {
		bail!("declare at least one simulator for this test or in [simulation]");
	};

	let mut seen = BTreeSet::new();
	let mut result = Vec::new();
	for name in names {
		ensure!(seen.insert(name), "duplicate simulator '{name}'");
		if filter.is_some_and(|wanted| name != wanted) {
			continue;
		}
		result.push(match name.as_str() {
			"nvc" => Backend::Standalone(Simulator::Nvc),
			"ghdl" => Backend::Standalone(Simulator::Ghdl),
			"xsim" => Backend::Xsim,
			_ => bail!("unsupported simulator '{name}': expected nvc, ghdl or xsim"),
		});
	}
	Ok(result)
}

fn duration_parts(input: &str) -> Result<(u64, &str)>
{
	let input = input.trim();
	let start = input.find(|c: char| !c.is_ascii_digit()).context("duration needs a unit")?;
	let (number, unit) = input.split_at(start);
	let value = number.parse::<u64>().context("expected an integer duration")?;
	ensure!(value > 0, "duration must be positive");
	Ok((value, unit.trim()))
}

fn wall_duration(text: &str) -> Result<Duration>
{
	let (value, unit) = duration_parts(text)?;
	match unit {
		"ms" => Ok(Duration::from_millis(value)),
		"s" => Ok(Duration::from_secs(value)),
		_ => bail!("expected ms or s, got '{unit}'"),
	}
}

/// Both backends take compact HDL time arguments, independent of wall time.
fn hdl_duration(text: &str) -> Result<String>
{
	let (value, unit) = duration_parts(text)?;
	// VHDL spells seconds `sec`; neither simulator accepts the wall-clock `s`.
	let unit = match unit {
		"s" | "sec" => "sec",
		"fs" | "ps" | "ns" | "us" | "ms" => unit,
		_ => bail!("invalid HDL time unit '{unit}'"),
	};
	Ok(format!("{value}{unit}"))
}
