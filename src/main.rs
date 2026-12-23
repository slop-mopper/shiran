// main.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Plan and run HDL tests without relying on a vendor project directory.

mod inspect;
mod manifest;
mod plan;
mod process;
mod sim;
mod tools;
mod vitis;
mod vivado;

use std::io;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::Parser;
use clap::Subcommand;

use crate::manifest::Project;
use crate::vivado::Goal;

#[derive(Parser)]
#[command(version, about)]
struct Cli
{
	/// Root project manifest. Relative source paths start at its directory.
	#[arg(long, global = true, default_value = "shiran.toml")]
	manifest: PathBuf,

	/// Stream the full Vivado transcript instead of progress, diagnostics and a warning count.
	#[arg(short, long, global = true)]
	verbose: bool,

	/// Ignore the per-user config.toml, keeping checkout and environment overrides.
	#[arg(long, global = true)]
	no_global_config: bool,

	#[command(subcommand)]
	command: Command,
}

#[derive(Subcommand)]
enum Command
{
	#[command(flatten)]
	Project(Action),
	/// Migrate a saved vendor project without loading a Shiran manifest.
	#[command(subcommand)]
	Import(ImportAction),
	/// Inspect tool locations without launching or installing anything.
	#[command(subcommand)]
	Tools(Tools),
	/// Print Shiran's licence and third-party notices without loading a project.
	#[command(visible_aliases = ["licence", "licenses", "license"])]
	Licences,
}

#[derive(Subcommand)]
enum Tools
{
	/// Show configured installations, setting sources and effective launcher paths.
	List,
	/// Look for candidates under ROOTs (default: common installation locations) and on PATH.
	Discover
	{
		roots: Vec<PathBuf>
	},
}

#[derive(clap::Args)]
struct Hardware
{
	/// Select a hardware target (optional if there is only one).
	#[arg(long)]
	target: Option<String>,
	/// Apply one profile enabled by this target.
	#[arg(long)]
	profile: Option<String>,
}

impl Hardware
{
	fn run(self, project: &Project, goal: Goal) -> Result<()>
	{
		vivado::run(project, self.target.as_deref(), self.profile.as_deref(), goal)
	}
}

#[derive(clap::Args)]
struct Implementation
{
	#[command(flatten)]
	hardware: Hardware,
	/// Continue with a warning for negative setup or hold slack. All other checks still apply.
	#[arg(long = "allow-failed-timing-closure")]
	allow_negative_slack: bool,
}

#[derive(Subcommand)]
enum ImportAction
{
	/// Inspect or import only the active Vivado synthesis/implementation pair.
	#[command(group(clap::ArgGroup::new("sources").required(true).args(["reference_sources", "copy_sources"])))]
	Xpr
	{
		/// Saved project to open read-only with its matching Vivado release.
		project: PathBuf,
		/// Reference the original HDL, headers and constraints using relative paths.
		#[arg(long)]
		reference_sources: bool,
		/// Copy the selected sources into the new project instead.
		#[arg(long)]
		copy_sources: bool,
		/// Inspect and check a temporary candidate without publishing it.
		#[arg(long)]
		dry_run: bool,
		/// New directory to create, relative to the current directory.
		#[arg(long, required_unless_present = "dry_run")]
		output: Option<PathBuf>,
	},
}

#[derive(Subcommand)]
enum ExportAction
{
	/// Build a block design target and export a fixed XSA with its bitstream for Vitis.
	Hw(Implementation),
	/// Save a standalone Vivado project, without launching synthesis.
	Xpr
	{
		#[command(flatten)]
		hardware: Hardware,
		/// New folder (or archive file with --zip). Defaults to the fresh build directory.
		#[arg(long)]
		output: Option<PathBuf>,
		/// Deliver a ZIP instead of a directory.
		#[arg(long)]
		zip: bool,
	},
}

#[derive(Subcommand)]
enum IpAction
{
	/// List standalone IP for the target part, as VLNV and display name.
	List
	{
		/// Literal, case-insensitive substring of the VLNV or display name.
		filter: Option<String>,
		/// Select a hardware target (optional if there is only one).
		#[arg(long)]
		target: Option<String>,
	},
	/// Open a new IP customisation dialogue. Name the module there, then run shiran_export.
	Create
	{
		/// Exact vendor:library:name:version from `ip list`.
		vlnv: String,
		/// Select a hardware target (optional if there is only one).
		#[arg(long)]
		target: Option<String>,
	},
	#[command(flatten)]
	Editor(EditorAction),
}

