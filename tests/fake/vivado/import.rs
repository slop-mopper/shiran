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
case "$MODE" in
    libraries)
        dir=${LD_LIBRARY_PATH%%:*}
        test -L "$dir/renamed.so"
        test "$(readlink "$dir/renamed.so")" = "$ROOT/lib/source.so"
        echo "$dir" >"$ROOT/seen"
        test "$EXIT" = 0 || exit "$EXIT" ;;
    configured)
        test "$FROM_USER" = 'global only'
        test "$REPLACED" = "$EXPECTED" ;;
    startup)
        echo "launcher: missing shared library" >&2
        exit 127 ;;
    unvalidated|bad-clock)
        echo "bd soc" >stage.txt
        echo "2025.2" >version.txt
        printf '%s\r\n' 'CRITICAL WARNING: [BD 5-339] Unvalidated design; this Tcl file' \
            '<bd/soc.tcl> may result in errors during validation.' 'WARNING: unrelated'
        if test "$MODE" = bad-clock; then
            printf '%s\n' 'ERROR: [BD 41-758] Missing clock:' '/tick/CLK' '' 'SHIRAN: validation failed'
            exit 1
        fi
        echo "SHIRAN: settings"
        echo "INFO: Exiting Vivado"
        echo import >completed.txt
        exit 0 ;;
    running)
        mkdir sandbox
        echo "private data" >sandbox/design.xpr
        echo "$$" >"$ROOT/ready"
        sleep 4
        echo "continued" >"$ROOT/continued" ;;
esac
if test "$MODE" = capture; then cp build.tcl "$ROOT/import.tcl"; fi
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
fn import_uses_global_defaults_without_a_manifest_and_overlays_only_the_xpr_directory()
{
	let project = fixture();
	let root = project.0.path();
	fs::remove_file(root.join("shiran.toml")).unwrap();
	fs::remove_file(root.join("gui/shiran.local.toml")).unwrap();
	project.write("shiran.local.toml", "invalid caller = true");
	project.write(
		"user/shiran/config.toml",
		&format!(
			"[vivado.'2025.2']\npath='{}'\nenv.FROM_USER='global only'\nenv.REPLACED='user'",
			root.display()
		),
	);
	let mut cmd = import(&project, "configured");
	cmd.args(["--reference-sources", "--dry-run"]);
	assert!(success(cmd.env("EXPECTED", "user").output().unwrap()).contains("Active runs:"));
	assert!(!root.join("gui/shiran.local.toml").exists());

	project.write("gui/shiran.local.toml", "[vivado.'2025.2'.env]\nREPLACED='checkout'");
	assert!(success(cmd.env("EXPECTED", "checkout").output().unwrap()).contains("Active runs:"));

	project.write("user/shiran/config.toml", "malformed = [");
	expect_error(cmd.output().unwrap(), "config.toml");
	success(
		cmd.arg("--no-global-config")
			.env("SHIRAN_VIVADO", root.join("bin/vivado"))
			.env("FROM_USER", "global only")
			.output()
			.unwrap(),
	);
}

#[cfg(target_os = "linux")]
fn import_libraries(project: &Project)
{
	project.write("lib/source.so", "fixture");
	project.write(
		"user/shiran/config.toml",
		&format!(
			"[vivado.'2025.2']\nlibrary_files=[{{source='{}/lib/source.so', target='renamed.so'}}]",
			project.0.path().display()
		),
	);
}

#[cfg(target_os = "linux")]
#[test]
fn import_uses_the_global_library_alias_and_removes_it_on_success_or_failure()
{
	let project = fixture();
	let root = project.0.path();
	import_libraries(&project);
	fs::remove_file(root.join("shiran.toml")).unwrap();
	for code in ["0", "127"] {
		let result = import(&project, "libraries")
			.env("EXIT", code)
			.args(["--reference-sources", "--dry-run"])
			.output()
			.unwrap();
		assert_eq!(result.status.success(), code == "0", "{result:?}");
		let dir = fs::read_to_string(root.join("seen")).unwrap();
		fs::remove_file(root.join("seen")).unwrap();
		assert!(!std::path::Path::new(dir.trim()).exists());
		assert_eq!(fs::read_dir(root.join("temp")).unwrap().count(), 0);
		assert_eq!(fs::read_to_string(root.join("lib/source.so")).unwrap(), "fixture");
	}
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
		assert_eq!(
			fs::read_dir(project.0.path().join("temp")).unwrap().count(),
			0,
			"{mode}"
		);
	}
}

#[test]
fn validate_the_private_diagram_before_exporting_its_tcl()
{
	let project = fixture();
	let root = project.0.path();
	// Capture the actual embedded script rather than checking a source file.
	success(import(&project, "capture").args(["--copy-sources", "--dry-run"]).output().unwrap());
	let script = fs::read_to_string(root.join("import.tcl")).unwrap();
	let mut rest = script.as_str();
	for step in [
		"save_project_as -exclude_run_results",
		"expected one private block design",
		"open_bd_design $bd",
		"validate_block $name",
		"check_messages",
		"write_bd_tcl -include_layout",
		"make_wrapper -force",
	] {
		rest = rest.split_once(step).unwrap_or_else(|| panic!("missing or out of order: {step}")).1;
	}
}

