// inventory.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Decode Vivado's active project inventory. File paths are individual
//! fields, not shell words, Tcl expressions or whitespace-separated lists.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;
use toml::Table;
use toml::Value;

use crate::plan;
use crate::plan::Language;

pub(super) struct Source
{
	pub path: PathBuf,
	pub library: String,
	pub language: Language,
}

/// Inputs and settings for just one synthesis/implementation pair.
#[derive(Default)]
pub(super) struct Inventory
{
	pub name: String,
	pub part: String,
	pub library: String,
	pub top: String,
	pub manual: bool,
	pub sources: Vec<Source>,
	pub includes: Vec<PathBuf>,
	pub defines: Vec<String>,
	pub constraints: Vec<PathBuf>,
	pub ips: Vec<String>,
	pub blocks: Vec<String>,
	pub parameters: Table,
	pub runs: Table,
	pub review: Vec<String>,
}

/// Shiran maps work back to Vivado's default library during synthesis.
fn library(name: &str) -> String
{
	if name == "xil_defaultlib" {
		"work".into()
	} else {
		name.into()
	}
}

fn input(path: &str, directory: bool) -> Result<PathBuf>
{
	let path = Path::new(path);
	ensure!(
		path.is_absolute() && if directory { path.is_dir() } else { path.is_file() },
		"missing or invalid XPR input: {}",
		path.display()
	);
	Ok(path.canonicalize()?)
}

impl Inventory
{
	/// Read the completed session's records and account for generated wrappers.
	pub fn read(dir: &Path) -> Result<Self>
	{
		let mut data = Self::default();
		let mut pair = None;
		let mut extra = Vec::new();
		let mut directives = Table::new();
		let mut legacy_vhdl = Vec::new();
		let text = fs::read_to_string(dir.join("inventory.tsv")).context("missing Vivado inventory")?;
		for (index, line) in text.lines().enumerate() {
			let fields: Vec<_> = line.split('\t').collect();
			match *fields.as_slice() {
				["runs", synth, implementation]
					if pair.is_none() && !synth.is_empty() && !implementation.is_empty() =>
				{
					pair = Some((synth, implementation));
				}
				["extra", name] => extra.push(name),
				["project", name, part, lib, top] if data.name.is_empty() && !name.is_empty() => {
					data.name = name.into();
					data.part = part.into();
					data.library = library(lib);
					data.top = top.into();
				}
				["manual"] => data.manual = true,
				["hdl", kind, lib, file] => {
					let path = input(file, false)?;
					let language = match kind {
						"VHDL" | "VHDL 2008" => Language::Vhdl,
						"Verilog" => Language::Verilog,
						"SystemVerilog" => Language::SystemVerilog,
						_ => bail!("unknown XPR language: {kind}"),
					};
					if kind == "VHDL" {
						legacy_vhdl.push(path.clone());
					}
					data.sources.push(Source { path, language, library: library(lib) });
				}
				["include", path] => data.includes.push(input(path, true)?),
				["define", value] => data.defines.push(value.into()),
				["xdc", path] => data.constraints.push(input(path, false)?),
				["ip" | "bd", name] => {
					plan::identifier(name)?;
					let modules = if fields[0] == "ip" {
						&mut data.ips
					} else {
						&mut data.blocks
					};
					ensure!(
						!modules.iter().any(|item| item == name),
						"duplicate {} '{name}'",
						fields[0]
					);
					modules.push(name.into());
				}
				["parameter", value] => data.parameter(value)?,
				["strategy", kind @ ("synthesis" | "implementation"), value] => {
					data.runs.insert(format!("{kind}_strategy"), value.into());
				}
				["directive", step, value] => {
					directives.insert(step.into(), value.into());
				}
				["note", message] => println!("NOTE  {message}"),
				["review", message] => data.review.push(message.into()),
				_ => bail!("invalid XPR inventory record at line {}", index + 1),
			}
		}
		let (synth, implementation) = pair.context("missing active run pair")?;
		ensure!(
			!data.name.is_empty() && !data.top.is_empty() && !data.part.is_empty() && !data.library.is_empty(),
			"incomplete XPR project details"
		);
		println!("Project: {} ({}, {}.{})", data.name, data.part, data.library, data.top);
		println!("Active runs: {synth} -> {implementation}");
		if !extra.is_empty() {
			eprintln!(
				"WARNING: importing multiple run pairs is unsupported; using only {synth} -> {implementation}; ignoring: {}",
				extra.join(", ")
			);
		}
		if !directives.is_empty() {
			data.runs.insert("directives".into(), directives.into());
		}
		data.wrappers(dir)?;
		if data.sources.iter().any(|source| legacy_vhdl.contains(&source.path)) {
			eprintln!("WARNING: Shiran reads all VHDL as VHDL-2008, including files marked VHDL in the XPR");
		}
		Ok(data)
	}

	fn parameter(&mut self, setting: &str) -> Result<()>
	{
		let (name, text) = setting.split_once('=').context("invalid Vivado generic assignment")?;
		let value = match text.to_ascii_lowercase().as_str() {
			"true" => Value::Boolean(true),
			"false" => Value::Boolean(false),
			_ => match text.parse::<i64>() {
				Ok(value) => Value::Integer(value),
				Err(_) => {
					self.review.push(format!("unsupported top parameter: {setting}"));
					return Ok(());
				}
			},
		};
		ensure!(
			self.parameters.insert(name.into(), value).is_none(),
			"duplicate parameter '{name}'"
		);
		Ok(())
	}

	/// Never infer that a wrapper is disposable just from its filename or location.
	/// An edited wrapper stays in the candidate and requires manual reconciliation.
	fn wrappers(&mut self, dir: &Path) -> Result<()>
	{
		let mut retained = Vec::new();
		for source in self.sources.drain(..) {
			let stem = source.path.file_stem().and_then(|name| name.to_str()).unwrap_or_default();
			let block = self.blocks.iter().find(|name| stem.eq_ignore_ascii_case(&format!("{name}_wrapper")));
			if let Some(name) = block {
				let generated = dir.join(format!("bd/{name}_wrapper.vhd"));
				if source.language == Language::Vhdl
					&& source.library == self.library
					&& same_wrapper(&source.path, &generated)?
				{
					println!("Regenerate: {name}_wrapper");
					continue;
				}
				self.review.push(format!(
					"preserved non-matching block design wrapper: {}",
					source.path.display()
				));
			}
			retained.push(source);
		}
		self.sources = retained;
		Ok(())
	}
}

fn same_wrapper(original: &Path, generated: &Path) -> Result<bool>
{
	// Vivado writes tool, date and host comments before the first HDL token.
	fn body(text: &str) -> impl Iterator<Item = &str>
	{
		text.lines().skip_while(|line| line.starts_with("--") || line.trim().is_empty())
	}
	let original = fs::read_to_string(original)?;
	let generated = fs::read_to_string(generated)?;
	ensure!(body(&generated).next().is_some(), "empty generated wrapper");
	Ok(body(&original).eq(body(&generated)))
}
