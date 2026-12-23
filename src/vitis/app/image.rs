// image.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Check the linked ELF32 image against the BSP's PS7 DDR range.

use std::fs;
use std::io::Read;
use std::io::Seek;
use std::io::SeekFrom;
use std::path::Path;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;

use super::Adapter;

/// Inclusive address range advertised by the selected BSP.
pub(super) struct Memory
{
	base: u32,
	high: u32,
}

impl Memory
{
	/// Accept known PS7 macros with literal addresses only. Never guess the
	/// amount of fitted RAM from the part or fall back to the fixture sizes.
	pub(super) fn read(header: &Path, adapter: Adapter) -> Result<Self>
	{
		let text = fs::read_to_string(header).with_context(|| format!("reading {}", header.display()))?;
		let (base, high) = match adapter {
			Adapter::Classic => ("XPAR_PS7_DDR_0_S_AXI_BASEADDR", "XPAR_PS7_DDR_0_S_AXI_HIGHADDR"),
			Adapter::Unified => ("XPAR_PS7_DDR_0_BASEADDRESS", "XPAR_PS7_DDR_0_HIGHADDRESS"),
		};
		let base = address(&text, base)?;
		let high = address(&text, high)?;
		ensure!(
			base >= 0x0010_0000 && base.is_multiple_of(32) && base < high && high < 0x4000_0000,
			"unsupported PS7 DDR range {base:#x}..={high:#x}"
		);
		Ok(Self { base, high })
	}

	/// Require an ARM hard-float executable whose entry vector is backed by
	/// executable bytes, not just reserved memory. This is not a boot test.
	pub(super) fn verify(&self, path: &Path) -> Result<()>
	{
		let (mut file, header) = elf(path, 2)?;
		ensure!(
			word(&header, 24) == self.base && word(&header, 36) & 0x600 == 0x400,
			"expected a hard-float ELF with entry at DDR base {:#x}",
			self.base
		);
		let offset = word(&header, 28);
		let count = u16::from_le_bytes([header[44], header[45]]);
		ensure!(
			offset >= 52 && header[42..44] == [32, 0] && (1..=128).contains(&count),
			"invalid ELF programme header table"
		);
		let length = file.metadata()?.len();
		file.seek(SeekFrom::Start(offset.into()))?;
		let mut vectors = false;
		for _ in 0..count {
			let mut segment = [0; 32];
			file.read_exact(&mut segment)?;
			if word(&segment, 0) != 1 {
				continue; // Only PT_LOAD contributes to the memory image.
			}
			let address = word(&segment, 8);
			let bytes = word(&segment, 16);
			let size = word(&segment, 20);
			ensure!(
				address == word(&segment, 12)
					&& address >= self.base
					&& address <= self.high
					&& size <= self.high - address + 1
					&& bytes <= size
					&& u64::from(word(&segment, 4)) + u64::from(bytes) <= length,
				"truncated or out-of-range ELF load segment"
			);
			vectors |= address == self.base && bytes >= 32 && word(&segment, 24) & 1 != 0;
		}
		ensure!(vectors, "missing executable vector table at DDR base");
		Ok(())
	}
}

fn address(header: &str, name: &str) -> Result<u32>
{
	let mut found = None;
	for line in header.lines() {
		let mut fields = line.split_whitespace();
		if fields.next() != Some("#define") || fields.next() != Some(name) {
			continue;
		}
		ensure!(found.is_none(), "ambiguous DDR definition {name}");
		let literal = fields.next().unwrap_or_default().trim_end_matches(['U', 'u']);
		ensure!(
			fields.next().is_none() && literal.starts_with("0x"),
			"unsupported DDR definition {name}"
		);
		found = Some(u32::from_str_radix(&literal[2..], 16).with_context(|| format!("invalid {name}"))?);
	}
	found.with_context(|| format!("expected PS7 DDR definition {name} in xparameters.h"))
}

/// Reject a launcher that reports success without emitting an ARM relocatable.
pub(super) fn check_object(path: &Path) -> Result<()>
{
	elf(path, 1)?;
	Ok(())
}

fn elf(path: &Path, kind: u8) -> Result<(fs::File, [u8; 52])>
{
	let metadata = path.symlink_metadata().with_context(|| format!("missing {}", path.display()))?;
	ensure!(
		metadata.is_file() && metadata.len() > 52,
		"invalid ELF file {}",
		path.display()
	);
	let mut file = fs::File::open(path)?;
	let mut header = [0; 52];
	file.read_exact(&mut header)?;
	ensure!(
		header.starts_with(b"\x7fELF\x01\x01\x01")
			&& header[16..20] == [kind, 0, 40, 0]
			&& word(&header, 20) == 1
			&& header[40..42] == [52, 0],
		"invalid ARM ELF header: {}",
		path.display()
	);
	Ok((file, header))
}

/// Fields are at fixed offsets within the complete ELF32 or segment header.
fn word(bytes: &[u8], offset: usize) -> u32
{
	u32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}
