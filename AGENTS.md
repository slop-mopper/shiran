# shiran agent instructions

These instructions apply to the whole repository. `shiran` is a Rust command-line
runner for building and testing FPGA designs. The requirements below describe the
target product, not a claim that every flow already works.

## Product scope

- Start with AMD/Xilinx Vivado only. Support a broad range of releases. Vivado
  **2021.1, 2023.1 and 2025.2** are the locally installed compatibility checks,
  not an allowlist or a minimum version.
- Support HDL simulation and testbenches, synthesis, implementation and bitstream
  generation. Make each stage callable from the CLI with its prerequisites. A
  normal batch build or test must not require a GUI or interactive prompts.
- Support the complete Zynq processing system (PS) flow: export the hardware
  design, generate and configure software projects, build the board support
  package (BSP), first-stage boot loader (FSBL) and applications, assemble the
  boot image and flash the target. Cover **legacy Xilinx SDK, classic Vitis and
  Vitis Unified**. Support the appropriate hardware hand-off (HDF or XSA) and
  automation interface for each generation.
- Offer explicit GUI operations where they help: create and customise IP, create
  and edit block designs, and open Vivado Hardware Manager for ILA/VIO. Where
  the selected release permits, list compatible IP from its catalogue in the
  CLI and open the chosen IP's customisation window directly.
- Require an explicit operation and an unambiguous target for programming or
  flashing. Never write to hardware as a side effect of building or testing.

### Stretch goals

- Rust co-simulation in the spirit of cocotb. Give testbenches strongly typed
  signals and compile-time names for the design hierarchy, rather than relying
  on dynamic attribute or string lookup.
- Third-party simulator support.

Keep these separate from the initial Vivado work. Do not build a general plug-in
framework in anticipation of them.

## What belongs in version control

The acceptance test is a clean checkout: with the selected toolchain installed,
**local sources and project configuration alone must regenerate every Vivado,
SDK and Vitis project and workspace**. No previous GUI session, generated project
or machine-specific state may be necessary.

- Prefer one human-editable text manifest, with TOML as the starting candidate.
  Keep configuration to at most a handful of files. Resolve project paths
  relative to the manifest, not the caller's working directory. Keep local tool
  installation paths out of shared configuration.
- Track design intent: HDL, constraints, testbenches, software sources and the
  inputs needed to recreate IP and block designs. Preserve meaningful ordering
  such as HDL compile order. Avoid timestamps, absolute paths and unrelated
  rewrites in exported text.
- Treat GUI editing as a round trip. Provide a way to capture edits as reviewable
  inputs and verify that a fresh batch build reproduces them. Never silently
  discard edits that exist only in the generated workspace.
- Isolate generated projects, caches, logs, reports and build artefacts in
  ignored output directories. Clean only outputs owned by `shiran`; never
  delete sources or require the user to commit a vendor workspace.

## Tool integration and distribution

- Ship **one statically linked executable per platform** for Windows and Linux.
  Copying the executable must suffice. Do not require a separate runtime,
  helper installation, system Tcl/Python or Unix utilities. The selected vendor
  tools, their licences and any required hardware drivers are external
  prerequisites for the operations that use them.
- Keep orchestration in Rust. Embed any scripts needed by the runner in the
  executable and run them with the appropriate vendor-supplied interpreter.
  Keep version-specific commands and workarounds close to the tool invocation.
- Allow explicit toolchain selection when several releases coexist. Report the
  resolved tool and version. Check capabilities rather than assuming all
  releases support the newest commands. Explain incompatible combinations;
  never silently switch releases or upgrade a user's design.
- Pass arguments separately. Handle vendor launchers, Tcl quoting and native
  paths deliberately on both platforms. Test spaces, backslashes and Tcl
  metacharacters in names.
- Stream useful diagnostics and retain detailed tool logs. Check process exit
  status, vendor run results and expected outputs. A stale bitstream or a
  successful Tcl interpreter exit is not proof of a successful build. Report
  the failed stage and log location and return a non-zero exit status.

## Working practices

- Inspect relevant code, tests and local changes first. Keep changes focused
  and preserve unrelated work. Keep implementation, tests and documentation
  together. Stage only relevant files when committing.
- Use British English in first-party identifiers, comments, documentation,
  messages and tests. Preserve external names, vendor syntax and existing
  public identifiers.
- Use the stable Rust toolchain selected by `rust-toolchain.toml` for builds,
  tests and Clippy. Use nightly only for formatting and formatting checks:
  stable rustfmt ignores several settings in `rustfmt.toml`. Do not reformat
  unrelated code.
- Keep dependencies small and compatible with static distribution. Prefer
  typed errors to panics for invalid input and tool failures. Explain vendor
  quirks and non-obvious invariants. Justify each `unsafe` block with a
  concrete `SAFETY:` comment.

## Verification

Add regression coverage for behavioural changes. Ordinary tests must run without
vendor tools, licences, a display or a board. Use small fixture designs and fake
tool processes to test command generation, version selection, failure handling
and clean regeneration.

Install nightly rustfmt once, without changing the default toolchain:

```text
rustup toolchain install nightly --profile minimal --component rustfmt
```

Once a Cargo manifest exists, use `cargo +nightly fmt --all` to apply formatting.
Run these checks to verify Rust changes:

```text
cargo +nightly fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

Keep real-tool, GUI and hardware checks opt-in. For integration changes, exercise
affected flows on the applicable installed releases. The three Vivado versions
alone do not establish legacy SDK coverage. For release builds, check runtime
dependencies and smoke-test the copied executable on both Windows and Linux.

Report what ran, on which platforms and tool versions, and what remains
untested. Distinguish fixture coverage from real vendor and hardware results.
