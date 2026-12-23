// upgrade.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Check the protocol for two releases and a third, independent session.

use super::*;

const PROJECT: &str = r#"
vivado = "2021.1_AR76780"
[ip.Tick]
script = 'original/ip $[one].tcl'
[bd.soc]
script = 'original/diagram.tcl'
[ip.unused]
script = 'missing.tcl'
[target.board]
part = "xc7z020clg400-1"
top = "demo"
sources = ["unit.vhd"]
ip = ["Tick"]
bd = ["soc"]
profiles = ["small"]
[profile.small]
parameters = { SIZE = 8 }
"#;

const ARGS: &[&str] = &["upgrade", "--vivado", "2025.2", "--profile", "small"];

const TOOL: &str = r#"#!/bin/sh
set -eu
test "$*" = '-mode batch -notrace -nojournal -nolog -source build.tcl'
phase=${PWD##*/}
launcher=${0##*/}
echo "$phase $launcher" >>"$HISTORY"
echo "$phase" >stage.txt
case "$phase" in
    original)
        test "$launcher" = 'old tool'
        echo 2021.1_AR76780 >version.txt
        grep -Fq 'set release "2021.1_AR76780"' build.tcl
        grep -Fq 'file copy $directory' build.tcl
        native=$(sed -n 's/^set native "\(.*\)"$/\1/p' build.tcl)
        test -d "$native"
        printf '%s\n' "$native" >../scratch
        mkdir -p "$native/custom/ip" "$native/custom/bd"
        echo original >"$native/custom/ip/Tick.xci"
        echo original >"$native/custom/bd/soc.bd"
        echo custom/ip/Tick.xci >Tick.xci.path
        echo custom/bd/soc.bd >soc.bd.path
        case "$FAULT" in
            old) echo 2021.1 >version.txt ;;
            escape) echo ../other/Tick.xci >Tick.xci.path ;;
            missing) rm "$native/custom/bd/soc.bd" ;;
            critical_old) echo 'CRITICAL WARNING: reconstruction' ;;
        esac
        echo reconstruct >completed.txt ;;
    migration)
        test "$launcher" = 'new tool'
        echo 2025.2 >version.txt
        native=$(cat ../scratch)
        test -f "$native/custom/bd/soc.bd"
        grep -Fq "$native/custom/ip/Tick.xci" build.tcl
        grep -Fq 'upgrade_ip $locked' build.tcl
        grep -Fq 'write_bd_tcl -include_layout' build.tcl
        grep -Fq 'write_ip_tcl $ip' build.tcl
        mkdir -p candidates/ip candidates/bd
        echo new-IP >candidates/ip/Tick.tcl
        echo new-BD >candidates/bd/soc.tcl
        echo locked >before.rpt
        echo unlocked >after.rpt
        case "$FAULT" in
            new) echo 2023.1 >version.txt ;;
            empty) : >candidates/bd/soc.tcl ;;
            link) ln -sf ../bd/soc.tcl candidates/ip/Tick.tcl ;;
            report) rm after.rpt ;;
            lock) exit 1 ;;
            partial) exit 0 ;;
            error) echo 'ERROR: upgrade failed' ;;
            warning) echo 'CRITICAL WARNING: check configuration' ;;
            silent) echo critical >critical.txt ;;
        esac
        echo migrate >completed.txt ;;
    synth)
        test "$launcher" = 'new tool'
        echo 2025.2 >version.txt
        grep -Fq 'set release "2025.2"' build.tcl
        grep -qx 'set goal synth' build.tcl
        if test -f ../scratch; then
            test ! -e "$(cat ../scratch)"
            grep -Fq '/migration/candidates/ip/Tick.tcl' build.tcl
            grep -Fq '/migration/candidates/bd/soc.tcl' build.tcl
            test -s ../migration/candidates/ip/Tick.tcl
            test ! -e ../review
        fi
        case "$FAULT" in
            wrong_synth) echo 2023.1 >version.txt ;;
            rejected) echo 'CRITICAL WARNING: rejected constraint' ;;
            no_dcp) echo synth >completed.txt; exit 0 ;;
        esac
        printf 'PK\003\004synthesis' >synth.dcp
        echo ok >synth-utilisation.rpt
        echo synth >completed.txt ;;
    *) exit 2 ;;
esac
"#;

fn setup(manifest: &str) -> (Project, Command)
{
	let project = Project::new(manifest);
	project.write("unit.vhd", DEMO);
	project.write("original/ip $[one].tcl", "# pinned IP");
	project.write("original/diagram.tcl", "# pinned BD");
	let mut command = project.command();
	for (tool, variable) in [("old tool", "SHIRAN_VIVADO"), ("new tool", "SHIRAN_VIVADO_UPGRADE")] {
		project.write(tool, TOOL);
		let path = project.0.path().join(tool);
		fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
		command.env(variable, path);
	}
	command.env("HISTORY", project.0.path().join("history")).env("FAULT", "");
	(project, command)
}

fn output_dir(project: &Project) -> PathBuf
{
	let mut outputs = fs::read_dir(project.0.path().join(".shiran")).unwrap();
	let dir = outputs.next().unwrap().unwrap().path();
	assert!(outputs.next().is_none());
	assert!(dir.file_name().unwrap().to_str().unwrap().starts_with("upgrade-"));
	dir
}

