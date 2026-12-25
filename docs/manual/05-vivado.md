# Vivado projects

## `import` {#import}

Start from a saved Vivado project rather than a manifest. The only supported input format is [XPR](#import-xpr). For an existing command-line project that needs a newer Vivado release, use [upgrade](#upgrade) instead.

```sh
shiran import --help
```

## `import xpr` {#import-xpr}

Convert the active hardware run pair of a saved project into a new [schema 1 manifest](#root) and Tcl exports. See [Import a Vivado project](#import-guide) for a worked example.

```text
shiran import xpr PROJECT.xpr (--reference-sources | --copy-sources)
                  [--dry-run] [--output DIRECTORY]
```

### Project and installation

Save the project and close Vivado. Keep the sources and the project directories beside the XPR. *shiran* reads the release from the XPR header and uses the [machine settings](#machine) beside that file and in your per-user configuration. There is no input manifest.

Vivado opens the original read-only. It works on a private copy to export IP and block designs, validating and saving each diagram there before writing Tcl. Import doesn't upgrade IP, run synthesis or write back to the original.

### Source mode

Choose exactly one mode, even for a dry run. Neither is the default.

- `--reference-sources` records relative paths to the original HDL, include directories and XDC. Keep those files, including any under `.srcs`, on the same drive as the new project.
- `--copy-sources` puts the selected inputs under `inputs/`, preserving their relative layout. They must share a common filesystem root. The [header restrictions](#export-xpr-included-files) apply. Files used indirectly by vendor scripts may need to be copied separately.

### `--dry-run` and `--output`

`--dry-run` lists the inventory and checks a temporary candidate without publishing it. Otherwise `--output` is required and must name a new directory under an existing parent. Both paths in this example are relative to the shell's current directory:

```sh
shiran import xpr vivado/design.xpr --copy-sources --dry-run
shiran import xpr vivado/design.xpr --copy-sources --output port
```

On success review `port/shiran.toml` and any `ip/*.tcl` and `bd/*.tcl` files. The import is a snapshot. Changes to run settings in Vivado won't update it.

## Reviewing an import {#review-import .page}

Compare the inventory to the **active** implementation run and its synthesis parent. Multiple project run pairs aren't supported. *shiran* warns about other project runs and names the ones it skips. Out-of-context runs for IP and diagrams don't count as additional project runs.

### The wrong design was selected

If the two active runs don't belong together, or you need a different variant, select the intended pair in Vivado, save and close it, then repeat the dry run. There is no run-name switch. To import a second pair, use another new directory.

### `shiran.toml.incomplete`

When the importer detects a setting it can't represent or a problem with the generated hardware plan, it returns a failure. A published incomplete candidate contains `REVIEW.txt` and `shiran.toml.incomplete`. In a dry run check the `REVIEW` messages instead.

Look for scoped or stage-specific XDC, run hooks, custom IP repositories and unsupported overrides. A VHDL wrapper which matches the generated one can be regenerated. A differing wrapper may contain deliberate edits or simply have a different port order. Compare the two before removing a duplicate provider.

Resolve the discrepancies before renaming the manifest to `shiran.toml`. From its directory run:

```sh
shiran check
shiran plan
shiran synth
```

Compare the part, libraries, top, parameters, HDL order, preprocessing settings, XDC precedence, strategies and step directives. Check any migration to VHDL-2008. Simulation filesets, software, board presets and previous results aren't imported. Verify any external files the design needs, even if there was no review report.

### Vivado failed before publication

Repeat with `--verbose` to see all diagnostics. For a Vivado or inventory failure, *shiran* saves a non-empty transcript under `.shiran/import-*.log` in the **current directory**, including for a dry run.

The private project is removed on ordinary exit, failure or Ctrl+C. On Linux, `SIGTERM` and `SIGHUP` also request cleanup. A forced kill or power loss can leave scratch files behind. Don't remove another active import's working directory.

## `export` {#export .page}

Choose the format according to what the recipient will do with the result:

- [export xpr](#export-xpr) gives a Vivado user an editable copy of the design and its inputs.
- [export hw](#export-hw) gives a software developer an implemented hardware description and bitstream for Vitis.

```sh
shiran export --help
```

Both start from the project sources, not the last build directory. Neither connects to hardware.

## `export xpr` {#export-xpr}

Deliver one [hardware target](#target) to someone who will use Vivado without *shiran*. This produces a managed project, not an implemented design.

```text
shiran export xpr [--target NAME] [--profile NAME]
                  [--output PATH] [--zip]
```

From `probes/vivado`, to share the mixed-language example:

```sh
shiran --manifest mixed.toml export xpr --target mixed \
  --profile small --zip --output mixed.zip
```

### Directory or archive

Supply `--target` if there are several targets. Omit `--profile` to deliver the base variant. `--output` names a new directory or, with `--zip`, a new archive file. Relative destinations start at the current directory. If you omit the path, look for `project/design.xpr` or `design.zip` under the printed `.shiran/build-*/`.

Send the entire directory or ZIP. Extract the archive before opening `design.xpr` in the pinned Vivado release. Don't put a custom output directory inside a source glob: a later build could select a second copy of each HDL file.

### Included files

The project contains copies of the handwritten sources and XDC, the part, top, libraries, parameters, preprocessing settings and supported run settings. Vivado recreates the selected IP and diagrams. The export preserves manual HDL and XDC order and copies generated VHDL wrappers out of the regenerable products.

For Verilog includes, use literal relative names beside the source or under a declared include directory. The exporter collects nested candidates, including empty, shadowed and conditional headers. Check them before sharing. Macro names, absolute paths, `..`, backslashes, linked headers and unresolved include names are unsupported, even in conditional code.

Keep Tcl and XDC self-contained. Files named by commands, memory initialisation data, custom IP repositories, testbenches and software aren't collected automatically.

### Verification

*shiran* reopens the staged project in another directory and checks source references. It doesn't synthesise or check timing. Keep the manual compile order when adding files. Vivado can retain old paths in metadata and recreate caches after relocation. Use the [delivery check](#export-guide) to find genuine dependencies on the original tree.

## `export hw` {#export-hw .page}

Generate a fixed hardware platform archive (XSA) for Vitis and the bitstream embedded in that archive. This command requires Vivado, a target with a block design and XDC constraints. It doesn't need Vitis or a previous build.

```sh
shiran --manifest probes/vivado/bd/shiran.toml export hw \
  --target board
```

From the repository root this builds the example's base variant. As for `build`, `--target NAME` is optional with one target, `--profile NAME` selects an enabled variant and `--allow-failed-timing-closure` permits the [timing exception](#timing).

### Matching the hardware and bitstream

After routing and timing checks, Vivado reopens this run's `routed.dcp` and writes `design.xsa` with the bitstream included. *shiran* checks the archive metadata and references and extracts the bitstream as `design.bit`. Use the two paths printed by this invocation. Vivado can generate a new timestamp when writing the XSA, even for the same routed checkpoint.

Use [export xpr](#export-xpr) for an editable Vivado project or [build](#build) for an RTL-only bitstream. If you intend to run `platform`, `app` or `boot`, those commands already include the hardware export.

## `upgrade` {#upgrade}

Review a possible Vivado release change without editing the project. Keep the original pin and specify a newer `year.release` series. Both installations must match their exact requested versions, including hotfix suffixes.

```sh
shiran upgrade --vivado 2025.2 --target board
```

Use `--target NAME` for multiple targets and optionally `--profile NAME` for the synthesis check. Select the original and new installations independently in [machine settings](#machine) or with `SHIRAN_VIVADO` and `SHIRAN_VIVADO_UPGRADE`.

The old release recreates the IP and diagrams. The new release upgrades locked IP in copies of the native files, checks the remaining locks, validates diagrams and exports new Tcl. A separate clean synthesis uses those scripts. An RTL-only target needs just the new installation.

## Adopting an upgrade {#adopt-upgrade}

In the printed `.shiran/upgrade-*/` directory, compare `migration/before.rpt`, `migration/after.rpt` and `migration/vivado.log` for a design with IP or diagrams. A critical warning during migration prevents publication even if synthesis succeeds.

On success compare `review/ip/NAME.tcl` and `review/bd/NAME.tcl` with the originals. Check interfaces, addresses, cell configuration and diagram layout. A version guard in an export protects a release-specific script. Removing the guard doesn't upgrade the IP.

The release pin belongs to the whole project. Check the other affected targets before adopting the scripts and the new pin together. Rerun the applicable tests, implementation and software builds. The synthesis check alone doesn't establish behavioural or timing equivalence.

# IP and block designs

## `ip` {#ip}

Use these commands for a standalone IP instantiated from HDL. For a cell inside a block design, [edit the diagram](#bd-edit) instead.

```sh
shiran ip --help
```

[Look up a definition](#ip-list) by its catalogue name, then [create a module](#ip-create) from the definition. Once the module is enabled on the target, [edit it](#ip-edit) by module name. For example, several counters with different names and widths can share a single catalogue definition.

The manifest records the name and path to the exported Tcl. Keep the reviewed script in version control rather than the generated XCI or its synthesis products.

## `ip list` {#ip-list}

List catalogue IP that the pinned Vivado advertises for standalone HDL use with the selected part. You need the target definition, not a built design or a display.

```sh
shiran ip list --target board
shiran ip list counter --target board
```

The optional filter is a case-insensitive literal substring of the display name or VLNV (`vendor:library:name:version`). Filtering can save time because Vivado expands part information for fewer definitions. Empty results aren't an error. The sorted output contains the VLNV and display name separated by a tab.

Copy the entire VLNV for [ip create](#ip-create). The listing doesn't test IP licensing or synthesise the core. All the `ip` and `bd` commands accept `--target NAME`. You may omit it when the project has only one hardware target.

## `ip create` {#ip-create .page}

Open the customisation dialogue for one exact VLNV. Start with the target and Vivado pin, before adding the new module to the manifest. The editor requires a display and is experimental.

```sh
shiran ip create xilinx.com:ip:c_counter_binary:12.0 --target board
```

Use this example only if your [catalogue](#ip-list) lists that definition. In Vivado choose the component name, for example `tick`, and the required settings. The example in `probes/vivado/ip` uses a 12-bit output. Accept the dialogue. You can skip generating output products.

### Export and review

Before closing Vivado run this command in its Tcl Console:

```tcl
shiran_export
```

The session must contain one unlocked IP of the requested type. The name you chose in the dialogue determines the module name. Close Vivado normally, then review `.shiran/edit-*/shiran_ip/candidate.tcl` in the printed session directory. Copy the accepted script to your project, declare [ip.tick](#ip-table), enable `ip = ["tick"]` on the target and run a fresh build.

## `ip edit` {#ip-edit}

Recreate one enabled module from its Tcl export in a private GUI session. For the counter example, from `probes/vivado/ip`:

```sh
shiran ip edit tick --target board
```

`tick` is the manifest name, not the VLNV. Accept the edits and run `shiran_export` before closing Vivado. Compare `candidate.tcl` with `tick.tcl`. Only replace the tracked file when satisfied. A fresh `shiran build` checks that the change survives reconstruction.

### Missing dialogue or failed exit

If the editor stage was reached but the dialogue didn't open, run `show_editor` in the Tcl Console. In virtual-display tests both IP commands could hang or crash on shutdown after export. *shiran* requires a clean exit. Keep the session directory and inspect `editor.log` and any candidate before retrying. No change is written into your tracked Tcl or manifest.

## `bd` {#bd .page}

Use Vivado IP Integrator to [create](#bd-create) or [edit](#bd-edit) a named block design. Both operations use a private session. To keep a change you must export it from the Tcl Console, then review and adopt the candidate script.

```sh
shiran bd --help
```

Both subcommands take `--target NAME`. Omit it only when there is a single hardware target.

## `bd create` {#bd-create}

Open an empty diagram in IP Integrator. You need a display, the pinned Vivado release and a hardware target. To start a wrapper-only design, create this `shiran.toml` before adding the diagram:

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

The argument `soc` is the new diagram's name, a [basic VHDL identifier](#names). This starting manifest doesn't yet supply the wrapper for a build. The editor uses the target part without requiring the HDL to be complete.

### Save the layout as well as the design

Connect the cells, assign addresses where necessary and arrange the diagram. Keep `soc` current. In the Tcl Console run:

```tcl
shiran_export
```

This validates and saves the non-empty diagram and writes `.shiran/edit-*/shiran_bd/candidate.tcl` with the layout. Saving the diagram in Vivado alone doesn't export it. Close the GUI normally and review the candidate. Copy it to `soc.tcl`, declare [bd.soc](#bd-table) and add `bd = ["soc"]` and the appropriate constraints to `[target.board]`.

## `bd edit` {#bd-edit}

From `probes/vivado/bd`, reopen the selected target's `soc` diagram from its export:

```sh
shiran bd edit soc --target board
```

Edit the diagram, keep it current and run `shiran_export` in the Tcl Console before closing. Compare the candidate with `soc.tcl`, including addresses and layout. If you accept it, replace `soc.tcl` yourself and run `shiran build`. Neither diagram command overwrites an input. These GUI operations are experimental; save changes you want to keep before discarding the session directory.
