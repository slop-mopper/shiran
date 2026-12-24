// tools.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Per-user defaults, checkout overrides and explicit launcher selection.

use super::*;

const TEST: &str = "[test.one]\nsources=['demo.vhd']\ntop='demo'\nsimulators=['nvc']";

#[test]
fn inspection_does_not_depend_on_local_tool_settings()
{
	let project = Project::new(TEST);
	project.write("demo.vhd", DEMO);
	for (local, error) in [
		("[simulators]\nnvc = 'relative/nvc'", "absolute path"),
		("[simulators]\nmagic = 'yes'", "unknown field"),
		("broken = [", "shiran.local.toml"),
	] {
		project.write("shiran.local.toml", local);
		success(project.command().arg("check").output().unwrap());
		success(project.command().args(["plan", "--test", "one"]).output().unwrap());
		project.fails(&["doctor"], error);
		project.fails(&["tools", "list"], error);
	}
	assert!(!project.0.path().join(".shiran").exists());
}

#[test]
fn global_settings_are_optional_read_only_and_bypassable()
{
	let project = Project::new(TEST);
	project.write("demo.vhd", DEMO);
	let path = project.0.path().join("user/shiran/config.toml");
	let list = ["tools", "list"];
	let settings = success(project.command().args(list).output().unwrap());
	assert!(settings.contains(&*path.to_string_lossy()), "{settings}");
	assert!(!project.0.path().join("user").exists());

	for broken in [
		"bad = [",
		"[simulators]\nghdl = 'relative'",
		"[vivado.'2025.2'.env]\nSHIRAN_VIVADO = 'not allowed'",
		"[design]\ntop = 'not a machine setting'",
	] {
		project.write("user/shiran/config.toml", broken);
		project.fails(&list, "config.toml");
		project.fails(&["doctor"], "config.toml");
		for args in [
			&["check"][..],
			&["sources"],
			&["plan", "--test", "one"],
			&["tools", "discover", "user"],
		] {
			success(project.command().args(args).output().unwrap());
		}
		let output = success(project.command().args(list).arg("--no-global-config").output().unwrap());
		assert!(!output.contains("Global configuration:"));
		assert_eq!(fs::read_to_string(&path).unwrap(), broken);
	}
	project.write("shiran.local.toml", "local_typo = true");
	project.fails(&["--no-global-config", "tools", "list"], "local_typo");
}

#[cfg(unix)]
#[test]
fn only_absolute_config_roots_are_used_and_xdg_replaces_the_home_default()
{
	let project = Project::new("");
	project.write(
		"home/.config/shiran/config.toml",
		"[vivado.'2023.1'.env]\nHOME_ONLY='1'",
	);
	project.write("user/shiran/config.toml", "[vivado.'2025.2'.env]\nXDG_ONLY='1'");
	let mut list = project.command();
	list.env("HOME", project.0.path().join("home")).args(["tools", "list"]);
	let settings = success(list.output().unwrap());
	assert!(settings.contains("env.XDG_ONLY") && !settings.contains("env.HOME_ONLY"));
	for xdg in ["", "user"] {
		let settings = success(list.env("XDG_CONFIG_HOME", xdg).output().unwrap());
		assert!(settings.contains("env.HOME_ONLY") && !settings.contains("env.XDG_ONLY"));
	}
	let settings = success(list.env_remove("XDG_CONFIG_HOME").output().unwrap());
	assert!(settings.contains("env.HOME_ONLY"));
	let settings = success(list.env("HOME", "home").output().unwrap());
	assert!(!settings.contains("Global configuration:"));
}

#[cfg(unix)]
mod launchers
{
	use std::os::unix::fs::PermissionsExt;

	use super::*;

	fn executable(project: &Project, name: &str, body: &str)
	{
		project.write(name, &format!("#!/bin/sh\nset -eu\n{body}\n"));
		fs::set_permissions(project.0.path().join(name), fs::Permissions::from_mode(0o755)).unwrap();
	}

	fn command(project: &Project) -> Command
	{
		let mut command = project.command();
		for key in ["VIVADO", "VITIS", "XSCT", "NVC", "GHDL"] {
			command.env_remove(format!("SHIRAN_{key}"));
		}
		command.env("PATH", project.0.path().join("bin"));
		project.write("tmp/.keep", "");
		command.env("TMPDIR", project.0.path().join("tmp"));
		command
	}

