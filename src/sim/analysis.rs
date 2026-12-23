// analysis.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Prepare private test directories from successful analysis only.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::ensure;
use tempfile::TempDir;

use super::Backend;
use super::Job;
use super::Simulator;
use super::cache::Cache;
use super::cache::copy_tree;
use super::fingerprint;
use super::process;

/// One executable per simulator is resolved for the entire invocation. All
/// analysis uses VHDL-2008. Tops, generics and wave settings apply later.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Inputs<'a>
{
	tool: Simulator,
	wall: Duration,
	sources: Vec<(&'a str, &'a Path)>,
}

impl<'a> Inputs<'a>
{
	fn new(job: &'a Job<'_>, tool: Simulator) -> Self
	{
		let sources = job.plan.files.iter().map(|file| (file.library.as_str(), file.path.as_path())).collect();
		Self { tool, wall: job.options.wall, sources }
	}

	/// Check the same ordered list that supplied the original hashes.
	fn check(&self, contents: &[blake3::Hash]) -> Result<()>
	{
		for ((_, path), expected) in self.sources.iter().zip(contents) {
			ensure!(
				fingerprint::file(path)? == *expected,
				"sources changed during testing: {}; rerun shiran",
				path.display()
			);
		}
		Ok(())
	}

	/// Analyse into an empty directory after any miss. In particular, never
	/// append to a partial restore or carry removed units into a new plan.
	fn prepare(
		&self,
		job: &Job<'_>,
		executable: &Path,
		work: &Path,
		cache: Option<&Cache>,
		share: bool,
	) -> Result<Vec<blake3::Hash>>
	{
		let contents = if share || cache.is_some() {
			self.sources.iter().map(|(_, path)| fingerprint::file(path)).collect::<Result<Vec<_>>>()?
		} else {
			Vec::new()
		};

		let entry = cache.map(|cache| cache.entry(executable, job, &contents));
		if let Some(entry) = &entry {
			match entry.restore(work) {
				Ok(true) => {
					self.check(&contents)?;
					println!(
						"CACHE hit  {} [{}]: {} analysed files",
						job.name,
						self.tool.name(),
						contents.len()
					);
					return Ok(contents);
				}
				Ok(false) => {}
				Err(error) => eprintln!("CACHE read failed {} [{}]: {error:#}", job.name, self.tool.name()),
			}
			println!("CACHE miss {} [{}]", job.name, self.tool.name());
		}

		fs::create_dir(work)?;
		for (index, file) in job.plan.files.iter().enumerate() {
			let command = self.tool.analyse(executable, file);
			process::execute(command, work, &format!("analyse-{index}"), self.wall)
				.with_context(|| format!("analysing {}", file.label))?;
		}

		self.check(&contents)?;
		if let Some(entry) = entry
			&& let Err(error) = entry.publish(work)
		{
			eprintln!("CACHE write failed {} [{}]: {error:#}", job.name, self.tool.name());
		}
		Ok(contents)
	}
}

struct Snapshot
{
	dir: TempDir,
	contents: Vec<blake3::Hash>,
}

#[derive(Default)]
struct Group
{
	remaining: usize,
	snapshot: Option<Snapshot>,
}

/// Count consumers up front so only repeated plans need a run-local copy.
pub(super) struct Analyses<'a>
{
	groups: BTreeMap<Inputs<'a>, Group>,
	caches: BTreeMap<Simulator, Cache>,
}

impl<'a> Analyses<'a>
{
	/// Group only selected jobs, keeping their original execution order.
	pub(super) fn new(jobs: &'a [Job<'_>], caches: BTreeMap<Simulator, Cache>) -> Self
	{
		let mut groups = BTreeMap::<_, Group>::new();
		for job in jobs {
			for &backend in &job.tools {
				if let Backend::Standalone(tool) = backend {
					groups.entry(Inputs::new(job, tool)).or_default().remaining += 1;
				}
			}
		}
		Self { groups, caches }
	}

	/// Populate a fresh work directory. A failed analysis never supplies
	/// another job, and simulator writes after analysis stay private.
	pub(super) fn prepare(&mut self, job: &'a Job<'_>, tool: Simulator, executable: &Path, work: &Path) -> Result<()>
	{
		let inputs = Inputs::new(job, tool);
		let group = self.groups.get_mut(&inputs).context("unplanned analysis")?;
		group.remaining -= 1;

		if let Some(snapshot) = &group.snapshot {
			inputs.check(&snapshot.contents)?;
			fs::create_dir(work)?;
			copy_tree(snapshot.dir.path(), work)?;
			println!(
				"REUSE {} [{}]: {} analysed files",
				job.name,
				tool.name(),
				inputs.sources.len()
			);
			if group.remaining == 0 {
				group.snapshot = None;
			}
			return Ok(());
		}

		let share = group.remaining > 0;
		let contents = inputs.prepare(job, executable, work, self.caches.get(&tool), share)?;

		// Capture before -e: NVC specialises the library for this top and
		// its generics, and GHDL LLVM emits a native executable.
		if share {
			let dir = tempfile::Builder::new()
				.prefix("analysis-")
				.tempdir_in(work.parent().context("no run directory")?)?;
			copy_tree(work, dir.path())?;
			group.snapshot = Some(Snapshot { dir, contents });
		}
		Ok(())
	}
}
