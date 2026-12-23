// handoff.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! A small XSA with the same cross-references as the PS7 fixture.

use std::fs;
use std::io::Write;
use std::process::Command;

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::BOARD;
use super::Project;
use super::TARGET;
use super::expect_error;
use super::launcher;
use super::output_dir;
use super::success;

const PLATFORM: &str = r#"<Root><DSA Fixed="true"><Files>
<File Type="FULL_BIT" Name="design.bit"/>
</Files></DSA></Root>"#;

const SYSTEM: &str = r#"<Project>
<TOOL_VERSION Version="2023.1"/>
<SYSTEMINFO PART="xc7z020clg400-1"/>
<HIERARCHY Name="demo"/>
<File Type="HW_HANDOFF" Name="soc.hwh"/>
<File Type="BIT" Name="design.bit"/>
</Project>"#;

const DIAGRAM: &str = r#"<EDKSYSTEM VIVADOVERSION="2023.1">
<SYSTEMINFO NAME="soc"/>
<MODULE MODTYPE="processing_system7"/>
</EDKSYSTEM>"#;

fn bitstream() -> Vec<u8>
{
	let mut bit = b"\x00\x09\x0f\xf0\x0f\xf0\x0f\xf0\x0f\xf0\x00\x00\x01".to_vec();
	for (tag, value) in b"abcd".iter().zip(["demo;Version=2023.1", "7z020clg400", "2026/01/01", "12:00:00"]) {
		bit.push(*tag);
		bit.extend_from_slice(&u16::try_from(value.len() + 1).unwrap().to_be_bytes());
		bit.extend_from_slice(value.as_bytes());
		bit.push(0);
	}
	bit.extend_from_slice(b"e\x00\x00\x00\x04\xaa\x99\x55\x66");
	bit
}

/// Replace or omit a single member without relying on a system ZIP utility.
fn fixture(project: &Project, name: &str, replacement: &[u8])
{
	fixture_for(project, "2023.1", name, replacement);
}

pub(super) fn fixture_for(project: &Project, release: &str, name: &str, replacement: &[u8])
{
	pack(project, release, name, replacement, "design.bit", "soc.hwh");
}

fn pack(project: &Project, release: &str, name: &str, replacement: &[u8], payload: &str, description: &str)
{
	let platform = PLATFORM.replace("design.bit", payload);
	let system = SYSTEM
		.replace("2023.1", release)
		.replace("design.bit", payload)
		.replace("soc.hwh", description);
	let diagram = DIAGRAM.replace("2023.1", release);
	let mut zip = ZipWriter::new(fs::File::create(project.0.path().join("fixture.xsa")).unwrap());
	let bit = bitstream();
	let members = [
		("xsa.xml", platform.as_bytes()),
		("sysdef.xml", system.as_bytes()),
		(description, diagram.as_bytes()),
		("ps7_init.h", b"header"),
		("ps7_init.c", b"source"),
		("ps7_init.tcl", b"script"),
		(payload, bit.as_slice()),
	];
	for (entry, data) in members.into_iter().filter(|(entry, _)| *entry != name).chain([(name, replacement)]) {
		if !data.is_empty() {
			zip.start_file(entry, SimpleFileOptions::default()).unwrap();
			zip.write_all(data).unwrap();
		}
	}
	zip.finish().unwrap();
}

pub(super) fn board(project: &Project) -> Command
{
	let command = launcher(project);
	let board = BOARD.replace("[target.board]", "[target.board]\nbd=['soc']");
	project.write("config/board.toml", &format!("{board}\n[bd.soc]\nscript='soc.tcl'"));
	project.write("soc.tcl", "# trusted export");
	command
}

fn export(project: &Project) -> Command
{
	let mut command = board(project);
	command.args(["export", "hw", "--target", "board", "--profile", "small"]);
	command
}

