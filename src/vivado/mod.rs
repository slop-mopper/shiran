// mod.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Non-project Vivado builds. No saved XPR, hardware connection or previous
//! build directory is needed to reach any of the stopping points.

mod catalogue;
mod hardware;
mod inspect;
mod script;
mod upgrade;
mod xpr;
mod xsa;

use std::fs;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;
pub(crate) use catalogue::create_ip;
pub(crate) use catalogue::list_ip;
pub(crate) use hardware::JtagAction;
pub(crate) use hardware::devices;
pub(crate) use hardware::jtag;
pub(crate) use inspect::check;
pub(crate) use inspect::preview;
pub(crate) use upgrade::upgrade;
pub(crate) use xpr::export_xpr;
pub(crate) use xpr::import_xpr;

use crate::manifest::Project;
use crate::manifest::Target;
use crate::process;
use crate::tools::Launcher;

/// Last stage to run. Each invocation builds its prerequisites from source.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Goal
{
	Synth,
	ExportXpr,
	Impl
	{
		allow_negative_slack: bool,
	},
	Build
	{
		allow_negative_slack: bool,
	},
	ExportHw
	{
		allow_negative_slack: bool,
	},
}

impl Goal
{
	fn name(self) -> &'static str
	{
		match self {
			Self::Synth => "synth",
			Self::ExportXpr => "export-xpr",
			Self::Impl { .. } => "impl",
			Self::Build { .. } => "build",
			Self::ExportHw { .. } => "export-hw",
		}
	}

	fn allow_negative_slack(self) -> bool
	{
		match self {
			Self::Synth | Self::ExportXpr => false,
			Self::Impl { allow_negative_slack }
			| Self::Build { allow_negative_slack }
			| Self::ExportHw { allow_negative_slack } => allow_negative_slack,
		}
	}
}

