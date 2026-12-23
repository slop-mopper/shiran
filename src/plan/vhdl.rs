// vhdl.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Extract analysis prerequisites from VHDL-2008 syntax, without elaborating the design.

use std::collections::BTreeSet;
use std::fs;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use vhdl_syntax::parser;
use vhdl_syntax::syntax::AstNode;
use vhdl_syntax::syntax::GenericClauseSyntax;
use vhdl_syntax::syntax::InterfaceDeclarationSyntax;
use vhdl_syntax::syntax::NodeKind;
use vhdl_syntax::syntax::SyntaxNode;

use super::File;

/// Secondary units have their own identities under the primary unit.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind
{
	Entity,
	Configuration,
	Package,
	Body,
	Context,
	Architecture(String),
}

/// A provider or prerequisite in a logical library.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key
{
	pub library: String,
	pub name: String,
	pub kind: Kind,
}

impl std::fmt::Display for Key
{
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
	{
		write!(f, "{}.{}", self.library, self.name)?;
		if let Kind::Architecture(arch) = &self.kind {
			write!(f, "({arch})")?;
		}
		Ok(())
	}
}

/// A declaration and the references that must be analysed before it.
pub(super) struct Unit
{
	pub key: Key,
	pub line: usize,
	pub needs: Vec<(Key, usize)>,
	/// Case-folded names of value generics, populated only for entities.
	pub generics: BTreeSet<String>,
}

/// Parse bytes as VHDL source, not UTF-8. A recovered tree with syntax errors
/// is unsafe for planning because it may have lost a prerequisite.
pub(super) fn scan(file: &File, libraries: &BTreeSet<String>) -> Result<Vec<Unit>>
{
	let bytes = fs::read(&file.path).with_context(|| format!("reading {}", file.label))?;
	let (tree, errors) = parser::parse(bytes.as_slice());
	let line_breaks: Vec<_> = bytes.iter().enumerate().filter_map(|(i, b)| (*b == b'\n').then_some(i)).collect();
	let line = |offset| 1 + line_breaks.partition_point(|&end| end < offset);
	if let Some(error) = errors.first() {
		bail!(
			"{}:{}: VHDL syntax error: {error}",
			file.label,
			line(error.span().start)
		);
	}

	let mut units = Vec::new();
	for node in tree.raw().children().filter(|n| n.kind() == NodeKind::DesignUnit) {
		let mut visitor = Visitor {
			library: &file.library,
			libraries,
			key: None,
			needs: Vec::new(),
			generics: BTreeSet::new(),
			line: &line,
		};
		visitor.visit(node)?;
		let (key, line) = visitor.key.with_context(|| format!("unsupported design unit in {}", file.label))?;
		units.push(Unit { key, line, needs: visitor.needs, generics: visitor.generics });
	}
	Ok(units)
}

struct Visitor<'a>
{
	library: &'a str,
	libraries: &'a BTreeSet<String>,
	key: Option<(Key, usize)>,
	needs: Vec<(Key, usize)>,
	generics: BTreeSet<String>,
	line: &'a dyn Fn(usize) -> usize,
}

impl Visitor<'_>
{
	/// Inspect declaration headers only. A package declared inside an architecture
	/// is local to that scope and must not become a library-level provider.
	fn visit(&mut self, node: SyntaxNode) -> Result<()>
	{
		use NodeKind::*;
		let kind = node.kind();
		let location = || (self.line)(node.first_token().map_or(node.offset(), |t| t.text_offset()));

		match kind {
			EntityDeclarationPreamble
			| ArchitecturePreamble
			| PackagePreamble
			| PackageBodyPreamble
			| ConfigurationDeclarationPreamble
			| ContextDeclarationPreamble
			| PackageInstantiationPreamble => {
				self.declaration(kind, &tokens(&node, 10), location())?;
				return Ok(());
			}
			EntityHeader => self.generics = entity_generics(&node),
			UseClause | ContextReference => {
				let words = tokens(&node, usize::MAX);
				for name in words[1..].split(|s| s == ",") {
					if kind == ContextReference {
						self.reference(name, Kind::Context, location());
					} else if name.get(1).is_some_and(|word| word == ".")
						&& name.get(2).is_some_and(|word| word != "all")
					{
						self.reference(name, Kind::Package, location());
					}
				}
				return Ok(());
			}
			InstantiatedEntity | EntityEntityAspect | InstantiatedConfiguration | EntityConfigurationAspect => {
				let words = tokens(&node, 8);
				let reference = if matches!(kind, InstantiatedEntity | EntityEntityAspect) {
					Kind::Entity
				} else {
					Kind::Configuration
				};
				self.reference(&words[1..], reference, location());
				return Ok(());
			}
			BlockConfigurationPreamble
				if node
					.parent()
					.and_then(|p| p.parent())
					.is_some_and(|p| p.kind() == ConfigurationDeclaration) =>
			{
				// The outer `for architecture` identifies the configured entity's implementation.
				let words = tokens(&node, 2);
				if let (Some(arch), Some((entity, _))) =
					(words.get(1), self.needs.iter().find(|(k, _)| k.kind == Kind::Entity))
				{
					let mut key = entity.clone();
					key.kind = Kind::Architecture(arch.clone());
					self.needs.push((key, location()));
				}
			}
			Name => {
				// A dotted expression may instead be a record field. Only treat a
				// library-qualified prefix as a package, e.g. work.sizes.width.
				let words = tokens(&node, 5);
				if let [lib, dot, _, second, _] = words.as_slice()
					&& dot == "."
					&& second == "."
					&& (lib == "work" || self.libraries.contains(lib))
				{
					self.reference(&words, Kind::Package, location());
				}
			}
			_ => (),
		}

		for child in node.children() {
			self.visit(child)?;
		}
		Ok(())
	}

