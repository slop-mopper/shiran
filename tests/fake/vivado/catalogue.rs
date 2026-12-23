// catalogue.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Catalogue operations select only the pinned release and target part.

use std::fs;

use super::Project;
use super::TARGET;
use super::expect_error;
use super::launcher;
use super::output_dir;
use super::success;
use super::tool_command;

const VLNV: &str = "xilinx.com:ip:c_counter_binary:12.0";
const UNBUILT: &str = r#"
[target.board]
part = "xc7z020clg400-1"
top = "counter"
sources = ["missing.vhd"]
ip = ["other"]

[ip.other]
script = "absent.tcl"
"#;

#[test]
fn catalogue_list_is_literal_and_only_prints_completed_rows()
{
	let project = Project::new(TARGET);
	let mut list = launcher(&project);
	project.write("config/board.toml", UNBUILT);

	list.args(["ip", "list", r#"x $[exit];{a"\b"#]);
	let output = list.output().unwrap();
	let dir = output_dir(&String::from_utf8_lossy(&output.stderr));
	assert_eq!(success(output), format!("{VLNV}\tBinary Counter\n"));
	let script = fs::read_to_string(dir.join("catalogue.tcl")).unwrap();
	assert!(script.contains("set part \"xc7z020clg400-1\""));
	assert!(script.contains("get_ipdefs") && !script.contains("get_ipdefs -all"));
	assert!(script.contains("DESIGN_TOOL_CONTEXTS") && script.contains("SUPPORTED_PARTS"));
	assert!(script.contains(r#"list_catalogue "x \$\[exit\];{a\"\\b""#));
	assert!(!script.contains("missing.vhd") && !script.contains("absent.tcl") && !script.contains("start_ip_gui"));

	assert_eq!(success(list.env("FAKE_BUILD", "empty").output().unwrap()), "");
	for (mode, message) in [
		("incomplete", "no completed IP catalogue"),
		("fail", "Vivado stage 'catalogue'"),
	] {
		let output = list.env("FAKE_BUILD", mode).output().unwrap();
		assert!(output.stdout.is_empty());
		expect_error(output, message);
	}
}

#[test]
fn catalogue_create_needs_one_confirmed_ip_of_the_requested_type()
{
	let project = Project::new(TARGET);
	let mut create = launcher(&project);
	project.write("config/board.toml", UNBUILT);
	project.write("Tick_1.tcl", "user file");
	create.args(["ip", "create", VLNV, "--target", "board"]);

	let text = success(create.output().unwrap());
	let dir = output_dir(&text);
	assert!(text.contains("[ip.Tick_1]") && text.contains("Review:"));
	let script = fs::read_to_string(dir.join("edit.tcl")).unwrap();
	assert!(script.contains(&format!("set new_vlnv \"{VLNV}\"")));
	assert!(script.contains("catalogue $new_vlnv true") && script.contains("start_ip_gui -vlnv $new_vlnv"));
	assert!(script.contains("[get_property IPDEF $ip] ne $new_vlnv"));
	assert!(script.contains("after idle show_editor") && script.contains("proc shiran_export"));
	assert!(!script.contains("set export_script") && !script.contains("absent.tcl"));
	assert_eq!(
		fs::read_to_string(dir.join("candidate.tcl")).unwrap(),
		"new configuration\n"
	);

	for (mode, message) in [
		("unavailable", "Vivado stage 'catalogue'"),
		("cancelled", "no confirmed IP export"),
		("empty", "empty or invalid candidate.tcl"),
		("wrong", "invalid new IP export record"),
		("other", "exported 'xilinx.com:ip:c_counter_binary:11.0'"),
		("invalid", "invalid VHDL identifier"),
	] {
		expect_error(create.env("FAKE_BUILD", mode).output().unwrap(), message);
	}
	assert_eq!(
		fs::read_to_string(project.0.path().join("Tick_1.tcl")).unwrap(),
		"user file"
	);
	assert_eq!(
		fs::read_to_string(project.0.path().join("config/board.toml")).unwrap(),
		UNBUILT
	);
}

#[test]
fn catalogue_checks_selection_and_release_before_reporting_results()
{
	let project = Project::new(TARGET);
	launcher(&project);
	for vlnv in ["counter", "a::counter:12.0", "xilinx.com:ip:*:12.0", "a:b:[exit]:1"] {
		project.fails(&["ip", "create", vlnv], "expected an exact vendor:library:name:version");
	}
	project.write(
		"config/board.toml",
		&format!("{UNBUILT}\n[target.other]\npart='other'\ntop='unit'\nsources=[]"),
	);
	for args in [&["ip", "list"][..], &["ip", "create", VLNV]] {
		project.fails(args, "multiple hardware targets");
		let output = tool_command(&project)
			.args(args)
			.args(["--target", "board"])
			.env("FAKE_RELEASE", "2025.2")
			.output()
			.unwrap();
		expect_error(output, "expected 2023.1, found 2025.2");
	}
	project.manifest(UNBUILT);
	project.fails(&["ip", "list"], "pin vivado");
	project.fails(&["ip", "create", VLNV], "pin vivado");
}
