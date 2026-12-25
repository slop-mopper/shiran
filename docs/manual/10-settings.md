## Machine settings {#machine .page}

Use the same optional tables in the per-user and checkout files. Neither file is created or rewritten by *shiran*. Don't add `schema`, a project name or design settings to either file.

### Per-user file

On Linux use `$XDG_CONFIG_HOME/shiran/config.toml`. If `XDG_CONFIG_HOME` is unset, empty or relative, *shiran* uses `$HOME/.config/shiran/config.toml`. On Windows use `%APPDATA%\shiran\config.toml`. The base directory must be absolute.

This file is useful when you need the same installation for several projects or want to [import an XPR](#import-xpr) before creating a manifest.

### Checkout file

Put `shiran.local.toml` beside the actual root manifest, even when it has another name. For XPR import put it beside the saved `.xpr` instead. Files beside fragments and dependencies don't contribute settings. Keep the checkout file out of version control.

### Which value takes effect?

For launcher paths, *shiran* tries an explicit [environment override](#environment) first, then the checkout setting, then the per-user setting. With no explicit choice, it uses installation-relative lookup where applicable or searches `PATH`. An unusable explicit selection fails instead of silently switching installations.

Paths are resolved individually. Environment entries merge by variable name, whereas a checkout's [library list](#installation-table-library-files) replaces the whole list for that release. To see where each choice came from, compare:

```sh
shiran tools list
shiran --no-global-config tools list
```

`--no-global-config` skips only the per-user file. It doesn't turn off checkout settings or environment variables. A malformed checkout file still needs correcting. `check`, `plan`, `sources` and `tools discover` ignore both files.

::: caution
Both files can select executable code and change the environment of vendor processes. Review unfamiliar settings before running the tools.
:::

## `[simulators]` {#simulators .page}

Set the paths to standalone simulator executables, not their installation directories. Either entry may be omitted.

```toml
[simulators]
nvc = "/opt/nvc/bin/nvc"
ghdl = "/opt/ghdl/bin/ghdl"
```

### `nvc`

Absolute path to the NVC executable. `SHIRAN_NVC` overrides the configured path. With neither setting *shiran* searches `PATH` for `nvc`.

### `ghdl`

Absolute path to the GHDL executable. `SHIRAN_GHDL` overrides the configured path. With neither setting *shiran* searches `PATH` for `ghdl`.

The table locates programs; it doesn't decide which simulations run. Set [simulators in the project](#simulation-simulators) to select them. XSim belongs to the Vivado installation, not this table.

## `[vivado."RELEASE"]` {#installation-table}

Quote the release to keep the dot inside the TOML key. Match the whole project pin, including any patch suffix. All paths are literal absolute paths; the shell doesn't expand `~` or variables.

```toml
[vivado."2023.1"]
path = "/opt/Xilinx/Vivado/2023.1"
vitis = "/opt/Xilinx/Vitis/2023.1"

[vivado."2025.2"]
path = "/opt/AMD/2025.2/Vivado"
```

### `path`

Optional Vivado installation directory **containing** `bin`. Don't include `bin/vivado` here. For a one-off executable path use `SHIRAN_VIVADO` instead.

### `vitis`

Optional Vitis installation directory containing `bin`. If no path or launcher override is specified, *shiran* looks beside the selected Vivado before trying `PATH`. It recognises both `Vivado/RELEASE` and `RELEASE/Vivado` layouts. Companion tools are located relative to that installation.

### `library_files`

Optional Linux-only array of individual libraries. The default is empty. Use `library_files = []` in a checkout to disable inherited links for this release. See [library filenames](#library-files).

### `env`

Optional table of [environment variables](#vendor-env) for this release. You can supply `env` or `library_files` without setting `path`.

## Library filenames {#library-files .page}

If Vivado can't find a particular shared object, first identify the name it requested and obtain an ABI-compatible library from a trusted source. Adding an entire system directory to `LD_LIBRARY_PATH` can also replace unrelated libraries that Vivado supplies.

On Linux use absolute paths to regular files. A symbolic link resolving to a file is also valid. For example, to make two libraries available to Vivado 2025.2, add this to the per-user file:

```toml
[vivado."2025.2"]
library_files = [
  "/opt/compat/lib/libexample.so.1",
  { source = "/opt/compat/lib/libother.so.2.7", target = "libother.so.2" },
]
```

### `source`

A string entry makes the library available under its own filename, here `libexample.so.1`. To choose another name, use an inline table. `source` in that table is the absolute path to the actual file.

### `target`

Required with `source`. A unique, non-empty filename, not `.` or `..`. No directory components, `/`, `\` or NUL characters are permitted. In the example Vivado sees the second file through a link named `libother.so.2`. A different link name doesn't change the library's ABI.

### Check the loader path

`shiran tools list` shows the mappings without creating links. `shiran doctor` exercises them when it probes Vivado. For XPR import without a manifest, try a reference-mode dry run.

For a Vivado launch *shiran* creates the links in a private temporary directory. That directory comes first in `LD_LIBRARY_PATH`, ahead of the path chosen by `SHIRAN_VIVADO_LD_LIBRARY_PATH`, `env.LD_LIBRARY_PATH` or the inherited environment, in that order. Use a temporary path without `:`, `;` or `$`. Normal return or failure removes the links.

Only Vivado and its descendants receive the link directory. Neither the calling shell nor an independently launched Vitis or simulation process inherits this addition.

## `[vivado."RELEASE".env]` {#vendor-env .page}

Set literal environment variables for the selected release's vendor processes, including the software tools. This doesn't change the environment of *shiran*, NVC or GHDL. The table defaults to empty.

For example, if the linker used by XSim needs an extra directory of startup objects, add the following to the per-user file, replacing the example paths:

```toml
[vivado."2025.2".env]
LIBRARY_PATH = "/opt/compat/startup"
LD_LIBRARY_PATH = "/opt/compat/runtime"
```

### Variable names and values

Each key is a non-empty variable name without `=`. Names beginning with `SHIRAN_` are reserved, regardless of case. Values are strings, not shell expressions. Neither names nor values may contain NUL. A value replaces the inherited variable rather than appending to it. Include the complete path list you need.

`LIBRARY_PATH` affects link-time searches by GCC. `LD_LIBRARY_PATH` affects the dynamic loader on Linux. If a compiler can't locate a startup object, changing the runtime loader path alone may not help.

### Checkout overrides

Suppose only this checkout needs a different startup object directory. Put this in `shiran.local.toml`:

```toml
[vivado."2025.2".env]
LIBRARY_PATH = "/opt/compat/alternate"
```

The per-user `LD_LIBRARY_PATH` is retained. Matching is by individual variable name, case-insensitively on Windows. `tools list` and `doctor` show the origins and variable names, not their values.

## Environment overrides {#environment .page}

Set these in the shell or CI job, not in a TOML `env` table. For launcher overrides use absolute paths to executable files. For example, to check another GHDL executable for one run in a POSIX shell:

```sh
SHIRAN_GHDL=/opt/ghdl/bin/ghdl shiran test vhdl --simulator ghdl
```

### Tool paths

| Variable | Selection |
| --- | --- |
| `SHIRAN_NVC` | NVC executable. |
| `SHIRAN_GHDL` | GHDL executable. |
| `SHIRAN_VIVADO` | Pinned Vivado launcher, also used to locate XSim. |
| `SHIRAN_VIVADO_UPGRADE` | Destination Vivado for [upgrade](#upgrade), independent of the original. |
| `SHIRAN_XSCT` | Classic Vitis `xsct` launcher. |
| `SHIRAN_VITIS` | Unified Vitis launcher. |
| `SHIRAN_ARM_GCC` | ARM bare-metal C compiler, normally found relative to Vitis. |
| `SHIRAN_ARM_GXX` | ARM bare-metal C++ compiler, normally beside GCC. |
| `SHIRAN_BOOTGEN` | Bootgen executable, normally beside the Vitis launcher. |
| `SHIRAN_PROGRAM_FLASH` | Program Flash executable, normally beside the Vitis launcher. |

Keep the compilers with their intended Vitis release. Reporting a compiler version and checking the target doesn't prove where a driver came from.

### Vivado loader variables

On Linux, `SHIRAN_VIVADO_LD_PRELOAD` and `SHIRAN_VIVADO_LD_LIBRARY_PATH` override the release's `LD_PRELOAD` and `LD_LIBRARY_PATH` for the Vivado launch. Any [selective links](#library-files) still come first.

### Simulator cache inputs

For a wrapper, `SHIRAN_NVC_CACHE_INPUTS` and `SHIRAN_GHDL_CACHE_INPUTS` list absolute paths to additional files or directories. See [Reusing analysis](#cache) for the path separator and invalidation rules.
