// import.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Check migration, not merely extraction of paths from a vendor XML file.

use super::*;

const INPUT: &str = "gui/a $[test].xpr";
const HEADER: &str = "<?xml version=\"1.0\"?>\n<!-- Product Version: Vivado v2025.2 (64-bit) -->\n";

fn fixture() -> Project
{
	let project = Project::new("this is deliberately invalid");
	project.write(INPUT, HEADER);
	project.write("rtl/main.vhd", DEMO);
	project.write("gui/soc_wrapper.vhd", "--Date: old\nentity soc_wrapper is end;");
	project.write("rtl/z pins.xdc", "# first");
	project.write("rtl/a.xdc", "# last");
	project.write("rtl/sub/top.sv", "`include \"defs.svh\"\nmodule Board; endmodule");
	project.write("rtl/inc/defs.svh", "`include \"empty.svh\"");
	project.write("rtl/inc/empty.svh", "");
	project.write("rtl/inc/private.txt", "not part of the design");
	project.write(
		"vivado",
		r#"#!/bin/sh
set -eu
test "$*" = '-mode batch -notrace -nojournal -nolog -source build.tcl'
grep -Fq 'open_project -read_only $xpr' build.tcl
grep -Fq 'save_project_as -exclude_run_results' build.tcl
grep -Fq 'write_bd_tcl -include_layout' build.tcl
grep -Fq 'FILESET_TYPE == BlockSrcs' build.tcl
grep -Fq 'get_property PARENT $impl' build.tcl
grep -Fq 'a \$\[test\].xpr"' build.tcl
! grep -Eq 'launch_runs|upgrade_ip|program_hw_devices' build.tcl
echo "${ACTUAL:-2025.2}" >version.txt
echo import >completed.txt
mkdir ip bd
echo '# IP' >ip/tick.tcl
echo '# layout' >bd/soc.tcl
printf '%s\n' '--Date: new' 'entity soc_wrapper is end;' >bd/soc_wrapper.vhd
{
    printf 'runs\tsynth_gui\timpl_gui\n'
    case "$MODE" in
        sv)
            printf 'project\tdesign\tpart\txil_defaultlib\tBoard\nmanual\n'
            printf 'hdl\tSystemVerilog\txil_defaultlib\t%s/rtl/sub/top.sv\n' "$ROOT"
            printf 'define\tWIDTH=12\ninclude\t%s/rtl/inc\n' "$ROOT"
            ;;
        *)
            printf 'project\tdesign\txczu3eg-sbva484-1-e\tboard_lib\tdemo\n'
            printf 'hdl\tVHDL 2008\tboard_lib\t%s/rtl/main.vhd\n' "$ROOT"
            printf 'hdl\tVHDL\tboard_lib\t%s/gui/soc_wrapper.vhd\n' "$ROOT"
            printf 'xdc\t%s/rtl/z pins.xdc\nxdc\t%s/rtl/a.xdc\n' "$ROOT" "$ROOT"
            printf 'parameter\tSize=8\nstrategy\timplementation\tPerformance_Explore\n'
            printf 'directive\troute_design\tNoTimingRelaxation\nip\ttick\nbd\tsoc\n'
            ;;
    esac
    case "$MODE" in
        multiple) printf 'extra\tsynth_2\nextra\timpl_2\n' ;;
        review) printf 'review\tunsupported scoped XDC\n' ;;
        incomplete) rm completed.txt ;;
        empty) : >ip/tick.tcl ;;
        invalid) printf 'ip\t../escape\n' ;;
        broken) printf 'bad record\n' ;;
        fail) exit 1 ;;
    esac
} >inventory.tsv
"#,
	);
	let root = project.0.path();
	fs::set_permissions(root.join("vivado"), fs::Permissions::from_mode(0o755)).unwrap();
	project.write(
		"gui/shiran.local.toml",
		&format!("[vivado.'2025.2']\npath = '{}'", root.display()),
	);
	fs::create_dir(root.join("bin")).unwrap();
	fs::rename(root.join("vivado"), root.join("bin/vivado")).unwrap();
	fs::create_dir(root.join("temp")).unwrap();
	project
}

fn import(project: &Project, mode: &str) -> Command
{
	let mut cmd = project.command();
	cmd.env_remove("SHIRAN_VIVADO")
		.env("ROOT", project.0.path())
		.env("TMPDIR", project.0.path().join("temp"))
		.env("MODE", mode)
		.args(["import", "xpr", INPUT]);
	cmd
}

#[test]
fn require_exactly_one_source_policy_and_a_fresh_destination()
{
	let project = fixture();
	for args in [
		&["--dry-run"][..],
		&["--reference-sources", "--copy-sources", "--dry-run"],
		&["--reference-sources"],
		&["--copy-sources", "--output", "gui"],
	] {
		assert!(!import(&project, "").args(args).output().unwrap().status.success());
	}
	assert_eq!(fs::read_to_string(project.0.path().join(INPUT)).unwrap(), HEADER);
	assert_eq!(fs::read_dir(project.0.path().join("temp")).unwrap().count(), 0);
}