fn select<'a>(project: &'a Project, target: Option<&str>) -> Result<(&'a str, &'a Target, &'a str)>
{
	let (name, target) = match target {
		Some(name) => project.targets.get_key_value(name).with_context(|| format!("unknown target '{name}'"))?,
		None => {
			ensure!(!project.targets.is_empty(), "no hardware targets defined");
			ensure!(
				project.targets.len() == 1,
				"multiple hardware targets: select --target NAME"
			);
			project.targets.first_key_value().context("missing hardware target")?
		}
	};
	let release = project.vivado.as_deref().context("pin vivado to a release in the root manifest")?;
	Ok((name, target, release))
}

/// Plan one pinned RTL target, run the embedded Tcl and validate fresh outputs.
/// Keep the complete build directory, even when Vivado fails.
pub(crate) fn run(project: &Project, target: Option<&str>, profile: Option<&str>, goal: Goal) -> Result<()>
{
	let (name, target, release) = select(project, target)?;
	let (_, outcome) = build(project, name, target, profile, release, goal)?;
	if matches!(outcome, Outcome::Pass) {
		println!("PASS  {name} [{}]", goal.name());
	}
	Ok(())
}

/// Return only the fresh, validated export directory. Do not announce a final
/// pass when this is a prerequisite for a software command.
pub(crate) fn handoff(
	project: &Project,
	target: Option<&str>,
	profile: Option<&str>,
	allow_negative_slack: bool,
) -> Result<PathBuf>
{
	let (name, target, release) = select(project, target)?;
	let goal = Goal::ExportHw { allow_negative_slack };
	Ok(build(project, name, target, profile, release, goal)?.0)
}

fn build(
	project: &Project,
	name: &str,
	target: &Target,
	profile: Option<&str>,
	release: &str,
	goal: Goal,
) -> Result<(PathBuf, Outcome)>
{
	// Keep the optional export scratch directory alive until Vivado exits.
	let scratch = if matches!(goal, Goal::ExportHw { .. }) {
		// Vivado's internal write_bitstream call does not quote the absolute .Xil path.
		process::vendor_scratch(&project.root, "xsa")?
	} else {
		None
	};
	let script = script::generate(
		project,
		target,
		profile,
		goal,
		release,
		scratch.as_ref().map(|dir| dir.path()),
		&target.exports(project)?,
	)
	.with_context(|| format!("planning target '{name}'"))?;
	println!(
		"PLAN  {} ({}, profile: {})",
		name,
		target.part,
		profile.unwrap_or("none")
	);
	launch(project, release, Mode::Batch, script, |dir| {
		let outcome = verify(dir, goal, target, release)?;
		if matches!(goal, Goal::Build { .. } | Goal::ExportHw { .. }) && dir.join("design.ltx").try_exists()? {
			hardware::record_probes(dir, name, &target.part, profile, release)?;
		}
		if matches!(outcome, Outcome::TimingException) {
			eprintln!(
				"WARNING: {name} [{}] failed timing closure; accepted by --allow-failed-timing-closure. See {}",
				goal.name(),
				dir.join("timing.rpt").display()
			);
		}
		Ok((dir.to_owned(), outcome))
	})
}

/// Which type of Vivado export to open and capture.
#[derive(Clone, Copy)]
pub(crate) enum Editor
{
	Ip,
	Block,
}

/// Start an empty diagram for the pinned part without loading project inputs.
/// Only a deliberate export produces a candidate; the manifest is never changed.
pub(crate) fn create_block(project: &Project, target: Option<&str>, module: &str) -> Result<()>
{
	let (name, target, release) = select(project, target)?;
	let script = script::editor(target, release, Editor::Block, module, None)?;
	println!("CREATE  {module} ({name}, {})", target.part);
	println!("Build the diagram, run shiran_export in the Tcl Console, then close Vivado.");
	launch(project, release, Mode::Editor(Editor::Block), script, |dir| {
		review_candidate(dir, "block design", module)?;
		println!("After review, use [bd.{module}] and enable it in [target.{name}].bd");
		Ok(())
	})
}

/// Open a private copy in Vivado. Require a deliberate export, not merely a
/// successful GUI exit. Never replace a project input or discard the workspace.
pub(crate) fn edit(project: &Project, target: Option<&str>, editor: Editor, module: &str) -> Result<()>
{
	let (name, target, release) = select(project, target)?;
	let exports = target.exports(project)?;
	let (kind, entries) = match editor {
		Editor::Ip => ("IP", exports.ips),
		Editor::Block => ("block design", exports.blocks),
	};
	let (_, path) = entries
		.into_iter()
		.find(|(entry, _)| *entry == module)
		.with_context(|| format!("{kind} '{module}' not enabled for target '{name}'"))?;
	let script = script::editor(target, release, editor, module, Some(&path))?;
	println!("EDIT  {module} ({name}, {})", target.part);
	println!("After accepting the changes, run shiran_export in the Tcl Console, then close Vivado.");
	launch(project, release, Mode::Editor(editor), script, |dir| {
		review_candidate(dir, kind, module)?;
		println!("Original unchanged: {}", path.display());
		Ok(())
	})
}

fn review_candidate(dir: &Path, kind: &str, module: &str) -> Result<()>
{
	let exported = fs::read_to_string(dir.join("exported.txt"))
		.with_context(|| format!("no confirmed {kind} export; workspace retained, project unchanged"))?;
	ensure!(exported.trim() == module, "wrong {kind} export record");
	verify_file(dir, "candidate.tcl", b"")?;
	println!("Review: {}", dir.join("candidate.tcl").display());
	Ok(())
}

enum Mode
{
	Batch,
	Import,
	Catalogue,
	Hardware,
	Debug,
	Editor(Editor),
}

/// Use the same release check and launcher environment for every mode.
/// Validate the session-specific evidence before reporting success.
fn launch<T>(
	project: &Project,
	release: &str,
	mode: Mode,
	script: String,
	verify: impl FnOnce(&Path) -> Result<T>,
) -> Result<T>
{
	let executable = project.local.vivado(release, false)?;
	let output = project.root.join(".shiran");
	fs::create_dir_all(&output)?;
	let prefix = match mode {
		Mode::Batch => "build-",
		Mode::Import => unreachable!("imports use private temporary storage"),
		Mode::Catalogue => "catalogue-",
		Mode::Hardware => "hardware-",
		Mode::Debug => "debug-",
		Mode::Editor(_) => "edit-",
	};
	let mut dir = tempfile::Builder::new().prefix(prefix).tempdir_in(output)?.keep();
	if let Mode::Editor(editor) = mode {
		// write_ip_tcl embeds the working directory's leaf as the fallback
		// project name. Keep the random session ID out of exported text.
		dir.push(match editor {
			Editor::Ip => "shiran_ip",
			Editor::Block => "shiran_bd",
		});
		fs::create_dir(&dir)?;
	}
	launch_in(&dir, &executable, release, mode, script, verify)
}

/// Run one session in a fresh directory. An upgrade uses different launchers
/// within a single invocation, without changing the parent's environment.
fn launch_in<T>(
	dir: &Path,
	executable: &Launcher,
	release: &str,
	mode: Mode,
	script: String,
	verify: impl FnOnce(&Path) -> Result<T>,
) -> Result<T>
{
	let (source, log) = match mode {
		Mode::Batch | Mode::Import => ("build.tcl", "vivado.log"),
		Mode::Catalogue => ("catalogue.tcl", "vivado.log"),
		Mode::Hardware => ("hardware.tcl", "vivado.log"),
		Mode::Debug => ("hardware.tcl", "debug.log"),
		Mode::Editor(_) => ("edit.tcl", "editor.log"),
	};
	fs::write(dir.join(source), script)?;
	// Keep catalogue stdout suitable for piping: one IP per line, no banner.
	let status = |line: String| {
		if matches!(mode, Mode::Catalogue) {
			eprintln!("{line}");
		} else {
			println!("{line}");
		}
	};
	if !matches!(mode, Mode::Import) {
		status(format!("Artefacts: {}", dir.display()));
	}
	status(format!(
		"TOOL  Vivado (required: {release}) ({})",
		executable.path.display()
	));

	// Only fixed arguments reach the launcher. Paths and design settings
	// are Tcl data, not shell arguments, even when using vivado.bat.
	let mut command = executable.vivado_command();
	match mode {
		Mode::Batch | Mode::Import | Mode::Catalogue | Mode::Hardware => {
			command.args(["-mode", "batch", "-notrace", "-nojournal", "-nolog"])
		}
		// In GUI mode the Tcl Console is not mirrored to stdout.
		Mode::Editor(_) | Mode::Debug => command.args(["-mode", "gui", "-notrace", "-nojournal", "-log", log]),
	};
	command.args(["-source", source]);

	let limit = if matches!(mode, Mode::Hardware) { 300 } else { 12 * 3600 };
	let execute = if matches!(mode, Mode::Import) {
		process::execute_temporary
	} else {
		process::execute
	};
	let result = execute(command, dir, "vivado", Duration::from_secs(limit));
	let actual = fs::read_to_string(dir.join("version.txt")).unwrap_or_default();
	let stage = fs::read_to_string(dir.join("stage.txt")).unwrap_or_else(|_| "launch".into());
	let diagnostic = || {
		let label = format!("Vivado stage '{}'", stage.trim());
		if matches!(mode, Mode::Import) {
			label
		} else {
			format!("{label}; see {}", dir.join(log).display())
		}
	};
	if !actual.is_empty() {
		ensure!(
			actual.trim() == release,
			"{}: expected {release}, found {}",
			diagnostic(),
			actual.trim()
		);
		status(format!("TOOL  Vivado {}", actual.trim()));
	}
	result.with_context(|| match mode {
		Mode::Batch | Mode::Catalogue | Mode::Hardware => format!("Vivado stage '{}'", stage.trim()),
		Mode::Import => match log_diagnostic(dir).ok().flatten() {
			Some(message) => format!("{}: {message}", diagnostic()),
			None => diagnostic(),
		},
		Mode::Editor(_) | Mode::Debug => diagnostic(),
	})?;
	ensure!(!actual.is_empty(), "{}: no Vivado version reported", diagnostic());
	verify(dir).with_context(diagnostic)
}

enum Outcome
{
	Pass,
	TimingException,
}

/// Vendor warnings about rejected constraints can leave plausible-looking
/// files. Do not rely just on Tcl's exit code or on artefact names.
fn verify_completion(dir: &Path, goal: Goal) -> Result<()>
{
	if let Some(warning) = session_result(dir, goal.name())? {
		bail!("{warning}");
	}
	Ok(())
}

/// A migration can still test reconstruction after a critical warning, but
/// must not publish its results. Errors always stop the current operation.
fn session_result(dir: &Path, expected: &str) -> Result<Option<String>>
{
	let issue = log_diagnostic(dir)?;
	if let Some(message) = &issue
		&& message.starts_with("ERROR:")
	{
		bail!("{message}");
	}
	let completed = fs::read_to_string(dir.join("completed.txt")).context("missing build completion record")?;
	ensure!(completed.trim() == expected, "wrong build completion record");
	Ok(issue)
}

/// Prefer the first error over any earlier critical warning. A Vivado
/// message can put the actual path or pin list on the following lines.
fn log_diagnostic(dir: &Path) -> Result<Option<String>>
{
	let log = BufReader::new(fs::File::open(dir.join("vivado.log"))?);
	let mut lines = log.split(b'\n').peekable();
	let mut warning = None;
	while let Some(line) = lines.next() {
		let line = line?;
		let error = line.starts_with(b"ERROR:");
		if !error && (warning.is_some() || !line.starts_with(b"CRITICAL WARNING:")) {
			continue;
		}

		// Bound the summary, not the transcript. Leave the next labelled
		// message for the outer loop, especially an ERROR after a warning.
		let mut message = String::from_utf8_lossy(&line).trim_end().to_owned();
		while let Some(Ok(next)) = lines.peek() {
			let text = String::from_utf8_lossy(next);
			let text = text.trim_end();
			if text.is_empty()
				|| text
					.split_once(':')
					.is_some_and(|(label, _)| label.bytes().all(|c| c.is_ascii_alphabetic() || c == b' '))
			{
				break;
			}
			if message.len() + text.len() > 4096 {
				message.push_str("\n…");
				break;
			}
			message.push('\n');
			message.push_str(text);
			lines.next();
		}
		if error {
			return Ok(Some(message));
		}
		warning = Some(message);
	}
	Ok(warning)
}

fn verify(dir: &Path, goal: Goal, target: &Target, release: &str) -> Result<Outcome>
{
	verify_completion(dir, goal)?;
	verify_file(dir, "synth.dcp", b"PK\x03\x04")?;
	verify_file(dir, "synth-utilisation.rpt", b"")?;
	let mut outcome = Outcome::Pass;
	if goal != Goal::Synth {
		verify_file(dir, "routed.dcp", b"PK\x03\x04")?;
		for report in ["route.rpt", "utilisation.rpt", "timing.rpt"] {
			verify_file(dir, report, b"")?;
		}
		let slack = fs::read_to_string(dir.join("slack.txt")).context("missing timing results")?;
		let values = slack
			.split_whitespace()
			.map(str::parse::<f64>)
			.collect::<Result<Vec<_>, _>>()
			.context("invalid timing slack")?;
		ensure!(
			values.len() == 2 && values.iter().all(|value| value.is_finite()),
			"invalid timing slack: {}",
			slack.trim()
		);
		println!("Timing: setup {} ns, hold {} ns", values[0], values[1]);
		if values.iter().any(|value| *value < 0.0) {
			ensure!(goal.allow_negative_slack(), "negative timing slack: {}", slack.trim());
			outcome = Outcome::TimingException;
		}
	}
	if matches!(goal, Goal::ExportHw { .. }) {
		verify_file(dir, "design.xsa", b"PK\x03\x04")?;
		xsa::validate_and_extract(dir, target, release).context("validating design.xsa")?;
		println!("Hardware: {}", dir.join("design.xsa").display());
	}
	if matches!(goal, Goal::Build { .. }) {
		verify_file(dir, "design.bit", BIT_HEADER)?;
	}
	if matches!(goal, Goal::Build { .. } | Goal::ExportHw { .. }) {
		println!("Bitstream: {}", dir.join("design.bit").display());
	}
	Ok(outcome)
}

const BIT_HEADER: &[u8] = b"\x00\x09\x0f\xf0\x0f\xf0\x0f\xf0\x0f\xf0\x00";

/// Reject missing, empty and misidentified files. A header check is not a
/// full DCP or bitstream parser.
fn verify_file(dir: &Path, name: &str, header: &[u8]) -> Result<()>
{
	let path = dir.join(name);
	let metadata = path.symlink_metadata().with_context(|| format!("missing {name}"))?;
	ensure!(
		metadata.is_file() && metadata.len() > header.len() as u64,
		"empty or invalid {name}"
	);
	let mut prefix = vec![0; header.len()];
	fs::File::open(&path)?.read_exact(&mut prefix)?;
	ensure!(prefix == header, "invalid {name} header");
	Ok(())
}
