// script.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Convert a validated HDL plan into data for the embedded Tcl driver.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;

use super::Editor;
use super::Goal;
use crate::manifest::Exports;
use crate::manifest::Project;
use crate::manifest::Selection;
use crate::manifest::Target;
use crate::plan;
use crate::plan::Language;
use crate::plan::Plan;
use crate::plan::Top;

/// Produce one double-quoted Tcl word at script top level. The driver uses
/// list operations on these values, never `eval` or script substitution.
pub(super) fn word(value: &str) -> Result<String>
{
	let mut text = String::from("\"");
	for ch in value.chars() {
		ensure!(!ch.is_control(), "control character in Vivado input");
		if matches!(ch, '\\' | '"' | '$' | '[' | ']') {
			text.push('\\');
		}
		text.push(ch);
	}
	text.push('"');
	Ok(text)
}

/// Windows canonical paths can have an extended prefix that Tcl cannot use.
pub(super) fn path_word(path: &Path) -> Result<String>
{
	let value = path.to_str().context("Vivado needs UTF-8 paths")?;
	#[cfg(windows)]
	{
		let value = match value.strip_prefix(r"\\?\UNC\") {
			Some(share) => format!("//{share}"),
			None => value.strip_prefix(r"\\?\").unwrap_or(value).to_owned(),
		};
		word(&value.replace('\\', "/"))
	}
	#[cfg(not(windows))]
	word(value)
}

/// Vivado uses xil_defaultlib where the manifest refers to the default work library.
fn library(name: &str) -> &str
{
	if name == "work" { "xil_defaultlib" } else { name }
}

/// Only VHDL names fold case. In explicit mixed order, keep exact spellings:
/// there is no parsed top from which to infer the namespace.
fn parameters(values: &toml::Table, plan: &Plan) -> Result<BTreeMap<String, String>>
{
	let mut result = BTreeMap::new();
	for (name, value) in values {
		let key = if plan.top == Top::Vhdl {
			let folded = plan::identifier(name)?;
			if let Some(names) = &plan.top_parameters {
				ensure!(
					names.contains(&folded),
					"unknown generic '{name}' on entity '{}.{}'",
					plan.library,
					plan.unit
				);
			}
			folded
		} else {
			plan::module_identifier(name)?;
			if let Some(names) = &plan.top_parameters {
				ensure!(
					names.contains(name),
					"unknown parameter '{name}' on module '{}' (case sensitive)",
					plan.unit
				);
			}
			name.clone()
		};
		let text = match value {
			toml::Value::Boolean(bit) if plan.top == Top::Module => u8::from(*bit).to_string(),
			toml::Value::Integer(_) | toml::Value::Boolean(_) => value.to_string(),
			_ => bail!("expected an integer or boolean Vivado parameter '{name}'"),
		};
		ensure!(result.insert(key, text).is_none(), "duplicate parameter '{name}'");
	}
	Ok(result)
}

/// Tcl quoting protects the word, but synthesis can still interpret a
/// literal Unix backslash as a separator and compile a different file.
fn hdl_path(path: &Path) -> Result<String>
{
	#[cfg(not(windows))]
	ensure!(
		!path.as_os_str().as_encoded_bytes().contains(&b'\\'),
		"Vivado cannot safely use literal backslashes in HDL paths: {}",
		path.display()
	);
	path_word(path)
}

/// Vivado takes a single search path and macro environment at synth_design,
/// not at read_verilog. Combining unlike sets would change other inputs.
fn sources(script: &mut String, plan: &Plan) -> Result<()>
{
	writeln!(script, "set sources {{}}")?;
	for file in &plan.files {
		let language = match file.language {
			Language::Vhdl => "vhdl",
			Language::Verilog => "verilog",
			Language::SystemVerilog => "systemverilog",
		};
		writeln!(
			script,
			"lappend sources [list {language} {} {}]",
			word(library(&file.library))?,
			hdl_path(&file.path)?
		)?;
	}

	writeln!(script, "set verilog_options {{}}")?;
	let mut inputs = plan.files.iter().filter(|file| file.language != Language::Vhdl);
	let Some(first) = inputs.next() else { return Ok(()) };
	for file in inputs {
		ensure!(
			file.defines == first.defines && file.include_dirs == first.include_dirs,
			"Vivado synthesis needs the same defines and include_dirs on all Verilog and SystemVerilog inputs: {} and {} differ",
			first.label,
			file.label
		);
	}

	// Keep SystemVerilog compilation units separate as in the planner and
	// xvlog. This option does not isolate macros in Verilog-2001 files.
	if plan.files.iter().filter(|file| file.language == Language::SystemVerilog).count() > 1 {
		writeln!(script, "lappend verilog_options -sfcu")?;
	}
	if !first.include_dirs.is_empty() {
		writeln!(script, "set include_dirs {{}}")?;
		for dir in &first.include_dirs {
			writeln!(script, "lappend include_dirs {}", hdl_path(dir)?)?;
		}
		writeln!(script, "lappend verilog_options -include_dirs $include_dirs")?;
	}
	for option in &first.defines {
		writeln!(script, "lappend verilog_options -verilog_define {}", word(option)?)?;
	}
	Ok(())
}

/// Initialise the common driver with just the pinned release and target part.
pub(super) fn setup(target: &Target, release: &str) -> Result<String>
{
	ensure!(
		!release.trim().is_empty() && release.trim() == release,
		"invalid vivado release"
	);
	ensure!(
		target.part.starts_with(|ch: char| ch.is_ascii_alphanumeric())
			&& target.part.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.')),
		"invalid Vivado part '{}'",
		target.part
	);

	let mut script = String::new();
	writeln!(script, "set release {}", word(release)?)?;
	writeln!(script, "set part {}", word(&target.part)?)?;
	script.push_str(include_str!("common.tcl"));
	Ok(script)
}

/// Recreate one module, or start a blank block design when no script is supplied.
/// No HDL, constraints or other exports are sourced.
pub(super) fn editor(
	target: &Target,
	release: &str,
	editor: Editor,
	module: &str,
	path: Option<&Path>,
) -> Result<String>
{
	let mut script = setup(target, release)?;
	plan::identifier(module)?;
	writeln!(script, "set module {}", word(module)?)?;
	writeln!(script, "set editing_bd {}", matches!(editor, Editor::Block))?;
	if let Some(path) = path {
		writeln!(script, "set export_script {}", path_word(path)?)?;
	}
	script.push_str(include_str!("edit.tcl"));
	Ok(script)
}

/// Emit data, not arbitrary Tcl command names. Vivado checks the actual
/// strategy and directive values against the pinned release's catalogue.
fn run_settings(script: &mut String, target: &Target) -> Result<()>
{
	let runs = &target.runs;
	writeln!(script, "set strategies {{}}\nset directives {{}}")?;
	for (kind, strategy) in [
		("synthesis", &runs.synthesis_strategy),
		("implementation", &runs.implementation_strategy),
	] {
		if let Some(name) = strategy {
			ensure!(
				!name.is_empty() && name.trim() == name,
				"invalid {kind} strategy '{name}'"
			);
			writeln!(script, "dict set strategies {kind} {}", word(name)?)?;
		}
	}
	for (step, directive) in &runs.directives {
		ensure!(
			matches!(
				step.as_str(),
				"synth_design"
					| "opt_design"
					| "place_design"
					| "phys_opt_design"
					| "route_design"
					| "post_route_phys_opt_design"
			),
			"unsupported Vivado directive stage '{step}'"
		);
		ensure!(
			!directive.is_empty() && directive.trim() == directive,
			"invalid {step} directive '{directive}'"
		);
		writeln!(script, "dict set directives {step} {}", word(directive)?)?;
	}
	Ok(())
}

/// Only the upgrade verifier substitutes paths. Keep the target's order
/// and exact module names in every session, including the old-release replay.
pub(super) fn export_lists(script: &mut String, exports: &Exports<'_>) -> Result<()>
{
	for (list, entries) in [("ips", &exports.ips), ("blocks", &exports.blocks)] {
		writeln!(script, "set {list} {{}}")?;
		for (name, path) in entries {
			plan::identifier(name).with_context(|| {
				format!(
					"invalid {} '{name}'",
					if list == "ips" { "IP module" } else { "block design" }
				)
			})?;
			writeln!(script, "lappend {list} [list {} {}]", word(name)?, path_word(path)?)?;
		}
	}
	Ok(())
}

/// Inputs shared by all profiles of a target. Keep the checked Tcl data
/// alongside the HDL plan so inspection never has to parse generated Tcl.
pub(super) struct Design
{
	pub hdl: Plan,
	data: String,
	managed: Option<std::path::PathBuf>,
}

/// Effective overrides and ordered paths for one hardware variant.
pub(super) struct Variant
{
	pub parameters: BTreeMap<String, String>,
	pub constraints: Vec<String>,
	data: String,
}

/// Prepare one driver, including any managed-project copies requested by XPR export.
pub(super) fn generate(
	project: &Project,
	target: &Target,
	profile: Option<&str>,
	goal: Goal,
	release: &str,
	scratch: Option<&Path>,
	exports: &Exports<'_>,
) -> Result<String>
{
	let design = prepare(project, target, goal, release, scratch, exports)?;
	let variant = design.variant(project, target, profile, goal)?;
	let mut script = design.data;
	script.push_str(&variant.data);
	if goal == Goal::ExportXpr {
		script.push_str(include_str!("xpr.tcl"));
	} else {
		script.push_str(include_str!("runs.tcl"));
		script.push_str(include_str!("build.tcl"));
	}
	Ok(script)
}

/// Resolve the shared HDL once. Only XPR export stages files on disk.
pub(super) fn prepare(
	project: &Project,
	target: &Target,
	goal: Goal,
	release: &str,
	scratch: Option<&Path>,
	exports: &Exports<'_>,
) -> Result<Design>
{
	let mut script = setup(target, release)?;
	let managed = if goal == Goal::ExportXpr {
		let path = scratch.context("missing project workspace")?;
		writeln!(script, "set workspace {}", path_word(path)?)?;
		Some(path.join("managed/inputs"))
	} else {
		if let Some(path) = scratch {
			writeln!(script, "set xsa_scratch {}", path_word(path)?)?;
		}
		None
	};

	let mut plan = plan::compile_order(project, Selection::Target(target))?;
	// Generated wrappers also provide HDL in the top library. Two logical
	// spellings would hide collisions from the dependency planner.
	let uses = |name: &str| {
		(!exports.blocks.is_empty() && plan.library == name) || plan.files.iter().any(|file| file.library == name)
	};
	ensure!(
		!(uses("work") && uses("xil_defaultlib")),
		"work and xil_defaultlib refer to the same Vivado library"
	);

	writeln!(script, "set goal {}", goal.name())?;
	writeln!(script, "set allow_negative_slack {}", goal.allow_negative_slack())?;
	writeln!(script, "set top {}", word(&plan.unit)?)?;
	writeln!(script, "set top_library {}", word(library(&plan.library))?)?;
	export_lists(&mut script, exports)?;

	if let Some(inputs) = &managed {
		super::xpr::stage_hdl(inputs, &mut plan)?;
	}
	sources(&mut script, &plan)?;
	run_settings(&mut script, target)?;
	Ok(Design { hdl: plan, data: script, managed })
}

impl Design
{
	/// Resolve each profile independently, never inheriting an earlier one's overrides.
	pub(super) fn variant(
		&self,
		project: &Project,
		target: &Target,
		profile: Option<&str>,
		goal: Goal,
	) -> Result<Variant>
	{
		let mut constraints = target.constraints.clone();
		let mut generics = parameters(&target.parameters, &self.hdl)?;
		if let Some(name) = profile {
			ensure!(
				target.profiles.iter().any(|entry| entry == name),
				"profile '{name}' not enabled for this target"
			);
			let profile = project.profiles.get(name).with_context(|| format!("unknown profile '{name}'"))?;
			generics.extend(parameters(&profile.parameters, &self.hdl).with_context(|| format!("profile '{name}'"))?);
			constraints.extend_from_slice(&profile.constraints);
		}
		ensure!(
			matches!(goal, Goal::Synth | Goal::ExportXpr) || !constraints.is_empty(),
			"implementation requires XDC constraints"
		);
		ensure!(
			!matches!(goal, Goal::ExportHw { .. }) || !target.bd.is_empty(),
			"export hw requires a block design for the hardware hand-off"
		);

		// Constraints have intentional precedence. Never sort them like HDL.
		let mut seen = BTreeSet::new();
		let mut script = String::new();
		writeln!(script, "set constraints {{}}")?;
		for name in &constraints {
			let path = Path::new(name);
			ensure!(
				path.is_relative() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("xdc")),
				"expected relative .xdc path: {name}"
			);
			let path = project
				.root
				.join(path)
				.canonicalize()
				.with_context(|| format!("opening constraint {name}"))?;
			ensure!(path.is_file(), "not a constraint file: {name}");
			ensure!(seen.insert(path.clone()), "duplicate constraint: {name}");
			let path = match &self.managed {
				Some(inputs) => super::xpr::stage_file(inputs, "xdc", seen.len(), &path)?,
				None => path,
			};
			writeln!(script, "lappend constraints {}", path_word(&path)?)?;
		}
		writeln!(script, "set generics {{}}")?;
		for (key, value) in &generics {
			writeln!(script, "lappend generics -generic {}", word(&format!("{key}={value}"))?)?;
		}
		Ok(Variant { parameters: generics, constraints, data: script })
	}
}

#[cfg(test)]
mod tests
{
	use super::word;

	#[test]
	fn tcl_words_escape_substitutions_and_preserve_literal_backslashes()
	{
		assert_eq!(
			word(r#"C:\my files\$dir\[x];{"a""#).unwrap(),
			r#""C:\\my files\\\$dir\\\[x\];{\"a\"""#
		);
		assert!(word("file\nexit").is_err());
	}
}
