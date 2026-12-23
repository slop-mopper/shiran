// flash.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! A recording double is the only programmer used by these tests.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use super::Project;
use super::TARGET;
use super::boot_tools;
use super::expect_error;
use super::output_dir;
use super::success;

const TOOL: &str = r#"#!/bin/sh
set -eu
if test "$*" = -help; then
    version=${FAKE_RELEASE%_AR76780}
    if test "$FLASH_MODE" = wrong; then version=2023.10; fi
    echo "Program Flash v$version"
    echo '-jtagtargets -url -verify'
    if test "$FLASH_MODE" != old; then echo '-target_name'; fi
    exit 0
fi
if test "$1" = -jtagtargets; then
    test "$*" = '-jtagtargets -url tcp:lab:3121'
    echo '1  cable-a'
    echo '  2   jsn-board-10  (name xc7z020 idcode 1234)'
    case "$FLASH_MODE" in
      absent) exit 0 ;;
      dap) echo '  3  jsn-board-1 (name arm_dap idcode 5678)'; exit 0 ;;
      other) echo '  3  jsn-board-1 (name xc7z030 idcode 5678) xc7z020'; exit 0 ;;
      duplicate) echo '  3  jsn-board-1 (name xc7z020 idcode 1234)' ;;
    esac
    echo '  4   jsn-board-1  (name xc7z020 idcode 1234)'
    if test "$FLASH_MODE" = disconnected; then exit 3; fi
    exit 0
fi
echo "$PWD" >>"$ROOT/writes"
case "$FAKE_RELEASE" in
  2025.2) loader=board/sw/boot/fsbl.elf ;;
  *) loader=board/sw/board/boot/fsbl.elf ;;
esac
test "$*" = "-f BOOT.BIN -fsbl $loader -flash_type qspi-x4-single -offset 0x10000 -verify -target_name jsn-board-1 -url tcp:lab:3121"
cmp "$ROOT/bin" BOOT.BIN
test -s "$loader"
test -s flash-targets.log
if test "$FLASH_MODE" = failed; then exit 4; fi
"#;

fn tools(project: &Project, release: &str) -> Command
{
	let mut command = boot_tools(project, release);
	project.write("program flash", TOOL);
	let path = project.0.path().join("program flash");
	fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
	command.env("SHIRAN_PROGRAM_FLASH", path).env("FLASH_MODE", "ok");
	command
}

fn flash(project: &Project, release: &str, target: &str, offset: &str) -> Command
{
	let mut command = tools(project, release);
	command.args([
		"flash",
		"service",
		"--server",
		"lab:3121",
		"--target-name",
		target,
		"--flash-type",
		"qspi-x4-single",
		"--offset",
		offset,
	]);
	command
}

#[test]
fn list_then_check_without_a_write_and_only_programme_a_fresh_image()
{
	for release in ["2021.1_AR76780", "2023.1", "2025.2"] {
		let project = Project::new(TARGET);
		let writes = project.0.path().join("writes");
		let result = tools(&project, release).args(["flash-targets", "--server", "lab:3121"]).output().unwrap();
		let listing = success(result);
		assert!(listing.contains("jsn-board-1") && !listing.contains("Boot image:"));
		let dry = success(flash(&project, release, "jsn-board-1", "65536").arg("--dry-run").output().unwrap());
		assert!(dry.contains("flash not written"));
		let previous = output_dir(&dry);
		fs::write(previous.join("BOOT.BIN"), "stale").unwrap();
		assert!(!writes.exists());

		let written = success(flash(&project, release, "jsn-board-1", "0x10000").arg("--write").output().unwrap());
		let dir = output_dir(&written);
		assert_ne!(dir, previous);
		assert_eq!(fs::read_to_string(writes).unwrap().trim(), dir.to_str().unwrap());
		assert!(dir.join("program_flash.log").is_file());
	}
}

#[test]
fn require_explicit_mode_and_unambiguous_arguments_before_building()
{
	let project = Project::new(TARGET);
	for extra in [
		&[][..],
		&["--write", "--dry-run"],
		&["--write", "--allow-failed-timing-closure"],
	] {
		let result = flash(&project, "2023.1", "jsn-board-1", "0").args(extra).output().unwrap();
		assert!(!result.status.success());
	}
	for (name, offset) in [("2", "0"), ("jsn-*", "0"), ("jsn-board-1", "0x100000000")] {
		let result = flash(&project, "2023.1", name, offset).arg("--write").output().unwrap();
		assert!(!result.status.success());
	}
	let mut command = flash(&project, "2023.1", "jsn-board-1", "0");
	command.arg("--write");
	expect_error(
		command.env("FLASH_MODE", "wrong").output().unwrap(),
		"expected Program Flash 2023.1",
	);
	expect_error(
		command.env("FLASH_MODE", "old").output().unwrap(),
		"does not advertise -target_name",
	);
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn do_not_write_after_a_failed_build_or_uncertain_selection_or_retry_an_error()
{
	let project = Project::new(TARGET);
	let mut command = flash(&project, "2023.1", "jsn-board-1", "65536");
	command.arg("--write");
	for (mode, message) in [
		("absent", "not found"),
		("duplicate", "ambiguous flash target"),
		("dap", "expected FPGA"),
		("other", "expected FPGA"),
		("disconnected", "flash-targets failed"),
	] {
		expect_error(command.env("FLASH_MODE", mode).output().unwrap(), message);
	}
	let writes = project.0.path().join("writes");
	command.env("FLASH_MODE", "ok");
	expect_error(
		command.env("FAKE_BUILD", "timing").output().unwrap(),
		"negative timing slack",
	);
	command.env("FAKE_BUILD", "ok");
	expect_error(command.env("BOOT_MODE", "failed").output().unwrap(), "bootgen failed");
	let overflow = flash(&project, "2023.1", "jsn-board-1", "0xffffffff").arg("--write").output().unwrap();
	expect_error(overflow, "32-bit flash address range");
	assert!(!writes.exists());

	let result = command.env("BOOT_MODE", "ok").env("FLASH_MODE", "failed").output().unwrap();
	expect_error(result, "flash contents may have changed");
	assert_eq!(fs::read_to_string(writes).unwrap().lines().count(), 1);
}
