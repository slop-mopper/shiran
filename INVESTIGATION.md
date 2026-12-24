# shiran investigation log

These are experiments, not a specification or shipped features. Record the
release, inputs, result and remaining uncertainties here as investigations
progress. Do not rely on temporary workspaces or the chat transcript.

## First-release audit: 0.1.0 working tree

**Do not release this snapshot as meeting the full brief.** The audit
reproduced two failures independently of the gaps in platform coverage.

1. **Misspelt VHDL override (fixed for inferred entity tops).**
   In a copy of `probes/vivado/shiran.toml`, change only
   `[profile.small]` from `BITS = 8` to `BITZ = 8`, leaving the target's
   `BITS = 12` intact. Set the matching release pin and run
   `shiran synth --profile small` from that fixture. On Linux with
   2021.1_AR76780, 2023.1 and 2025.2, Vivado warned that `bitz` was
   ignored (`Synth 8-3819`), bound `bits` to **12**, and Shiran printed
   `PASS` and exited zero. The unmodified 2023.1 control bound **8**.

   **After the fix:** a copied static Linux executable rejected `BITZ` in
   either the target or the selected profile before creating `.shiran/`
   for each of those pins. With `bItS = 8` in the profile, `shiran build
   --profile small` bound **8** and produced a bitstream with zero routing
   errors on all three releases. This uses the parsed entity's generic
   clause, not warning text. Explicit order, configuration tops and
   generated wrappers still leave name checking to Vivado.
