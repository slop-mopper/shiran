//! Standalone options for the selected application domain, never the FSBL.

use std::fmt::Write;
use std::fs;
use std::path::Path;

use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;

use super::Adapter;

/// Validate only the selected domain. Pass one pair of literal tokens per
/// line in the private workspace; neither interpreter evaluates manifest text.
pub(super) fn prepare(work: &Path, adapter: Adapter, settings: &toml::Table) -> Result<()>
{
	if settings.is_empty() {
		return Ok(());
	}

	let mut data = String::new();
	for (key, value) in settings {
		match key.as_str() {
			"stdin" | "stdout" | "sleep_timer" => {
				let instance = value.as_str().unwrap_or_default();
				ensure!(
					instance.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
						&& instance.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'),
					"bsp.{key} requires a peripheral instance name"
				);
				ensure!(
					key != "sleep_timer" || instance != "none",
					"omit bsp.sleep_timer for the default timer"
				);
				writeln!(data, "{key} {instance}")?;
			}
			"xil_interrupt" | "ttc_select_cntr" if matches!(adapter, Adapter::Unified) => {
				bail!("bsp.{key} is only supported with classic Vitis");
			}
			"xil_interrupt" => {
				ensure!(value.is_bool(), "bsp.xil_interrupt requires a boolean");
				writeln!(data, "{key} {value}")?;
			}
			"ttc_select_cntr" => {
				ensure!(
					matches!(value.as_integer(), Some(0..=2)),
					"bsp.ttc_select_cntr requires 0, 1 or 2"
				);
				ensure!(
					settings.contains_key("sleep_timer"),
					"bsp.ttc_select_cntr requires a TTC sleep_timer"
				);
				writeln!(data, "{key} {value}")?;
			}
			_ => bail!("unsupported BSP setting 'bsp.{key}'"),
		}
	}

	if matches!(adapter, Adapter::Unified)
		&& let (Some(input), Some(output)) = (settings.get("stdin"), settings.get("stdout"))
	{
		ensure!(
			input == output,
			"Unified Vitis requires matching bsp.stdin and bsp.stdout"
		);
	}
	fs::write(work.join("bsp.txt"), data)?;
	Ok(())
}
