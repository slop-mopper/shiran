// options.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Per-application GCC options, independent of the platform and BSP builds.

use std::path::Path;
use std::path::PathBuf;

use anyhow::Result;
use anyhow::bail;
use anyhow::ensure;

use crate::manifest::Application;

/// Use unambiguous lower-case extensions on case-insensitive hosts too.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Language
{
	C,
	Cpp,
}

impl Language
{
	/// Classify a literal path from the manifest, not the canonical filename.
	pub(super) fn from_path(path: &Path) -> Result<Self>
	{
		match path.extension().and_then(|s| s.to_str()) {
			Some("c") => Ok(Self::C),
			Some("cc" | "cpp" | "cxx") => Ok(Self::Cpp),
			_ => bail!("expected a .c, .cc, .cpp or .cxx source: {}", path.display()),
		}
	}

	/// GCC's `-x` value.
	pub(super) fn name(self) -> &'static str
	{
		match self {
			Self::C => "c",
			Self::Cpp => "c++",
		}
	}
}

/// Each vector element is one driver argument, never a shell fragment.
pub(super) struct Options
{
	c: Option<String>,
	cpp: Option<String>,
	pub compiler: Vec<String>,
	pub linker: Vec<String>,
}

impl Options
{
	/// Reject conflicting settings before starting a hardware build. GCC
	/// merely warns about some wrong-language standards, so check the family
	/// here, but leave release-specific standard versions to the compiler.
	pub(super) fn resolve(app: &Application, sources: &[(Language, PathBuf)]) -> Result<Self>
	{
		let standard = |language, key: &str, value: &Option<String>| -> Result<Option<String>> {
			let Some(value) = value else { return Ok(None) };
			ensure!(
				sources.iter().any(|(lang, _)| *lang == language),
				"{key} has no matching sources"
			);
			let prefix = match language {
				Language::C => ["c", "gnu"],
				Language::Cpp => ["c++", "gnu++"],
			};
			ensure!(
				prefix.iter().any(|p| value.strip_prefix(p).is_some_and(|s| {
					s.starts_with(|c: char| c.is_ascii_digit()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
				})),
				"invalid {key} '{value}'"
			);
			Ok(Some(format!("-std={value}")))
		};
		for (key, args) in [("compiler_args", &app.compiler_args), ("linker_args", &app.linker_args)] {
			for arg in args {
				ensure!(
					!arg.is_empty() && !arg.contains(char::is_control),
					"invalid argument in {key}"
				);
				ensure!(!reserved(arg), "reserved argument in {key}: '{arg}'");
			}
		}
		Ok(Self {
			c: standard(Language::C, "c_standard", &app.c_standard)?,
			cpp: standard(Language::Cpp, "cpp_standard", &app.cpp_standard)?,
			compiler: app.compiler_args.clone(),
			linker: app.linker_args.clone(),
		})
	}

	/// No `-std` option at all unless explicitly selected.
	pub(super) fn standard(&self, language: Language) -> Option<&str>
	{
		match language {
			Language::C => self.c.as_deref(),
			Language::Cpp => self.cpp.as_deref(),
		}
	}
}

// Guard common accidental overrides of the driver protocol, not arbitrary
// hostile compiler input. Build flags, like sources and XDC, must be trusted.
fn reserved(arg: &str) -> bool
{
	if let Some(list) = arg.strip_prefix("-Wl,") {
		return list.split(',').any(|word| {
			word.starts_with("-T")
				|| word.starts_with("--script")
				|| word.starts_with("-Map")
				|| word.starts_with("--Map")
				|| word.starts_with("-o")
				|| word.starts_with("--output")
				|| word.starts_with('@')
		});
	}
	matches!(
		arg,
		"-c" | "-E" | "-S" | "-ansi" | "-Xlinker" | "-nostartfiles" | "-nostdlib" | "-nodefaultlibs"
	) || [
		"@",
		"-o",
		"--output",
		"-x",
		"-std",
		"--std",
		"-T",
		"--script",
		"-specs",
		"--specs",
		"-mcpu",
		"-mfpu",
		"-mfloat-abi",
	]
	.iter()
	.any(|prefix| arg.starts_with(prefix))
}
