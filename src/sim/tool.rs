// tool.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Keep dialect and command-line differences at the tool boundary.

use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use anyhow::Result;

use super::Job;
use super::Simulator;
use crate::plan::File;

impl Simulator
{
	/// Simulator name used in manifests, output paths and PATH lookups.
	pub(super) fn name(self) -> &'static str
	{
		match self {
			Self::Nvc => "nvc",
			Self::Ghdl => "ghdl",
		}
	}

	/// An explicit machine-local executable takes precedence over PATH.
	pub(super) fn executable(self) -> Result<PathBuf>
	{
		let variable = match self {
			Self::Nvc => "SHIRAN_NVC",
			Self::Ghdl => "SHIRAN_GHDL",
		};
		let binary = format!("{}{}", self.name(), std::env::consts::EXE_SUFFIX);
		crate::process::executable(&binary, variable)
	}

	fn stage(self, executable: &Path, library: &str, stage: &str) -> Command
	{
		let mut command = Command::new(executable);
		let work = format!("--work={library}");
		match self {
			Self::Nvc => command.args(["--std=2008", "-L.", &work, stage]),
			Self::Ghdl => command.args([stage, "--std=08", &work]),
		};
		command
	}

	/// Analyse one source in its own logical library.
	pub(super) fn analyse(self, executable: &Path, file: &File) -> Command
	{
		let mut command = self.stage(executable, &file.library, "-a");
		command.arg(&file.path);
		command
	}

	/// NVC specialises its top during elaboration; GHDL takes overrides at run time.
	pub(super) fn elaborate(self, executable: &Path, job: &Job<'_>) -> Command
	{
		let mut command = self.stage(executable, &job.plan.library, "-e");
		if self == Self::Nvc {
			for generic in &job.options.generics {
				command.arg("-g").arg(generic);
			}
		}
		command.arg(&job.plan.unit);
		command
	}

	/// Stop on assertion errors, independently of the HDL and wall-clock limits.
	pub(super) fn simulate(self, executable: &Path, job: &Job<'_>, waves: bool) -> Command
	{
		let mut command = self.stage(executable, &job.plan.library, "-r");
		command.arg(&job.plan.unit);
		match self {
			Self::Nvc => {
				command.arg("--exit-severity=error");
				if waves {
					command.args(["--format=vcd", "--wave=trace.vcd"]);
				}
			}
			Self::Ghdl => {
				for generic in &job.options.generics {
					command.arg(format!("-g{generic}"));
				}
				command.arg("--assert-level=error");
				if waves {
					command.arg("--vcd=trace.vcd");
				}
			}
		}
		command.arg(format!("--stop-delta={}", job.options.delta_cycles));
		if let Some(time) = &job.options.simulation_time {
			command.arg(format!("--stop-time={time}"));
		}
		command
	}

	/// Provisional positive evidence after a zero exit. Both tools can reach
	/// a time limit with status zero, and NVC may do so without a diagnostic.
	pub(super) fn finished(self, log: &str) -> bool
	{
		match self {
			Self::Ghdl => log.lines().any(|line| {
				let Some(message) = line.strip_prefix("simulation finished @") else {
					return false;
				};
				let time = message.strip_suffix(" with status 0").unwrap_or(message);
				time.starts_with(|c: char| c.is_ascii_digit()) && !time.contains(char::is_whitespace)
			}),
			Self::Nvc => {
				// A user `report "FINISH called"` produces the same first
				// line as std.env.finish. Require the procedure frame too.
				log.lines().zip(log.lines().skip(1)).any(|(line, frame)| {
					line.starts_with("** Note: ")
						&& (line.ends_with(": FINISH called") || line.ends_with(": FINISH called with status 0"))
						&& frame.trim_start().starts_with("Procedure FINISH [")
				})
			}
		}
	}
}
