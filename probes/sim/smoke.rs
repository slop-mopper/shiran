// smoke.rs
// SPDX-License-Identifier: MPL-2.0
// This file was created by an AI model: gpt-6.3-astra

//! Opt-in characterisation tests, not shiran's simulator implementation.
//! See INVESTIGATION.md for the invocation and the observed exit codes.

use std::env;
use std::fs;
use std::path::Path;
use std::process;

fn fixture(name: &str, test: impl FnOnce(&Path))
{
	let dir = env::temp_dir().join(format!("shiran-{name}-{}", process::id()));
	fs::create_dir(&dir).unwrap();
	eprintln!("Scratch directory (retained on failure): {}", dir.display());
	fs::write(dir.join("step_pkg.vhd"), include_str!("step_pkg.vhd")).unwrap();
	fs::write(dir.join("stepper.vhd"), include_str!("stepper.vhd")).unwrap();
	fs::write(dir.join("stepper_tb.vhd"), include_str!("stepper_tb.vhd")).unwrap();
	test(&dir);
	fs::remove_dir_all(dir).unwrap();
}

fn run(dir: &Path, tool: &str, args: &[&str], expected_code: i32) -> String
{
	let mut command = process::Command::new(tool);
	command.current_dir(dir).args(args);
	let output = command.output().unwrap_or_else(|e| panic!("{command:?}: {e}"));
	let log = format!(
		"{}\n{}",
		String::from_utf8_lossy(&output.stdout),
		String::from_utf8_lossy(&output.stderr)
	);
	assert_eq!(output.status.code(), Some(expected_code), "{command:?}\n{log}");
	log
}

// Check the fixture's trace rather than just the presence of a dump file.
fn check_vcd(path: &Path)
{
	let vcd = fs::read_to_string(path).unwrap();
	let id = vcd
		.lines()
		.find_map(|line| {
			let mut fields = line.split_whitespace();
			if fields.next()? != "$var" {
				return None;
			}
			let id = fields.nth(2)?;
			fields.next()?.starts_with("value[").then_some(id)
		})
		.expect("no value bus in VCD");
	let values: Vec<_> = vcd
		.lines()
		.filter_map(|line| line.strip_prefix('b')?.split_once(' '))
		.filter_map(|(bits, signal)| (signal == id).then_some(bits))
		.collect();
	assert_eq!(values, ["0000", "0011", "0110", "1001", "1100", "1111", "0010"]);
}

fn open_source(dir: &Path, simulate: impl Fn(u8, i32) -> String)
{
	for (scenario, code, diagnostic) in [
		(0, 0, "STEPPER_COMPLETE"),
		(1, 1, "probe error"),
		(2, 1, "probe failure"),
		(3, 0, ""), // NVC can reach the time limit silently.
		(4, 1, "status 1"),
		(5, 0, "finish"),
	] {
		let log = simulate(scenario, code);
		assert!(
			log.to_ascii_lowercase().contains(&diagnostic.to_ascii_lowercase()),
			"{scenario}: {log}"
		);
		assert_eq!(log.contains("STEPPER_COMPLETE"), scenario == 0, "{scenario}: {log}");
	}
	check_vcd(&dir.join("0.vcd"));
	let limited = fs::read_to_string(dir.join("3.vcd")).unwrap();
	assert!(limited.lines().any(|line| line == "#100000000")); // 100 ns at 1 fs resolution
}

#[test]
#[ignore = "requires GHDL"]
fn ghdl()
{
	fixture("ghdl", |dir| {
		run(
			dir,
			"ghdl",
			&["-a", "--std=08", "--work=logic_lib", "step_pkg.vhd", "stepper.vhd"],
			0,
		);
		run(dir, "ghdl", &["-a", "--std=08", "--work=bench", "stepper_tb.vhd"], 0);
		run(dir, "ghdl", &["-e", "--std=08", "--work=bench", "stepper_tb"], 0);
		open_source(dir, |i, code| {
			run(
				dir,
				"ghdl",
				&[
					"-r",
					"--std=08",
					"--work=bench",
					"stepper_tb",
					&format!("-gscenario={i}"),
					"--assert-level=error",
					"--stop-time=100ns",
					&format!("--vcd={i}.vcd"),
				],
				code,
			)
		});
	});
}

