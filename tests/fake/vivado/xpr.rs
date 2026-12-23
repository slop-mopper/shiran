// xpr.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Project delivery uses a separate path from bitstream and XSA generation.

use std::fs;
use std::io::Read;

use super::BOARD;
use super::DEMO;
use super::Project;
use super::TARGET;
use super::expect_error;
use super::launcher;
use super::output_dir;
use super::success;

#[test]
fn xpr_repeat_with_recursive_glob_does_not_select_the_previous_delivery()
{
	let project = Project::new(TARGET);
	for _ in 0..2 {
		let mut command = launcher(&project);
		project.write("config/board.toml", &BOARD.replace("unit.vhd", "**/*.vhd"));
		let text = success(command.args(["export", "xpr"]).output().unwrap());
		assert!(output_dir(&text).join("project/inputs/hdl-0/unit.vhd").is_file());
	}
}

#[test]
fn xpr_stages_profile_inputs_and_configures_managed_runs_without_building()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	let board = BOARD.replace("sources =", "ip = ['tick']\nbd = ['soc']\nsources =");
	project.write(
		"config/board.toml",
		&format!(
			"{board}\n[ip.tick]\nscript='tick.tcl'\n[bd.soc]\nscript='soc.tcl'\n\
			[target.board.runs]\nimplementation_strategy='Performance_Explore'\n\
			[target.board.runs.directives]\nroute_design='Explore'\n"
		),
	);
	project.write("soc.tcl", "# soc");
	project.write("tick.tcl", "# tick");
	let text = success(command.args(["export", "xpr", "--profile", "small"]).output().unwrap());
	let dir = output_dir(&text);
	let script = fs::read_to_string(dir.join("build.tcl")).unwrap();
	assert!(script.contains("create_project design") && script.contains("open_project "));
	assert!(script.contains("load_ip") && script.contains("make_wrapper"));
	assert!(script.contains("tick.tcl") && script.contains("soc.tcl"));
	assert!(script.contains("lappend generics -generic \"size=8\""));
	assert!(script.contains("dict set strategies implementation \"Performance_Explore\""));
	assert!(script.contains("dict set directives route_design \"Explore\""));
	assert!(!script.contains("run_step synth") && !script.contains("write_bitstream"));
	let constraints: Vec<_> = script.lines().filter(|line| line.starts_with("lappend constraints ")).collect();
	assert_eq!(constraints.len(), 3);
	assert!(constraints[0].contains("z pins.xdc"));
	assert!(constraints[1].contains("xdc-2/"));
	assert!(constraints[2].contains("extra.xdc"));
	let deliverable = dir.join("project");
	assert_eq!(
		fs::read_to_string(deliverable.join("inputs/hdl-0/unit.vhd")).unwrap(),
		DEMO
	);
	assert!(deliverable.join("design.xpr").is_file());
	assert!(!deliverable.join("design.cache").exists());
	assert!(!deliverable.join("build.tcl").exists());
	assert!(!dir.join("synth.dcp").exists());
}

#[test]
fn xpr_zip_carries_nested_and_empty_includes_without_shipping_the_checkout()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	project.write(
		"config/board.toml",
		r#"
[set.top]
files = ["rtl/top.sv"]
include_dirs = ["headers","second"]
defines = ["FEATURE"]
[target.board]
top = "Top"
part = "xc7z020clg400-1"
sources = ["@top"]
"#,
	);
	project.write(
		"rtl/top.sv",
		r#"// `include "nonexistent.svh"
`ifdef FEATURE
`include "cfg.svh"
`endif
module Top; endmodule
"#,
	);
	project.write("headers/cfg.svh", "`include \"sub/empty.vh\"\n`include \"local.svh\"\n");
	project.write("headers/sub/empty.vh", "");
	project.write("rtl/local.svh", "`define VALUE 7\n");
	project.write("headers/private.txt", "not for export");
	project.write("second/unused.svh", "unused");
	let args = ["export", "xpr", "--zip", "--output", "delivery [1]/board.zip"];
	let text = success(command.args(args).output().unwrap());
	let script = fs::read_to_string(output_dir(&text).join("build.tcl")).unwrap();
	assert!(script.contains("lappend verilog_options -verilog_define \"FEATURE\""));
	assert!(script.find("include-0").unwrap() < script.find("include-1").unwrap());
	let path = project.0.path().join(args[4]);
	let before = fs::read(&path).unwrap();
	let mut zip = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
	for name in [
		"design.xpr",
		"inputs/hdl-0/top.sv",
		"inputs/include-0/cfg.svh",
		"inputs/include-0/sub/empty.vh",
		"inputs/include-1/",
	] {
		assert!(zip.by_name(name).is_ok(), "{name}");
	}
	let mut local = String::new();
	zip.by_name("inputs/hdl-0/local.svh").unwrap().read_to_string(&mut local).unwrap();
	assert_eq!(local, "`define VALUE 7\n");
	assert!(
		!zip.file_names()
			.map(Result::unwrap)
			.any(|name| name.contains("private") || name.contains("unused") || name.contains("cache"))
	);
	expect_error(launcher(&project).args(args).output().unwrap(), "output already exists");
	assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn xpr_never_publishes_failed_or_incomplete_exports_or_replaces_a_directory()
{
	let project = Project::new(TARGET);
	for (mode, message) in [
		("failed-reopen", "reopen"),
		("incomplete", "completion record"),
		("missing", "missing design.xpr"),
		("empty", "empty or invalid design.xpr"),
		("linked", "invalid project entry"),
		("mismatch", "expected 2023.1"),
		("critical", "CRITICAL WARNING"),
	] {
		let output = launcher(&project)
			.args(["export", "xpr", "--output", "deliver"])
			.env("FAKE_BUILD", mode)
			.output()
			.unwrap();
		expect_error(output, message);
		assert!(!project.0.path().join("deliver").exists());
	}
	project.write("deliver/original", "keep me");
	expect_error(
		launcher(&project).args(["export", "xpr", "--output", "deliver"]).output().unwrap(),
		"already exists",
	);
	assert_eq!(
		fs::read_to_string(project.0.path().join("deliver/original")).unwrap(),
		"keep me"
	);
}

#[test]
fn xpr_rejects_unportable_includes_in_explicit_order_before_launch()
{
	let project = Project::new(TARGET);
	for (header, message) in [
		("\"../file.vh\"", "relative includes"),
		("\"absent.vh\"", "missing XPR include"),
		("`HEADER", "literal include names"),
	] {
		let mut command = launcher(&project);
		project.write(
			"config/board.toml",
			"[target.board]\npart='xc7z020clg400-1'\ntop='Top'\norder='explicit'\nsources=['top.sv']\n",
		);
		project.write("top.sv", &format!("`include {header}\nmodule Top; endmodule\n"));
		expect_error(command.args(["export", "xpr"]).output().unwrap(), message);
		assert!(!project.0.path().join(".shiran").exists());
	}
}
