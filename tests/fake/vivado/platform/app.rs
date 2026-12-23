// app.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Check the direct application build without a real cross compiler.

#[path = "boot.rs"]
mod boot;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use super::DOMAIN;
use super::Project;
use super::TARGET;
use super::expect_error;
use super::output_dir;
use super::success;
use super::tools;

const APP: &str = r#"
[app.check]
domain = "bare"
sources = ["first/source.c", "dir $[x];/source.c"]
include_dirs = ["my headers", "inc"]

[app.other]
domain = "missing"
sources = ["missing.c"]
"#;

const GCC: &str = r#"#!/bin/sh
set -eu
test -s board/board.xpfm
case "$1" in
  --version) echo "vendor GCC 12"; exit 0 ;;
  -dumpmachine)
    if test "$MODE" = host; then echo x86_64-linux-gnu; else echo arm-xilinx-eabi; fi
    exit 0 ;;
esac
stage=$1
shift
test "$1 $2 $3" = '-mcpu=cortex-a9 -mfpu=vfpv3 -mfloat-abi=hard'
shift 3
case "$FAKE_RELEASE" in
  2025.2) include=board/sw/bare/include; lib=board/sw/bare/lib ;;
  *) include=board/sw/board/bare/bspinclude/include; lib=board/sw/board/bare/bsplib/lib ;;
esac
test -s "$include/xparameters.h"
test -s "$lib/libxil.a"
if test "$stage" = -c; then
    # Select C without overriding the compiler's default dialect.
    test "$1 $2" = '-x c'
    shift 2
    if test "$FAKE_RELEASE" = 2025.2; then test "$1" = -DSDT; shift; fi
    test "$#" = 9
    test "$1" = -I && test "$2" = "$include"
    test "$3" = -I && test "$4" = "$ROOT/my headers"
    test "$5" = -I && test "$6" = "$ROOT/inc"
    test "$8" = -o
    case "$9" in
      source-0.o) test "$7" = "$ROOT/first/source.c"; test ! -e source-1.o ;;
      source-1.o) test "$7" = "$ROOT/dir \$[x];/source.c"; test -s source-0.o ;;
      *) exit 3 ;;
    esac
    case "$MODE" in
      compile) exit 4 ;;
      missing) exit 0 ;;
      invalid) cp "$ROOT/image" "$9" ;;
      *) cp "$ROOT/object" "$9" ;;
    esac
    exit 0
fi
test "$stage" = '-specs=./Xilinx.spec'
test "$1 $2 $3 $4" = "-T ./lscript.ld -L $lib"
test -s lscript.ld
test -s Xilinx.spec
test "$5 $6" = 'source-0.o source-1.o'
test "$7" = '-Wl,--build-id=none,--fatal-warnings,-Map=application.map'
test "$8 $9" = '-Wl,--start-group -lxil'
shift 9
if test "$FAKE_RELEASE" = 2025.2; then
    test "$1 $2" = '-lxilstandalone -lxiltimer'
    shift 2
fi
test "$*" = '-lc -lm -lgcc -Wl,--end-group -o application.tmp'
test ! -e check.elf
if test "$MODE" != nomap; then echo linked >application.map; fi
if test "$MODE" = noelf; then exit 0; fi
cp "$ROOT/image" application.tmp
if test "$MODE" = link; then exit 2; fi
"#;

