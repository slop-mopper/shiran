// platform.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Exercise the classic and Unified launcher contracts without a Vitis install.

#[path = "platform/app.rs"]
mod app;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use super::Project;
use super::TARGET;
use super::expect_error;
use super::handoff;
use super::output_dir;
use super::success;

const DOMAIN: &str = r#"
[domain.bare]
target = "board"
profile = "small"
processor = "ps7_cortexa9_1"
os = "standalone"
"#;

const VITIS: &str = r#"#!/bin/sh
set -eu
test -s design.xsa
test ! -e ws
test ! -e design.bit
test "$SHIRAN_LINKER" = "$EXPECT_LINKER"
mode=$FAKE_VITIS
case "$mode" in
  missing) exit 0 ;;
  wrong) echo 2023.10 >release.txt; exit 1 ;;
esac
case "$SHIRAN_EXPECTED_VITIS" in
  2021.1|2023.1)
    test "$*" = '-nodisp shiran.tcl'
    if grep -q '^[[:space:]]*setws' shiran.tcl; then exit 1; fi
    grep -Fq 'platform create -name board -hw $xsa -out [file normalize ws]' shiran.tcl
    grep -q 'platform generate' shiran.tcl
    grep -Fq 'hsi generate_app -proc $cpu -os standalone -app empty_application' shiran.tcl
    layout=layout
    specs=layout
    echo "$SHIRAN_EXPECTED_VITIS.0" >release.txt
    base=board/bare
    include=$base/bspinclude/include
    library=$base/bsplib/lib
    config=$base/system.mss
    boot=board/boot
    ;;
  2025.2)
    test "$*" = '-s shiran.py'
    grep -q 'get_processor_os_list' shiran.py
    grep -q 'vitis.dispose()' shiran.py
    grep -q 'client.create_app_component' shiran.py
    grep -Fq 'domain=domain, template="empty_application"' shiran.py
    layout=ws/layout/src
    specs=ws/board/export/board/sw/bare
    echo 2025.2 >release.txt
    include=bare/include
    library=bare/lib
    config=bare
    boot=boot
    ;;
  *) exit 1 ;;
esac
printf 'ps7_cortexa9_1\nps7_cortexa9_0\n' >processors.txt
case "$mode" in
  cpu) echo ps7_cortexa9_0 >processors.txt ;;
  duplicate) echo ps7_cortexa9_0 >>processors.txt ;;
  empty) echo >processors.txt ;;
  incomplete) exit 0 ;;
esac
if test -n "${EXPECT_BSP:-}"; then
    test "$(sort bsp.txt)" = "$EXPECT_BSP"
else
    test ! -e bsp.txt
fi
if test -z "$SHIRAN_DOMAIN"; then
    test -z "$SHIRAN_PROCESSOR"
    echo processors >complete.txt
    exit 0
fi
test "$SHIRAN_DOMAIN" = bare
test "$SHIRAN_PROCESSOR" = "$EXPECT_CPU"
echo platform >complete.txt
p=ws/board/export/board
mkdir -p "$p/hw" "$p/sw/$include" "$p/sw/$library" "$p/sw/$boot"
cp design.xsa "$p/hw/design.xsa"
if test "$SHIRAN_LINKER" = 1; then
    mkdir -p "$layout" "$specs" ws/board/zynq_fsbl
    echo 'wrong layout' >ws/board/zynq_fsbl/lscript.ld
    printf '/* vendor %s */\r\nENTRY(_vector_table)\r\n' "$SHIRAN_EXPECTED_VITIS" >"$layout/lscript.ld"
    printf '*startfile:\n%s\n' "$SHIRAN_EXPECTED_VITIS" >"$specs/Xilinx.spec"
    case "$mode" in
      no-script) rm "$layout/lscript.ld" ;;
      empty-script) printf '  \n' >"$layout/lscript.ld" ;;
      linked-script) ln -sf "$PWD/ws/board/zynq_fsbl/lscript.ld" "$layout/lscript.ld" ;;
      no-spec) rm "$specs/Xilinx.spec" ;;
      empty-spec) : >"$specs/Xilinx.spec" ;;
    esac
fi
header="$p/sw/$include/xparameters.h"
case "$mode" in
  noddr) echo header >"$header" ;;
  duplicate-ddr) printf '#define XPAR_PS7_DDR_0_S_AXI_BASEADDR 0x200000\n%.0s' 1 2 >"$header" ;;
  *)
    if test "$config" = bare; then
      echo '#define XPAR_PS7_DDR_0_BASEADDRESS 0x200000' >"$header"
      echo '#define XPAR_PS7_DDR_0_HIGHADDRESS 0x3ffffff' >>"$header"
    else
      echo '#define XPAR_PS7_DDR_0_S_AXI_BASEADDR 0x00200000U' >"$header"
      echo '#define XPAR_PS7_DDR_0_S_AXI_HIGHADDR 0x03FFFFFFU' >>"$header"
    fi
    ;;
