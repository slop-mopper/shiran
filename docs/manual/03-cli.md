# Command line

## Invocation {#cli}

Use `shiran COMMAND` in the project directory. The options below apply to all commands. `-V` or `--version` prints the executable version. Use [help](#help) to look up the arguments of a particular command.

### `--manifest FILE`

The default is `shiran.toml` in the current directory. *shiran* uses the directory containing the selected file as the project root. For example, from the source checkout:

```sh
shiran --manifest probes/sim/xsim.toml plan --test mixed
```

Paths in this manifest start at `probes/sim`. Command-line paths such as `--output` still start at the current directory. Discovery, XPR import and licence display don't require a manifest.

### `-v`, `--verbose`

Stream the full Vivado transcript to standard error. Normally the console shows progress, timing, critical warnings and errors, and counts ordinary warnings. The switch doesn't change the saved log, which diagnostics fail the build, or the output of other tools.

```sh
shiran build --verbose
```

### `--no-global-config`

Ignore the [per-user file](#machine), even if it's malformed. The checkout file and environment overrides still apply.

### Exit status

In a script, check the exit status before consuming the printed paths. A failing command returns a non-zero status and may leave diagnostic files or intermediate checkpoints. A [timing exception](#timing) can return success **with a warning**.

## `help` {#help}

List the commands or follow a command name down to a particular subcommand. These forms work without a project or tool installation:

```sh
shiran --help
shiran help export
shiran help export xpr
shiran export help xpr
shiran test --help
```

`-h` gives the short help. `--help` gives the full description, including defaults and any list of permitted values. In this manual's syntax examples, square brackets enclose optional arguments, a vertical bar separates alternatives and `...` means the preceding argument can be repeated. Replace capitalised names with your values.

## `licences` {#licences .page}

Print the executable's licence and the bundled third-party notices. No project, network connection or toolchain is needed.

```sh
shiran licences
shiran licences > licences.txt
```

`licence`, `licenses` and `license` are aliases. The licence of *shiran* is MPL-2.0. The notices don't provide licences for the tools, devices or IP your project uses.

## `tools` {#tools}

Use [discover](#discover) to find installations on a machine and [list](#list-tools) to see which ones a particular project would use. Neither subcommand installs anything or launches a tool.

```sh
shiran tools --help
```

If a path appears in discovery but the project selects another installation, check the [selection order](#machine). Once the paths are correct, run [doctor](#doctor) to check the versions.

## `tools discover` {#discover}

Find candidate launchers without executing them or reading any project or machine settings.

```text
shiran tools discover [ROOT ...]
```

```sh
shiran tools discover
shiran tools discover /opt/Xilinx /opt/AMD
```

With no roots, the command checks common installation layouts under `/opt/Xilinx`, `/opt/AMD` and `/opt/vivado` on Linux, or `C:/Xilinx`, `C:/AMD` and `C:/AMDDesignTools` on Windows. Explicit roots replace those locations and must exist. Both forms also search `PATH`.

Each result gives the tool name and launcher path, separated by a tab. Discovery checks common `bin`, product and release subdirectories. It doesn't search every subdirectory or infer the version from the directory name. If the launcher isn't listed, supply a more specific root or [configure it explicitly](#machine).

## `tools list` {#list-tools}

Resolve paths for the selected project without starting the tools. Compare these two listings to see which choices came from your per-user file:

```sh
shiran tools list
shiran --no-global-config tools list
```

Check the configuration paths and the origin of each setting. Environment entries show names rather than values. A missing optional tool needn't prevent a build. The list shows requested library mappings without making any links; use [doctor](#doctor) to exercise the selected installation.

## `doctor` {#doctor .page}

Check the root project, then probe the tools required for its declared operations. Use `doctor` when you set up a checkout or change an installation.

```sh
shiran doctor
```

Depending on the project, *shiran* checks NVC and GHDL version banners, the exact Vivado release, XSim companion tools, the Vitis interpreter and series, ARM compiler drivers and Bootgen. It uses temporary storage and reports retained logs for failed probes. It doesn't build the design or connect to hardware.

If the project has several tests, this check may need tools you don't need for a single filtered run. To separate a project error from a launcher problem, run [check](#check) first. If that succeeds, compare the resolved path with the installation you intended to use. An unusable explicit path stops selection rather than falling back to `PATH`.

## `check` {#check}

Validate the root project's declarations without Vivado, Vitis or a simulator.

```sh
shiran check
shiran --manifest probes/vivado/bd/shiran.toml check
```

The second example runs from the repository root. A successful check reports counts of sets, hardware variants, tests, domains, applications and boot images.

*shiran* expands the root source sets and checks each target with and without its enabled profiles, each declared test and simulator selection, and each software chain. It loads local dependencies to resolve references, but doesn't run an independent check of the dependency projects' other designs. Unused definitions, such as a profile no target enables, don't form a build.

`check`, `plan` and `sources` ignore machine settings and don't create `.shiran/`. Automatic Verilog analysis uses an empty temporary directory to keep unrelated files out of include searches. All three commands can therefore run on a machine without vendor tools, provided the sources and temporary storage are available.

The checks stop short of executing Tcl, querying installed strategies, elaborating the HDL or checking timing. A target that can be synthesised without constraints may still need XDC for implementation.

## `plan` {#plan .page}

Resolve the settings for one operation. Use one selector at most. Without one, a single test or hardware target is unambiguous. To inspect software, select it by name.

```text
shiran plan [--target NAME] [--profile NAME]
shiran plan --test NAME [--simulator nvc|ghdl|xsim]
shiran plan --domain NAME | --app NAME | --boot NAME
```

### Hardware and simulation

From the repository root:

```sh
shiran --manifest probes/vivado/shiran.toml plan \
  --target board --profile small
shiran --manifest probes/sim/shiran.toml plan \
  --test vhdl --simulator ghdl
```

The hardware plan shows the selected part, release, ordered inputs, parameters, constraints and run overrides. Omit `--profile` for the base target. The test plan shows simulators, limits and elaboration inputs. `--simulator` requires `--test` and must select a declared simulator.

### Software

From `probes/vivado/bd`:

```sh
shiran plan --domain bare
shiran plan --app check
shiran plan --boot service
```

Each plan includes the prerequisites of the named product. The domain selects the hardware target and profile; you can't override either in a software plan.

## `sources` {#sources}

Print the ordered handwritten HDL inputs for one design. Each line gives an index, logical library and path. Use `--test NAME` or `--target NAME` if the manifest contains more than one design.

```sh
shiran --manifest probes/sim/xsim.toml sources --test mixed
shiran --manifest probes/vivado/shiran.toml sources --target board
```

A wrapper-only target has no handwritten files, so the listing can be empty. Use `plan` to see the block designs and standalone IP. `sources` doesn't check which simulators can run a test.
