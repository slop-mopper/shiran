// rtl.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Non-project HDL inputs and overrides as seen by the batch driver.

use std::fs;

use super::Project;
use super::TARGET;
use super::launcher;
use super::output_dir;
use super::success;

const MIXED: &str = r#"
[set.rtl]
files = ["board.sv", "z.sv", "classic.v"]
library = "custom"
include_dirs = ['include $[first]', 'next']
defines = ["FEATURE", "BIAS=2"]

[target.board]
top = "custom.MixedBoard"
part = "xc7z020clg400-1"
sources = ["unit.vhd", "@rtl"]
constraints = ["z pins.xdc"]
parameters = { Bits = 12, bits = 5, Invert = false }
profiles = ["small"]

[profile.small]
parameters = { Bits = 8, Invert = true }
"#;

fn mixed(project: &Project)
{
	project.write("config/board.toml", MIXED);
	project.write("include $[first]/cfg.svh", "import config_pkg::*;\n");
	project.write("next/cfg.svh", "import wrong_pkg::*;\n");
	project.write("classic.v", "module Leaf; endmodule\n");
	project.write("z.sv", "package config_pkg; endpackage\n");
	project.write(
		"board.sv",
		r#"
module MixedBoard #(parameter integer Bits=1, bits=2, parameter bit Invert=0)();
`ifdef FEATURE
    `include "cfg.svh"
`endif
endmodule
module Other #(parameter Typo=0)(); endmodule
"#,
	);
}

#[test]
fn mixed_plan_keeps_language_order_libraries_and_case_sensitive_profiles()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	mixed(&project);

	let text = success(command.args(["build", "--profile", "small"]).output().unwrap());
	let script = fs::read_to_string(output_dir(&text).join("build.tcl")).unwrap();
	assert!(script.contains("set top \"MixedBoard\""));
	assert!(script.contains("set top_library \"custom\""));
	let files: Vec<_> = script.lines().filter(|line| line.starts_with("lappend sources ")).collect();
	assert_eq!(files.len(), 4);
	assert!(files[0].contains("list verilog \"custom\"") && files[0].ends_with("classic.v\"]"));
	assert!(files[1].contains("list systemverilog \"custom\"") && files[1].ends_with("z.sv\"]"));
	assert!(files[2].contains("list systemverilog \"custom\"") && files[2].ends_with("board.sv\"]"));
	assert!(files[3].contains("list vhdl \"xil_defaultlib\"") && files[3].ends_with("unit.vhd\"]"));
	assert!(script.contains("read_verilog -library $library [list $path]"));
	assert!(script.contains("read_verilog -sv -library $library [list $path]"));
	assert!(script.contains("lappend verilog_options -sfcu"));
	assert!(script.contains("lappend verilog_options -include_dirs $include_dirs"));
	assert!(script.find(r"include \$\[first\]").unwrap() < script.find("/next\"").unwrap());
	assert_eq!(script.matches("lappend verilog_options -verilog_define").count(), 2);
	assert!(script.contains("-verilog_define \"FEATURE\""));
	assert!(script.contains("-verilog_define \"BIAS=2\""));
	assert!(script.contains("{*}$verilog_options"));
	for pair in ["Bits=8", "bits=5", "Invert=1"] {
		assert!(script.contains(&format!("lappend generics -generic \"{pair}\"")));
	}
	assert!(!script.contains("Bits=12"));
}

#[test]
fn synthesis_rejects_unknown_parameters_and_mismatched_preprocessing_before_launch()
{
	let project = Project::new(TARGET);
	launcher(&project);
	mixed(&project);
	for key in ["BITS", "Typo"] {
		project.write("config/board.toml", &MIXED.replace("Bits = 8", &format!("{key} = 8")));
		project.fails(&["synth", "--profile", "small"], &format!("unknown parameter '{key}'"));
	}
	let split = MIXED.replace(", \"classic.v\"", "").replace("\"@rtl\"", "\"@rtl\", \"@extra\"");
	for options in [
		"defines=['FEATURE','BIAS=3']\ninclude_dirs=['include $[first]','next']",
		"defines=['FEATURE','BIAS=2']\ninclude_dirs=['next','include $[first]']",
	] {
		project.write(
			"config/board.toml",
			&format!("{split}\n[set.extra]\nfiles=['classic.v']\n{options}"),
		);
		project.fails(&["build"], "same defines and include_dirs");
	}
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn classic_body_parameter_and_explicit_mixed_plan_do_not_fold_module_names()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	project.write(
		"classic.v",
		"module Counter(clk); parameter Bits=3; input clk; endmodule\n",
	);
	let board = r#"
[target.board]
part = "xc7z020clg400-1"
top = "Counter"
sources = ["classic.v"]
parameters = { Bits = 8 }
"#;
	project.write("config/board.toml", board);
	command.arg("synth");
	let dir = output_dir(&success(command.output().unwrap()));
	let script = fs::read_to_string(dir.join("build.tcl")).unwrap();
	assert!(script.contains("set top \"Counter\""));
	assert!(script.contains("-generic \"Bits=8\""));
	assert!(!script.contains("lappend verilog_options"));

	project.write("classic.v", "deliberately not parsed");
	project.write(
		"config/board.toml",
		&board.replace("sources = [", "order='explicit'\nsources = ['unit.vhd', "),
	);
	let dir = output_dir(&success(command.output().unwrap()));
	let script = fs::read_to_string(dir.join("build.tcl")).unwrap();
	assert!(script.find("unit.vhd").unwrap() < script.find("classic.v").unwrap());
	assert!(script.contains("-generic \"Bits=8\""));
}

#[test]
fn vivado_must_not_reinterpret_unix_backslashes_as_path_separators()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	mixed(&project);
	project.write(r"rtl\classic.v", "module Leaf; endmodule\n");
	project.write("rtl/classic.v", "module Wrong; endmodule\n");
	project.write("config/board.toml", &MIXED.replace("\"classic.v\"", r"'rtl\classic.v'"));
	super::expect_error(command.arg("synth").output().unwrap(), "literal backslashes");

	project.write(r"next\dir/cfg.svh", "");
	project.write("config/board.toml", &MIXED.replace("'next'", r"'next\dir'"));
	super::expect_error(command.output().unwrap(), "literal backslashes");
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn unchecked_vhdl_tops_do_not_imply_an_empty_generic_list()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	command.args(["synth", "--profile", "small"]);
	project.write("soc.tcl", "# generated wrapper");
	for board in [
		super::BOARD.replace("sources =", "order = 'explicit'\nsources ="),
		super::BOARD.replace("top = \"demo\"", "top = 'configured'"),
		super::BOARD.replace("top = \"demo\"", "top = 'soc_wrapper'\nbd = ['soc']") + "\n[bd.soc]\nscript = 'soc.tcl'",
	] {
		project.write("config/board.toml", &board);
		project.write(
			"unit.vhd",
			&format!(
				"{} configuration configured of demo is for rtl end for; end;",
				crate::DEMO
			),
		);
		let dir = output_dir(&success(command.output().unwrap()));
		assert!(fs::read_to_string(dir.join("build.tcl")).unwrap().contains("-generic \"size=8\""));
	}
}

#[test]
fn mixed_vhdl_top_still_folds_generics_and_profiles()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	project.write(
		"config/board.toml",
		&super::BOARD.replace("\"unit.vhd\"", "\"unit.vhd\", \"leaf.sv\""),
	);
	project.write("leaf.sv", "module Leaf; endmodule\n");
	let dir = output_dir(&success(command.args(["impl", "--profile", "small"]).output().unwrap()));
	let script = fs::read_to_string(dir.join("build.tcl")).unwrap();
	assert!(script.contains("set top \"demo\""));
	assert!(script.contains("-generic \"size=8\""));
	assert!(!script.contains("SIZE=12"));
}
