// vivado.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Verify the launcher protocol without a Vivado installation or a licence.

#[path = "vivado/catalogue.rs"]
mod catalogue;
#[path = "vivado/handoff.rs"]
mod handoff;
#[path = "vivado/hardware.rs"]
mod hardware;
#[path = "vivado/import.rs"]
mod import;
#[path = "vivado/platform.rs"]
mod platform;
#[path = "vivado/rtl.rs"]
mod rtl;
#[path = "vivado/upgrade.rs"]
mod upgrade;
#[path = "vivado/xpr.rs"]
mod xpr;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

use super::Project;
use super::expect_error;
use super::success;

const DEMO: &str = "entity demo is generic (Size : positive := 1); end; architecture rtl of demo is begin end;";

const TARGET: &str = r#"
vivado = "2023.1"
include = ["config/board.toml"]
[test.unrelated]
top = "other"
sources = ["absent.vhd"]
"#;

const BOARD: &str = r#"
[target.board]
part = "xc7z020clg400-1"
top = "demo"
sources = ["unit.vhd"]
parameters = { SIZE = 12 }
constraints = ['z pins.xdc', 'a $[bad];{unpaired.xdc']
profiles = ["small"]

[profile.small]
parameters = { size = 8 }
constraints = ['extra.xdc']
"#;

fn launcher(project: &Project) -> Command
{
	project.write("config/board.toml", BOARD);
	project.write("unit.vhd", DEMO);
	for file in ["z pins.xdc", "a $[bad];{unpaired.xdc", "extra.xdc"] {
		project.write(file, "# constraint");
	}

	project.write(
		"fake vivado",
		r#"#!/bin/sh
set -eu
test "$LD_LIBRARY_PATH" = '/local/vivado libs'
echo version >stage.txt
echo "${FAKE_RELEASE:-2023.1}" >version.txt
mode=${FAKE_BUILD:-ok}
if test -f catalogue.tcl; then
    test "$*" = '-mode batch -notrace -nojournal -nolog -source catalogue.tcl'
    echo catalogue >stage.txt
    printf 'xilinx.com:ip:c_counter_binary:12.0\tBinary Counter\n' >catalogue.tsv
    case "$mode" in
        fail) exit 1 ;;
        incomplete) exit 0 ;;
        empty) : >catalogue.tsv ;;
    esac
    echo catalogue >completed.txt
    exit 0
fi
if test -f hardware.tcl; then
    if grep -qx 'set action debug' hardware.tcl; then
        test "$*" = '-mode gui -notrace -nojournal -log debug.log -source hardware.tcl'
    else
        test "$*" = '-mode batch -notrace -nojournal -nolog -source hardware.tcl'
    fi
    sh ../../session
    exit
fi
if [ "$2" = gui ]; then
    test "$*" = '-mode gui -notrace -nojournal -log editor.log -source edit.tcl'
    module=$(sed -n 's/^set module "\(.*\)"$/\1/p' edit.tcl)
    echo "edit $module" >stage.txt
    echo 'new configuration' >candidate.tcl
    case "$mode" in
        cancelled) exit 0 ;;
        empty) : >candidate.tcl ;;
        wrong) echo pll >exported.txt; exit 0 ;;
    esac
    if grep -q '^set new_vlnv ' edit.tcl; then
        case "$mode" in
            unavailable) echo catalogue >stage.txt; exit 1 ;;
            other) echo 'tick xilinx.com:ip:c_counter_binary:11.0' >exported.txt ;;
            invalid) echo 'bad__name xilinx.com:ip:c_counter_binary:12.0' >exported.txt ;;
            *) echo 'Tick_1 xilinx.com:ip:c_counter_binary:12.0' >exported.txt ;;
        esac
    else
        echo "$module" >exported.txt
    fi
    exit 0
fi
test "$*" = '-mode batch -notrace -nojournal -nolog -source build.tcl'
case "$mode" in
    mismatch) echo 2025.2 >version.txt; exit 1 ;;
    incomplete) exit 0 ;;
    fail) echo place >stage.txt; exit 2 ;;
    block) echo 'bd soc' >stage.txt; exit 1 ;;
    critical) echo 'CRITICAL WARNING: invalid pin' ;;
    noisy)
        echo '****** Vivado'
        echo 'SHIRAN: synth'
        printf 'INFO: [Synth 8-1] progress\r\n'
        echo 'WARNING: [Board 49-26] board not installed'
        echo 'WARNING: [Board 49-26] another board not installed' >&2
        echo 'Unlabelled progress'
        printf 'SHIRAN: worst setup slack 2.5 ns, hold slack 0.1 ns' ;;