esac
if test "$config" = bare; then
    echo 'os: standalone' >"$p/sw/bare/bsp.yaml"
    if test "$mode" != partial; then printf '!<arch>\n%060d' 0 >"$p/sw/$library/libxilstandalone.a"; fi
else
    echo settings >"$p/sw/$config"
fi
printf '!<arch>\n%060d' 0 >"$p/sw/$library/libxil.a"
printf '\177ELF\001\001\001%09d\002\000\050\000%032d' 0 0 >"$p/sw/$boot/fsbl.elf"
cat >"$p/board.xpfm" <<'EOF'
<sdx:platform xmlns:sdx="http://www.xilinx.com/sdx" sdx:name="board">
<sdx:hardwarePlatforms><sdx:hardwarePlatform sdx:path="hw" sdx:name="design.xsa"/></sdx:hardwarePlatforms>
<sdx:softwarePlatforms><sdx:softwarePlatform sdx:path="sw" sdx:name="board.spfm"/></sdx:softwarePlatforms>
</sdx:platform>
EOF
cpu=$SHIRAN_PROCESSOR
if test "$mode" = core; then cpu=ps7_cortexa9_0; fi
cat >"$p/sw/board.spfm" <<EOF
<sdx:platform xmlns:sdx="http://www.xilinx.com/sdx" sdx:name="board">
<sdx:systemConfigurations><sdx:configuration sdx:defaultProcessorGroup="bare">
<sdx:processorGroup sdx:name="bare" sdx:cpuInstance="$cpu">
<sdx:os sdx:name="standalone" sdx:bspConfig="$config" sdx:bspIncludePaths="$include" sdx:bspLibraryPaths="$library"/>
</sdx:processorGroup></sdx:configuration></sdx:systemConfigurations>
</sdx:platform>
EOF
case "$mode" in
  fail) exit 2 ;;
  stale) echo wrong >"$p/hw/design.xsa" ;;
  library) printf '%060d' 0 >"$p/sw/$library/libxil.a" ;;
  fsbl) printf '%060d' 0 >"$p/sw/$boot/fsbl.elf" ;;
  link) ln -s "$PWD/design.xsa" "$p/another.xsa" ;;
  descriptor) rm "$p/board.xpfm" ;;
  record) echo processors >complete.txt ;;
esac
"#;

fn tools(project: &Project, release: &str) -> Command
{
	let mut command = handoff::board(project);
	project.manifest(
		&TARGET
			.replace("2023.1", release)
			.replace("\"config/board.toml\"", "\"config/board.toml\", \"config/domain.toml\""),
	);
	project.write("config/domain.toml", DOMAIN);
	handoff::fixture_for(project, release, "", &[]);
	project.write("fake software", VITIS);
	let path = project.0.path().join("fake software");
	fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
	command.env("FAKE_RELEASE", release).env("FAKE_VITIS", "ok").env_remove("EXPECT_BSP");
	command.env("EXPECT_CPU", "ps7_cortexa9_1").env("SHIRAN_BOOTGEN", "/unused-bootgen");
	command.env("EXPECT_LINKER", "0").env("SHIRAN_LINKER", "1");
	command.env("SHIRAN_XSCT", "/unused-xsct").env("SHIRAN_VITIS", "/unused-vitis");
	command.env(
		if release == "2025.2" {
			"SHIRAN_VITIS"
		} else {
			"SHIRAN_XSCT"
		},
		path,
	);
	command
}

#[test]
fn processor_discovery_and_named_platforms_are_fresh_and_release_specific()
{
	for release in ["2021.1_AR76780", "2023.1", "2025.2"] {
		let project = Project::new(TARGET);
		let text = success(tools(&project, release).arg("processors").output().unwrap());
		assert!(text.contains("Processor: ps7_cortexa9_0\nProcessor: ps7_cortexa9_1"));
		assert!(!text.contains("Platform:"));
		let discovery = output_dir(&text);
		assert!(!discovery.join("board").exists());

		let mut command = tools(&project, release);
		command.args(["platform", "bare"]);
		let text = success(command.output().unwrap());
		let dir = output_dir(&text);
		assert_ne!(dir, discovery);
		assert!(text.contains("Platform:"));
		assert!(dir.join("board/board.xpfm").is_file());
		assert!(dir.join("vitis.log").is_file());
		assert!(!dir.join("ws").exists());
		assert!(fs::read_to_string(dir.join("build.tcl")).unwrap().contains("extra.xdc"));

		command.env("FAKE_BUILD", "timing");
		expect_error(command.output().unwrap(), "negative timing slack");
		let output = command.arg("--allow-failed-timing-closure").output().unwrap();
		assert!(String::from_utf8_lossy(&output.stderr).contains("failed timing closure"));
		assert!(!success(output).contains("PASS "));
	}
}

