## `[target.NAME]` {#target .page}

Define one hardware design and the defaults for building it. This is the base target in `probes/vivado/shiran.toml`:

```toml
[target.board]
part = "xc7z020clg400-1"
top = "blinky"
sources = ["blinky.vhd", "@logic"]
constraints = ["pins.xdc", "clock.xdc"]
parameters = { BITS = 12 }
profiles = ["small"]
```

### `part`

Required Vivado part string including package and speed grade. Use the device name, not the board name. Begin with an ASCII letter or digit. The remaining characters may also include `-`, `_` and `.`.

### `top`, `sources` and `order`

`top` and `sources` are required. `order` defaults to `"auto"`. See [Selecting and ordering HDL](#ordering). Don't include generated files in the source list.

### `constraints`

Ordered array of relative `.xdc` paths. The default is empty. Synthesis and XPR export can run without constraints; implementation requires them. List each file once. Vivado reads the target's constraints first and then the selected profile's. Treat XDC as executable Tcl.

### `profiles` and `parameters`

`profiles` lists the names of the [profiles](#profile) this target allows. It defaults to an empty array and doesn't select a profile. `parameters` supplies optional [top-level overrides](#target-parameters) before any profile is applied.

### `ip` and `bd`

Optional arrays of names, both empty by default. For example, `ip = ["tick"]` replays [ip.tick](#ip-table) and `bd = ["soc"]` replays [bd.soc](#bd-table). All standalone IP precedes all diagrams, in the declared order within each list. Names and generated wrappers must not collide.

### `runs`

Optional [Vivado strategies and directives](#runs). Omitting this table leaves ordinary non-project commands at their defaults.

## `[target.NAME.parameters]` {#target-parameters .page}

Each entry overrides a value generic of the top VHDL entity or a parameter of the top module. Supply an integer or a boolean. Omit the table to leave all values to the HDL.

```toml
[target.mixed.parameters]
Bits = 12
Invert = false
```

This is the long form of `parameters = { Bits = 12, Invert = false }` in `[target.mixed]`. Module names are case sensitive. For a known module top a boolean becomes `1` or `0`. VHDL generic names fold case and use boolean literals.

In automatic order *shiran* checks names against the parsed top entity or module before launching Vivado. It can't do this for configuration tops, generated wrappers or explicit order. With explicit mixed-language order spell names exactly as declared. Check bindings in `vivado.log`: Vivado can warn about an unknown override, use the default and still finish synthesis.

## `[profile.NAME]` {#profile}

A profile changes parameters or adds constraints without creating another target. It doesn't change the part, sources, run settings or tests. Profiles don't inherit from one another.

```toml
[profile.small]
parameters = { BITS = 8 }
constraints = ["small.xdc"]
```

### `constraints`

Optional ordered array of relative `.xdc` paths appended to the target's list, empty by default. The example requires an existing `small.xdc` not already selected by the target. Omit this field if only the divider width changes.

### Selecting a profile

List `"small"` in the target's `profiles` and request `--profile small` explicitly. For software choose the profile in the [domain](#domain). The optional [parameters table](#profile-parameters) changes only the values you specify.

## `[profile.NAME.parameters]` {#profile-parameters}

Use the same key and value rules as [target parameters](#target-parameters). This alternative to the inline entry changes only `BITS`; other target parameters retain their values.

```toml
[profile.small.parameters]
BITS = 8
```

## `[target.NAME.runs]` {#runs .page}

Select named strategies from the pinned Vivado release. Leave either key out to retain the normal settings for that part of the build. The string must match the Vivado name exactly, without extra whitespace.

```toml
[target.board.runs]
synthesis_strategy = "Flow_PerfOptimized_high"
implementation_strategy = "Performance_Explore"
```

### `synthesis_strategy`

Optional string selecting the synthesis preset. For non-project builds *shiran* reads the changed properties of a Vivado run in memory and applies them to the build commands. Check `vivado.log` for the actual arguments. A missing preset or an option that can't be translated fails the operation.

### `implementation_strategy`

Optional string selecting implementation settings. A strategy can also enable steps such as power or physical optimisation. `synth` stops before resolving the implementation preset. A tool-free plan shows your choices without looking them up in Vivado.

## `[target.NAME.runs.directives]` {#directives}

Set a directive on a particular step, with or without a strategy. The explicit value replaces that step's directive from the strategy. Omit the key to leave it unchanged. Each value is an exact, non-empty Vivado directive name. Availability depends on the step and the installed release.

```toml
[target.board.runs.directives]
place_design = "Explore"
route_design = "NoTimingRelaxation"
```

| Key | Step affected |
| --- | --- |
| `synth_design` | RTL synthesis, for example `"Default"`. |
| `opt_design` | Logic optimisation, for example `"Explore"`. |
| `place_design` | Placement, for example `"Explore"`. |
| `phys_opt_design` | Enables physical optimisation after placement, for example `"Explore"`. |
| `route_design` | Routing, for example `"NoTimingRelaxation"`. |
| `post_route_phys_opt_design` | Enables physical optimisation after routing, for example `"Explore"`. |

## `[ip.NAME]` {#ip-table .page}

Define a standalone catalogue IP module. Use the exact module name, not its VLNV. For a counter named `tick`:

```toml
[ip.tick]
script = "tick.tcl"
```

### `script`

Required relative `.tcl` file from the pinned Vivado release. To export an existing IP from a trusted project use a new filename in the Vivado Tcl Console:

```tcl
write_ip_tcl [get_ips tick] tick.tcl
```

Alternatively use [ip create](#ip-create) or [ip edit](#ip-edit). Put the reviewed file beside the manifest for this example. Enable it with `ip = ["tick"]` on the target. The script must create one unlocked module named `tick`. It owns the version and parameters; there is no second set of IP properties in the manifest.

Vivado generates the XCI and synthesis products on each build. Use a component declaration in VHDL as in `probes/vivado/ip/counter.vhd`. This doesn't add a simulation model to your tests.

## `[bd.NAME]` {#bd-table}

Define a block design and its generated VHDL wrapper. Use the exact diagram name. A wrapper-only target for the PS7 example looks like this:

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

### `script`

Required relative `.tcl` file for one non-empty diagram, normally from [bd create](#bd-create) or [bd edit](#bd-edit). For an open, current diagram in the pinned release, export to a new file with:

```tcl
validate_bd_design
save_bd_design
write_bd_tcl -include_layout soc.tcl
```

Vivado generates `soc_wrapper.vhd` in the top library before reading handwritten HDL. A handwritten VHDL top can instantiate `entity work.soc_wrapper` in that library. Don't list the wrapper as a source or diagram cells as standalone IP. Use distinct, self-contained exports. External IP repositories and RTL module references inside diagrams aren't resolved.