esac

goal=$(sed -n 's/^set goal //p' build.tcl)
echo "$goal" >completed.txt
if [ "$goal" = export-xpr ]; then
    echo reopen >stage.txt
    root=$(sed -n 's/^set workspace "\(.*\)"$/\1/p' build.tcl)
    test -d "$root/managed/inputs"
    mkdir -p "$root/portable/design.cache"
    mv "$root/managed/inputs" "$root/portable/"
    cd "$root/portable"
    echo project >design.xpr
    echo cache >design.cache/private
    case "$mode" in
        missing) rm design.xpr ;;
        empty) : >design.xpr ;;
        linked) ln -s ../design.xpr inputs/linked ;;
        failed-reopen) exit 1 ;;
    esac
    exit 0
fi
printf 'PK\003\004checkpoint' >synth.dcp
echo utilisation >synth-utilisation.rpt
if [ "$goal" = synth ]; then exit 0; fi
cp synth.dcp routed.dcp
for report in route utilisation timing; do echo report >"$report.rpt"; done
echo '2.5 0.1' >slack.txt
case "$mode" in
    timing) echo '-1.2 0.1' >slack.txt ;;
    hold) echo '2.5 -0.1' >slack.txt ;;
    nonfinite) echo 'NaN -0.1' >slack.txt ;;
    partial) echo '-1.2' >slack.txt ;;
    absent) rm slack.txt ;;
    empty) : >route.rpt ;;
    wrong) echo synth >completed.txt ;;
    missing) exit 0 ;;
esac
case "$mode" in
    probes) echo 'vendor probes' >design.ltx ;;
    empty-probes) : >design.ltx ;;
esac
if [ "$goal" = export-hw ]; then
    echo handoff >stage.txt
    echo xc7z020 >device.txt
    case "$mode" in
        no-xsa) exit 0 ;;
        bad-zip) printf 'PK\003\004bad' >design.xsa; exit 0 ;;
        old-bit) echo old >design.bit ;;
    esac
    cp ../../fixture.xsa design.xsa
elif [ "$goal" = build ]; then
    printf '\000\011\017\360\017\360\017\360\017\360\000payload' >design.bit
    if [ "$mode" = invalid ]; then echo 'not a bitstream' >design.bit; fi
fi
"#,
	);

	let path = project.0.path().join("fake vivado");
	fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
	tool_command(project)
}

fn tool_command(project: &Project) -> Command
{
	let mut command = project.command();
	command.env("SHIRAN_VIVADO", project.0.path().join("fake vivado"));
	command.env("SHIRAN_VIVADO_LD_LIBRARY_PATH", "/local/vivado libs");
	command
		.env_remove("SHIRAN_VIVADO_LD_PRELOAD")
		.env_remove("FAKE_BUILD")
		.env_remove("FAKE_RELEASE");
	command
}

fn output_dir(text: &str) -> PathBuf
{
	PathBuf::from(text.lines().find_map(|line| line.strip_prefix("Artefacts: ")).unwrap())
}

#[test]
fn compact_vivado_output_keeps_progress_and_timing_without_changing_the_log()
{
	let project = Project::new(TARGET);
	let mut log = Vec::new();
	for args in [&["build"][..], &["-v", "build"], &["build", "--verbose"]] {
		let output = launcher(&project).args(args).env("FAKE_BUILD", "noisy").output().unwrap();
		let stderr = output.stderr.clone();
		let text = success(output);
		let recorded = fs::read(output_dir(&text).join("vivado.log")).unwrap();
		if args.len() == 1 {
			let concise = String::from_utf8(stderr).unwrap();
			assert!(concise.contains("SHIRAN: synth\n") && concise.contains("hold slack 0.1 ns\n"));
			assert!(
				concise.contains("2 warnings") && concise.contains("--verbose"),
				"{concise}"
			);
			for hidden in ["******", "INFO:", "Board 49-26", "Unlabelled"] {
				assert!(!concise.contains(hidden) && !text.contains(hidden), "{concise}");
				assert!(String::from_utf8_lossy(&recorded).contains(hidden));
			}
			log = recorded;
		} else {
			assert_eq!(recorded, log);
			assert_eq!(stderr, log);
		}
	}
}

