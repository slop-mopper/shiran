// app.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Standalone PS7 C and C++ applications. Use GCC directly, without creating an IDE
//! project or relying on paths in a disposable platform workspace.

mod image;
mod options;

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use options::Language;
use options::Options;

use super::Adapter;
use crate::manifest::Application;
use crate::process;
use crate::tools::Launcher;

const LIMIT: Duration = Duration::from_secs(300);
const CPU: &[&str] = &["-mcpu=cortex-a9", "-mfpu=vfpv3", "-mfloat-abi=hard"];

/// Resolved inputs for one named application. No generated paths are accepted
/// in place of a domain or a vendor workspace.
pub(super) struct Inputs
{
	name: String,
	domain: String,
	sources: Vec<(Language, PathBuf)>,
	includes: Vec<PathBuf>,
	options: Options,
}

impl Inputs
{
	/// Select the language from the declared path before resolving symlinks.
	pub(super) fn resolve(root: &Path, name: &str, app: &Application) -> Result<Self>
	{
		let resolve = |path: &Path| -> Result<PathBuf> {
			ensure!(
				path.is_relative() && !path.as_os_str().is_empty(),
				"expected a non-empty relative path: {}",
				path.display()
			);
			root.join(path).canonicalize().with_context(|| format!("opening {}", path.display()))
		};
		ensure!(!app.sources.is_empty(), "no C or C++ sources");
		let mut seen = BTreeSet::new();
		let mut sources = Vec::new();
		for file in &app.sources {
			let language = Language::from_path(file)?;
			let path = resolve(file)?;
			ensure!(path.is_file(), "not a source file: {}", file.display());
			ensure!(seen.insert(path.clone()), "duplicate source: {}", file.display());
			sources.push((language, path));
		}

		let mut includes = Vec::new();
		for directory in &app.include_dirs {
			let path = resolve(directory)?;
			ensure!(path.is_dir(), "not an include directory: {}", directory.display());
			includes.push(path);
		}
		Ok(Self {
			name: name.to_owned(),
			domain: app.domain.clone(),
			options: Options::resolve(app, &sources)?,
			sources,
			includes,
		})
	}

	/// Show the resolved language (from the declared extension) and ordered
	/// driver arguments without locating the compiler or generated BSP.
	pub(super) fn preview(&self, project: &crate::manifest::Project)
	{
		println!("Application: {}", self.name);
		for (language, source) in &self.sources {
			println!("  {}: {}", language.name(), crate::inspect::path(project, source));
		}
		for directory in &self.includes {
			println!("  include: {}", crate::inspect::path(project, directory));
		}
		for language in [Language::C, Language::Cpp] {
			if let Some(flag) = self.options.standard(language) {
				println!("  {} standard: {flag}", language.name());
			}
		}
		println!("  compiler_args: {:?}", self.options.compiler);
		println!("  linker_args: {:?}", self.options.linker);
	}

	/// Look beside this release's launcher, not on PATH where a different
	/// installation may be active. Unified also ships a shared sibling `gnu`.
	pub(super) fn prepare(self, launcher: &Launcher) -> Result<Compiler>
	{
		let gcc = || -> Result<PathBuf> {
			if std::env::var_os("SHIRAN_ARM_GCC").is_some() {
				return process::executable("arm-none-eabi-gcc", "SHIRAN_ARM_GCC", None);
			}
			let root = launcher.path.parent().and_then(Path::parent).context("invalid Vitis launcher path")?;
			let relative = if cfg!(windows) {
				"gnu/aarch32/nt/gcc-arm-none-eabi/bin/arm-none-eabi-gcc.exe"
			} else {
				"gnu/aarch32/lin/gcc-arm-none-eabi/bin/arm-none-eabi-gcc"
			};
			let mut candidate = root.join(relative);
			if !candidate.is_file()
				&& root.ends_with("Vitis")
				&& let Some(parent) = root.parent()
			{
				candidate = parent.join(relative);
			}
			Ok(candidate)
		};

		let mut drivers = BTreeMap::new();
		for (language, _) in &self.sources {
			if drivers.contains_key(language) {
				continue;
			}
			let (driver, variable) = match language {
				Language::C => (gcc()?, "SHIRAN_ARM_GCC"),
				Language::Cpp => {
					let binary = format!("arm-none-eabi-g++{}", std::env::consts::EXE_SUFFIX);
					let variable = "SHIRAN_ARM_GXX";
					let path = if std::env::var_os(variable).is_some() {
						process::executable(&binary, variable, None)?
					} else {
						gcc()?.with_file_name(binary)
					};
					(path, variable)
				}
			};
			ensure!(
				process::runnable(&driver),
				"ARM compiler not found at {}; set {variable} to this Vitis release's driver",
				driver.display()
			);
			drivers.insert(*language, launcher.companion(driver));
		}
		Ok(Compiler { drivers, inputs: self })
	}
}

/// A single application paired with the compiler selected for this run.
pub(super) struct Compiler
{
	drivers: BTreeMap<Language, Launcher>,
	inputs: Inputs,
}

