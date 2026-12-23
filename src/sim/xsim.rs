// xsim.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Batch XSim, using one pinned Vivado installation for all three stages.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::fs;
use std::io::BufRead;
use std::io::BufReader;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;

use super::Job;
use super::Options;
use crate::plan::File;
use crate::plan::Language;
use crate::plan::Top;
use crate::process;

/// Check only selected XSim runs. Report text is compared as data, not Tcl.
pub(super) fn validate(options: &Options) -> Result<()>
{
	let marker = &options.xsim_pass;
	ensure!(
		!marker.trim().is_empty() && !marker.contains(char::is_control),
		"xsim_pass must be a non-empty, single-line message"
	);
	// On Windows the command is forwarded by xelab.bat. Do not put
	// arbitrary string generics through cmd.exe.
	#[cfg(windows)]
	for generic in &options.generics {
		ensure!(
			generic.bytes().all(|c| c.is_ascii_alphanumeric() || b"_=.+-".contains(&c)),
			"unsupported generic characters for xelab.bat"
		);
	}
	Ok(())
}

fn sibling(vivado: &Path, name: &str) -> PathBuf
{
	let mut path = vivado.with_file_name(name);
	if cfg!(windows) {
		path.set_extension("bat");
	}
	path
}

/// Resolve only the compilers needed by the selected XSim jobs, all
/// beside the same Vivado launcher rather than independently on PATH.
pub(super) fn resolve(jobs: &[Job<'_>]) -> Result<PathBuf>
{
	let binary = if cfg!(windows) { "vivado.bat" } else { "vivado" };
	let vivado = process::executable(binary, "SHIRAN_VIVADO")?;
	let mut tools = BTreeSet::from(["xelab", "xsim"]);
	for job in jobs.iter().filter(|job| job.tools.contains(&super::Backend::Xsim)) {
		for file in &job.plan.files {
			tools.insert(if file.language == Language::Vhdl {
				"xvhdl"
			} else {
				"xvlog"
			});
		}
	}
	for name in tools {
		let path = sibling(&vivado, name);
		ensure!(path.is_file(), "missing XSim launcher: {}", path.display());
	}
	Ok(vivado)
}

/// XSim's --version omits patch suffixes such as _AR76780. The adjacent
/// Vivado launcher reports the full release before any analysis is started.
pub(super) fn check_release(vivado: &Path, expected: &str, dir: &Path) -> Result<()>
{
	let mut command = Command::new(vivado);
	command.arg("-version");
	let banner = process::capture(command, dir, "xsim-version", Duration::from_secs(30))?;
	let actual = banner
		.lines()
		.find_map(|line| {
			let mut words = line.split_whitespace();
			if words.next()?.eq_ignore_ascii_case("vivado") {
				return words.next()?.strip_prefix('v');
			}
			None
		})
		.with_context(|| {
			format!(
				"cannot identify Vivado release; see {}",
				dir.join("xsim-version.log").display()
			)
		})?;
	println!("TOOL  XSim {actual} ({})", sibling(vivado, "xsim").display());
	ensure!(
		actual == expected,
		"expected Vivado {expected} for XSim, found {actual}"
	);
	Ok(())
}

/// Convert canonical Windows paths to XSim's portable spelling. Keep
/// literal backslashes on Unix visible to the caller for staging.
fn tool_path(path: &Path) -> Result<String>
{
	let path = path.to_str().context("XSim needs UTF-8 paths")?;
	#[cfg(windows)]
	let path = match path.strip_prefix(r"\\?\UNC\") {
		Some(share) => format!("//{share}"),
		None => path.strip_prefix(r"\\?\").unwrap_or(path).to_owned(),
	}
	.replace('\\', "/");
	Ok(path.to_owned())
}

/// A single compiler invocation avoids a launcher start per file. `nosort`
/// preserves the planner's order, including explicit-order designs.
fn vhdl_sources(files: &[File], start: usize, cwd: &Path) -> Result<String>
{
	let mut text = String::new();
	for (index, file) in (start..).zip(files) {
		let path = tool_path(&file.path)?;
		// Even inside quotes xvhdl expands $VAR and treats a literal
		// backslash as a separator. Never let it select a different file.
		if path.contains(['"', '$', '\\']) || path.contains(char::is_control) {
			let name = format!("source-{index}.vhd");
			fs::copy(&file.path, cwd.join(&name)).with_context(|| format!("staging {}", file.label))?;
			println!("INPUT {name}: {}", file.label);
			writeln!(text, "vhdl2008 {} \"{name}\"", file.library)?;
		} else {
			writeln!(text, "vhdl2008 {} \"{path}\"", file.library)?;
		}
	}
	text.push_str("nosort\n");
	Ok(text)
}

/// Pass source and include paths as separate arguments to avoid variable
/// expansion in .prj files. Even then xvlog treats a literal backslash as
/// a separator. Stage such leaves, maintaining the source-directory fallback.
fn verilog_input(command: &mut Command, file: &File, index: usize, cwd: &Path) -> Result<()>
{
	let mut path = tool_path(&file.path)?;
	let mut dirs = file.include_dirs.iter().map(|dir| dir.as_path()).collect::<Vec<_>>();
	if path.contains('\\') {
		dirs.push(file.path.parent().context("missing source directory")?);
		let suffix = if file.language == Language::SystemVerilog {
			"sv"
		} else {
			"v"
		};
		path = format!("source-{index}.{suffix}");
		fs::copy(&file.path, cwd.join(&path)).with_context(|| format!("staging {}", file.label))?;
		println!("INPUT {path}: {}", file.label);
	}
	for dir in dirs {
		let dir = tool_path(dir)?;
		ensure!(
			!dir.contains('\\'),
			"xvlog cannot use literal backslashes in include directory {dir}"
		);
		command.arg("--include").arg(dir);
	}
	for define in &file.defines {
		command.arg("--define").arg(define);
	}
	command.arg(path);
	Ok(())
}

/// Preserve even interleaved explicit plans. Batch adjacent VHDL files,
/// but give each Verilog compilation unit its own preprocessor and options.
fn analyse(job: &Job<'_>, vivado: &Path, cwd: &Path, work: &Path) -> Result<()>
{
	let files = &job.plan.files;
	let mut libraries = BTreeSet::new();
	let mut start = 0;
	for group in files.chunk_by(|a, b| a.language == Language::Vhdl && b.language == Language::Vhdl) {
		let file = &group[0];
		let mut command;
		if file.language == Language::Vhdl {
			let name = if start == 0 {
				"sources.prj".to_owned()
			} else {
				format!("sources-{start}.prj")
			};
			let text = vhdl_sources(group, start, cwd)?;
			fs::write(work.join(&name), &text)?;
			if cwd != work {
				fs::write(cwd.join(&name), text)?;
			}
			command = Command::new(sibling(vivado, "xvhdl"));
			command.arg("--prj").arg(name);
		} else {
			command = Command::new(sibling(vivado, "xvlog"));
			command.arg("--work").arg(&file.library);
			if file.language == Language::SystemVerilog {
				command.arg("--sv");
			}
			for lib in &libraries {
				if *lib != file.library {
					command.arg("-L").arg(lib);
				}
			}
			verilog_input(&mut command, file, start, cwd)?;
		}
		let stage = if start == 0 {
			"analyse".to_owned()
		} else {
			format!("analyse-{start}")
		};
		command.current_dir(cwd);
		process::execute(command, work, &stage, job.options.wall)?;
		libraries.extend(group.iter().map(|file| file.library.as_str()));
		start += group.len();
	}
	Ok(())
}

/// Rebuild privately. No XSim library or elaborated snapshot is restored
/// from another directory, even when the HDL analysis plan is identical.
pub(super) fn run(job: &Job<'_>, vivado: &Path, work: &Path, waves: bool) -> Result<()>
{
	let limit = job.options.wall;
	fs::create_dir(work)?;
	// The 2021.1 elaborator's Webtalk helper splits its own absolute
	// script path on spaces. Retain logs and driver files in either case.
	let scratch = process::vendor_scratch(work, "xsim")?;
	let cwd = scratch.as_ref().map_or(work, |dir| dir.path());
	analyse(job, vivado, cwd, work)?;

	let mut elaborate = Command::new(sibling(vivado, "xelab"));
	elaborate.current_dir(cwd).args(["--snapshot", "shiran_sim"]);
	if job.plan.has_verilog() {
		// Mixed-language and cross-library module binding happens here.
		let mut seen = BTreeSet::new();
		for file in &job.plan.files {
			if seen.insert(&file.library) {
				elaborate.arg("-L").arg(&file.library);
			}
		}
	}
	if waves {
		elaborate.args(["--debug", "typical"]);
	}
	for generic in &job.options.generics {
		elaborate.arg("--generic_top").arg(generic);
	}
	elaborate.arg(format!("{}.{}", job.plan.library, job.plan.unit));
	process::execute(elaborate, work, "elaborate", limit)?;

	let mut simulate = Command::new(sibling(vivado, "xsim"));
	simulate.current_dir(cwd).args([
		"shiran_sim",
		"--onerror",
		"quit",
		"--onfinish",
		"quit",
		"--tclbatch",
		"run.tcl",
	]);
	simulate.arg("--maxdeltaid").arg(job.options.delta_cycles.to_string());
	for arg in &job.options.plusargs {
		simulate.arg("--testplusarg").arg(arg);
	}
	let mut script = String::new();
	if waves {
		simulate.args(["--wdb", "trace.wdb"]);
		script.push_str("log_wave -r /*\n");
	}
	// Only a validated integer duration with a known unit can reach Tcl.
	let duration = job.options.simulation_time.as_deref().unwrap_or("all");
	writeln!(script, "run {duration}\nquit")?;
	fs::write(work.join("run.tcl"), &script)?;
	if scratch.is_some() {
		fs::write(cwd.join("run.tcl"), script)?;
	}
	let result = process::execute(simulate, work, "simulate", limit);
	if waves && scratch.is_some() && cwd.join("trace.wdb").is_file() {
		fs::copy(cwd.join("trace.wdb"), work.join("trace.wdb")).context("retaining XSim waveform")?;
	}
	result?;
	let log = work.join("simulate.log");
	completion(&log, &job.options.xsim_pass, job.plan.top).with_context(|| format!("XSim: see {}", log.display()))
}

/// XSim can exit successfully after severity error, failure or finish(1).
/// Scan the full transcript, not just the tail: an early error can be
/// followed by many notes, including the test's usual success report.
fn completion(log: &Path, marker: &str, top: Top) -> Result<()>
{
	let note = format!("Note: {marker}");
	let mut reported = false;
	let mut finished = false;
	let reader = BufReader::new(fs::File::open(log)?);
	for line in reader.split(b'\n') {
		let line = line?;
		let line = String::from_utf8_lossy(&line);
		let line = line.trim_end_matches('\r');
		ensure!(
			!["Error:", "Failure:", "Fatal:", "ERROR:", "FATAL_ERROR:"]
				.iter()
				.any(|prefix| line.starts_with(prefix)),
			"simulation error: {line}"
		);
		if line.starts_with("$finish called at time") {
			finished = reported;
		} else if (top != Top::Module && line == note) || (top != Top::Vhdl && line == marker) {
			reported = true;
		}
	}
	ensure!(
		reported,
		"incomplete: expected exact success message \"{marker}\" (xsim_pass)"
	);
	ensure!(finished, "incomplete: no finish after the success message");
	Ok(())
}
