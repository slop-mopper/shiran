// import.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! One-way migration of a saved, trusted Vivado project into schema 1.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use toml::Table;
use toml::Value;

use super::check_destination;
use super::inputs::stage_headers;
use super::inventory::Inventory;
use crate::manifest::Project;
use crate::plan::Language;
use crate::process::interrupt;
use crate::tools::Local;
use crate::vivado;
use crate::vivado::Mode;
use crate::vivado::script;

/// Import just the active hardware pair. No manifest is needed to start.
/// Even a dry run exercises the vendor exports and Shiran's hardware planner.
pub(crate) fn import_xpr(path: &Path, copy: bool, dry_run: bool, output: Option<&Path>, global: bool) -> Result<()>
{
	if let Some(dest) = output {
		check_destination(dest)?;
	}
	let xpr = path.canonicalize().with_context(|| format!("opening {}", path.display()))?;
	ensure!(
		xpr.is_file() && xpr.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("xpr")),
		"expected a saved .xpr file"
	);
	let release = saved_release(&xpr)?;
	let local = Local::load(xpr.parent().context("missing XPR directory")?, global)?;
	let script = format!(
		"set release {}\nset xpr {}\n{}\n{}",
		script::word(&release)?,
		script::path_word(&xpr)?,
		include_str!("../common.tcl"),
		include_str!("import.tcl")
	);

	// Preparing Vivado may already create a temporary library directory.
	interrupt::install().context("installing import interrupt handler")?;
	let executable = local.vivado(&release, false)?;
	let session = tempfile::Builder::new().prefix("shiran-import-").tempdir()?;
	let result = vivado::launch_in(session.path(), &executable, &release, Mode::Import, script, |dir| {
		if let Some(message) = vivado::session_result(dir, "import")? {
			anyhow::bail!("{message}");
		}
		Inventory::read(dir)
	});
	interrupt::check()?;
	let mut data = result.map_err(|error| match save_log(session.path()) {
		Ok(Some(path)) => error.context(format!("import log: {}", path.display())),
		Ok(None) => error,
		Err(reason) => error.context(format!("could not save the import log: {reason}")),
	})?;

	// Stage beside the destination, not inside a random level of nesting:
	// relative references must point to the same inputs after publication.
	let candidate = if dry_run {
		tempfile::tempdir()?
	} else {
		let parent = output.and_then(Path::parent).context("expected --output directory")?;
		tempfile::tempdir_in(if parent.as_os_str().is_empty() {
			Path::new(".")
		} else {
			parent
		})
		.context("creating a candidate beside --output; its parent directory must exist")?
	};
	let root = candidate.path().canonicalize()?;
	let manifest = root.join("shiran.toml");
	let text = generate(&data, &release, session.path(), &root, copy)?;
	session.close().context("removing the temporary Vivado import project")?;
	interrupt::check()?;
	fs::write(&manifest, &text)?;
	if let Err(error) = Project::load(&manifest).and_then(|project| vivado::check(&project)) {
		data.review.push(format!("checking imported target: {error:#}"));
	}
	for item in &data.review {
		eprintln!("REVIEW  {item}");
	}
	println!(
		"{} HDL files, {} XDC, {} standalone IP, {} block designs ({})",
		data.sources.len(),
		data.constraints.len(),
		data.ips.len(),
		data.blocks.len(),
		if copy { "copy sources" } else { "reference sources" }
	);
	interrupt::check()?;
	let incomplete = !data.review.is_empty();
	if dry_run {
		for source in &data.sources {
			println!("  HDL  {}: {}", source.library, source.path.display());
		}
		for path in &data.constraints {
			println!("  XDC  {}", path.display());
		}
		for name in &data.ips {
			println!("  IP   {name}");
		}
		for name in &data.blocks {
			println!("  BD   {name}");
		}
		println!("Dry run: no project published");
	} else {
		let output = output.context("expected --output directory")?;
		// Do not leave an apparently buildable manifest when a setting was lost.
		let name = if incomplete {
			fs::write(root.join("REVIEW.txt"), data.review.join("\n") + "\n")?;
			fs::rename(&manifest, root.join("shiran.toml.incomplete"))?;
			"shiran.toml.incomplete"
		} else {
			"shiran.toml"
		};
		check_destination(output)?;
		interrupt::check()?;
		fs::rename(candidate.path(), output).with_context(|| format!("publishing {}", output.display()))?;
		println!("Candidate: {}", output.join(name).display());
	}
	ensure!(!incomplete, "incomplete import; manual review required");
	Ok(())
}

