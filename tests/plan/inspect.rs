// inspect.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! No shell, installations, writable tool workspace or real hardware required.

use super::DEMO;
use super::Project;
use super::success;

fn inspect(project: &Project, arguments: &[&str]) -> String
{
	let output = project
		.command()
		.env("PATH", project.0.path().join("empty"))
		.env("SHIRAN_VITIS", project.0.path().join("missing-vitis"))
		.env("SHIRAN_XSCT", project.0.path().join("missing-xsct"))
		.args(arguments)
		.output()
		.unwrap();
	let text = success(output);
	assert!(!project.0.path().join(".shiran").exists());
	assert!(!project.0.path().join("executed").exists());
	text
}

const BOARD: &str = r#"
vivado = "2023.1"
[target.board]
part = "xc7z020clg400-1"
top = "Demo"
sources = ["demo.vhd"]
parameters = { BITS = 12 }
constraints = ["pins.xdc"]
profiles = ["small"]
[target.board.runs]
synthesis_strategy = "Flow_PerfOptimized_high"
implementation_strategy = "Performance_Explore"
directives = { place_design = "Explore" }
[profile.small]
parameters = { bItS = 8 }
constraints = ["clock.xdc"]
"#;

fn board(manifest: &str) -> Project
{
	let project = Project::new(manifest);
	project.write("demo.vhd", "entity demo is generic(bits: positive); end;");
	project.write("pins.xdc", "close [open executed w]");
	project.write("clock.xdc", "error {do not evaluate constraints}");
	project
}

#[test]
fn hardware_preview_uses_the_selected_profile_and_constraint_order()
{
	let project = board(BOARD);
	let base = inspect(&project, &["plan"]);
	assert!(base.contains("parameter: bits=12") && !base.contains("clock.xdc"));
	let small = inspect(&project, &["plan", "--target", "board", "--profile", "small"]);
	for expected in [
		"profile: small",
		"vivado: 2023.1",
		"part: xc7z020clg400-1",
		"top: work.demo",
		"1. work vhdl-2008 demo.vhd",
		"parameter: bits=8",
		"xdc: pins.xdc\n  xdc: clock.xdc",
		"synthesis_strategy: Flow_PerfOptimized_high",
		"implementation_strategy: Performance_Explore",
		"directive: place_design=Explore",
	] {
		assert!(small.contains(expected), "{expected}: {small}");
	}
	assert!(!small.contains("bits=12"));
	assert_eq!(small, inspect(&project, &["plan", "--profile", "small"]));
	assert!(inspect(&project, &["check"]).contains("hardware variants=2"));
}

#[test]
fn check_catches_other_variants_while_plan_matches_synthesis_selection()
{
	let project = board(&BOARD.replace("bItS", "BITZ"));
	assert!(inspect(&project, &["plan"]).contains("bits=12"));
	for args in [
		&["check"][..],
		&["plan", "--profile", "small"],
		&["synth", "--profile", "small"],
	] {
		project.fails(args, "unknown generic 'BITZ'");
	}
	project.manifest(&BOARD.replace("clock.xdc", "pins.xdc"));
	project.fails(&["check"], "duplicate constraint");
	project.manifest(&BOARD.replace("profiles = [\"small\"]", "profiles = [\"unknown\"]"));
	project.fails(&["check"], "unknown profile 'unknown'");
	project.fails(&["plan", "--profile", "small"], "not enabled");
	project.manifest(&BOARD.replace("constraints = [\"pins.xdc\"]", ""));
	assert!(inspect(&project, &["plan"]).contains("synthesis only"));
	inspect(&project, &["check"]);
}

