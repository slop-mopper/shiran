// verilog.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Verilog-family analysis order and preflight checks without any simulator.

use super::Project;
use super::success;

#[test]
fn active_headers_and_scoped_packages_drive_order_across_projects()
{
	let project = Project::new(
		r#"
[dependencies]
core = { path = "core" }
[test.example]
top = "bench.CaseSensitive"
sources = ["@core:tb", "@core:packages", "worker.v"]
"#,
	);
	project.write(
		"core/shiran.toml",
		r#"
schema = 1
name = "core"
[set.tb]
files = ["a.sv"]
library = "bench"
include_dirs = ["headers", "other"]
defines = ["FAST", "BASE=2"]
[set.packages]
files = ["zz_offset.sv", "z_fast.sv"]
"#,
	);
	project.write(
		"core/a.sv",
		r#"
module CaseSensitive;
    `include "select.svh"
    // import commented::*;
    localparam int result = step + Offset::bias + `BASE;
    Worker inst();
endmodule
"#,
	);
	// Neither the caller's directory nor a later include directory
	// should shadow the supplying project's first include path.
	for path in ["select.svh", "core/other/select.svh"] {
		project.write(path, "import wrong::*;\n");
	}
	project.write(
		"core/headers/select.svh",
		include_str!("../../probes/deps/sv/select.svh"),
	);
	project.write("core/headers/flag.svh", include_str!("../../probes/deps/sv/flag.svh"));
	project.write(
		"core/zz_offset.sv",
		"package Offset; localparam int bias = 5; endpackage\n",
	);
	project.write(
		"core/z_fast.sv",
		"package fast_pkg; localparam int step = 7; endpackage\n",
	);
	project.write("worker.v", "module Worker; endmodule\n");
	let sources = || success(project.command().arg("sources").output().unwrap());
	assert_eq!(
		sources(),
		"1\twork\tworker.v\n2\twork\t@core:z_fast.sv\n3\twork\t@core:zz_offset.sv\n4\tbench\t@core:a.sv\n"
	);
	project.write("core/headers/flag.svh", "");
	project.fails(&["sources"], "missing package slow_pkg");
	project.write("core/headers/flag.svh", "`define USE_FAST\n");
	project.write("core/zz_offset.sv", "package offset; endpackage\n");
	// An unmatched class scope alone is not a known package prerequisite.
	assert!(sources().contains("3\tbench\t@core:a.sv"));
}

#[test]
fn only_hardware_targets_see_the_synthesis_branch()
{
	let project = Project::new(
		r#"
[target.board]
top = "Hardware"
part = "xc7z020clg400-1"
sources = ["a.sv", "z.sv"]
[test.demo]
top = "Simulation"
sources = ["a.sv"]
"#,
	);
	project.write("z.sv", "package HW; endpackage\n");
	project.write(
		"a.sv",
		"`ifdef SYNTHESIS\nmodule Hardware; import HW::*; endmodule\n`else\nmodule Simulation; endmodule\n`endif\n",
	);
	let sources = |args: &[&str]| success(project.command().arg("sources").args(args).output().unwrap());
	assert_eq!(sources(&["--target", "board"]), "1\twork\tz.sv\n2\twork\ta.sv\n");
	assert_eq!(sources(&["--test", "demo"]), "1\twork\ta.sv\n");
	project.manifest("[target.board]\npart='xc7z020clg400-1'\ntop='Hardware'\nsources=['a.sv','z.sv']");
	assert_eq!(sources(&[]), "1\twork\tz.sv\n2\twork\ta.sv\n");
}

#[test]
fn package_cycles_duplicates_and_forward_references_are_not_silently_sorted()
{
	let project = Project::new("[test.t]\ntop='Tb'\nsources=['a.sv','b.sv']");
	project.write("a.sv", "package A; import B::*; endpackage module Tb; endmodule\n");
	project.write("b.sv", "package B; import A::*; endpackage\n");
	project.fails(&["sources"], "compilation cycle");
	project.write("b.sv", "package A; endpackage\n");
	project.fails(&["sources"], "duplicate package A");
	project.write("b.sv", "module Tb; endmodule\n");
	project.fails(&["sources"], "duplicate module");
	project.write("b.sv", "module tb; endmodule\n");
	project.write("a.sv", "module Tb; import B::*; endmodule package B; endpackage\n");
	project.fails(&["sources"], "must be declared before use");
	project.write("a.sv", "package B; endpackage module Tb; import B::*; endmodule\n");
	success(project.command().arg("sources").output().unwrap());
	project.write("a.sv", "module Broken(");
	project.fails(&["sources"], "parsing a.sv");
	project.manifest("[test.t]\ntop='Tb'\norder='explicit'\nsources=['b.sv','a.sv']");
	let order = success(project.command().arg("sources").output().unwrap());
	assert_eq!(order, "1\twork\tb.sv\n2\twork\ta.sv\n");
}

#[test]
fn reject_incompatible_languages_and_settings_before_launch()
{
	let project = Project::new("");
	project.write("bench.v", "module _Bench; wire logic; endmodule\n");
	project.write("unit.vhd", super::DEMO);
	let test = "vivado='2023.1'\n[test.demo]\ntop='_Bench'\nsources=['bench.v','unit.vhd']\nsimulators=['xsim']";
	for (body, expected) in [
		(test.replace("_Bench", "_bench"), "provides top"),
		(test.replace("'xsim'", "'nvc','xsim'"), "only VHDL"),
		(test.replace("'xsim'", "'ghdl'"), "only VHDL"),
		(format!("{test}\ngenerics.WIDTH=3"), "use parameters"),
		(format!("{test}\nparameters.WIDTH=[1]"), "parameter 'WIDTH'"),
		(format!("{test}\nplusargs=['+fail']"), "invalid plusarg"),
		(format!("{test}\nplusargs=['a;exit']"), "invalid plusarg"),
		(test.replace("_Bench", "demo") + "\nparameters.WIDTH=3", "use generics"),
		(
			test.replace("'bench.v',", "").replace("_Bench", "demo") + "\nplusargs=['fail']",
			"plusargs require",
		),
	] {
		project.manifest(&body);
		project.fails(&["test"], expected);
	}
	for (settings, diagnostic) in [
		("include_dirs=['missing']", "missing include directory"),
		("defines=['FAST','FAST=1']", "duplicate define"),
		("defines=['-L']", "invalid define"),
		("language='vhdl-2008'\ndefines=['MODE']", "VHDL does not support"),
	] {
		project.manifest(&format!(
			"[set.tb]\nfiles=['bench.v']\n{settings}\n[test.demo]\ntop='_Bench'\nsources=['@tb']"
		));
		project.fails(&["sources"], diagnostic);
	}
	assert!(!project.0.path().join(".shiran").exists());
}