/// A failed import may contain an entire private copy of the GUI project.
/// Retain only the tool transcript, never the project or its generated files.
fn save_log(session: &Path) -> std::io::Result<Option<PathBuf>>
{
	let source = session.join("vivado.log");
	if !source.try_exists()? {
		return Ok(None);
	}
	let metadata = source.symlink_metadata()?;
	if !metadata.is_file() || metadata.len() == 0 {
		return Ok(None);
	}
	let mut input = fs::File::open(source)?;
	fs::create_dir_all(".shiran")?;
	let mut log = tempfile::Builder::new().prefix("import-").suffix(".log").tempfile_in(".shiran")?;
	std::io::copy(&mut input, &mut log)?;
	let (_, path) = log.keep()?;
	Ok(Some(path))
}

/// The product comment is a launcher hint, not a parser for XPR semantics.
/// The driver verifies version -short before it opens the project.
fn saved_release(path: &Path) -> Result<String>
{
	let mut bytes = Vec::new();
	fs::File::open(path)?.take(4096).read_to_end(&mut bytes)?;
	let header = String::from_utf8_lossy(&bytes);
	let release = header
		.lines()
		.find_map(|line| {
			line.trim_start()
				.strip_prefix("<!-- Product Version: Vivado v")?
				.split_whitespace()
				.next()
		})
		.context("missing Vivado product version in XPR header")?;
	ensure!(
		release.starts_with(|c: char| c.is_ascii_digit())
			&& release.bytes().all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c)),
		"invalid XPR release"
	);
	Ok(release.into())
}

/// Make source paths relative without introducing a new dependency. Paths
/// supplied by the inventory and staging directory have been canonicalised.
fn relative(base: &Path, file: &Path) -> Result<PathBuf>
{
	let common = base
		.ancestors()
		.find(|parent| file.starts_with(parent))
		.context("cannot reference a source on another drive; use --copy-sources")?;
	let mut path = PathBuf::new();
	for _ in base.strip_prefix(common)?.components() {
		path.push("..");
	}
	path.push(file.strip_prefix(common)?);
	Ok(path)
}

fn portable(path: &Path) -> Result<String>
{
	let text = path.to_str().context("expected UTF-8 input path")?;
	ensure!(!text.contains('*'), "cannot import a literal '*' in a source path");
	#[cfg(not(windows))]
	ensure!(
		!text.contains('\\'),
		"cannot import a literal backslash in a source path"
	);
	Ok(text.replace('\\', "/"))
}

/// Keep relative layout for local includes and equal basenames without
/// copying unrelated neighbours or the rest of the vendor project.
struct Layout<'a>
{
	root: &'a Path,
	common: Option<&'a Path>,
}

impl<'a> Layout<'a>
{
	fn new(root: &'a Path, data: &'a Inventory, copy: bool) -> Self
	{
		let mut paths = data
			.sources
			.iter()
			.map(|source| &source.path)
			.chain(&data.constraints)
			.chain(&data.includes);
		let common = if copy {
			paths
				.next()
				.and_then(|first| first.ancestors().skip(1).find(|dir| paths.clone().all(|p| p.starts_with(dir))))
		} else {
			None
		};
		Self { root, common }
	}

	fn place(&self, path: &Path) -> Result<PathBuf>
	{
		if let Some(base) = self.common {
			let dest = self.root.join("inputs").join(path.strip_prefix(base)?);
			if path.is_dir() {
				fs::create_dir_all(&dest)?;
			} else {
				fs::create_dir_all(dest.parent().context("missing input directory")?)?;
				fs::copy(path, &dest)?;
			}
			Ok(dest)
		} else {
			Ok(path.to_owned())
		}
	}

	fn label(&self, path: &Path) -> Result<String>
	{
		portable(&relative(self.root, path)?)
	}
}

