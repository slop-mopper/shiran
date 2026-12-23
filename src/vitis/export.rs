// export.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Verify the exported platform independently of the Vitis workspace.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use roxmltree::Document;
use roxmltree::Node;

use super::Adapter;

const SDX: &str = "http://www.xilinx.com/sdx";

/// Copy the whole export, not just its descriptor. Publish only after checking
/// the staged copy, including its hardware provenance and selected domain.
pub(super) fn publish(work: &Path, dir: &Path, adapter: Adapter, domain: &str, processor: &str) -> Result<PathBuf>
{
	let source = work.join("ws/board/export/board");
	let staging = tempfile::tempdir_in(dir)?;
	let board = staging.path().join("board");
	copy_tree(&source, &board).context("copying Vitis export")?;

	let platform = metadata(&board.join("board.xpfm"))?;
	let document = Document::parse(&platform).context("parsing board.xpfm")?;
	let root = document.root_element();
	ensure!(root.has_tag_name((SDX, "platform")), "invalid XPFM");
	check(root, "name", "board")?;
	let hardware = child(child(root, "hardwarePlatforms")?, "hardwarePlatform")?;
	check(hardware, "path", "hw")?;
	check(hardware, "name", "design.xsa")?;
	let software = child(child(root, "softwarePlatforms")?, "softwarePlatform")?;
	check(software, "path", "sw")?;
	check(software, "name", "board.spfm")?;
	ensure!(
		digest(&board.join("hw/design.xsa"))? == digest(&dir.join("design.xsa"))?,
		"Vitis exported a different XSA"
	);
	verify_software(&board.join("sw"), adapter, domain, processor)?;

	let destination = dir.join("board");
	fs::rename(board, &destination)?;
	Ok(destination.join("board.xpfm"))
}

/// Paths relative to the export's `sw` directory. Use the same layout for
/// platform validation and compilation, never paths supplied by the XML.
pub(super) struct Bsp
{
	pub include: String,
	pub library: String,
}

impl Adapter
{
	/// Path relative to the verified platform's `sw` directory.
	pub(super) fn fsbl(self) -> &'static str
	{
		match self {
			Self::Classic => "board/boot/fsbl.elf",
			Self::Unified => "boot/fsbl.elf",
		}
	}

	/// Locate a standalone domain in the built platform, not the IDE workspace.
	pub(super) fn bsp(self, domain: &str) -> Bsp
	{
		match self {
			Self::Classic => Bsp {
				include: format!("board/{domain}/bspinclude/include"),
				library: format!("board/{domain}/bsplib/lib"),
			},
			Self::Unified => Bsp {
				include: format!("{domain}/include"),
				library: format!("{domain}/lib"),
			},
		}
	}
}

/// Use only known paths, never arbitrary filenames from the vendor XML.
fn verify_software(sw: &Path, adapter: Adapter, domain: &str, processor: &str) -> Result<()>
{
	let software = metadata(&sw.join("board.spfm"))?;
	let document = Document::parse(&software).context("parsing board.spfm")?;
	let root = document.root_element();
	ensure!(root.has_tag_name((SDX, "platform")), "invalid SPFM");
	check(root, "name", "board")?;
	let config = child(child(root, "systemConfigurations")?, "configuration")?;
	check(config, "defaultProcessorGroup", domain)?;
	let group = child(config, "processorGroup")?;
	check(group, "name", domain)?;
	check(group, "cpuInstance", processor)?;
	let os = child(group, "os")?;
	check(os, "name", "standalone")?;

	let Bsp { include, library } = adapter.bsp(domain);
	match adapter {
		Adapter::Classic => {
			let settings = format!("board/{domain}/system.mss");
			check(os, "bspIncludePaths", &include)?;
			check(os, "bspLibraryPaths", &library)?;
			check(os, "bspConfig", &settings)?;
			require_file(&sw.join(settings))?;
		}
		Adapter::Unified => {
			check(os, "bspConfig", domain)?;
			require_file(&sw.join(domain).join("bsp.yaml"))?;
			// Unified splits standalone routines such as Xil_DCacheDisable
			// out of libxil. A driver archive alone is not a complete BSP.
			verify_archive(&sw.join(&library).join("libxilstandalone.a"))?;
		}
	}

	require_file(&sw.join(include).join("xparameters.h"))?;
	verify_archive(&sw.join(library).join("libxil.a"))?;
	let elf = header(&sw.join(adapter.fsbl()))?;
	// ELF32, little endian, executable, EM_ARM. This does not validate code.
	ensure!(
		elf.starts_with(b"\x7fELF\x01\x01\x01") && elf[16..20] == [2, 0, 40, 0],
		"expected a 32-bit ARM FSBL"
	);
	Ok(())
}

fn child<'a>(node: Node<'a, 'a>, name: &str) -> Result<Node<'a, 'a>>
{
	let mut matches = node.children().filter(|item| item.has_tag_name((SDX, name)));
	let item = matches.next().with_context(|| format!("missing platform {name}"))?;
	ensure!(matches.next().is_none(), "ambiguous platform {name}");
	Ok(item)
}

fn check(node: Node<'_, '_>, name: &str, expected: &str) -> Result<()>
{
	ensure!(
		node.attribute((SDX, name)) == Some(expected),
		"expected platform {name}='{expected}'"
	);
	Ok(())
}

fn digest(path: &Path) -> Result<blake3::Hash>
{
	let file = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
	Ok(blake3::Hasher::new().update_reader(file)?.finalize())
}

fn verify_archive(path: &Path) -> Result<()>
{
	ensure!(
		header(path)?.starts_with(b"!<arch>\n"),
		"invalid BSP library {}",
		path.display()
	);
	Ok(())
}

fn header(path: &Path) -> Result<[u8; 52]>
{
	let mut bytes = [0; 52];
	fs::File::open(path)
		.and_then(|mut file| file.read_exact(&mut bytes))
		.with_context(|| format!("reading {}", path.display()))?;
	Ok(bytes)
}

fn require_file(path: &Path) -> Result<u64>
{
	let info = path.metadata().with_context(|| format!("missing {}", path.display()))?;
	ensure!(info.is_file() && info.len() > 0, "invalid {}", path.display());
	Ok(info.len())
}

fn metadata(path: &Path) -> Result<String>
{
	ensure!(require_file(path)? <= 16 * 1024 * 1024, "invalid {}", path.display());
	Ok(fs::read_to_string(path)?)
}

fn copy_tree(source: &Path, destination: &Path) -> Result<()>
{
	ensure!(source.symlink_metadata()?.is_dir(), "expected platform directory");
	fs::create_dir(destination)?;
	for entry in fs::read_dir(source)? {
		let entry = entry?;
		let path = destination.join(entry.file_name());
		let kind = entry.file_type()?;
		if kind.is_dir() {
			copy_tree(&entry.path(), &path)?;
		} else {
			ensure!(kind.is_file(), "unexpected link or special file in platform export");
			fs::copy(entry.path(), path)?;
		}
	}
	Ok(())
}
