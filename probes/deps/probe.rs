// probe.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Characterise the syntax the candidate front ends actually expose.
//! These assertions are not a resolver. See README.md for the compiler controls.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use sv_parser::Defines;
use sv_parser::RefNode;
use sv_parser::parse_sv_pp;
use sv_parser::preprocess;
use vhdl_syntax::parser;
use vhdl_syntax::syntax::AstNode;
use vhdl_syntax::syntax::NodeKind;
use vhdl_syntax::syntax::SyntaxNode;

fn collect(node: SyntaxNode, src: &[u8], facts: &mut Vec<(NodeKind, String)>)
{
	// A node's full range can include comments before its first token.
	let end = node.range().end;
	let start = node.first_token().map_or(end, |token| token.text_offset());

	// The fixture is ASCII. Do not assume the same of arbitrary VHDL files.
	let text = std::str::from_utf8(&src[start..end]).unwrap().trim_end();
	facts.push((node.kind(), text.to_owned()));
	for child in node.children() {
		collect(child, src, facts);
	}
}

fn vhdl(file: &str) -> Vec<(NodeKind, String)>
{
	let src = fs::read(Path::new("vhdl").join(file)).unwrap();
	let (tree, diagnostics) = parser::parse(src.as_slice());
	assert!(diagnostics.is_empty(), "{file}: {diagnostics:?}");
	let mut facts = vec![];
	collect(tree.raw(), &src, &mut facts);
	facts
}

#[test]
fn vhdl_units_and_binding_contexts()
{
	use NodeKind::*;

	let bench = vhdl("bench.vhd");
	assert_eq!(bench.iter().filter(|(kind, _)| *kind == DesignUnit).count(), 2);
	assert!(bench.contains(&(InstantiatedEntity, "entity engine.leaf(rtl)".into())));
	assert!(bench.contains(&(InstantiatedComponent, "component leaf".into())));
	assert!(vhdl("config.vhd").contains(&(EntityEntityAspect, "entity engine.leaf(rtl)".into())));

	for (file, kind, prefix) in [
		("sizes.vhd", PackagePreamble, "package Sizes"),
		("body.vhd", PackageBodyPreamble, "package body sizes"),
		("shared.vhd", UseClause, "use support.SIZES.all"),
		("shape.vhd", PackagePreamble, "package shape"),
		("dims.vhd", ContextReference, "context support.shared_ctx"),
		(
			"dims.vhd",
			PackageInstantiationPreamble,
			"package dims is new support.shape",
		),
		("leaf.vhd", EntityDeclarationPreamble, "entity leaf"),
		("rtl.vhd", ArchitecturePreamble, "architecture rtl of leaf"),
		("rtl.vhd", Name, "support.sizes.twice"),
		("selected.vhd", Name, "work.SiZeS.width"),
	] {
		assert!(
			vhdl(file).iter().any(|(k, s)| *k == kind && s.starts_with(prefix)),
			"{file}: expected {kind:?} starting with {prefix}"
		);
	}
}

#[test]
fn sv_conditional_imports_and_scope_ambiguity()
{
	let dir = Path::new("sv");
	for (fast, expected) in [(false, "slow_pkg::step"), (true, "fast_pkg::*")] {
		let mut defines = Defines::new();
		if fast {
			defines.insert("FAST".into(), None);
		}
		let (text, defines) = preprocess(dir.join("bench.sv"), &defines, &[dir], false, false).unwrap();
		// Diagnostic only: origins of emitted bytes cannot prove all includes were seen.
		let origins: BTreeSet<_> = (0..text.text().len())
			.filter_map(|i| text.origin(i))
			.map(|(path, _)| path.file_name().unwrap().to_str().unwrap())
			.collect();
		assert!(origins.contains("select.svh"));
		assert_eq!(defines.contains_key("USE_FAST"), fast);

		let (tree, _) = parse_sv_pp(text, defines, false).unwrap();
		let mut imports = vec![];
		let mut scopes = vec![];
		for node in &tree {
			match node {
				RefNode::PackageImportItem(item) => imports.push(tree.get_str_trim(item).unwrap()),
				// A package reference may look like a class until names are resolved.
				RefNode::ClassScope(scope) => scopes.push(tree.get_str_trim(scope).unwrap()),
				_ => (),
			}
		}
		assert_eq!(imports, [expected]);
		assert_eq!(scopes, ["offset_pkg::"]);
	}

	let mut packages = BTreeSet::new();
	for file in ["packages.sv", "offset.sv"] {
		let (tree, _) = sv_parser::parse_sv(dir.join(file), &Defines::new(), &[dir], false, false).unwrap();
		for node in &tree {
			// These two provider files only declare packages; no package uses.
			if let RefNode::PackageIdentifier(name) = node {
				packages.insert(tree.get_str_trim(name).unwrap().to_owned());
			}
		}
	}
	assert_eq!(
		packages,
		["fast_pkg", "offset_pkg", "slow_pkg"].map(String::from).into()
	);
}
