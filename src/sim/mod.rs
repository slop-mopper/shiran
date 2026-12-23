// mod.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Execute an explicit matrix of HDL testbenches and simulators.

mod analysis;
mod cache;
mod fingerprint;
mod options;
mod tool;
mod xsim;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;

use self::options::Options;
use crate::manifest::Project;
use crate::plan;
use crate::plan::Plan;
use crate::process;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Simulator
{
	Nvc,
	Ghdl,
}

// XSim uses related launchers and private libraries, not the analysis
// cache shared by invocations of NVC or GHDL.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Backend
{
	Standalone(Simulator),
	Xsim,
}

impl Backend
{
	fn name(self) -> &'static str
	{
		match self {
			Self::Standalone(tool) => tool.name(),
			Self::Xsim => "xsim",
		}
	}
}

struct Job<'a>
{
	name: &'a str,
	tools: Vec<Backend>,
	plan: Plan,
	options: Options,
}

/// Validate the whole selection before starting any tools. A filtered-out
/// mixed-language test must not require its HDL frontend or simulator.
fn jobs<'a>(project: &'a Project, name: Option<&str>, filter: Option<&str>) -> Result<Vec<Job<'a>>>
{
	if let Some(name) = name {
		ensure!(project.tests.contains_key(name), "unknown test '{name}'");
	}

	let mut jobs = Vec::new();
	for (key, test) in &project.tests {
		if name.is_some_and(|wanted| key != wanted) {
			continue;
		}
		let tools = options::selected(test, &project.defaults, filter).with_context(|| format!("test '{key}'"))?;
		if tools.is_empty() {
			continue;
		}

		let plan = plan::compile_order(project, crate::manifest::Selection::Test(test))
			.with_context(|| format!("planning test '{key}'"))?;
		ensure!(
			!plan.has_verilog() || tools == [Backend::Xsim],
			"test '{key}': Verilog and SystemVerilog require xsim; NVC and GHDL accept only VHDL"
		);
		let options = Options::resolve(test, &project.defaults, &plan).with_context(|| format!("test '{key}'"))?;
		if tools.contains(&Backend::Xsim) {
			ensure!(
				project.vivado.as_deref().is_some_and(|pin| !pin.is_empty() && pin.trim() == pin),
				"test '{key}': pin vivado in the root manifest for XSim"
			);
			xsim::validate(&options).with_context(|| format!("test '{key}'"))?;
		}
		jobs.push(Job { name: key, tools, options, plan });
	}
	ensure!(!jobs.is_empty(), "no declared test runs match the selection");
	Ok(jobs)
}

/// Validate the declared matrix, including tests not selected by a typical filter.
pub(crate) fn check(project: &Project) -> Result<()>
{
	if !project.tests.is_empty() {
		jobs(project, None, None)?;
	}
	Ok(())
}

/// Show resolved test limits and elaboration options without probing any tools.
pub(crate) fn preview(project: &Project, name: &str, filter: Option<&str>) -> Result<()>
{
	for job in jobs(project, Some(name), filter)? {
		let test = &project.tests[job.name];
		let options = job.options;
		println!("Test: {}", job.name);
		let tools = job.tools.iter().map(|tool| tool.name()).collect::<Vec<_>>();
		println!("  simulators: {}", tools.join(", "));
		if job.tools.contains(&Backend::Xsim) {
			println!("  vivado: {}", project.vivado.as_deref().context("missing Vivado pin")?);
			println!("  xsim_pass: {:?}", options.xsim_pass);
		}
		println!("  wall_time: {} ms", options.wall.as_millis());
		println!(
			"  simulation_time: {}",
			options.simulation_time.as_deref().unwrap_or("unlimited")
		);
		println!("  delta_cycles: {}", options.delta_cycles);
		let kind = if test.parameters.is_empty() {
			"generic"
		} else {
			"parameter"
		};
		for value in options.generics {
			println!("  {kind}: {value}");
		}
		for argument in options.plusargs {
			println!("  plusarg: {argument}");
		}
		crate::inspect::hdl(project, &job.plan, &test.design.order);
	}
	Ok(())
}

