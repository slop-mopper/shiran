// interrupt.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Opt in only for XPR import. A CLI invocation runs one command. Leave
//! cleanup and stopping the separate vendor process group to the main thread.

use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

use anyhow::Result;
use anyhow::ensure;

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Install cancellation handlers for the rest of this invocation, before
/// creating temporary files or spawning any tools.
#[cfg(unix)]
pub(crate) fn install() -> Result<()>
{
	use nix::sys::signal::SaFlags;
	use nix::sys::signal::SigAction;
	use nix::sys::signal::SigHandler;
	use nix::sys::signal::SigSet;
	use nix::sys::signal::Signal;
	use nix::sys::signal::sigaction;

	extern "C" fn cancel(_: std::ffi::c_int)
	{
		INTERRUPTED.store(true, Ordering::Relaxed);
	}

	let action = SigAction::new(SigHandler::Handler(cancel), SaFlags::SA_RESTART, SigSet::empty());
	for signal in [Signal::SIGINT, Signal::SIGTERM, Signal::SIGHUP] {
		// SAFETY: cancel has static lifetime and only performs a lock-free
		// atomic store. No allocation, I/O or Rust unwinding in the handler.
		unsafe { sigaction(signal, &action)? };
	}
	Ok(())
}

/// Defer Ctrl+C and Ctrl+Break to the importer's normal cleanup path.
#[cfg(windows)]
pub(crate) fn install() -> Result<()>
{
	use windows_sys::Win32::System::Console::CTRL_BREAK_EVENT;
	use windows_sys::Win32::System::Console::CTRL_C_EVENT;
	use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;

	extern "system" fn cancel(event: u32) -> i32
	{
		if matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
			INTERRUPTED.store(true, Ordering::Relaxed);
			return 1;
		}
		0
	}

	// SAFETY: the callback and its atomic flag live until process exit,
	// including when invoked on a separate console handler thread.
	if unsafe { SetConsoleCtrlHandler(Some(cancel), 1) } == 0 {
		return Err(std::io::Error::last_os_error().into());
	}
	Ok(())
}

/// Stop at a safe point where returning an error drops temporary directories.
pub(crate) fn check() -> Result<()>
{
	ensure!(!INTERRUPTED.load(Ordering::Relaxed), "import interrupted");
	Ok(())
}
