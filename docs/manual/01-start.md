# Getting started

## Choose a starting point {#start}

*shiran* builds an FPGA design from a text file and the sources it names. You can run a testbench without a hardware target, or build a Zynq boot image without first creating a Vivado project or a Vitis workspace.

### If you already have a design

[Import a Vivado project](#import-guide) to try the command-line build alongside a saved XPR. You can keep editing the same HDL in both projects until you decide which files to keep. If someone has given you a `shiran.toml`, start in its directory instead:

```sh
shiran check
shiran tools list
```

The first command checks the project definitions. The second shows where *shiran* would look for the tools. Neither launches Vivado. To see exactly which sources and settings a particular build would use, [plan that build](#plan).

### If you're trying the tools

If you have just the executable and a VHDL simulator, [start with an empty directory](#first-test). The other tutorials use the `probes/` directory in the source distribution. Work in a writable copy. Each tutorial gives its starting directory.

| Task | What you'll need |
| --- | --- |
| [Run a VHDL testbench](#simulate-guide) | NVC or GHDL. The mixed-language exercise uses XSim. |
| [Build the divider](#build-guide) | Vivado with the XC7Z020 part installed. |
| [Send a project to a colleague](#export-guide) | Vivado on both machines. The recipient needn't install *shiran*. |
| [Build a standalone application](#software-guide) | Vivado and the matching Vitis tools, including Bootgen for the final image. |

::: caution
The examples exercise the tools. Their pin assignments, processing system and memory settings do not describe a board you can safely programme. None of the tutorials needs a cable or a board.
:::

## Install the tools {#installation .page}

Put the `shiran` executable in a directory on `PATH`. If you're building from a source checkout on Linux, use the stable Rust toolchain and run `cargo build --release --locked` in the repository root. The resulting executable is `target/release/shiran`.

### Check the executable

Run these commands in a terminal. Examples use a POSIX shell. A backslash at the end of a command continues it on the next line.

```sh
shiran --version
shiran tools discover
```

On GitHub Pages, select the version printed by `shiran --version` in the manual header. Choose **Dev** if you're working from `master`. The **PDF** link opens the same edition. For offline use, download `shiran.html` or `shiran.pdf` from the corresponding GitHub Release.

Discovery lists candidates without running them. No Python, Tcl or Java installation is required by *shiran*; keep the vendor installations intact, including their launchers, interpreters and host libraries.

### Select a simulator

For VHDL-2008 install NVC, GHDL or both. The examples have been exercised on Linux with NVC 1.23.1 and GHDL 6.0.0. A project must [declare its simulators](#simulation); installing another one doesn't add it to a test.

For Verilog, SystemVerilog or mixed-language simulation install Vivado with XSim and its compilation tools. XSim also runs VHDL tests. The [completion rules](#completion) differ because XSim can exit successfully after a failed assertion.

### Select a Vivado installation

Install the device support, catalogue IP and licences your project needs. The root `vivado` string must match the result of `version -short` in the Vivado Tcl Console, including any suffix. For instance, `2021.1_AR76780` and `2021.1` are different pins.

The hardware examples use `2023.1`. If the matching launcher isn't on `PATH`, set an [installation directory](#installation-table) or give the **executable** for this shell. Substitute your own path:

```sh
export SHIRAN_VIVADO=/opt/Xilinx/Vivado/2023.1/bin/vivado
```

Linux fixture checks have covered Vivado 2021.1_AR76780, 2023.1 and 2025.2. These are neither a list of permitted versions nor a guarantee for other projects. Windows execution has not been verified.

## Prepare the build host {#host .page}

Before starting a long build, run these commands beside the project's `shiran.toml`:

```sh
shiran tools list
shiran doctor
```

Check the reported paths as well as the release numbers. [Doctor](#doctor) probes the tools for the root project. A successful probe doesn't establish that you have a licence for a particular IP or that a hardware server is reachable.

### Vitis and Bootgen

For standalone Zynq-7000 software, install the Vitis series matching Vivado. The release selects the interface: classic XSCT from 2019.2 through 2023.1, Unified `vitis -s` from 2023.2. For example, the patched Vivado `2021.1_AR76780` uses Vitis 2021.1. The SDK/HDF flow for earlier releases isn't implemented.

Keep the ARM bare-metal toolchain and, for a boot image, Bootgen. Classic platform generation runs `xsct -nodisp` without an Eclipse workspace. The classic tools tested on Linux still needed the X11 client libraries, including `libX11.so.6`, to generate the boot loader. They didn't need a running display server.

### Files and temporary storage

Allow space beside the root manifest for a fresh build on each invocation. Use a writable temporary directory with a short, simple path, for example `/tmp` on Linux. Set `TMPDIR` or `TEMP` if the system default contains spaces or Tcl metacharacters. Some vendor helpers split paths even when the launcher received one argument.

Keep the manifest, included TOML, project sources, constraints and exported IP and diagram Tcl in version control. Ignore `.shiran/` and `shiran.local.toml`. Before removing old outputs, save any GUI export candidates or debug files you still need.

### Trust and access

Build only projects you trust. XDC and exported Tcl can execute commands. Machine settings can select executables and change their environment. Check both before using an unfamiliar checkout, including for an XPR dry run.

IP and block diagram editing and Hardware Manager require a graphical session. For live JTAG access, the machine connected to the cable needs the drivers, permission to use the cable and a compatible running `hw_server`.
