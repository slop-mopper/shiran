# Zynq software

## `processors` {#processors}

Find the processor names in an implemented design. The command builds a fresh [XSA](#export-hw) with Vivado, then asks the matching Vitis release to inspect it. It doesn't require a domain or a running board.

```sh
shiran processors --target board
```

From `probes/vivado/bd` expect `ps7_cortexa9_0` and `ps7_cortexa9_1`. `--target NAME` is optional for a single target. Add `--profile NAME` if your software will use a particular hardware variant. Copy the processor name into the [domain](#domain); there is no implicit first processor.

`processors`, `platform`, `app` and `boot` each build their own prerequisites and accept `--allow-failed-timing-closure` for [diagnostic builds](#timing). They never search for a previously generated XSA.

## `platform` {#platform}

Build a standalone Zynq-7000 platform for a named domain. From `probes/vivado/bd`:

```sh
shiran platform bare
```

`bare` selects the processor, operating system, hardware target and optional profile. Vitis checks the processor against the fresh hand-off and generates the domain's BSP and a default FSBL. The [BSP settings](#bsp) affect the application domain only.

### Using the result in Vitis

`Platform:` gives the path to `board/board.xpfm`. Keep the entire `board/` directory; the descriptor references the exported hardware and software within it. The private Vitis workspace is temporary. The export is a built platform, not an IDE workspace.

To use it elsewhere, copy `board/` under a directory with a simple path and register its **parent** as a platform repository. Classic XSCT uses `repo -add-platforms` and Unified uses `client.add_platform_repos`. Use separate repositories for different builds because the component name is always `board`.

See `vitis.log` for diagnostics. A Vitis run has a one-hour limit. Check the [host requirements](#host) if a headless build fails during FSBL generation. The optional [timing exception](#timing) (`--allow-failed-timing-closure`) affects only the hardware build.

## `app` {#app .page}

Build one [C or C++ application](#application) and the platform it names. The argument is the application key. From `probes/vivado/bd`:

```sh
shiran app check
```

The [domain](#domain) fixes the target and profile. You don't need a previous platform build. As for `platform`, `--allow-failed-timing-closure` applies to the [hardware prerequisite](#timing).

The application uses the generated BSP, `lscript.ld` and `Xilinx.spec`. GCC compiles C and G++ compiles C++. If there is any C++, G++ also drives the final link. Each compilation and the link have a five-minute limit.

`Application:` identifies the checked ELF, here `check.elf`. In the same directory you'll find `compile-*.log`, `link.log`, the objects and `application.map`. The ELF checks cover the entry point and load segments against the BSP's PS7 DDR definitions. The current flow expects one image in initialised DDR. Check actual memory placement and board initialisation before trying to run it.

## `boot` {#boot}

Assemble a plain Zynq-7000 `BOOT.BIN` for the primary core. The argument names a [boot image](#boot-table), not an ELF. From `probes/vivado/bd`:

```sh
shiran boot service
```

The command builds the selected application, then runs matching Bootgen with the default FSBL, the bitstream extracted from that platform's XSA and the application ELF, in that order. Look for `Boot image:`. `boot.bif` records the temporary input names and `bootgen.log` retains the transcript. The file checks include Zynq identifiers and partition bounds to catch truncation. Assembly doesn't run or flash the image.

With `--allow-failed-timing-closure` Bootgen can package a bitstream that [failed timing](#timing). You can't use that exception with `flash`.

## Bootgen overlap warnings {#overlap}

In the tutorial project Bootgen 2023.1 can report that `design.bit.0` overlaps both `fsbl.elf.0` and `application.elf.0`. In this case the FSBL configures the programmable logic before loading the application. Temporary storage for the bitstream can be reused, and the two CPU images don't overlap.

Don't move an application or reorder the partitions just to suppress this warning. If the warning names two CPU images, or the design or load sequence differs, compare the partition destinations with the ELF load ranges and the board's memory map before proceeding.

# Hardware access

## `devices` {#devices}

List cables or devices on a running Vivado hardware server. The hardware commands are experimental. Use your own board project with a pinned release, suitable cable drivers and a compatible server. Do not use the example designs to programme hardware.

### Identify the chain

Use a trusted server and network. Set `--server` to a hostname or IPv4 address followed by `:` and a decimal port from 1 to 65535. Vivado may also start its local `cs_server`. If the connection fails, check its version against the exact Vivado pin. The 2021.1_AR76780 installation tested on Linux rejected its bundled 2021.1 `cs_server`.

For a local server on port 3121:

```sh
shiran devices --server localhost:3121
```

Assign the complete `Cable:` value to the shell variable `cable`. Open just that chain to identify the FPGA:

```sh
shiran devices --server localhost:3121 --cable "$cable"
```

Use the exact `Device:` name without the parenthesised part as `device` for [program](#program) and [debug](#debug). If the listing is ambiguous or changes, stop and establish which cable goes to your board. The command doesn't build a design. For QSPI use [flash-targets](#flash-targets) instead.

## `program` {#program}

Build a fresh timing-clean bitstream and select one FPGA for volatile JTAG configuration. Specify `--target NAME` even with a single target. `--profile NAME` selects a variant. Set `cable` and `device` from [devices](#devices) on this same server.

::: caution
Without `--dry-run` the command reconfigures the FPGA and can interrupt a running system. Verify the board identity, package, speed grade and pin assignments independently. A silicon match can't establish them.
:::

```sh
shiran program --target board --server localhost:3121 \
  --cable "$cable" --device "$device" --dry-run
```

The dry run opens the live chain and requires an exact, unique selection matching the target silicon. To configure the FPGA, remove `--dry-run` only after checking the selection. This starts a new build and checks the device again. There is no automatic retry. Check the board state after any failure. Discovery and programming sessions have a five-minute limit and retain `.shiran/hardware-*/` logs. This operation doesn't initialise the PS, launch software or write flash.

## `debug` {#debug .page}

Attach Vivado Hardware Manager to an already configured FPGA with an integrated logic analyser (ILA) or virtual I/O (VIO) core. *shiran* doesn't insert the cores. You'll need a display, a hardware server and the exact cable and device names from [devices](#devices).

### Attach the original probes

Set `build_dir` to the directory containing `design.bit`, `design.ltx` and `debug.txt` from the programming build, not the hardware session directory. The path can be absolute or relative to the current directory.

```sh
shiran debug --target board --server localhost:3121 \
  --cable "$cable" --device "$device" --build-dir "$build_dir"
```

`--target NAME`, `--server HOST:PORT`, `--cable` and `--device` are required. Repeat `--profile NAME` if you used a profile. With `--build-dir`, *shiran* checks the recorded target, profile, part, release and file contents before connecting. Without it, the command builds a new timing-clean bitstream and probe file. It never chooses the newest directory.

A new build needn't match the image on the board. The record catches accidental file mix-ups; it doesn't identify the running image. Check Hardware Manager for probe mismatches before using any core.

### During the session

*shiran* associates the files and refreshes the device. It doesn't programme the FPGA, arm a capture or drive a VIO output. Actions you take in the GUI can still affect the hardware. Close Vivado to end the session. The limit is 12 hours. See `.shiran/debug-*/debug.log` if the connection fails.

To check probe generation without making a connection, run only this build from the source checkout:

```sh
shiran --manifest probes/vivado/ip/debug.toml build
```

It should produce `design.ltx` beside the bitstream. The test design doesn't establish that live capture or VIO works on your board.

## `flash-targets` {#flash-targets .page}

List the JTAG targets as the Vitis `program_flash` utility sees them. Use the server connected to the board you intend to flash. This doesn't build a design.

```sh
shiran flash-targets --server localhost:3121
```

Set `target_name` to the **second column of the FPGA row** for the intended cable. Don't use the numeric ID, an `arm_dap` row or a name from `devices`. This Vitis target name selects both cable and device. Keep the chain stable. Discovery has a one-minute limit and retains `flash-targets.log` under `.shiran/flash-*/`.

## `flash` {#flash}

Check or programme a single Zynq-7000 QSPI device. Use the name of the boot image in your board project and the exact target name from [flash-targets](#flash-targets) on the same server. Both modes rebuild the image and require timing closure.

::: caution
`--write` can erase persistent data. Confirm the board, boot mode, PS configuration, flash wiring, capacity and erase boundaries. Back up affected sectors before writing. An interrupted write can leave the board unbootable. Physical flashing has not been verified.
:::

### Check the selection

For a board wired for a single x4 device, with `service` intended at byte offset zero:

```sh
shiran flash service --server localhost:3121 \
  --target-name "$target_name" --flash-type qspi-x4-single \
  --offset 0 --dry-run
```

Specify `--server HOST:PORT`, `--target-name`, `--flash-type` and `--offset`. Choose `qspi-x1-single`, `qspi-x2-single` or `qspi-x4-single` from the board wiring. Supply the byte offset in decimal or `0x` hexadecimal. The whole image must fit in the 32-bit address range. The dry run checks the live selection and FPGA type. It doesn't start the FSBL or probe the flash.

### Write and verify

Exactly one of `--dry-run` and `--write` is required. Replacing `--dry-run` with `--write` starts a fresh build and selection, then calls `program_flash` once with that image and FSBL, requesting `-verify`. There is no automatic retry. Inspect `flash-targets.log` and `program_flash.log` beside `BOOT.BIN`. The write limit is one hour.
