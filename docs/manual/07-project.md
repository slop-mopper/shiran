# Configuration

## Project root {#root}

A project has one root TOML file, normally `shiran.toml`. Put the project keys before the first table. This complete example uses [bench.vhd](#first-test) from the first tutorial:

```toml
schema = 1
name = "counter-test"

[test.counter]
top = "bench"
sources = ["bench.vhd"]
simulators = ["ghdl"]
```

Run `shiran check` to inspect the project, then `shiran test counter` with GHDL installed. [Machine settings](#machine) belong in separate files. Other examples in this reference are extracts: add the tables you need to the project that owns their inputs.

### `schema`

Required integer. The implemented schema is `1`. Don't quote the number.

### `name`

Required project name, a string with at least one non-whitespace character. `"counter-test"` names the project, whereas `counter` identifies the test on the command line.

### `vivado`

Exact release string, for example `vivado = "2023.1"`. Required for Vivado, XSim and the software flow. Omit it for a project using only NVC or GHDL. Set the release here and its installation path in [the release table](#installation-table).

### `include`

Optional array of literal relative fragment paths. For instance, this root file shares definitions between two fragments:

```toml
schema = 1
name = "instrument"
vivado = "2023.1"
include = ["config/rtl.toml", "config/boards.toml"]
```

Fragments contain whole definitions such as `[set.logic]` or `[target.board]`. They can't repeat root keys, include more files or declare dependencies. Paths inside both fragments still start beside the root file. Globs and repeated fragments are rejected. Definitions don't merge field by field: keep a target and its nested tables in the same file.

## Names and paths {#names .page}

### Definition names

In a heading such as `[set.NAME]`, replace `NAME` with a non-empty name made of ASCII letters, digits, `_` and `-`. Reference it with the same spelling. Within a kind, names differing only in case are duplicates, even across fragments. A target and a set can have the same name. Use only the documented keys.

### HDL names

A basic VHDL identifier starts with an ASCII letter. Continue with letters, digits or single underscores. Don't end it with an underscore or use two consecutive underscores. VHDL identifiers and logical library names compare without regard to case. Use basic identifiers for IP and diagram names too, but match the spelling of the Vivado export exactly.

A simple Verilog identifier starts with an ASCII letter or `_`. It can then contain letters, digits, `_` and `$`. Module and parameter names are case sensitive. For example, `Bits` and `BITS` can refer to different parameters.

### Path ownership

Project inputs use relative paths. A dependency owns the paths in its sets. A fragment doesn't change the owner. A command-line output path, in contrast, starts at the shell's working directory. On Unix, avoid literal backslashes in HDL and include paths: Vivado can interpret them as separators.

## `[dependencies.ALIAS]` {#dependencies}

Declare local projects in the root file. There's no remote fetch. For example, the two projects here are siblings:

```toml
[dependencies.common]
path = "../common"

[set.local]
files = ["rtl/register.vhd"]

[test.register]
sources = ["@common:types", "@local", "tb/register_tb.vhd"]
top = "register_tb"
simulators = ["nvc"]
```

### `path`

Required non-empty relative path to a directory containing `shiran.toml`. The `types` set above comes from `../common/shiran.toml`. The full form of the reference is `{ project = "common", set = "types" }`. Put it in `sources` in place of `"@common:types"`.

Only named sets are selected. The other project's tests, tool settings and simulation defaults don't become yours. Reaching one project through several paths doesn't reload it. Cyclic dependencies are rejected.

## `[set.NAME]` {#set .page}

Group HDL that shares a library and compilation settings. Use `@NAME` or `{ set = "NAME" }` in a target or test's `sources` to select it.

```toml
[set.logic]
language = "vhdl-2008"
library = "logic_lib"
files = ["divider.vhd", "widths.vhd"]

[set.board]
library = "board_lib"
files = ["rtl/board.sv", "rtl/register.v", "rtl/settings.sv"]
include_dirs = ["rtl/include"]
defines = ["USE_OFFSET", "OFFSET=1"]
```

### `files`

Required non-empty array of relative file names or patterns such as `"rtl/**/*.vhd"`. Put set references in `sources`, not here. An entry containing `*` is expanded as a glob. Each glob must match at least one file. Matches are sorted, skipping `.shiran/` directories, before analysis order is calculated.

A file selected twice in the same library is an error, even through a symbolic link. Keep header files out of the source list; include them from a compilation unit.

### `language`

Optional string applying to every file in the set. If omitted, *shiran* uses each file's extension: `.vhd` or `.vhdl` selects `"vhdl-2008"`, `.v` selects `"verilog-2001"` and `.sv` selects `"systemverilog"`. Specify the language for other extensions.

### `library`

Optional logical library, default `"work"`. Vivado maps `work` to `xil_defaultlib`. Don't select both spellings as separate libraries in the same hardware build.

### `include_dirs`

Optional ordered array of relative directories for Verilog and SystemVerilog. Each must exist. The default is empty. For a set from another project the search paths start in that project.

### `defines`

Optional array of distinct macro definitions. Use `NAME` or `NAME=value` without a command-line prefix. Values must be non-empty and contain only ASCII letters, digits, `_`, `.`, `+` or `-`. The default is empty. Neither macros nor include directories apply to VHDL. See [preprocessing](#ordering-preprocessing) before combining sets.

## Selecting and ordering HDL {#ordering .page}

`[test.NAME]` and `[target.NAME]` share the following three fields. A list of sources answers “which files?”; by default *shiran* works out which ones have to be read first.

### `sources`

Required array. Mix relative files, globs, local sets and sets from [dependencies](#dependencies). These two selections are equivalent:

```toml
sources = ["@common:types", "@logic", "top.vhd"]
```

```toml
sources = [
  { project = "common", set = "types" },
  { set = "logic" },
  "top.vhd",
]
```

A loose file uses its extension and library `work` with no defines or include directories. An empty list is permitted for a hardware top supplied by a selected block design wrapper.

### `top`

Required string such as `"blinky"`, `"bench.stepper_tb"` or `"board_lib.MixedBoard"`. Omit the library prefix for `work`. The top can be a VHDL entity or configuration, a module or, for hardware, a generated VHDL wrapper.

### `order`

`"auto"` (default) orders files by analysis prerequisites across sets, libraries and projects. These include VHDL package references, direct entity instantiation and SystemVerilog package imports. Module binding can wait for elaboration. To instantiate a Verilog module from VHDL use a component, not a direct VHDL entity reference.

Use `order = "explicit"` when the parser can't represent the design. This retains expanded list order and skips HDL parsing. List providers before users and check `shiran sources`. Neither the existence of the top nor the spelling of its parameters can then be checked from declarations.

### Preprocessing

Test planning uses the declared macros. Target planning also sees `SYNTHESIS`. XSim can apply separate options per compilation unit. Vivado synthesis takes one environment for the entire run: all selected Verilog and SystemVerilog files must have identical ordered `defines` and `include_dirs`.

Keep a SystemVerilog package and its synthesis users in the same library. For multiple SystemVerilog files *shiran* requests `-sfcu`. This doesn't isolate Verilog-2001 macros. Avoid relying on directives carrying from one source into another.

## `[simulation]` {#simulation .page}

Declare defaults once for the root project's tests. Each field is optional here. A test can replace any of them, but a test with no effective simulator list can't run.

```toml
[simulation]
simulators = ["nvc", "ghdl"]
simulation_time = "100 ns"
wall_time = "30 s"
delta_cycles = 10000
xsim_pass = "STEPPER_COMPLETE"
```

### `simulators`

Array of distinct strings: `"nvc"`, `"ghdl"` or `"xsim"`. There is no inferred default. NVC and GHDL take only VHDL. Select only XSim for a test with Verilog or SystemVerilog inputs, and set [vivado](#root-vivado) in the root file.

### `simulation_time`

Positive integer and unit in a string. Units are `fs`, `ps`, `ns`, `us`, `ms`, `s` or `sec`. `"100 ns"` and `"100ns"` specify the same limit. There is no simulated-time bound by default. A clock that keeps toggling advances this time even when the bench has stopped checking the design.

### `wall_time`

Positive integer in `ms` or `s`, as a string. Default `"30 s"` **per process**, not per suite. This limits elapsed host time for analysis, elaboration and simulation, including a hung compiler. Raising `simulation_time` doesn't extend it.

### `delta_cycles`

Positive integer up to 4294967295. Default `10000`. This guards against a simulation that keeps processing events without advancing HDL time. Check for a zero-delay loop if this limit is reached.

### `xsim_pass`

Non-blank single-line string, default `"SHIRAN_PASS"`. Match the exact note for a VHDL top or the displayed line for a module. No control characters. It has no effect on NVC or GHDL. See [Completing a testbench](#completion).

## `[test.NAME]` {#test-table .page}

Declare one HDL test. This example selects a VHDL bench, changes its generic and overrides a project-wide simulator list:

```toml
[test.wrap]
top = "bench.stepper_tb"
sources = ["@bench", "@counter"]
order = "auto"
generics = { scenario = 0 }
simulators = ["ghdl"]
simulation_time = "200 ns"
wall_time = "60 s"
delta_cycles = 20000
```

### `top`, `sources` and `order`

The [HDL selection rules](#ordering) apply. `top` and `sources` are required. There is no implicit selection of a hardware target's HDL, IP products, diagram wrappers or profile.

### Simulation overrides

`simulators`, `simulation_time`, `wall_time`, `delta_cycles` and `xsim_pass` take the [simulation field types and units](#simulation). An omitted field inherits its project value, then its built-in default where one exists. A test list replaces the entire default list. In particular `simulators = []` doesn't mean “use the defaults”.

### `generics` or `parameters`

Use [generics](#test-generics) for a VHDL top and [parameters](#test-parameters) for a Verilog or SystemVerilog top. Both default to empty. Don't supply both kinds to one test.

### `plusargs`

Optional ordered array of XSim runtime arguments. It requires Verilog or SystemVerilog sources. Use `NAME` or `NAME=value` without a leading `+`. Start with an ASCII letter, digit or `_`. Subsequent characters can also include `.`, `=`, `+`, `-`, `:` or `/`. For example, for a bench that reads `seed` and `trace`:

```toml
[test.packet]
top = "PacketTB"
sources = ["rtl/packet.sv", "tb/packet_tb.sv"]
simulators = ["xsim"]
plusargs = ["seed=17", "trace"]
xsim_pass = "PACKET_COMPLETE"
```

## `[test.NAME.generics]` {#test-generics .page}

Set top-level VHDL generics at elaboration. For the `wrap` example, the following table replaces the inline `generics` entry. Don't supply both forms in the same file.

```toml
[test.wrap.generics]
scenario = 0
```

Each key is a [basic VHDL identifier](#names). `SCENARIO` and `scenario` would be duplicate keys. Values can be integers, floats, booleans or strings. A string supplies the text passed to the simulator. Use the representation it expects for the declared generic.

No value is supplied for an omitted generic. The bench's own default then applies if it has one. Simulator support for generic types can differ. In particular, Windows `xelab.bat` accepts only a restricted set of characters through this interface: ASCII letters and digits, `_`, `=`, `.`, `+` and `-`.

## `[test.NAME.parameters]` {#test-parameters}

Set case-sensitive parameters on a Verilog or SystemVerilog module top. For instance, if `PacketTB` declares parameters named `Length`, `CheckCRC` and `Mode`, add this to the same file as `[test.packet]`:

```toml
[test.packet.parameters]
Length = 128
CheckCRC = true
Mode = "loopback"
```

Each key is a simple Verilog identifier. Integers and finite floats are passed as numbers, and booleans as `1` or `0`. Simple strings are quoted for XSim; they must not contain double quotes, backslashes or control characters. The Windows `xelab.bat` restriction also applies here, so omit string overrides on Windows.

Use [plusargs](#test-table-plusargs) for arguments the simulation reads at run time rather than module parameters fixed at elaboration.