impl Compiler
{
	/// Query the selected drivers and reject non-bare-metal targets.
	pub(super) fn check_drivers(&self, dir: &Path) -> Result<()>
	{
		for (language, driver) in &self.drivers {
			let tool = match language {
				Language::C => "arm-gcc",
				Language::Cpp => "arm-gxx",
			};
			let command = |option: &str| {
				let mut command = driver.command();
				command.arg(option);
				command
			};
			let version = process::version(command("--version"), dir, tool)?;
			println!("TOOL  {version} ({})", driver.path.display());
			let machine = process::configuration(command("-dumpmachine"), dir, tool)?;
			ensure!(
				matches!(machine.trim(), "arm-xilinx-eabi" | "arm-none-eabi"),
				"expected a bare-metal ARM compiler, found '{}'",
				machine.trim()
			);
		}
		Ok(())
	}

	/// Retain the vendor's application defaults verbatim. Neither the FSBL
	/// linker script nor a script from a previous build is a valid substitute.
	pub(super) fn linker_inputs(&self, work: &Path, dir: &Path, adapter: Adapter) -> Result<()>
	{
		let (layout, specs) = match adapter {
			Adapter::Classic => (work.join("layout"), work.join("layout")),
			Adapter::Unified => (
				work.join("ws/layout/src"),
				dir.join("board/sw").join(&self.inputs.domain),
			),
		};
		for (root, name) in [(layout, "lscript.ld"), (specs, "Xilinx.spec")] {
			let path = root.join(name);
			let metadata = path.symlink_metadata().with_context(|| format!("missing Vitis application {name}"))?;
			ensure!(
				metadata.is_file() && (1..=1024 * 1024).contains(&metadata.len()),
				"invalid Vitis application {name}"
			);
			let bytes = fs::read(&path)?;
			ensure!(!bytes.trim_ascii().is_empty(), "empty Vitis application {name}");
			fs::write(dir.join(name), bytes)?;
		}
		Ok(())
	}

	/// Compile after the scratch platform has gone away. Keep the map and
	/// logs even if the link fails, but only publish a checked executable.
	pub(super) fn build(&self, dir: &Path, adapter: Adapter) -> Result<PathBuf>
	{
		self.check_drivers(dir)?;

		let bsp = adapter.bsp(&self.inputs.domain);
		let sw = Path::new("board/sw");
		let include = sw.join(bsp.include);
		let library = sw.join(bsp.library);
		let memory = image::Memory::read(&dir.join(&include).join("xparameters.h"), adapter)?;

		// Explicit relative paths select this build's files, not GCC's search path.
		// G++ supplies the C++ runtime even when main is in a C source.
		let driver = self
			.drivers
			.get(&Language::Cpp)
			.or_else(|| self.drivers.get(&Language::C))
			.context("no application compiler")?;
		let mut link = driver.command();
		link.arg("-specs=./Xilinx.spec").args(CPU).args(["-T", "./lscript.ld", "-L"]).arg(library);
		for (index, (language, source)) in self.inputs.sources.iter().enumerate() {
			// Index by declaration, not basename: two directories may both
			// contain e.g. init.c. Arguments are never joined into a shell line.
			let object = format!("source-{index}.o");
			let stage = format!("compile-{index}");
			println!(
				"{}  {}",
				if *language == Language::C { "CC" } else { "CXX" },
				source.display()
			);
			let mut compile = self.drivers[language].command();
			compile.arg("-c").args(CPU).args(["-x", language.name()]);
			compile.args(self.inputs.options.standard(*language));
			if matches!(adapter, Adapter::Unified) {
				compile.arg("-DSDT");
			}
			compile.arg("-I").arg(&include);
			for path in &self.inputs.includes {
				compile.arg("-I").arg(path);
			}
			compile.args(&self.inputs.options.compiler).arg(source).arg("-o").arg(&object);
			process::execute(compile, dir, &stage, LIMIT).with_context(|| format!("compiling {}", source.display()))?;
			image::check_object(&dir.join(&object)).with_context(|| format!("{stage}; see {stage}.log"))?;
			link.arg(object);
		}

		// A default build ID note would precede the vector table. Group the
		// libraries so calls between libc and the BSP resolve in both directions.
		link.args(&self.inputs.options.linker);
		link.args([
			"-Wl,--build-id=none,--fatal-warnings,-Map=application.map",
			"-Wl,--start-group",
			"-lxil",
		]);
		if matches!(adapter, Adapter::Unified) {
			link.args(["-lxilstandalone", "-lxiltimer"]);
		}
		if self.drivers.contains_key(&Language::Cpp) {
			// G++ moves bare -lc and -lm after --end-group. Pass them to
			// ld directly, with libstdc++ last as in Unified's template:
			// its new references must see the BSP before newlib on rescan.
			link.arg("-Wl,-lgcc,-lc,-lm,-lstdc++");
		} else {
			link.args(["-lc", "-lm", "-lgcc"]);
		}
		link.args(["-Wl,--end-group", "-o", "application.tmp"]);
		process::execute(link, dir, "link", LIMIT)?;
		let pending = dir.join("application.tmp");
		memory
			.verify(&pending)
			.with_context(|| format!("checking application; see {}", dir.join("link.log").display()))?;
		ensure!(
			dir.join("application.map").metadata().is_ok_and(|file| file.is_file() && file.len() > 0),
			"missing application.map"
		);
		let output = dir.join(format!("{}.elf", self.inputs.name));
		fs::rename(pending, &output)?;
		println!("Application: {}", output.display());
		Ok(output)
	}
}