	#[test]
	fn simulator_precedence_and_root_are_independent_of_working_directory()
	{
		let project = Project::new("");
		let root = project.0.path();
		project.write("shiran.local.toml", "broken = true");
		project.write("other/lib/shiran.toml", "schema=1\nname='lib'");
		project.write("other/lib/shiran.local.toml", "also_broken = true");
		project.write("other/demo.vhd", DEMO);
		project.write(
			"other/custom.toml",
			&format!("schema=1\nname='root'\n[dependencies.lib]\npath='lib'\n{TEST}"),
		);
		for name in ["bin/nvc", "global nvc", "local nvc", "ci"] {
			executable(
				&project,
				name,
				&format!("test \"$1\" = --version\necho 'selected {name}'"),
			);
		}
		let mut doctor = command(&project);
		doctor.args(["--manifest", "other/custom.toml", "doctor"]);
		assert!(success(doctor.output().unwrap()).contains("selected bin/nvc"));

		project.write(
			"user/shiran/config.toml",
			&format!("[simulators]\nnvc='{}/global nvc'", root.display()),
		);
		let text = success(doctor.output().unwrap());
		assert!(text.contains("selected global nvc") && text.contains("[global config.toml]"));
		fs::remove_file(root.join("global nvc")).unwrap();
		expect_error(doctor.output().unwrap(), "global config.toml");

		let file = "other/shiran.local.toml";
		project.write(
			file,
			&format!("[simulators]\nnvc='{}/local nvc'\nghdl='/unused'", root.display()),
		);
		assert!(success(doctor.output().unwrap()).contains("selected local nvc"));
		doctor.env("SHIRAN_NVC", root.join("ci"));
		let text = success(doctor.output().unwrap());
		assert!(text.contains("selected ci") && text.contains("[SHIRAN_NVC]"));

		doctor.env("SHIRAN_NVC", root.join("absent"));
		expect_error(doctor.output().unwrap(), "SHIRAN_NVC");
		doctor.env_remove("SHIRAN_NVC");
		fs::remove_file(root.join("local nvc")).unwrap();
		expect_error(doctor.output().unwrap(), "shiran.local.toml");
		assert!(!root.join("other/.shiran").exists());
	}

	#[test]
	fn discovery_and_listing_never_execute_candidates_or_rewrite_settings()
	{
		let project = Project::new("vivado='2023.1'");
		let root = project.0.path();
		let candidates = [
			"installs/Vivado/2023.1/bin/vivado",
			"installs/Vitis/2023.1/bin/xsct",
			"installs/2025.2/Vivado/bin/vivado",
			"installs/2025.2/Vitis/bin/vitis",
			"bin/nvc",
		];
		for name in candidates {
			executable(&project, name, "echo started >\"$MARKER\"");
		}
		let local = format!(
			"[vivado.'2023.1']\npath='{}/installs/Vivado/2023.1'\nenv.TEST_VALUE='not-for-display'",
			root.display()
		);
		project.write("shiran.local.toml", &local);
		let mut list = command(&project);
		list.env("MARKER", root.join("marker")).args(["tools", "list"]);
		let settings = success(list.output().unwrap());
		assert!(settings.contains(candidates[0]) && settings.contains(candidates[1]));
		assert!(!settings.contains("not-for-display"));

		fs::remove_file(root.join("shiran.toml")).unwrap();
		let mut discover = command(&project);
		discover.env("MARKER", root.join("marker")).args(["tools", "discover", "installs"]);
		let paths = success(discover.output().unwrap());
		for name in candidates {
			assert_eq!(paths.matches(name).count(), 1);
		}
		assert_eq!(fs::read_to_string(root.join("shiran.local.toml")).unwrap(), local);
		assert!(!root.join("marker").exists());
	}