/// A single load segment with 32 file-backed bytes at the fixture's DDR base.
fn image() -> [u8; 116]
{
	let mut elf = [0; 116];
	elf[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
	elf[16] = 2;
	elf[18] = 40;
	elf[20] = 1;
	elf[26] = 0x20;
	elf[28] = 52;
	elf[37] = 4;
	elf[40] = 52;
	elf[42] = 32;
	elf[44] = 1;
	elf[52] = 1;
	elf[56] = 84;
	elf[62] = 0x20;
	elf[66] = 0x20;
	elf[68] = 32;
	elf[72] = 32;
	elf[76] = 5;
	elf
}

fn compiler(project: &Project, release: &str) -> Command
{
	let mut command = toolchain(project, release);
	command.args(["app", "check"]);
	command
}

fn toolchain(project: &Project, release: &str) -> Command
{
	let mut command = tools(project, release);
	let root = project.0.path();
	project.write("config/domain.toml", &format!("{DOMAIN}{APP}"));
	for name in ["first/source.c", "dir $[x];/source.c", "my headers/x.h", "inc/y.h"] {
		project.write(name, "");
	}
	project.write("cross compiler", GCC);
	let gcc = root.join("cross compiler");
	fs::set_permissions(&gcc, fs::Permissions::from_mode(0o755)).unwrap();
	fs::write(root.join("image"), image()).unwrap();
	let mut object = image();
	object[16] = 1;
	fs::write(root.join("object"), object).unwrap();
	command
		.env("SHIRAN_ARM_GCC", gcc)
		.env_remove("SHIRAN_ARM_GXX")
		.env("ROOT", root)
		.env("MODE", "ok");
	command.env("EXPECT_LINKER", "1").env("SHIRAN_LINKER", "0");
	command
}

#[test]
fn app_compiles_only_selected_sources_and_uses_the_matching_bsp()
{
	for release in ["2021.1_AR76780", "2023.1", "2025.2"] {
		let project = Project::new(TARGET);
		let mut command = compiler(&project, release);
		let text = success(command.output().unwrap());
		assert!(text.contains("Application:") && text.contains("vendor GCC 12"));
		let dir = output_dir(&text);
		assert_eq!(fs::read(dir.join("check.elf")).unwrap(), image());
		assert!(dir.join("application.map").is_file());
		let series = &release[..6];
		assert_eq!(
			fs::read_to_string(dir.join("lscript.ld")).unwrap(),
			format!("/* vendor {series} */\r\nENTRY(_vector_table)\r\n")
		);
		assert_eq!(
			fs::read_to_string(dir.join("Xilinx.spec")).unwrap(),
			format!("*startfile:\n{series}\n")
		);
		assert!(!dir.join("ddr.ld").exists() && !dir.join("startup.spec").exists());
		assert!(fs::read_to_string(dir.join("build.tcl")).unwrap().contains("extra.xdc"));

		let output = command.env("FAKE_BUILD", "timing").arg("--allow-failed-timing-closure").output().unwrap();
		assert!(String::from_utf8_lossy(&output.stderr).contains("failed timing closure"));
		let next = success(output);
		assert_ne!(output_dir(&next), dir);
		assert!(next.contains("Application:") && !next.contains("PASS "));
	}
}

#[test]
fn missing_vendor_defaults_never_fall_back_to_the_fsbl_or_a_previous_build()
{
	for release in ["2023.1", "2025.2"] {
		let project = Project::new(TARGET);
		let mut command = compiler(&project, release);
		success(command.output().unwrap());
		for (mode, file) in [
			("no-script", "lscript.ld"),
			("empty-script", "lscript.ld"),
			("linked-script", "lscript.ld"),
			("no-spec", "Xilinx.spec"),
			("empty-spec", "Xilinx.spec"),
		] {
			let output = command.env("FAKE_VITIS", mode).output().unwrap();
			let dir = output_dir(&String::from_utf8_lossy(&output.stdout));
			assert!(!dir.join("arm-gcc-version.log").exists() && !dir.join("check.elf").exists());
			expect_error(output, &format!("Vitis application {file}"));
		}
	}
}

#[test]
fn app_rejects_bad_selections_before_hardware()
{
	let project = Project::new(TARGET);
	let mut command = compiler(&project, "2023.1");
	project.fails(&["app", "absent"], "unknown application");
	for (app, message) in [
		(APP.replace("bare", "none"), "unknown domain"),
		(APP.replace("first/source.c", "inc/main.C"), "expected a .c, .cc"),
		(APP.replace("first/source.c", "missing.c"), "opening missing.c"),
		(APP.replace("first/source.c", "/main.c"), "relative path"),
		(
			APP.replace("dir $[x];/source.c", "first/./source.c"),
			"duplicate source",
		),
		(APP.replace("\"inc\"", "\"first/source.c\""), "not an include directory"),
		(APP.replace("include_dirs", "includes"), "unknown field"),
		(
			"[app.check]\ndomain='bare'\nsources=[]".to_owned(),
			"no C or C++ sources",
		),
	] {
		project.write("config/domain.toml", &format!("{DOMAIN}{app}"));
		expect_error(command.output().unwrap(), message);
	}
	project.write("config/domain.toml", &format!("{DOMAIN}{APP}"));
	expect_error(
		command.env("SHIRAN_ARM_GCC", "local").output().unwrap(),
		"absolute path",
	);
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn standards_and_driver_arguments_are_scoped_to_the_selected_language_and_stage()
{
	let project = Project::new(TARGET);
	let mut command = compiler(&project, "2025.2");
	let root = project.0.path();
	let driver = r#"#!/bin/sh
set -eu
case "$1" in
    --version) echo 'vendor GCC 13'; exit ;;
    -dumpmachine) echo arm-xilinx-eabi; exit ;;
    -c) for object do :; done; log="$object.args"; cp "$ROOT/object" "$object" ;;
    -specs=*) log=link.args; echo map >application.map; cp "$ROOT/image" application.tmp ;;
    *) exit 1 ;;
esac
printf '%s\n' "$0" "$@" >"$log"
"#;
	for name in ["cross compiler", "cross c++"] {
		project.write(name, driver);
		fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o755)).unwrap();
	}
	command.env("SHIRAN_ARM_GXX", root.join("cross c++"));
	project.write("value.cpp", "");
	let settings = r#"