#[test]
fn dry_run_lists_active_pair_and_warns_only_for_extra_project_runs()
{
	let project = fixture();
	for mode in ["multiple", "single"] {
		let output = import(&project, mode).args(["--reference-sources", "--dry-run"]).output().unwrap();
		let errors = String::from_utf8_lossy(&output.stderr);
		assert_eq!(
			errors.contains("importing multiple run pairs is unsupported"),
			mode == "multiple"
		);
		assert_eq!(errors.contains("synth_2, impl_2"), mode == "multiple");
		let text = success(output);
		assert!(text.contains("Active runs: synth_gui -> impl_gui"));
		assert!(text.contains("IP   tick") && text.contains("BD   soc"));
		assert!(text.contains("main.vhd") && text.contains("z pins.xdc"));
	}
	assert_eq!(fs::read_dir(project.0.path().join("temp")).unwrap().count(), 0);
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn referenced_project_keeps_paths_and_exports_selected_designs()
{
	let project = fixture();
	let root = project.0.path();
	let output = import(&project, "multiple")
		.args(["--reference-sources", "--output", "new design"])
		.output()
		.unwrap();
	assert!(success(output).contains("Regenerate: soc_wrapper"));
	let dir = root.join("new design");
	let text = fs::read_to_string(dir.join("shiran.toml")).unwrap();
	assert!(!text.contains("soc_wrapper") && !text.contains("synth_2"));
	assert!(!text.contains(root.to_str().unwrap()));
	let doc: toml::Table = toml::from_str(&text).unwrap();
	let design = &doc["target"]["design"];
	assert_eq!(design["top"].as_str(), Some("board_lib.demo"));
	assert_eq!(design["constraints"][0].as_str(), Some("../rtl/z pins.xdc"));
	assert_eq!(design["constraints"][1].as_str(), Some("../rtl/a.xdc"));
	assert_eq!(design["parameters"]["Size"].as_integer(), Some(8));
	assert_eq!(
		design["runs"]["implementation_strategy"].as_str(),
		Some("Performance_Explore")
	);
	assert_eq!(
		design["runs"]["directives"]["route_design"].as_str(),
		Some("NoTimingRelaxation")
	);
	assert_eq!(doc["set"]["rtl_1"]["files"][0].as_str(), Some("../rtl/main.vhd"));
	assert_eq!(fs::read_to_string(dir.join("bd/soc.tcl")).unwrap(), "# layout\n");
	assert!(dir.join("ip/tick.tcl").is_file() && !dir.join("inputs").exists());
	assert_eq!(fs::read_to_string(root.join(INPUT)).unwrap(), HEADER);
	success(project.command().current_dir(dir).arg("check").output().unwrap());
}

#[test]
fn copy_is_independent_and_collects_only_selected_headers()
{
	let project = fixture();
	let root = project.0.path();
	for mode in ["sv", "single"] {
		success(import(&project, mode).args(["--copy-sources", "--output", mode]).output().unwrap());
	}
	fs::rename(root.join("rtl"), root.join("hidden")).unwrap();
	fs::rename(root.join("gui"), root.join("hidden_gui")).unwrap();
	for mode in ["sv", "single"] {
		success(project.command().current_dir(root.join(mode)).arg("check").output().unwrap());
	}
	assert!(root.join("sv/inputs/inc/empty.svh").is_file());
	assert!(!root.join("sv/inputs/inc/private.txt").exists());
	let text = fs::read_to_string(root.join("sv/shiran.toml")).unwrap();
	assert!(text.contains("explicit") && text.contains("WIDTH=12"));
	assert!(root.join("single/inputs/main.vhd").is_file());
}

#[test]
fn preserve_modified_wrappers_and_flag_unrepresentable_settings()
{
	let project = fixture();
	let root = project.0.path();
	project.write(
		"gui/soc_wrapper.vhd",
		"-- edited\nentity soc_wrapper is end;\n-- hand changes",
	);
	expect_error(
		import(&project, "review")
			.args(["--copy-sources", "--output", "candidate"])
			.output()
			.unwrap(),
		"incomplete import",
	);
	let candidate = root.join("candidate");
	let review = fs::read_to_string(candidate.join("REVIEW.txt")).unwrap();
	assert!(review.contains("unsupported scoped XDC") && review.contains("non-matching block design wrapper"));
	assert!(candidate.join("inputs/gui/soc_wrapper.vhd").is_file());
	assert!(!candidate.join("shiran.toml").exists());
	assert!(candidate.join("shiran.toml.incomplete").is_file());
}

#[test]
fn never_publish_a_failed_or_malformed_session()
{
	let project = fixture();
	for mode in ["fail", "incomplete", "broken", "invalid", "empty", "wrong"] {
		let mut cmd = import(&project, mode);
		if mode == "wrong" {
			cmd.env("ACTUAL", "2023.1");
		}
		let result = cmd.args(["--reference-sources", "--output", "candidate"]).output().unwrap();
		assert!(!result.status.success(), "{mode}");
		assert!(!project.0.path().join("candidate").exists());
	}
}