	#[test]
	fn release_checks_use_only_the_selected_installation_and_its_child_environment()
	{
		let project = Project::new(
			"vivado='2021.1_AR76780'\n[target.board]\npart='xc7z020clg400-1'\ntop='demo'\nsources=['demo.vhd']",
		);
		let root = project.0.path();
		project.write("demo.vhd", DEMO);
		project.write(
			"shiran.local.toml",
			&format!(
				r#"
[vivado."2021.1"]
path = '/unused'
[vivado."2021.1_AR76780"]
path = '{0}/tools'
env.SETTING = 'literal $value ; []'
env.LD_LIBRARY_PATH = 'local'
"#,
				root.display()
			),
		);
		executable(&project, "bin/vivado", "exit 3");
		executable(
			&project,
			"tools/bin/vivado",
			r#"
test "$*" = -version
test "$SETTING" = 'literal $value ; []'
test "$LD_LIBRARY_PATH" = override
echo "Vivado v${VERSION} (64-bit)"
"#,
		);
		let mut doctor = command(&project);
		doctor.arg("doctor").env("SHIRAN_VIVADO_LD_LIBRARY_PATH", "override");
		expect_error(
			doctor.env("VERSION", "2021.1").output().unwrap(),
			"expected Vivado 2021.1_AR76780",
		);
		assert!(success(doctor.env("VERSION", "2021.1_AR76780").output().unwrap()).contains("tools/bin/vivado"));
		assert!(!root.join(".shiran").exists());
		project.write(
			"shiran.local.toml",
			"[vivado.'2021.1_AR76780']\npath='/unused'\nenv.SHIRAN_VITIS='invalid'",
		);
		expect_error(doctor.output().unwrap(), "reserved");
	}

	#[test]
	fn settings_merge_per_field_and_variable_without_disclosing_values()
	{
		let project =
			Project::new("vivado='2025.2'\n[target.board]\npart='xc7z020clg400-1'\ntop='demo'\nsources=['demo.vhd']");
		let root = project.0.path();
		project.write("demo.vhd", DEMO);
		project.write(
			"user/shiran/config.toml",
			&format!(
				r#"
[vivado."2025.2"]
path = '/replaced'
vitis = '{0}/software'
env.KEEP = 'private global'
env.CHANGE = 'replaced'
env.LD_LIBRARY_PATH = 'global loader'
[vivado."2025.2_patch".env]
WRONG_PIN = 'never'
[simulators]
nvc = '{0}/bin/nvc'
ghdl = '/replaced'
"#,
				root.display()
			),
		);
		project.write(
			"shiran.local.toml",
			&format!(
				r#"
[vivado."2025.2"]
path = '{0}/hardware'
env.CHANGE = 'private checkout'
env.LD_LIBRARY_PATH = 'local loader'
[simulators]
ghdl = '{0}/bin/ghdl'
"#,
				root.display()
			),
		);
		for name in ["software/bin/vitis", "bin/nvc", "bin/ghdl"] {
			executable(&project, name, "exit 1");
		}
		executable(
			&project,
			"hardware/bin/vivado",
			r#"
test "$*" = -version
test "${KEEP-}" = "$EXPECTED"
test "$CHANGE" = 'private checkout'
test "$LD_LIBRARY_PATH" = 'override loader'
test -z "${WRONG_PIN-}"
echo "Vivado v2025.2"
"#,
		);
		for args in [&["tools", "list"][..], &["doctor"]] {
			let text = success(
				command(&project)
					.env("EXPECTED", "private global")
					.env("KEEP", "inherited")
					.env_remove("WRONG_PIN")
					.env("SHIRAN_VIVADO_LD_LIBRARY_PATH", "override loader")
					.args(args)
					.output()
					.unwrap(),
			);
			for expected in [
				"env.KEEP [global config.toml]",
				"env.CHANGE [shiran.local.toml]",
				"LD_LIBRARY_PATH [SHIRAN_VIVADO_LD_LIBRARY_PATH]",
			] {
				assert!(text.contains(expected), "{text}");
			}
			assert!(
				!text.contains("private ") && !text.contains("loader") && !text.contains("/replaced"),
				"{text}"
			);
			if args[0] == "tools" {
				for expected in [
					"hardware/bin/vivado [shiran.local.toml]",
					"software/bin/vitis [global config.toml]",
					"bin/nvc [global config.toml]",
					"bin/ghdl [shiran.local.toml]",
				] {
					assert!(text.contains(expected), "{text}");
				}
			} else {
				assert!(!text.contains("WRONG_PIN"));
			}
		}

		let output = command(&project)
			.env_remove("KEEP")
			.env_remove("WRONG_PIN")
			.env("EXPECTED", "")
			.env("SHIRAN_VIVADO_LD_LIBRARY_PATH", "override loader")
			.args(["--no-global-config", "doctor"])
			.output()
			.unwrap();
		assert!(!success(output).contains("env.KEEP"));
	}