[app.check]
domain = "bare"
sources = ["value.cpp", "first/source.c"]
c_standard = "c11"
cpp_standard = "gnu++17"
compiler_args = ["-O2", "-DNOTE=two words", '-DLITERAL=$HOME;[hi]']
linker_args = ["-Wl,--defsym=mark=13", "-lm"]
"#;
	project.write("config/domain.toml", &format!("{DOMAIN}{settings}"));
	let dir = output_dir(&success(command.output().unwrap()));
	let read = |file| fs::read_to_string(dir.join(file)).unwrap();
	let cpp = read("source-0.o.args");
	let c = read("source-1.o.args");
	let link = read("link.args");
	assert!(cpp.starts_with(root.join("cross c++").to_str().unwrap()));
	assert!(c.starts_with(root.join("cross compiler").to_str().unwrap()));
	assert!(cpp.contains("\n-x\nc++\n-std=gnu++17\n-DSDT\n") && !cpp.contains("-std=c11"));
	assert!(c.contains("\n-x\nc\n-std=c11\n-DSDT\n") && !c.contains("gnu++17"));
	for text in [c, cpp] {
		assert!(text.contains("\n-O2\n-DNOTE=two words\n-DLITERAL=$HOME;[hi]\n"));
		assert!(!text.contains("--defsym"));
	}
	assert!(link.starts_with(root.join("cross c++").to_str().unwrap()));
	assert!(link.contains("\nsource-0.o\nsource-1.o\n-Wl,--defsym=mark=13\n-lm\n"));
	assert!(link.contains(
		"\n-Wl,--start-group\n-lxil\n-lxilstandalone\n-lxiltimer\n-Wl,-lgcc,-lc,-lm,-lstdc++\n-Wl,--end-group\n"
	));
	assert!(!link.contains("-std=") && !link.contains("-O2"));

	// C++ alone does not need GCC or an explicit standard.
	project.write("value.cc", "");
	project.write("value.cxx", "");
	project.write(
		"config/domain.toml",
		&format!("{DOMAIN}\n[app.check]\ndomain='bare'\nsources=['value.cc','value.cxx']"),
	);
	let dir = output_dir(&success(
		command.env("SHIRAN_ARM_GCC", root.join("missing")).output().unwrap(),
	));
	assert!(!dir.join("arm-gcc-version.log").exists());
	assert!(!fs::read_to_string(dir.join("source-0.o.args")).unwrap().contains("-std="));
}

#[test]
fn invalid_or_conflicting_options_fail_before_hardware()
{
	let project = Project::new(TARGET);
	let mut command = compiler(&project, "2023.1");
	for (setting, message) in [
		("c_standard='c++17'", "invalid c_standard"),
		("cpp_standard='gnu++17'", "has no matching sources"),
		("c_standard='c11 -O3'", "invalid c_standard"),
		("compiler_args=['-std=c99']", "reserved argument"),
		("compiler_args=['@options']", "reserved argument"),
		("linker_args=['-Wl,-T,custom.ld']", "reserved argument"),
		("linker_args=['-oresult']", "reserved argument"),
		("linker_args=['']", "invalid argument"),
	] {
		let app = APP.replace("[app.check]", &format!("[app.check]\n{setting}"));
		project.write("config/domain.toml", &format!("{DOMAIN}{app}"));
		expect_error(command.output().unwrap(), message);
	}
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn broken_tools_and_bad_memory_do_not_publish_an_application()
{
	let project = Project::new(TARGET);
	let mut command = compiler(&project, "2023.1");
	for (mode, message) in [
		("host", "bare-metal ARM compiler"),
		("noddr", "expected PS7 DDR"),
		("duplicate-ddr", "ambiguous DDR"),
		("compile", "compile-0 failed"),
		("missing", "missing"),
		("invalid", "invalid ARM ELF"),
		("link", "link failed"),
		("nomap", "missing application.map"),
		("noelf", "missing"),
	] {
		let platform = if mode.ends_with("ddr") { mode } else { "ok" };
		let output = command.env("MODE", mode).env("FAKE_VITIS", platform).output().unwrap();
		let text = String::from_utf8_lossy(&output.stdout);
		assert!(!text.contains("Application:") && !output_dir(&text).join("check.elf").exists());
		expect_error(output, message);
	}
}

#[test]
fn link_success_cannot_mask_a_bad_elf()
{
	let project = Project::new(TARGET);
	let mut command = compiler(&project, "2025.2");
	for (field, value, message) in [
		(18, 62, "invalid ARM ELF"),
		(24, 40, "entry at DDR base"),
		(37, 0, "hard-float"),
		(42, 0, "header table"),
		(56, 85, "load segment"),
		(66, 0, "load segment"),
		(75, 4, "load segment"),
		(76, 4, "executable vector table"),
	] {
		let mut elf = image();
		elf[field] = value;
		fs::write(project.0.path().join("image"), elf).unwrap();
		let output = command.output().unwrap();
		assert!(!output_dir(&String::from_utf8_lossy(&output.stdout)).join("check.elf").exists());
		expect_error(output, message);
	}
}
