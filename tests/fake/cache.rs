// cache.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Check persistent cache behaviour by counting actual simulator stages.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use super::DEMO;
use super::Project;
use super::REPEATED;
use super::SETTINGS;
use super::expect_error;
use super::success;

impl Project
{
	/// Supply a script's dependencies and a discoverable library to both tools.
	pub(super) fn with_cache(&self) -> Command
	{
		let mut command = self.with_tools();
		self.write("helper", "1");
		self.write("lib/ieee", "1");
		for tool in ["NVC", "GHDL"] {
			command.env(format!("SHIRAN_{tool}_CACHE_INPUTS"), self.0.path().join("helper"));
		}
		command.env("STAGES", self.0.path().join("stages"));
		command
	}

	fn calls(&self, stage: &str) -> usize
	{
		fs::read_to_string(self.0.path().join("stages"))
			.unwrap()
			.lines()
			.filter(|line| *line == stage)
			.count()
	}

	fn entries(&self) -> Vec<PathBuf>
	{
		fs::read_dir(self.0.path().join(".shiran/cache/v1"))
			.unwrap()
			.map(|entry| entry.unwrap().path())
			.filter(|path| path.file_name().unwrap().len() == 64)
			.collect()
	}
}

#[test]
fn hits_skip_only_analysis_and_coexist_with_run_local_sharing()
{
	let manifest = format!("{SETTINGS}{REPEATED}");
	let project = Project::new(&manifest);
	let mut command = project.with_cache();
	command.arg("test").env("MODE", "waves");
	let cold = success(command.output().unwrap());
	assert_eq!(cold.matches("CACHE miss").count(), 2);
	assert_eq!(project.entries().len(), 2);

	project.manifest(&manifest.replace("WIDTH=4", "WIDTH=20").replace("200 ns", "300 ns"));
	let warm = success(command.arg("--waves").output().unwrap());
	assert_eq!(warm.matches("CACHE hit").count(), 2);
	assert_eq!(warm.matches("REUSE ").count(), 2);
	assert_eq!(warm.matches("Waveform: ").count(), 4);
	assert_eq!(project.calls("analyse"), 2);
	assert_eq!(project.calls("elaborate"), 8);
	assert_eq!(project.calls("simulate"), 8);

	let bypass = success(command.arg("--no-cache").output().unwrap());
	assert!(!bypass.contains("CACHE"));
	assert_eq!(project.calls("analyse"), 4);
}

#[test]
fn content_and_tool_changes_invalidate_even_with_an_unchanged_first_version_line()
{
	let project = Project::new(SETTINGS);
	let mut command = project.with_cache();
	command.args(["test", "--simulator", "nvc"]);
	let miss = |command: &mut Command| assert!(success(command.output().unwrap()).contains("CACHE miss"));
	miss(&mut command);

	// An edit that preserves the file size and mtime must still miss.
	let path = project.0.path().join("unit.vhd");
	let modified = path.metadata().unwrap().modified().unwrap();
	project.write("unit.vhd", &DEMO.replace("rtl", "alt"));
	fs::File::options().write(true).open(path).unwrap().set_modified(modified).unwrap();
	miss(&mut command);
	project.write("unit.vhd", DEMO);
	assert!(success(command.output().unwrap()).contains("CACHE hit"));

	for file in ["backend", "lib/ieee", "helper"] {
		project.write(file, "2");
		miss(&mut command);
	}
	let script = fs::read_to_string(project.0.path().join("nvc")).unwrap();
	project.write("nvc", &format!("{script}\n# changed\n"));
	miss(&mut command);
	miss(command.env("FAKE_OPTIONS", "changed"));
	project.manifest(&format!("{SETTINGS}\nwall_time='1 s'"));
	miss(&mut command);
	assert_eq!(project.calls("analyse"), 8);
}

