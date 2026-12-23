// tools.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Machine settings belong to the selected checkout, not to a source dependency.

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
		for name in ["bin/nvc", "local nvc", "ci"] {
			executable(
				&project,
				name,
				&format!("test \"$1\" = --version\necho 'selected {name}'"),
			);
		}
		let mut doctor = command(&project);
		doctor.args(["--manifest", "other/custom.toml", "doctor"]);
		assert!(success(doctor.output().unwrap()).contains("selected bin/nvc"));

		let file = "other/shiran.local.toml";
		project.write(
			file,
			&format!("[simulators]\nnvc='{}/local nvc'\nghdl='/unused'", root.display()),
		);
		assert!(success(doctor.output().unwrap()).contains("selected local nvc"));
		doctor.env("SHIRAN_NVC", root.join("ci"));
		assert!(success(doctor.output().unwrap()).contains("selected ci"));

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
