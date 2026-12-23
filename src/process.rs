// process.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Resolve external tools and run each stage with a log and a wall-clock watchdog.

pub(crate) mod interrupt;

use std::fs::File;
use std::io::Read;
use std::io::Seek;
use std::io::SeekFrom;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;
use command_group::CommandGroup;

/// Provide a private working directory for tools that mishandle unquoted
/// paths internally, only if the original directory needs quoting.
pub(crate) fn vendor_scratch(root: &Path, stage: &str) -> Result<Option<tempfile::TempDir>>
{
	let needs_quoting =
		|path: &Path| path.to_string_lossy().contains(|c: char| c.is_whitespace() || "[]$;{}\"".contains(c));
	if !needs_quoting(root) {
		return Ok(None);
	}

	let base = std::env::temp_dir().canonicalize().context("locating the temporary directory")?;
	ensure!(
		!needs_quoting(&base),
		"{stage} needs a temporary directory without spaces or Tcl metacharacters; check TMPDIR or TEMP"
	);
	Ok(Some(
		tempfile::Builder::new().prefix(&format!("shiran-{stage}-")).tempdir_in(base)?,
	))
}

/// Accept an explicit hardware server endpoint, not a URL or a vendor default.
pub(crate) fn check_server(server: &str) -> Result<()>
{
	let (host, port) = server.split_once(':').context("expected --server HOST:PORT")?;
	ensure!(
		host.starts_with(|c: char| c.is_ascii_alphanumeric())
			&& host.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
			&& port.bytes().all(|c| c.is_ascii_digit())
			&& port.parse::<u16>().is_ok_and(|p| p > 0),
		"expected --server HOST:PORT"
	);
	Ok(())
}

/// Resolve a tool without a configuration entry, e.g. a compiler override.
pub(crate) fn executable(binary: &str, variable: &str) -> Result<PathBuf>
{
	Ok(resolve_executable(binary, variable, None)?.0)
}

/// Resolve an override, a configured choice or PATH, returning the selected
/// path and its origin. Never skip a broken choice or resolve launcher symlinks.
pub(crate) fn resolve_executable<'a>(
	binary: &str,
	variable: &'a str,
	configured: Option<(&'a str, PathBuf)>,
) -> Result<(PathBuf, &'a str)>
{
	let explicit = std::env::var_os(variable).map(|value| (variable, PathBuf::from(value))).or(configured);
	if let Some((origin, path)) = explicit {
		ensure!(
			path.is_absolute(),
			"{origin} must be an absolute path: {}",
			path.display()
		);
		ensure!(runnable(&path), "{origin}: {binary} not executable: {}", path.display());
		return Ok((path, origin));
	}

	for directory in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
		if directory.as_os_str().is_empty() {
			continue;
		}
		let candidate = directory.join(binary);
		if runnable(&candidate) {
			return Ok((std::path::absolute(candidate)?, "PATH"));
		}
	}
	bail!("{binary} not found on PATH; set {variable} to its absolute path")
}

/// Check for an executable file, not whether the host can actually launch it.
pub(crate) fn runnable(path: &Path) -> bool
{
	let Ok(metadata) = path.metadata() else {
		return false;
	};
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		if metadata.permissions().mode() & 0o111 == 0 {
			return false;
		}
	}
	metadata.is_file()
}

/// Keep the full version banner on disk and show its first line in the plan.
pub(crate) fn version(command: Command, dir: &Path, tool: &str) -> Result<String>
{
	let banner = run(
		command,
		dir,
		&format!("{tool}-version"),
		Duration::from_secs(10),
		&mut std::io::sink(),
	)?;
	banner
		.trim()
		.lines()
		.next()
		.map(str::to_owned)
		.with_context(|| format!("no version reported by {tool}"))
}

/// Query installed library locations without streaming a help page to the user.
pub(crate) fn configuration(command: Command, dir: &Path, tool: &str) -> Result<String>
{
	capture(command, dir, &format!("{tool}-config"), Duration::from_secs(10))
}

/// Read a complete bounded response. Never select a hardware target from
/// a truncated listing: an earlier row could have the same name.
pub(crate) fn capture(command: Command, dir: &Path, stage: &str, limit: Duration) -> Result<String>
{
	run(command, dir, stage, limit, &mut std::io::sink())?;
	let path = dir.join(format!("{stage}.log"));
	if path.metadata()?.len() > 1024 * 1024 {
		bail!("unexpectedly large output from {stage}; see {}", path.display());
	}
	Ok(std::fs::read_to_string(path)?)
}

/// Stream a stage to stderr and retain its full log in `dir`. Commands run
/// there unless they specify a separate working directory. Return only the
/// tail for completion checks so a noisy bench cannot exhaust memory.
pub(crate) fn execute(command: Command, dir: &Path, stage: &str, limit: Duration) -> Result<String>
{
	run(command, dir, stage, limit, &mut std::io::stderr())
}

fn run(command: Command, dir: &Path, stage: &str, limit: Duration, stream: &mut impl Write) -> Result<String>
{
	run_logged(command, dir, stage, limit, stream, Log::Retained)
}

/// Temporary logs are saved separately by the caller. Never advertise a
/// disappearing path in a process error.
pub(crate) enum Log
{
	Retained,
	Temporary,
}

/// Mirror the tool's output to a caller-selected stream. The log on disk
/// and the returned tail always contain the original, unfiltered bytes
/// (with lossy UTF-8 conversion for the tail).
pub(crate) fn run_logged(
	mut command: Command,
	dir: &Path,
	stage: &str,
	limit: Duration,
	stream: &mut impl Write,
	retention: Log,
) -> Result<String>
{
	let log = dir.join(format!("{stage}.log"));
	let hint = || match retention {
		Log::Retained => format!("; see {}", log.display()),
		Log::Temporary => String::new(),
	};
	let output = File::create(&log)?;
	let mut reader = File::open(&log)?;
	let started = Instant::now();

	// Redirect both streams to the same file. Unlike pipes, the log cannot
	// deadlock a child while the parent checks the deadline.
	if command.get_current_dir().is_none() {
		command.current_dir(dir);
	}
	interrupt::check()?;
	let mut child = command
		.stdin(Stdio::null())
		.stdout(output.try_clone()?)
		.stderr(output)
		.group_spawn()
		.with_context(|| format!("starting {stage}: {:?}", command.get_program()))?;

	let mut buffer = [0; 8192];
	loop {
		if let Some(status) = child.try_wait()? {
			let _ = std::io::copy(&mut reader, stream);
			if !status.success() {
				bail!("{stage} failed ({status}){}", hint());
			}
			break;
		}

		// GHDL may start a separate native simulation executable. Killing
		// the launcher alone would leave that simulation running.
		if interrupt::check().is_err() || started.elapsed() >= limit {
			let _ = child.kill();
			child.wait()?;
			interrupt::check()?;
			bail!("{stage} timed out after {limit:?}{}", hint());
		}

		let count = reader.read(&mut buffer)?;
		if count == 0 {
			thread::sleep(Duration::from_millis(5));
		} else {
			let _ = stream.write_all(&buffer[..count]);
		}
	}

	let length = reader.metadata()?.len();
	reader.seek(SeekFrom::Start(length.saturating_sub(32 * 1024)))?;
	let mut tail = Vec::new();
	reader.read_to_end(&mut tail)?;
	Ok(String::from_utf8_lossy(&tail).into_owned())
}