	#[cfg(target_os = "linux")]
	#[test]
	fn library_files_require_absolute_sources_and_unique_single_filenames()
	{
		let project = Project::new("vivado='2025.2'");
		let check = |files: &str, error: &str| {
			project.write(
				"shiran.local.toml",
				&format!("[vivado.'2025.2']\nlibrary_files=[{files}]"),
			);
			project.fails(&["tools", "list"], error);
		};
		for name in [
			"",
			".",
			"..",
			"/lib.so",
			"../lib.so",
			"./lib.so",
			"a/b",
			"a//b",
			"lib.so/",
			"lib.so/.",
			r"a\b",
			r"C:\lib.so",
		] {
			check(
				&format!("{{source='/lib/original', target='{name}'}}"),
				"single filename",
			);
		}
		check(r#"{source='/lib/original', target="lib\u0000.so"}"#, "single filename");
		check("'relative/lib.so'", "absolute path");
		check("{source='relative', target='lib.so'}", "absolute path");
		check("'/lib/a.so', '/other/a.so'", "duplicate library target");
		check(
			"'/lib/a.so', {source='/lib/b.so', target='a.so'}",
			"duplicate library target",
		);
		check("{source='/lib/a.so', target='a', typo=1}", "shiran.local.toml");
	}

	#[cfg(target_os = "linux")]
	fn library_project() -> Project
	{
		let project =
			Project::new("vivado='2025.2'\n[target.board]\npart='xc7z020clg400-1'\ntop='demo'\nsources=['demo.vhd']");
		project.write("demo.vhd", DEMO);
		project
	}

	#[cfg(target_os = "linux")]
	#[test]
	fn library_files_preserve_the_effective_loader_path_and_follow_checkout_precedence()
	{
		let project = library_project();
		let root = project.0.path();
		project.write("lib/plain.so.1", "plain\n");
		project.write("lib/other.so.2", "other\n");
		project.write(
			"user/shiran/config.toml",
			&format!(
				r#"
[vivado."2025.2"]
library_files = [
    '{0}/lib/plain.so.1',
    {{ source = '{0}/lib/other.so.2', target = 'alias.so' }},
]
[vivado."2025.2_patch"]
library_files = ['/wrong/release.so']
"#,
				root.display()
			),
		);
		executable(
			&project,
			"bin/vivado",
			r#"
test "$*" = -version
if test "$MODE" = disabled; then
    test "$LD_LIBRARY_PATH" = "$BASE"
else
    dir=${LD_LIBRARY_PATH%%:*}
    test "$LD_LIBRARY_PATH" = "$dir${BASE:+:$BASE}"
    test -L "$dir/plain.so.1"
    read -r value <"$dir/plain.so.1"
    test "$value" = "$MODE"
    test ! -e "$dir/other.so.2"
    if test "$MODE" = plain; then
        test -L "$dir/alias.so"
        read -r value <"$dir/alias.so"
        test "$value" = other
    else
        test ! -e "$dir/alias.so"
    fi
fi
echo 'Vivado v2025.2'
"#,
		);
		let mut doctor = command(&project);
		doctor
			.arg("doctor")
			.env("MODE", "plain")
			.env_remove("SHIRAN_VIVADO_LD_LIBRARY_PATH")
			.env_remove("LD_LIBRARY_PATH");
		let check = |doctor: &mut Command, base: &str| {
			let text = success(doctor.env("BASE", base).output().unwrap());
			// Only the fixture's .keep should remain in TMPDIR.
			assert_eq!(fs::read_dir(root.join("tmp")).unwrap().count(), 1);
			text
		};
		let text = check(&mut doctor, "");
		assert!(
			text.contains("alias.so") && text.contains("other.so.2 [global config.toml]"),
			"{text}"
		);
		check(doctor.env("LD_LIBRARY_PATH", ""), "");
		check(doctor.env("LD_LIBRARY_PATH", "one:two"), "one:two");
		let local = "[vivado.'2025.2']\nenv.LD_LIBRARY_PATH='checkout'";
		project.write("shiran.local.toml", local);
		check(&mut doctor, "checkout");
		check(doctor.env("SHIRAN_VIVADO_LD_LIBRARY_PATH", "ci"), "ci");

		let source = root.join("lib/other.so.2");
		project.write(
			"shiran.local.toml",
			&format!(
				"{local}\nlibrary_files=[{{source='{}', target='plain.so.1'}}]",
				source.display()
			),
		);
		let text = check(doctor.env("MODE", "other"), "ci");
		assert!(!text.contains("alias.so"));
		project.write("shiran.local.toml", &format!("{local}\nlibrary_files=[]"));
		check(doctor.env("MODE", "disabled"), "ci");
		assert_eq!(fs::read_to_string(source).unwrap(), "other\n");
	}

	#[cfg(target_os = "linux")]
	#[test]
	fn library_files_are_checked_only_before_launch_and_bad_sources_stop_vivado()
	{
		let project = library_project();
		let root = project.0.path();
		project.write("lib/good.so", "ok");
		executable(&project, "bin/vivado", "echo launched >\"$MARKER\"");
		for bad in ["lib/missing.so", "lib"] {
			project.write(
				"shiran.local.toml",
				&format!(
					"[vivado.'2025.2']\nlibrary_files=['{0}/lib/good.so', '{0}/{bad}']",
					root.display()
				),
			);
			let mut list = command(&project);
			let text = success(list.env("TMPDIR", root.join("absent")).args(["tools", "list"]).output().unwrap());
			assert!(text.contains("good.so") && text.contains("bin/vivado"), "{text}");
			let output = command(&project).env("MARKER", root.join("marker")).arg("doctor").output().unwrap();
			expect_error(output, &root.join(bad).to_string_lossy());
			assert!(!root.join("marker").exists());
			assert_eq!(fs::read_dir(root.join("tmp")).unwrap().count(), 1);
		}
	}

	#[cfg(target_os = "linux")]
	#[test]
	fn library_files_reject_loader_separators_and_tokens_in_temporary_paths()
	{
		let project = library_project();
		let root = project.0.path();
		project.write("lib/good.so", "fixture");
		project.write(
			"shiran.local.toml",
			&format!("[vivado.'2025.2']\nlibrary_files=['{}/lib/good.so']", root.display()),
		);
		executable(&project, "bin/vivado", "echo 'Vivado v2025.2'");
		for name in ["split:path", "split;path", "$ORIGIN"] {
			let temp = root.join(name);
			fs::create_dir(&temp).unwrap();
			let output = command(&project).env("TMPDIR", &temp).arg("doctor").output().unwrap();
			expect_error(output, "check TMPDIR");
			assert_eq!(fs::read_dir(&temp).unwrap().count(), 0);
		}
	}

	#[test]
	fn doctor_checks_the_required_vitis_api_without_building()
	{
		let project = Project::new("");
		let root = project.0.path();
		project.write("soc.tcl", "error {not for execution}");
		project.write("led.xdc", "error {not for execution}");
		let fixture = include_str!("../../probes/vivado/bd/shiran.toml").split("[app.check]").next().unwrap();
		for (release, binary, args) in [
			("2023.1", "xsct", "-nodisp version.tcl"),
			("2025.2", "vitis", "-s version.py"),
		] {
			project.write("shiran.toml", &fixture.replace("2023.1", release));
			project.write(
				"shiran.local.toml",
				&format!(
					"[vivado.'{release}']\npath='{0}/hw'\nvitis='{0}/sw'\nenv.RELEASE='{release}'",
					root.display()
				),
			);
			executable(
				&project,
				"hw/bin/vivado",
				"test \"$1\" = -version\necho \"Vivado v$RELEASE\"",
			);
			let software = format!("sw/bin/{binary}");
			executable(
				&project,
				&software,
				&format!("test \"$*\" = '{args}'\necho \"$RELEASE\" >release.txt"),
			);
			let mut doctor = command(&project);
			// Vitis needs safe temporary storage even for a checkout with spaces.
			expect_error(doctor.arg("doctor").output().unwrap(), "TMPDIR or TEMP");
			let scratch = TempDir::new().unwrap();
			doctor.env("TMPDIR", scratch.path());
			assert!(success(doctor.output().unwrap()).contains(&software));
			executable(&project, &software, "echo 2022.1 >release.txt");
			expect_error(doctor.output().unwrap(), "expected Vitis");
			executable(&project, &software, "exit 0");
			expect_error(doctor.output().unwrap(), "release.txt");
		}
		assert!(!root.join(".shiran").exists());
	}
}