fn array(values: impl IntoIterator<Item = String>) -> Value
{
	Value::Array(values.into_iter().map(Value::String).collect())
}

fn generate(data: &Inventory, release: &str, session: &Path, root: &Path, copy: bool) -> Result<String>
{
	let layout = Layout::new(root, data, copy);
	if copy && !(data.sources.is_empty() && data.constraints.is_empty() && data.includes.is_empty()) {
		ensure!(layout.common.is_some(), "cannot copy inputs from unrelated volumes");
	}
	let mut document = Table::new();
	document.insert("schema".into(), 1.into());
	document.insert("name".into(), data.name.clone().into());
	document.insert("vivado".into(), release.into());

	let mut target = Table::new();
	target.insert("part".into(), data.part.clone().into());
	let top = if data.library == "work" {
		data.top.clone()
	} else {
		format!("{}.{}", data.library, data.top)
	};
	target.insert("top".into(), top.into());
	if data.manual {
		target.insert("order".into(), "explicit".into());
	}
	let (sets, sources) = source_sets(data, &layout)?;
	if !sets.is_empty() {
		document.insert("set".into(), sets.into());
	}
	target.insert("sources".into(), array(sources));
	if !data.constraints.is_empty() {
		let paths = data
			.constraints
			.iter()
			.map(|path| layout.label(&layout.place(path)?))
			.collect::<Result<Vec<_>>>()?;
		target.insert("constraints".into(), array(paths));
	}
	for (key, table) in [("parameters", &data.parameters), ("runs", &data.runs)] {
		if !table.is_empty() {
			target.insert(key.into(), table.clone().into());
		}
	}
	for (kind, names) in [("ip", &data.ips), ("bd", &data.blocks)] {
		if names.is_empty() {
			continue;
		}
		let mut exports = Table::new();
		fs::create_dir(root.join(kind))?;
		for name in names {
			let path = format!("{kind}/{name}.tcl");
			vivado::verify_file(session, &path, b"")?;
			fs::copy(session.join(&path), root.join(&path))?;
			exports.insert(
				name.clone(),
				Table::from_iter([("script".into(), Value::String(path))]).into(),
			);
		}
		document.insert(kind.into(), exports.into());
		target.insert(kind.into(), array(names.iter().cloned()));
	}
	let name = data.name.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_");
	document.insert("target".into(), Table::from_iter([(name, Value::Table(target))]).into());
	Ok(toml::to_string_pretty(&document)?)
}

/// Group adjacent files only: merging non-adjacent groups changes manual order.
fn source_sets(data: &Inventory, layout: &Layout<'_>) -> Result<(Table, Vec<String>)>
{
	let mut sets = Table::new();
	let mut sources = Vec::new();
	let mut includes = Vec::new();
	let mut search = Vec::new();
	for dir in &data.includes {
		let dest = layout.place(dir)?;
		includes.push(layout.label(&dest)?);
		search.push((dir.clone(), dest));
	}
	for group in data.sources.chunk_by(|a, b| a.library == b.library && a.language == b.language) {
		let first = &group[0];
		let mut set = Table::new();
		let language = match first.language {
			Language::Vhdl => "vhdl-2008",
			Language::Verilog => "verilog-2001",
			Language::SystemVerilog => "systemverilog",
		};
		set.insert("language".into(), language.into());
		if first.library != "work" {
			set.insert("library".into(), first.library.clone().into());
		}
		if first.language != Language::Vhdl {
			if !includes.is_empty() {
				set.insert("include_dirs".into(), array(includes.iter().cloned()));
			}
			if !data.defines.is_empty() {
				set.insert("defines".into(), array(data.defines.iter().cloned()));
			}
		}
		let mut files = Vec::new();
		for source in group {
			let path = layout.place(&source.path)?;
			if first.language != Language::Vhdl && layout.common.is_some() {
				stage_headers(&source.path, &path, &search)?;
			}
			files.push(layout.label(&path)?);
		}
		set.insert("files".into(), array(files));
		let name = format!("rtl_{}", sets.len() + 1);
		sources.push(format!("@{name}"));
		sets.insert(name, set.into());
	}
	Ok((sets, sources))
}