#[test]
fn a_changed_or_shorter_plan_never_inherits_leftover_units()
{
	let project = Project::new("");
	let mut command = project.with_cache();
	command.arg("test");
	project.write("extra.vhd", "package p is end;");
	for (library, files) in [
		("work", "'extra.vhd','unit.vhd'"),
		("work", "'unit.vhd','extra.vhd'"),
		("work", "'unit.vhd'"),
		("bench", "'unit.vhd'"),
	] {
		project.manifest(&format!(
			"[set.rtl]\nlibrary='{library}'\nfiles=[{files}]\n[test.demo]\nsources=['@rtl']\n\
			top='{library}.demo'\norder='explicit'\nsimulators=['ghdl']"
		));
		assert!(success(command.output().unwrap()).contains("CACHE miss"));
		assert!(success(command.output().unwrap()).contains("CACHE hit"));
	}
	assert_eq!(project.calls("analyse"), 6);
}

#[test]
fn failed_analysis_is_not_published_and_failed_simulation_is_not_a_result_cache()
{
	let project = Project::new(SETTINGS);
	let mut command = project.with_cache();
	command.args(["test", "--simulator", "nvc"]).env("MODE", "retry");
	expect_error(command.output().unwrap(), "analyse-0 failed");
	assert!(project.entries().is_empty());
	assert!(success(command.output().unwrap()).contains("CACHE miss"));

	command.env("MODE", "fail");
	for _ in 0..2 {
		expect_error(command.output().unwrap(), "simulate failed");
	}
	assert_eq!(project.calls("analyse"), 3);
	assert_eq!(project.calls("simulate"), 3);
}

#[test]
fn corrupt_or_linked_images_are_rebuilt_in_an_empty_directory()
{
	let project = Project::new(SETTINGS);
	let mut command = project.with_cache();
	command.args(["test", "--simulator", "ghdl"]);
	success(command.output().unwrap());
	let image = project.entries().pop().unwrap().join("image");

	fs::write(image.join("image"), "specialised").unwrap();
	fs::write(image.join("leftover"), "old unit").unwrap();
	assert!(success(command.output().unwrap()).contains("CACHE miss"));
	assert!(!image.join("leftover").exists());

	let outside = project.0.path().join("helper");
	symlink(&outside, image.join("link")).unwrap();
	assert!(success(command.output().unwrap()).contains("CACHE miss"));
	assert_eq!(fs::read_to_string(outside).unwrap(), "1");
	fs::remove_file(image.join("analyse-0.log")).unwrap();
	assert!(success(command.output().unwrap()).contains("CACHE miss"));
	assert!(success(command.output().unwrap()).contains("CACHE hit"));
	assert_eq!(project.calls("analyse"), 4);
}

#[test]
fn concurrent_writers_leave_one_restorable_entry()
{
	let project = Project::new(SETTINGS);
	let mut command = project.with_cache();
	command
		.args(["test", "--simulator", "ghdl"])
		.stdout(Stdio::piped())
		.stderr(Stdio::piped());
	let first = command.spawn().unwrap();
	let second = command.spawn().unwrap();
	success(first.wait_with_output().unwrap());
	success(second.wait_with_output().unwrap());
	assert_eq!(project.entries().len(), 1);
	assert!(success(command.output().unwrap()).contains("CACHE hit"));
	assert_eq!(project.calls("simulate"), 3);
}

#[test]
fn unknown_inputs_disable_only_persistence()
{
	let project = Project::new(SETTINGS);
	let mut command = project.with_cache();
	command.args(["test", "--simulator", "nvc"]).env_remove("SHIRAN_NVC_CACHE_INPUTS");
	for _ in 0..2 {
		let output = command.output().unwrap();
		assert!(String::from_utf8_lossy(&output.stderr).contains("CACHE disabled"));
		success(output);
	}
	assert_eq!(project.calls("analyse"), 2);
	assert!(!project.0.path().join(".shiran/cache").exists());
}