2. **The original commit lacked the implementation.** `git archive` of
   `07d658c` had only `.gitignore`, `AGENTS.md`, `rust-toolchain.toml` and
   `rustfmt.toml`. Cargo could not find `Cargo.toml`. The snapshot checks
   below used tracked **and untracked** non-ignored files, not that commit.
   To check a release candidate, run the [development checks](README.md#development)
   in a fresh clone of the intended commit with an empty build directory.

### What the isolated Linux snapshot established

- Copied 132 files selected by `git ls-files -co --exclude-standard` to an
  empty directory. With cached dependencies, locked offline stable Rust
  1.100.1 builds, Clippy with warnings denied, nightly formatting check,
  96 ordinary tests and three separately selected simulator tests passed.
- The copied x86-64 GNU/Linux release with `+crt-static` was a stripped
  static PIE with no ELF interpreter or `NEEDED` entries. With an empty
  environment apart from a non-existent `PATH`, version, help and source
  planning worked, including mixed HDL from a different working directory.
  Missing NVC produced a diagnostic, not a fallback. With NVC 1.23.1 and
  GHDL 6.0.0 installed, `probes/deps` passed cold and warm with ten-file
  cache hits and four non-empty VCDs. This tests the runner, not static
  linkage of external tools.
- From a separate copy of `probes/vivado/bd` under a path with spaces,
  `shiran boot service` with a fresh home and no display regenerated the
  bitstream, XSA, FSBL, application ELF and `BOOT.BIN` on Vivado 2023.1,
  XSCT 2023.1.0 and Bootgen 2023.1. All six original input hashes matched
  afterwards. Vivado's launcher still printed a shell diagnostic about
  the space. This is regeneration, not bit-for-bit reproducibility or a
  boot test. No board connection, programming or flashing was requested.

### Clean checkout of the committed implementation

On Linux, `git clone --no-local` of `42e807b` and `git archive` of the
same commit gave identical contents for all 132 files. The clone started
without `target/` or `.shiran/`. With empty build directories and cached
crates, locked offline builds passed on stable Rust 1.100.1, as did Clippy,
nightly formatting, 98 ordinary tests and three opt-in simulator tests.
The separate `probes/deps` parser tests also passed.

The copied x86-64 static PIE had no ELF interpreter or `NEEDED` entries.
It planned VHDL and mixed HDL without tools on `PATH`. From archived
fixture inputs, NVC 1.23.1 and GHDL 6.0.0 passed cold and warm, each
reusing ten analysed files on the second run. The headless 2023.1 Zynq
build above also passed from the archive: the XSA's bitstream matched
`design.bit`, the FSBL, application and `BOOT.BIN` were present, and all
six source inputs were unchanged. No hardware was programmed or booted.

### Remaining release decisions and checks

- **Windows is unverified.** Only the Linux Rust target was installed.
  The offline MSVC check stopped before compilation on an uncached
  `winapi-util`; this is not a compiler failure. On Linux, 77 of 95
  passing CLI tests were in the Unix-only modules in `tests/cli.rs`.
  Add native launcher tests and check a copied static-CRT executable,
  imports, path quoting, globs, timeouts and a real vendor build on
  Windows. In particular, test canonical drive and UNC roots:
  `src/plan/inputs.rs` escapes the entire absolute root as a glob,
  including the `?` of a Windows extended path prefix.
- **SDK/HDF is absent, not merely untested.** A `2019.1` pin on
  `platform bare` was explicitly rejected before tool launch. Classic
  and Unified Vitis support standalone PS7 workflows and a built platform
  export, not an editable SDK workspace. Either test a separate legacy
  flow with the matching installation or explicitly narrow release scope.
  The Vitis adapter selection rules do not certify every intervening release.
- **Distribution:** decide project licensing and prepare dependency
  notices and source availability before redistribution. There was no
  root licence file or Cargo package licence declaration. The locked
  Linux dependency metadata includes `vhdl_syntax` under MPL-2.0.
  **Follow-up:** see [Linux musl and third-party licences](#linux-musl-and-third-party-licences).
  Shiran now uses [MPL-2.0](LICENSE), declared in both Cargo manifests.
- **Configuration:** retain the single TOML entry point, optional fragments,
  local dependencies and tool overrides outside the project. Separate the
  supported schema from proposals in the reference. `sources` shows HDL
  order, not the effective profile, constraints, run settings or software
  inputs. **Follow-up:** [configuration inspection](README.md#inspect-a-project-without-tools)
  now covers these selections with `plan`, and `check` validates the root
  plans without invoking installed tools. [Schema 1](MANIFEST.md#implemented-fields)
  lists the supported fields separately from design requirements. Tool
  availability, Tcl behaviour and vendor-specific defaults remain build-time concerns.
- **Keep experimental claims separate.** Prior GUI and virtual-chain probes
  below do not establish reliable interactive shutdown, physical JTAG,
  ILA/VIO or QSPI operation. The XSim success marker cannot disambiguate a
  subsequent `finish(1)`. Do not use these fixture results as board sign-off.

## Checkout-local tool selection

On Linux, `tools discover /opt/vivado` found all three Vivado launchers
without executing them. With the project in a path containing spaces, a
copied debug executable and no `SHIRAN_*` launcher overrides, `doctor` on
copies of the PS7 manifest selected the following tools using only the
Vivado installation directory from `shiran.local.toml`:

| Vivado | Vitis interpreter release | Bootgen | ARM GCC |
| --- | --- | --- | --- |
| 2021.1_AR76780 | XSCT 2021.1 | 2021.1 | 10.2.0 |
| 2023.1 | XSCT 2023.1.0 | 2023.1 | 12.2.0 |
| 2025.2 | Unified 2025.2 | 2025.2 | 13.3.0 |

These were version checks, not cross-release reconstruction of the
2023.1 BD. They created no `.shiran` output. A separate `boot service`
on the matching 2023.1 fixture produced `BOOT.BIN` without changing the
seven checked inputs, including the local file. See the
[Bootgen overlap investigation](#bootgen-overlap-warnings) for the two
bitstream warnings. This was an assembly check, not a physical boot.

A single local file with all three entries selected the right XSim
siblings for `test mixed --waves` on each release. The 2025.2 entry alone
set `LIBRARY_PATH` for the linker workaround below. Each test passed and
produced a non-empty WDB. The same file selected NVC 1.23.1 and GHDL 6.0.0
for the VHDL example with their directories off `PATH`. Windows remains
untested. See [local toolchains](README.md#local-toolchains).

### Per-user defaults during XPR import

With Vivado off `PATH` and no launcher overrides, a copied Linux debug
executable selected 2021.1_AR76780, 2023.1 and 2025.2 using only per-user
settings. `tools list`, `doctor` and `export xpr` ran on the divider
fixture for each pin. A reference-mode import dry run from another
directory succeeded with neither manifest nor checkout settings beside
the XPR. Adding `--no-global-config` failed to locate Vivado as expected.
The XPR and configuration file hashes were unchanged. These checks used
an absolute `XDG_CONFIG_HOME` containing spaces and, in the 2023.1 case,
the `$HOME/.config` fallback.

A 2023.1 PS7 fixture selected Vivado globally and XSCT locally. A check
inside the copied BD Tcl required an inherited per-user variable and a
checkout override of a second variable. Synthesis passed. The VHDL
simulation example also passed with NVC 1.23.1 and GHDL 6.0.0 selected
from the per-user file. These Linux fixtures did not test Windows
`APPDATA` lookup or a particular distribution's loader workarounds.

### Selected Linux libraries for Vivado

On 2021.1_AR76780, 2023.1 and 2025.2, `doctor` and a counter IP XPR
export used a per-user `library_files` list. The fixture's IP Tcl checked
the private directory mode (0700) and symlink, then ran an ELF helper
that called functions in two test libraries. One kept its filename; the
other required an alias matching its `DT_NEEDED` entry. The helper failed
with just the original directory on `LD_LIBRARY_PATH` and passed inside
each Vivado session.

Reference-mode XPR import dry runs also passed with a test launcher linked
against both libraries before it executed the real Vivado. Disabling the
per-user settings reproduced the missing alias at startup on each release.
The original libraries, settings and saved XPR hashes were unchanged and
no staged directories remained. This tests loader lookup, not compatibility
between different library ABIs or any particular distribution's packages.

## Linux musl and third-party licences

The earlier GNU static PIE had no dynamic dependencies, but its link map
included glibc (`libc.a`, `libm-2.41.a`), `libgcc.a` and `libgcc_eh.a`.
An ELF dependency check alone cannot distinguish those from musl. Prefer
the [musl release recipe](README.md#static-linux-release) rather than
distributing a statically linked glibc build.

On this Linux host the Rust installation was read-only. We verified the
official `x86_64-unknown-linux-musl` standard library archive against the
installed stable 1.100.1 manifest and used a temporary target-only
`--sysroot`. No separate musl compiler was needed. With `cargo +stable
rustc --release --locked --offline --target x86_64-unknown-linux-musl --
-C link-arg=-Wl,-Map,<path>` the map showed the target's self-contained
startup objects, musl `libc.a` and LLVM `libunwind.a`, not the GNU archives
above. The stripped static PIE had neither an ELF interpreter nor `NEEDED`
entries. The musl 1.2.5 notice uses the upstream `COPYRIGHT` and the
`src/stdlib/qsort.c` attribution. Recheck the map and the runtime terms
for a new target or toolchain.

Both native Linux and musl release tests passed, including the three
opt-in simulator tests. A copied musl runner printed all four spellings
of `licences` and checked eight archived project manifests with no tools
on `PATH`. With NVC 1.23.1 and GHDL 6.0.0 available, the relocated dependency
fixture passed cold and warm with two cache hits and four nonempty VCDs.
This did not test Windows, vendor installations on a musl host or hardware.

The [notice check](distribution/notices.py) uses Cargo's normal dependency
edges for Linux musl and Windows MSVC on x86-64, excluding build-only,
development and procedural macro dependencies. The union was 72 third-party
package versions, not 72 distinct licence texts. It checks registry archive
hashes against the lockfile and uses one shared Apache-2.0 text where that
option is offered. The linked `vhdl_syntax` 0.2.0 download matched the
locked archive byte for byte. No parser source archive ships in the runner.
The inventory is not a legal clearance or a substitute for reviewing
new terms, modified dependencies, generated code and runtime components.

## Relocating `shiran export xpr`

Linux x86-64, copied static PIE, display unset. Tested `xc7z020clg400-1`
with release-matched Vivado 2021.1_AR76780, 2023.1 and 2025.2. The CLI
created each project from a checkout with spaces and brackets in its name,
moved just `design.xpr`, `inputs/` and (where present) `design.srcs/` to
another directory and reopened it to check live references. Reopening also
creates `design.cache/` and `design.hw/`; omit both from the delivery.
Vivado can store a historical project path in the XML and warn about missing
output directories. Do not confuse those with external source references.

For each release, checked input hashes, moved the original checkout out of
the way, extracted ZIPs or moved the exported folder to a path containing
spaces, and ran Vivado alone. With the delivered directory as the working
directory, the essential batch commands were:

```tcl
open_project design.xpr
puts [get_files -compile_order sources -used_in synthesis]
launch_runs impl_1 -to_step write_bitstream -jobs 2
wait_on_run impl_1
puts [get_property STATUS [get_runs impl_1]]
close_project
```

Checked run completion, diagnostics and the actual nonempty `.bit` under
`design.runs/impl_1/`. All nine combinations reached bitstream, with the
2025.2 retry below:

- ZIP: [mixed RTL](probes/vivado/mixed.toml), `mixed --profile small`,
  `Flow_PerfOptimized_high`, `Performance_ExplorePostRoutePhysOpt`, explicit
  `phys_opt_design = "Explore"` and `route_design = "NoTimingRelaxation"`.
  The project retained the library top, SV package before user, two ordered
  XDCs, `-sfcu` and the include directory. The fixture checks the macro
  offset via the VHDL counter width. Vivado needs `set_property -dict`
  here: passing `-sfcu` as a bare property value was parsed as an option.
- Folder: [counter](probes/vivado/ip/shiran.toml) with a fresh matching
  `write_ip_tcl` export of `tick` (12 bits). The counter instantiates the IP.
- ZIP: a fresh PS7 `soc` with DDR, FIXED_IO, 50 MHz FCLK, counter and slice
  as in [the BD example](probes/vivado/bd/shiran.toml), plus standalone
  `tick` in the same project (not instantiated in this top). `make_wrapper`
  wrote under `design.gen/`; copied the VHDL into `inputs/` so removing the
  generated products did not remove the top. Left managed checkpoint settings
  to Vivado. The first 2025.2 PS7 synthesis process terminated with a bus
  error in `libxv_commontasks.so`. A clean extraction of the same archive
  rebuilt with `-jobs 1`, as did the subsequent standalone IP folder. This
  does not identify the cause or justify changing run concurrency by default.

A `**/*.vhd` control exposed a duplicate entity from an earlier export in
`.shiran/`. After excluding that directory from globs, two 2023.1 exports
of the same unconstrained target left the plan unchanged. Release mismatch,
unknown synthesis strategy and invalid route directive controls failed
without publishing. Re-exported all nine projects after the glob change and
checked local file references and copied inputs against the rebuild fixtures;
only generated wrapper date comments differed in `inputs/`. No claim of
byte-identical projects, equivalent bitstreams, general preprocessor coverage,
manual GUI use, Windows or hardware validation. See the
[hand-off limits](README.md#share-a-standalone-vivado-project).

## Verilog and mixed RTL in non-project Vivado

Linux, copied static x86-64 executable, no display. For each installed
release, set the matching pin in a fresh copy of
[the mixed RTL fixture](probes/vivado/mixed.toml) in a path with spaces.
`build` produced checkpoints, route and timing reports and `design.bit`
with no routing errors. Worst setup/hold slack in ns, one sample per run:

| Top | 2021.1_AR76780 | 2023.1 | 2025.2 |
| --- | --- | --- | --- |
| `verilog`: Verilog counter | 7.282 / 0.308 | 7.282 / 0.308 | 7.507 / 0.166 |
| `mixed --profile small`: SV → VHDL and Verilog | 7.546 / 0.225 | 7.546 / 0.225 | 7.546 / 0.214 |
| `reverse`: VHDL component → Verilog | 7.146 / 0.308 | 7.146 / 0.308 | 7.396 / 0.225 |
| Separate SV-only control | 7.346 / 0.308 | 7.346 / 0.308 | 7.399 / 0.177 |

The mixed log bound `Bits=8`, `Invert=1` and the VHDL divider's
`bits=9` (profile plus macro in an included header). The reverse
log bound the VHDL and Verilog widths to 10. The SV-only control used
a `.v` file explicitly selected as SystemVerilog, `ifdef SYNTHESIS`,
an SV package, an include directory named `inc $[val]`, an input-local
macro that must not reach the top and the `Explore` placement directive.
The synthesis report showed nine FDREs (width 7 plus 2). On 2023.1 the
one-file Artix-7 manifest in example 1 also passed `synth` without XDC,
and the SV-only `impl` stopped after routing, without a bitstream.

Findings behind the implementation:

- `read_verilog` takes `-sv` and `-library`, not per-file include paths
  or defines. `synth_design` takes one `-include_dirs` list, repeated
  `-verilog_define` and repeated `-generic`. Reject differing selected
  macro/search lists, rather than taking their union. In the 2023.1
  probe the first explicit include directory beat the source directory.
- Despite help describing `-library` as ignored by synthesis, an SV
  package in a separate library failed to bind on all three releases.
  A same-library package worked. On 2023.1 selecting each of two
  differently sized `Counter` modules via `DEFAULT_LIB` gave the
  expected 9 and 16 FDREs. This is not general library-binding coverage.
- Without `-sfcu` a macro from one SV input selected the wrong branch
  in another on 2023.1. The flag isolated the SV files, but **not**
  two Verilog-2001 files (15 registers, not 9, with and without the flag).
  Some runs emitted Synth 8-10428 about Verilog compilation units.
- A parameter `Bits` overridden as `bits` silently stayed at its default
  of 6 on 2021.1. On 2023.1 it emitted Synth 8-3301 but still succeeded.
  A probe promoting this message to ERROR crashed Vivado 2025.2. Instead,
  check names in the automatically parsed module and leave value semantics
  to synthesis. This is not elaboration or validation of parameter types.
- Vivado 2023.1 read `alternate/counter.v` instead of the selected literal
  `alternate\counter.v` on Linux. The final runner rejected that input and
  a wrong-case parameter before launching Vivado, and rebuilt `mixed`
  on all three releases. The vendor `setupEnv.sh` can still print shell
  warnings for paths with spaces.

No Windows, general preprocessor equivalence, board operation, programming
or bitstream equivalence checks are implied.

## Scope and test environment

- Linux, real vendor tools, private X11 displays for GUI tests. Installed
  releases: `2021.1_AR76780`, `2023.1`, `2025.2`. Not a minimum or an allowlist.
  No physical board, hardware programming, flashing or Windows tests.
- Normally pin the project to a release. An upgrade is a separate, explicit,
  one-way operation. Keep installation paths and launch environment overrides
  (e.g. `LD_PRELOAD`, `LD_LIBRARY_PATH`) machine-local, including for discovery.
- Directly invoking the Vivado launchers worked without sourcing `settings64.sh`.
  Neither `PATH` nor vendor variables identified the installations here. The
  directory layout changed in 2025.2. All three launchers preserved a test
  library path but inserted vendor paths ahead of it. Query the actual version
  and capabilities. The two older Vivados used Tcl 8.5; the newest used 8.6.
- Check run status, fresh outputs and their contents as well as exit codes.
  Sourcing a mismatched generated Tcl script logged an error, returned `1` as
  a Tcl value (not an exception) and yielded no design despite exit status 0.
  Pass paths as Tcl list elements where the command expects a list.

## Vivado hardware

**Fixture:** `xc7z020clg400-1`, PS7, DDR and fixed I/O, 75 MHz FCLK, processor
system reset, AXI Interconnect, four-bit output AXI GPIO at `0x41200000` (64 KiB).
SystemVerilog top, generated BD wrapper, standalone 13-bit binary counter,
XDC pin and clock constraints. This tests the tools, not a board configuration.

- Both a simple RTL clock divider and the Zynq fixture reached bitstreams on
  all three releases. For Zynq, `set_part` established context without a saved
  project. `create_project -in_memory` also supports project properties, but
  Vivado's own help cautions it is not the standard non-project flow.
- Validate and save the BD, generate IP/BD targets, read the wrapper, RTL and
  constraints, then `synth_design`, `opt_design`, `place_design`, `route_design`,
  report timing/routing, `write_checkpoint` and `write_bitstream`. Zero routing
  errors; Zynq setup slack was +5.845, +5.885 and +5.885 ns respectively.
- `write_hw_platform -fixed -include_bit` worked directly on 2023.1 and 2025.2.
  In 2021.1 it rejected the implemented design; reopening the routed DCP in a
  fresh process worked. Verified XSA contents: HWH, PS7 initialisation files
  and bitstream. This does not establish HDF support.

### IP, block designs and GUI editing

- Catalogue enumeration with `get_ipdefs` and `start_ip_gui -vlnv` worked
  without a saved XPR. Use GUI mode and defer until idle (`after idle`).
  On all three, accepting a new counter produced an XCI readable in batch.
  The call returns before acceptance; check the actual module name and file.
  Immediate calls sometimes raised asynchronous GUI errors. Reliable existing-IP
  re-customisation, cancellation and unsaved-edit handling remain open.
- `CONFIG.<key>.VALUE_SRC` distinguished `USER` from `DEFAULT` on standalone
  IP and BD cells. Changing counter `CE` changed its source to `USER`.
  `write_ip_tcl` emitted the selected width and enable settings. Investigate
  dependent and file-valued parameters before assuming a universal schema.
- Replayed `write_bd_tcl` and `write_ip_tcl` in clean directories with the
  matching release. Validated PS frequency, address map, AXI connections,
  interfaces, widths and wrapper creation. Generated files can differ in order.
- Capture graphical layout **in the GUI** with `write_bd_tcl -include_layout`
  or `write_bd_layout`; a batch-created design lacked native layout (BD 5-347).
  Layout-bearing Tcl replayed in batch. In the GUI a deliberately altered
  position was normalised; all placement directives survived the next round
  trip, though the viewport changed. One 2021.1 shutdown logged a Java
  exception despite exit 0; subsequent replays worked.

### Explicit migration and colleague hand-off

- Reconstruct with the pinned tool first. Stage **copies** of native XCI and
  BD inputs, including child XCIs where present. In the newer release run
  `report_ip_status`, upgrade the affected IP with `upgrade_ip`, recheck locks,
  validate the BD, export new Tcl and replay in a clean directory. This avoids
  editing vendor version guards. Review changes before replacing any inputs.
- Tested 2021.1 to 2023.1 and 2025.2 (counter revisions 14 to 16 and 22;
  BD migrated on open). With the complete 2023.1 inputs, 2025.2 initially
  locked all five top-level IPs. Upgrading cleared all locks; the advertised
  versions stayed the same while revisions changed. AXI Interconnect was
  marked discontinued. Checked the fixture settings, not behavioural equivalence.
- For an independent XPR, `create_project` then `import_files` from separate
  staging, including constraints, top, IP, BD and wrapper. Set the top and
  compile order. Simply adding a nested BD under the project failed with
  overlapping directories. Historical import metadata need not be a live input.
- For this fixture, `demo.xpr` plus `demo.srcs` sufficed. Moved the originals
  away, opened folder copies under paths containing spaces and rebuilt extracted
  ZIPs with `launch_runs impl_1 -to_step write_bitstream` on all three releases.
  All sources resolved locally. Within each release, bytes from the bitstream
  synchronisation word onwards matched the non-project build and XSA. Verify
  custom IP repositories, include files, memory data and simulation inputs
  separately before generalising.

### `shiran upgrade` — native migration and clean reconstruction

The implementation uses separate batch processes. Only the pinned Vivado
sources the original exports. The new release reads copied XCI and BD trees,
opens the diagrams, reports IP status, upgrades locked IP and checks locks,
validates and saves the current diagram for each `write_bd_tcl -include_layout`
and writes standalone `write_ip_tcl` exports. The temporary native copies
are removed before the new release runs the regular non-project synthesis
driver on those scripts. No change to a version guard, tracked script or
manifest is needed to try the upgrade.

Two path details mattered on Linux:

- `read_bd` in 2025.2 split a path containing a space, including when
  passed a one-element list. Switching to `add_files` did not fix the
  fixture. Use a private temporary directory with a simple path for the
  native copies when the checkout needs quoting.
- Moving just the leaf directory containing the XCI was **not** sufficient.
  In this fixture Vivado stored `../../../../.gen/...` relative to the IP,
  and the BD child XCI had two more parent steps. Flattened copies caused
  writes outside the intended directory. Preserve the original relative
  tree under the temporary root, including the BD's child IP and UI data.
  Initial flattened 2021.1 PS7 trials also saw a critical intervention
  warning despite cleared locks. It did not recur in the final fixture
  runs; do not infer that a given upgrade is safe from lock status alone.

Checked the copied static Linux runner in paths containing spaces. The
following table shows **separate** checks: clean synthesis by `upgrade`,
then ordinary `build` after adopting only the candidates and new pin in
fresh fixture copies without any previous `.shiran` outputs.

| Input → requested release | Selected exports | Upgrade synthesis | Follow-up build (setup/hold ns) |
|---|---|---|---|
| 2021.1_AR76780 → 2023.1 | Standalone counter | Pass | Bitstream, +10.194/+0.254 |
| 2021.1_AR76780 → 2025.2 | PS7 diagram with counter and slice | Pass | Bitstream, +17.401/+0.308 |
| 2023.1 → 2025.2 | Standalone counter and PS7 diagram | Pass | Bitstream, +17.401/+0.308 |

All three reported zero routing errors. The combined fixture selects
the separate counter but the diagram wrapper is the top; this is not a
test of connecting both. Counter revisions went 14 → 16, 14 → 22 and
16 → 22 respectively; the width stayed 12. The diagrams retained the
50 MHz setting. All 11 sorted `preplace` lines matched for the 2023.1
layout-bearing input; the batch-created 2021.1 input had none. Original
fixture manifests and Tcl compared unchanged. A parallel run had a
Vivado `tclapp` directory creation error despite a fresh checkpoint;
the command rejected it. The final runs used separate local home directories.

A 2023.1 RTL-only `small` profile synthesised with `bits=8` on 2025.2.
Swapped old and destination launchers (one at a time) stopped on the exact
release check. Fake tools also covered missing, linked or empty outputs,
wrong completion, critical warnings and failed synthesis. These checks do
not establish behavioural equivalence, address or configuration preservation
in general, Windows operation, software migration or physical board results.

## Zynq-7000 software and boot

### Release boundary (documentation, not local SDK tests)

- **2019.1 was the last SDK release for this flow; 2019.2 introduced Vitis
  in its place.** AMD explicitly separates the [SDK example through 2019.1][sdk]
  from the [Vitis example from 2019.2][vitis]. If pre-2019.2 software builds
  are not needed, consider deferring SDK/HDF. This is not a change to the
  project's requirements or evidence that every later release works.
- [2023.1][preview] offered the new IDE via `--new`; [2023.2][default]
  made Unified the default GUI. AMD's [migration tutorial][migration] lists
  2023.2, 2024.1 and 2024.2 for the migration utility and states that Classic
  was deprecated and the utility removed in 2025.1. This is distinct from
  the SDK transition. Local 2025.2 still had XSCT, with a deprecation warning.

[sdk]: https://xilinx-wiki.atlassian.net/wiki/spaces/A/pages/18842048/ZU+Example+-+PM+Hello+World
[vitis]: https://xilinx-wiki.atlassian.net/wiki/spaces/A/pages/781778983/ZU+Example+-+PM+Hello+World+for+Vitis+2019.2+onward
[preview]: https://github.com/Xilinx/Vitis-Tutorials/blob/2023.1/Getting_Started/Vitis_Platform/README.md
[default]: https://github.com/Xilinx/Vitis-Tutorials/blob/2023.2/CHANGELOG.md
[migration]: https://github.com/Xilinx/Vitis-Tutorials/blob/2025.1/Embedded_Software/Feature_Tutorials/03-vitis_classic_to_unified_migration/README.md

### Software fixture and method

Rebuilt separate, release-matched XSAs in temporary directories. This variant
of the PS7/AXI design used the BD wrapper as top, direct GPIO outputs and UART1
on MIO 48–49, without the standalone counter. Reused the routed-checkpoint
workaround on 2021.1. Both Cortex-A9 cores were discoverable on all three.
Selected `ps7_cortexa9_0`, standalone domain `bare`, UART `ps7_uart_1`.
A local C application initialised `XGpio`, selected outputs, wrote 5 and
called `xil_printf`. The SDT path uses a base address (`0x41200000`); the
classic path uses a device ID (0 in this fixture). No code ran on a board.

**Classic Vitis (2021.1 and 2023.1):** ran XSCT with `setws`, inspected the
XSA with `hsi open_hw_design` and `hsi get_cells -hier -filter
{IP_TYPE==PROCESSOR}`, then closed the HSI design. Used `platform create -hw`,
`domain create`, `domain active`, `bsp config`, `bsp write`, `platform write`
and `platform generate`. Confirmed an appended `-DSHIRAN_PROBE=1` in each
generated `system.mss`. Used `app create` with `Empty Application(C)`,
`importsources` and `app build`. Platform generation supplied the Zynq FSBL.
An unattended XSCT command can launch Eclipse and start a display internally;
verify headless prerequisites separately. Some helpers outlived the scripts.

**Unified Vitis (2025.2):** ran `vitis -s` with the vendor Python API.
`vitis.create_client()`, `set_workspace`, `get_processor_os_list(xsa=...)`,
`create_platform_component` produced the `bare` and `zynq_fsbl` domains.
Use `get_domain`, `list_params` (plural), `get_config` (returns a record
with a `value` field), `set_config`, platform `build`, then use the exported
XPFM with `create_app_component` (`empty_application`), `import_files` and
application `build`. Call `vitis.dispose()` even on failure. Reopening an
existing component with `get_component` worked after a probe script error.
Repeated the complete flow in a fresh workspace. Explicitly set
`standalone_stdout` to UART1 and appended `-DSHIRAN_PROBE=1` to the existing
`proc_extra_compiler_flags`; confirmed the settings in `bsp.yaml`. Both
platform and application builds returned 0. The vendor Python interpreter
and server were sufficient for the API; no separate Python SDK was installed.

**Launcher caveat:** the 2025.2 launcher reported insufficient free space
and exited 0 before executing the script. It runs `dd` to write 100 MiB from
`/dev/zero`; this worker denied reading that device. A temporary test-only
`PATH` helper wrote the same 100 MiB of zero bytes for that check. No vendor
files changed. This was not a normal stock launch or a proposed dependency.
Do not treat launcher status alone as evidence of a successful invocation.

### Boot image

Used matching Bootgen with `-arch zynq -image boot.bif -o BOOT.BIN -w on`,
then `-arch zynq -read BOOT.BIN`. A BIF named `image:` failed to parse on
2021.1; the following worked across the three tested releases:

```text
the_ROM_image: {
  [bootloader] fsbl.elf
  soc.bit
  blink.elf
}
```

| Release | Interface | BOOT.BIN (bytes) | Image headers | Partition headers |
| --- | --- | ---: | ---: | ---: |
| 2021.1 | Classic XSCT | 4,149,832 | 3 | 3 |
| 2023.1 | Classic XSCT | 4,149,832 | 3 | 3 |
| 2025.2 | Unified Python, fresh workspace | 4,155,464 | 3 | 4 |

Checked the exported XPFM, BSP settings, 32-bit ARM ELF headers, a distinctive
string in each application binary and Bootgen's three image headers in order.
The fresh Unified build split `blink.elf` across two partitions. Check image
identity and order, not a fixed partition count. Compared each standalone
bitstream with its XSA copy: configuration bytes matched from the sync word
onwards. In 2025.2 only the header timestamp differed (seven seconds).

Artefact paths differ: the Classic platform export
used `sw/target_hw/boot/fsbl.elf` and the app `Debug/blink.elf`; Unified
used `sw/boot/fsbl.elf` and `build/blink.elf`. Do not bake these examples
into universal discovery rules. No physical boot, flash, JTAG or runtime
behaviour verified. SDK/HDF, other device families, RTOS and Windows remain
untested.

## Pure-HDL simulation smoke (Linux x86-64)

Scope: XSim for HDL testbenches only. Tried NVC 1.23.1 and GHDL 6.0.0
(both LLVM 19.1.7) on the same VHDL-2008 sources. No co-simulation,
third-party commercial tools, Windows, IP or BD dependencies in this fixture.

### Repeat the probe

[`probes/sim/smoke.rs`](probes/sim/smoke.rs) is a standalone Rust test
harness, **not** a shiran command. Build from the repository root. Supply
one Vivado `bin` directory at a time for XSim. The shell `timeout` here
guards the whole experiment, not a proposed runtime dependency.

```sh
scratch=$(mktemp -d)
rustc +stable --edition=2024 --test probes/sim/smoke.rs -o "$scratch/smoke"
timeout 30s "$scratch/smoke" --ignored nvc ghdl
PATH="$VIVADO_BIN:$PATH" timeout 4m "$scratch/smoke" --ignored --exact xsim
```

The tests embed the HDL, use fresh temporary directories and keep them on
failure. They assert **observed simulator behaviour**, including deliberately
failing HDL. A green Rust test means those failures were reproduced. No
simulator runs unless explicitly selected with `--ignored`.

- Analyse `step_pkg.vhd` before `stepper.vhd` into `logic_lib`, then
  `stepper_tb.vhd` into `bench`. Reversing the dependency failed analysis
  on NVC and GHDL. Pass the language revision, logical library and ordered
  source list explicitly. `work` denotes the current analysis library.
- GHDL used `-a`, `-e`, `-r` with `--std=08`; override `-gscenario=N` at
  run time. NVC used `--std=2008`, `-L.`, `-a`, `-e -g scenario=N` and `-r`.
  XSim used `xvhdl --2008`, `xelab --generic_top scenario=N` and `xsim`
  with `--onerror quit --onfinish quit` and bounded Tcl `run 100 ns`.
  XSim also bound the SystemVerilog bench (`xvlog --sv`) to the VHDL DUT
  with `xelab -L logic_lib`. Reused that snapshot with `--testplusarg fail`.
- On this worker 2025.2 `xelab` initially failed with `[XSIM 43-3238]`:
  the linker could not find `crt1.o` and `crti.o` despite both being
  installed. Adding their directory to **`LIBRARY_PATH`** for the child
  resolved it. Not `LD_LIBRARY_PATH`. On this Linux host the directory
  came from `dirname "$(realpath "$(gcc -print-file-name=crt1.o)")"`.
  This is a local launch setting, not a default or a project requirement.

### Results and failure detection

Numbers are process exit codes. NVC used `--exit-severity=error`, GHDL
`--assert-level=error`. All three XSim releases behaved alike below.

| Test at 60 ns unless noted | NVC | GHDL | XSim 2021.1_AR76780 / 2023.1 / 2025.2 |
| --- | ---: | ---: | --- |
| 0: checks passed, marker, finish | 0 | 0 | 0, marker |
| 1: assertion `error` | 1 | 1 | 0, `Error:` **then marker** |
| 2: assertion `failure` | 1 | 1 | 0, `Failure:` |
| 3: free-running clock hits 100 ns limit | 0 | 0 | 0, Tcl reached `@now 100 ns` |
| 4: `std.env.finish(1)` | 1 | 1 | 0, `$finish` |
| 5: unmarked `std.env.finish` | 0 | 0 | 0, `$finish` |
| SV pass / `$fatal` | not tried | not tried | 0 / 0, `Fatal:` on failure |

A successful exit is insufficient; so is a marker alone. For this fixture
require a clean tool exit, no failure diagnostics and positive completion
evidence. Report missing evidence as incomplete rather than passed. XSim
did not expose the `finish(1)` status in the observed log or exit code.
The marker and English diagnostic prefixes here are fixture checks, not a
general protocol for other testbenches. With default assertion settings
both open-source simulators reached the marker after `error`; NVC returned
1, GHDL 0. NVC's normal time limit could stop silently.

Separate probes: a zero-delay self-inverting bit with a 100-delta ceiling
stopped at time zero (GHDL `--stop-delta=100`: 0, NVC same option: 1,
XSim `--maxdeltaid 100`: 2 and `FATAL_ERROR`). The clock-only case without
a simulated time limit hit an external one-second timeout on NVC and GHDL.
Use separate simulated-time, delta-cycle and wall-clock guards.

### Completion rule follow-up

On Linux, ran a copied debug executable from `c902515` against temporary
VHDL-2008 and SystemVerilog cases. Used a 10 ns HDL limit, 100 delta
cycles and a 40 s wall limit. The 24 VHDL cases on each of NVC 1.23.1 and
GHDL 6.0.0 LLVM and 35 cases on each of XSim 2021.1_AR76780, 2023.1 and
2025.2 included deliberate failures and misleading output. These are
runner verdicts, not just process statuses:

- NVC and GHDL passed unmarked `finish` and `finish(0)`. Both rejected
  `finish(1)`, `finish(256)` (zero process exit on this host), `stop(0)`,
  a quiet end, a clock reaching the time limit, and a delta loop.
  All three backends accepted a correctly signalled pass at exactly
  10 ns and rejected one scheduled for 11 ns. Warnings alone did not fail
  a completed test.
- XSim accepted existing messages via `xsim_pass`. Assertion errors
  before or after the message, including an error in an SV `final`
  block, failed. With the same VHDL note and the same call site
  `std.env.finish(which-30)`, values 30 and 31 produced byte-identical
  output between the Tcl run command and `exit 0` on each release.
  Both passed. Do not infer success from `$finish` alone or print the
  success message before deciding the result.
- A module displaying the marker and the literal text
  `$finish called at time : 1 ns` before idling also passed incorrectly.
  Under `--onfinish quit`, a real finish exits inside `run`. Returning
  from either `run 10ns` or `run all` now explicitly fails the Tcl
  script. `$stop` can quit directly with status zero, so reject its
  diagnostic independently. Rechecked 11 cases with waves per release,
  including the printed finish before idle, time limit and stop. On
  2021.1 the boundary case crashed during XSim shutdown (status 139)
  after the finish message. Shiran rejected it; a separate retry passed.
- GHDL TextIO can print a line identical to a successful finish. Four
  cases then stopped, hit a time or delta limit, or called `finish(256)`.
  All four previously passed and now fail: the last terminal diagnostic
  takes precedence. Printing the exact line and simply going quiet still
  produces the same stdout and exit status as a genuine finish. These
  diagnostics assume trusted benches, not authenticated output.

### Waveforms and launch cost

The four-bit counter adds three every 10 ns. Both open-source VCD dumps
and all three XSim WDBs showed `0, 3, 6, 9, c, f, 2` (hex), wrapping at
55 ns. NVC and GHDL also wrote non-empty FSTs; their contents were not
checked. XSim used `xelab --debug typical`, `log_wave -r /*` and `--wdb`.
In separate Vivado GUI sessions under Xvfb, `open_wave_database`,
`add_wave`, `get_transitions -radix hex /stepper_tb/value` and
`save_wave_config` recovered the trace and wrote a WCFG on all three
releases. Verified via `vivado.log`, not by visual inspection.

Separate wall-clock sample without explicit waveform capture: one clean
analysis + elaboration, then three fresh launches of the same elaborated
60 ns passing design. All had to print the completion marker.

| Tool | Build (s) | Median run (s) |
| --- | ---: | ---: |
| NVC | 0.048 | 0.027 |
| GHDL (direct LLVM executable) | 0.205 | 0.001 |
| XSim 2021.1 | 3.981 | 6.832 |
| XSim 2023.1 | 3.156 | 3.693 |
| XSim 2025.2 | 3.829 | 3.597 |

These numbers mostly measure process start-up, not simulation throughput.
Reuse analysed libraries and elaborated snapshots where valid; changing a
generic may require re-elaboration even when no source changed.

### Integrated VHDL XSim runner (Linux x86-64)

The opt-in [XSim manifest](probes/sim/xsim.toml) uses the existing stepper.
Set `vivado` to the exact installed release and put its `bin` directory on
`PATH` or set `SHIRAN_VIVADO` to the absolute launcher path. The three
simulator launchers reported only `2021.1` with `--version` on the patched
installation. The adjacent `vivado -version` reported `2021.1_AR76780`,
so the runner checks that before starting the sibling tools.

```sh
shiran --manifest probes/sim/xsim.toml test vhdl --waves
```

`xvhdl --prj sources.prj` reads one `vhdl2008` entry per file and a final
`nosort`, using Shiran's analysis order. `xelab` gets the qualified top
and one `--generic_top` argument per override. XSim runs a generated Tcl
script with `run all` or a validated duration. It uses `--maxdeltaid` and
the shared process watchdog. No XSim snapshot reuse was assumed.

`--onfinish stop` and Tcl `catch {run 1sec}` on 2023.1 still returned
the same result for `finish` and `finish(1)`. With `--onfinish quit` all
three releases also printed `$finish` after severity `failure`. The
first-release contract therefore requires the bench to report success on
the passing path only. Match the exact `Note:` message and a subsequent
`$finish`, reject error diagnostics anywhere in the transcript and
require a successful process exit. This cannot distinguish a bench that
prints success and then deliberately calls `finish(1)`.

Two path controls affected the implementation:

- On 2021.1 the elaborator's Webtalk helper split a script path at the
  first space and tried to source the prefix as Tcl, even though
  elaboration succeeded. Run the suite in private scratch space when
  necessary, retaining the driver files, stage logs and requested WDB.
- Even a quoted `sources.prj` filename containing `literal-$FOO` led
  `xvhdl` 2023.1 to analyse a different entity under `literal-wrong` with
  `FOO=wrong`. It also treated a literal backslash as a separator. Stage
  unrepresentable paths under simple relative names. A fixture with invalid
  HDL in the expanded directory passed on all three releases using the
  intended sources.

The copied static Linux executable ran with display variables unset on
2021.1_AR76780, 2023.1 and 2025.2 (the local `LIBRARY_PATH` setting above
on 2025.2). Adding `nvc` and `ghdl` to the matrix produced three passes
per installation with non-empty VCDs and WDB. A separate XSim-only matrix
ran scenarios 0–5 from directories containing spaces and brackets:
only 0 passed. The error before the success note (1), failure (2), time
limit (3), `finish(1)` (4) and unmarked finish (5) all failed as intended.
Additional 2023.1 checks covered `work`, boolean and integer generics,
`finish(0)`, a stop after the note, wrong release, delta overflow and an
analysis timeout. These VHDL checks did not establish mixed-language
support; the separate results below exercise that path.

### Verilog, SystemVerilog and mixed-language XSim (Linux x86-64)

```sh
shiran --manifest probes/sim/xsim.toml sources --test mixed
shiran --manifest probes/sim/xsim.toml test mixed --waves
```

Tested a copied static PIE with display variables unset in directories
containing spaces and brackets. Used release-matched manifests and the
same local 2025.2 `LIBRARY_PATH` workaround as above. Six tests passed
with non-empty WDBs on **each** of 2021.1_AR76780, 2023.1 and 2025.2:

- Both benches in [xsim.toml](probes/sim/xsim.toml), including
  `bench.mixed_tb` instantiating the VHDL `logic_lib.stepper`.
- A Verilog bench with a parameter override and a Verilog DUT, plus a
  VHDL bench instantiating that DUT via a component.
- A SystemVerilog bench with a Verilog DUT and packages in separate
  libraries. Conditional includes selected an import; a second package
  was used only through `::`. Checked an integer parameter and a plusarg.
- A SystemVerilog bench with string, real and boolean parameters, a
  macro value and a neighbouring header. `xvlog` 2023.1 treated a
  backslash in a Unix filename as a separator even in a direct argument.
  The runner staged the source with its original directory last in the
  include search; invalid HDL was present at the would-be alternate path.

Both negative controls failed as intended on every release. `fail` on
the mixed bench triggered `$fatal`. The other bench emitted `$error`,
the exact success message and `$finish` in that order: XSim returned
zero, but Shiran rejected the error in the simulation transcript.
The [manifest example](MANIFEST.md) with one mixed test and a VHDL
test selected for both NVC and GHDL also passed with XSim 2023.1.

The planner uses `sv-parser` 0.13.5 for active imports and selected
package scopes. Both the parser and `xvlog` search the current directory,
so parsing uses a temporary empty directory, not the caller's. The
compiler sees each Verilog-family file in a separate invocation. There
is no header cache to invalidate. Module and cross-language binding
remain elaborator decisions; these small tests do not establish general
preprocessor or language coverage, waveform contents, synthesis support
or Windows compatibility.

## Manifest design checks (proposal only)

[MANIFEST.md](MANIFEST.md) separates hardware targets from tests. The
original five examples were checked with literal, ordered sources. The
revised proposal supersedes that assumption: **HDL dependency inference
is required by default for the first release**. Tests require a declared
simulator and follow the [first-release completion rule](#completion-rule-follow-up).

One-off checks on Linux with Python 3.13.5 `tomllib` parsed all ten TOML
blocks in the six examples. No shiran loader, resolver or CLI exists yet.

- Collected the three Zynq fragments by kind and name in all six permutations.
  Each gave the same TOML data as the equivalent flat document. The check
  rejected a repeated IP definition. Both images resolved via their apps to
  the same domain and board. No hardware build from these manifests.
- Both FIFO tests selected the same sets despite reversed references and
  different spelling (`@name` vs inline table). Checked four FIFO runs,
  three stepper runs and two passthrough runs. The stepper paths match
  `probes/sim/`. The earlier stable Rust smoke run on NVC 1.23.1 and GHDL
  6.0.0 was independent of these manifest checks.

### Ordering across projects and libraries

Used temporary VHDL-2008 files matching example 6, including the sibling
project's nested `rtl/pkg/z_widths.vhd`. Expanded its recursive glob and
the consumer's globs from their respective project roots. Passed the files
to `ghdl -i --std=08 --work=LIB` in bench, entity, package order. GHDL 6.0.0
`--elab-order --libraries --std=08 --work=support passthrough_tb` returned:

```text
support  common-rtl/rtl/pkg/z_widths.vhd
engine   loop/rtl/b_core.vhd
support  loop/sim/a_bench.vhd
```

The entity uses `support.widths`; the bench uses `work.widths` and directly
instantiates `engine.passer`. Analysing both `support` files before `engine`
failed on both NVC 1.23.1 and GHDL 6.0.0 (missing `engine`). Replaying the
inferred order in fresh libraries, then elaborating and simulating, passed
the four-bit assertion at 1 ns on **both**. A library-level cycle here
would be a false positive. The same GHDL query on renamed stepper sources
also recovered package → entity → bench despite reversed filenames.

This is a reference result, not a requirement to install GHDL for NVC,
VUnit or Python for shiran. It does not validate a native scanner, mixed
HDL inference, conditional includes, or arbitrary VHDL. No Windows run.

## HDL dependency resolution

**Recommendation, not an implementation:** extract facts from syntax in
Rust, resolve names across the selected files, and keep analysis prerequisites,
elaboration/binding and included inputs distinct. Keep the current manifest
as the working baseline. The [isolated probe](probes/deps/README.md) includes
the fixtures, parser assertions and instructions for optional comparisons.
Linux x86-64 only. No CLI, manifest parser or automatic planner in this probe.

### VHDL controls

Ran the `checked` configuration with GHDL 6.0.0 and NVC 1.23.1, VHDL-2008,
fresh libraries. The entity and architecture of `check_top` share one file.
A configuration binds a component to `engine.leaf(rtl)`; a second instance
names it directly. A context imports a package; a generic package instance
uses its constant. Both instances produced 6 at 1 ns. The function body was
analysed **after** its users. Removing individual inputs isolated these rules:

| Experiment | GHDL | NVC |
| --- | --- | --- |
| Missing `sizes` declaration, context or `leaf` entity | Analysis fails | Analysis fails |
| `work.SiZeS.width` without `use`, before `Sizes` | Analysis fails | Analysis fails |
| Plain `entity engine.leaf` with only the entity present | Analysis succeeds | Analysis succeeds |
| Locally declared component, no provider | Analysis succeeds | Analysis succeeds |
| Explicit `entity engine.leaf(rtl)`, missing `rtl` | Fails at elaboration | Fails analysing bench |
| Missing function-bearing package body | Fails at elaboration | Fails at elaboration |

The two plain-instantiation cases used reduced variants. Do not infer a hard
edge to **every** architecture from an entity reference. For a portable plan,
order an explicitly named architecture before its user. A body can be needed
for execution without being needed to analyse each package user.

- GHDL `-i` with relative filenames followed by `--elab-order --libraries`
  for `checked` listed all nine reachable files. With absolute input paths
  the same command succeeded with **zero lines** here, despite `--dir`
  listing the units. NVC `--print-deps` after analysis reported, for example,
  the `engine.leaf` architecture's dependencies on `engine.leaf`, `engine.dims`
  and `support.sizes`. These are useful comparisons, not a portable first pass.
- [VUnit HDL 4.7.1](https://pypi.org/project/vunit-hdl/4.7.1/), installed
  temporarily: compared direct edges of `Project.create_dependency_graph`
  with and without implementation dependencies. It found the context,
  generic package, primary/secondary and named architecture edges. The
  implementation graph also linked the context to the package body. Both
  missed `selected.vhd` → `sizes.vhd` for a selected name without `use`.
  A favourable filename order can hide this. An experimental four-token
  window after `use`, `context`, `entity` or `new` missed it too. This
  rules out that shortcut, not every possible token-based scanner.

### Front ends and SystemVerilog

- [vhdl_syntax 0.2.0](https://docs.rs/vhdl_syntax/0.2.0/) and
  [vhdl_lang 0.88.0](https://docs.rs/vhdl_lang/0.88.0/) (both MPL-2.0)
  parsed the ten VHDL fixtures without diagnostics. In a separate syntax-only
  sample of 116 `*/src/*.vhd` files from the installed VUnit VHDL tree, each
  reported 183 units and no syntax diagnostics. This does **not** test name
  resolution. Start with `vhdl_syntax`: byte ranges, distinct binding nodes,
  selected names and just two direct default dependencies. Consider the
  richer `vhdl_lang` AST if scope resolution dominates. Check other language
  revisions and distribution obligations before adopting either.
- [sv-parser 0.13.5](https://docs.rs/sv-parser/0.13.5/) (MIT OR Apache-2.0)
  and VUnit both found the active import through conditional includes and
  ignored the commented import. Without `FAST`, XSim 2021.1, 2023.1 and
  2025.2 printed `RESULT=3`; with it, `RESULT=6`. Compiling the bench alone
  diagnosed the selected package and `offset_pkg`. In contrast, a separate
  module caller compiled before `worker` on all three; `xelab` failed until
  `worker` was supplied. Reused the 2025.2 local linker workaround above.
- `sv-parser` represented `offset_pkg::` as `ClassScope`, not `PackageScope`.
  Compare scope candidates with declarations; do not assume every `::`
  denotes a package. An empty included header produced no output origins.
  Record actual include opens, including macro-only or empty files, or
  conservatively invalidate. Recheck search precedence if a previously
  missing higher-priority file appears. A conflicting header in the working
  directory beat the explicit include directory in both `sv-parser` and
  `xvlog` 2023.1. Control the working directory, defines and search paths.
- Stable Rust 1.100.1 built the isolated tests with `vhdl_syntax` and
  `sv-parser` for `x86_64-unknown-linux-gnu`, `-Ctarget-feature=+crt-static`
  on the **target**. `file` reported static PIE; `readelf -d` had no `NEEDED`
  entries. Both tests passed after copying the binary (fixture files still
  supplied). Not a release build or Windows verification.

### First planner acceptance criteria

Index all selected units before resolving references. Map `work` per input;
normalise ordinary VHDL names but preserve extended identifiers and SV case.
Key secondary units by their primary too. Record the source location and
reason for each edge. Project analysis edges onto files, checking local
unit order instead of creating self-edges. Topologically sort with stable
ties. Distinguish missing providers, ambiguous binding, genuine cycles and
file-level conflicts requiring a file split. Never silently drop a failed
parse or revert to glob order. Keep binding information for elaboration and
invalidation. Compare shuffles and negative fixtures against both simulators;
no Python, VUnit or second simulator should be required to plan a normal run.

## Verilator cross-check (Linux x86-64)

Used [Debian's Verilator 5.032-1+b2](https://packages.debian.org/trixie/amd64/verilator/download)
with G++ 14.2.0 and GNU Make 4.4.1. Verified Debian's published SHA-256
before extracting the package under a user-local prefix. This is a reference
simulator for the probes, not a shiran backend or a planner prerequisite.

With the extracted `bin` on `PATH`, run from the repository root:

```bash
set -eu
src="$PWD/probes/deps/sv"
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
for variant in slow fast; do
    opts=()
    expected=3
    if [ "$variant" = fast ]; then
        opts=(-DFAST)
        expected=6
    fi
    out="$scratch/$variant"
    verilator --binary -j 3 --timing --MMD --Mdir "$out" --top-module bench \
        -I"$src" "${opts[@]}" "$src/packages.sv" "$src/offset.sv" "$src/bench.sv"
    "$out/Vbench" >"$out/run.log"
    grep -Fx "RESULT=$expected" "$out/run.log"
done
```

- Both results matched XSim. Linting `bench.sv` alone or **before** its
  package providers failed with status 1 and `PKGNODECL` for the active
  import in `select.svh`.
- `Vbench__ver.d` listed `select.svh` in both builds and `flag.svh` only
  with `FAST`. In a scratch copy with an empty `flag.svh`, `--cc --MMD`
  still recorded it and `-E` showed the slow import. Track active headers
  even if they contribute no tokens.
- A temporary `--language 1364-2005 --timing --binary` counter testbench
  compiled with the bench listed before the DUT in the same invocation.
  Six increments of three wrapped the four-bit count to two. `$finish`
  succeeded; a deliberate `$stop` aborted the process (shell status 134).
  This is an observation for this build, not a portable completion rule.

## First VHDL CLI implementation

The earlier probes are history, not a list of implemented backends. The
root Cargo package now implements `sources` and `test` for VHDL-2008.
[README.md](README.md) gives the commands. The two manifests under
`probes/` drive the application directly; neither probe harness is needed.

- `sources` parses selected files with `vhdl_syntax` 0.2.0. The stepper
  manifest selects the bench before its DUT and the DUT before its package.
  Output: `logic_lib.step_pkg`, `logic_lib.stepper`, `bench.stepper_tb`.
  The ten-file fixture exercised contexts, secondary units, explicit
  architecture binding, generic packages, a configuration top and a
  selected name without a `use` clause. CLI tests separately check local
  project roots, fragment paths, both reference forms, globs, stable ties,
  explicit ordering, duplicate providers and cycle diagnostics.
- On Linux x86-64, stable Rust 1.100.1: 13 ordinary tests passed, including
  Unix process doubles. Two opt-in tests ran NVC 1.23.1 and GHDL 6.0.0.
  Both example manifests passed on both tools, with VCD output. The other
  test ran scenarios 1–5 on each: severity error, severity failure and
  `finish(1)` failed; a clock reaching 100 ns without `finish` was
  incomplete despite exit zero; `finish` without a report passed.
- Both tools rejected `--stop-time=1s` and accepted `1sec`; the runner
  normalises seconds for HDL time. A plain NVC `report "FINISH called"`
  produced the same first diagnostic line as `std.env.finish`, but no
  `Procedure FINISH` frame. The runner checks for that frame. The pass
  check uses the last 32 KiB of the simulation log and depends on the
  simulator's diagnostic format. In a separate signal-free bench
  NVC failed to open its temporary FST during VCD export; a bench with a
  toggling clock worked. The runner reports the tool failure.
- Built the root release with target-only `+crt-static` for
  `x86_64-unknown-linux-gnu`. `file` reported static PIE; `readelf -d`
  showed no `NEEDED` entries. Copied the executable outside the build tree
  and ran the two example manifests with `--waves` on both tools.
  No Windows build or run yet.

Limits: this is analysis ordering over selected files, not full VHDL
semantic resolution. The planner recognises `std` and `ieee` as tool
libraries. Manifest top and library names are basic identifiers. Binding
and missing implementations can still fail at elaboration. The initial
runner reanalysed every pair (see [shared analysis](#shared-analysis-in-shiran)
for the subsequent change). The initial runner did not implement hardware,
Verilog/SystemVerilog or XSim operations. See [Vivado RTL builds](#vivado-rtl-builds)
for the subsequent hardware support.

## External projects (Linux x86-64, shiran 0.1.0)

### CTU CAN FD: real VHDL planning and simulation

Used two public snapshots of CTU's CAN FD controller. The university GitLab
API was unreachable here, so these are pinned GitHub copies, not a claim
about current upstream. No vendor source is stored in shiran.

| Snapshot | RTL files | VUnit analysis edges | Edges out of order | Register 0 |
| --- | ---: | ---: | ---: | --- |
| [antmicro](https://github.com/antmicro/ctucanfd_ip_core/tree/13fb5ea3afa668ff403b025ac1fcd3b51a6ea5cb) | 85 | 524 | 0 | `0202CAFD` |
| [djmazure](https://github.com/djmazure/ctucanfd_ip_core/tree/f25fe172730ae620ca44d8e7bca13a83ef2a34db) | 89 | 343 | 0 | `0207CAFD` |
| djmazure RTL + standalone test environment | 302 | 1,426 | 0 | See below |

Selected `src/**/*.vhd` in `ctu_can_fd_rtl` with `can_top_level` as the
RTL top. The 89-file set matched `src/slf_rtl.yml` exactly, though 77 file
positions differed. For each row, compared five seeded permutations of the
file lists with `shiran sources`: byte-identical plans within each row.
Independently added the files in reverse lexical order to VUnit HDL 4.7.1
`Project` (Python 3.13.5), and checked each direct `create_dependency_graph()`
prerequisite appeared before its consumer. This checks order, not graph
equality. With **implementation** edges enabled, 43 and 5 edges respectively
in the two RTL plans ran backwards. Component binding need not precede
analysis; this is not a safe order for arbitrary incremental invalidation.

[Register smoke](probes/ctu/) adds one bench to each RTL set. Both NVC
1.23.1 and GHDL 6.0.0 LLVM analysed, elaborated and ran both snapshots via
shiran. At 150 ns simulation time, the tools agreed on the device ID
(`CAFD`) and the revision of each snapshot. For antmicro, replace
`res_n_out => open, scan_enable => '0', test_probe => open,` in `read_id.vhd`
with `drv_bus_o => open, stat_bus_o => open,`. No RTL changes were needed.

### CTU standalone test environment

[Feature manifest](probes/ctu/feature.toml), djmazure snapshot only. The
302 files (296,481 lines including comments and generated data) match CTU's
RTL, common, simple dependency and simple top source lists, including library
assignments. The [optional VUnit comparison](probes/ctu/check_plan.py) checks
those lists, the analysis edges and the five shuffles. No shiran planner
changes or explicit ordering were needed.

- NVC 1.23.1: analysis stopped on `REFERENCE_DATA_SET_1` at its 16 MiB
  unit limit. `-M 64m` alone then failed to allocate a 17,016,008-byte
  object during elaboration. `SHIRAN_NVC` pointing to a local wrapper
  with `-M 64m -H 256m` worked with unmodified CTU sources.
- The default `device_id` feature passed. With just `test_name` changed,
  `mode_loopback` failed its RX frame count check at 36,914 ns both through
  shiran and in a direct NVC run. Setting the nominal and data bit timing
  generics in `feature.toml` made the loopback pass across eight transmit
  buffers. This isolates a configuration difference, not its precise cause.
  Both tests reported `CTU CAN FD VIP: Test PASSED` and called `finish`
  at 4,450 ns and 2,115,390 ns respectively.
- GHDL 6.0.0 LLVM: the combined attempt exceeded the external 275 s budget;
  no full-bench verdict. GHDL 6.0.0 mcode analysed and elaborated the bench
  but reported overflow in `timestamp_agent.vhd:178`, `now - last_clk_event`.
  The `time` signal lacked an initial value. In a **temporary copy only**,
  initialising that signal to `0 ns` made `device_id` pass. Loopback then
  reproduced the same default-timing failure and passed with the explicit
  timing. Repeated both passes through shiran with `simulators = ["ghdl"]`
  and `SHIRAN_GHDL` pointing at the mcode executable. This does **not** count
  as a pass on unmodified CTU verification sources. No DUT changes.
- Only these two features were run, not the whole suite. Both tests use
  the same analysis plan. Recompiling all 302 files twice per simulator
  provided the baseline for the [reuse comparison](#shared-analysis-in-shiran).

### lowRISC Ibex: independent SystemVerilog baseline

[Probe and commands](probes/ibex/), commit
`85b41d552f14f17c3ef7e45d49f92fa216289785`. Verilator 5.032 linted and
elaborated `ibex_core` using the core file list plus explicit packages and
include directories. `--MMD` listed 42 project files (24 `rtl/`, 18 vendor).
A separate timed `ibex_alu` simulation passed seven checks covering wrap,
subtraction, XOR, signed/unsigned comparisons and right shifts. No full CPU
execution, instruction suite or shiran SV support is implied.

In a temporary Rust driver, `sv-parser` 0.13.5 `parse_sv` parsed 32 of 33
`rtl/*.sv` files independently with `VERILATOR` and `SYNTHESIS` defined
and the same include directories. `ibex_top_tracing.sv` contains a
conditional `$fatal` requiring `RVFI` globally. Adding `RVFI` to the defines
gave 33/33 syntax successes (25,803 lines), not a verified dependency graph.
Define sets must be part of the scan identity; do not silently add `RVFI`.

## Analysis reuse: edit controls (Linux x86-64)

[Opt-in probe](probes/reuse/edits.py): run `python3 probes/reuse/edits.py nvc`
or substitute `ghdl`, optionally `--exe /path/to/ghdl`. Python is for the
experiment only. Each edit starts from a working VHDL-2008 design in two
libraries. The bench reports 7. Reanalyse **only** the edited file, then
try `-r`, then `-e` and `-r`. Compare with analysing the new selection
into empty libraries and elaborating afresh. Values below are simulated
outputs, not exit statuses. `E` and `R` mean non-zero exits at that stage.

| Change | NVC 1.23.1 run / re-elab | GHDL 6.0.0 LLVM | GHDL 6.0.0 mcode | Clean (all) |
| --- | --- | --- | --- | --- |
| Function in package body | 7 / 8 | 7 / 8 | 8 / 8 | 8 |
| Separately declared architecture | R / 9 | 7 / 9 | 9 / 9 | 9 |
| Constant in package declaration | R / E | 7 / E | R / E | 15 |
| Remove architecture from selection only | 7 / 7 | 7 / 7 | 7 / 7 | E |

An old executable can succeed with an old value. Even a fresh elaboration
can bind a provider that should no longer exist. Never append a changed
plan to a previous library on the strength of the analysis graph alone.
For the copy control, clone the complete analysis directory **before**
elaboration, remove the original, then elaborate A and B with different
generics. Running A/B/A returned 8/12/8 on all three backends. The original
absolute source paths remained valid. This is not a portability test.

Two additional controls started with analysis only and **skipped** all
reanalysis before `-e` and `-r`. Touching the package body without changing
its bytes returned 7 on all three. Changing `return 2` to `return 3` and
restoring the original timestamp (same size and mtime in nanoseconds)
returned **7 on NVC**, despite a fresh elaboration. Both GHDL backends
rejected elaboration. A clean build returned 8 on all three. Neither
timestamps nor simulator-side freshness checks suffice for a cache key.

## Shared analysis in shiran

Implemented in the Rust runner, not just in the probe. During **one**
`shiran test`, group selected jobs by simulator (one resolved executable
each), wall-time limit and ordered `(library, absolute path)` list. The
dialect is fixed at VHDL-2008. Jobs without another consumer need no copy
or hash. For shared plans, compare BLAKE3 content hashes before and after
analysis and again before reuse. A detected change fails that pair rather
than reusing stale libraries. The checks are not an atomic snapshot of the
sources: keep the checkout, launcher and environment stable.

Copy the completed library tree and logs **before** the first elaboration.
Each subsequent consumer gets a private copy, never hard links. Never
publish partial analysis. A failed simulation does not invalidate successful
analysis; neither the elaboration nor the simulation result is reused.
Templates are temporary; each test retains its own logs and artefacts.

### CTU measurement

Linux x86-64, stable Rust 1.100.1, `--release --locked`. Same pinned
[302-file bench and timing settings](probes/ctu/README.md) as above.
Ran `shiran --manifest feature.toml test` once per executable and simulator,
first the original runner, then the sharing implementation. Elapsed wall
seconds for **both** `device_id` and `loopback`, including planning, copies,
elaboration and simulation, measured with Bash `SECONDS`:

| Simulator | Separate analysis | Shared analysis |
| --- | ---: | ---: |
| NVC 1.23.1, `-M 64m -H 256m` | 65 s | 49 s |
| GHDL 6.0.0 mcode, temporary bench fix | 62 s | 53 s |

All four `simulate.log` files matched their respective baselines byte for
byte (`cmp`). This is one comparison, not a general speed estimate. The
mcode run uses `last_clk_event := 0 ns` in the verification model as above;
the DUT is unchanged. No full CTU LLVM benchmark or Windows test here.

Rebuilt with target-only `+crt-static` for `x86_64-unknown-linux-gnu`
(`file`: static PIE; `readelf -d`: no `NEEDED`). Copied the executable
outside the build tree and repeated both pairs through wrappers counting
actual tool stages. Per simulator: **302** `-a` instead of 604, **two**
`-e` and **two** `-r`; both VIP passes and both log comparisons repeated.
There are still 604 `analyse-*.log` files because the logs are copied.

Verification: 17 ordinary tests passed. Both opt-in CLI tests passed with
NVC paired separately with GHDL LLVM and mcode. Five scenarios per tool
shared analysis even after simulation failures. Unix doubles also checked
independent elaborations, retry after analysis failure, source edits, plan
separation and fresh invocations. Nightly formatting check and stable
Clippy with warnings denied passed.

The next step was exact reuse across invocations. Partial rebuilding of
edited plans remains out of scope: the analysis graph alone cannot tell us
when it is safe to evict individual units.

## Persistent VHDL analysis cache

Implemented in the runner, Linux x86-64, stable Rust 1.100.1. No new
runtime tools. `.shiran/cache/v1` holds whole pre-elaboration images,
never pass results or elaborated executables. `test --no-cache` skips
persistent reads, writes and optional configuration probes; it still
shares analysis between compatible tests in the same invocation.

- Hash the simulator and resolved executable path, raw `--version` log
  (including backend lines), shiran version, OS, architecture and sorted
  inherited environment. Hash the analysis argument vectors directly,
  including VHDL standard, ordered libraries and absolute source paths,
  plus source bytes and the wall-time limit. Fields have explicit lengths
  or fixed sizes. No mtime key or reliance on a tool's stale-unit check.
- NVC 1.23.1 `--help` lists the user library directory (absent here) and
  installed libraries. GHDL 6.0.0 `--disp-config --std=08` lists its library
  paths and, for LLVM, a separate `ghdl1-llvm` compiler; the mcode build
  has no separate compiler. Hash the configuration and reported library
  trees and compiler. Unknown layouts fall back to fresh analysis.
- Wrappers can hide other dependencies. Require `SHIRAN_NVC_CACHE_INPUTS`
  or `SHIRAN_GHDL_CACHE_INPUTS` for script launchers, with absolute paths
  to the underlying tool and any extra inputs. Native launchers can also
  use these settings. This is not discovery of arbitrary dynamic libraries,
  hidden configuration files or network inputs. Keep tools and sources
  stable throughout an invocation. Use the bypass when uncertain.
- Publish only after every analysis succeeded and source contents still
  match. Rename a staged sibling directory into place. On a hit, copy to
  a private staging directory, verify a BLAKE3 digest of names and bytes
  bound to the analysis key, and only then make that copy the working
  directory. Never follow links in an image. A failed verification falls
  back to an empty directory and attempts to quarantine the damaged entry.
  The cache must be trusted local output. No authentication, automatic
  eviction or cross-machine portability is claimed.

### Persistent cache checks

Repeated the [CTU stage-count experiment](probes/ctu/README.md) with the
copied static Linux release. A local wrapper around each simulator counted
`-a`, `-e` and `-r` independently. It declared the actual executable via
the cache-input setting and passed through configuration and version
queries. Run `device_id` and `loopback` together, in order: cold cache,
unchanged cache, then `--no-cache`. Wall seconds from Bash `SECONDS` for
each pair, one sample per condition, not a general performance prediction:

| Simulator | Cold | Hit | Bypass |
| --- | ---: | ---: | ---: |
| NVC 1.23.1, `-M 64m -H 256m` | 54 s | 41 s | 51 s |
| GHDL 6.0.0 mcode, same temporary timestamp fix | 56 s | 46 s | 58 s |
| Analysis invocations per simulator | 302 | 0 | 302 |

Every pair produced **two** elaborations, **two** simulations and both
VIP pass reports. For each simulator `cmp` found both `simulate.log` files
identical to cold on the hit and on bypass. No CTU RTL changes; the mcode
result is still not a pass on the unmodified verification model. The full
CTU comparison did not run on LLVM.

- 24 ordinary tests passed, including Unix doubles for same-size/mtime
  edits, launcher, backend banner, environment, extra inputs, library
  contents, order, selection, failed stages, corrupt and linked images,
  concurrent writers and bypass. Three opt-in tests passed with NVC paired
  separately with GHDL LLVM and mcode. A newly added real-tool test changed
  a generic on a cache hit (reported 1 then 2) and dropped an architecture
  without deleting it. Both tools failed just as with the cache bypassed.
- Nightly rustfmt check and stable Clippy with warnings denied passed.
  Target-only `+crt-static`, `x86_64-unknown-linux-gnu`: `file` reported
  static PIE and `readelf -d` showed no `NEEDED` entries. The copied
  executable ran the stepper with waves on NVC and GHDL LLVM: miss, hit,
  miss after a source comment edit, and successful bypass. Windows not
  built or tested.

## Partial rebuilds: one CTU RTL edit (probe only)

Linux x86-64, [pinned CTU register-read smoke](probes/ctu/README.md),
not the 302-file feature suite. In a temporary copy, changed the assignment
to `mr_ctrl_in.version_ver_minor` in `memory_registers.vhd` from
`G_VERSION_MINOR` to `x"5A"`. The `shiran sources` plan was identical
before and after. Both simulators read `0207CAFD` before the edit and
`025ACAFD` after it on **all three** paths below, with successful finish.

| Rebuild | Files analysed | NVC 1.23.1 | GHDL 6.0.0 LLVM |
| --- | ---: | ---: | ---: |
| Clean (also whole-library invalidation here) | 90 | 1.81 s | 10.12 s |
| Changed file and manually traced dependants | 5 | 0.35 s | 1.88 s |
| Restore unchanged prefix through file 66, replay suffix | 24 | 0.78 s | 3.80 s |

One timed sample per cell: copy if needed, one VHDL-2008 analysis command
per file, fresh elaboration and simulation to finish (1 us limit). Direct
simulator calls exclude planning, fingerprinting and initial snapshot
creation. The five-file case copied the entire old pre-elaboration tree
and reanalysed plan positions 67 and 87–90 (`memory_registers`, top, AHB
and APB wrappers, bench). The checkpoint was deliberately placed just
before the edit. Rebuilding the RTL library and its dependent `work`
library covers all 89 + 1 files, so the clean run doubles as that control.

Prefer a verified prefix checkpoint if revisiting this optimisation: it
never retains obsolete units from the suffix. The faster five-file result
does not establish correct invalidation for removals or binding changes.
No partial reuse in the runner; retain exact whole-plan hits for now.

## Vivado RTL builds

Implemented `synth`, `impl` and `build` (`bitstream`) in the Rust CLI,
using embedded non-project Tcl. This is separate from the earlier direct
Vivado IP/BD experiments. No saved XPR, IP generation, software hand-off,
hardware connection or programming. The root manifest supplies the exact
`version -short`; the launcher and loader overrides are environment settings.
The script checks the running release **before** `set_part` and design
inputs. The runner retains merged stdout/stderr as `vivado.log`.

**Compatibility check:** Linux x86-64, Rust stable 1.100.1. Built with
`--release --locked` and target-only `+crt-static` for
`x86_64-unknown-linux-gnu`; `file` reported static PIE, `readelf -d` had
no `NEEDED`. Ran the copied binary in three separate copies of the
[fixture](probes/vivado/shiran.toml) with spaces in their paths, changing
only the release pin and `SHIRAN_VIVADO`. Run `shiran build --target board`
in each copy. The inferred order is `logic_lib.widths`, `logic_lib.divider`,
then `blinky` in the default library. The top generic `bits` bound to 12.
XDC: Y9 clock, W11 output, LVCMOS33, 20 ns period. These are tool inputs,
not board validation.

| `version -short` | Setup / hold slack | Nets with routing errors | Bitstream bytes |
| --- | ---: | ---: | ---: |
| 2021.1_AR76780 | +7.329 / +0.308 ns | 0 | 4,045,674 |
| 2023.1 | +7.329 / +0.308 ns | 0 | 4,045,666 |
| 2025.2 | +7.329 / +0.308 ns | 0 | 4,045,682 |

All three timing summaries reported user constraints met. During synthesis
the 2023.1 and 2025.2 `setupEnv.sh` printed `binary operator expected` for
the space-containing directory. These runs completed, but this does not
establish arbitrary path support. No Windows build or run.

**2023.1 controls** in disposable copies:

- `synth` with no XDC stopped before implementation. With a named top
  library (`devices.blinky`), `impl --profile small` bound 8, reported
  +7.235 / +0.308 ns and produced no bitstream.
- A 2025.2 manifest pin stopped at the release check. An invalid `T22`
  assignment emitted `CRITICAL WARNING: [Common 17-69]` rather than a
  Tcl exception. An early direct probe still wrote a routed checkpoint.
  The CLI now rejects the critical warning at synthesis. A valid pinout
  but 5 ns clock gave −7.267 ns setup slack; the CLI failed at timing,
  retained reports and did not write a bitstream.
- The script checks full routing and routing errors via
  `report_route_status -boolean_check`, then worst max/min path slack.
  Require zero exit, completion record, expected reports and fresh DCP
  and bitstream files with matching headers. These checks do not parse
  the complete archives or prove every timing path was constrained.

Stable Clippy with warnings denied, nightly formatting check, 29 ordinary
tests (including CLI doubles and Tcl quoting) and the three opt-in NVC
1.23.1 / GHDL 6.0.0 LLVM integration tests passed. Vendor tests above
were separate manual CLI runs.

### Timing exception

`impl` and `build` (including the `bitstream` alias) accept an explicit
`--allow-failed-timing-closure` for one run. Check finite setup and hold
values in both Tcl and Rust. Only a negative sign can be excused; keep
all other gates including DRC and the normal Vivado message severities.

CLI controls on Linux, Vivado 2023.1, [divider](probes/vivado/shiran.toml)
with the 20 ns period changed to 5 ns: −7.267 / +0.308 ns both times.
Default `build` failed before bitstream generation. With the flag, the
command wrote `design.bit`, returned zero and warned instead of reporting
`PASS`. Removing the entire W11 assignment with the flag still present
failed bitstream DRC (`NSTD-1`, `UCIO-1`); no bitstream. Hold-only failure,
invalid results and the other runner-side checks also have tool-double
coverage. No attempt was made to run a timing-failing design on hardware.

### Importing a saved Vivado project

Linux, batch Vivado, managed projects created with Tcl. These are
fixtures, not an import of a user's GUI checkout. The
[command](README.md#import-a-vivado-project) needs the original sources
and the release in the XPR product comment. It queries the open project
rather than trying to interpret the rest of the XML.

- On 2025.2 `open_project -read_only` allowed inventory but rejected
  `write_ip_tcl` (Project 1-228). `save_project_as -exclude_run_results`
  into private storage allowed IP and `write_bd_tcl -include_layout`
  exports. A dry run under a path with spaces left the original file
  inventory and contents unchanged, as did a reference import with BD
  products already generated.
- A saved `xczu48dr-fsvg1517-2-e` counter diagram without validation
  or output products reproduced `BD 5-339` at `write_bd_tcl`. This was
  a warning on 2021.1_AR76780 and 2023.1 but **critical** on 2025.2.
  `make_wrapper` triggered validation too late. Validating and saving
  the private diagram **before** Tcl export removed the warning; all
  three copied projects passed `check` and fresh synthesis. A 2025.2
  reference dry run with a PS, VIO and standalone counter also passed.
  Original project and source hashes matched after the probes.
- On the failing 2025.2 fixture, captured stderr contained the complete
  transcript through Vivado exit. Only the final repeated diagnostic
  stopped at the first newline. Keep continuation lines in the summary:
  a disconnected clock control now fails at `bd soc` before export and
  reports `/tick/CLK` on the line after `BD 41-758`.
- `create_ip_run` moved a standalone counter XCI from `DesignSrcs` to
  `BlockSrcs`. Include that IP but do not count its out-of-context runs
  as project alternatives. A 2025.2 fixture with six runs (main pair,
  PS IP pair and counter pair) imported one BD and one standalone IP
  without a multiple-run warning. A separate active `synth_alt` and
  `impl_alt` pair warned about skipping `synth_1` and `impl_1`, retaining
  `ExtraNetDelay_high` for placement. Ignore `STEPS.*.REPORTS` names:
  those include the run name even without design overrides. An XDC
  disabled for implementation left an incomplete candidate, not a
  buildable manifest.
- Vivado marked its own VHDL wrapper `IS_GENERATED=0`. Compare against
  a fresh wrapper, ignoring leading comment headers. In a 2023.1 PS7
  control Vivado reordered a component port after reopening. This was
  conservatively flagged for review. Regenerating the fixture wrapper
  in Vivado before import resolved the difference. Earlier PS7 fixtures
  without external DDR and fixed I/O failed strict synthesis on generated
  pin constraints. With those interfaces external, wrapper-top imports
  synthesised on 2021.1_AR76780 and 2023.1.
- On 2021.1_AR76780, 2023.1 and 2025.2 a VHDL `xczu3eg-sbva484-1-e`
  fixture used an UltraScale+ PS block design, standalone counter IP,
  XDC, `Performance_Explore` and `NoTimingRelaxation`. Moved copy-mode
  projects passed `check` and fresh non-project synthesis with `bits=6`.
  After the report-name fix, repeated imports matched the synthesised
  manifests, source files, constraints and Tcl byte for byte.
- On 2023.1 an exported mixed-language XPR imported in copy mode and
  built through bitstream after moving the original sources and managed
  project aside. It retained manual order, libraries, header search,
  defines, parameters and both XDC files. This does not establish
  equivalence to managed builds, UltraScale+ software support, Windows
  compatibility or operation on a board.

### Standalone IP from exported Tcl

Use one `write_ip_tcl` script per module, not a second VLNV/CONFIG
representation and not an XCI as source. Tested with the [counter
fixture](probes/vivado/ip/shiran.toml). To produce the input, run the
following in a new directory using the **matching** Vivado release:

```tcl
set_part xc7z020clg400-1
file mkdir ./cores
create_ip -name c_counter_binary -vendor xilinx.com -library ip -version 12.0 -module_name tick -dir ./cores
set_property -dict [list CONFIG.Output_Width {12} CONFIG.CE {false}] [get_ips tick]
write_ip_tcl [get_ips tick] tick.tcl
```

The fixture export matches 2023.1 apart from whitespace. The other
releases used their own exports; the release check in the file was **not**
edited. Vivado 2021.1_AR76780 writes `2021.1` in the export, but the root
manifest still has to match `version -short` exactly. In a clean directory,
`set_part` supplies the open in-memory project, so the export's fallback
`create_project` does not run. Source each script in its own procedure
frame because generated variable names depend on module names. Check the
script return value, messages, IP identity, lock state and XCI. Generate
synthesis products; invoke `synth_ip` for out-of-context checkpoints.

On Linux x86-64 the copied static executable built the 12-bit counter
through `design.bit` on 2021.1_AR76780, 2023.1 and 2025.2. All three
had zero routing errors and +10.194 / +0.254 ns setup / hold slack.
Each created its XCI and IP DCP under the private build directory, with
no XPR or changes to the input script. All reported `Timing 38-316`:
the IP's default out-of-context period was 100 ns, not the top's 20 ns.
Check the final implemented design against the real constraints.

2023.1 negative controls: the 2021.1 export, a script returning `1`
without throwing, and a different module name all stopped at `ip tick`
before RTL synthesis. A copy using `GENERATE_SYNTH_CHECKPOINT {0}` passed
`synth`. No claims for repositories outside the installed catalogue,
file-valued parameters, multiple IP per script, IP simulation or BDs.

**GUI probe (experimental).** `ip edit` uses `-mode gui`, replays only
the requested module, then defers `start_ip_gui -ip` until idle. Do not
infer acceptance from this asynchronous call. `shiran_export` explicitly
writes a review candidate; the CLI checks for its completion record and
non-empty file on clean process exit. A fixed `shiran_ip` working-directory
leaf keeps the random session name out of the fallback `create_project`
line (checked on 2023.1). No automatic write-back.

On private Xvfb displays, the 2023.1 and 2025.2 probes observed the
“Re-customize IP” window, dismissed it, then changed the width from 12 to
13 **by Tcl** and called `shiran_export`. This verifies the export path,
not mouse-driven property changes. The originals compared unchanged.
Fresh batch builds with those candidates and a correspondingly widened
VHDL component and signal reproduced width 13 in the new XCI and wrote
bitstreams (+10.026 / +0.254 ns, zero routing errors). The 2021.1
re-customisation window was not confirmed. Dialogue appearance varied;
some automated GUI processes timed out even after printing “Exiting
Vivado”. The GUI probes do not establish reliable clean shutdown, a
confirmed manual edit or cancellation. The fake launcher tests exercise
clean completion, no confirmed export and bad candidate records.

Stable Clippy and nightly rustfmt checks passed, as did 32 ordinary tests
and three opt-in NVC/GHDL tests. The copied x86-64 Linux release was static
PIE with no ELF `NEEDED` entries. Windows and physical hardware untested.

### Standalone IP catalogue and creation

Probed the installed Linux Vivado 2021.1_AR76780, 2023.1 and 2025.2
catalogues for `xc7z020clg400-1`. After `set_part`, even `get_ipdefs`
**without** `-all` returned definitions for other devices, including
`zynq_ultra_ps_e`, as well as IP Integrator-only `util_vector_logic`.
The visible totals were 352, 348 and 376. Checking membership of `HDL`
in `DESIGN_TOOL_CONTEXTS` and the actual part in `SUPPORTED_PARTS`
gave 175, 165 and 171 entries. Full CLI listings matched sorted probe
output. This is an advertised capability, not a check of IP licences,
configuration validity or suitability for synthesis.

Apply any literal search first: expanding part support for hundreds of
definitions can take minutes on 2025.2. Do not use `list_property` on
the first definition to infer the properties of the entire catalogue:
it omitted `SUPPORTED_PARTS` on that release even though the counter
provided it. With the copied static Linux executable, a repeat in paths
containing spaces passed display name and VLNV searches, literal Tcl
metacharacters and both exclusions on all three releases. One earlier
2021.1 invocation aborted with a Boost filesystem error on exit; the
runner reported failure rather than publishing the results.

`start_ip_gui -vlnv` opens the new-IP dialogue, not the editor for a
pre-created instance. On 2023.1, even with `-module_name tick`, accepting
the default name gave `c_counter_binary_0`. Use the actual module name.
Batch controls using the editor Tcl on all three releases rejected a
missing IP, a different definition and two IPs without writing a candidate.

Under Xvfb, a test harness clicked to accept the default Binary Counter
and invoked `shiran_export` by Tcl after creation. The candidates from
the final executable matched the inputs to separate clean `shiran build`
runs byte for byte; the input manifests were unchanged. Each build used
only the matching release's Tcl, a VHDL component adapted for the default
name and width, the example XDCs and a manifest. It regenerated a 16-bit
counter XCI and DCP and wrote a bitstream with zero reported routing
errors and +10.282 / +0.254 ns setup / hold slack, without a saved XPR.

**GUI exit remains unresolved.** Timer-driven exits could crash (2021.1)
or hang. Sending the normal window close request and confirming “Exit
Vivado” still timed out after the export and the “Exiting Vivado” message
on all three releases. The resulting files demonstrate export and replay,
not clean CLI success. The CLI still requires a successful process exit
and explicit export record. No Windows, manual GUI or board tests here.

### Block design reconstruction and layout round trip

This is a separate, smaller test from the AXI GPIO investigation above.
The [fixture](probes/vivado/bd/shiran.toml) targets `xc7z020clg400-1`.
Its PS7 exports DDR and fixed I/O and drives a 12-bit binary counter from
FCLK0. A slice drives `led[0]` from bit 11. There is no GP0 bus or AXI
address map in this test. Ordinary warnings included empty address
queries (`BD 5-699`, `BD 5-700`) and unused IP ports. Do not treat these
PS settings or pin assignments as board data.

`set_part` supplies the in-memory project. Replay `write_bd_tcl` in a
procedure frame. Check its return and require one new `.bd` matching the
name and current nonempty diagram. Validate, save and check for locked IP.
On **2021.1_AR76780, 2023.1 and 2025.2** the release-matched PS7 export
reported `SYNTH_CHECKPOINT_MODE None` (global synthesis) after replay
and validation, before generating products. This is an observation in
the non-project flow, not a setting Shiran needs to force.
Use `generate_target all` and `make_wrapper -top` with
`TARGET_LANGUAGE VHDL`. Read the returned path, not a guessed `.gen`
location. On 2023.1 splitting that value as a Tcl list broke a path
containing spaces. Treat it as a single path, then pass `[list $wrapper]`
to `read_vhdl`.

On x86-64 Linux a copied static PIE (no ELF `NEEDED` entries) ran
`shiran build` on **2021.1_AR76780, 2023.1 and 2025.2**, each with
its own export and matching root pin. The repository contains the
2023.1 `write_bd_tcl -include_layout` output apart from whitespace.
Fresh builds from the three input files, including repeat builds from
paths with spaces, created a BD, VHDL wrapper and bitstream without an
XPR or changes to inputs. The 2023.1 and 2025.2 `setupEnv.sh` launchers
still printed shell warnings on the space-containing paths.

For the GUI control, run `shiran bd edit soc`. With `soc` active,
the commands used after opening it were:

```tcl
set_property CONFIG.PCW_FPGA0_PERIPHERAL_FREQMHZ 75 [get_bd_cells ps]
shiran_export
```

An automated launcher appended these Tcl commands and a delayed exit to
the private GUI driver under Xvfb. Each session returned zero. In each
release, all 11 `preplace` records (ports, instances and net locations)
matched the input. The source was unchanged and the candidate recorded
`PCW_CLK0_FREQ` of 75000000. Each candidate was copied into a new
directory as `soc.tcl`, alongside just the manifest and XDC, and built
again. The following routed results were the same on all three releases:

| Input | FCLK0 period | Setup / hold slack | Routing errors | Bitstream |
| --- | ---: | ---: | ---: | --- |
| Original, 50 MHz | 20.000 ns | +17.401 / +0.308 ns | 0 | yes |
| Candidate, 75 MHz | 13.333 ns | +10.833 / +0.308 ns | 0 | yes |

This verifies a Tcl edit and replay, not a mouse edit, exact visual
identity or reliable GUI shutdown. A preliminary direct 2021.1 session
reported a Java exception on exit after exporting. Xvfb sessions also
printed Fontconfig diagnostics.

Additional 2023.1 controls:

- A 2025.2 script, a wrong diagram name, an extra diagram and an explicit
  `return 4` each failed at `bd soc` before synthesis.
- A separate VHDL top directly instantiating `work.soc_wrapper` and using
  the standalone `tick` IP as a component reached `design.bit` with
  +17.401 / +0.254 ns slack. The top omitted an unused vendor `UNISIM`
  import, which the automatic source planner could not resolve.
- A constant-output diagram followed by `soc` produced both wrappers and
  passed synthesis with `soc_wrapper` as top. The extra script filename
  contained spaces, `$` and brackets. This tests order, not simultaneous
  use of both wrappers. Selecting two copies of the PS7 diagram instead
  produced critical warnings about conflicting generated module
  definitions. The runner rejected the result despite a fresh checkpoint.

The editor and batch runner assume self-contained catalogue designs.
No module-reference support, automated upgrades, hardware hand-off,
software, Windows or physical hardware validation in this slice.

### Creating a block design from scratch (`shiran bd create`)

On Linux Vivado **2021.1_AR76780, 2023.1 and 2025.2**, a copied static
x86-64 executable ran `shiran bd create soc --target board` from a
manifest with `top = "soc_wrapper"`, `sources = []` and no BD entry.
`create_bd_design` made an empty current design and registered its `.bd`
file before the first save. The same `open_bd_design` path as `bd edit`
worked for it. Validation belongs at export, not when opening the blank
diagram.

Under Xvfb, a test launcher appended Tcl to the private GUI driver.
It checked that `soc` was empty, tried and failed to export it, then
added the PS7, 12-bit counter and slice described above, connected the
ports and nets, ran `regenerate_bd_layout` and called `shiran_export`.
All three sessions exited successfully, reported the candidate and left
the manifest unchanged. A separate control switched to a different,
nonempty diagram. Export was rejected on all three releases, and closing
Vivado with status zero but no export did not make the CLI succeed.

Two independent checks used each release's candidate:

- Reopening it via `bd edit` and exporting again retained the 50 MHz
  clock, counter width and all 11 `preplace` records. On 2021.1 two
  instance records swapped order, but their coordinates did not change.
  The comparison ignored record order; Shiran does not rewrite the Tcl.
- A display-free `shiran build` started in a fresh directory with spaces
  in its name containing only `shiran.toml`, `soc.tcl` and `led.xdc`.
  It recreated the BD and VHDL wrapper and produced a bitstream without
  an XPR. Each release reported a 20 ns clock, +17.401 / +0.308 ns
  setup / hold slack and zero routing errors.

These were automated GUI Tcl and batch checks, not manual diagram
editing, a Windows test or physical board validation.

### Fixed XSA hand-off (`shiran export hw`)

The runner now exports a fixed hardware platform from a fresh implementation
of a BD-backed target. This is the XSA side of the Vitis boundary, not an
SDK/HDF or software build. The [PS7 fixture](probes/vivado/bd/shiran.toml)
is unchanged. Use each release's own `write_bd_tcl` export and exact
`version -short` pin, not an edited version guard.

- Direct `write_hw_platform -fixed -include_bit` after routing worked in
  2023.1 and 2025.2. In 2021.1 it rejected the live non-project design
  (Common 17-69). A second process was **not** necessary: `close_project`
  and `open_checkpoint` on this run's `routed.dcp` worked in the same
  process across all three. The runner uses this sequence after routing
  and timing checks. It does not look up a previous implementation.
- `write_hw_platform` runs bit generation itself. With a separate
  `write_bitstream`, the payloads from the synchronisation word onwards
  matched, but timestamps differed. The export path therefore runs bit
  generation once, then copies the bitstream identified by both XML
  references to `design.bit` beside the archive. No ZIP entry chooses
  its own destination. Ordinary
  `build` still uses `write_bitstream` and does not need a block design.
- Check the ZIP, `xsa.xml` fixed flag, both bitstream references,
  `sysdef.xml` release, part and top, and a referenced `.hwh` for a
  selected BD. For PS7 read `ps7_init.c`, `ps7_init.h` and `ps7_init.tcl`
  too. Bound each inspected metadata member to 64 MiB, the bitstream to
  512 MiB. Check the bitstream envelope, top and declared data length,
  not FPGA packet semantics. These checks are not a full XSA parser or
  a substitute for opening the hand-off in the consuming tool.
- All three releases split an internal `.Xil/.../xsa/design.bit` path
  containing spaces (Common 17-165). For such checkouts, change to a
  private temporary directory before opening the checkpoint, copy the
  resulting archive back and return to the retained build directory.
  The workaround does not rename the checkout or modify vendor files.
  A profile containing an unsupported `puts` command in XDC was rejected
  as a critical warning. The passing profile used a `DRIVE 8` constraint.

The copied static x86-64 Linux executable (no ELF `NEEDED` entries)
produced the following results, both with and without spaces in the
checkout path. Each run selected `board` with an extra profile XDC and
an export filename containing spaces, `$` and brackets. No XPR, unchanged
input hashes, zero routing errors, +17.401 / +0.308 ns setup / hold.
An independent `unzip -t` and comparison of the extracted and published
bitstreams passed for each run.

| Vivado | Identical bitstream bytes | Matching XSCT/HSI |
| --- | ---: | --- |
| 2021.1_AR76780 | 4,045,679 | both Cortex-A9 cores |
| 2023.1 | 4,045,671 | both Cortex-A9 cores |
| 2025.2 | 4,045,687 | both Cortex-A9 cores |

Copy just `design.xsa` to an empty directory and run the matching
`xsct -nodisp /path/to/probes/vivado/check_xsa.tcl`. The [probe](probes/vivado/check_xsa.tcl)
checks `ps7_cortexa9_0` and `ps7_cortexa9_1`. Print the processor handles
**before** `hsi close_hw_design`: using them afterwards crashed XSCT in
all three releases. Without `-nodisp`, automatic Xvfb setup left helpers
running in this environment. The headless runs exited cleanly. 2025.2
warns that XSCT is deprecated; it was a compatibility check, not a
Unified platform build. Shiran itself does not invoke XSCT for export.

A 2023.1 control with a handwritten VHDL top, standalone `tick` IP and
`soc` BD passed export (+17.401 / +0.254 ns) and processor discovery.
Removing the LED pin location from the BD-only fixture failed `UCIO-1`
at hand-off even with `--allow-failed-timing-closure`. No bitstream was
published. No board, Windows, non-Zynq platform or legacy HDF tests.

### Standalone platform generation and processor selection

`shiran processors` and `shiran platform bare` each start with a fresh
fixed export, not an XSA found on disk. Tested the [PS7 counter](probes/vivado/bd/shiran.toml)
on x86-64 Linux, regenerating the diagram's Tcl with the matching Vivado
release for 2021.1 and 2025.2. This is **not** the earlier AXI/UART test.
The integrated platform runs used a domain selecting `board` with a `small`
profile adding `DRIVE 8` on the LED. Two clean runs per release used
checkout paths containing spaces and copied static executables without
ELF `NEEDED` entries. The second included additional Unified BSP checks.

| Vivado pin | Vitis interface and reported release | Discovered cores | Platform CPU, first / second run |
| --- | --- | --- | --- |
| 2021.1_AR76780 | XSCT 2021.1 | both A9s | 0 / 0 |
| 2023.1 | XSCT 2023.1.0 | both A9s | 0 / 1 |
| 2025.2 | Unified Python 2025.2 | both A9s | 1 / 0 |

- Discovery alone used the base target, printed `ps7_cortexa9_0` and
  `ps7_cortexa9_1` on each release and generated no XPFM. Classic reads
  HSI cell names before closing the design. Unified filters
  `get_processor_os_list` to standalone: Linux also reports a cluster
  name that is not a selectable individual A9. No XSCT on the Unified
  path. The installed 2025.2 launcher ran directly this time, without
  the earlier test-only free-space helper.
- Use the release *series* to select Vitis. Classic `version` (not
  `version -short`) includes a patch number in 2023.1. Unified supplies
  `RDI_INSTALLVERSION` in its launcher environment. A direct script
  control requesting 2024.2 failed before workspace creation on all three.
  The adapter boundary follows the default interface change at 2023.2;
  intervening releases and other vendor layouts have not been verified.
- In the original classic `setws` flow (superseded below), `xsct -nodisp`
  worked for discovery but platform creation failed here with
  `Channel closed` during Eclipse project import. Automatic
  Xvfb produced exports but left helpers running until the probe timed
  out. Wrapping the classic platform runs in `xvfb-run -a` gave clean
  exits. With a space in the XSA path, Unified failed during SDT generation.
  Use a private temporary directory with a copied XSA for both tools;
  HSI can also unpack `design.bit` and PS initialisation files in place.
- Check the published `board/board.xpfm`, `sw/board.spfm`, domain,
  processor, OS and selected BSP layout, compare `hw/design.xsa` with
  the input and verify the 32-bit ARM FSBL header. An independent `cmp`
  matched all six XSAs and the source/configuration hashes were unchanged.
  The export is staged and renamed under the retained build. The Vitis
  workspace is disposable, not a source or a deliverable.
- After workspace removal, used matching `arm-none-eabi-gcc` with
  `-mcpu=cortex-a9 -mfpu=vfpv3 -mfloat-abi=hard`, the exported headers
  and `-DSDT` for Unified. A relocatable link of a call to
  `Xil_DCacheDisable` changed `nm` output from undefined to defined on
  each release. Classic supplies it in `libxil.a`; Unified requires
  `libxilstandalone.a` as well. This motivated the extra archive check.

**Separate consumer test, not a shiran application command:** copied the
first runs' `board/` trees into fresh repositories and used a small
`main.c` calling `Xil_DCacheDisable`. Simply supplying the XPFM path
failed repository lookup; XSCT `repo -set` configures software repositories,
not platforms. With the parent directory registered via `repo -add-platforms`,
classic `app create -platform board -domain bare` with the empty C template,
`importsources` and `app build` produced ARM ELFs on both releases. On
Unified, used `client.add_platform_repos`, then `create_app_component`
with the copied XPFM, `bare` and `empty_application`, `import_files` and
`build`. This also produced an ARM ELF despite `bsp.yaml` retaining
the original absolute workspace path. That is evidence for using this
built export, not for editing or regenerating its BSP from a moved tree.

No Windows build, SDK/HDF, board execution, custom BSP, boot or programming
test in this slice. The test applications were not run on hardware.

### Classic platform generation without Eclipse

The problem was selecting an IDE workspace with `setws`, not generating
the platform itself. In XSCT 2021.1 and 2023.1, `help platform create`
documents `-out` as an alternative to a workspace. Run `xsct -nodisp`,
omit `setws` and use `platform create -name board -hw $xsa -out [file normalize ws]`.
Keep the same domain, `platform write` and `platform generate` commands.
The `ws` directory is now just a private output root on classic Vitis.

On x86-64 Linux, ran the copied static executable's `shiran platform bare`
from fresh PS7 fixture directories with spaces, with `DISPLAY`,
`WAYLAND_DISPLAY` and `XAUTHORITY` unset. Failing stand-ins at the front
of `PATH` for `Xvfb`, `xlsclients`, `xvfb-run`, `xauth`, `eclipse` and
`vitis` recorded no calls. Both 2021.1 (A9 core 0) and 2023.1 (core 1)
produced an XPFM with the selected CPU, byte-identical hand-off, BSP
and ARM FSBL. Inputs were unchanged. No virtual display is bundled.

XSCT help warns that `-out` prevents use in the Vitis IDE. Do not treat
the output as an editable IDE project. To test **consumption** after
scratch removal, copied each exported `board/` into a new repository and
repeated the independent XSCT application test above. Both builds produced
ARM ELFs defining `Xil_DCacheDisable`. Only that separate `setws` consumer
test used `xvfb-run`, not platform generation. This is not a GUI import
test or evidence of display-free Eclipse application builds.

**Remaining limitation:** no display server does not mean no X11 libraries.
In separate `LD_DEBUG` runs of the classic script on both releases, the
loader showed no Eclipse, JVM or GTK startup, but `rdi_xsct` loaded host
`libX11.so.6`, `libxcb.so.1`, `libXau.so.6` and `libXdmcp.so.6`.
With only `libX11.so.6` shadowed by an empty file on a test-only
`LD_LIBRARY_PATH`, `libxv_commontasks.so` tried to load it and both runs
failed generating the `zynq_fsbl` BSP (`Common 17-217`, `Hsi 55-1980`).
Keep the vendor runtime prerequisites. This was a negative control, not
a minimal distribution test. Windows and other classic releases untested.

### Direct standalone C application builds

The independent IDE consumer above was a compatibility test. `shiran app`
does **not** use `setws`, classic `app create` or Eclipse. It builds the
named platform and obtains the default application linker inputs (see
below), releases the temporary workspace and invokes the vendor ARM GCC
driver against the exported BSP. Neither compilation nor linking needs
the workspace.

On x86-64 Linux, copied the static PIE (no ELF `NEEDED` entries) to a
temporary directory. Ran `app check` in clean checkout paths with spaces,
with `DISPLAY`, `WAYLAND_DISPLAY` and `XAUTHORITY` unset. Used the
[fixture](probes/vivado/bd/shiran.toml), regenerating `soc.tcl` and setting
the corresponding Vivado pin for the other two releases. All used A9 core 0.
Compared input hashes before/after, the hand-off against `board/hw/design.xsa`
and checked the map, `nm`, `readelf` and the first instruction with `objdump`.

| Vivado pin | ARM GCC | Entry `_vector_table` | First branch to `_boot` | `MMUTable` |
| --- | --- | --- | --- | --- |
| 2021.1_AR76780 | 10.2.0 | 0x00100000 | 0x0010012c | 0x00104000 |
| 2023.1 | 12.2.0 | 0x00100000 | 0x0010012c | 0x00104000 |
| 2025.2 | 13.3.0 | 0x00100000 | 0x001000cc | 0x00104000 |

- All three `arm-none-eabi-gcc` launchers report `arm-xilinx-eabi`.
  Use `-mcpu=cortex-a9 -mfpu=vfpv3 -mfloat-abi=hard` at both stages.
  The two C sources reference the project's own header, `Xil_DCacheDisable`
  and `usleep`. Classic links `libxil.a`; Unified also defines `SDT` and
  links `libxilstandalone.a` and `libxiltimer.a`. Group the BSP archives
  with libc, libm and libgcc to resolve references in either direction.
- The initial custom script (since removed) lacked `_stack_end` required
  by the cache code. After supplying the stack bounds, the default GCC
  build ID still put the vectors at `0x00100028`, not the DDR base.
  Disable the note as in classic Vitis and use the vendor's `Xilinx.spec`
  instead of writing a start-file spec. All three maps selected the BSP's
  `xil-crt0`, not GCC's generic `crt0`.
- Independently check the hard-float ELF entry and load segments before
  publication. For this check the DDR bounds come from the BSP, not the part.
  Here `XPAR_PS7_DDR_0_S_AXI_{BASEADDR,HIGHADDR}` on classic and
  `XPAR_PS7_DDR_0_{BASEADDRESS,HIGHADDRESS}` on Unified both described
  `0x00100000..=0x1fffffff`. Reject unknown definitions rather than
  silently assuming these values. Separate direct GCC controls on each
  export linked a minimal `main`, rejected a missing `main` and reported
  DDR overflow for a 512 MiB uninitialised array.

#### Vitis-generated application defaults

The platform's FSBL has its own script; it is not the application's memory
layout. Request the empty C application defaults **only** for `shiran app`:

- Classic 2021.1 and 2023.1: with the current XSA open in `xsct -nodisp`,
  run `hsi generate_app -proc $cpu -os standalone -app empty_application`
  in a separate output directory, without `-compile`. Use its `lscript.ld`
  and `Xilinx.spec` only. Ignore the template BSP and compile against the
  selected platform's published BSP. This uses the same hardware, CPU and
  default standalone OS; revisit the template when adding BSP customisation.
  Using the platform MSS via `-sw` instead produced a warning that HSI
  ignored it. The lower-level linker generator alone needed explicit
  section assignments on these releases.
- Unified 2025.2: `create_app_component` with the freshly built XPFM,
  selected domain and `empty_application` generated `src/lscript.ld`
  without importing or compiling project sources. Use the exported
  domain's `Xilinx.spec`. The component stays in the disposable workspace.
- Repeated the copied-executable Linux matrix above with these defaults.
  Compared both files byte for byte with independent empty application
  outputs: classic `app create` in separate workspaces using `xvfb-run`
  **for reference only**, and a separate Unified component and platform
  export. Both files matched on every release. The headless Shiran builds
  retained the vector, branch and MMU addresses in the table. `nm` showed
  `_STACK_SIZE` and `_HEAP_SIZE` of `0x2000` each, rather than the former
  hard-coded `0x4000`. These are fixture results, not sizes prescribed
  by Shiran. Repeated the missing-main and DDR overflow controls with
  the vendor inputs. Separate script probes also generated the defaults
  for A9 core 1 in a domain named `custom` on all three releases.

After removing the explicit BD checkpoint mode and `-std=gnu11`, repeated
`app check` on all three releases with the copied static Linux executable.
In each temporary fixture, a preprocessor check in `main.c` required
`__STDC_VERSION__` to match the selected ARM GCC's `-dM -E -x c` output
without a `-std` flag. All three reported `201710L` (C17), exported the
hardware and linked with the entry point at `0x00100000`. The runner
does not pin C17.

These are compile, link and inspection results. No board execution, DDR
initialisation, boot image, multicore operation or Windows build was tested.

### Project build settings

**Vivado non-project runs.** On Linux with `xc7z020clg400-1`, `get_runs`
did not enumerate the implicit runs after `set_part`, but `current_run
-synthesis` and `current_run -implementation` returned usable run objects.
The observed `STEPS.*` changes for named strategies matched those in a
separate saved project on each release. Setting `STRATEGY` is not a
substitute for passing arguments to non-project commands. The runner
[translates the differences](src/vivado/runs.tcl), including step enables:
an explicit implementation strategy can enable `phys_opt_design` even
when the directive itself is unchanged. No preset lookup or extra stages
are needed without overrides.

On a fresh in-memory project per strategy the translator resolved all
listed synthesis and implementation presets: 38 on 2021.1_AR76780 and
41 each on 2023.1 and 2025.2. This is catalogue coverage, **not** builds
of every preset or equivalence to all managed-run behaviour. Actual checks:

- Built the [RTL fixture](probes/vivado/shiran.toml) with `--profile small`,
  `Flow_PerfOptimized_high` and `Performance_ExplorePostRoutePhysOpt`.
  Overrode `route_design` with `NoTimingRelaxation`. The log retained
  `-tns_cleanup`, showed both physical optimisation stages and the
  synthesis options beyond `-directive`. All three releases produced a
  bitstream. On 2023.1, an unknown strategy and an unknown routing
  directive separately stopped the build before synthesis.
- Rebuilt the [PS7 fixture](probes/vivado/bd/shiran.toml) with no
  overrides, then with `Flow_AreaOptimized_high`, `Performance_Explore`
  and an explicit `place_design = "Default"` for the mixed application.
  Placement used `Default`, routing retained `Explore` and synthesis
  included `-control_set_opt_threshold 1`. No saved project was required.

**Mixed application.** The temporary fixture added a C++ function called
from C, a global `std::string` and C++17 structured bindings. Compile-time
checks required C11, C++17 and the same two definitions (including a
string with a space) in both languages. The link argument
`-Wl,--defsym=from_linker=25` produced the expected absolute symbol.

G++ moved bare `-lc` and `-lm` outside the archive group, leaving newlib
system calls unresolved on classic. Passing them through `-Wl,` kept them
in the group. With `libstdc++` before libc on Unified 2025.2, newlib
selected a `getentropy` implementation requiring an unresolved
`_getentropy`. Putting `libstdc++` last as in Unified's empty application
template let the next archive scan see the BSP first. No syscall stub or
change to `Xilinx.spec` or `lscript.ld` was needed.

A copied static Linux executable rebuilt the mixed fixture from clean
paths with spaces on all three releases. Verified the XSA against the
exported platform, the link map, the C++ initialiser and linker symbols,
and hard-float ELFs with entry point `0x00100000`. This does not test
startup or C++ runtime behaviour on hardware.

### Zynq-7000 boot assembly

A copied static Linux executable ran `shiran boot service` from source
with release-matched PS7 exports. The [C fixture](probes/vivado/bd/shiran.toml)
on 2023.1 used a checkout with spaces. On 2021.1_AR76780 and 2025.2 a
temporary fragment selected an alternative C++17 application with a
separate data section. Bootgen reported three input images in each case
and 3, 4 and 5 partitions respectively (2023.1, 2021.1, 2025.2).
Bootgen 2023.1 warned about overlapping memory ranges involving the PL
bitstream. No hardware boot was attempted.

Both classic versions returned success for `bootgen -read` on a copy
truncated to 64 KiB. Shiran therefore checks declared ranges against
the file size. It does not parse success messages, reconstruct payloads
or prescribe partition counts, alignment or padding.

### Bootgen overlap warnings

**The two 2023.1 warnings involving `design.bit.0` are false positives
for this plain Zynq-7000 fixture.** Keep the vendor linker scripts and
the order FSBL → bitstream → application. Do not suppress overlap warnings.

Rebuilt `shiran boot service` on Linux with the same C application and
release-matched PS7 exports on 2021.1_AR76780, 2023.1 and 2025.2.
Then ran each Bootgen directly with **identical 2023.1 inputs** to
isolate the tool version. All three produced a byte-for-byte match to
Shiran's 2023.1 `BOOT.BIN`. This comparison is not between independent
Vivado builds. Counts below are memory overlap warnings; all 12 assemblies
exited zero. The variants were temporary BIFs, not new Shiran options.

| Partitions in order | 2021.1 | 2023.1 | 2025.2 |
| --- | ---: | ---: | ---: |
| FSBL, bitstream, application | 0 | 2 | 0 |
| FSBL, bitstream | 0 | 1 | 0 |
| FSBL, application | 0 | 0 | 0 |
| FSBL, application, second copy at the same DDR address | 0 | 1 | 1 |

Three different ranges matter:

- **File offsets.** `bootgen -arch zynq -read BOOT.BIN` reports partition
  offsets and lengths in words. The 2023.1 payloads occupy disjoint byte
  ranges `[0x1700, 0x11708)`, `[0x11740, 0x3ed240)` and
  `[0x3ed240, 0x3f5248)`. Checked all three builds for non-overlapping
  storage and compared the stored CPU data with the ELF load segments.
- **CPU memory.** `readelf -lW` showed disjoint `PT_LOAD` memory ranges
  including zero-filled space. On 2023.1 the FSBL uses on-chip memory
  `[0, 0x13440)` and `[0xffff0000, 0xffffd400)`; the application uses
  DDR `[0x100000, 0x10d840)`.
- **FPGA configuration.** The bitstream header has attribute `0x20`
  (PL), nominal load address zero and length `0x3dbb00` bytes.
  [Bootgen 2023.1](https://github.com/Xilinx/bootgen/blob/xilinx_v2023.1/partitionheadertable.cpp)
  compares that nominal range with both CPU partitions in
  `PartitionHeaderTable::Link`. [2025.2](https://github.com/Xilinx/bootgen/blob/xilinx_v2025.2/common/src/partitionheadertable.cpp)
  excludes PL partitions from this comparison.

Checked the installed `zynq_fsbl` sources and generated ARM ELFs on all
three releases. The FSBL's
[`PartitionMove`](https://github.com/Xilinx/embeddedsw/blob/xilinx_v2023.1/lib/sw_apps/zynq_fsbl/src/image_mover.c)
can read the plain bitstream directly from linear storage. For non-linear
storage it stages the data at `DDR_TEMP_START_ADDR`, here
`[0x100000, 0x4dbb00)`, within the declared DDR. `PcapLoadPartition`
in `pcap.c` sends it to the fabric, not to RAM at address zero, and
waits for transfer and configuration completion. Only then does the FSBL
load the application, so reuse of the start of DDR is intentional.

These checks do not validate a physical boot, fitted DDR, custom loaders
or other partition orders. Neither a successful exit nor silence from
Bootgen rules out a real CPU memory collision, as the duplicate ELF shows.

### Validator review and JTAG probes

The XSA check now follows the agreed `FULL_BIT` and `BIT` references
instead of guessing the archive path or counting `.bit` members. Match a
diagram by the referenced hand-off's `SYSTEMINFO`, not its filename.
BSP files that the export check does not parse need only be non-empty
regular files; the application still reads the DDR definitions it uses.
Fresh Linux `app check` builds passed on 2021.1_AR76780, 2023.1 and
2025.2. The first 2025.2 fixture-generation process terminated abnormally;
a fresh invocation generated the export and completed the build.

On Linux, `get_property DEVICE [get_parts xc7z020clg400-1]` returned
`xc7z020` on all three releases. On 2023.1 and 2025.2, a copied static
runner listed empty loopback hardware servers. `get_hw_targets` without
`-quiet` treated no matches as an error. For the populated cases a
test-only launcher created a Vivado SVF target inside each hardware
session (the virtual target did not persist between sessions) and
blocked the programming command. Each listed the cable, `arm_dap_0`
and `xc7z020_1`. `program --dry-run` rebuilt the RTL fixture with profile
`small`, selected the latter and assigned the bitstream without writing.
The installed 2021.1_AR76780 rejected `cs_server` 2021.1 at connection.
Do not bypass that check.

With hardware commands replaced by Tcl doubles, wildcard, ambiguous,
wrong-silicon and virtual selections made no programming calls. A
simulated write error propagated without retry. These probes do not
establish physical JTAG operation, board compatibility or Windows support.

### ILA/VIO probe generation and Hardware Manager (Linux)

Use the [2023.1 build-only fixture](probes/vivado/ip/debug.toml) to
observe an eight-bit counter with both an ILA and an input-only VIO.
For the release comparison, generate `watcher` (ILA 6.2, probe width 8)
and `panel` (VIO 3.0, one eight-bit input, no outputs) with each
Vivado's `write_ip_tcl`. A temporary variant selected either, both or
neither through Verilog defines and the target IP list. A copied static
x86-64 executable built the variants in paths with spaces.

| Vivado | Both cores: setup / hold (ns) | No cores |
| --- | --- | --- |
| 2021.1_AR76780 | +6.872 / +0.047 | Bitstream, no LTX |
| 2023.1 | +6.852 / +0.060 | Bitstream, no LTX |
| 2025.2 | +7.158 / +0.068 | Bitstream, no LTX |

Each combined build reported zero routing errors and its LTX contained
both `sample` (ILA) and `view` (VIO). A separate 2025.2 VIO-only build
also produced probes. The checked-in example rebuilt on 2023.1. An
initial diagnostic query for the `CORE_TYPE` property failed on the
2023.1 and 2025.2 debug core objects. No such query or LTX parser is
needed: use `get_debug_cores -quiet` after routing and let Vivado write
the file. In a separate 2023.1 PS7 block design with an ILA connected
to the counter, `export hw` wrote the LTX before closing the design;
the published bitstream matched the one inside the XSA.

`debug --build-dir` uses the exact pair from a specified build rather
than finding the most recent output. On all three releases the runner
rejected a mismatched target or profile, a changed LTX, a swapped
bitstream and a missing `debug.txt` without starting Vivado. The 2025.2
LTX substitution used the VIO-only export in the combined build.
The local record is neither authentication nor a check of FPGA state.

For GUI checks a test launcher refused any driver containing
`program_hw_devices`, created an SVF chain on a private loopback server
and checked Vivado's current device and both file properties after
refresh. Under Xvfb on 2023.1 and 2025.2, `debug --build-dir` selected
`xc7z020_1` rather than `arm_dap_0`. Both `PROGRAM.FILE` and
`PROBES.FILE` matched the original build paths. The CLI returned zero
after a scripted close. The enclosing harnesses timed out waiting for
background services. The installed 2021.1_AR76780 again rejected
`cs_server` 2021.1 at connection; the check was not bypassed.

A further 2023.1 `debug` run without `--build-dir` built the ILA-only
variant from scratch and attached its new pair to the virtual device.
With a ten-second idle timeout the test server was gone by the time the
GUI tried to connect. A sixty-second idle timeout and explicit teardown
of the test services let the entire harness exit successfully.

These are file association and virtual selection checks, not live core
discovery, capture, VIO operation, a manual GUI session or a Windows
test. No physical board was used.

## Zynq-7000 QSPI flash selection (Linux)

`program_flash -help` on Vitis 2021.1, 2023.1 and 2025.2 advertises
`-jtagtargets`, `-target_name`, `-url`, `-fsbl`, `-offset`, `-verify`
and single QSPI x1/x2/x4 modes. The later releases explicitly document
a first-device fallback when no target is supplied, and permit an FPGA
or ARM DAP for SoCs. Shiran requires the FPGA row so it can compare the
reported silicon with Vivado's `DEVICE` for the selected part. It passes
the complete target name to the tool, not a numeric chain index. No
cable serial number or processor index is inferred by parsing the name.
The application and FSBL come from the CPU0 boot flow.

On all three releases `-jtagtargets -url tcp:HOST:PORT` returned non-zero
both for a closed loopback port and for a server with no visible cables.
The closed-port diagnostic was a warning. Use the process status, not a
search for `ERROR` or a particular success message.

For positive controls, open a temporary Vivado SVF target on a loopback
`hw_server`, add `arm_dap` and `xc7z020` devices and hold the chain open.
From a second process run `flash-targets`, select the `xc7z020` row and
run `flash service --dry-run` for `qspi-x4-single` at offset zero. Use the
PS7 fixture with a same-release BD export. The copied static Linux runner
built a fresh image and matched the target from a directory containing
spaces with each toolchain. The 2021.1 client used the 2023.1 virtual
server, **not** the incompatible patched 2021.1 Hardware Manager setup.
The 2023.1 and 2025.2 clients used matching servers. The individual checks
passed; the enclosing test harnesses needed stopping after Vivado logged
its exit.

No real programmer received a write request. A recording double checked
the image, classic/Unified FSBL path, target, offset, type, verification
flag and failure without retry. This does not test physical target
selection by the writer, QSPI geometry, erase, programming, read-back,
booting, Windows or legacy SDK. Do not flash the fixture onto a board.

## Standalone BSP overrides on PS7 (Linux)

Used temporary `xc7z020clg400-1` variants of the BD fixture with PS7 UART0
and UART1 enabled, plus TTC0 for the classic boot runs. With no overrides
all three releases generated UART0 for both streams on the two-UART design.
The checked-in fixture does not assume a particular console.

- Classic XSCT: select the application domain, use `bsp config` for the
  requested keys and `bsp write` before platform generation. No `setws` or
  Eclipse required. XSCT can store a missing peripheral name; check the
  selected instance in HSI while the hardware design is open. Let BSP
  generation reject incompatible drivers. A global timer selected as
  `stdout` failed generation on 2023.1. `xil_interrupt` is available on
  2023.1 but was rejected by 2021.1.
- Unified 2025.2: `get_domain`, `get_config` and `set_config` report
  separate `standalone_stdin` and `standalone_stdout` values. However, the
  generated `bspconfig.h` used the input UART for both addresses with
  either split assignment. Changing `stdout` alone and calling
  `regenerate()` did not help. The installed `xilstandalone.cmake` sets
  both addresses from `standalone_stdin`. Shiran supports one effective
  console on Unified rather than editing generated files or overriding
  an omitted stream. Setting both streams to `none` (Unified `None`)
  removed both address definitions. For sleep use the library parameter
  `XILTIMER_sleep_timer`, not the deprecated OS parameter.

A copied static Linux executable ran `boot service` in fresh directories
with spaces. The test application checked the UART addresses at compile
time. The following are observations from the generated headers, not
constants required by Shiran:

| Vivado / Vitis | Input / output | Other settings observed |
|---|---|---|
| 2021.1_AR76780 / 2021.1 | UART0 (omitted) / UART1 | TTC0 counter 1 |
| 2023.1 | UART1 / UART0 | TTC0 counter 0, `XIL_INTERRUPT` |
| 2025.2 | UART1 / UART1 | `XSLEEPTIMER_IS_SCUTIMER` |

All three produced an application ELF and `BOOT.BIN`. Direct adapter
controls rejected an absent UART on all releases, an unsupported sleep
timer on classic and a stdout-only change conflicting with the default
stdin on Unified. No board execution, serial traffic, timer operation,
interrupt delivery, Windows or legacy SDK was tested.