#[test]
fn multiline_vivado_messages_reach_both_the_live_stream_and_the_final_diagnostic()
{
	let project = fixture();
	for (mode, message) in [
		(
			"unvalidated",
			"CRITICAL WARNING: [BD 5-339] Unvalidated design; this Tcl file\n<bd/soc.tcl> may result in errors during validation.",
		),
		("bad-clock", "ERROR: [BD 41-758] Missing clock:\n/tick/CLK"),
	] {
		let output = import(&project, mode).args(["--copy-sources", "--output", "candidate"]).output().unwrap();
		assert!(!output.status.success());
		let stderr = String::from_utf8(output.stderr).unwrap().replace("\r\n", "\n");
		let (stream, summary) = stderr.rsplit_once("\nerror: ").unwrap();
		assert!(stream.contains(message), "{stream}");
		assert!(summary.contains(message), "{summary}");
		assert!(
			!summary.contains("WARNING: unrelated") && !summary.contains("SHIRAN:"),
			"{summary}"
		);
		assert!(!stream.contains("WARNING: unrelated") && !stream.contains("INFO: Exiting Vivado"));
		if mode == "unvalidated" {
			assert!(stream.contains("SHIRAN: settings"));
		} else {
			assert!(!summary.contains("CRITICAL WARNING:"));
		}
		assert!(!project.0.path().join("candidate").exists());
	}
}

#[test]
fn import_retains_unfiltered_failures_and_verbose_can_follow_a_nested_command()
{
	let project = fixture();
	for verbose in [false, true] {
		let mut cmd = import(&project, "unvalidated");
		cmd.args(["--reference-sources", "--dry-run"]);
		if verbose {
			cmd.arg("--verbose");
		}
		let output = cmd.output().unwrap();
		assert!(!output.status.success());
		let stderr = String::from_utf8(output.stderr).unwrap();
		assert_eq!(stderr.contains("INFO: Exiting Vivado"), verbose);
		assert_eq!(stderr.contains("WARNING: unrelated"), verbose);
		assert!(stderr.contains("may result in errors during validation."), "{stderr}");
	}
	let logs = fs::read_dir(project.0.path().join(".shiran")).unwrap().collect::<Vec<_>>();
	assert_eq!(logs.len(), 2);
	for entry in logs {
		let text = fs::read_to_string(entry.unwrap().path()).unwrap();
		assert!(text.contains("WARNING: unrelated") && text.contains("INFO: Exiting Vivado"));
	}
}

#[test]
fn failed_launch_keeps_only_the_log_and_never_sweeps_other_imports()
{
	let project = fixture();
	let root = project.0.path();
	project.write("temp/shiran-import-other/owned", "untouched");
	let output = import(&project, "startup").args(["--reference-sources", "--dry-run"]).output().unwrap();
	let diagnostic = String::from_utf8_lossy(&output.stderr);
	assert!(!output.status.success());
	assert!(diagnostic.contains("Vivado stage 'launch'"));
	assert!(diagnostic.contains("missing shared library"));
	assert!(!diagnostic.contains("shiran-import-"), "{diagnostic}");
	let logs: Vec<_> = fs::read_dir(root.join(".shiran")).unwrap().map(|f| f.unwrap().path()).collect();
	assert_eq!(logs.len(), 1);
	assert_eq!(
		fs::read_to_string(&logs[0]).unwrap(),
		"launcher: missing shared library\n"
	);
	assert!(diagnostic.contains(logs[0].file_name().unwrap().to_str().unwrap()));
	assert_eq!(fs::read_dir(root.join("temp")).unwrap().count(), 1);
	assert_eq!(
		fs::read_to_string(root.join("temp/shiran-import-other/owned")).unwrap(),
		"untouched"
	);
}

#[test]
fn log_write_failure_does_not_hide_the_launcher_error_or_keep_its_project()
{
	let project = fixture();
	project.write(".shiran", "not a directory");
	let output = import(&project, "startup").args(["--copy-sources", "--dry-run"]).output().unwrap();
	let diagnostic = String::from_utf8_lossy(&output.stderr);
	assert!(!output.status.success());
	assert!(diagnostic.contains("could not save the import log"));
	assert!(diagnostic.contains("Vivado stage 'launch'") && diagnostic.contains("missing shared library"));
	assert_eq!(fs::read_dir(project.0.path().join("temp")).unwrap().count(), 0);
}

#[test]
fn interrupted_import_stops_the_launcher_and_removes_its_private_project()
{
	use std::process::Stdio;
	use std::time::Duration;

	use nix::errno::Errno;
	use nix::sys::signal::Signal;
	use nix::sys::signal::kill;
	use nix::unistd::Pid;

	for signal in [Signal::SIGINT, Signal::SIGTERM, Signal::SIGHUP] {
		let project = fixture();
		let root = project.0.path();
		#[cfg(target_os = "linux")]
		import_libraries(&project);
		let child = import(&project, "running")
			.args(["--copy-sources", "--output", "candidate"])
			.stdout(Stdio::null())
			.stderr(Stdio::piped())
			.spawn()
			.unwrap();
		// Wait until the launcher has actually created a private project.
		let launcher = (0..400)
			.find_map(|_| {
				std::thread::sleep(Duration::from_millis(5));
				fs::read_to_string(root.join("ready")).ok()?.trim().parse::<i32>().ok()
			})
			.expect("fake Vivado not ready");
		kill(Pid::from_raw(child.id() as i32), signal).unwrap();
		expect_error(child.wait_with_output().unwrap(), "import interrupted");
		assert_eq!(kill(Pid::from_raw(launcher), None), Err(Errno::ESRCH));
		assert!(!root.join("candidate").exists());
		assert!(!root.join(".shiran").exists());
		assert_eq!(fs::read_dir(root.join("temp")).unwrap().count(), 0);
	}
}
