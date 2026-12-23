// cli.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Black-box CLI tests. Only ignored tests require installed HDL tools.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::process::Output;

use tempfile::TempDir;

const SHIRAN: &str = env!("CARGO_BIN_EXE_shiran");
const DEMO: &str = "entity demo is end; architecture rtl of demo is begin end;";

#[test]
fn licence_spellings_work_without_a_project_or_tools()
{
	let dir = TempDir::new().unwrap();
	let mut command = Command::new(SHIRAN);
	command.current_dir(dir.path()).env_remove("PATH").arg("licences");
	let output = command.output().unwrap();
	assert!(output.status.success());
	let text = String::from_utf8(output.stdout).unwrap();
	let notice = concat!("Shiran ", env!("CARGO_PKG_VERSION"), " — MPL-2.0\n");
	assert!(text.starts_with(notice));
	assert!(text.contains("https://www.mozilla.org/MPL/2.0/"));
	assert!(text.contains("https://static.crates.io/crates/vhdl_syntax/vhdl_syntax-0.2.0.crate"));
	assert!(text.contains("Apache License"));
	assert_eq!(text.contains("Rich Felker"), cfg!(target_env = "musl"));

	for alias in ["licence", "license", "licenses"] {
		let output = Command::new(SHIRAN).current_dir(dir.path()).arg(alias).output().unwrap();
		assert!(output.status.success(), "{alias}");
		assert_eq!(output.stdout, text.as_bytes(), "{alias}");
	}
	assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[path = "plan/tools.rs"]
mod tools;

struct Project(TempDir);

impl Project
{
	fn new(manifest: &str) -> Self
	{
		let dir = tempfile::Builder::new().prefix("hdl project [test] ").tempdir().unwrap();
		let project = Self(dir);
		project.manifest(manifest);
		project
	}

	fn manifest(&self, body: &str)
	{
		self.write("shiran.toml", &format!("schema = 1\nname = 'demo'\n{body}\n"));
	}

	fn write(&self, name: &str, text: &str)
	{
		let path = self.0.path().join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}

	fn command(&self) -> Command
	{
		let mut command = Command::new(SHIRAN);
		command.current_dir(self.0.path());
		// Never load the developer's machine settings in a fake-tool fixture.
		for key in ["XDG_CONFIG_HOME", "APPDATA"] {
			command.env(key, self.0.path().join("user"));
		}
		command.env("SHIRAN_NVC", self.0.path().join("missing-nvc"));
		command.env("SHIRAN_GHDL", self.0.path().join("missing-ghdl"));
		command.env("SHIRAN_VIVADO", self.0.path().join("missing-vivado"));
		command
	}

	fn fails(&self, args: &[&str], expected: &str)
	{
		expect_error(self.command().args(args).output().unwrap(), expected);
	}
}

fn expect_error(output: Output, expected: &str)
{
	let diagnostic = String::from_utf8_lossy(&output.stderr);
	assert!(!output.status.success(), "unexpected success: {output:?}");
	assert!(diagnostic.contains(expected), "expected {expected:?}, got {diagnostic}");
}

fn success(output: Output) -> String
{
	assert!(output.status.success(), "{output:?}");
	String::from_utf8(output.stdout).unwrap()
}

#[test]
fn source_order_crosses_libraries_and_local_project_boundaries()
{
	let project = Project::new(
		r#"
include = ["config/sources.toml", "config/tests.toml"]
[dependencies]
shared = { path = "shared" }
"#,
	);
	project.write(
		"shared/shiran.toml",
		"schema=1\nname='shared'\ninclude=['lib/sets.toml']",
	);
	project.write(
		"shared/lib/sets.toml",
		"[set.types]\nlibrary='Support'\nfiles=['rtl/**/*.vhd']",
	);
	project.write(
		"shared/rtl/types/z.vhd",
		"package sizes is constant width: natural := 4; end;",
	);
	project.write("shared/rtl/root.vhd", "package other is end;");
	project.write(
		"config/sources.toml",
		"[set.check]\nfiles=['a.vhd']\nlibrary='support'\n[set.logic]\nlibrary='engine'\nfiles=['b.vhd']",
	);
	project.write(
		"a.vhd",
		"entity demo is end; library engine; architecture sim of demo is begin u: entity engine.part; end;",
	);
	project.write("b.vhd", "library support; use support.SIZES.all; entity part is end;");
	let args = ["sources", "--manifest", "shiran.toml"];

	for sources in [
		"['@check', '@logic', '@shared:types']",
		"[{project='shared', set='types'}, {set='logic'}, {set='check'}]",
	] {
		project.write(
			"config/tests.toml",
			&format!("[test.demo]\ntop='SUPPORT.demo'\nsources={sources}"),
		);
		let order = success(project.command().args(args).output().unwrap());
		assert_eq!(
			order,
			"1\tsupport\t@shared:rtl/root.vhd\n2\tsupport\t@shared:rtl/types/z.vhd\n3\tengine\tb.vhd\n4\tsupport\ta.vhd\n"
		);
	}
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn explicit_order_is_local_to_one_plan()
{
	let project = Project::new(
		r#"
[set.src]
files=["rtl/*.vhd", "z.vhd"]
[test.normal]
sources=["@src"]
top="demo"
[target.manual]
part="example"
order="explicit"
sources=["@src"]
top="demo"
"#,
	);
	project.write("rtl/b.vhd", "use work.z.all; entity demo is end;");
	project.write("rtl/a.vhd", "use work.z.all; package a is end;");
	project.write("z.vhd", "package z is end;");

	project.fails(&["sources"], "multiple designs");
	let normal = success(project.command().args(["sources", "--test", "normal"]).output().unwrap());
	let manual = success(project.command().args(["sources", "--target", "manual"]).output().unwrap());
	assert_eq!(normal, "1\twork\tz.vhd\n2\twork\trtl/a.vhd\n3\twork\trtl/b.vhd\n");
	assert_eq!(manual, "1\twork\trtl/a.vhd\n2\twork\trtl/b.vhd\n3\twork\tz.vhd\n");
}

#[test]
fn fragments_cannot_override_each_other_or_include_files()
{
	let project = Project::new("include=['one.toml', 'two.toml']");
	project.write("one.toml", "[set.rtl]\nfiles=[]");
	project.write("two.toml", "[set.RTL]\nfiles=[]");
	for message in ["duplicate", "one.toml", "two.toml"] {
		project.fails(&["sources"], message);
	}
	project.write("two.toml", "include=['one.toml']");
	project.fails(&["sources"], "root-only");
	project.manifest("include=['one.toml', './one.toml']");
	project.fails(&["sources"], "repeated fragment");
}

#[test]
fn local_project_cycles_show_the_alias_chain()
{
	let project = Project::new("[dependencies]\nother={path='sibling'}");
	project.write(
		"sibling/shiran.toml",
		"schema=1\nname='two'\n[dependencies]\nback={path='..'}",
	);
	for message in ["cycle", "'other'", "'back'"] {
		project.fails(&["sources"], message);
	}
}

#[test]
fn selection_errors_do_not_fall_back_to_another_plan()
{
	let project = Project::new("");
	project.write("unit.vhd", DEMO);
	for (sources, expected) in [
		("['@missing']", "missing"),
		("['@missing:lib']", "unknown project alias"),
		("['unit.vhd', '*.vhd']", "duplicate source"),
		("['none/**/*.vhd']", "matched no files"),
		("['missing.vhd']", "source file not found"),
		("[]", "no HDL sources"),
	] {
		project.manifest(&format!("[test.demo]\ntop='demo'\nsources={sources}"));
		project.fails(&["sources"], expected);
	}
	project.manifest("[test.demo]\ntop='demo'\nsources=['unit.vhd']\nsimualtors=['nvc']");
	project.fails(&["sources"], "simualtors");
}

#[test]
fn invalid_hdl_diagnoses_the_file_and_dependency()
{
	let project = Project::new("[test.demo]\ntop='demo'\nsources=['*.vhd']");
	project.write("a.vhd", "use work.b.all;\npackage a is end;\nentity demo is end;");
	project.fails(&["sources"], "work.b");
	project.write("b.vhd", "use work.a.all; package b is end;");
	for message in ["cycle", "a.vhd:1", "b.vhd:1", "work.a", "work.b"] {
		project.fails(&["sources"], message);
	}

	project.write("b.vhd", "package B is end; package b is end;");
	project.fails(&["sources"], "duplicate provider");
	project.write("b.vhd", "package b is end; package DEMO is end;");
	project.fails(&["sources"], "duplicate provider");
	project.write("b.vhd", "package b is end;");
	project.write("a.vhd", "use work.a.all; entity demo is end; package a is end;");
	project.fails(&["sources"], "declared before");
	project.write("a.vhd", "entity demo is");
	project.fails(&["sources"], "syntax error");
	project.write("a.vhd", "entity not_demo is end;");
	project.fails(&["sources"], "top 'work.demo'");
}

#[test]
fn dependency_fixture_covers_secondary_units_contexts_and_selected_names()
{
	let order = success(
		Command::new(SHIRAN)
			.args(["sources", "--manifest", "probes/deps/shiran.toml"])
			.output()
			.unwrap(),
	);
	assert_eq!(order.lines().count(), 10);
	let index = |stem: &str| order.find(&format!("/{stem}.vhd")).unwrap();
	for (provider, consumer) in [
		("leaf", "rtl"),
		("rtl", "bench"),
		("bench", "config"),
		("sizes", "selected"),
		("sizes", "shared"),
		("sizes", "body"),
		("shape", "dims"),
		("shared", "dims"),
		("dims", "rtl"),
	] {
		assert!(
			index(provider) < index(consumer),
			"{provider} before {consumer}:\n{order}"
		);
	}
}

#[test]
fn simulation_requires_an_effective_declaration()
{
	let project = Project::new("[test.demo]\ntop='demo'\nsources=['unit.vhd']");
	project.write("unit.vhd", DEMO);
	let args = ["test", "--simulator", "nvc"];
	project.fails(&args, "declare at least one");
	project.manifest("[simulation]\nsimulators=['nvc']\n[test.demo]\ntop='demo'\nsources=['unit.vhd']\nsimulators=[]");
	project.fails(&args, "declare at least one");
	project.manifest("[simulation]\nsimulators=['ghdl']\n[test.demo]\ntop='demo'\nsources=['unit.vhd']");
	project.fails(&args, "no declared test runs");
	project.fails(&["test"], "missing-ghdl");
	project.fails(&["test", "unknown"], "unknown test");
}

#[test]
fn malformed_limits_fail_before_tool_discovery()
{
	let project = Project::new("");
	project.write("unit.vhd", DEMO);
	for setting in ["wall_time='0 ms'", "simulation_time='100'", "delta_cycles=0"] {
		project.manifest(&format!(
			"[test.demo]\ntop='demo'\nsources=['unit.vhd']\nsimulators=['nvc']\n{setting}"
		));
		project.fails(&["test"], setting.split('=').next().unwrap());
		assert!(!project.0.path().join(".shiran").exists());
	}
}

#[path = "plan/inspect.rs"]
mod inspect;

#[path = "plan/verilog.rs"]
mod verilog;

#[cfg(unix)]
mod fake;

#[cfg(unix)]
#[path = "fake/vivado.rs"]
mod vivado;

#[test]
fn hardware_selection_is_independent_of_tests_and_checks_inputs_before_launch()
{
	let target = "[target.demo]\npart='xc7z020clg400-1'\ntop='demo'\nsources=['unit.vhd']";
	let pin = "vivado='2023.1'";
	let project = Project::new(target);
	project.write("unit.vhd", "entity demo is generic (width : positive := 1); end;");
	project.fails(&["synth"], "pin vivado");
	project.fails(&["build", "--target", "absent"], "unknown target");

	project.manifest(&format!(
		"{pin}\n{target}\n{}",
		target.replace("target.demo", "target.other")
	));
	project.fails(&["impl"], "multiple hardware targets");
	project.fails(&["impl", "--target", "demo"], "requires XDC");
	project.fails(&["synth", "--target", "demo", "--profile", "tiny"], "not enabled");

	for (settings, expected) in [
		("profiles=['tiny']", "unknown profile"),
		("ip=['pll']", "unknown IP"),
		("bd=['soc']", "unknown block design"),
		("constraints=['board.xdc']", "opening constraint"),
		("constraints=['script.tcl']", "relative .xdc"),
		("parameters={ WIDTH=2, width=1 }", "duplicate parameter"),
		("parameters={ WIDTH='bad' }", "integer or boolean"),
	] {
		project.manifest(&format!("{pin}\n{target}\n{settings}"));
		if settings.starts_with("profiles") {
			project.fails(&["synth", "--profile", "tiny"], expected);
		} else {
			project.fails(&["synth"], expected);
		}
	}
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn vhdl_hardware_overrides_must_belong_to_the_selected_entity()
{
	let manifest = r#"
vivado = "2023.1"
[set.rtl]
library = "logic"
files = ["board.vhd"]
[target.board]
part = "xc7z020clg400-1"
top = "logic.DEMO"
sources = ["@rtl", "other.vhd"]
parameters = { BITS = 12, enable = true }
profiles = ["small"]
[profile.small]
parameters = { BITZ = 8 }
"#;
	let project = Project::new(manifest);
	project.write("other.vhd", "entity demo is generic (bitz : positive); end;");
	project.write(
		"board.vhd",
		"entity child is generic (bitz : positive); end;
		 entity demo is
		     generic (constant Depth, Bits : positive := 1; Enable : boolean := false);
		     port (clk : in bit);
		 end;
		 architecture rtl of demo is
		     component nested is generic (local_bits : positive); end component;
		 begin end;",
	);

	// The misspelt override used to leave BITS at 12 and still report PASS.
	let error = "unknown generic 'BITZ' on entity 'logic.demo'";
	project.fails(&["synth", "--profile", "small"], error);
	project.fails(&["export", "xpr", "--profile", "small"], error);
	for name in ["clk", "local_bits", "positive"] {
		project.manifest(&manifest.replace("BITS = 12", &format!("{name} = 12")));
		project.fails(&["build"], &format!("unknown generic '{name}'"));
	}

	project.manifest(&manifest.replace("BITS = 12, enable = true", "BITS = 12"));
	project.write("board.vhd", DEMO);
	project.fails(&["synth"], "unknown generic 'BITS'");
	assert!(!project.0.path().join(".shiran").exists());
	project.fails(&["upgrade", "--vivado", "2025.2"], "unknown generic 'BITS'");
}

#[test]
fn standalone_ip_is_a_selected_tcl_export_not_a_second_configuration()
{
	let target = "vivado='2023.1'\n[target.demo]\npart='xc7z020clg400-1'\ntop='demo'\nsources=['unit.vhd']";
	let project = Project::new(target);
	project.write("unit.vhd", DEMO);
	project.write("ip.tcl", "error {must not run while planning}");
	project.fails(&["ip", "edit", "pll"], "not enabled");

	for (definition, message) in [
		("script='ip.xci'", "relative .tcl"),
		("script='absent.tcl'", "opening IP 'pll'"),
		("script='ip.tcl'\nconfig={width=2}", "unknown field"),
		("script='ip.tcl'\n[ip.PLL]\nscript='other.tcl'", "duplicate ip."),
	] {
		project.manifest(&format!("{target}\nip=['pll']\n[ip.pll]\n{definition}"));
		project.fails(&["synth"], message);
	}
	project.manifest(&format!("{target}\nip=['pll','pll']\n[ip.pll]\nscript='ip.tcl'"));
	project.fails(&["synth"], "duplicate IP script");
	project.manifest(&format!(
		"{target}\nip=['pll']\n[ip.pll]\nscript='ip.tcl'\n[ip.other]\nscript='absent.tcl'"
	));
	assert_eq!(
		success(project.command().arg("sources").output().unwrap()),
		"1\twork\tunit.vhd\n"
	);
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn block_designs_select_distinct_root_relative_exports_without_running_them()
{
	let target = "vivado='2023.1'\n[target.board]\npart='xc7z020clg400-1'\ntop='soc_wrapper'\nsources=[]\nbd=['soc']";
	let project = Project::new(target);
	project.write("soc.tcl", "error {must not run while planning}");
	project.write("other.tcl", "# other");
	for (definition, message) in [
		("script='soc.bd'", "relative .tcl"),
		("script='absent.tcl'", "opening block design 'soc'"),
		("script='soc.tcl'\nwrapper='generated.vhd'", "unknown field"),
		("script='soc.tcl'\n[bd.SOC]\nscript='other.tcl'", "duplicate bd."),
	] {
		project.manifest(&format!("{target}\n[bd.soc]\n{definition}"));
		project.fails(&["synth"], message);
	}

	let board = format!("{target}\n[bd.soc]\nscript='soc.tcl'");
	project.manifest(&board.replace("['soc']", "['soc','soc']"));
	project.fails(&["sources"], "duplicate block design script");
	for (ip, path, message) in [
		("tick", "./soc.tcl", "duplicate block design script"),
		("soc", "other.tcl", "duplicate generated module"),
		("SOC_wrapper", "other.tcl", "duplicate generated module"),
	] {
		project.manifest(&format!(
			"{target}\nip=['{ip}']\n[bd.soc]\nscript='soc.tcl'\n[ip.{ip}]\nscript='{path}'"
		));
		project.fails(&["synth"], message);
	}
	project.manifest(&board.replace("soc_wrapper", "wrong_wrapper"));
	project.fails(&["sources"], "no HDL sources");
	project.write("unit.vhd", DEMO);
	project.manifest(&format!(
		"{}\n[set.rtl]\nlibrary='xil_defaultlib'\nfiles=['unit.vhd']",
		board.replace("sources=[]", "sources=['@rtl']")
	));
	project.fails(&["synth"], "work and xil_defaultlib");
	project.manifest(&format!("{board}\n[bd.other]\nscript='absent.tcl'"));
	project.fails(&["bd", "edit", "other"], "not enabled");
	assert_eq!(success(project.command().arg("sources").output().unwrap()), "");
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn only_selected_hardware_wrappers_satisfy_entity_dependencies()
{
	let project = Project::new(
		"[target.board]\npart='xc7z020clg400-1'\ntop='board'\nsources=['board.vhd']\nbd=['soc']\n\
		 [bd.soc]\nscript='soc.tcl'\n[test.bench]\ntop='board'\nsources=['board.vhd']",
	);
	project.write("soc.tcl", "# trusted");
	let hdl = "entity board is end; architecture rtl of board is begin u: entity work.soc_wrapper; end;";
	project.write("board.vhd", hdl);
	let args = ["sources", "--target", "board"];
	assert_eq!(
		success(project.command().args(args).output().unwrap()),
		"1\twork\tboard.vhd\n"
	);
	project.fails(&["sources", "--test", "bench"], "missing Entity work.soc_wrapper");
	project.write("board.vhd", &hdl.replace("soc_wrapper", "other_wrapper"));
	project.fails(&args, "missing Entity work.other_wrapper");
	project.write("board.vhd", &format!("entity soc_wrapper is end; {hdl}"));
	project.fails(&args, "duplicate provider for generated wrapper");
	project.write("board.vhd", &format!("use work.soc_wrapper.all; {hdl}"));
	project.fails(&args, "missing Package work.soc_wrapper");
}

#[test]
fn wrapper_only_fixture_has_no_handwritten_hdl()
{
	let output = Command::new(SHIRAN)
		.args(["--manifest", "probes/vivado/bd/shiran.toml", "sources"])
		.env("SHIRAN_VIVADO", "missing")
		.output()
		.unwrap();
	assert!(success(output).is_empty());
}

#[test]
fn hardware_fixture_uses_inferred_order_without_a_tool()
{
	let output = Command::new(SHIRAN)
		.args(["--manifest", "probes/vivado/shiran.toml", "sources"])
		.env("SHIRAN_VIVADO", "missing")
		.output()
		.unwrap();
	assert_eq!(
		success(output),
		"1\tlogic_lib\twidths.vhd\n2\tlogic_lib\tdivider.vhd\n3\twork\tblinky.vhd\n"
	);
}

#[test]
#[ignore = "requires both NVC and GHDL"]
fn both_simulators_distinguish_limits_and_assertions_from_completion()
{
	let project = Project::new("");
	for source in ["stepper_tb.vhd", "stepper.vhd", "step_pkg.vhd"] {
		let text = fs::read_to_string(Path::new("probes/sim").join(source)).unwrap();
		project.write(source, &text);
	}

	// Run every scenario in one invocation so a failing test cannot mask
	// later results. Scenario 5 finishes without a custom success marker.
	let mut manifest = String::from(
		"[simulation]\nsimulators=['nvc','ghdl']\nsimulation_time='100 ns'\n\
		[set.rtl]\nlibrary='logic_lib'\nfiles=['stepper.vhd','step_pkg.vhd']\n",
	);
	for scenario in 1..=5 {
		manifest.push_str(&format!(
			"[test.case{scenario}]\ntop='stepper_tb'\nsources=['stepper_tb.vhd','@rtl']\ngenerics={{scenario={scenario}}}\n"
		));
	}
	project.manifest(&manifest);

	let output = Command::new(SHIRAN).current_dir(project.0.path()).arg("test").output().unwrap();
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	for tool in ["nvc", "ghdl"] {
		// A failed simulation must not invalidate a successful analysis.
		for case in 2..=5 {
			assert!(
				stdout.contains(&format!("REUSE case{case} [{tool}]: 3 analysed files")),
				"{stdout}"
			);
		}

		for case in [1, 2, 4] {
			assert!(
				stderr.contains(&format!("FAIL  case{case} [{tool}]: simulate failed")),
				"{stderr}"
			);
		}
		assert!(
			stderr.contains(&format!("FAIL  case3 [{tool}]: incomplete")),
			"{stderr}"
		);
		assert!(stdout.contains(&format!("PASS  case5 [{tool}]")), "{stdout}");
	}
	expect_error(output, "2 passed, 8 failed");
}

#[test]
#[ignore = "requires cache-compatible NVC and GHDL installations"]
fn persistent_analysis_reelaborates_and_cannot_resurrect_a_removed_architecture()
{
	let manifest = "[test.demo]\ntop='demo'\nsimulators=['nvc','ghdl']\n\
		sources=['entity.vhd','arch.vhd']\ngenerics={ value=1 }";
	let project = Project::new(manifest);
	project.write("entity.vhd", "entity demo is generic (value : natural); end;");
	project.write(
		"arch.vhd",
		r#"architecture sim of demo is begin
			process begin
				report "VALUE=" & natural'image(value);
				std.env.finish;
				wait;
			end process;
		end;"#,
	);

	let mut command = Command::new(SHIRAN);
	command.current_dir(project.0.path()).arg("test");
	let first = command.output().unwrap();
	assert_eq!(String::from_utf8_lossy(&first.stderr).matches("VALUE=1").count(), 2);
	assert_eq!(success(first).matches("CACHE miss").count(), 2);

	project.manifest(&manifest.replace("value=1", "value=2"));
	let second = command.output().unwrap();
	assert_eq!(String::from_utf8_lossy(&second.stderr).matches("VALUE=2").count(), 2);
	assert_eq!(success(second).matches("CACHE hit").count(), 2);

	// Leave the architecture on disk but drop it from the plan.
	project.manifest(&manifest.replace(",'arch.vhd'", ""));
	let removed = command.output().unwrap();
	assert_eq!(
		String::from_utf8_lossy(&removed.stdout).matches("CACHE miss").count(),
		2
	);
	expect_error(removed, "0 passed, 2 failed");
	expect_error(command.arg("--no-cache").output().unwrap(), "0 passed, 2 failed");
}

#[test]
#[ignore = "requires both NVC and GHDL"]
fn both_simulators_run_the_example_manifests()
{
	for (name, marker) in [("sim", "STEPPER_COMPLETE"), ("deps", "RESULT_OK")] {
		let manifest = Path::new("probes").join(name).join("shiran.toml");
		let output = Command::new(SHIRAN)
			.args(["test", "--waves", "--manifest"])
			.arg(manifest)
			.output()
			.unwrap();
		assert!(String::from_utf8_lossy(&output.stderr).contains(marker), "{output:?}");
		let summary = success(output);
		assert!(summary.contains("2 passed, 0 failed"));
		let traces: Vec<_> = summary.lines().filter_map(|line| line.strip_prefix("Waveform: ")).collect();
		assert_eq!(traces.len(), 2);
		for trace in traces {
			assert!(fs::read_to_string(trace).unwrap().contains("$enddefinitions"));
		}
	}
}