#[test]
fn stage_outputs_are_private_and_profile_constraints_follow_base_constraints()
{
	let project = Project::new(TARGET);
	for stage in ["synth", "impl", "bitstream"] {
		let text = success(launcher(&project).arg(stage).output().unwrap());
		let dir = output_dir(&text);
		let script = fs::read_to_string(dir.join("build.tcl")).unwrap();
		assert!(script.contains("set allow_negative_slack false"));
		assert!(!script.contains("dict set strategies ") && !script.contains("dict set directives "));
		assert!(script.contains("lappend generics -generic \"size=12\""));
		assert!(!script.contains("extra.xdc"));
		assert!(dir.join("synth.dcp").is_file());
		assert_eq!(dir.join("routed.dcp").is_file(), stage != "synth");
		assert_eq!(dir.join("design.bit").is_file(), stage == "bitstream");
	}

	let text = success(launcher(&project).args(["build", "--profile", "small"]).output().unwrap());
	let script = fs::read_to_string(output_dir(&text).join("build.tcl")).unwrap();
	assert!(script.contains("lappend generics -generic \"size=8\""));
	assert!(!script.contains("size=12"));
	let special = script.find(r"a \$\[bad\];{unpaired.xdc").unwrap();
	assert!(script.find("z pins.xdc").unwrap() < special);
	assert!(special < script.find("extra.xdc").unwrap());
	assert!(script.contains("read_xdc [list $path]"));
}

#[test]
fn run_settings_are_target_data_not_tcl_commands()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	let settings = r#"
[target.board.runs]
synthesis_strategy = "Flow_AreaOptimized_high"
implementation_strategy = "Performance_Explore"
[target.board.runs.directives]
route_design = "NoTimingRelaxation"
place_design = 'bad $name;[exit]'
"#;
	project.write("config/board.toml", &format!("{BOARD}{settings}"));
	command.args(["build", "--profile", "small"]);
	let dir = output_dir(&success(command.output().unwrap()));
	let script = fs::read_to_string(dir.join("build.tcl")).unwrap();
	assert!(script.contains("dict set strategies synthesis \"Flow_AreaOptimized_high\""));
	assert!(script.contains("dict set strategies implementation \"Performance_Explore\""));
	assert!(script.contains("dict set directives route_design \"NoTimingRelaxation\""));
	assert!(script.contains(r#"dict set directives place_design "bad \$name;\[exit\]""#));
	assert!(script.contains("dict merge $selections $directives"));
	assert!(script.contains("run_step route route_design $options(route_design)"));
	for (setting, error) in [
		("directives.typo='Explore'", "unsupported Vivado directive stage"),
		("synthesis_strategy=''", "invalid synthesis strategy"),
		("directives.opt_design=' '", "invalid opt_design directive"),
		("impl_strategy='Flow_Quick'", "unknown field"),
	] {
		project.write("config/board.toml", &format!("{BOARD}\n[target.board.runs]\n{setting}"));
		expect_error(command.output().unwrap(), error);
	}
}

#[test]
fn ip_build_uses_declared_order_and_editor_only_exports_the_selected_module()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	let board = BOARD.replace("[target.board]", "[target.board]\nip = ['tick', 'pll']");
	project.write(
		"config/board.toml",
		&format!("{board}\n[ip.tick]\nscript='ip/$[clk] count.tcl'\n[ip.pll]\nscript='pll.tcl'"),
	);
	project.write("ip/$[clk] count.tcl", "original");
	project.write("pll.tcl", "other");

	let build = success(command.arg("synth").output().unwrap());
	let script = fs::read_to_string(output_dir(&build).join("build.tcl")).unwrap();
	let tick = script.find("lappend ips [list \"tick\"").unwrap();
	assert!(tick < script.find("lappend ips [list \"pll\"").unwrap());
	assert!(script.contains(r"ip/\$\[clk\] count.tcl"));
	assert!(script.find("prepare_ip {*}$entry").unwrap() < script.find("read_vhdl -vhdl2008").unwrap());
	assert!(!script.contains("start_ip_gui"));

	let mut edit = tool_command(&project);
	edit.args(["ip", "edit", "tick", "--target", "board"]);
	let text = success(edit.output().unwrap());
	let dir = output_dir(&text);
	assert!(text.contains("Review:"));
	let script = fs::read_to_string(dir.join("edit.tcl")).unwrap();
	assert!(script.contains(r"ip/\$\[clk\] count.tcl"));
	assert!(script.contains("after idle show_editor"));
	assert!(script.contains("proc shiran_export"));
	assert!(!script.contains("pll.tcl") && !script.contains("synth_design"));
	assert_eq!(
		fs::read_to_string(dir.join("candidate.tcl")).unwrap(),
		"new configuration\n"
	);
	for (mode, expected) in [
		("cancelled", "no confirmed IP export"),
		("empty", "empty or invalid candidate.tcl"),
		("wrong", "wrong IP export record"),
	] {
		expect_error(edit.env("FAKE_BUILD", mode).output().unwrap(), expected);
	}
	assert_eq!(
		fs::read_to_string(project.0.path().join("ip/$[clk] count.tcl")).unwrap(),
		"original"
	);
}

