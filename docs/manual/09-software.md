## `[domain.NAME]` {#domain .page}

Bind a standalone software environment to one hardware variant. The domain name starts with an ASCII letter. The names `boot`, `qemu` and `zynq_fsbl` are reserved, regardless of case.

```toml
[domain.bare]
target = "board"
processor = "ps7_cortexa9_0"
os = "standalone"
```

### `target`

Required target name. Choose a hardware target with a block design and XDC constraints suitable for [export hw](#export-hw). The domain uses the root project's Vivado pin to select the [Vitis interface](#host-vitis-and-bootgen).

### `profile`

Optional profile enabled by the target. For example, if the target lists `"small"` in `profiles`, `profile = "small"` selects that variant for every application in this domain. Omit it for the base target. Separate domains can build software for different variants.

### `processor`

Required processor instance. Select `"ps7_cortexa9_0"` or `"ps7_cortexa9_1"` from [processors](#processors). The instance must exist in the exported design. Use the primary core for [boot images](#boot-table).

### `os`

Required string. Only `"standalone"` is supported.

### `bsp`

Optional [board support package settings](#bsp) for the application. If omitted, Vitis chooses its defaults. An override doesn't enable a missing hardware peripheral or reconfigure the FSBL.

## `[domain.NAME.bsp]` {#bsp .page}

Set the application domain's console, timer and interrupt options. Omitted fields retain the selected Vitis release's defaults. The options and peripheral names must be available in that release and hardware design. Check `vitis.log` if generation fails.

### `stdin`

String naming the input peripheral, or `"none"` to disable input. For example, if the hardware design enables UART1, select it for both streams:

```toml
[domain.bare.bsp]
stdin = "ps7_uart_1"
stdout = "ps7_uart_1"
```

### `stdout`

String naming the output peripheral, or `"none"` to disable output. Classic Vitis allows a separate device, for example `stdout = "ps7_uart_0"` with the input on UART1.

Unified Vitis 2025.2 accepted separate settings but generated both console addresses from the input setting. With Unified, *shiran* therefore requires matching streams. If you set only one it must match the default of the other. Set both to `"none"` to disable the console.

### `sleep_timer`

String naming the timer peripheral. Omit the field for the default; `"none"` isn't a timer. Classic Vitis supports the PS7 global timer or a triple timer counter (TTC). Unified uses the `xiltimer` library's choices, for example `sleep_timer = "ps7_scutimer_0"` when offered.

For a classic 2023.1 domain with TTC0 enabled, an alternative table is:

```toml
[domain.bare.bsp]
sleep_timer = "ps7_ttc_0"
ttc_select_cntr = 1
xil_interrupt = true
```

### `ttc_select_cntr`

Classic only. Integer `0`, `1` or `2` selecting the counter within the TTC specified by `sleep_timer`. Requires an explicit TTC timer.

### `xil_interrupt`

Classic only. Boolean selecting the standalone interrupt wrapper. Use `true` or `false` on releases that offer the setting. It was available in the 2023.1 check, but not in 2021.1.

## `[app.NAME]` {#application .page}

Describe one standalone application. This example uses both C and C++:

```toml
[app.controller]
domain = "bare"
sources = ["sw/main.c", "sw/control.cpp"]
include_dirs = ["sw/include"]
c_standard = "c11"
cpp_standard = "gnu++17"
compiler_args = ["-O2", "-DCHANNELS=4"]
linker_args = ["-Wl,--gc-sections"]
```

### `domain`

Required name of a [domain](#domain). It determines the platform, processor and hardware variant.

### `sources`

Required non-empty array of individual relative source paths in link order. Use lower-case `.c` for C and `.cc`, `.cpp` or `.cxx` for C++. The declared extension selects the driver, even for a symbolic link. Repeated files, source sets, globs and assembly inputs aren't supported.

### `include_dirs`

Optional ordered array of existing relative directories, empty by default. The BSP include directory precedes these paths.

### `c_standard`

Optional C compiler dialect string, for example `"c11"` or `"gnu17"`. Omit `-std=`. The application must contain C. If omitted, the C compiler chooses its default.

### `cpp_standard`

Optional C++ dialect string such as `"c++17"` or `"gnu++17"`. Supply it only if there's a C++ source. The installed compiler decides which versions it supports. No standard is forced if the field is absent.

### `compiler_args`

Optional array of extra arguments applied to every application compilation, not to the BSP or FSBL. Each non-empty string is one argument. There is no shell splitting or variable expansion. Paths inside raw arguments start at the private build directory, not the manifest.

### `linker_args`

Optional array of link driver arguments in order, after the objects and before the BSP libraries. Use `-Wl,` to pass linker options. Both argument lists default to empty. Use trusted flags. Don't override driver mode, CPU, ABI, language, output files, startup specifications or the linker script. Common conflicts and response files are rejected.

## `[boot.NAME]` {#boot-table .page}

Define one plain boot image for the primary Cortex-A9. All three fields are required. From `probes/vivado/bd`:

```toml
[boot.service]
app = "check"
fsbl = true
bitstream = true
```

### `app`

Name of the single application to run after the FSBL has configured the FPGA. Its domain must select `ps7_cortexa9_0`. An application for CPU1 can be linked separately but this boot flow doesn't start it. Define a separate image for an alternative application.

### `fsbl`

Boolean. Must be `true`. The first partition uses the default first-stage boot loader from the same platform as the application.

### `bitstream`

Boolean. Must be `true`. The second partition uses the bitstream from this platform's XSA. The application follows it. There is no option to reuse an older bitstream or to supply another boot image format file (BIF), extra partitions, signing or encryption settings.

### Selecting the image

```sh
shiran plan --boot service
shiran boot service
```

The first command resolves the complete chain without running the tools. The second writes [BOOT.BIN](#boot) and retains the build inputs and logs for that invocation. Selecting an image in a manifest never programmes a board.
