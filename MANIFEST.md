# Project manifest: schema 1

Use [the CLI guide](README.md) for commands and tool requirements.
Examples 1–4 each fit in one `shiran.toml`. Example 5 splits a project by
concern. Example 6 reuses a neighbouring project. The examples illustrate
configuration, not board validation. See [the investigation](INVESTIGATION.md)
for release-specific evidence and limitations.

## Implemented fields

`schema = 1` and a non-empty `name` are required in the root. The table
lists fields accepted today, not proposed extensions. Use
[`shiran check` and `shiran plan`](README.md#inspect-a-project-without-tools)
to validate root plans and see one effective selection without installed tools.

| Section | Required | Optional |
|---|---|---|
| Root only | `schema`, `name` | `vivado` (required for Vivado and XSim), `include`, `dependencies` |
| `dependencies.NAME` | `path` to the project directory | — |
| `set.NAME` | `files` | `library`, `language`, `include_dirs`, `defines` |
| `simulation` | — | `simulators`, `wall_time`, `simulation_time`, `delta_cycles`, `xsim_pass` |
| `test.NAME` | `top`, `sources` | `order`, `generics`, `parameters`, `plusargs`, any `simulation` field |
| `target.NAME` | `part`, `top`, `sources` | `order`, `parameters`, `constraints`, `profiles`, `ip`, `bd`, `runs` |
| `target.NAME.runs` | — | `synthesis_strategy`, `implementation_strategy`, `directives` |
| `profile.NAME` | — | `parameters`, `constraints` |
| `ip.NAME`, `bd.NAME` | `script` | — |
| `domain.NAME` | `target`, `processor`, `os` | `profile`, `bsp` (keys in example 5) |
| `app.NAME` | `domain`, `sources` | `include_dirs`, `c_standard`, `cpp_standard`, `compiler_args`, `linker_args` |
| `boot.NAME` | `app`, `fsbl = true`, `bitstream = true` | — |

Each test needs an effective `simulators` list. Each profile must be
enabled by the target that uses it. A domain requires an XSA-capable
target. Machine-local executable overrides, timing exceptions and
programming choices are **not** manifest fields. The software adapter
supports standalone Zynq-7000 with Vitis, not legacy SDK/HDF.

[`shiran import xpr`](README.md#import-a-vivado-project) creates an ordinary
schema 1 hardware project. It requires `--reference-sources` or
`--copy-sources` and converts only the active synthesis/implementation
pair into a single target. **Importing multiple run pairs is unsupported**:
additional project runs are reported and skipped, not converted to profiles.
Generated IP and BD settings are captured in exported Tcl in either mode.
Vivado manual source management becomes `order = "explicit"`; otherwise
normal dependency planning applies. The XPR itself is not a manifest input.

A **target** is something to synthesise. A **test** is something to simulate.
They can share groups of files called **source sets**. Neither requires the
other. A VHDL test can run on NVC or GHDL without Vivado or a board.

**One entry point, not one mandatory file.** Start with `shiran.toml`.
Move whole definitions into explicitly listed fragments when useful. The
definitions mean the same thing wherever they live. Use a local path
dependency instead for a component with its own project root.

**First-release requirement:** users select HDL inputs, not a compile
sequence. Infer dependencies across files, sets, logical libraries and
local projects before invoking the build tool or simulator. Explicit
ordering is an exception, not a prerequisite for using globs.

**Local toolchains:** an optional per-user `config.toml` maps exact Vivado
pins to installations and workarounds and can locate NVC and GHDL. An
ignored `shiran.local.toml` beside the root manifest overrides individual
paths and environment variables. On Linux, a checkout can also replace the
release's [Vivado library symlinks](README.md#missing-vivado-libraries-on-linux)
with its own `library_files` list. During XPR import the checkout file is
resolved beside the XPR instead. Neither file is a manifest fragment: do
not add it to `include`. Dependencies do not supply machine settings.
These files cannot change the project's required release, select a simulator
or add design inputs. See [local toolchains](README.md#local-toolchains)
for the locations, format, override order and `--no-global-config`.

**Implemented build settings:** use optional overrides on the object
being built, not machine-local configuration:

- `[app.NAME]`: `c_standard`, `cpp_standard`, `compiler_args` and `linker_args`.
  Each argument list is ordered. One string represents one driver argument.
- `[target.NAME.runs]`: `synthesis_strategy`, `implementation_strategy`
  and a `directives` table keyed by stage, e.g. `place_design = "Explore"`.
  Stage directives take precedence over the selected strategy. See
  [Vivado run settings](README.md#vivado-run-settings).

Leave omitted settings to the selected toolchain. Do not copy a particular
release's defaults into the manifest or the runner. Report unsupported
overrides rather than silently ignoring them.

## 1. One Verilog file

Use `shiran sources` to inspect the plan or `shiran synth` to synthesise it.

```toml
schema = 1
name = "blinky"
vivado = "2023.1"

[target.board]
part = "xc7a35tcsg324-1"
top = "blinky"
sources = ["rtl/blinky.v"]
```

`shiran synth` selects the only target. No file list elsewhere, source set,
profile or generated XPR is needed. This is a synthesis example: add
`constraints = ["board/pins.xdc", "board/timing.xdc"]` under the target for
a board build. Do not waive bitstream checks for unconstrained pins.

## 2. Two VHDL testbenches, two simulators, no board

```toml
schema = 1
name = "fifo"

[simulation]
simulators = ["nvc", "ghdl"]
simulation_time = "1 ms"
wall_time = "30 s"
delta_cycles = 10000

[set.fifo]
language = "vhdl-2008"
library = "fifo_lib"
files = ["rtl/**/*.vhd"]

[set.checks]
language = "vhdl-2008"
library = "test_lib"
files = ["sim/*.vhd"]

[test.flags]
sources = ["@checks", "@fifo"]
top = "test_lib.flags_tb"

[test.traffic]
sources = [{ set = "fifo" }, { set = "checks" }]
top = "test_lib.traffic_tb"
generics = { DEPTH = 32, SEED = 42 }
```

Both tests select the same inputs. `"@fifo"` and `{ set = "fifo" }` are
equivalent. Even though `flags` lists the bench first and `fifo.vhd` sorts
before `types.vhd`, a `use work.types.all` in the FIFO puts its package
first. A bench directly instantiating `fifo_lib.fifo` follows the entity.

`shiran test` requests **four results**, not whichever simulator happens to
be on `PATH`. Both tops can share analysis within each simulator. Elaborate
each top separately.
`shiran test traffic --simulator ghdl` requests one result, requires only
GHDL and supplies the two generics to the `traffic_tb` top.

### Selection and results

- `[simulation]` supplies test defaults. A field on `[test.NAME]` replaces
  that entire field, never concatenates lists. Before running a selected
  test, require at least one simulator declared there or in `[simulation]`.
  Missing or empty effective lists are errors, even with `--simulator` or
  a machine-local tool preference. A synthesis-only build needs no simulator.
- `--simulator` filters the selected tests' declared runs. Show the resulting
  plan; an empty selection is an error. A missing tool for a requested run is
  an error, not a skipped test or permission to substitute another simulator.
  No implicit XSim fallback. Check installations only for the selected plan.
- `simulation_time` bounds HDL time, `delta_cycles` bounds iterations without
  time advancing, and `wall_time` bounds elapsed time per simulation process.
  Use positive durations with units and positive integer delta counts. These
  limits are independent. Reaching a limit is **not** a pass. A real
  finish executed at the time bound is not a timeout.
- **First-release completion rule:** require a zero exit, a successful
  finish and no assertion errors or failures. A stop or quiet end is
  incomplete. In VHDL use `std.env.finish` or `std.env.finish(0)`;
  NVC and GHDL do not require a marker.
- XSim also requires an exact success message before finish. For a VHDL
  top, use `report "SHIRAN_PASS" severity note;` only after all checks pass:
  XSim can return zero even for `finish(1)`. For a Verilog or SystemVerilog
  top, use `$display("SHIRAN_PASS");` followed by `$finish;`. Set `xsim_pass`
  in `[simulation]` or `[test.NAME]` to reuse an existing success message.
  See the [working XSim example](probes/sim/xsim.toml). A selected XSim
  run needs the exact `vivado` pin; an NVC or GHDL run does not.

## 3. Shared VHDL, a VHDL bench and a SystemVerilog bench

The following manifest works beside the
[actual smoke sources](probes/sim/). Both tests use the same counter.
Only the second test needs the pinned Vivado release.

```toml
schema = 1
name = "stepper"
vivado = "2023.1"

[simulation]
simulators = ["nvc", "ghdl"]
simulation_time = "100 ns"
wall_time = "30 s"

[set.counter]
language = "vhdl-2008"
library = "logic_lib"
files = ["stepper.vhd", "step_pkg.vhd"]

[set.vhdl_bench]
language = "vhdl-2008"
library = "bench"
files = ["stepper_tb.vhd"]

[set.sv_bench]
language = "systemverilog"
library = "bench"
files = ["mixed_tb.sv"]

[test.vhdl]
sources = ["@vhdl_bench", "@counter"]
top = "bench.stepper_tb"
generics = { scenario = 0 }

[test.mixed]
simulators = ["xsim"]
sources = ["@counter", { set = "sv_bench" }]
top = "bench.mixed_tb"
xsim_pass = "MIXED_COMPLETE"
```

| Command | Runs | Needs Vivado? |
| --- | --- | --- |
| `shiran test vhdl` | NVC and GHDL | No |
| `shiran test --simulator nvc` | NVC, VHDL bench only | No |
| `shiran test mixed` | XSim, SV bench with VHDL DUT | Yes |
| `shiran test` | All three | Yes |
| `shiran test mixed --simulator ghdl` | Selection error | No |

XSim is opt-in and **HDL only**, never a co-simulation backend. NVC and
GHDL runs accept VHDL sources only, including all expanded sets. For
Verilog and SystemVerilog tops the XSim success marker is an exact
`$display("SHIRAN_PASS");` line followed by `$finish;` on the success
path. The example overrides the marker to match the existing bench.
See [XSim](README.md#xsim) for set-level `defines` and `include_dirs`.

Use `generics` for VHDL and `parameters` for Verilog-family top overrides.
Keep names and value types intact. Separate runtime arguments such as SV
`plusargs = ["fail"]` from elaboration inputs. On this particular mixed
bench that argument deliberately triggers `$fatal`, not a passing run.

## 4. Two boards and a debug variant

Vivado applies `include_dirs` and `defines` at synthesis, not per file.
Give all Verilog-family files selected together the same settings, including
the board top. Use the same case for module parameters in RTL and profiles.
See [mixed-language builds](README.md#verilog-and-systemverilog-rtl).

```toml
schema = 1
name = "logger"
vivado = "2025.2"

[set.core]
language = "systemverilog"
files = ["rtl/log_pkg.sv", "rtl/logger.sv"]
include_dirs = ["rtl/include"]

[set.small]
files = ["board/small/top.sv"]
include_dirs = ["rtl/include"]

[set.large]
files = ["board/large/top.sv"]
include_dirs = ["rtl/include"]

[target.small]
part = "xc7a35tcsg324-1"
top = "small_top"
sources = [{ set = "core" }, "@small"]
constraints = ["board/small/pins.xdc", "board/small/timing.xdc"]

[target.large]
part = "xc7a100tcsg324-1"
top = "large_top"
sources = [{ set = "core" }, "@large"]
constraints = ["board/large/pins.xdc", "board/large/timing.xdc"]
profiles = ["trace"]

[profile.trace]
parameters = { ENABLE_TRACE = 1 }
constraints = ["board/large/trace.xdc"]
```

`shiran build` needs `--target small` or `--target large`; declaration order
does not choose a board. Without `--profile`, build the unmodified target.
`shiran build --target large --profile trace` sets `ENABLE_TRACE` on
`large_top` and reads `trace.xdc` **after** its pins and timing constraints.
`small` does not opt into this profile, so `small + trace` is an error.

A profile name does not enable debugging by itself. If the routed design
contains debug cores, Shiran exports probes alongside the bitstream.
Use `shiran debug --target large --profile trace` with the server, cable
and device on the command line. To reuse the original bitstream and
probes, also pass `--build-dir`. Neither the connection details nor the
generated files belong in the manifest. See
[Hardware Manager](README.md#hardware-manager-for-ila-and-vio-experimental).

Profiles are deliberately narrow: top generic/parameter overrides by key
and extra constraints in order. No inheritance, part changes, implicit
cross-product or effect on tests. Give every target/profile combination
separate outputs. With automatic ordering, Vivado commands check
`parameters` keys against the selected entity's value generics
(case-insensitive) or module parameters (case-sensitive). Explicit
ordering, configuration tops and generated wrappers leave name checking
to Vivado.

`shiran export xpr [--target T] [--profile P] [--zip]
[--output PATH]` packages just that hardware selection as a conventional
Vivado project. It uses the same source plan, constraints and overrides;
the recipient does not need the manifest. No extra manifest fields are
required. See [standalone export](README.md#share-a-standalone-vivado-project)
for include restrictions and how to open the project. Source globs skip
`.shiran/`, including prior exports.

## 5. A split Zynq project

A firmware developer can edit the applications without scrolling through
pin constraints or IP settings. The split is optional: remove `include` and
paste the same tables into the root file to get the same project.

**`shiran.toml`**

```toml
schema = 1
name = "controller"
vivado = "2023.1"
include = ["config/board.toml", "config/ip.toml", "config/software.toml"]
```

**`config/board.toml`**

```toml
[target.zynq]
part = "xc7z020clg400-1"
top = "board_top"
sources = ["rtl/board_top.sv"]
constraints = ["board/pins.xdc", "board/timing.xdc"]
ip = ["tick"]
bd = ["soc"]
```

**`config/ip.toml`** — one trusted `write_ip_tcl` export per standalone
IP. The key is the exact module name. A target's `ip` list gives replay
order. The export owns the VLNV and configuration; the manifest contains
only its root-relative path. See the [working example](probes/vivado/ip/shiran.toml).

For a new module, `shiran ip list counter --target zynq` searches the
pinned catalogue. Pass an exact result to `shiran ip create VLNV --target zynq`.
Neither command replays the target's existing exports. Choose the module
name in Vivado and explicitly run `shiran_export`; review and copy the
Tcl candidate before adding the entry. See [Standalone IP](README.md#standalone-ip).

`shiran bd create soc --target zynq` starts a blank diagram without a
`[bd.soc]` entry. In Vivado, build the diagram and run `shiran_export`.
Review and copy the Tcl candidate before adding the entry and enabling
it in `bd`. Use `bd edit` for subsequent changes. See
[Block designs](README.md#block-designs).

Each `[bd.NAME]` names one self-contained `write_bd_tcl` export with its
own cells. Use `-include_layout` to retain diagram placement. The same
name and root-relative path rules apply. Replay the ordered `bd` list
after `ip`, before handwritten HDL. A generated `NAME_wrapper` entity
belongs to the top library. For a wrapper-only top use `sources = []`,
as in the [working Zynq example](probes/vivado/bd/shiran.toml). Do not
list generated products in `sources`. Neither exports nor wrappers are
added implicitly to tests. The combined SystemVerilog and software
example here remains illustrative.

```toml
[ip.tick]
script = "ip/tick.tcl"

[bd.soc]
script = "bd/soc.tcl"
```

**`config/software.toml`**

```toml
[domain.bare]
target = "zynq"
processor = "ps7_cortexa9_0"
os = "standalone"
bsp = { stdin = "ps7_uart_1", stdout = "ps7_uart_1" }

[app.blink]
domain = "bare"
sources = ["sw/common/gpio.c", "sw/blink/main.c"]
include_dirs = ["sw/include"]

[app.diagnostics]
domain = "bare"
sources = ["sw/common/gpio.c", "sw/diagnostics/main.c"]
include_dirs = ["sw/include"]

[boot.normal]
app = "blink"
fsbl = true
bitstream = true

[boot.service]
app = "diagnostics"
fsbl = true
bitstream = true
```

**Implemented hand-off:** `shiran export hw --target zynq` uses the same
target, optional profile, release pin, ordered block designs and constraints
as a hardware build. No software tables or paths to previous builds are
needed. For a supported VHDL or wrapper-only target, it produces a fixed
`design.xsa` and the `design.bit` from that archive. These are generated
outputs, not manifest inputs. See the [Zynq fixture](probes/vivado/bd/shiran.toml).

**Implemented platform:** `shiran processors --target zynq` lists CPUs
from a fresh export and does not need a domain. `shiran platform bare`
takes the target and optional `profile` from `[domain.bare]` and makes
its own fresh export. Use `processor = "ps7_cortexa9_0"` or
`"ps7_cortexa9_1"` and `os = "standalone"`. The domain name starts
with a letter; `boot`, `qemu` and `zynq_fsbl` are reserved. The generated
platform includes the domain BSP and the default FSBL. The
[working example](probes/vivado/bd/shiran.toml) uses a wrapper-only target
and leaves the BSP at its vendor defaults.

**Optional standalone BSP:** use the inline `bsp` table above or a
`[domain.bare.bsp]` subtable, not both. Omitted keys keep their vendor
defaults. These are application-domain settings, not FSBL settings.

| Key | Value |
|---|---|
| `stdin`, `stdout` | Peripheral instance name or `"none"`. Unified requires matching effective streams. |
| `sleep_timer` | Timer instance: classic PS7 global timer or TTC; Unified `xiltimer` sleep timer. |
| `ttc_select_cntr` | Integer `0`–`2`, only with an explicit classic TTC `sleep_timer`. |
| `xil_interrupt` | Boolean, only on classic releases providing the interrupt wrapper option. |

Instance names are literal identifiers (ASCII letters, digits and `_`,
not starting with a digit). The selected hardware and release must support
the requested options. See [Configure a standalone BSP](README.md#configure-a-standalone-bsp).

**Implemented application:** `shiran app check` in that example builds
the selected domain's hardware and platform, then compiles the named
application against the published BSP. `[app.NAME]` requires `domain`
and a non-empty ordered `sources` list of literal `.c`, `.cc`, `.cpp`
or `.cxx` paths. The optional
`include_dirs` list follows the BSP headers in search order. Both lists
resolve from the root manifest, not the fragment. No globs or HDL sets.
Use one `main` per application. Vitis supplies the default application
linker script and startup specs; do not add these generated files to the
manifest. The current ELF checks require PS7 DDR. See
[Build a standalone C or C++ application](README.md#build-a-standalone-c-or-c-application).
No machine-local compiler path belongs in these tables.

**Implemented boot flow:** `shiran boot service` selects exactly
`[boot.service]`. In the illustrative project above that means
`diagnostics → bare → zynq`. In the [runnable fixture](probes/vivado/bd/shiran.toml)
it means `check → bare → board`. The required fields are `app`, `fsbl = true`
and `bitstream = true`. The selected application must target a standalone
domain on `ps7_cortexa9_0`. Its domain is the only source of the hardware
target and optional profile. A fresh build supplies the default FSBL,
the bitstream from the same XSA and the selected application ELF, in that
order. Bootgen assembles a plain `BOOT.BIN`. Named images are alternatives,
not multiple simultaneous applications. See
[Assemble a Zynq-7000 boot image](README.md#assemble-a-zynq-7000-boot-image).

A domain binds to the base target unless it also names an allowed `profile`.
Never use the last XSA found on disk. Pick the software adapter for the
selected tools; BSP intent belongs here, SDK/Vitis workspace paths and
adapter-specific option names do not. Building an image does **not** flash it.

`shiran flash NAME` uses the same `[boot.NAME]` definition. Server, Vitis
target name, QSPI type, byte offset and the choice of `--dry-run` or
`--write` are explicit CLI arguments, never manifest defaults. See
[QSPI flash programming](README.md#programme-zynq-7000-qspi-flash-experimental).

### Fragment rules

- The root owns `schema`, `name`, `vivado`, `[dependencies]` and `include`.
  List fragment paths explicitly, relative to the root. No nested includes,
  implicit directory scans, globs for configuration files or local overrides.
  Missing or repeated fragments are errors.
- Parse each file as independent TOML, then collect whole definitions by
  kind and name before resolving references. Different files can define
  `test.flags` and `test.traffic`, but never two parts of `test.flags`.
  `[simulation]` is a singleton. Report both locations on a conflict.
  No last-file-wins behaviour, list concatenation or include-order precedence.
- All project paths in fragments are relative to the owning `shiran.toml`.
  For example, `sw/blink/main.c` is under `sw/`, not `config/sw/`. Moving
  a section needs no path edits. Preserve file ownership when editing:
  changing an IP should not flatten the project or rewrite other fragments.

## 6. Reusing a local project

A fragment belongs to one project. A path dependency has its **own**
`shiran.toml` and can be used independently, including as a Git submodule.

**`common-rtl/shiran.toml`**

```toml
schema = 1
name = "common-rtl"

[set.types]
language = "vhdl-2008"
library = "support"
files = ["rtl/**/*.vhd"]
```

**`loop/shiran.toml`** (a sibling of `common-rtl`)

```toml
schema = 1
name = "loop"

[dependencies]
common = { path = "../common-rtl" }

[set.engine]
library = "engine"
files = ["rtl/*.vhd"]

[set.bench]
library = "support"
files = ["sim/*.vhd"]

[test.passthrough]
simulators = ["nvc", "ghdl"]
top = "support.passthrough_tb"
sources = ["@bench", "@engine", "@common:types"]
```

`"@common:types"` is shorthand for `{ project = "common", set = "types" }`.
`common` is a local alias, not a logical HDL library. Resolve the selected
set's files, headers and fragments from `common-rtl/`, keeping its library
and language. No automatic fetching, importing the dependency's tests or
inheriting its tool settings. Select the sets that provide the required
HDL; a path declaration alone adds no files. Report missing manifests,
unknown aliases or sets, and project cycles with the reference chain.

For example, `passer` uses `support.widths` and its bench instantiates
`engine.passer`. The required file order is:

| Step | Logical library | Source relative to its project |
| --- | --- | --- |
| 1 | `support` | `common-rtl`: `rtl/pkg/z_widths.vhd` |
| 2 | `engine` | `loop`: `rtl/b_core.vhd` |
| 3 | `support` | `loop`: `sim/a_bench.vhd` |

There is **no** compilation cycle. Compiling each library as an indivisible
batch would invent one. The same applies to source sets and project roots.

## Selecting and ordering HDL

1. **Select files.** In target/test `sources`, accept paths, globs and set
   references. In a set, `files` contains paths or globs. `*` matches within
   a path component; `**` as a whole component matches zero or more directories.
   Use `/` in patterns and `./@file.vhd` for a literal leading `@`. Expand
   from the owning project, not the caller's directory or a shell. Fail on
   unmatched patterns. Reject duplicate selection of the same file in the
   same library with both origins. Never treat headers as extra compilation
   units just because they are reachable via `include_dirs`.
2. **Infer dependencies by default.** Index design units in the selected
   sources by logical library, kind and language-aware name. Resolve VHDL
   `work` to the current file's library; account for package uses, contexts,
   secondary units and direct entity instantiations. For SystemVerilog,
   account for package references and active includes with the applicable
   search paths and defines. Track headers as inputs. Distinguish analysis
   prerequisites from binding at elaboration; a component or module instance
   need not force a compile edge. Recognise tool-provided libraries.
3. **Plan files, not groups.** Lift unit dependencies to file prerequisites,
   respecting declarations within a file. Topologically order selected files
   across all sets, libraries and projects. Break ties deterministically by
   project identity, logical library and normalised relative path, never
   filesystem enumeration, fragment order or absolute checkout path. Explain
   missing or ambiguous providers and show files and units in a dependency
   cycle. Never fall back silently to list order.
4. **Opt out deliberately.** Set `order = "explicit"` on a single `[target.NAME]`
   or `[test.NAME]` to bypass inference for that plan. Expand its `sources`
   left to right, inserting each set's `files` in place and sorting each
   glob's matches by relative path. Use literal paths for precise control.
   This does not change other consumers of a shared set. Neither mode sorts
   XDC constraints or include search paths.

## Design requirements and remaining limits

The following are design requirements, not additional accepted keys.
Windows path behaviour still needs native testing. Persistent analysis
reuse covers NVC and GHDL, not XSim.

1. **Names.** `name` identifies the project; table keys identify objects
   within their kind. Reject unknown fields, duplicate identities, dangling
   references and names that collide as output paths on Windows.
2. **Languages.** Infer `.v` as Verilog-2001, `.sv` as SystemVerilog and
   `.vhd`/`.vhdl` as VHDL-2008. Use a set to specify another supported
   language/revision or library. Default to the tool's working library.
   `library.unit` qualifies a top; an unqualified top uses the default.
   Reject unsupported dialects instead of silently downgrading them.
3. **Reproducibility.** `vivado` is a release string required for Vivado
   operations, including XSim. No automatic migration. Report resolved tool
   versions. Keep paths to executables, licence settings and environment
   workarounds in a separate machine-local configuration. A tracked IP or BD Tcl
   script is executable project source, not a machine setup hook.
   `shiran upgrade --vivado RELEASE [--target T] [--profile P]` checks a
   newer series by clean synthesis and prepares replacement Tcl for the
   selected IP and block designs. It changes neither the scripts nor the
   project-wide pin. Keep the old pin until all affected targets have
   been reviewed; see the [upgrade workflow](README.md#review-a-vivado-release-upgrade).
4. **Reuse.** Share analysis only for matching tools, versions, languages,
   libraries and ordered inputs (including headers and compile options).
   Top and generic/parameter changes can require new elaboration; runtime
   arguments and waveform requests belong to the run unless the simulator
   also needs a different elaboration mode. Keep logs and waves per run.

## Decisions to review as support expands

- The planner uses `vhdl_syntax` and `sv-parser`. Check more real-world
  designs and Windows builds before extending dialect support.
- Are narrowly scoped profiles enough, or do real projects need different
  source lists on the same board? For now use another target sharing sets.