#[test]
fn local_upgrade_uses_independent_installations_and_environments()
{
	let (project, mut command) = setup(PROJECT);
	let root = project.0.path();
	for (directory, tool) in [("classic", "old tool"), ("unified", "new tool")] {
		let name = format!("{directory}/bin/vivado");
		let wrapper = format!(
			"#!/bin/sh\nset -eu\ntest \"$LOCAL_RELEASE\" = '{directory}'\nexec \"$(dirname \"$0\")/../../{tool}\" \"$@\"\n"
		);
		project.write(&name, &wrapper);
		fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o755)).unwrap();
	}
	project.write(
		"shiran.local.toml",
		&format!(
			r#"
[vivado."2021.1_AR76780"]
path = '{0}/classic'
env.LOCAL_RELEASE = 'classic'
[vivado."2025.2"]
path = '{0}/unified'
env.LOCAL_RELEASE = 'unified'
"#,
			root.display()
		),
	);
	command.env_remove("SHIRAN_VIVADO").env_remove("SHIRAN_VIVADO_UPGRADE");
	assert!(success(command.args(ARGS).output().unwrap()).contains("PASS  board"));
}

#[test]
fn upgrade_reconstructs_copies_and_synthesises_candidates_before_review()
{
	let (project, mut command) = setup(PROJECT);
	let root = project.0.path();
	let manifest = fs::read(root.join("shiran.toml")).unwrap();
	let stdout = success(command.args(ARGS).output().unwrap());
	assert!(stdout.contains("PASS  board"));
	assert!(stdout.contains("REVIEW"));
	assert_eq!(
		fs::read_to_string(root.join("history")).unwrap(),
		"original old tool\nmigration new tool\nsynth new tool\n"
	);
	let dir = output_dir(&project);
	let old = fs::read_to_string(dir.join("original/build.tcl")).unwrap();
	assert!(old.contains(r"original/ip \$\[one\].tcl"));
	assert!(!old.contains("upgrade_ip"));
	for phase in ["migration", "synth"] {
		let script = fs::read_to_string(dir.join(phase).join("build.tcl")).unwrap();
		assert!(!script.contains("/original/"));
		assert!(!script.contains("missing.tcl"));
		if phase == "synth" {
			assert!(script.contains("size=8"));
			assert!(!script.contains("upgrade_ip"));
		}
	}
	assert_eq!(fs::read_to_string(dir.join("review/ip/Tick.tcl")).unwrap(), "new-IP\n");
	assert_eq!(fs::read_to_string(dir.join("review/bd/soc.tcl")).unwrap(), "new-BD\n");
	assert_eq!(fs::read(root.join("shiran.toml")).unwrap(), manifest);
	assert_eq!(
		fs::read_to_string(root.join("original/ip $[one].tcl")).unwrap(),
		"# pinned IP"
	);
	assert_eq!(
		fs::read_to_string(root.join("original/diagram.tcl")).unwrap(),
		"# pinned BD"
	);
}

#[test]
fn upgrade_requires_newer_series_and_unambiguous_selection_before_launch()
{
	let (project, mut command) = setup(PROJECT);
	for (release, reason) in [
		("2021.1", "newer Vivado"),
		("2021.1_AR88888", "newer Vivado"),
		("2020.2", "newer Vivado"),
		("next", "invalid Vivado release"),
		("2025.2;exit", "invalid Vivado release"),
	] {
		project.fails(&["upgrade", "--vivado", release], reason);
	}
	project.fails(&["upgrade", "--vivado", "2023.1", "--profile", "other"], "not enabled");
	project.manifest(&format!(
		"{PROJECT}\n[target.other]\ntop='demo'\npart='xc7'\nsources=[]"
	));
	command.args(ARGS);
	expect_error(command.output().unwrap(), "multiple hardware targets");
	assert!(!project.0.path().join("history").exists());
	success(command.args(["--target", "board"]).output().unwrap());
}

#[test]
fn upgrade_never_publishes_partial_or_unverified_results()
{
	for (fault, reason, sessions) in [
		("old", "expected 2021.1_AR76780", 1),
		("escape", "invalid native path", 1),
		("missing", "missing custom/bd/soc.bd", 1),
		("critical_old", "CRITICAL WARNING", 1),
		("new", "expected 2025.2", 2),
		("lock", "stage 'migration'", 2),
		("empty", "empty or invalid", 2),
		("link", "empty or invalid", 2),
		("report", "missing after.rpt", 2),
		("partial", "missing build completion", 2),
		("error", "ERROR: upgrade failed", 2),
		("warning", "migration needs intervention", 3),
		("silent", "migration needs intervention", 3),
		("wrong_synth", "expected 2025.2", 3),
		("rejected", "CRITICAL WARNING", 3),
		("no_dcp", "missing synth.dcp", 3),
	] {
		let (project, mut command) = setup(PROJECT);
		let output = command.args(ARGS).env("FAULT", fault).output().unwrap();
		let stdout = String::from_utf8_lossy(&output.stdout);
		assert!(!stdout.contains("PASS") && !stdout.contains("REVIEW"), "{fault}");
		expect_error(output, reason);
		let history = fs::read_to_string(project.0.path().join("history")).unwrap();
		assert_eq!(history.lines().count(), sessions, "{fault}");
		let dir = output_dir(&project);
		assert!(!dir.join("review").exists(), "{fault}");
		let scratch = fs::read_to_string(dir.join("scratch")).unwrap();
		assert!(!PathBuf::from(scratch.trim()).exists(), "{fault}");
	}
}

#[test]
fn rtl_only_upgrade_checks_new_synthesis_without_the_old_launcher()
{
	let (project, mut command) = setup(&PROJECT.replace("ip = [\"Tick\"]", "").replace("bd = [\"soc\"]", ""));
	command.env("SHIRAN_VIVADO", project.0.path().join("absent"));
	let stdout = success(command.args(ARGS).output().unwrap());
	assert!(!stdout.contains("REVIEW"));
	assert_eq!(
		fs::read_to_string(project.0.path().join("history")).unwrap(),
		"synth new tool\n"
	);
	assert!(!output_dir(&project).join("review").exists());
}