#[derive(Subcommand)]
enum BdAction
{
	/// Open an empty diagram in IP Integrator. Run shiran_export to save a Tcl candidate.
	Create
	{
		/// Name of the new block design (a basic VHDL identifier).
		name: String,
		/// Select a hardware target (optional if there is only one).
		#[arg(long)]
		target: Option<String>,
	},
	#[command(flatten)]
	Editor(EditorAction),
}

#[derive(Subcommand)]
enum EditorAction
{
	/// Open in Vivado. Run shiran_export in the Tcl Console to save a candidate.
	Edit
	{
		/// Exact name from the target's corresponding ip or bd list.
		name: String,
		/// Select a hardware target (optional if there is only one).
		#[arg(long)]
		target: Option<String>,
	},
}

#[derive(clap::Args)]
struct Jtag
{
	/// Exact manifest target name, required even for a single target.
	#[arg(long)]
	target: String,
	/// Apply one profile enabled by this target.
	#[arg(long)]
	profile: Option<String>,
	/// Running Vivado hardware server, as HOST:PORT.
	#[arg(long)]
	server: String,
	/// Exact hardware target name from `devices --server HOST:PORT`.
	#[arg(long)]
	cable: String,
	/// Exact device name on the selected cable.
	#[arg(long)]
	device: String,
}

impl Jtag
{
	fn run(self, project: &Project, action: vivado::JtagAction) -> Result<()>
	{
		vivado::jtag(
			project,
			&self.target,
			self.profile.as_deref(),
			&self.server,
			&self.cable,
			&self.device,
			action,
		)
	}
}