#[test]
fn export_uses_a_fresh_routed_checkpoint_and_one_bitstream()
{
	let project = Project::new(TARGET);
	launcher(&project);
	project.fails(&["export", "hw"], "requires a block design");
	let mut command = export(&project);
	fixture(&project, "", &[]);
	let text = success(command.output().unwrap());
	let dir = output_dir(&text);
	assert!(text.contains("Hardware:") && text.contains("Bitstream:") && text.contains("PASS "));
	let script = fs::read_to_string(dir.join("build.tcl")).unwrap();
	assert!(script.contains("extra.xdc") && script.contains("size=8"));
	let open = script.find("open_checkpoint [file join $output routed.dcp]").unwrap();
	assert!(script.contains("set xsa_scratch "));
	assert!(script.find("write_checkpoint routed.dcp").unwrap() < open);
	assert!(open < script.find("write_hw_platform -fixed -include_bit design.xsa").unwrap());
	assert_eq!(fs::read(dir.join("design.bit")).unwrap(), bitstream());

	command.env("FAKE_BUILD", "timing");
	expect_error(command.output().unwrap(), "negative timing slack");
	let output = command.arg("--allow-failed-timing-closure").output().unwrap();
	assert!(String::from_utf8_lossy(&output.stderr).contains("failed timing closure"));
	let text = success(output);
	assert!(!text.contains("PASS "));
	assert_ne!(dir, output_dir(&text));

	for (mode, message) in [
		("no-xsa", "missing design.xsa"),
		("bad-zip", "opening XSA archive"),
		("old-bit", "publishing design.bit"),
		("nonfinite", "invalid timing slack"),
		("critical", "CRITICAL WARNING"),
		("wrong", "wrong build completion"),
	] {
		expect_error(command.env("FAKE_BUILD", mode).output().unwrap(), message);
	}
	assert_eq!(fs::read(dir.join("design.bit")).unwrap(), bitstream());
}

#[test]
fn archive_references_select_the_payload_not_member_names()
{
	let project = Project::new(TARGET);
	let mut command = export(&project);
	pack(
		&project,
		"2023.1",
		"design.bit",
		b"not selected",
		"hw/board.bit",
		"hw/system.hwh",
	);
	let dir = output_dir(&success(command.output().unwrap()));
	assert_eq!(fs::read(dir.join("design.bit")).unwrap(), bitstream());
	assert!(!dir.join("hw").exists());
}

#[test]
fn broken_or_unrelated_hand_offs_never_publish_a_bitstream()
{
	let project = Project::new(TARGET);
	let mut command = export(&project);
	let mut reject = |entry: &str, data: &[u8], message: &str| {
		fixture(&project, entry, data);
		let output = command.output().unwrap();
		let text = String::from_utf8_lossy(&output.stdout);
		assert!(!text.contains("PASS ") && !text.contains("Hardware:"));
		assert!(!output_dir(&text).join("design.bit").exists());
		expect_error(output, message);
	};

	reject("xsa.xml", b"<bad", "parsing xsa.xml");
	reject("xsa.xml", PLATFORM.replace("true", "false").as_bytes(), "fixed XSA");
	reject(
		"xsa.xml",
		PLATFORM.replace("design.bit", "stale.bit").as_bytes(),
		"FULL_BIT",
	);
	for (old, new, message) in [
		("2023.1", "2025.2", "wrong XSA Vivado release"),
		("xc7z020", "xc7z010", "wrong XSA part"),
		("demo", "another", "wrong XSA top"),
		("HW_HANDOFF", "OTHER", "missing hardware hand-off"),
		("soc.hwh", "wrong.hwh", "opening XSA member 'wrong.hwh'"),
		("design.bit", "old.bit", "BIT reference"),
	] {
		reject("sysdef.xml", SYSTEM.replace(old, new).as_bytes(), message);
	}
	reject("ps7_init.c", b"", "ps7_init.c");
	reject("soc.hwh", b"", "soc.hwh");
	reject(
		"soc.hwh",
		DIAGRAM.replace("soc", "other").as_bytes(),
		"wrong hardware hand-off",
	);
	reject("design.bit", b"", "opening XSA member 'design.bit'");
	reject("design.bit", b"not an FPGA bitstream", "invalid XSA bitstream");
	let mut bit = bitstream();
	bit.pop();
	reject("design.bit", &bit, "invalid configuration length");
	bit[16] = b'x';
	reject("design.bit", &bit, "wrong bitstream top");
}
