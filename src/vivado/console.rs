// console.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Present live Vivado output without filtering the transcript used for validation.

use std::collections::VecDeque;
use std::io;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use anyhow::Result;

use crate::process;
use crate::process::Log;

static VERBOSE: AtomicBool = AtomicBool::new(false);

/// Enable full Vivado output for every session in this CLI invocation,
/// including intermediate builds for software and upgrade commands.
pub(crate) fn enable_verbose()
{
	VERBOSE.store(true, Ordering::Relaxed);
}

/// Mirror the full stream or a line-oriented summary to stderr. Console
/// write failures must not affect the tool's result or the saved log.
pub(super) fn run(command: Command, dir: &Path, limit: Duration, retention: Log) -> Result<()>
{
	if VERBOSE.load(Ordering::Relaxed) {
		return process::run_logged(command, dir, "vivado", limit, &mut io::stderr(), retention).map(drop);
	}

	let mut summary = Summary::new(io::stderr());
	let result = process::run_logged(command, dir, "vivado", limit, &mut summary, retention);
	let _ = summary.finish(result.is_err());
	result.map(drop)
}

/// Vivado often puts pin lists or paths on unlabelled lines. Apply the
/// same message boundaries to the live stream and final error summary.
pub(super) fn continuation(line: &str) -> bool
{
	!line.is_empty()
		&& !line
			.split_once(':')
			.is_some_and(|(label, _)| label.bytes().all(|c| c.is_ascii_alphabetic() || c == b' '))
}

struct Summary<W>
{
	output: W,
	pending: Vec<u8>,
	context_left: usize,
	warnings: usize,
	tail: VecDeque<String>,
}

impl<W: Write> Summary<W>
{
	fn new(output: W) -> Self
	{
		Self {
			output,
			pending: Vec::new(),
			context_left: 0,
			warnings: 0,
			tail: VecDeque::new(),
		}
	}

	fn line(&mut self) -> io::Result<()>
	{
		let text = String::from_utf8_lossy(&self.pending);
		let line = text.trim_end();
		let label = line.trim_start();
		let diagnostic = label.starts_with("ERROR:")
			|| label.starts_with("CRITICAL WARNING:")
			|| label.starts_with("FATAL:")
			|| label.starts_with("SHIRAN: ERROR:");
		let continued = self.context_left > 0 && continuation(line);
		self.context_left = if diagnostic {
			4096
		} else if continued {
			self.context_left.saturating_sub(line.len() + 1)
		} else {
			0
		};

		if diagnostic || continued || label.starts_with("SHIRAN:") {
			self.tail.clear();
			writeln!(self.output, "{line}")?;
		} else if label.starts_with("WARNING:") {
			self.warnings += 1;
		} else if !line.is_empty() && !label.starts_with("INFO:") {
			// A failing launcher (e.g. a missing shared library) may never
			// reach Vivado or emit a labelled error.
			if self.tail.len() == 3 {
				self.tail.pop_front();
			}
			self.tail.push_back(line.to_owned());
		}
		self.pending.clear();
		Ok(())
	}

	fn finish(mut self, failed: bool) -> io::Result<()>
	{
		if !self.pending.is_empty() {
			self.line()?;
		}
		if failed {
			for line in self.tail {
				writeln!(self.output, "{line}")?;
			}
		}
		if self.warnings != 0 {
			let suffix = if self.warnings == 1 { "" } else { "s" };
			writeln!(
				self.output,
				"Vivado: {} warning{suffix} (use --verbose for details)",
				self.warnings
			)?;
		}
		Ok(())
	}
}

impl<W: Write> Write for Summary<W>
{
	fn write(&mut self, bytes: &[u8]) -> io::Result<usize>
	{
		// Reads can end anywhere, including within a diagnostic prefix
		// or UTF-8 character. Bound only the live preview of a long line.
		const LIMIT: usize = 16 * 1024;
		for part in bytes.split_inclusive(|&byte| byte == b'\n') {
			let count = part.len().min(LIMIT - self.pending.len());
			self.pending.extend_from_slice(&part[..count]);
			if part.ends_with(b"\n") {
				self.line()?;
			}
		}
		Ok(bytes.len())
	}

	fn flush(&mut self) -> io::Result<()>
	{
		self.output.flush()
	}
}

#[cfg(test)]
mod tests
{
	use super::*;

	#[test]
	fn diagnostics_survive_split_labels_and_characters_and_an_unterminated_last_line()
	{
		let mut output = Vec::new();
		let mut summary = Summary::new(&mut output);
		summary.write_all(&vec![b'x'; 100_000]).unwrap();
		for byte in "\nWARNING: board\r\nCRITICAL WARNING: pin\r\n/entrée\r\nINFO: next\r\nERROR: failed".bytes() {
			summary.write_all(&[byte]).unwrap();
		}
		summary.finish(true).unwrap();
		assert_eq!(
			String::from_utf8(output).unwrap(),
			"CRITICAL WARNING: pin\n/entrée\nERROR: failed\nVivado: 1 warning (use --verbose for details)\n"
		);
	}
}