#[test]
fn bsp_settings_belong_only_to_the_selected_domain()
{
	for (release, settings, expected) in [
		("2021.1_AR76780", "stdout = 'ps7_uart_1'", "stdout ps7_uart_1"),
		(
			"2023.1",
			"sleep_timer = 'ps7_ttc_0'\nttc_select_cntr = 0\nstdin = 'none'\nxil_interrupt = false",
			"sleep_timer ps7_ttc_0\nstdin none\nttc_select_cntr 0\nxil_interrupt false",
		),
		(
			"2025.2",
			"stdout = 'ps7_uart_0'\nstdin = 'ps7_uart_0'\nsleep_timer = 'ps7_scutimer_0'",
			"sleep_timer ps7_scutimer_0\nstdin ps7_uart_0\nstdout ps7_uart_0",
		),
	] {
		let project = Project::new(TARGET);
		let mut command = tools(&project, release);
		let other = DOMAIN.replace("domain.bare", "domain.unrelated");
		project.write(
			"config/domain.toml",
			&format!("{DOMAIN}\n[domain.bare.bsp]\n{settings}\n{other}\nbsp = {{ unknown = 4 }}"),
		);
		let output = command.args(["platform", "bare"]).env("EXPECT_BSP", expected).output().unwrap();
		assert!(success(output).contains("Platform:"));

		// No settings file should survive from a previous invocation.
		project.write("config/domain.toml", &format!("{DOMAIN}\nbsp = {{}}"));
		success(command.env_remove("EXPECT_BSP").output().unwrap());
	}
}

#[test]
fn reject_invalid_bsp_settings_before_hardware()
{
	for (release, settings, diagnostic) in [
		("2023.1", "stdin = 1", "bsp.stdin"),
		("2023.1", "stdout = 'ps7_uart_1; exit'", "bsp.stdout"),
		("2023.1", "sleep_timer = 'none'", "bsp.sleep_timer"),
		("2023.1", "ttc_select_cntr = 3", "0, 1 or 2"),
		("2023.1", "ttc_select_cntr = 1", "requires a TTC"),
		("2023.1", "xil_interrupt = 'true'", "boolean"),
		("2025.2", "xil_interrupt = true", "classic Vitis"),
		("2025.2", "ttc_select_cntr = 0", "classic Vitis"),
		(
			"2025.2",
			"stdin = 'ps7_uart_0', stdout = 'ps7_uart_1'",
			"matching bsp.stdin",
		),
	] {
		let project = Project::new(TARGET);
		let mut command = tools(&project, release);
		project.write("config/domain.toml", &format!("{DOMAIN}\nbsp = {{ {settings} }}"));
		expect_error(command.args(["platform", "bare"]).output().unwrap(), diagnostic);
		assert!(!project.0.path().join(".shiran").exists());
	}
}

#[test]
fn unified_needs_the_standalone_library_in_addition_to_the_driver_archive()
{
	let project = Project::new(TARGET);
	let output = tools(&project, "2025.2")
		.args(["platform", "bare"])
		.env("FAKE_VITIS", "partial")
		.output()
		.unwrap();
	expect_error(output, "libxilstandalone.a");
}

#[test]
fn incomplete_or_inconsistent_platforms_are_not_published()
{
	let project = Project::new(TARGET);
	let mut command = tools(&project, "2023.1");
	command.args(["platform", "bare"]);
	for (mode, message) in [
		("wrong", "expected Vitis 2023.1"),
		("missing", "missing release.txt"),
		("incomplete", "missing complete.txt"),
		("duplicate", "duplicate Vitis processor"),
		("empty", "no processors"),
		("cpu", "not found"),
		("record", "wrong Vitis completion"),
		("fail", "vitis failed"),
		("stale", "different XSA"),
		("core", "cpuInstance"),
		("library", "invalid BSP library"),
		("fsbl", "ARM FSBL"),
		("link", "unexpected link"),
		("descriptor", "board.xpfm"),
	] {
		let output = command.env("FAKE_VITIS", mode).output().unwrap();
		let text = String::from_utf8_lossy(&output.stdout);
		assert!(!text.contains("Platform:") && !text.contains("PASS "));
		assert!(!output_dir(&text).join("board").exists());
		expect_error(output, message);
	}
}

#[test]
fn reject_unknown_or_unsupported_domains_before_building_hardware()
{
	let project = Project::new(TARGET);
	let mut command = tools(&project, "2023.1");
	project.fails(&["platform", "absent"], "unknown domain");
	command.args(["platform", "bare"]);
	for (domain, message) in [
		(DOMAIN.replace("standalone", "linux"), "standalone"),
		(DOMAIN.replace("ps7_cortexa9_1", "any"), "Zynq-7000"),
		(DOMAIN.replace("small", "other"), "profile"),
		(DOMAIN.replace("board", "other"), "unknown target"),
		(
			format!("{DOMAIN}\nbsp = {{ stdut = 'uart' }}"),
			"unsupported BSP setting",
		),
		(format!("{DOMAIN}\nextra = 1"), "unknown field"),
	] {
		project.write("config/domain.toml", &domain);
		expect_error(command.output().unwrap(), message);
		assert!(!project.0.path().join(".shiran").exists());
	}
}
