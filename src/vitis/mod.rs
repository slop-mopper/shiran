// mod.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Generate a standalone software platform from this invocation's fixed XSA.
//! Classic XSCT and Unified's Python API share no persistent workspace.

mod app;
mod boot;
mod bsp;
mod export;
mod flash;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
pub(crate) use flash::flash;
pub(crate) use flash::flash_targets;

use crate::manifest::Domain;
use crate::manifest::Project;
use crate::process;
use crate::tools::Launcher;
use crate::tools::Local;
use crate::vivado;

/// Inspect a newly exported target without creating a software domain.
pub(crate) fn processors(
	project: &Project,
	target: Option<&str>,
	profile: Option<&str>,
	allow_negative_slack: bool,
) -> Result<()>
{
	run(project, target, profile, allow_negative_slack, None, None).map(drop)
}

/// Generate the named domain, including the vendor's default BSP and Zynq
/// FSBL. Never substitute another processor, profile or previously built XSA.
pub(crate) fn platform(project: &Project, name: &str, allow_negative_slack: bool) -> Result<()>
{
	Request::Domain(name).build(project, allow_negative_slack).map(drop)
}

/// Build only the selected application, using its own freshly published BSP.
pub(crate) fn application(project: &Project, name: &str, allow_negative_slack: bool) -> Result<()>
{
	Request::App(name).build(project, allow_negative_slack).map(drop)
}

/// Return the fresh directory containing BOOT.BIN and its platform. Never programme a board.
pub(crate) fn boot(project: &Project, name: &str, allow_negative_slack: bool) -> Result<PathBuf>
{
	Request::Boot(name).build(project, allow_negative_slack)
}

enum Product
{
	Elf,
	Boot,
}

