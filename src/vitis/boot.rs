// boot.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Assemble a plain Zynq-7000 boot image. No board or flash operations.

use std::fs;
use std::io::Read;
use std::io::Seek;
use std::io::SeekFrom;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;

use super::Adapter;
use crate::process;

// Use fixed names: the BIF is vendor syntax, not a quoting mechanism for
// arbitrary paths. `image:` is a reserved token in some Bootgen releases.
const BIF: &str = "the_ROM_image: {
  [bootloader] fsbl.elf
  design.bit
  application.elf
}
";

/// A release-checked launcher, resolved before starting hardware synthesis.
pub(super) struct Bootgen
{
	path: PathBuf,
}

impl Bootgen
{
	/// Look beside XSCT or Vitis unless the user selected another absolute
	/// path. `-version` is not portable; `-help` prints the release banner.
	pub(super) fn resolve(launcher: &Path, series: &str, work: &Path) -> Result<Self>
	{
		let (path, _) = super::companion(launcher, series, work, "bootgen", "SHIRAN_BOOTGEN", "Bootgen")?;
		Ok(Self { path })
	}

	/// Bootgen must not see previous outputs. Stage under the same build
	/// directory so the final rename publishes only a complete, checked file.
	pub(super) fn assemble(&self, dir: &Path, adapter: Adapter, elf: &Path) -> Result<()>
	{
		let scratch = tempfile::tempdir_in(dir)?;
		let work = scratch.path();
		let fsbl = dir.join("board/sw").join(adapter.fsbl());
		let bit = dir.join("design.bit");
		for (source, alias) in [
			(fsbl.as_path(), "fsbl.elf"),
			(bit.as_path(), "design.bit"),
			(elf, "application.elf"),
		] {
			fs::copy(source, work.join(alias)).with_context(|| format!("staging {}", source.display()))?;
		}
		fs::write(dir.join("boot.bif"), BIF)?;
		fs::write(work.join("boot.bif"), BIF)?;

		let mut command = Command::new(&self.path);
		command.current_dir(work).args(["-arch", "zynq", "-image", "boot.bif", "-o", "BOOT.BIN"]);
		process::execute(command, dir, "bootgen", Duration::from_secs(300))?;

		let pending = work.join("BOOT.BIN");
		check_image(&pending).context("checking BOOT.BIN")?;
		let output = dir.join("BOOT.BIN");
		fs::rename(pending, &output)?;
		println!("Boot image: {}", output.display());
		Ok(())
	}
}

/// Catch wrong files and truncation. Classic `bootgen -read` can succeed
/// with only the headers present. Leave partition layout and contents to Bootgen.
fn check_image(path: &Path) -> Result<()>
{
	let meta = path.symlink_metadata().context("missing BOOT.BIN")?;
	let size = meta.len();
	ensure!(meta.is_file() && size >= 0xa0, "invalid BOOT.BIN");
	let mut file = fs::File::open(path)?;
	let mut word = |offset| -> Result<u64> {
		let mut bytes = [0; 4];
		file.seek(SeekFrom::Start(offset))?;
		file.read_exact(&mut bytes).context("truncated boot header")?;
		Ok(u32::from_le_bytes(bytes).into())
	};
	ensure!(
		word(0x20)? == 0xaa99_5566 && word(0x24)? == 0x584c_4e58,
		"invalid Zynq boot header"
	);

	// Zynq-7000: the boot header locates both tables in bytes. Each
	// 64-byte partition header gives the payload length and offset in words.
	let images = word(0x98)?;
	let partitions = word(0x9c)?;
	let count = word(images + 4)?;
	ensure!(count > 0 && partitions + count * 64 <= size, "invalid partition table");
	for index in 0..count {
		let header = partitions + index * 64;
		let length = word(header + 8)?;
		let start = word(header + 20)?;
		ensure!(
			length > 0 && (start + length) * 4 <= size,
			"invalid partition range at index {index}"
		);
	}
	Ok(())
}