#[derive(Subcommand)]
enum Action
{
	/// Probe the tools required by the root project, without building or connecting to hardware.
	Doctor,
	/// Check root targets, enabled profiles, tests and software selections without running tools.
	Check,
	/// Preview one effective configuration without running tools or creating artefacts.
	Plan(inspect::Selection),
	/// Prepare IP and block design upgrades for review and verify by clean synthesis. Never edit inputs.
	Upgrade
	{
		/// Exact newer Vivado release (SHIRAN_VIVADO_UPGRADE, local installation or PATH).
		#[arg(long)]
		vivado: String,
		#[command(flatten)]
		hardware: Hardware,
	},
	/// Synthesise an HDL target and write a Vivado checkpoint.
	Synth(Hardware),
	/// Synthesise, place and route, then check timing.
	Impl(Implementation),
	/// Implement an HDL target and write its bitstream without programming hardware.
	#[command(visible_alias = "bitstream")]
	Build(Implementation),
	/// List cables on a Vivado hardware server, or devices on one cable.
	Devices
	{
		/// Running hardware server, as HOST:PORT.
		#[arg(long)]
		server: String,
		/// Open only this exact hardware target to list its devices.
		#[arg(long)]
		cable: Option<String>,
	},
	/// Build and programme one FPGA over JTAG. Does not write to flash.
	Program
	{
		#[command(flatten)]
		jtag: Jtag,
		/// Build and check the live JTAG selection without programming.
		#[arg(long)]
		dry_run: bool,
	},
	/// Open Vivado Hardware Manager for ILA/VIO without programming the FPGA.
	Debug
	{
		#[command(flatten)]
		jtag: Jtag,
		/// Use this exact Shiran build's bitstream and probes instead of building afresh.
		#[arg(long)]
		build_dir: Option<PathBuf>,
	},
	/// Generate a hand-off from source, without programming hardware.
	#[command(subcommand)]
	Export(ExportAction),
	/// Build a fresh XSA and list processor names using the matching Vitis tools.
	Processors(Implementation),
	/// Build a standalone Zynq-7000 Vitis platform from a named domain.
	Platform
	{
		/// Exact name from [domain.NAME]. The domain selects the target and profile.
		domain: String,
		/// Continue with a warning for negative setup or hold slack. All other checks still apply.
		#[arg(long = "allow-failed-timing-closure")]
		allow_negative_slack: bool,
	},
	/// Build a standalone Zynq-7000 C or C++ application and its platform, without programming hardware.
	App
	{
		/// Exact name from [app.NAME]. The application selects its domain.
		name: String,
		/// Continue with a warning for negative setup or hold slack. All other checks still apply.
		#[arg(long = "allow-failed-timing-closure")]
		allow_negative_slack: bool,
	},
	/// Assemble a fresh Zynq-7000 BOOT.BIN without programming hardware.
	Boot
	{
		/// Exact name from [boot.NAME]. The image selects its application.
		name: String,
		/// Continue with a warning for negative setup or hold slack. All other checks still apply.
		#[arg(long = "allow-failed-timing-closure")]
		allow_negative_slack: bool,
	},
	/// List Vitis flash target names on the specified hardware server, without a build.
	FlashTargets
	{
		/// Running hardware server (HOST:PORT).
		#[arg(long)]
		server: String,
	},
	/// Build a fresh Zynq-7000 image and check or programme one QSPI flash.
	#[command(group(clap::ArgGroup::new("operation").required(true).args(["dry_run", "write"])))]
	Flash
	{
		/// Exact name from [boot.NAME].
		name: String,
		/// Running hardware server (HOST:PORT).
		#[arg(long)]
		server: String,
		/// Exact FPGA target name from flash-targets, not a numeric ID or ARM DAP.
		#[arg(long)]
		target_name: String,
		/// Board's single QSPI flash connection.
		#[arg(long, value_parser = ["qspi-x1-single", "qspi-x2-single", "qspi-x4-single"])]
		flash_type: String,
		/// Byte offset, in decimal or 0x-prefixed hexadecimal.
		#[arg(long, value_parser = byte_offset)]
		offset: u32,
		/// Check the live target without invoking the erase or write operation.
		#[arg(long)]
		dry_run: bool,
		/// Erase affected sectors, programme BOOT.BIN and request verification.
		#[arg(long)]
		write: bool,
	},
	/// Work with standalone Vivado IP.
	#[command(subcommand)]
	Ip(IpAction),
	/// Work with Vivado block designs.
	#[command(subcommand)]
	Bd(BdAction),
	/// Show the HDL analysis order, excluding generated IP and block design products.
	Sources
	{
		#[arg(long, conflicts_with = "target")]
		test: Option<String>,
		#[arg(long)]
		target: Option<String>,
	},
	/// Run one or all HDL tests using their declared simulators.
	Test
	{
		name: Option<String>,
		/// Restrict runs to one declared simulator (nvc, ghdl or xsim).
		#[arg(long)]
		simulator: Option<String>,
		/// Capture a waveform for each run (WDB for XSim, otherwise VCD).
		#[arg(long)]
		waves: bool,
		/// Neither read nor write the persistent analysis cache.
		#[arg(long)]
		no_cache: bool,
	},
}

fn byte_offset(value: &str) -> std::result::Result<u32, std::num::ParseIntError>
{
	match value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
		Some(hex) => u32::from_str_radix(hex, 16),
		None => value.parse(),
	}
}

fn licences() -> io::Result<()>
{
	let mut out = io::stdout().lock();
	writeln!(
		out,
		"Shiran {} — {}",
		env!("CARGO_PKG_VERSION"),
		env!("CARGO_PKG_LICENSE")
	)?;
	writeln!(out, "https://www.mozilla.org/MPL/2.0/\n")?;
	out.write_all(include_bytes!("../distribution/THIRD-PARTY.txt"))?;
	#[cfg(target_env = "musl")]
	out.write_all(include_bytes!("../distribution/musl.txt"))?;
	out.flush()
}