#[test]
fn simulation_preview_inherits_defaults_and_respects_filters()
{
	let project = Project::new(
		r#"
[simulation]
simulators = ["ghdl", "nvc"]
wall_time = "3 s"
delta_cycles = 40
simulation_time = "10 us"
[test.simple]
top = "DEMO"
sources = ["demo.vhd"]
wall_time = "125 ms"
generics = { size = 4 }
"#,
	);
	project.write("demo.vhd", "entity demo is generic(size: positive); end;");
	let preview = inspect(&project, &["plan"]);
	for expected in [
		"simulators: ghdl, nvc",
		"wall_time: 125 ms",
		"delta_cycles: 40",
		"simulation_time: 10us",
		"generic: size=4",
		"top: work.demo",
	] {
		assert!(preview.contains(expected), "{preview}");
	}
	let filtered = inspect(&project, &["plan", "--test", "simple", "--simulator", "nvc"]);
	assert!(filtered.contains("simulators: nvc") && !filtered.contains("ghdl"));
	assert!(!filtered.contains("vivado"));
	project.fails(
		&["plan", "--test", "simple", "--simulator", "xsim"],
		"no declared test runs",
	);
	inspect(&project, &["check"]);
}

#[test]
fn an_empty_vivado_pin_is_not_a_release_for_xsim()
{
	let project =
		Project::new("vivado = ''\n[test.one]\nsimulators=['xsim', 'ghdl']\ntop='demo'\nsources=['unit.vhd']");
	project.write("unit.vhd", DEMO);
	project.fails(&["check"], "pin vivado");
	project.fails(&["plan"], "pin vivado");
	project.fails(&["test", "one"], "pin vivado");
	inspect(&project, &["plan", "--test", "one", "--simulator", "ghdl"]);
}

#[test]
fn check_tests_the_full_matrix_but_plan_selects_one_test()
{
	let project = Project::new(
		r#"
vivado = "2025.2"
include = ["config/tests.toml"]
[simulation]
simulators = ["xsim"]
xsim_pass = "ALL_DONE"
[set.sv]
files = ["tb.sv"]
include_dirs = ["headers"]
defines = ["WORD=4"]
"#,
	);
	project.write(
		"config/tests.toml",
		r#"
[test.good]
sources = ["@sv"]
top = "Tb"
parameters = { Active = true }
plusargs = ["SEED=42"]
[test.bad]
sources = ["missing.vhd"]
top = "missing"
"#,
	);
	project.write("tb.sv", "module Tb #(parameter Active = 0) (); endmodule");
	project.write("headers/empty.svh", "");
	let text = inspect(&project, &["plan", "--test", "good"]);
	for expected in [
		"vivado: 2025.2",
		"xsim_pass: \"ALL_DONE\"",
		"parameter: Active=1",
		"plusarg: SEED=42",
		"define: WORD=4",
		"include: headers",
		"work systemverilog tb.sv",
	] {
		assert!(text.contains(expected), "{text}");
	}
	project.fails(&["plan"], "multiple designs");
	project.fails(&["check"], "missing.vhd");
	assert!(!project.0.path().join(".shiran").exists());
}

const SOFTWARE: &str = r#"
vivado = "2025.2"
[ip.tick]
script = "tick.tcl"
[bd.soc]
script = "soc.tcl"
[target.board]
part = "xc7z020clg400-1"
top = "soc_wrapper"
sources = []
ip = ["tick"]
bd = ["soc"]
profiles = ["lab"]
[profile.lab]
constraints = ["lab.xdc"]
[domain.bare]
target = "board"
profile = "lab"
processor = "ps7_cortexa9_0"
os = "standalone"
bsp = { stdin = "ps7_uart_0", stdout = "ps7_uart_0" }
[app.blink]
domain = "bare"
sources = ["main.c", "probe.cpp"]
include_dirs = ["inc"]
c_standard = "c11"
cpp_standard = "c++17"
compiler_args = ["-Og", "-DMSG=two words"]
linker_args = ["-Wl,--gc-sections"]
[boot.service]
app = "blink"
fsbl = true
bitstream = true
"#;

fn software() -> Project
{
	let project = Project::new(SOFTWARE);
	for path in ["tick.tcl", "soc.tcl", "lab.xdc"] {
		project.write(path, "close [open executed w]");
	}
	for path in ["main.c", "probe.cpp", "inc/board.h"] {
		project.write(path, "");
	}
	project
}

