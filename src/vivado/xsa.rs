// xsa.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Validate a fixed Vivado hardware hand-off without unpacking the workspace.

use std::fs::File;
use std::io;
use std::io::Read;
use std::io::Write;
use std::path::Path;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use roxmltree::Document;
use roxmltree::Node;
use zip::ZipArchive;

use super::BIT_HEADER;
use crate::manifest::Target;

const BITSTREAM: &str = "design.bit";
const MAX_METADATA: u64 = 64 * 1024 * 1024;
const MAX_BITSTREAM: u64 = 512 * 1024 * 1024;

/// Vivado generates a new bitstream inside the XSA. Publish that very file,
/// not a second build of the same design. Never use a ZIP name as an output path.
pub(super) fn validate_and_extract(dir: &Path, target: &Target, release: &str) -> Result<()>
{
	let mut archive = ZipArchive::new(File::open(dir.join("design.xsa"))?).context("opening XSA archive")?;
	ensure!(!archive.has_duplicate_names(), "duplicate XSA member");

	let platform = metadata(&mut archive, "xsa.xml")?;
	let root = Document::parse(&platform).context("parsing xsa.xml")?;
	let shell = child(root.root_element(), "DSA")?;
	ensure!(shell.attribute("Fixed") == Some("true"), "expected a fixed XSA");
	let bit = bit_reference(child(shell, "Files")?, "FULL_BIT")?;

	let system = metadata(&mut archive, "sysdef.xml")?;
	let definition = Document::parse(&system).context("parsing sysdef.xml")?;
	let project = definition.root_element();
	let top = target.design.top.rsplit_once('.').map_or(target.design.top.as_str(), |(_, unit)| unit);
	ensure!(
		child(project, "TOOL_VERSION")?.attribute("Version") == Some(release),
		"wrong XSA Vivado release"
	);
	ensure!(
		attribute_matches(project, "SYSTEMINFO", "PART", &target.part)?,
		"wrong XSA part"
	);
	ensure!(attribute_matches(project, "HIERARCHY", "Name", top)?, "wrong XSA top");
	ensure!(
		bit_reference(project, "BIT")? == bit,
		"XSA FULL_BIT and BIT references disagree"
	);
	check_diagrams(&mut archive, project, target, release)?;

	let mut output = tempfile::NamedTempFile::new_in(dir)?;
	let size = copy_member(&mut archive, bit, MAX_BITSTREAM, &mut output)?;
	check_bitstream(output.reopen()?, size, top).context("invalid XSA bitstream")?;
	output.persist_noclobber(dir.join(BITSTREAM)).context("publishing design.bit")?;
	Ok(())
}

/// Read to EOF for the ZIP checksum, but bound both declared and actual output.
fn copy_member(archive: &mut ZipArchive<File>, name: &str, limit: u64, out: &mut impl Write) -> Result<u64>
{
	let entry = archive.by_name(name).with_context(|| format!("opening XSA member '{name}'"))?;
	let size = entry.size();
	ensure!(
		entry.is_file() && (1..=limit).contains(&size),
		"invalid XSA member '{name}'"
	);
	let copied = io::copy(&mut entry.take(size + 1), out).with_context(|| format!("reading XSA member '{name}'"))?;
	ensure!(copied == size, "wrong size for XSA member '{name}'");
	Ok(size)
}

fn metadata(archive: &mut ZipArchive<File>, name: &str) -> Result<String>
{
	let mut bytes = Vec::new();
	copy_member(archive, name, MAX_METADATA, &mut bytes)?;
	String::from_utf8(bytes).with_context(|| format!("invalid UTF-8 in {name}"))
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Result<Node<'a, 'input>>
{
	let mut matches = node.children().filter(|n| n.has_tag_name(name));
	let value = matches.next().with_context(|| format!("missing XSA element {name}"))?;
	ensure!(matches.next().is_none(), "duplicate XSA element {name}");
	Ok(value)
}

fn attribute_matches(node: Node, name: &str, key: &str, value: &str) -> Result<bool>
{
	Ok(child(node, name)?.attribute(key).is_some_and(|v| v.eq_ignore_ascii_case(value)))
}

/// Both the platform and the system definition must refer to the same member.
fn bit_reference<'a>(node: Node<'a, '_>, kind: &str) -> Result<&'a str>
{
	let mut files = node.children().filter(|n| n.has_tag_name("File") && n.attribute("Type") == Some(kind));
	let name = files
		.next()
		.and_then(|file| file.attribute("Name"))
		.with_context(|| format!("missing {kind} reference"))?;
	ensure!(files.next().is_none(), "ambiguous {kind} reference");
	Ok(name)
}

/// An archive containing only the bitstream cannot describe the system to Vitis.
/// Check referenced hand-offs, not just filenames ending in .hwh.
fn check_diagrams(archive: &mut ZipArchive<File>, project: Node, target: &Target, release: &str) -> Result<()>
{
	let mut found = false;
	let mut ps7 = false;
	for file in project
		.children()
		.filter(|n| n.has_tag_name("File") && n.attribute("Type") == Some("HW_HANDOFF"))
	{
		let name = file.attribute("Name").context("missing hardware hand-off name")?;
		let text = metadata(archive, name)?;
		let diagram = Document::parse(&text).with_context(|| format!("parsing {name}"))?;
		let root = diagram.root_element();
		ensure!(
			root.has_tag_name("EDKSYSTEM")
				&& root.attribute("VIVADOVERSION") == Some(release)
				&& child(root, "SYSTEMINFO")?
					.attribute("NAME")
					.is_some_and(|design| target.bd.iter().any(|bd| bd == design)),
			"wrong hardware hand-off in {name}"
		);
		found = true;
		ps7 |= root
			.descendants()
			.any(|n| n.has_tag_name("MODULE") && n.attribute("MODTYPE") == Some("processing_system7"));
	}
	ensure!(found, "missing hardware hand-off in sysdef.xml");
	if ps7 {
		for name in ["ps7_init.c", "ps7_init.h", "ps7_init.tcl"] {
			copy_member(archive, name, MAX_METADATA, &mut io::sink())?;
		}
	}
	Ok(())
}

/// Check the length-prefixed Vivado .bit envelope and top, not the FPGA packets.
fn check_bitstream(mut file: File, size: u64, top: &str) -> Result<()>
{
	let mut prefix = [0; BIT_HEADER.len()];
	file.read_exact(&mut prefix)?;
	ensure!(prefix == BIT_HEADER, "wrong magic");
	let mut marker = [0; 2];
	file.read_exact(&mut marker)?;
	ensure!(marker == [0, 1], "wrong field marker");

	// Fields a..d contain the design, device, date and time. Field e gives
	// the byte count of the configuration data that follows.
	for tag in b"abcd" {
		let mut field = [0; 3];
		file.read_exact(&mut field)?;
		let len = u16::from_be_bytes([field[1], field[2]]);
		ensure!(field[0] == *tag && len > 0, "invalid header field");
		let mut value = vec![0; usize::from(len)];
		file.read_exact(&mut value)?;
		if *tag == b'a' {
			let name = value.split(|b| *b == b';' || *b == 0).next().unwrap_or_default();
			ensure!(name.eq_ignore_ascii_case(top.as_bytes()), "wrong bitstream top");
		}
	}
	let mut data = [0; 5];
	file.read_exact(&mut data)?;
	let bytes = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
	ensure!(
		data[0] == b'e' && bytes > 0 && io::Seek::stream_position(&mut file)? + u64::from(bytes) == size,
		"invalid configuration length"
	);
	Ok(())
}