fn run(cli: Cli) -> Result<()>
{
	if cli.verbose {
		vivado::enable_verbose();
	}
	let global = !cli.no_global_config;
	let action = match cli.command {
		Command::Licences => {
			// Closing a pager early is not a failed command.
			return match licences() {
				Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
				result => Ok(result?),
			};
		}
		Command::Tools(Tools::Discover { roots }) => return tools::discover(roots),
		Command::Tools(Tools::List) => {
			let project = Project::load(&cli.manifest)?;
			return tools::list(&project, global);
		}
		Command::Import(ImportAction::Xpr { project, copy_sources, dry_run, output, .. }) => {
			return vivado::import_xpr(&project, copy_sources, dry_run, output.as_deref(), global);
		}
		Command::Project(action) => action,
	};
	let mut project = Project::load(&cli.manifest)?;
	// Keep tracked inputs inspectable even when a machine settings file needs repair.
	if !matches!(action, Action::Sources { .. } | Action::Check | Action::Plan(_)) {
		project.local = tools::Local::load(&project.root, global)?;
	}

	match action {
		Action::Doctor => tools::doctor(&project),
		Action::Check => inspect::check(&project),
		Action::Plan(selection) => selection.show(&project),
		Action::Ip(IpAction::List { filter, target }) => {
			vivado::list_ip(&project, target.as_deref(), filter.as_deref())
		}
		Action::Ip(IpAction::Create { vlnv, target }) => vivado::create_ip(&project, target.as_deref(), &vlnv),
		Action::Ip(IpAction::Editor(EditorAction::Edit { name, target })) => {
			vivado::edit(&project, target.as_deref(), vivado::Editor::Ip, &name)
		}
		Action::Bd(BdAction::Create { name, target }) => vivado::create_block(&project, target.as_deref(), &name),
		Action::Bd(BdAction::Editor(EditorAction::Edit { name, target })) => {
			vivado::edit(&project, target.as_deref(), vivado::Editor::Block, &name)
		}
		Action::Devices { server, cable } => vivado::devices(&project, &server, cable.as_deref()),
		Action::Program { jtag, dry_run } => jtag.run(&project, vivado::JtagAction::Program { dry_run }),
		Action::Debug { jtag, build_dir } => jtag.run(&project, vivado::JtagAction::Debug { build_dir }),
		Action::Upgrade { vivado, hardware } => vivado::upgrade(
			&project,
			hardware.target.as_deref(),
			hardware.profile.as_deref(),
			&vivado,
		),
		Action::Synth(options) => options.run(&project, Goal::Synth),
		Action::Impl(options) => options.hardware.run(
			&project,
			Goal::Impl { allow_negative_slack: options.allow_negative_slack },
		),
		Action::Build(options) => options.hardware.run(
			&project,
			Goal::Build { allow_negative_slack: options.allow_negative_slack },
		),
		Action::Export(ExportAction::Xpr { hardware, output, zip }) => vivado::export_xpr(
			&project,
			hardware.target.as_deref(),
			hardware.profile.as_deref(),
			output.as_deref(),
			zip,
		),
		Action::Export(ExportAction::Hw(options)) => options.hardware.run(
			&project,
			Goal::ExportHw { allow_negative_slack: options.allow_negative_slack },
		),
		Action::Processors(options) => vitis::processors(
			&project,
			options.hardware.target.as_deref(),
			options.hardware.profile.as_deref(),
			options.allow_negative_slack,
		),
		Action::Platform { domain, allow_negative_slack } => vitis::platform(&project, &domain, allow_negative_slack),
		Action::App { name, allow_negative_slack } => vitis::application(&project, &name, allow_negative_slack),
		Action::Boot { name, allow_negative_slack } => vitis::boot(&project, &name, allow_negative_slack).map(drop),
		Action::FlashTargets { server } => vitis::flash_targets(&project, &server),
		Action::Flash { name, server, target_name, flash_type, offset, write, .. } => {
			vitis::flash(&project, &name, &server, &target_name, &flash_type, offset, write)
		}
		Action::Sources { test, target } => {
			let selected = project.select(test.as_deref(), target.as_deref())?;
			let plan = plan::compile_order(&project, selected)?;
			for (index, file) in plan.files.iter().enumerate() {
				println!("{}\t{}\t{}", index + 1, file.library, file.label);
			}
			Ok(())
		}
		Action::Test { name, simulator, waves, no_cache } => {
			sim::run(&project, name.as_deref(), simulator.as_deref(), waves, !no_cache)
		}
	}
}

fn main() -> ExitCode
{
	match run(Cli::parse()) {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("error: {error:#}");
			ExitCode::FAILURE
		}
	}
}