#[test]
#[ignore = "requires NVC"]
fn nvc()
{
	fixture("nvc", |dir| {
		run(
			dir,
			"nvc",
			&["--std=2008", "--work=logic_lib", "-a", "step_pkg.vhd", "stepper.vhd"],
			0,
		);
		run(
			dir,
			"nvc",
			&["--std=2008", "--work=bench", "-L.", "-a", "stepper_tb.vhd"],
			0,
		);
		open_source(dir, |i, code| {
			run(
				dir,
				"nvc",
				&[
					"--std=2008",
					"--work=bench",
					"-L.",
					"-e",
					"-g",
					&format!("scenario={i}"),
					"stepper_tb",
					"-r",
					"--exit-severity=error",
					"--stop-time=100ns",
					"--format=vcd",
					&format!("--wave={i}.vcd"),
				],
				code,
			)
		});
	});
}

#[test]
#[ignore = "requires one Vivado release on PATH"]
fn xsim()
{
	fixture("xsim", |dir| {
		fs::write(dir.join("mixed_tb.sv"), include_str!("mixed_tb.sv")).unwrap();
		fs::write(
			dir.join("bounded.tcl"),
			"log_wave -r /*\nrun 100 ns\nputs \"@now [current_time]\"\nquit\n",
		)
		.unwrap();
		run(
			dir,
			"xvhdl",
			&["--2008", "--work", "logic_lib", "step_pkg.vhd", "stepper.vhd"],
			0,
		);
		run(dir, "xvhdl", &["--2008", "--work", "bench", "stepper_tb.vhd"], 0);
		run(dir, "xvlog", &["--sv", "--work", "bench", "mixed_tb.sv"], 0);
		let simulate = |snapshot: &str, wave: &str, extra: &[&str]| {
			let mut args = vec![
				snapshot,
				"--onerror",
				"quit",
				"--onfinish",
				"quit",
				"--tclbatch",
				"bounded.tcl",
				"--wdb",
				wave,
			];
			args.extend_from_slice(extra);
			let log = run(dir, "xsim", &args, 0);
			assert!(fs::metadata(dir.join(wave)).unwrap().len() > 0);
			log
		};

		for (i, evidence) in [
			"STEPPER_COMPLETE",
			"Error: probe error",
			"Failure: probe failure",
			"@now 100 ns",
			"$finish called",
			"$finish called",
		]
		.iter()
		.enumerate()
		{
			let snapshot = format!("step{i}");
			run(
				dir,
				"xelab",
				&[
					"--debug",
					"typical",
					"--generic_top",
					&format!("scenario={i}"),
					"bench.stepper_tb",
					"-s",
					&snapshot,
				],
				0,
			);
			let log = simulate(&snapshot, &format!("{snapshot}.wdb"), &[]);
			assert!(log.contains(evidence), "{snapshot}: {log}");
			// XSim reaches the marker after severity error. The diagnostic must win.
			assert_eq!(log.contains("STEPPER_COMPLETE"), i <= 1, "{snapshot}: {log}");
			assert_eq!(xsim_passed(&log, "STEPPER_COMPLETE"), i == 0, "{snapshot}: {log}");
		}

		run(
			dir,
			"xelab",
			&["--debug", "typical", "-L", "logic_lib", "bench.mixed_tb", "-s", "mix"],
			0,
		);
		let good = simulate("mix", "mixed.wdb", &[]);
		assert!(xsim_passed(&good, "MIXED_COMPLETE"), "{good}");
		let fatal = simulate("mix", "fatal.wdb", &["--testplusarg", "fail"]);
		assert!(
			fatal.contains("Fatal: probe fatal") && !xsim_passed(&fatal, "MIXED_COMPLETE"),
			"{fatal}"
		);
	});
}

fn xsim_passed(log: &str, marker: &str) -> bool
{
	let failures = ["Error:", "Failure:", "Fatal:", "ERROR:", "FATAL_ERROR:", "@now "];
	log.lines().any(|line| line.strip_prefix("Note: ").unwrap_or(line) == marker)
		&& !log.lines().any(|line| failures.iter().any(|prefix| line.starts_with(prefix)))
}