#[test]
fn new_block_starts_blank_and_only_exports_a_private_candidate()
{
	let project = Project::new(TARGET);
	let mut create = launcher(&project);
	let board = r#"
[target.board]
part = "xc7z020clg400-1"
top = "SoC_1_wrapper"
sources = []
ip = ["clock"]
bd = ["other"]
constraints = ["missing.xdc"]

[ip.clock]
script = "missing-clock.tcl"
[bd.other]
script = "missing-diagram.tcl"
"#;
	project.write("config/board.toml", board);
	project.write("SoC_1.tcl", "user file");

	create.args(["bd", "create", "SoC_1"]);
	let text = success(create.output().unwrap());
	let dir = output_dir(&text);
	assert!(dir.ends_with("shiran_bd"));
	let script = fs::read_to_string(dir.join("edit.tcl")).unwrap();
	assert!(script.contains("set module \"SoC_1\"") && script.contains("set editing_bd true"));
	assert!(script.contains("set part \"xc7z020clg400-1\"") && script.contains("set release \"2023.1\""));
	assert!(!script.contains("set export_script ") && !script.contains("missing-") && !script.contains("missing.xdc"));
	assert!(script.contains("create_bd_design $module") && script.contains("open_bd_design [get_files ${module}.bd]"));
	assert!(
		script.contains("validate_block $module\n        check_messages\n        write_bd_tcl -include_layout $path")
	);
	assert!(text.contains("Review:") && text.contains("[bd.SoC_1]") && text.contains("[target.board].bd"));

	// A previous successful export must not turn a cancelled session into a success.
	for (mode, message) in [
		("cancelled", "no confirmed block design export"),
		("empty", "empty or invalid candidate.tcl"),
		("wrong", "wrong block design export record"),
	] {
		expect_error(create.env("FAKE_BUILD", mode).output().unwrap(), message);
	}
	assert_eq!(
		fs::read_to_string(project.0.path().join("SoC_1.tcl")).unwrap(),
		"user file"
	);
	assert_eq!(
		fs::read_to_string(project.0.path().join("config/board.toml")).unwrap(),
		board
	);
}

#[test]
fn new_block_requires_an_identifier_target_and_matching_release()
{
	let project = Project::new(TARGET);
	let mut create = launcher(&project);
	for name in ["", "1soc", "bad__name", "abc/def", r"soc\other", "x;[exit]"] {
		project.fails(&["bd", "create", name], "invalid VHDL identifier");
	}
	project.write(
		"config/board.toml",
		&format!("{BOARD}\n[target.other]\npart='xc7a35tcsg324-1'\ntop='soc_wrapper'\nsources=[]"),
	);
	project.fails(&["bd", "create", "soc"], "multiple hardware targets");
	project.fails(&["bd", "create", "soc", "--target", "missing"], "unknown target");
	assert!(!project.0.path().join(".shiran").exists());

	create.args(["bd", "create", "soc", "--target", "other"]);
	let text = success(create.output().unwrap());
	assert!(text.contains("other, xc7a35tcsg324-1"));
	expect_error(
		create.env("FAKE_RELEASE", "2025.2").output().unwrap(),
		"expected 2023.1, found 2025.2",
	);
	project.manifest(BOARD);
	project.fails(&["bd", "create", "soc"], "pin vivado");
}

