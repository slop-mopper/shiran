// hardware.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! The hardware launcher is a separate invocation, never part of a build.

use std::fs;

use super::Project;
use super::TARGET;
use super::expect_error;
use super::launcher;
use super::success;

const SESSION: &str = r#"
set -eu
action=$(sed -n 's/^set action //p' hardware.tcl)
echo "$action" >>../../sessions
grep -Fxq 'set endpoint "lab:3121"' hardware.tcl
case "$action" in
    cables) echo 'Cable: port1' >result.txt ;;
    devices) echo 'Device: fpga_1 (part: xc7z020)' >result.txt ;;
    debug)
        echo probes >stage.txt
        test ! -e ../../fail || exit 2
        echo 'debug ready' >result.txt ;;
    program|check)
        echo select >stage.txt
        test ! -e ../../fail || exit 2
        echo "result: $action" >result.txt ;;
    *) exit 1 ;;
esac
test ! -e ../../incomplete || exit 0
echo "$action" >completed.txt
"#;

const PROGRAM: &[&str] = &[
	"program",
	"--target",
	"board",
	"--profile",
	"small",
	"--server",
	"lab:3121",
	"--cable",
	"port [usb]; $serial",
	"--device",
	"fpga_1",
];

#[test]
fn discovery_does_not_build_or_select_a_default_cable()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	project.write("session", SESSION);
	fs::remove_file(project.0.path().join("unit.vhd")).unwrap();
	command.args(["devices", "--server", "lab:3121"]);
	assert!(success(command.output().unwrap()).contains("Cable: port1"));
	assert!(success(command.args(["--cable", "port1"]).output().unwrap()).contains("Device: fpga_1"));
	assert_eq!(
		fs::read_to_string(project.0.path().join("sessions")).unwrap(),
		"cables\ndevices\n"
	);
	project.fails(&["devices", "--server", "host:0"], "HOST:PORT");
	project.fails(&["program", "--target", "board"], "--device");
	project.fails(&["program", "--server", "lab:3121", "--device", "a"], "--cable");
}