/// Plan the requested tests and run every selected pair. Keep artefacts in a
/// fresh directory even on failure, so a previous run cannot supply a pass.
pub(crate) fn run(project: &Project, name: Option<&str>, filter: Option<&str>, waves: bool, cache: bool) -> Result<()>
{
	let jobs = jobs(project, name, filter)?;
	let output = project.root.join(".shiran");
	fs::create_dir_all(&output)?;
	let dir = tempfile::Builder::new().prefix("run-").tempdir_in(&output)?.keep();
	println!("Artefacts: {}", dir.display());

	let mut tools = BTreeMap::new();
	for job in &jobs {
		for &tool in &job.tools {
			println!("PLAN  {} [{}]", job.name, tool.name());
			if let std::collections::btree_map::Entry::Vacant(slot) = tools.entry(tool) {
				slot.insert(match tool {
					Backend::Standalone(tool) => tool.executable()?,
					Backend::Xsim => xsim::resolve(&jobs)?,
				});
			}
		}
	}
	let mut caches = BTreeMap::new();
	for (backend, executable) in &tools {
		let Backend::Standalone(tool) = backend else {
			xsim::check_release(
				executable,
				project.vivado.as_deref().context("missing Vivado pin")?,
				&dir,
			)?;
			continue;
		};
		let mut command = Command::new(executable);
		command.arg("--version");
		let version = process::version(command, &dir, tool.name())?;
		println!("TOOL  {} ({})", version, executable.display());

		if cache {
			match cache::Cache::open(*tool, executable, &output, &dir) {
				Ok(cache) => {
					caches.insert(*tool, cache);
				}
				Err(error) => eprintln!("CACHE disabled [{}]: {error:#}", tool.name()),
			}
		}
	}

	let mut analyses = analysis::Analyses::new(&jobs, caches);
	let mut passed = 0;
	let mut failed = 0;
	for job in &jobs {
		for &tool in &job.tools {
			let label = format!("{} [{}]", job.name, tool.name());
			let work = dir.join(format!("{}-{}", job.name, tool.name()));
			match run_one(job, tool, &tools[&tool], &work, waves, &mut analyses) {
				Ok(()) => {
					println!("PASS  {label}");
					passed += 1;
				}
				Err(error) => {
					eprintln!("FAIL  {label}: {error:#}");
					failed += 1;
				}
			}
		}
	}
	ensure!(failed == 0, "{passed} passed, {failed} failed");
	println!("{passed} passed, 0 failed");
	Ok(())
}

/// Elaborate and run in a private directory. A failed stage short-circuits
/// this pair, not the other tests in the matrix.
fn run_one<'a>(
	job: &'a Job<'_>,
	backend: Backend,
	executable: &Path,
	work: &Path,
	waves: bool,
	analyses: &mut analysis::Analyses<'a>,
) -> Result<()>
{
	let waveform = match backend {
		Backend::Standalone(tool) => {
			analyses.prepare(job, tool, executable, work)?;

			let limit = job.options.wall;
			process::execute(tool.elaborate(executable, job), work, "elaborate", limit)?;
			let log = process::execute(tool.simulate(executable, job, waves), work, "simulate", limit)?;
			ensure!(
				tool.finished(&log),
				"incomplete: no successful std.env.finish; see {}",
				work.join("simulate.log").display()
			);
			"trace.vcd"
		}
		Backend::Xsim => {
			xsim::run(job, executable, work, waves)?;
			"trace.wdb"
		}
	};

	if waves {
		let trace = work.join(waveform);
		ensure!(
			trace.is_file() && trace.metadata()?.len() > 0,
			"missing or empty {}",
			trace.display()
		);
		println!("Waveform: {}", trace.display());
	}
	Ok(())
}