#[test]
fn blocks_follow_ip_and_provide_wrappers_before_handwritten_sources()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	let board = BOARD.replace("[target.board]", "[target.board]\nip=['tick']\nbd=['soc','aux']");
	project.write(
		"config/board.toml",
		&format!(
			"{board}\n[ip.tick]\nscript='tick.tcl'\n[bd.soc]\nscript='bd/$[s] oc.tcl'\n[bd.aux]\nscript='aux.tcl'"
		),
	);
	project.write("bd/$[s] oc.tcl", "original");
	project.write("aux.tcl", "# other block");
	project.write("tick.tcl", "# standalone");

	let build = success(command.arg("build").output().unwrap());
	let script = fs::read_to_string(output_dir(&build).join("build.tcl")).unwrap();
	let soc = script.find("lappend blocks [list \"soc\"").unwrap();
	assert!(soc < script.find("lappend blocks [list \"aux\"").unwrap());
	assert!(script.contains(r"bd/\$\[s\] oc.tcl"));
	let block = script.find("set bd [load_block").unwrap();
	assert!(!script.contains("set_property SYNTH_CHECKPOINT_MODE"));
	// The returned path can contain spaces. Only make it a list for read_vhdl.
	let wrapper = script.find("set wrapper [make_wrapper -files $bd -top]").unwrap();
	assert!(script.contains("read_vhdl -vhdl2008 -library $top_library [list $wrapper]"));
	assert!(script.find("prepare_ip {*}$entry").unwrap() < block && block < wrapper);
	assert!(wrapper < script.find("foreach source $sources").unwrap());
	assert!(!script.contains("write_bd_tcl -include_layout"));
	expect_error(command.env("FAKE_BUILD", "block").output().unwrap(), "stage 'bd soc'");

	let mut edit = tool_command(&project);
	edit.args(["bd", "edit", "soc", "--target", "board"]);
	let text = success(edit.output().unwrap());
	let script = fs::read_to_string(output_dir(&text).join("edit.tcl")).unwrap();
	assert!(script.contains("set editing_bd true"));
	assert!(script.contains(r"bd/\$\[s\] oc.tcl"));
	assert!(script.contains("open_bd_design") && script.contains("write_bd_tcl -include_layout $path"));
	assert!(!script.contains("aux.tcl") && !script.contains("tick.tcl") && !script.contains("synth_design"));
	assert!(text.contains("Review:"));
	for (mode, message) in [
		("cancelled", "no confirmed block design export"),
		("empty", "empty or invalid candidate.tcl"),
		("wrong", "wrong block design export record"),
	] {
		expect_error(edit.env("FAKE_BUILD", mode).output().unwrap(), message);
	}
	assert_eq!(
		fs::read_to_string(project.0.path().join("bd/$[s] oc.tcl")).unwrap(),
		"original"
	);
}

#[test]
fn timing_exception_only_accepts_measured_negative_slack()
{
	let project = Project::new(TARGET);
	let flag = "--allow-failed-timing-closure";
	project.fails(&["synth", flag], "unexpected argument");

	for (stage, mode) in [("impl", "hold"), ("build", "timing"), ("bitstream", "hold")] {
		let mut command = launcher(&project);
		command.arg(stage).env("FAKE_BUILD", mode);
		expect_error(command.output().unwrap(), "negative timing slack");
		let output = command.arg(flag).output().unwrap();
		assert!(String::from_utf8_lossy(&output.stderr).contains("failed timing closure"));
		let text = success(output);
		assert!(!text.contains("PASS "));
		let dir = output_dir(&text);
		assert!(
			fs::read_to_string(dir.join("build.tcl"))
				.unwrap()
				.contains("set allow_negative_slack true")
		);
		assert_eq!(dir.join("design.bit").is_file(), stage != "impl");
	}

	let mut command = launcher(&project);
	command.args(["build", flag]);
	assert!(success(command.output().unwrap()).contains("PASS "));
	for (mode, message) in [
		("absent", "missing timing results"),
		("nonfinite", "invalid timing slack"),
		("partial", "invalid timing slack"),
		("critical", "CRITICAL WARNING"),
		("empty", "empty or invalid route.rpt"),
		("missing", "missing design.bit"),
	] {
		expect_error(command.env("FAKE_BUILD", mode).output().unwrap(), message);
	}
}

#[test]
fn exit_status_release_completion_timing_and_fresh_files_must_all_agree()
{
	let project = Project::new(TARGET);
	let mut command = launcher(&project);
	command.arg("build");
	let previous = output_dir(&success(command.output().unwrap()));

	for (mode, message) in [
		("mismatch", "expected 2023.1, found 2025.2"),
		("incomplete", "missing build completion"),
		("fail", "stage 'place'"),
		("critical", "CRITICAL WARNING"),
		("timing", "negative timing slack"),
		("empty", "empty or invalid route.rpt"),
		("wrong", "wrong build completion"),
		("missing", "missing design.bit"),
		("invalid", "invalid design.bit header"),
	] {
		let output = command.env("FAKE_BUILD", mode).output().unwrap();
		assert!(String::from_utf8_lossy(&output.stderr).contains("vivado.log"));
		assert!(!String::from_utf8_lossy(&output.stdout).contains("PASS "));
		expect_error(output, message);
	}
	assert!(previous.join("design.bit").is_file());
}