/// A software operation always derives the hardware selection from the domain.
#[derive(Clone, Copy)]
pub(crate) enum Request<'a>
{
	Domain(&'a str),
	App(&'a str),
	Boot(&'a str),
}

struct Software<'a>
{
	name: &'a str,
	domain: &'a Domain,
	inputs: Option<(app::Inputs, Product)>,
}

impl<'a> Request<'a>
{
	/// Follow only the requested chain before looking for any tools or outputs.
	fn resolve(self, project: &'a Project) -> Result<Software<'a>>
	{
		let application = match self {
			Self::Domain(name) => return resolve_domain(project, name, None),
			Self::App(name) => (name, Product::Elf),
			Self::Boot(name) => {
				let image = project.boots.get(name).with_context(|| format!("unknown boot image '{name}'"))?;
				ensure!(
					image.fsbl && image.bitstream,
					"boot '{name}' requires fsbl = true and bitstream = true"
				);
				(image.app.as_str(), Product::Boot)
			}
		};
		let (name, product) = application;
		let app = project.apps.get(name).with_context(|| format!("unknown application '{name}'"))?;
		let inputs = app::Inputs::resolve(&project.root, name, app).with_context(|| format!("app '{name}'"))?;
		resolve_domain(project, &app.domain, Some((inputs, product)))
	}

	fn build(self, project: &'a Project, allow_negative_slack: bool) -> Result<PathBuf>
	{
		let Software { name, domain, inputs } = self.resolve(project)?;
		if let Self::Boot(image) = self {
			println!("BOOT  {image} (application: {})", project.boots[image].app);
		}
		println!("DOMAIN  {name} (standalone, {})", domain.processor);
		run(
			project,
			Some(&domain.target),
			domain.profile.as_deref(),
			allow_negative_slack,
			Some((name, domain)),
			inputs,
		)
	}

	/// Show the full hand-off and software inputs. Missing vendor defaults
	/// are deliberately not guessed from the release or part.
	pub(crate) fn preview(self, project: &'a Project) -> Result<()>
	{
		let Software { name, domain, inputs } = self.resolve(project)?;
		let (adapter, series, _) = settings(project, Some((name, domain)))?;
		vivado::preview(
			project,
			Some(&domain.target),
			domain.profile.as_deref(),
			vivado::Goal::ExportHw { allow_negative_slack: false },
		)?;
		let interface = match adapter {
			Adapter::Classic => "classic XSCT",
			Adapter::Unified => "Unified",
		};
		println!("Domain: {name}");
		println!("  vitis: {series} ({interface})");
		println!("  processor: {}", domain.processor);
		println!("  os: {}", domain.os);
		for (key, value) in &domain.bsp {
			println!("  bsp.{key}: {value}");
		}
		if let Some((app, _)) = inputs {
			app.preview(project);
		}
		if let Self::Boot(image) = self {
			println!("Boot: {image} (FSBL, bitstream, application ELF)");
		}
		Ok(())
	}
}

/// Validate all declared chains. Hardware preflight checks each domain's
/// hand-off against the already parsed target, not once for every consumer.
pub(crate) fn check(project: &Project) -> Result<()>
{
	for name in project.domains.keys() {
		let software = Request::Domain(name).resolve(project)?;
		settings(project, Some((name, software.domain)))?;
	}
	for name in project.apps.keys() {
		Request::App(name).resolve(project).with_context(|| format!("application '{name}'"))?;
	}
	for name in project.boots.keys() {
		Request::Boot(name).resolve(project).with_context(|| format!("boot '{name}'"))?;
	}
	Ok(())
}

fn resolve_domain<'a>(
	project: &'a Project,
	name: &'a str,
	inputs: Option<(app::Inputs, Product)>,
) -> Result<Software<'a>>
{
	let domain = project.domains.get(name).with_context(|| format!("unknown domain '{name}'"))?;
	ensure!(
		domain.os == "standalone",
		"domain '{name}' requires os = \"standalone\""
	);
	ensure!(
		matches!(domain.processor.as_str(), "ps7_cortexa9_0" | "ps7_cortexa9_1"),
		"domain '{name}': expected a Zynq-7000 processor (ps7_cortexa9_0 or ps7_cortexa9_1)"
	);
	ensure!(
		name.starts_with(|c: char| c.is_ascii_alphabetic())
			&& !matches!(name.to_ascii_lowercase().as_str(), "boot" | "qemu" | "zynq_fsbl"),
		"invalid or reserved Vitis domain name '{name}'"
	);

	// The default Zynq FSBL hands off on CPU0. An ELF for CPU1 alone
	// doesn't provide the code needed to start the secondary core.
	if matches!(inputs, Some((_, Product::Boot))) {
		ensure!(
			domain.processor == "ps7_cortexa9_0",
			"boot requires ps7_cortexa9_0, not {}",
			domain.processor
		);
	}
	Ok(Software { name, domain, inputs })
}

#[derive(Clone, Copy)]
enum Adapter
{
	Classic,
	Unified,
}

impl Adapter
{
	/// Match Vitis by release series. Vivado's exact pin can include a hotfix
	/// suffix (2021.1_AR76780), while XSCT can add a patch number (2023.1.0).
	fn select(pin: &str) -> Result<(Self, &str)>
	{
		let (year, rest) = pin.split_once('.').context("expected a year.release Vivado pin")?;
		let minor = rest.split(['_', '.']).next().unwrap_or_default();
		ensure!(
			year.len() == 4 && minor.len() == 1 && matches!(minor, "1" | "2"),
			"invalid Vivado release '{pin}' for Vitis"
		);
		let series = &pin[..year.len() + 1 + minor.len()];
		let year: u16 = year.parse().context("invalid Vivado year")?;
		ensure!(
			year > 2019 || (year == 2019 && minor == "2"),
			"legacy SDK/HDF is not supported"
		);
		let adapter = if year > 2023 || (year == 2023 && minor == "2") {
			Self::Unified
		} else {
			Self::Classic
		};
		Ok((adapter, series))
	}

	fn launcher(self, project: &Project) -> Result<Launcher>
	{
		let pin = project.vivado.as_deref().context("missing Vivado pin")?;
		self.resolve(&project.local, pin)
	}

	fn resolve(self, local: &Local, pin: &str) -> Result<Launcher>
	{
		match self {
			Self::Classic => local.vitis(pin, "xsct", "SHIRAN_XSCT"),
			Self::Unified => local.vitis(pin, "vitis", "SHIRAN_VITIS"),
		}
	}

	/// Only fixed arguments reach the launcher. All project-specific values
	/// are data, never Tcl or Python source or interpolated shell arguments.
	fn command(
		self,
		launcher: &Launcher,
		work: &Path,
		series: &str,
		selection: Option<(&str, &Domain)>,
	) -> Result<Command>
	{
		let mut command = launcher.command();
		match self {
			Self::Classic => {
				fs::write(work.join("shiran.tcl"), include_str!("classic.tcl"))?;
				// Skip XSCT's display probe and automatic Xvfb setup for both stages.
				command.args(["-nodisp", "shiran.tcl"]);
			}
			Self::Unified => {
				fs::write(work.join("shiran.py"), include_str!("unified.py"))?;
				command.env_remove("RDI_INSTALLVERSION").args(["-s", "shiran.py"]);
			}
		}
		let (name, cpu) = selection.map_or(("", ""), |(name, domain)| (name, domain.processor.as_str()));
		command
			.current_dir(work)
			.env("SHIRAN_EXPECTED_VITIS", series)
			.env("SHIRAN_DOMAIN", name)
			.env("SHIRAN_PROCESSOR", cpu);
		Ok(command)
	}
}

/// Locate the launcher for this release's API without running it.
pub(crate) fn launcher(local: &Local, pin: &str) -> Result<Launcher>
{
	Adapter::select(pin)?.0.resolve(local, pin)
}

/// Check the software tools required by declared domains, apps and boot images.
/// Record versions from inside the vendor interpreter, not a wrapper exit code.
pub(crate) fn doctor(project: &Project, work: &Path) -> Result<()>
{
	let (adapter, series, _) = settings(project, None)?;
	let launcher = adapter.launcher(project)?;
	check_work(work)?;
	let mut command = launcher.command();
	match adapter {
		Adapter::Classic => {
			fs::write(
				work.join("version.tcl"),
				"set f [open release.txt w]\nputs $f [lindex [version] 1]\nclose $f\nexit\n",
			)?;
			command.args(["-nodisp", "version.tcl"]);
		}
		Adapter::Unified => {
			fs::write(
				work.join("version.py"),
				"import os\nwith open('release.txt', 'w') as f:\n    f.write(os.environ['RDI_INSTALLVERSION'])\n",
			)?;
			command.env_remove("RDI_INSTALLVERSION").args(["-s", "version.py"]);
		}
	}
	process::execute(command, work, "vitis-version", Duration::from_secs(120))?;
	let actual = record(work, "release.txt")?;
	ensure!(
		matches_series(&actual, series),
		"expected Vitis {series}, found {actual}"
	);
	println!(
		"TOOL  Vitis {actual} ({}) [{}]",
		launcher.path.display(),
		launcher.origin
	);
	if !project.boots.is_empty() {
		boot::Bootgen::resolve(&launcher, series, work)?;
	}
	for (name, application) in &project.apps {
		app::Inputs::resolve(&project.root, name, application)?
			.prepare(&launcher)?
			.check_drivers(work)?;
	}
	Ok(())
}

/// Resolve a companion utility from the same installation, not another
/// release on PATH. Both Bootgen and Program Flash report the series in -help.
fn companion(
	launcher: &Launcher,
	series: &str,
	work: &Path,
	binary: &str,
	variable: &str,
	name: &str,
) -> Result<(Launcher, String)>
{
	let file = if cfg!(windows) {
		format!("{binary}.bat")
	} else {
		binary.to_owned()
	};
	let path = if std::env::var_os(variable).is_some() {
		process::executable(&file, variable)?
	} else {
		launcher.path.with_file_name(file)
	};
	ensure!(
		process::runnable(&path),
		"{name} not found at {}; set {variable}",
		path.display()
	);
	let tool = launcher.companion(path);
	let path = &tool.path;
	let mut command = tool.command();
	command.arg("-help");
	let help = process::configuration(command, work, binary)?;
	let version = help
		.split_once(&format!("{name} v"))
		.and_then(|(_, rest)| rest.split_whitespace().next())
		.with_context(|| format!("missing {name} release banner"))?;
	ensure!(
		matches_series(version, series),
		"expected {name} {series}, found {version} at {}",
		path.display()
	);
	println!("TOOL  {name} {version} ({})", path.display());
	Ok((tool, help))
}

/// XSCT and companion tools report a release series, sometimes with a patch number.
fn matches_series(actual: &str, series: &str) -> bool
{
	actual == series
		|| actual
			.strip_prefix(series)
			.and_then(|rest| rest.strip_prefix('.'))
			.is_some_and(|patch| !patch.is_empty() && patch.bytes().all(|c| c.is_ascii_digit()))
}

/// Select the API and validate the BSP data before opening a workspace.
fn settings<'a>(project: &'a Project, selection: Option<(&str, &Domain)>) -> Result<(Adapter, &'a str, String)>
{
	let pin = project.vivado.as_deref().context("pin vivado to a release in the root manifest")?;
	let (adapter, series) = Adapter::select(pin)?;
	let data = match selection {
		Some((name, domain)) => {
			bsp::resolve(adapter, &domain.bsp).with_context(|| format!("domain '{name}' BSP settings"))?
		}
		None => String::new(),
	};
	Ok((adapter, series, data))
}

fn check_work(work: &Path) -> Result<()>
{
	ensure!(
		!work.to_string_lossy().contains(|c: char| c.is_whitespace() || "[]$;{}\"".contains(c)),
		"Vitis needs a temporary directory without spaces or Tcl metacharacters; check TMPDIR or TEMP"
	);
	Ok(())
}

fn run(
	project: &Project,
	target: Option<&str>,
	profile: Option<&str>,
	allow_negative_slack: bool,
	selection: Option<(&str, &Domain)>,
	inputs: Option<(app::Inputs, Product)>,
) -> Result<PathBuf>
{
	let (adapter, series, bsp) = settings(project, selection)?;
	let launcher = adapter.launcher(project)?;
	println!("TOOL  Vitis (required: {series}) ({})", launcher.path.display());

	// Unified's SDT generator breaks on spaces. HSI also unpacks files
	// beside the input. Keep both away from the retained hardware outputs.
	let scratch = tempfile::Builder::new().prefix("shiran-vitis-").tempdir()?;
	let work = scratch.path().canonicalize()?;
	check_work(&work)?;
	if !bsp.is_empty() {
		fs::write(work.join("bsp.txt"), bsp)?;
	}

	// Resolve all requested tools before starting a potentially lengthy hardware build.
	let bootgen = if matches!(inputs, Some((_, Product::Boot))) {
		Some(boot::Bootgen::resolve(&launcher, series, &work)?)
	} else {
		None
	};
	let application = inputs.map(|(inputs, _)| inputs.prepare(&launcher)).transpose()?;
	let mut command = adapter.command(&launcher, &work, series, selection)?;
	command.env("SHIRAN_LINKER", if application.is_some() { "1" } else { "0" });
	let dir = vivado::handoff(project, target, profile, allow_negative_slack)?;
	fs::copy(dir.join("design.xsa"), work.join("design.xsa"))?;

	let result = process::execute(command, &dir, "vitis", Duration::from_secs(3600));
	let stage = if selection.is_some() { "platform" } else { "processors" };
	let diagnostic = || format!("Vitis stage '{stage}'; see {}", dir.join("vitis.log").display());
	let release = record(&work, "release.txt");
	if let Ok(actual) = &release {
		ensure!(
			matches_series(actual, series),
			"{}: expected Vitis {series}, found {actual}",
			diagnostic()
		);
		println!("TOOL  Vitis {actual}");
	}
	result.with_context(diagnostic)?;
	release.with_context(diagnostic)?;
	verify(&work, &dir, adapter, selection, stage).with_context(diagnostic)?;

	if let Some(application) = application {
		application.linker_inputs(&work, &dir, adapter).with_context(diagnostic)?;
		drop(scratch);
		let elf = application.build(&dir, adapter).context("building application")?;
		if let Some(tool) = bootgen {
			tool.assemble(&dir, adapter, &elf)
				.with_context(|| format!("boot image assembly; see {}", dir.join("bootgen.log").display()))?;
		}
	}
	Ok(dir)
}

/// Read a small protocol record, not arbitrary console output. A launcher
/// can return success without ever executing the embedded script.
fn record(work: &Path, name: &str) -> Result<String>
{
	let path = work.join(name);
	let size = path.metadata().with_context(|| format!("missing {name}"))?.len();
	ensure!(size > 0 && size <= 64 * 1024, "invalid {name}");
	Ok(fs::read_to_string(path)?.trim().to_owned())
}

fn verify(work: &Path, dir: &Path, adapter: Adapter, selection: Option<(&str, &Domain)>, stage: &str) -> Result<()>
{
	ensure!(record(work, "complete.txt")? == stage, "wrong Vitis completion record");
	let names = record(work, "processors.txt")?;
	let mut processors = BTreeSet::new();
	for name in names.lines() {
		ensure!(
			!name.is_empty()
				&& name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
				&& processors.insert(name),
			"invalid or duplicate Vitis processor '{name}'"
		);
	}
	ensure!(!processors.is_empty(), "no processors reported by Vitis");
	for name in &processors {
		println!("Processor: {name}");
	}

	if let Some((name, domain)) = selection {
		ensure!(
			processors.contains(domain.processor.as_str()),
			"processor '{}' not found",
			domain.processor
		);
		let platform = export::publish(work, dir, adapter, name, &domain.processor)?;
		println!("Platform: {}", platform.display());
	}
	Ok(())
}