	/// Set the outer unit's key once. Still collect prerequisites from
	/// nested package instantiations and from secondary unit headers.
	fn declaration(&mut self, tag: NodeKind, words: &[String], line: usize) -> Result<()>
	{
		use NodeKind::*;
		let (index, kind) = match tag {
			EntityDeclarationPreamble => (1, Kind::Entity),
			ContextDeclarationPreamble => (1, Kind::Context),
			PackagePreamble => (1, Kind::Package),
			PackageInstantiationPreamble => {
				self.reference(&words[4..], Kind::Package, line);
				(1, Kind::Package)
			}
			PackageBodyPreamble => {
				if self.key.is_none() {
					self.reference(&words[2..], Kind::Package, line);
				}
				(2, Kind::Body)
			}
			ArchitecturePreamble => {
				self.reference(&words[3..], Kind::Entity, line);
				(3, Kind::Architecture(words[1].clone()))
			}
			ConfigurationDeclarationPreamble => {
				self.reference(&words[3..], Kind::Entity, line);
				(1, Kind::Configuration)
			}
			_ => unreachable!(),
		};
		if self.key.is_none() {
			let name = words.get(index).context("missing design unit name")?.clone();
			self.key = Some((Key { library: self.library.to_owned(), name, kind }, line));
		}
		Ok(())
	}

	/// Resolve `work` relative to the consumer. NVC needs an explicitly named
	/// architecture at analysis time; plain component binding is deferred.
	fn reference(&mut self, words: &[String], kind: Kind, line: usize)
	{
		let (library, names) = match words {
			[lib, dot, rest @ ..] if dot == "." => (lib.as_str(), rest),
			_ => ("work", words),
		};
		let library = if library == "work" { self.library } else { library };
		if matches!(library, "ieee" | "std") {
			return;
		}
		if let [name, ..] = names {
			let mut key = Key { library: library.to_owned(), name: name.clone(), kind };
			if key.kind == Kind::Entity
				&& let [_, open, arch, ..] = names
				&& open == "("
			{
				self.needs.push((key.clone(), line));
				key.kind = Kind::Architecture(arch.clone());
			}
			self.needs.push((key, line));
		}
	}
}

/// Read only the entity's own generic clause. Ports, component interfaces
/// and names inside default expressions are not synthesis overrides.
fn entity_generics(header: &SyntaxNode) -> BTreeSet<String>
{
	let mut names = BTreeSet::new();
	let clause = header.children().find_map(GenericClauseSyntax::cast);
	let Some(list) = clause.and_then(|c| c.generic_list()) else {
		return names;
	};
	for item in list.interface_elements() {
		if let InterfaceDeclarationSyntax::InterfaceObjectDeclaration(object) = item
			&& let Some(ids) = object.identifier_list()
		{
			names.extend(ids.identifier_token().map(|t| t.text().to_string().to_ascii_lowercase()));
		}
	}
	names
}

/// Token text excludes trivia. Extended identifiers retain their case.
fn tokens(node: &SyntaxNode, limit: usize) -> Vec<String>
{
	let end = node.range().end;
	std::iter::successors(node.first_token(), |token| token.next_token())
		.take_while(|token| token.text_offset() < end)
		.take(limit)
		.map(|token| {
			let name = token.text().to_string();
			if name.starts_with('\\') {
				name
			} else {
				name.to_lowercase()
			}
		})
		.collect()
}
