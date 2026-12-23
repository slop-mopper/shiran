// mod.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Hermetic simulator doubles for Unix integration tests.

mod cache;
mod xsim;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use super::DEMO;
use super::Project;
use super::expect_error;
use super::success;

const SETTINGS: &str = r#"
[simulation]
simulators=['nvc','ghdl']
simulation_time='200 ns'
delta_cycles=500

[test.demo]
sources=['unit.vhd']
top='demo'
generics={ WIDTH=4, ENABLE=true }
"#;

impl Project
{
	/// Record actual argv boundaries. Only the simulated run can emit a pass.
	fn with_tools(&self) -> Command
	{
		let mut command = self.command();
		command.env_remove("STAGES").env_remove("EDIT").env_remove("MODE");
		self.write("unit.vhd", DEMO);
		for name in ["nvc", "ghdl"] {
			command.env_remove(format!("SHIRAN_{}_CACHE_INPUTS", name.to_ascii_uppercase()));
			self.write(
				name,
				r#"#!/bin/sh
set -eu
root=${0%/*}
case "$1" in
    --version)
        echo "Fake simulator 1.0"
        if [ -f "$root/backend" ]; then cat "$root/backend"; fi
        exit 0 ;;
    --help)
        printf 'Library search paths:\n  %s/lib\n\n' "$root"
        exit 0 ;;
    --disp-config)
        printf 'default library paths:\n  %s/lib\n' "$root"
        exit 0 ;;
esac
if [ -n "${STAGES:-}" ]; then
    case " $* " in
        *" -a "*)
            echo analyse >> "$STAGES"
            if [ "${MODE:-}" = retry ] && [ ! -e "$STAGES.first" ]; then
                touch "$STAGES.first"
                exit 1
            fi
            echo pristine > image ;;
        *" -e "*)
            echo elaborate >> "$STAGES"
            test "$(cat image)" = pristine
            echo specialised > image ;;
        *" -r "*)
            echo simulate >> "$STAGES"
            test "$(cat image)" = specialised
            if [ -n "${EDIT:-}" ]; then echo '-- changed' >> "$EDIT"; fi ;;
    esac
fi
printf '<%s>' "$@" >> args
echo >> args
case " $* " in
    *" -r "*) ;;
    *) exit 0 ;;
esac
case "${MODE:-ok}" in
    hang) sleep 10 ;;
    silent) exit 0 ;;
    conflict)
        echo 'simulation finished @1ns'
        echo "$LAST"
        exit 0 ;;
    stop) echo 'simulation stopped by --stop-time @200ns'; exit 0 ;;
    report) echo '** Note: 0ms+0: FINISH called'; echo '   Process :demo:_p0 at unit.vhd:1'; exit 0 ;;
esac
case "$0" in
    *ghdl) echo 'simulation finished @60ns' ;;
    *nvc) echo '** Note: 60ns+0: FINISH called' >&2
          echo '   Procedure FINISH [] at lib/std.08/env-body.vhd:42' >&2 ;;
esac
if [ "${MODE:-ok}" = fail ]; then exit 1; fi
if [ "${MODE:-ok}" = waves ]; then echo 'wave data' >trace.vcd; fi
"#,
			);
			let path = self.0.path().join(name);
			fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
			command.env(format!("SHIRAN_{}", name.to_ascii_uppercase()), path);
		}
		command
	}
}

#[test]
fn arguments_and_artefacts_are_isolated_by_tool_and_invocation()
{
	let project = Project::new(SETTINGS);
	let mut command = project.with_tools();
	command.args(["test", "--waves"]);

	let summary = success(command.env("MODE", "waves").output().unwrap());
	assert!(summary.contains("2 passed, 0 failed"));
	let run = summary.lines().find_map(|line| line.strip_prefix("Artefacts: ")).unwrap();
	for tool in ["nvc", "ghdl"] {
		let dir = std::path::Path::new(run).join(format!("demo-{tool}"));
		let args = fs::read_to_string(dir.join("args")).unwrap();
		let stages: Vec<_> = args.lines().collect();
		assert_eq!(stages.len(), 3);
		assert!(stages[0].contains("hdl project [test] ") && stages[0].ends_with("unit.vhd>"));
		assert!(stages[2].contains("<--stop-delta=500><--stop-time=200ns>"));

		if tool == "nvc" {
			assert!(stages[1].contains("<-g><ENABLE=true><-g><WIDTH=4>"));
			assert!(stages[2].contains("<--exit-severity=error><--format=vcd><--wave=trace.vcd>"));
		} else {
			assert!(stages[2].contains("<-gENABLE=true><-gWIDTH=4><--assert-level=error><--vcd=trace.vcd>"));
		}
		assert!(dir.join("trace.vcd").is_file());
	}

	// The second invocation must not reuse the first invocation's trace.
	expect_error(command.env("MODE", "ok").output().unwrap(), "missing or empty");
}

#[test]
fn filtering_excludes_unselected_tools_and_sources()
{
	let project = Project::new(&format!(
		"{SETTINGS}\n[test.mixed]\nsources=['absent.sv']\ntop='mixed'\nsimulators=['xsim']"
	));
	let mut command = project.with_tools();
	command.env("SHIRAN_GHDL", "absent-ghdl");
	let summary = success(command.args(["test", "--simulator", "nvc"]).output().unwrap());
	assert!(summary.contains("PASS  demo [nvc]"));
	assert!(!summary.contains("ghdl"));
	project.fails(&["test", "mixed"], "source file not found");
	project.write("absent.sv", "module mixed; endmodule");
	project.fails(&["test", "mixed"], "pin vivado");
}

#[test]
fn failures_and_missing_completion_are_not_passes()
{
	let project = Project::new(SETTINGS);
	let mut command = project.with_tools();
	command.arg("test");
	for (mode, message) in [
		("silent", "incomplete"),
		("stop", "incomplete"),
		("report", "incomplete"),
		("fail", "simulate failed"),
	] {
		let output = command.env("MODE", mode).output().unwrap();
		assert!(String::from_utf8_lossy(&output.stderr).contains("0 passed, 2 failed"));
		expect_error(output, message);
	}
}

#[test]
fn ghdl_terminal_diagnostic_takes_precedence_over_bench_output()
{
	let project = Project::new(SETTINGS);
	let mut command = project.with_tools();
	command.args(["test", "--simulator", "ghdl"]).env("MODE", "conflict");
	for last in [
		"simulation stopped @2ns",
		"./demo:info: simulation stopped by --stop-time @200ns",
		"./demo:info: simulation stopped @2ns by --stop-delta=500",
		"simulation finished @2ns with status 256",
	] {
		expect_error(command.env("LAST", last).output().unwrap(), "incomplete");
	}
	success(command.env("LAST", "simulation finished @2ns with status 0").output().unwrap());
}

const REPEATED: &str = r#"
[test.other]
sources=['unit.vhd']
top='demo'
generics={ WIDTH=12 }
"#;

#[test]
fn no_cache_still_shares_analysis_within_one_invocation()
{
	let project = Project::new(&format!("{SETTINGS}{REPEATED}"));
	let stages = project.0.path().join("stages");
	let mut command = project.with_cache();
	command.args(["test", "--waves", "--no-cache"]).env("MODE", "waves");

	for invocation in 1..=2 {
		let text = success(command.output().unwrap());
		assert!(text.contains("4 passed"));
		assert_eq!(text.matches("REUSE ").count(), 2);

		let calls = fs::read_to_string(&stages).unwrap();
		assert_eq!(calls.matches("analyse").count(), 2 * invocation);
		assert_eq!(calls.matches("elaborate").count(), 4 * invocation);
		assert_eq!(calls.matches("simulate").count(), 4 * invocation);
	}
	assert!(!project.0.path().join(".shiran/cache").exists());
}

#[test]
fn incomplete_analysis_is_never_published()
{
	let project = Project::new(&format!("{SETTINGS}{REPEATED}"));
	let stages = project.0.path().join("stages");
	let output = project
		.with_tools()
		.env("STAGES", &stages)
		.env("MODE", "retry")
		.args(["test", "--simulator", "nvc"])
		.output()
		.unwrap();

	expect_error(output, "1 passed, 1 failed");
	assert_eq!(
		fs::read_to_string(stages).unwrap(),
		"analyse\nanalyse\nelaborate\nsimulate\n"
	);
}

#[test]
fn changing_inputs_between_jobs_stops_reuse()
{
	let project = Project::new(&format!("{SETTINGS}{REPEATED}"));
	let stages = project.0.path().join("stages");
	let output = project
		.with_tools()
		.env("STAGES", &stages)
		.env("EDIT", project.0.path().join("unit.vhd"))
		.args(["test", "--simulator", "ghdl"])
		.output()
		.unwrap();

	expect_error(output, "sources changed");
	assert_eq!(fs::read_to_string(stages).unwrap(), "analyse\nelaborate\nsimulate\n");
}

#[test]
fn different_plans_cannot_share_analysis()
{
	let project = Project::new(&format!(
		r#"{SETTINGS}
[set.alternate]
library='alternate'
files=['unit.vhd']

[test.other_library]
top='alternate.demo'
sources=['@alternate']

[test.other_limit]
top='demo'
sources=['unit.vhd']
wall_time='60 s'

[test.forward]
top='demo'
order='explicit'
sources=['extra.vhd','unit.vhd']

[test.reverse]
top='demo'
order='explicit'
sources=['unit.vhd','extra.vhd']
"#
	));
	project.write("extra.vhd", "package extra is end;");
	let stages = project.0.path().join("stages");
	let output = project
		.with_tools()
		.env("STAGES", &stages)
		.args(["test", "--simulator", "nvc"])
		.output()
		.unwrap();

	assert!(!success(output).contains("REUSE"));
	assert_eq!(fs::read_to_string(stages).unwrap().matches("analyse").count(), 7);
}

#[test]
fn wall_deadline_stops_a_hung_simulation()
{
	let project = Project::new(&format!("{SETTINGS}\nwall_time='250 ms'"));
	let output = project
		.with_tools()
		.env("MODE", "hang")
		.args(["test", "--simulator", "ghdl"])
		.output()
		.unwrap();
	expect_error(output, "simulate timed out");
}
