// boot.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Boot assembly must use the three verified inputs from one fresh build.

#[path = "flash.rs"]
mod flash;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use super::APP;
use super::DOMAIN;
use super::Project;
use super::TARGET;
use super::expect_error;
use super::output_dir;
use super::success;
use super::toolchain;

const BOOT: &str = r#"
[boot.service]
app = "check"
fsbl = true
bitstream = true

[boot.unrelated]
app = "other"
fsbl = false
bitstream = false
"#;

const BOOTGEN: &str = r#"#!/bin/sh
set -eu
if test "$*" = -help; then
    version=${FAKE_RELEASE%_AR76780}
    if test "$BOOT_MODE" = wrong; then version=2023.10; fi
    echo "Bootgen v$version"
    exit 0
fi
test "$*" = '-arch zynq -image boot.bif -o BOOT.BIN'
test ! -e BOOT.BIN && test ! -e ../BOOT.BIN
case "$FAKE_RELEASE" in
  2025.2) cmp fsbl.elf ../board/sw/boot/fsbl.elf ;;
  *) cmp fsbl.elf ../board/sw/board/boot/fsbl.elf ;;
esac
cmp design.bit ../design.bit
cmp application.elf ../check.elf
cmp boot.bif ../boot.bif
test "$(cat boot.bif)" = 'the_ROM_image: {
  [bootloader] fsbl.elf
  design.bit
  application.elf
}'
# A successful assembly need not print anything.
case "$BOOT_MODE" in
  missing) ;;
  link) ln -s "$ROOT/bin" BOOT.BIN ;;
  empty) : >BOOT.BIN ;;
  failed) cp "$ROOT/bin" BOOT.BIN; exit 4 ;;
  *) cp "$ROOT/bin" BOOT.BIN ;;
esac
"#;

fn settings() -> String
{
	format!("{}{APP}{BOOT}", DOMAIN.replace("ps7_cortexa9_1", "ps7_cortexa9_0"))
}

fn boot(project: &Project, release: &str) -> Command
{
	let mut command = boot_tools(project, release);
	command.args(["boot", "service"]);
	command
}

fn boot_tools(project: &Project, release: &str) -> Command
{
	let mut command = toolchain(project, release);
	project.write("config/domain.toml", &settings());
	project.write("boot gen", BOOTGEN);
	let root = project.0.path();
	let tool = root.join("boot gen");
	fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
	fs::write(root.join("bin"), binary()).unwrap();
	command
		.env("SHIRAN_BOOTGEN", tool)
		.env("BOOT_MODE", "ok")
		.env("EXPECT_CPU", "ps7_cortexa9_0")
		.env("SHIRAN_PROGRAM_FLASH", "/unused-program-flash");
	command
}

/// Only the identifiers and bounds used by the truncation check. Four
/// partitions for three inputs, with arbitrary alignment and trailing space.
fn binary() -> Vec<u8>
{
	let mut bin = vec![0; 0x420];
	let mut word = |offset: usize, value: u32| bin[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
	word(0x20, 0xaa99_5566);
	word(0x24, 0x584c_4e58);
	word(0x98, 0x100);
	word(0x9c, 0x200);
	word(0x104, 4);
	for (index, start) in [0xc0, 0xd0, 0xe0, 0x100].into_iter().enumerate() {
		let header = 0x200 + index * 64;
		word(header + 8, 4);
		word(header + 20, start);
	}
	bin
}

#[test]
fn boot_uses_selected_app_and_profile_with_a_fresh_platform()
{
	for release in ["2021.1_AR76780", "2023.1", "2025.2"] {
		let project = Project::new(TARGET);
		let mut command = boot(&project, release);
		let text = success(command.output().unwrap());
		let dir = output_dir(&text);
		assert!(text.contains("Boot image:") && text.contains("BOOT.BIN"));
		assert_eq!(fs::read(dir.join("BOOT.BIN")).unwrap(), binary());
		assert!(dir.join("bootgen.log").is_file());
		assert!(fs::read_to_string(dir.join("build.tcl")).unwrap().contains("extra.xdc"));

		command.env("FAKE_BUILD", "timing");
		expect_error(command.output().unwrap(), "negative timing slack");
		let output = command.arg("--allow-failed-timing-closure").output().unwrap();
		assert!(String::from_utf8_lossy(&output.stderr).contains("failed timing closure"));
		let text = success(output);
		assert!(!text.contains("PASS "));
		assert_ne!(output_dir(&text), dir);
		assert!(output_dir(&text).join("BOOT.BIN").is_file());
	}
}

#[test]
fn boot_forwards_the_application_console_and_stops_before_assembly_on_bsp_failure()
{
	let project = Project::new(TARGET);
	let mut command = boot(&project, "2025.2");
	let settings = format!(
		"{}\n[domain.bare.bsp]\nstdin = 'ps7_uart_1'\nstdout = 'ps7_uart_1'",
		settings()
	);
	project.write("config/domain.toml", &settings);
	command.env("EXPECT_BSP", "stdin ps7_uart_1\nstdout ps7_uart_1");
	assert!(success(command.output().unwrap()).contains("Boot image:"));
	let output = command.env("FAKE_VITIS", "fail").output().unwrap();
	let dir = output_dir(&String::from_utf8_lossy(&output.stdout));
	expect_error(output, "vitis failed");
	assert!(!dir.join("BOOT.BIN").exists());
}

#[test]
fn reject_bad_image_selection_and_release_before_hardware_build()
{
	let project = Project::new(TARGET);
	let mut command = boot(&project, "2023.1");
	for (from, to, message) in [
		("service", "other", "unknown boot image"),
		("app = \"check\"", "app = \"absent\"", "unknown application"),
		("fsbl = true", "fsbl = false", "fsbl = true"),
		("bitstream = true", "bitstream = false", "bitstream = true"),
		("ps7_cortexa9_0", "ps7_cortexa9_1", "boot requires ps7_cortexa9_0"),
		("fsbl =", "loader =", "unknown field"),
	] {
		project.write("config/domain.toml", &settings().replacen(from, to, 1));
		expect_error(command.output().unwrap(), message);
	}
	project.write("config/domain.toml", &settings());
	expect_error(
		command.env("BOOT_MODE", "wrong").output().unwrap(),
		"expected Bootgen 2023.1",
	);
	expect_error(
		command.env("SHIRAN_BOOTGEN", "relative").output().unwrap(),
		"must be an absolute path",
	);
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn no_published_image_after_tool_failure_or_incomplete_output()
{
	let project = Project::new(TARGET);
	let mut command = boot(&project, "2023.1");
	let previous = output_dir(&success(command.output().unwrap())).join("BOOT.BIN");
	for (mode, message) in [
		("missing", "missing BOOT.BIN"),
		("link", "invalid BOOT.BIN"),
		("empty", "invalid BOOT.BIN"),
		("failed", "bootgen failed"),
		("wrong-file", "invalid Zynq boot header"),
		("short-table", "invalid partition table"),
		("truncated", "invalid partition range"),
	] {
		let mut bin = binary();
		match mode {
			"wrong-file" => bin[0x24] = 0,
			"short-table" => bin.truncate(0x2ff),
			"truncated" => bin.truncate(0x40f),
			_ => (),
		}
		fs::write(project.0.path().join("bin"), bin).unwrap();
		let output = command.env("BOOT_MODE", mode).output().unwrap();
		let text = String::from_utf8_lossy(&output.stdout);
		assert!(!text.contains("Boot image:") && !output_dir(&text).join("BOOT.BIN").exists());
		expect_error(output, message);
	}
	assert_eq!(fs::read(previous).unwrap(), binary());
}