#[test]
fn software_preview_follows_only_the_declared_chain_to_the_hardware()
{
	let project = software();
	let domain = inspect(&project, &["plan", "--domain", "bare"]);
	let app = inspect(&project, &["plan", "--app", "blink"]);
	let boot = inspect(&project, &["plan", "--boot", "service"]);
	assert!(!domain.contains("Application:") && !app.contains("Boot:"));
	assert!(app.starts_with(&domain) && boot.starts_with(&app));
	for field in [
		"Target: board",
		"profile: lab",
		"ip: tick (tick.tcl)",
		"bd: soc (soc.tcl) -> soc_wrapper",
		"xdc: lab.xdc",
		"Domain: bare",
		"vitis: 2025.2 (Unified)",
		"processor: ps7_cortexa9_0",
		"bsp.stdout: \"ps7_uart_0\"",
		"Application: blink",
		"c: main.c",
		"c++: probe.cpp",
		"include: inc",
		"-std=c11",
		"-std=c++17",
		r#"compiler_args: ["-Og", "-DMSG=two words"]"#,
		"-Wl,--gc-sections",
		"Boot: service (FSBL, bitstream, application ELF)",
	] {
		assert!(boot.contains(field), "{field}: {boot}");
	}
	inspect(&project, &["check"]);
	project.manifest(&SOFTWARE.replace("2025.2", "2021.1_AR76780"));
	assert!(inspect(&project, &["plan", "--domain", "bare"]).contains("2021.1 (classic XSCT)"));
}

#[test]
fn software_check_rejects_bad_handoffs_bsp_app_and_boot_inputs()
{
	let project = software();
	for (from, to, diagnostic) in [
		("profile = \"lab\"", "profile = \"other\"", "not enabled"),
		("constraints = [\"lab.xdc\"]", "", "implementation requires XDC"),
		(
			"stdout = \"ps7_uart_0\"",
			"stdout = \"ps7_uart_1\"",
			"requires matching",
		),
		("probe.cpp", "unavailable.cpp", "unavailable.cpp"),
		("-Og", "-std=c99", "reserved argument"),
		("fsbl = true", "fsbl = false", "requires fsbl"),
		("ps7_cortexa9_0", "ps7_cortexa9_1", "boot requires"),
		("2025.2", "2019.1", "legacy SDK/HDF"),
	] {
		project.manifest(&SOFTWARE.replace(from, to));
		project.fails(&["check"], diagnostic);
		project.fails(&["plan", "--boot", "service"], diagnostic);
	}
	project.manifest(&SOFTWARE.replace("ps7_cortexa9_0", "ps7_cortexa9_1"));
	inspect(&project, &["plan", "--app", "blink"]);
}

#[test]
fn check_expands_library_sets_but_does_not_import_dependency_tests()
{
	let project = Project::new("[set.core]\nfiles = ['*.vhd']");
	project.fails(&["check"], "*.vhd");
	project.write("demo.vhd", DEMO);
	assert!(inspect(&project, &["check"]).contains("sets=1"));
	project.manifest(
		r#"
[dependencies]
child = { path = "local" }
[test.simple]
sources = ["@child:rtl"]
simulators = ["ghdl"]
top = "helper.demo"
"#,
	);
	project.write(
		"local/shiran.toml",
		r#"
schema = 1
name = "child"
[set.rtl]
files = ["demo.vhd"]
library = "helper"
[test.unrelated]
top = "another"
sources = ["absent.vhd"]
"#,
	);
	project.write("local/demo.vhd", DEMO);
	assert!(inspect(&project, &["plan"]).contains("helper vhdl-2008 @child:demo.vhd"));
	inspect(&project, &["check"]);
}

#[test]
fn plan_never_silently_discards_a_selector()
{
	let project = software();
	for args in [
		["--test", "tb", "--profile", "p"],
		["--test", "tb", "--target", "board"],
		["--app", "blink", "--domain", "bare"],
		["--boot", "service", "--profile", "lab"],
	] {
		project.fails(&["plan", args[0], args[1], args[2], args[3]], "cannot be used with");
	}
	project.fails(&["plan", "--simulator", "nvc"], "--test");
	assert!(!project.0.path().join(".shiran").exists());
}