#[test]
fn programming_and_dry_run_each_use_their_own_strict_build()
{
	let project = Project::new(TARGET);
	project.write("session", SESSION);
	let sessions = project.0.path().join("sessions");
	let mut previous = None;
	for (extra, action) in [(&["--dry-run"][..], "check"), (&[][..], "program")] {
		let text = success(launcher(&project).args(PROGRAM).args(extra).output().unwrap());
		assert!(text.contains(&format!("result: {action}")));
		let dirs: Vec<_> = text.lines().filter_map(|line| line.strip_prefix("Artefacts: ")).collect();
		assert_eq!(dirs.len(), 2);
		let build = std::path::Path::new(dirs[0]);
		assert!(build.join("design.bit").is_file());
		assert!(fs::read_to_string(build.join("build.tcl")).unwrap().contains("extra.xdc"));
		assert_ne!(previous.as_deref(), Some(dirs[0]));
		previous = Some(dirs[0].to_owned());
		let script = fs::read_to_string(std::path::Path::new(dirs[1]).join("hardware.tcl")).unwrap();
		assert!(script.contains(r#"set cable "port \[usb\]; \$serial""#));
		assert!(script.contains(r#"set device "fpga_1""#));
		assert!(script.contains(&format!(
			"{}/design.bit\"",
			build.file_name().unwrap().to_str().unwrap()
		)));
	}
	assert_eq!(fs::read_to_string(sessions).unwrap(), "check\nprogram\n");
}

#[test]
fn debug_uses_one_build_and_never_issues_a_programming_command()
{
	let project = Project::new(TARGET);
	project.write("session", SESSION);
	let mut debug = launcher(&project);
	debug.arg("debug").args(&PROGRAM[1..]).env("FAKE_BUILD", "probes");
	let text = success(debug.output().unwrap());
	let build = super::output_dir(&text);
	let driver = fs::read_to_string(build.join("build.tcl")).unwrap();
	assert!(driver.contains("get_debug_cores") && driver.contains("write_debug_probes design.ltx"));
	assert!(!driver.contains("open_hw_manager") && !driver.contains("program_hw_devices"));
	assert!(text.contains("Probes:") && text.contains("debug ready"));
	let dir = text.lines().filter_map(|line| line.strip_prefix("Artefacts: ")).nth(1).unwrap();
	let script = fs::read_to_string(std::path::Path::new(dir).join("hardware.tcl")).unwrap();
	for file in ["design.ltx", "design.bit"] {
		assert!(script.contains(&format!("/{}/{file}\"", build.file_name().unwrap().to_str().unwrap())));
	}
	assert!(script.contains(r#"set cable "port \[usb\]; \$serial""#));
	assert!(script.contains("select_one device $devices $device"));
	assert!(script.contains("set_property PROBES.FILE $probes $selected"));
	assert!(script.contains("refresh_hw_device -update_hw_probes true $selected"));
	assert!(!script.contains("program_hw_devices") && !script.contains("commit_hw_vio"));

	// Attaching again to an explicit pair needs neither source files nor a new build.
	fs::remove_file(project.0.path().join("unit.vhd")).unwrap();
	debug.arg("--build-dir").arg(&build);
	let attached = success(debug.output().unwrap());
	assert_eq!(attached.matches("Artefacts: ").count(), 1);
	assert!(!attached.contains("PLAN  "));
	project.write("incomplete", "");
	expect_error(debug.output().unwrap(), "missing hardware completion");
	project.write("fail", "");
	expect_error(debug.output().unwrap(), "Vivado stage 'probes'");
}

#[test]
fn debug_rejects_missing_or_mixed_pairs_before_connecting()
{
	let project = Project::new(TARGET);
	project.write("session", SESSION);
	let mut debug = launcher(&project);
	debug.arg("debug").args(&PROGRAM[1..]);
	expect_error(debug.output().unwrap(), "no debug probes");
	expect_error(
		debug.env("FAKE_BUILD", "empty-probes").output().unwrap(),
		"empty or invalid design.ltx",
	);
	expect_error(
		debug.env("FAKE_BUILD", "timing").output().unwrap(),
		"negative timing slack",
	);

	let text = success(
		launcher(&project)
			.args(["build", "--profile", "small"])
			.env("FAKE_BUILD", "probes")
			.output()
			.unwrap(),
	);
	let build = super::output_dir(&text);
	let mut other = super::tool_command(&project);
	other
		.args(["debug", "--target", "board"])
		.args(&PROGRAM[5..])
		.arg("--build-dir")
		.arg(&build);
	expect_error(other.output().unwrap(), "debug build does not match");

	debug.arg("--build-dir").arg(&build);
	for file in ["design.ltx", "design.bit"] {
		let path = build.join(file);
		let original = fs::read(&path).unwrap();
		let mut changed = original.clone();
		*changed.last_mut().unwrap() ^= 1;
		fs::write(&path, changed).unwrap();
		expect_error(debug.output().unwrap(), "have changed");
		fs::write(&path, original).unwrap();
	}
	fs::remove_file(build.join("debug.txt")).unwrap();
	expect_error(debug.output().unwrap(), "no Shiran debug pair");
	assert!(!project.0.path().join("sessions").exists());
	project.fails(&["debug", "--target", "board"], "--cable");
	project.fails(
		&["debug", "--target", "board", "--server", "host:3121", "--cable", "a"],
		"--device",
	);
}

#[test]
fn failed_build_never_connects_and_failed_sessions_never_succeed()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	command.args(PROGRAM);
	project.write("session", SESSION);
	for mode in ["timing", "missing", "critical"] {
		assert!(!command.env("FAKE_BUILD", mode).output().unwrap().status.success());
	}
	assert!(!project.0.path().join("sessions").exists());
	command.env_remove("FAKE_BUILD");
	project.write("incomplete", "");
	expect_error(command.output().unwrap(), "missing hardware completion");
	project.write("fail", "");
	expect_error(command.output().unwrap(), "Vivado stage 'select'");
}
