# shiran

`shiran` plans VHDL-2008, Verilog and SystemVerilog compilation,
runs testbenches on NVC, GHDL and XSim,
builds mixed-language RTL, IP and block designs with Vivado, and builds standalone
Zynq-7000 platforms, C/C++ applications and boot images with Vitis and
Bootgen. Separate commands support JTAG discovery and experimental
volatile FPGA programming. Planning and NVC/GHDL simulation do not
require Vivado or Vitis.
No VUnit or system Python is needed.

The [user manual](docs/README.md) includes tutorials for simulation, hardware
builds, Vivado import and export, and Zynq software, followed by command and
configuration references. On GitHub Pages, select your release in the manual
header or choose **Dev** for `master`. The site opens at the latest stable
release, or the development manual if there isn't a stable release yet.
For offline use, download `shiran.html` or `shiran.pdf` from your GitHub
Release. See [MANIFEST.md](MANIFEST.md) for the schema design and its current
limits.

## Try it

From the repository root, with stable Rust installed:

```sh
cargo +stable build --locked
target/debug/shiran --manifest probes/sim/shiran.toml sources
target/debug/shiran --manifest probes/sim/shiran.toml test --simulator nvc
target/debug/shiran --manifest probes/deps/shiran.toml test --waves
```

`sources` needs no simulator. The last command requires **both** NVC
and GHDL. Install the selected tools on `PATH`, use the
[machine settings](#local-toolchains), or set `SHIRAN_NVC` and
`SHIRAN_GHDL` to absolute executable paths. The runner
prints the resolved paths and versions. It never substitutes another tool.

Shiran is licensed under the [Mozilla Public License 2.0](LICENSE).
`shiran licences` prints Shiran's licence identifier, third-party notices
and a link to the exact parser source. `licence`, `license` and `licenses`
are aliases.
No manifest, network connection or sidecar files are needed to print them.

For a larger opt-in test, [run CTU CAN FD](probes/ctu/README.md) on a
pinned external checkout. The [Ibex probe](probes/ibex/README.md) uses
Verilator directly, not shiran.

## Local toolchains

Put installation paths and Vivado workarounds in **one per-user file** to
reuse them across projects, including when importing an XPR before you have
a Shiran manifest:

- Linux: `$XDG_CONFIG_HOME/shiran/config.toml`, or
  `~/.config/shiran/config.toml` if `XDG_CONFIG_HOME` is unset, empty or
  relative.
- Windows: `%APPDATA%\shiran\config.toml`.

For checkout-specific settings, use **`shiran.local.toml`** beside the
root manifest (beside the saved `.xpr` for `import xpr`). Add it to your
project's `.gitignore`. Both files are optional, use the same format and
are never created or rewritten by Shiran. The release pin and design
settings stay in the tracked manifest.

```toml
# Example per-user config.toml
[vivado."2023.1"]
path = "/opt/Xilinx/Vivado/2023.1"
# Optional if Vitis is beside Vivado:
vitis = "/opt/Xilinx/Vitis/2023.1"

[vivado."2025.2"]
path = "/opt/AMD/2025.2/Vivado"
# Only if this installation needs a workaround:
# env.LIBRARY_PATH = "/path/to/startup/objects"

[simulators]
nvc = "/usr/local/bin/nvc"
ghdl = "/usr/local/bin/ghdl"
```

Shiran resolves each path and environment variable separately. A checkout
can override just one variable while inheriting the installation path and
other workarounds for the same release:

```toml
# shiran.local.toml
[vivado."2025.2".env]
LIBRARY_PATH = "/path/to/alternative/startup/objects"
```

- Use absolute **installation directories** containing `bin` for Vivado
  and Vitis, and absolute **executable paths** for NVC and GHDL.
  Match the exact release key, including any suffix, e.g. `2021.1_AR76780`.
- An explicit `SHIRAN_*` launcher override wins, then the checkout
  setting, then the per-user setting, then `PATH`. For Vitis, Shiran
  looks beside the selected Vivado before trying `PATH` (both
  `Vivado/RELEASE` and `RELEASE/Vivado` layouts).
  An explicit broken choice fails rather than falling back. XSim, Bootgen,
  Program Flash and ARM drivers retain their installation-relative lookup
  rules. `upgrade` selects the old and new entries independently.
- You can set `env` without specifying `path`. Values are literal strings,
  not shell commands. They override inherited variables for that release's
  vendor children, including software tools, not for Shiran, NVC or GHDL.
  `SHIRAN_*` names are reserved. Only use
  trusted files: either can select executables and change their environment.
  `SHIRAN_VIVADO_LD_PRELOAD` and `SHIRAN_VIVADO_LD_LIBRARY_PATH` override
  the corresponding `env` entries for Vivado itself.
- `--manifest` resolves the checkout file beside the actual root manifest,
  even for differently named manifests. Fragments, dependencies and the
  caller's working directory do not supply additional settings.
  `sources`, `check`, `plan` and `tools discover` ignore both files.
- Use `--no-global-config` to skip the per-user file, even if it is
  malformed. Checkout settings and explicit environment overrides still apply.

```sh
shiran tools discover              # no project needed
shiran tools discover /opt/Xilinx  # give one or more installation roots
shiran tools list                  # configured releases and resolved launchers
shiran doctor                      # check the project, then probe its tools
shiran --no-global-config doctor   # compare without per-user defaults
```

`discover` lists candidate executables on `PATH` and under common or
specified installation roots. It does not execute candidates, infer a
version from a directory name, write configuration or select a default.
`list` shows paths without launching anything; unavailable optional tools
are informational. `list` and `doctor` identify the sources of the
settings they report. They show environment names, not their values.

`doctor` runs the root project checks and probes the required tools, not
every configured installation. It checks simulator banners,
the exact Vivado version, required XSim launchers, the Vitis interpreter
and series, the ARM drivers and Bootgen as applicable. It uses temporary
storage and retains diagnostic logs on probe failure. It does not build,
test licence checkout, connect to a board or verify hardware drivers.

### Missing Vivado libraries on Linux

If Vivado needs a few shared libraries, use `library_files` in either
machine settings file instead of adding a whole system directory to
`LD_LIBRARY_PATH`. For example, in `~/.config/shiran/config.toml`:

```toml
[vivado."2025.2"]
library_files = [
    "/opt/compat/lib/libexample.so.1",
    { source = "/opt/compat/lib/libother.so.2.7", target = "libother.so.2" },
]
```

A plain path keeps its filename. The second entry exposes the file only
under the specified link name. Sources must be absolute paths to regular
files (existing symlinks to files are fine). Each target must be a unique,
non-empty filename, not `.` or `..`, with no `/` or `\`. Only alias
libraries you know are ABI-compatible: renaming a link does not change
the library. A checkout list replaces the per-user list for that release;
use `library_files = []` to disable it.

Shiran creates the symlinks in a private temporary directory and prepends
it to Vivado's effective `LD_LIBRARY_PATH`, including when importing an
XPR. This preserves the path selected by `SHIRAN_VIVADO_LD_LIBRARY_PATH`,
`env.LD_LIBRARY_PATH` or the inherited environment, in that order. It
affects Vivado and its children, not the parent shell or other tools
started separately by Shiran. Shiran removes the directory on normal
return or failure. `tools list` shows the mappings without creating links;
`doctor` checks them when it probes Vivado.

## Project file

Place `shiran.toml` in the project root. For example, with the three VHDL
files in [probes/sim](probes/sim/):

```toml
schema = 1
name = "stepper"

[simulation]
simulators = ["nvc", "ghdl"]
simulation_time = "100 ns"
wall_time = "30 s"
delta_cycles = 10000

[set.counter]
language = "vhdl-2008"
library = "logic_lib"
files = ["stepper.vhd", "step_pkg.vhd"]

[set.bench]
library = "bench"
files = ["*_tb.vhd"]

[test.vhdl]
sources = ["@bench", { set = "counter" }]
top = "bench.stepper_tb"
generics = { scenario = 0 }
```

Run `shiran sources --test vhdl` in that directory. Although the bench
appears first in the manifest, the planner puts its prerequisites first:

```text
1   logic_lib   step_pkg.vhd
2   logic_lib   stepper.vhd
3   bench       stepper_tb.vhd
```

- Use paths, `*` and `**` globs or set references in `sources`. `@counter`
  means `{ set = "counter" }`. Within a set, `files` accepts paths and globs.
  The default library is `work`. Shiran infers VHDL-2008 from `.vhd` and
  `.vhdl`, Verilog from `.v` and SystemVerilog from `.sv`. Override this
  for a set with `language = "vhdl-2008"`, `"verilog-2001"` or
  `"systemverilog"`. Use Verilog-family inputs in [Vivado hardware
  targets](#verilog-and-systemverilog-rtl) and [XSim tests](#xsim).
  NVC and GHDL still require VHDL-only tests.
- To split a project, add `include = ["config/tests.toml"]` above the first
  table. Move whole sections, not individual fields. Fragment paths and
  source paths stay relative to the project root.
- With `[dependencies]` and `common = { path = "../common" }`, reference a
  neighbouring project's set as `@common:types` or
  `{ project = "common", set = "types" }`. Its paths resolve from its own
  `shiran.toml`. No implicit imports or downloads.
- `sources` also accepts `--target NAME` for a hardware target.
  Omit the selector when there is just one test or target. The command
  checks analysis dependencies, not bindings or synthesis. Use
  `order = "explicit"` on one test or target to bypass HDL parsing and
  graph checks; globs still expand in sorted order.

## Inspect a project without tools

Use `check` to catch errors across a project, `plan` to review one
selection, or `sources` for just the handwritten HDL order. For example,
from the repository root:

```sh
shiran --manifest probes/vivado/shiran.toml check
shiran --manifest probes/vivado/shiran.toml plan --target board --profile small
shiran --manifest probes/sim/shiran.toml plan --test vhdl --simulator ghdl
shiran --manifest probes/vivado/bd/shiran.toml plan --boot service
```

The divider plan shows `bits=8` rather than the base `bits=12` and lists
`pins.xdc` before `clock.xdc`. The boot plan follows `service` through
application `check` and domain `bare` to hardware target `board`.

- `check` expands root source sets (including library-only sets), plans
  each base target and its enabled profiles, checks the full test matrix
  and resolves all root domains, applications and boot images. It stops
  at the first error. It does not import a dependency's own tests or
  targets, or apply disabled profiles or unselected Tcl exports.
- `plan --target NAME [--profile NAME]` shows the pin, part, top, IP and
  block designs, HDL order and preprocessing settings, effective
  parameters, ordered XDC and requested strategies and directives. A
  target without XDC can still be synthesised. Software selections
  require a constrained block design for the hand-off.
- `plan --test NAME [--simulator NAME]` shows the selected simulators,
  limits, overrides, plusargs and HDL inputs after applying test defaults.
  Omit the selector for a project with just one target or test.
- `plan --domain NAME`, `plan --app NAME` and `plan --boot NAME` show
  the selected chain, including the Vitis interface, processor, BSP
  overrides and, for an application, ordered sources and driver arguments.
  The domain selects the hardware profile. Unrelated plans are not
  expanded, but all manifests and fragments must load successfully.

None of these commands looks up executables, runs Tcl, contacts hardware
or creates `.shiran`. Automatic Verilog/SystemVerilog planning briefly
uses an empty temporary directory to isolate header lookup. A successful
check does **not** establish tool availability, validate vendor presets
or peripherals, elaborate the design, compile C/C++ or prove timing.
Omitted vendor settings stay at their tool defaults.

## Building RTL with Vivado

The [divider example](probes/vivado/shiran.toml) targets `xc7z020clg400-1`.
Its pins and 20 ns test constraint exercise the tool, **not a board**.
Do not use the example to programme hardware. The following commands
are independent: run just `build` for a bitstream.

```sh
# With shiran and the pinned Vivado on PATH, from the example directory:
cd probes/vivado
shiran sources --target board
shiran synth
shiran impl --profile small
shiran build --target board
```

| Command | Last output |
| --- | --- |
| `synth` | `synth.dcp`, `synth-utilisation.rpt` |
| `impl` | Also `routed.dcp`, `route.rpt`, `timing.rpt`, `utilisation.rpt` and `slack.txt` |
| `build` (alias `bitstream`) | Also `design.bit` |
| `export hw` | Implementation outputs, `design.xsa` and its exact `design.bit` |

When the routed design contains debug cores, `build` and `export hw`
also write `design.ltx` and `debug.txt` beside `design.bit`. See
[Hardware Manager](#hardware-manager-for-ila-and-vio-experimental).

Each command runs its prerequisites from source in a fresh
`.shiran/build-*/` next to the root manifest. It prints that directory
and retains `build.tcl` and the full `vivado.log` even on tool failure.
No saved project, simulation cache, GUI, board connection or programming
step is involved. Only run trusted projects: XDC, IP and block design
scripts are executable Tcl.

By default, Shiran shows Vivado stage progress, timing, critical warnings
and errors, and counts ordinary warnings instead of printing each one.
Use `shiran -v build` or `shiran build --verbose` to stream the full
Vivado output to stderr. This changes only the console display, not the
saved logs, failure checks or output from other tools.

- Pin `vivado = "2023.1"` at the root, matching Vivado's `version -short`
  **exactly**, including any patch suffix such as `2021.1_AR76780`.
  Set `SHIRAN_VIVADO` to the absolute launcher path to override local settings and `PATH`.
  A mismatch stops before loading the design. On Linux, optional
  `SHIRAN_VIVADO_LD_PRELOAD` and `SHIRAN_VIVADO_LD_LIBRARY_PATH` set the
  corresponding loader variables for the child only. Keep these and
  licence settings local to the machine.
- A `[target.NAME]` needs `part`, `top` and `sources`. Select `--target NAME`
  if there are several targets. Tests do not affect this choice. Source
  ordering and set expansion work as for `sources`; `work` maps to
  `xil_defaultlib`. Use `library.entity` or `library.Module` for a named library.
- `constraints` lists relative `.xdc` paths in read order. Synthesis alone
  can omit them. `impl` and `build` require XDC and constrained setup and
  hold paths. Incomplete routing, negative worst setup or hold slack,
  Vivado errors and critical warnings fail the command. Check the timing
  report for unconstrained interfaces; passing is not board sign-off.
- `parameters` supplies integer or boolean VHDL generics or module
  parameters on the top. A target can allow `profiles = ["small"]`.
  With `--profile small`, `[profile.small]` overrides parameters by name
  and appends constraints in declaration order. There is no implicit profile.
  For a VHDL entity in automatic order, Shiran checks both the target and
  selected profile against the top's declared value generics before starting
  Vivado. `BITS` and `bits` refer to the same generic; `BITZ` fails if
  undeclared. This check does not apply to `order = "explicit"`, VHDL
  configuration tops or generated block-design wrappers. Check those
  bindings in `vivado.log`.
- The runner accepts VHDL-2008, Verilog and SystemVerilog RTL, standalone
  Vivado catalogue IP and self-contained block designs. Legacy SDK hand-off
  is not supported yet. A Vivado session has a 12-hour wall limit.

### Review a Vivado release upgrade

Ordinary commands never migrate a project. **Leave the original pin in
place** and select the two installations locally. For example, with a
`2023.1` project:

```sh
export SHIRAN_VIVADO=/path/to/2023.1/bin/vivado
export SHIRAN_VIVADO_UPGRADE=/path/to/2025.2/bin/vivado
shiran upgrade --vivado 2025.2 --target board
```

Both launcher overrides take absolute paths and independently default to
`PATH`. The requested `year.release` series must be newer. Each tool must
match its exact release string, including any hotfix suffix. Select one
target (`--target` is optional if there is only one) and optionally one
`--profile` for the synthesis check.

1. The pinned Vivado recreates the selected standalone IP and block designs
   from their original Tcl. Shiran copies the native trees, including
   child XCIs and saved diagram layout. It never edits Tcl version guards.
2. The new Vivado opens the copies, reports IP status, runs `upgrade_ip`
   on locked IP, checks for remaining locks, validates each diagram and
   exports new Tcl with `write_ip_tcl` and `write_bd_tcl -include_layout`.
   See `migration/before.rpt`, `migration/after.rpt` and `migration/vivado.log`
   in the printed `.shiran/upgrade-*/` directory. A project path containing
   spaces or Tcl metacharacters needs a simple temporary path (`TMPDIR` or
   `TEMP`) for the native copies.
3. Shiran removes the temporary copies and runs **fresh non-project
   synthesis** with the new release, the candidate scripts, the selected
   HDL, constraints and settings. RTL-only targets skip steps 1 and 2 and
   need only the new installation. A critical migration warning blocks
   publication even if synthesis succeeds.

On success compare `review/ip/NAME.tcl` and `review/bd/NAME.tcl` with the
original paths printed by Shiran. **Nothing is applied automatically.**
Check the reports, IP configuration, interfaces, addresses and layout.
The pin is project-wide: check all affected targets before replacing
scripts and changing `vivado` together. Rerun tests and full builds under
the new pin, including software where applicable. Synthesis alone does not
verify timing, behaviour or software compatibility. Only use trusted,
self-contained exports, as for a normal build.

### Import a Vivado project

Start with a **saved, trusted** GUI project and its sources, not just the
`.xpr` file. Save your edits and close Vivado first. No existing Shiran
manifest is needed. For example, to try a design alongside the original:

```sh
shiran import xpr vivado/design.xpr --reference-sources --dry-run
shiran import xpr vivado/design.xpr --reference-sources --output trial
shiran --manifest trial/shiran.toml plan --target design
shiran --manifest trial/shiran.toml synth
```

**Choose exactly one source mode**, even for a dry run. There is no default.

- `--reference-sources` uses relative paths back to the original HDL,
  include directories and XDC. Changes there affect both projects. Keep
  referenced sources, including any under `.srcs`, in place.
- `--copy-sources` copies the selected files under `inputs/`, preserving
  their relative layout. For example:
  `shiran import xpr vivado/design.xpr --copy-sources --output migrated`.
  Verilog headers follow the same literal-include restrictions as XPR
  export below. This is not a recursive copy of the project or an archive
  of arbitrary external files.

`--dry-run` lists the selection and checks a temporary candidate without
publishing it. Otherwise `--output` must be a **new directory** under an
existing parent. Both modes run the Vivado release named in the XPR header
(`SHIRAN_VIVADO`, `shiran.local.toml` beside the XPR, the
[per-user configuration](#local-toolchains), or `PATH`). Shiran
opens the original read-only and uses a private project copy for IP and
block-design export. Even in a dry run, it validates and saves each block
design **in the copy** before exporting Tcl. It does not run synthesis,
upgrade IP or write back to the original project.

For the full Vivado transcript during import, add `--verbose`, for example
`shiran import xpr vivado/design.xpr --reference-sources --dry-run --verbose`.
Shiran removes the private project after success, failure or Ctrl+C.
On a Vivado or inventory failure, a non-empty tool log is saved as
`.shiran/import-*.log` in the **current directory**, even for a dry run.
On Linux, `SIGTERM` and `SIGHUP` also request cleanup. A forced kill
(`SIGKILL`) or power loss can still leave temporary files behind. Shiran
does not sweep other import directories, which may belong to active runs.

**Multiple run pairs are unsupported.** Only the active implementation
run and its active synthesis parent become a target. Shiran warns and
names other project runs it skips. Out-of-context IP and block-design
runs do not count as extra project runs. If the active runs do not match,
select a consistent pair in Vivado and save before retrying.

Review the generated `shiran.toml`, `ip/*.tcl` and `bd/*.tcl`. These are a
one-time snapshot, not a link to GUI settings. The importer checks the
hardware plan, not equivalence to managed synthesis. In particular:

- The target uses the part, top, libraries, synthesis sources, supported
  parameters, include paths, defines, ordered XDC, strategies and supported
  step directives. Shiran reads VHDL as VHDL-2008. Check the bindings,
  constraints and timing of a fresh build before switching over.
- Only self-contained catalogue IP and block designs are supported.
  Generated products are not source inputs. A matching generated VHDL
  wrapper is regenerated; a differing wrapper needs review, even if the
  difference is only vendor port ordering.
- This imports **hardware**, not simulation filesets, software, board
  presets or previous results. Check for files referenced from XDC, IP,
  memory initialisation or other commands. Not every dependency or project
  setting can be detected.
- Detected gaps such as scoped constraints, custom IP repositories,
  run hooks or unsupported parameter values require manual review. An
  incomplete import exits non-zero and, unless dry-running, writes
  `REVIEW.txt` and **`shiran.toml.incomplete`** instead of an active
  manifest. Resolve the issues before renaming it and running `shiran check`.

### Share a standalone Vivado project

```sh
# From the repository root, with Vivado 2023.1 selected:
shiran --manifest probes/vivado/mixed.toml export xpr --target mixed --profile small --output delivery
shiran --manifest probes/vivado/bd/shiran.toml export xpr --zip --output zynq.zip
```

Send the **whole directory or ZIP**, not just the `.xpr`. Unzip first,
open `design.xpr` with the matching Vivado release, then use **Generate
Bitstream**. The recipient needs the part support, catalogue IP and
licences for the design, but not Shiran or the original checkout. Use
a short, simple extraction path to avoid vendor launcher path issues.

- `--output` names a **new** directory, or the archive file with `--zip`,
  relative to your current directory. Existing destinations are refused.
  Omit it to get `project/design.xpr` or `design.zip` under the fresh
  `.shiran/build-*/` directory. Source globs skip `.shiran/`; keep custom
  output folders outside your source globs.
- The project uses the selected part, top, libraries, HDL order, XDC order,
  profile overrides, defines, include paths, strategies and directives.
  Handwritten files are copied under `inputs/`. Vivado recreates the
  selected catalogue IP and diagrams in the project; generated VHDL
  wrappers are copied out of the regenerable products. The project uses
  manual compile order. Preserve it when adding sources in Vivado.
- Use literal relative Verilog includes under the declared include
  directories or beside the sources. The exporter collects nested headers,
  including empty, conditional and shadowed candidates. Review the contents
  before sharing. Macro include names, absolute paths, `..`, backslashes,
  linked headers and unresolved include names (even in conditional code)
  are not supported. Keep XDC and exported Tcl self-contained. External
  files referenced by commands, memory initialisation data, custom IP
  repositories, testbenches and software are not collected automatically.
- Shiran reopens the staged project in a different folder and checks its
  source references before delivery. It **does not run synthesis or check
  timing**. A target without XDC can be exported but may not be ready to
  implement. Vivado may retain old paths as metadata, recreate caches and
  report missing output directories when moved. Managed runs use Vivado
  defaults where unspecified and need not match non-project results
  byte for byte. Normal builds still run without an XPR. Changes in the
  delivered project are not written back to the manifest or sources.

### Verilog and SystemVerilog RTL

The [mixed example](probes/vivado/mixed.toml) uses the same test constraints
as the VHDL divider above. Run from the repository root with Vivado 2023.1:

```sh
shiran --manifest probes/vivado/mixed.toml sources --target mixed
shiran --manifest probes/vivado/mixed.toml synth --target verilog
shiran --manifest probes/vivado/mixed.toml impl --target reverse
shiran --manifest probes/vivado/mixed.toml build --target mixed --profile small
```

`mixed` has a SystemVerilog top, a package with an included header, a
VHDL divider and a Verilog output register. `reverse` uses a VHDL component
to instantiate a Verilog counter. Use a component, not a direct VHDL
`entity` instantiation, for a Verilog module. Vivado resolves the bindings.
Keep an SV package and its users in the same logical library for synthesis.

- Module and parameter names are **case sensitive**, including profile
  keys. VHDL names fold case. In automatic order, Shiran checks module
  parameter names against the parsed top because Vivado can silently
  ignore an unknown name. With `order = "explicit"`, no HDL is parsed;
  mixed tops and parameter names pass through as written. Check bindings
  in `vivado.log`.
- Set `defines` (e.g. `["USE_OFFSET", "OFFSET=1"]`) and `include_dirs`
  on the source set. Vivado accepts them for the whole synthesis run.
  **All selected Verilog and SystemVerilog inputs must have the same
  lists**, including search order. A loose file has empty lists. Shiran
  rejects a mismatch rather than making a macro or header visible to
  another set. VHDL inputs do not need these settings.
- Automatic target planning sees Vivado's `SYNTHESIS` macro; test planning
  does not add it. Shiran requests single-file compilation units (`-sfcu`)
  for multiple SystemVerilog inputs. This does **not** isolate Verilog-2001
  macros. Avoid relying on directives carrying between files; use headers
  or set options. Vivado may warn about `-sfcu` on Verilog inputs.
- On Unix, literal backslashes in HDL paths and include directories are
  rejected: Vivado can reinterpret them as directory separators.

### Vivado run settings

These optional settings belong to the hardware target. They also apply
when a domain selects that target. For example, to use a named strategy
but change its routing directive:

```toml
[target.board.runs]
synthesis_strategy = "Flow_PerfOptimized_high"
implementation_strategy = "Performance_Explore"

[target.board.runs.directives]
route_design = "NoTimingRelaxation"
```

- Use exact names from the pinned release. A strategy selects a set of
  options; a directive replaces only the named step's directive. You can
  also set a directive by itself, e.g. `place_design = "Explore"`.
- Directive keys are `synth_design`, `opt_design`, `place_design`,
  `phys_opt_design`, `route_design` and `post_route_phys_opt_design`.
  Specifying either physical optimisation directive enables that step.
  `synth` stops before implementation and does not resolve its presets.
- Without settings, the non-project flow still runs synthesis, optimisation,
  placement and routing without forcing strategies or directives. Selecting
  an implementation strategy can also enable power or physical optimisation.
  The runner reads the strategy from Vivado's in-memory run, then passes
  the corresponding options to non-project commands. It rejects unknown
  names and changes it cannot translate, rather than substituting defaults.
  The log shows the selected strategies and actual step arguments.

### Exceptional timing failures

`impl`, `build` (including `bitstream`), `export hw`, `processors`,
`platform`, `app` and `boot` accept
`--allow-failed-timing-closure` for **negative measured setup or hold
slack only**, for that invocation. If used, the exception is logged and the command
finishes with a warning rather than `PASS`. An otherwise successful command
returns zero. The bitstream may not work at the specified clock rate.

The flag does not skip timing analysis or waive missing or non-finite
slack, routing errors, critical warnings, pin or I/O standard checks,
or any other Vivado error. There is no persistent manifest switch.

### Standalone IP

Track **one `write_ip_tcl` export per module**. The catalogue version
and parameter values live in the export, not a second table of settings.
To find a new IP for a hardware target and open its customisation
dialogue, start with the root manifest and target, **before** adding an
`[ip]` entry. No saved Vivado project or working RTL is needed.

```sh
shiran ip list --target board
shiran ip list counter --target board
shiran ip create xilinx.com:ip:c_counter_binary:12.0 --target board
```

`ip list` runs the pinned Vivado in batch mode. It prints sorted,
tab-separated **VLNV** (`vendor:library:name:version`) and display name
pairs to stdout. The optional filter is a case-insensitive literal
substring of either field. An empty result is not an error. Filtering
before Vivado expands part support can be much faster than listing
everything. Only visible definitions advertising HDL support for the
target part qualify; this is not a licence or synthesis check.

`ip create` is **experimental** and requires a display. Copy the exact
VLNV from the list. In Vivado:

1. Choose the component name in the dialogue, e.g. `tick`. For the
   counter example below, set the output width to 12. Accept the
   dialogue; you can skip generating output products.
2. Run `shiran_export` in the Tcl Console. It requires one unlocked IP
   of the requested type and writes `candidate.tcl` to the printed
   `.shiran/edit-*/shiran_ip/` directory. Close Vivado normally.
3. Review the candidate and copy it to your project, e.g. `tick.tcl`.
   Add the exact module name to the manifest as below and run a fresh
   `shiran build`. Neither the manifest nor an existing script is
   updated automatically.

If `tick` is already configured in the pinned Vivado, you can instead
export it to a new file from its Tcl Console:

```tcl
write_ip_tcl [get_ips tick] tick.tcl
```

Reference it from the [counter example](probes/vivado/ip/shiran.toml):

```toml
[ip.tick]
script = "tick.tcl"

[target.board]
part = "xc7z020clg400-1"
top = "counter"
sources = ["counter.vhd"]
ip = ["tick"]
constraints = ["../pins.xdc", "../clock.xdc"]
```

Run `shiran build` in `probes/vivado/ip` with Vivado 2023.1. As with
the divider, these are test constraints, not a board pinout. The VHDL
uses a component declaration for `tick`. `shiran sources` lists only
the handwritten VHDL; it does not run Tcl or enumerate generated files.

The script path is relative to the root manifest, even in a fragment.
Use a basic VHDL identifier matching the exported module name exactly.
The runner replays only the selected scripts, in target order, before
reading the HDL. It checks that each creates the expected unlocked IP
and regenerates synthesis products in the private build directory.
Do not track generated XCI files, checkpoints or a Vivado workspace.

Use **trusted, self-contained exports** from the pinned release. Like
XDC, they execute as Tcl, not in a sandbox. Review them for absolute
paths and external files such as memory initialisation data. Shiran
does not collect or relocate these, supply custom IP repositories or
provide vendor simulation models. To change releases, use the separate
[upgrade workflow](#review-a-vivado-release-upgrade).

### Re-customising IP (experimental)

The batch build does not depend on the editor. For both `ip create` and
`ip edit`, virtual-display tests found that GUI shutdown could hang or
crash even after a successful export. The CLI requires a clean exit;
keep the printed session directory and check `editor.log` and any
candidate there. If the editor stage was reached but no dialogue
appeared, retry `show_editor` from the Tcl Console.

1. Run `shiran ip edit tick --target board` on a machine with a display.
   This recreates the existing module in a disposable Vivado GUI session.
2. Accept your changes in the dialogue, then run `shiran_export` in
   Vivado's Tcl Console **before closing Vivado**. It writes a single
   `candidate.tcl` in the printed `.shiran/edit-*/shiran_ip/` directory.
3. Close Vivado normally. Compare the candidate with the tracked script.
   If satisfied, replace the script yourself and run a fresh `shiran build`.
   Update component ports in the RTL if the interface has changed.

There is no automatic write-back. Closing without an explicit export is
not reported as a successful edit. The session directory (including
`editor.log`) is retained. An export captures the current IP, not proof
that the dialogue was accepted or that the configuration changed.

### Block designs

Keep **one `write_bd_tcl` export per diagram**, including its IP cells,
connections, addresses and layout. Do not also list its cells under
`[ip]`.

To start a **new** block design, first declare the target and pin Vivado.
For a wrapper-only design you can start with this `shiran.toml`:

```toml
schema = 1
name = "zynq"
vivado = "2023.1"

[target.board]
part = "xc7z020clg400-1"
top = "soc_wrapper"
sources = []
```

```sh
shiran bd create soc --target board
```

This opens an empty `soc` diagram in Vivado IP Integrator on a machine
with a display. It uses only the target part and release, not an existing
script, saved project or source files. To reopen an existing diagram
instead, use `shiran bd edit soc --target board`.

1. Add and connect the cells and arrange the diagram. Keep `soc` current.
2. Run `shiran_export` in the Tcl Console **before closing Vivado**.
   This validates and saves the nonempty diagram and writes a
   layout-inclusive `.shiran/edit-*/shiran_bd/candidate.tcl`. Saving
   the diagram alone does not export it.
3. Close Vivado, review the candidate, then copy it to `soc.tcl` if
   satisfied. Add `[bd.soc]`, enable it in the target's `bd` list and
   supply the appropriate constraints as below. Run `shiran build` to
   check that the design can be recreated from scratch.

Neither command changes the manifest or overwrites a tracked script.
Both GUI operations are experimental; the round-trip checks used Tcl
under a virtual display, not manual interaction.

If the intended diagram is already open and current in a separate
session of the pinned Vivado, export it to a new file with:

```tcl
validate_bd_design
save_bd_design
write_bd_tcl -include_layout soc.tcl
```

The [Zynq example](probes/vivado/bd/shiran.toml) uses the generated VHDL
wrapper as the top. The PS7 supplies a 50 MHz clock to a counter. The
example exercises the toolchain, **not a board**: do not programme it.

```toml
[bd.soc]
script = "soc.tcl"

[target.board]
part = "xc7z020clg400-1"
top = "soc_wrapper"
sources = []
bd = ["soc"]
constraints = ["led.xdc"]
```

```sh
cd probes/vivado/bd
shiran build                 # Vivado 2023.1, no display required
shiran bd edit soc           # optional: opens Vivado on a display
```

- The key must match the design's exact name and be a basic VHDL
  identifier. Script paths are relative to the root manifest. Use
  trusted, self-contained exports from the pinned release. The runner
  does not import external repositories or resolve RTL module references
  inside a diagram.
- Each build recreates standalone IP first, then the diagrams in `bd`
  order. It validates each diagram, generates its products, and reads
  `<name>_wrapper.vhd` in the top library before the handwritten files.
  Shiran leaves the diagram's synthesis checkpoint mode to Vivado.
  Keep the `.bd`, generated IP and wrapper out of version control.
- For a handwritten top, set `top` and `sources` as usual and instantiate
  `entity work.soc_wrapper` from that library. `shiran sources` recognises
  the generated entity but lists only handwritten HDL. It prints nothing
  for the wrapper-only example. Tests do not inherit these wrappers.
- `bd edit` recreates just the selected diagram in a retained workspace.
  Use the same `shiran_export` workflow, review the diff and replace the
  original yourself before rebuilding.

### JTAG discovery and volatile FPGA programming (experimental)

Use a **trusted project for your own board**, not the toolchain examples.
Start the matching Vivado `hw_server` with the appropriate cable drivers.
Use a trusted server and network. Vivado may also start its local
`cs_server`. The project pins the Vivado release; connection details are
command-line arguments, not shared project settings.

```sh
shiran devices --server localhost:3121
# Copy the complete Cable: value, then list only that chain.
shiran devices --server localhost:3121 --cable "$cable"
# Use the exact Device: name, without the parenthesised part.
shiran program --target board --server localhost:3121 \
  --cable "$cable" --device "$device" --dry-run
```

Set `cable` and `device` from the respective listings. `devices` does
not build anything. `program` always builds a fresh bitstream, optionally
with `--profile NAME`, and requires timing closure. It then opens only the
named cable, requires a single exact device match and compares the silicon
type with Vivado's catalogue for the target part. This cannot confirm the
package, speed grade, board identity, wiring or safe pin assignments.

**Removing `--dry-run` reconfigures the FPGA** and can interrupt a running
system. The dry run contacts the server and opens the JTAG chain, but
never issues the programming command. A subsequent invocation rebuilds and
checks the selection again. There is no automatic retry. If programming
fails, check the board state before trying again. Discovery and programming
sessions have a five-minute limit and keep logs in `.shiran/hardware-*/`.

This is PL configuration only, not PS initialisation, application launch
or flash programming. Virtual-chain dry runs worked with 2023.1 and 2025.2
on Linux. The tested 2021.1_AR76780 installation rejected its 2021.1
`cs_server`. No physical device was programmed.

### Hardware Manager for ILA and VIO (experimental)

`shiran debug` opens Vivado Hardware Manager for an **already configured
FPGA**. It selects the exact cable and device, checks the silicon type,
associates the bitstream and probes, and refreshes the device. It does
not programme the FPGA, arm a capture or drive VIO outputs. Actions you
take in the GUI can still affect real hardware.

Use `shiran devices` as above to find the cable and device. For a board
configured with `shiran program`, use that invocation's **build**
directory (the parent of the printed `Bitstream:` and `Probes:` files,
not the hardware session directory):

```sh
shiran debug --target board --server localhost:3121 \
  --cable "$cable" --device "$device" --build-dir "$build_dir"
```

- Supply the same `--profile NAME` if one was used. `--build-dir` takes
  a path relative to the current directory or an absolute path. It skips
  rebuilding and checks the target, profile, part, release and both files'
  contents against `debug.txt` before connecting. Keep the three files
  together. The record catches accidental mix-ups, not malicious changes.
- Without `--build-dir`, Shiran builds a fresh, timing-clean bitstream.
  It never picks the latest directory. A fresh build may differ from
  the running FPGA: prefer the original pair. Neither a matching part
  nor the record proves which image is running.
- A design with no probes cannot start a debug session. Include an ILA
  or VIO in the design itself; Shiran does not insert cores. No extra
  manifest field is required.
- A display and a matching hardware server are required. The session
  stays open until you close Vivado (12-hour limit). Check Vivado's
  messages for probe mismatches and `.shiran/debug-*/debug.log` for
  diagnostics. An open GUI does not prove live capture works.

To try **probe generation only**, build the
[ILA and input-only VIO example](probes/vivado/ip/debug.toml) with
Vivado 2023.1. It observes an eight-bit counter. This is a toolchain
fixture, **not** a board configuration; do not programme it.

```sh
shiran --manifest probes/vivado/ip/debug.toml build
```

### Exporting hardware for Vitis

From the repository root, with the pinned Vivado 2023.1 on `PATH`:

```sh
shiran --manifest probes/vivado/bd/shiran.toml export hw --target board
```

Use `--profile NAME` as for `build`. No extra manifest section, prior
build, display or Vitis installation is required. Select a target with
a block design and XDC constraints. For RTL alone use `shiran build`.

`export hw` runs through routing and timing from source, reopens that
run's `routed.dcp` and asks Vivado for a fixed XSA including the bitstream.
It prints two paths under the fresh `.shiran/build-*/` directory:

- **`design.xsa`** is the hardware hand-off to the matching Vitis release.
- **`design.bit`** is copied from the member referenced by both XSA
  metadata files, including its timestamp. Use this copy rather than a
  bitstream from a separate `build`.

Shiran checks the archive's fixed-platform and system metadata, release,
part, top, referenced hardware description, PS7 initialisation files
when applicable, and bitstream header and length. It does not run Vitis
or verify a complete software platform. For an optional processor check
on the Zynq example, copy the XSA to an empty directory and run the matching
`xsct -nodisp /path/to/probes/vivado/check_xsa.tcl` there.

If the checkout path needs quoting, Vivado's internal bit generator
needs a temporary directory without spaces or Tcl metacharacters. Set
`TMPDIR` (Linux) or `TEMP` (Windows) accordingly. Only the export step
uses that scratch space; the hand-off and logs stay in the build directory.
Windows, legacy HDF and non-Zynq platforms have not been verified.

## Standalone Zynq-7000 platforms

With Vivado **and** Vitis 2023.1 on `PATH`, try the
[PS7 example](probes/vivado/bd/shiran.toml):

```sh
shiran --manifest probes/vivado/bd/shiran.toml processors --target board
shiran --manifest probes/vivado/bd/shiran.toml platform bare
```

Each command builds its **own fresh XSA** from source. You can skip
`processors` if you already know the processor name. Neither command
requires `export hw` first, searches for an old XSA or connects to a board.

`processors` lists the processor names reported by the selected tool.
Use `--profile NAME` to inspect a particular hardware variant. The example
reports `ps7_cortexa9_0` and `ps7_cortexa9_1`. Select **one** explicitly
in the root manifest or an included fragment:

```toml
[domain.bare]
target = "board"
processor = "ps7_cortexa9_0"
os = "standalone"
```

`platform bare` uses that domain's target and optional `profile`, not a
command-line override. It checks that the selected core is present and
generates the domain's board support package (BSP) and the default Zynq
first-stage boot loader (FSBL). The printed `Platform:` path points to
`.shiran/build-*/board/board.xpfm`. **Keep the whole `board/` directory
together**: the descriptor references the hardware and software inside it.
Shiran checks those references, the exact exported XSA, domain, CPU,
OS, BSP files and ARM FSBL header before publishing the directory.

To use the export in a separate Vitis workspace, copy `board/` to a
directory without spaces. Register its **parent** as a platform repository
(`repo -add-platforms` in classic XSCT or `client.add_platform_repos`
in Unified). Use a separate repository per build: the component name
is always `board`. This exports a built platform, not an editable workspace.

### Selecting Vitis

The exact `vivado` pin selects the Vitis release series and interface.
For example, `2021.1_AR76780` needs Vitis 2021.1, and XSCT `2023.1.0`
matches Vivado `2023.1`. Set absolute launcher paths on the local machine
to override `PATH`. There is no automatic fallback to another release.

| Vivado series | Vendor interface | Local override |
| --- | --- | --- |
| 2019.2–2023.1 | Classic `xsct` | `SHIRAN_XSCT` |
| 2023.2 onwards | Unified `vitis -s` (bundled Python) | `SHIRAN_VITIS` |

These are selection rules, not a compatibility guarantee. The PS7 fixture
was tested on Linux with 2021.1, 2023.1 and 2025.2.

Classic discovery and platform generation use `xsct -nodisp`. Run
`shiran platform bare` directly on headless Linux: no Eclipse workspace,
display server or Xvfb is needed. **Keep the vendor's X11 client libraries
installed.** Both tested classic releases load `libX11.so.6` when building
the FSBL's BSP. The export is for use as a platform repository, not a
project to open in the Vitis IDE.

Shiran uses a private Vitis workspace under the system temporary directory.
Choose a `TMPDIR` or `TEMP` without spaces or Tcl metacharacters, even
when the checkout path contains spaces. The workspace is disposable;
`vitis.log` stays beside the hardware outputs. The Vitis stage has a
one-hour limit. Do not commit the generated platform or workspace.

### Configure a standalone BSP

Omit `bsp` to keep the selected Vitis release's defaults. To use UART1
as the console, add this table in the same file as `[domain.bare]` **if
your hardware design enables that UART**:

```toml
[domain.bare.bsp]
stdin = "ps7_uart_1"
stdout = "ps7_uart_1"
```

`platform`, `app`, `boot` and `flash` apply these settings to the selected
application domain only. They do not change the FSBL's BSP, enable hardware
peripherals or change the application linker script. `processors` does
not need a domain.

- **Console:** use peripheral instance names from the hardware design,
  or `"none"` to disable a stream. Classic Vitis allows separate input
  and output devices. With Unified, set both to the same value to change
  the console. If you specify only one, it must match the other stream's
  vendor default. Unified 2025.2 accepted split UARTs but generated both
  addresses from `stdin`; Shiran rejects that combination.
- **Sleep timer:** `sleep_timer` names a peripheral. Classic supports the
  PS7 global timer or a TTC, for example `sleep_timer = "ps7_ttc_0"`.
  With a TTC, `ttc_select_cntr` optionally selects counter `0`, `1` or `2`.
  Unified uses the `xiltimer` library's choices, for example
  `sleep_timer = "ps7_scutimer_0"` when available.
- **Interrupt wrapper:** on classic releases that offer it, set
  `xil_interrupt = true` or `false`. Tested with 2023.1; 2021.1 does not
  offer this option.

Only the listed settings are supported. Unavailable peripherals, conflicting
settings and unsupported options fail the build rather than falling back.
Look in `vitis.log` beside the platform for the vendor diagnostics.

### Build a standalone C or C++ application

With the matching Vivado and Vitis tools installed, run the
[PS7 example](probes/vivado/bd/shiran.toml) from the repository root:

```sh
shiran --manifest probes/vivado/bd/shiran.toml app check
```

The command follows `check` → `bare` → `board`, including the domain's
optional hardware profile. It builds fresh hardware, XSA, platform, BSP
and FSBL before compiling **only** the selected application. No prior
`platform` command, IDE project, display or board is required.

```toml
[app.check]
domain = "bare"
sources = ["sw/main.c", "sw/delay.c"]
include_dirs = ["sw/include"]
```

A mixed-language example with explicit overrides:

```toml
[app.controller]
domain = "bare"
sources = ["sw/main.c", "sw/control.cpp"]
c_standard = "c11"
cpp_standard = "gnu++17"
compiler_args = ["-O2", "-DCHANNELS=4"]
linker_args = ["-Wl,--gc-sections"]
```

- List individual C (`.c`) and C++ (`.cc`, `.cpp`, `.cxx`) files in link
  order. Paths, including optional `include_dirs`, are relative to the root
  manifest even in fragments. The BSP include directory precedes the listed
  directories. No source sets, globs or assembly inputs.
- Use the compiler's standard name without `-std=`. Set standards only for
  languages present in the application. Omitting either leaves that
  language's dialect to the selected compiler.
- `compiler_args` applies to each application source, not the BSP or FSBL.
  `linker_args` goes to the link driver after the objects and before the BSP
  libraries. Use `-Wl,` for linker options. Each string is **one argument**,
  in order, without shell splitting or variable expansion. Paths embedded
  in raw arguments are interpreted from the private build directory.
  Use trusted flags only. Do not override the driver mode, CPU/ABI,
  standard, output files, startup specs or linker script. Shiran rejects
  common conflicts and response files; this is not a sandbox.
- Shiran locates `arm-none-eabi-gcc` relative to Vitis and looks beside
  it for `arm-none-eabi-g++`. Any C++ source selects G++ for the final
  link. Set `SHIRAN_ARM_GCC` or `SHIRAN_ARM_GXX` to absolute driver paths
  for non-standard installations. Use the same release: Shiran reports
  compiler versions and checks targets, not provenance.
- Vitis generates the default application linker script for the selected
  hardware and processor. Classic uses HSI; Unified creates a disposable
  empty application in the selected domain. Shiran uses `lscript.ld` and
  `Xilinx.spec` unchanged. Vitis sets section placement, stack and heap
  sizes. There is no fallback to a custom layout or the FSBL script.
- Shiran targets the Cortex-A9 hard-float ABI. Each compile and link has
  a five-minute limit. The current ELF checks support a single image in
  initialised PS7 DDR. They check the entry point and load segments against
  the BSP's `xparameters.h` without using it to generate a linker script.
- `Application:` prints the checked `.shiran/build-*/check.elf` path. The
  same directory contains `lscript.ld`, `Xilinx.spec`, `application.map`, indexed objects,
  `compile-*.log` and `link.log`. Inspect the memory map before using an
  image. ELF checks do not prove correct execution. This fixture exercises
  the tools, not a validated board configuration.

### Assemble a Zynq-7000 boot image

Run this command directly. **It builds a file, not a running system.**
It does not connect to a board, programme the FPGA or write to flash.

```sh
shiran --manifest probes/vivado/bd/shiran.toml boot service
```

The [example](probes/vivado/bd/shiran.toml) adds one named image:

```toml
[boot.service]
app = "check"
fsbl = true
bitstream = true
```

`boot service` follows `service` → `check` → `bare` → `board`, including
the domain's hardware profile. It runs the same fresh build as `app check`
and then invokes Bootgen with three inputs, in order:

1. The default FSBL from this build's verified platform.
2. `design.bit` extracted from the XSA used for that platform.
3. The checked application ELF, here `check.elf`.

Both booleans must be `true`. This flow supports one standalone application
on `ps7_cortexa9_0`. The default FSBL hands off on the primary core;
building an ELF for CPU1 does not supply the startup code to launch it.
Define separate images for alternative applications. Custom BIFs, extra
payloads, signing and encryption are not supported.

Shiran looks for `bootgen` beside the selected XSCT or Vitis launcher.
Set `SHIRAN_BOOTGEN` to an absolute launcher path to override it. The
release series must match the Vivado pin. `boot` and `flash` need Bootgen.

`Boot image:` prints the published `.shiran/build-*/BOOT.BIN` path.
`bootgen.log` retains the tool output; `boot.bif` records the recipe
using temporary aliases `fsbl.elf`, `design.bit` and `application.elf`.
Shiran requires Bootgen to exit successfully and produce a fresh regular
file with the Zynq identifiers. It checks that the partition table and
declared payloads fit in the file, leaving the layout and contents to
Bootgen. This catches truncation, **not** whether the image will boot.
Review vendor warnings and the board's PS7, DDR and pin configuration
before using an image.

Bootgen 2023.1 can report that `design.bit.0` overlaps both `fsbl.elf.0`
and `application.elf.0`. In the [Zynq fixture](INVESTIGATION.md#bootgen-overlap-warnings)
these are false positives: the FSBL configures the FPGA before loading
the application. Do not move the application or reorder the partitions
to silence these warnings. Investigate any overlap between CPU images
separately.

### Programme Zynq-7000 QSPI flash (experimental)

Use a project configured for **your board**, not the toolchain fixture.
Start a compatible `hw_server` and keep the chain stable. First list the
targets as Vitis sees them. This does not build anything:

```sh
shiran flash-targets --server localhost:3121
```

Find the intended cable and copy the **FPGA row's target name** (second
column) into `target_name`. Do not use the numeric ID, an `arm_dap` row
or a Vivado `devices` name. The Vitis target name selects the cable and
device together. Use the flash type and byte offset for your board and
image layout. For example, to check a single x4 QSPI device at offset zero:

```sh
shiran flash service --server localhost:3121 --target-name "$target_name" \
    --flash-type qspi-x4-single --offset 0 --dry-run
```

- `--dry-run` builds a fresh, timing-clean `BOOT.BIN`, queries the live
  chain and requires one exact target with the expected FPGA type. It
  does **not** start the FSBL, probe the flash or issue an erase or write.
- **Replacing `--dry-run` with `--write` can erase persistent data.**
  Exactly one mode is required. `--write` rebuilds and checks the selection
  again, then calls `program_flash` once with this build's image and FSBL,
  the selected target, offset and type, and `-verify`. A previous dry run
  is not an authorisation or an input. There is no timing waiver or retry.
- Supported types are `qspi-x1-single`, `qspi-x2-single` and
  `qspi-x4-single`. The offset is required, in decimal or `0x` hexadecimal.
  Confirm the board identity, boot mode, PS configuration, flash wiring,
  capacity and erase boundaries independently. Back up the affected sectors.
  Matching silicon does not establish any of these. A failed or interrupted
  write can leave the board unbootable.

Shiran looks for `program_flash` beside XSCT or Vitis, or uses the absolute
path in `SHIRAN_PROGRAM_FLASH`. The release series must match. Discovery
has a one-minute limit and saves `flash-targets.log` in `.shiran/flash-*/`
for listing, or beside `BOOT.BIN` for `flash`. Writes have a one-hour limit
and retain `program_flash.log`. Only virtual-chain discovery and dry runs
have been exercised with vendor tools; physical flashing is untested.

## Running tests

`shiran test` runs every declared test/simulator pair. `shiran test vhdl`
selects one bench. `--simulator ghdl` narrows a selection; it cannot
supply an undeclared simulator. Values on a test replace `[simulation]`
defaults. Every selected test needs a non-empty `simulators` list.

Each `shiran test` invocation gets a fresh `.shiran/run-*/` directory
beside the root manifest. NVC and GHDL tests with the same simulator,
`wall_time` and ordered file/library plan share successful analysis.
`REUSE` identifies a subsequent use in this invocation; `CACHE hit` restores a verified
copy of a complete analysis from an earlier invocation.

Each test still elaborates and simulates in a private directory with its
own top and generics. It keeps per-stage logs (including copies of shared
analysis logs) and, with `--waves`, a `trace.vcd` (`trace.wdb` for XSim).
Failed pairs do not prevent subsequent pairs from running. A planning
error, missing tool or failed pair returns non-zero.

| Setting | Default | Accepted values |
| --- | --- | --- |
| `wall_time` | `30 s` per analysis, elaboration or simulation process | Positive integer in `ms` or `s` |
| `simulation_time` | No HDL time bound | Positive integer in `fs`, `ps`, `ns`, `us`, `ms`, `s` or `sec` |
| `delta_cycles` | `10000` | Positive integer |

**What counts as a pass?** Shiran requires a successful tool exit and
evidence that the bench finished, not just that the simulator stopped.
An assertion of severity `error` or higher, a stop, running out
of events or hitting a limit without finishing is not a pass. A finish
executed exactly at the time bound counts.

On NVC and GHDL, end a passing VHDL bench with `std.env.finish` or
`std.env.finish(0)`. No special report string or library is needed.
Use an assertion error or failure for a failed check, not `std.env.stop`.
Shiran recognises the tested tools' diagnostics. Avoid printing imitations
of them: GHDL writes finish messages to the same stream as VHDL TextIO.

### XSim

Declare `"xsim"` in `simulators` and pin `vivado` in the root manifest.
The [XSim example](probes/sim/xsim.toml) tests the same VHDL counter with
a VHDL bench and a SystemVerilog bench. With Vivado 2023.1:

```sh
shiran --manifest probes/sim/xsim.toml sources --test mixed
shiran --manifest probes/sim/xsim.toml test mixed --waves
shiran --manifest probes/sim/xsim.toml test vhdl
```

Choose the installation with `SHIRAN_VIVADO` (absolute path to `vivado`
or `vivado.bat`), [machine settings](#local-toolchains) or `PATH`.
Shiran checks the full Vivado release, then
uses `xvhdl` and/or `xvlog`, `xelab` and `xsim` from that same directory.
Selecting only NVC or GHDL does not check for Vivado. No FPGA part or GUI
is needed.

**Report success on the passing path only.** The tested XSim versions
return zero even for `std.env.finish(1)` and can continue after assertion
errors. For a VHDL top, print a note and finish:

```vhdl
report "SHIRAN_PASS" severity note;
std.env.finish;
```

For a Verilog or SystemVerilog module top, print the same message on
a line of its own, without the VHDL `Note:` prefix:

```verilog
$display("SHIRAN_PASS");
$finish;
```

If the bench already reports success, set `xsim_pass = "STEPPER_COMPLETE"`
in `[simulation]` or `[test.NAME]` to match its exact message instead.
Only print it after all checks pass. On the tested XSim releases a note
followed by VHDL `finish(1)` looks just like the same note followed by
`finish(0)`. In Verilog, the argument to `$finish` controls diagnostic
output, not pass/fail; use `$error` or `$fatal` in SystemVerilog.

Shiran scans the simulation log for error, failure and fatal diagnostics,
even if a success message follows. A `$stop` or a return to the batch
script without finishing fails the run, even after the success message.

For example, a module bench with a local header directory, two macros,
a top parameter and a run-time argument can use:

```toml
schema = 1
name = "adder"
vivado = "2023.1"

[set.bench]
files = ["tb/AdderTest.sv", "tb/values_pkg.sv"]
include_dirs = ["tb/include"]
defines = ["CHECK_SUM", "WIDTH=8"]

[test.sum]
sources = ["@bench", "rtl/adder.v"]
top = "AdderTest"
simulators = ["xsim"]
parameters = { Trials = 32 }
plusargs = ["seed=42"]
```

- `include_dirs` are searched in order, relative to the set's project.
  Include headers from HDL, not as extra sources. Each `.v` or `.sv` file
  is a separate compilation unit: macros do not leak into the next file.
  Use `NAME` for conditional compilation or `NAME=value` for a simple
  replacement (letters, digits, `_`, `.`, `+`, `-`).
- Automatic planning uses `sv-parser` on UTF-8 inputs. Imports and
  references such as `values_pkg::width` order selected packages before
  users, including across libraries. Use distinct package names. A scope
  can also refer to a class; unmatched scopes and module/component
  binding are left to the tools. This is not a full language or binding
  check. For syntax the planner cannot handle, `order = "explicit"`
  preserves selection order and skips inference. In an explicit mixed
  plan, either marker format is accepted because the top is not parsed.
- Use `parameters` for a module top, `generics` for a VHDL top. Module
  and parameter names are case-sensitive. Parameter values can be numbers,
  booleans (passed as 0/1) or simple strings without quotes, backslashes
  or control characters (strings not supported through `xelab.bat`).
  `plusargs` are separate run-time arguments without a leading `+`.
  Use simple names or `name=value`, for example `["trace", "seed=42"]`.

Each XSim job analyses adjacent VHDL inputs via an ordered project file
and calls `xvlog` per Verilog-family input. It elaborates and simulates
privately without sharing or caching compiled libraries. `--waves`
records signals in a native WDB. If the working
path needs quoting, Shiran uses a private temporary directory. Its parent
(`TMPDIR` or `TEMP`) must be free of spaces and Tcl metacharacters. An
`INPUT` line identifies a source copied under a simple name to prevent
a compiler from reinterpreting its path. Avoid literal backslashes in Unix
directory names. On one Linux host, 2025.2 `xelab` also needed
`LIBRARY_PATH` for `crt1.o` and `crti.o`; see [INVESTIGATION.md](INVESTIGATION.md).
IP, block designs and co-simulation are not supported by this test runner.

### Persistent analysis cache (NVC and GHDL)

Run `shiran test` twice to see a `CACHE miss` followed by `CACHE hit` on
an unchanged project. Changing a generic does not require reanalysis.
Changing one source byte, dropping a file or changing analysis order
invalidates the **whole** plan. Elaboration and simulation always run.

- `shiran test --no-cache` neither reads nor writes persistent entries.
  Tests can still share analysis within that invocation.
- Keep the checkout and tools stable while running. Detected changes to
  shared inputs fail the affected pair. Tool identity is checked once
  per invocation, not on every source.
- Cache keys include actual analysis arguments, file contents, the
  launcher, full version banner, reported libraries and the inherited
  environment. Even an unrelated environment change can cause a miss.
  The cache does not store a dump of environment variables.
- For a script launcher, declare its underlying executable and any extra
  inputs in `SHIRAN_NVC_CACHE_INPUTS` or `SHIRAN_GHDL_CACHE_INPUTS` as a
  list of absolute paths (`:` on Linux, `;` on Windows). For example,
  `SHIRAN_NVC_CACHE_INPUTS=/opt/tools/bin/nvc` for a wrapper around that
  binary. Include extra configuration files, helper binaries or library
  directories not reported by the simulator. Directory contents are
  hashed recursively; use narrow paths outside the output tree.
- Unknown tool layouts or missing declared inputs disable persistence
  for that simulator. Use `--no-cache` for opaque or changing toolchains.
- Treat `.shiran/cache/` as trusted local build output, not an import
  format. Checksums detect accidental damage, not malicious replacements.
  Entries are not automatically evicted. Remove that directory when no
  jobs are running to reclaim space without deleting per-run logs.

## Development

To verify a local commit, start with `git clone --no-local . /path/to/new-clone`
and run the checks from the new clone with an empty Cargo target directory.
This excludes untracked inputs and previous Shiran runs. Add `--offline`
to the locked Cargo commands if the required crates are already cached.

```sh
cargo +stable test --workspace --all-features --locked
cargo +stable clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo +nightly fmt --all -- --check
# Opt in to both installed simulators:
cargo +stable test --locked --test cli -- --ignored
```

### Static Linux release

Use the musl target for the standalone x86-64 Linux executable. This
keeps glibc out of the runner without changing the host toolchain or
the requirements of separately installed simulators and vendor tools.

```sh
rustup target add --toolchain stable x86_64-unknown-linux-musl
cargo +stable build --release --locked --target x86_64-unknown-linux-musl
target/x86_64-unknown-linux-musl/release/shiran licences
```

Copy just `target/x86_64-unknown-linux-musl/release/shiran`. Check the
release ELF for no `INTERP` or `NEEDED` entries and smoke-test the copy.

### Maintaining third-party licences

Normal builds use the checked-in texts. For release checks, cache both
target dependency sets once, then run the offline check with Python 3.11+:

```sh
cargo +stable fetch --locked --target x86_64-unknown-linux-musl --target x86_64-pc-windows-msvc
python3 distribution/notices.py
```

After a dependency change, review the terms and run the script with `--write`
to update [THIRD-PARTY.txt](distribution/THIRD-PARTY.txt). Check the linked
parser source stays available and matches `Cargo.lock`. Review native runtime
notices separately on toolchain changes, including [musl.txt](distribution/musl.txt).

When distributing a binary, make the corresponding Shiran source, including
any modifications, available under MPL-2.0. Tell recipients where to get it,
for example with a link to the matching source archive on the release page.

See [INVESTIGATION.md](INVESTIGATION.md) for tested releases, limitations
and the separate experiments under `probes/`.
