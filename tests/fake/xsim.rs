// xsim.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Exercise the XSim CLI without a Vivado installation.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use super::Project;
use super::expect_error;
use super::success;

const SETTINGS: &str = r#"
vivado = "2021.1_AR76780"

[simulation]
simulators = ["xsim"]
simulation_time = "200 ns"
delta_cycles = 321
xsim_pass = "wrong default"

[set.rtl]
library = "logic_lib"
files = ["stepper.vhd", "step_pkg.vhd"]

[set.tb]
library = "bench"
files = ["stepper_tb.vhd"]

[test.counter]
sources = ["@tb", "@rtl"]
top = "bench.stepper_tb"
generics = {scenario = 0}
xsim_pass = "STEPPER_COMPLETE"
"#;

const LAUNCHER: &str = r#"#!/bin/sh
set -eu
tool=${0##*/}
root=${0%/*}
printf '%s <%s>\n' "$tool" "$*" >>"$root/stages"
if test "$tool" = "$MODE"; then exit 1; fi
case "$tool" in
    vivado)
        test "$*" = "-version"
        echo "Vivado v$RELEASE (64-bit)" ;;
    xvlog)
        for arg in "$@"; do
            case "$arg" in
                *.v|*.sv) test -f "$arg" ;;
            esac
        done
        touch analysed ;;
    xvhdl)
        test "$1" = '--prj'
        test -s "$2"
        if test "$MODE" = literal; then
            grep -Fxq 'vhdl2008 work "source-0.vhd"' sources.prj
            cmp source-0.vhd "$root/unit.vhd"
        fi
        if test "$MODE" != module; then test ! -e analysed; fi
        touch analysed ;;
    xelab)
        test -f analysed
        touch elaborated ;;
    xsim)
        test -f elaborated
        test -s run.tcl
        case "$MODE" in
            waves) echo waveform >trace.wdb ;;
            early)
                echo 'Error: long before the pass' >&2
                printf '%040000d\n' 0 ;;
            silent) exit 0 ;;
            unmarked) echo '$finish called at time : 1 ns'; exit 0 ;;
            wrong) echo "Note: $REPORT extra"; echo '$finish called at time : 1 ns'; exit 0 ;;
            reversed) echo '$finish called at time : 1 ns' ;;
            failure) echo 'Failure: mismatch' ;;
        esac
        case "$MODE" in
            module) printf '%s\r\n' "$REPORT" ;;
            badmodule) echo 'Error: failed before finish'; echo "$REPORT" ;;
            *) printf 'Note: %s\r\n' "$REPORT" ;;
        esac
        case "$MODE" in
            reversed|limit) exit 0 ;;
            stop) echo '$stop called at time : 2 ns'; exit 0 ;;
            printed_then_stop)
                echo '$finish called at time : 1 ns'
                echo '$stop called at time : 2 ns'
                exit 0 ;;
        esac
        echo '$finish called at time : 60 ns'
        case "$MODE" in
            late) echo 'Fatal: late error' ;;
            failed) exit 2 ;;
        esac ;;
    *) exit 2 ;;
esac
"#;

fn suite(project: &Project) -> Command
{
	let mut command = project.with_tools();
	project.write("stepper.vhd", include_str!("../../probes/sim/stepper.vhd"));
	project.write("step_pkg.vhd", include_str!("../../probes/sim/step_pkg.vhd"));
	project.write("stepper_tb.vhd", include_str!("../../probes/sim/stepper_tb.vhd"));
	for tool in ["vivado", "xvhdl", "xvlog", "xelab", "xsim"] {
		project.write(tool, LAUNCHER);
		fs::set_permissions(project.0.path().join(tool), fs::Permissions::from_mode(0o755)).unwrap();
	}
	command.env("SHIRAN_VIVADO", project.0.path().join("vivado"));
	command
		.env("RELEASE", "2021.1_AR76780")
		.env("MODE", "ok")
		.env("REPORT", "STEPPER_COMPLETE");
	command.arg("test");
	command
}

#[test]
fn module_inputs_parameters_plusargs_and_completion_are_scoped_to_the_right_stage()
{
	let project = Project::new(
		r#"
vivado = "2021.1_AR76780"
[set.rtl]
files = ["worker.v"]
library = "dut"
[set.bench]
language = "systemverilog"
files = ["test bench.v"]
include_dirs = ["inc dir"]
defines = ["FAST", "WIDTH=8"]
library = "tests"
[test.case]
sources = ["@bench", "@rtl"]
top = "tests.Bench"
simulators = ["xsim"]
parameters = { Size=2, size=3, enabled=true, label="demo" }
plusargs = ["trace", "seed=12"]
"#,
	);
	let mut command = suite(&project);
	project.write("worker.v", "module Worker; endmodule\n");
	project.write("inc dir/body.svh", "localparam int bits = `WIDTH;\n");
	project.write(
		"test bench.v",
		"module Bench;\n`include \"body.svh\"\nWorker dut(); endmodule\n",
	);
	fs::remove_file(project.0.path().join("xvhdl")).unwrap();
	command.env("REPORT", "SHIRAN_PASS");
	success(command.env("MODE", "module").output().unwrap());
	let stages = fs::read_to_string(project.0.path().join("stages")).unwrap();
	let lines: Vec<_> = stages.lines().collect();
	assert_eq!(lines.len(), 5);
	assert!(lines[1].starts_with("xvlog <--work dut ") && lines[1].ends_with("/worker.v>"));
	assert!(!lines[1].contains("--sv") && !lines[1].contains("--define"));
	assert!(lines[2].contains("--work tests --sv -L dut --include "));
	assert!(lines[2].contains("/inc dir --define FAST --define WIDTH=8 "));
	assert!(lines[2].ends_with("/test bench.v>"));
	for value in ["Size=2", "size=3", "enabled=1", "label=\"demo\""] {
		assert!(lines[3].contains(&format!("--generic_top {value}")));
	}
	assert!(lines[3].contains("-L dut -L tests") && lines[3].ends_with("tests.Bench>"));
	assert!(!lines[3].contains("plusarg"));
	assert!(lines[4].contains("--testplusarg trace --testplusarg seed=12"));
	expect_error(command.env("MODE", "ok").output().unwrap(), "incomplete");
	expect_error(command.env("MODE", "badmodule").output().unwrap(), "simulation error");
	expect_error(command.env("MODE", "xvlog").output().unwrap(), "analyse failed");
	fs::remove_file(project.0.path().join("xvlog")).unwrap();
	expect_error(command.output().unwrap(), "missing XSim launcher");
}

#[test]
fn verilog_stages_literal_backslash_without_losing_source_headers()
{
	let project = Project::new(
		r#"
vivado = "2021.1_AR76780"
[test.demo]
top = "Bench"
sources = ['rtl/literal\name.sv']
simulators = ["xsim"]
"#,
	);
	let mut command = suite(&project);
	project.write(
		r"rtl/literal\name.sv",
		"`include \"define.svh\"\nmodule Bench; endmodule\n",
	);
	project.write("rtl/define.svh", "`define YES\n");
	success(command.env("MODE", "module").env("REPORT", "SHIRAN_PASS").output().unwrap());
	let stages = fs::read_to_string(project.0.path().join("stages")).unwrap();
	assert!(stages.contains("--include ") && stages.contains("/rtl source-0.sv>"));
}

#[test]
fn mixed_analysis_preserves_interleaved_explicit_order()
{
	let project = Project::new(
		r#"
vivado = "2021.1_AR76780"
[test.mixed]
top = "mixed_tb"
order = "explicit"
sources = ["step_pkg.vhd", "mixed_tb.sv", "stepper.vhd"]
simulators = ["xsim"]
xsim_pass = "MIXED_COMPLETE"
"#,
	);
	let mut command = suite(&project);
	project.write("mixed_tb.sv", include_str!("../../probes/sim/mixed_tb.sv"));
	success(command.env("MODE", "module").env("REPORT", "MIXED_COMPLETE").output().unwrap());
	let stages = fs::read_to_string(project.0.path().join("stages")).unwrap();
	let lines: Vec<_> = stages.lines().collect();
	assert_eq!(lines[1], "xvhdl <--prj sources.prj>");
	assert!(lines[2].starts_with("xvlog <--work work --sv "));
	assert_eq!(lines[3], "xvhdl <--prj sources-2.prj>");
	assert!(lines[4].ends_with("-L work work.mixed_tb>"));
}

#[test]
fn pinned_suite_uses_ordered_sources_and_private_waves()
{
	let project = Project::new(SETTINGS);
	let mut command = suite(&project);
	let summary = success(command.arg("--waves").env("MODE", "waves").output().unwrap());
	assert!(summary.contains("PASS  counter [xsim]"));
	let run = summary.lines().find_map(|line| line.strip_prefix("Artefacts: ")).unwrap();
	let work = Path::new(run).join("counter-xsim");
	let list = fs::read_to_string(work.join("sources.prj")).unwrap();
	let files: Vec<_> = list.lines().collect();
	assert_eq!(files.len(), 4);
	for (file, library, name) in [
		(files[0], "logic_lib", "step_pkg.vhd"),
		(files[1], "logic_lib", "stepper.vhd"),
		(files[2], "bench", "stepper_tb.vhd"),
	] {
		assert_eq!(
			file,
			format!(
				"vhdl2008 {library} \"{}\"",
				project.0.path().canonicalize().unwrap().join(name).display()
			)
		);
	}
	assert_eq!(files[3], "nosort");
	let script = fs::read_to_string(work.join("run.tcl")).unwrap();
	assert!(script.starts_with("log_wave -r /*\nrun 200ns\n"));
	assert!(script.ends_with("\nexit 1\n"));
	let stages = fs::read_to_string(project.0.path().join("stages")).unwrap();
	assert!(stages.contains("--debug typical --generic_top scenario=0 bench.stepper_tb"));
	assert!(stages.contains("--maxdeltaid 321 --wdb trace.wdb"));
	assert!(work.join("trace.wdb").is_file());
	assert!(!project.0.path().join(".shiran/cache").exists());
	expect_error(command.env("MODE", "ok").output().unwrap(), "missing or empty");
}

#[test]
fn xsim_rejects_failed_stages_and_zero_exit_without_clean_completion()
{
	let project = Project::new(SETTINGS);
	let mut command = suite(&project);
	for (mode, message) in [
		("xvhdl", "analyse failed"),
		("xelab", "elaborate failed"),
		("xsim", "simulate failed"),
		("failed", "simulate failed"),
		("silent", "incomplete"),
		("limit", "incomplete"),
		("stop", "incomplete"),
		("printed_then_stop", "incomplete"),
		("unmarked", "incomplete"),
		("wrong", "incomplete"),
		("reversed", "incomplete"),
		("early", "simulation error: Error: long before the pass"),
		("failure", "simulation error: Failure: mismatch"),
		("late", "simulation error: Fatal: late error"),
	] {
		let output = command.env("MODE", mode).output().unwrap();
		assert!(!String::from_utf8_lossy(&output.stdout).contains("PASS  "));
		expect_error(output, message);
	}
}

#[test]
fn only_selected_xsim_requires_the_exact_pin_and_sibling_tools()
{
	let project = Project::new(SETTINGS);
	let mut command = suite(&project);
	expect_error(
		command.env("RELEASE", "2021.1").output().unwrap(),
		"expected Vivado 2021.1_AR76780",
	);
	assert_eq!(
		fs::read_to_string(project.0.path().join("stages")).unwrap(),
		"vivado <-version>\n"
	);
	fs::remove_file(project.0.path().join("xelab")).unwrap();
	expect_error(command.output().unwrap(), "missing XSim launcher");
	project.manifest(&SETTINGS.replace("STEPPER_COMPLETE", ""));
	expect_error(command.output().unwrap(), "xsim_pass");
	project.manifest("[test.demo]\nsources=['unit.vhd']\ntop='demo'\nsimulators=['nvc','xsim']");
	expect_error(command.output().unwrap(), "pin vivado");
	success(command.args(["--simulator", "nvc"]).output().unwrap());
}

#[test]
fn xsim_keeps_literal_paths_out_of_the_project_file_language()
{
	let project = Project::new(
		r#"vivado = "2021.1_AR76780"
[test.demo]
sources = ['a "name" $DIR\unit.vhd']
top = "demo"
simulators = ["xsim"]
"#,
	);
	let mut command = suite(&project);
	project.write(r#"a "name" $DIR\unit.vhd"#, super::DEMO);
	success(command.env("MODE", "literal").env("REPORT", "SHIRAN_PASS").output().unwrap());
}

#[test]
fn xsim_defaults_and_other_simulators_coexist()
{
	let project = Project::new(
		"vivado='2021.1_AR76780'\n[test.demo]\nsources=['unit.vhd']\ntop='demo'\nsimulators=['xsim','ghdl']",
	);
	let mut command = suite(&project);
	let summary = success(command.env("REPORT", "SHIRAN_PASS").output().unwrap());
	assert!(summary.contains("2 passed, 0 failed"));
	let run = summary.lines().find_map(|line| line.strip_prefix("Artefacts: ")).unwrap();
	let script = Path::new(run).join("demo-xsim/run.tcl");
	let script = fs::read_to_string(script).unwrap();
	assert!(script.starts_with("run all\n"));
	assert!(script.ends_with("\nexit 1\n"));
	let output = command.env("MODE", "early").output().unwrap();
	assert!(String::from_utf8_lossy(&output.stdout).contains("PASS  demo [ghdl]"));
	expect_error(output, "1 passed, 1 failed");
}
