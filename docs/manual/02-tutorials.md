# Tutorials

## Start with an empty directory {#first-test}

With *shiran* and GHDL on `PATH`, you can run a test with two files. If you're using NVC instead, replace `"ghdl"` with `"nvc"` in the manifest. You don't need Vivado or a copy of the source distribution.

### 1. Save the bench as `bench.vhd`

The counter increments on a rising clock edge. At the following falling edge the new value is available to the check.

```vhdl
entity bench is
end entity;

architecture test of bench is
    signal clk : bit := '0';
    signal count : natural := 0;
begin
    clk <= not clk after 5 ns;

    process (clk) is
    begin
        if rising_edge(clk) then
            count <= count + 1;
        end if;
    end process;

    process is
    begin
        wait until falling_edge(clk);
        assert count = 1 report "wrong count" severity failure;
        std.env.finish;
    end process;
end architecture;
```

### 2. Save `shiran.toml` beside it

```toml
schema = 1
name = "counter-test"

[test.counter]
top = "bench"
sources = ["bench.vhd"]
simulators = ["ghdl"]
```

### 3. Run the test

```sh
shiran test counter
```

`counter` names the test in the manifest. `bench` is the entity the simulator elaborates. Expect `PASS` with the test and simulator names. The clock would keep the simulation running indefinitely, so the bench calls `std.env.finish` after the check. See [Completing a testbench](#completion) for the difference between finishing and stopping.

## Run a VHDL testbench {#simulate-guide .page}

Start in `probes/sim` with NVC installed. If you have only GHDL, replace `nvc` with `ghdl` in the command. Neither needs Vivado.

### 1. Follow the library references

Open `shiran.toml`. The bench is in `bench`, whereas the counter it instantiates and the counter's package are in `logic_lib`. The test names the bench first:

```toml
[test.vhdl]
sources = ["@bench", { set = "counter" }]
top = "bench.stepper_tb"
generics = { scenario = 0 }
```

`@bench` and `{ set = "counter" }` select two [source sets](#set). They don't dictate analysis order. Ask *shiran* to resolve the references:

```sh
shiran check
shiran sources
```

You should see `step_pkg.vhd`, `stepper.vhd`, then `stepper_tb.vhd`. The package has to be analysed before the design that uses it.

### 2. Run one declared simulator

```sh
shiran test vhdl --simulator nvc --waves
```

The bench checks the first step at the falling clock edge and the wrap-around five cycles later. Look for `PASS` against `vhdl` and `nvc`. Open `trace.vcd` in the reported job directory with a VCD viewer. `value` should be 3 at the first check and 2 at the second.

### 3. Check that a failure is visible

In your copy, change `scenario = 0` to `scenario = 1` and repeat the test. The bench now raises `probe error`. Expect a non-zero exit even if the analysis came from cache. Restore `scenario = 0`. If both simulators are installed, run `shiran test vhdl` to check both.

### 4. Try a mixed bench with XSim

With Vivado 2023.1 selected, stay in `probes/sim` and run:

```sh
shiran --manifest xsim.toml test mixed --waves
```

This time a SystemVerilog module tests the VHDL counter. `mixed_tb.sv` prints `MIXED_COMPLETE` before `$finish`. The test names that exact message in `xsim_pass`. Look for `PASS` against `mixed` and `xsim`, and `trace.wdb` rather than a VCD.

## Build the divider {#build-guide .page}

Start in `probes/vivado`. This project uses VHDL, two constraint files and an XC7Z020. You can inspect it without Vivado. To build it, select Vivado 2023.1 with Zynq-7000 device support.

### 1. Compare the two widths

```sh
shiran plan --target board
shiran plan --target board --profile small
```

Both plans should name `work.blinky` as the top and read `pins.xdc` before `clock.xdc`. The target sets `BITS` to 12. The second plan should give `bits=8`, since it applies this [profile](#profile):

```toml
[profile.small]
parameters = { BITS = 8 }
```

If the second plan still describes a twelve-bit divider, check the manifest path and the selected profile before running Vivado.

### 2. Generate the bitstream

```sh
shiran build --target board --profile small
```

Vivado synthesises, places and routes the design in a new `.shiran/build-*/` directory. You don't have to run `synth` and `impl` first. Those commands are useful when you want to stop at an intermediate checkpoint. Running all three in succession would run synthesis three times.

### 3. Inspect the result

Find the `Timing:` and `Bitstream:` lines for this invocation. Open `timing.rpt` beside `design.bit` and check which clock constrained the paths. `route.rpt` describes routing, and `vivado.log` contains the parameter bindings and the warnings counted on the console.

::: check
A normal successful build reports `PASS`. If timing failed, check the clock period and the reported paths before changing the design. A bitstream file on its own doesn't tell you whether this invocation succeeded.
:::

For a SystemVerilog top driving VHDL and Verilog, compare the other example in this directory. Its parameter names are case sensitive:

```sh
shiran --manifest mixed.toml plan --target mixed --profile small
```

## Export a Vivado project {#export-guide .page}

Suppose a colleague needs the eight-bit divider in the Vivado GUI. A bitstream would let them configure a device, but wouldn't give them the sources or the run settings. Export the selected hardware as a managed project instead.

### 1. Choose what to deliver

Start in `probes/vivado` with Vivado 2023.1 selected. Use new output names. If you're working on your own design, keep the destination outside any source globs.

```sh
shiran plan --target board --profile small
shiran export xpr --target board --profile small --output delivery
```

You should find `delivery/design.xpr` and `delivery/inputs/`. The profile is already applied. There is no choice of widths to make when you open the XPR. Keep this directory for the [import exercise](#import-guide).

### 2. Prepare a ZIP for the other machine

```sh
shiran export xpr --target board --profile small \
  --zip --output board.zip
```

This generates a second project directly from the sources. It doesn't archive changes you may have made in `delivery/`. Check the contents before sharing. In this example the archive should include the XPR, three VHDL sources and two XDC files.

### 3. Check the hand-off

Extract the archive somewhere the original checkout isn't available. Open `design.xpr` in Vivado 2023.1 with the same part support and licences. Check the top, the eight-bit generic and the manual compilation order, then select **Generate Bitstream**. The recipient doesn't need *shiran*.

The exporter checks project references by reopening the project. A relocated build also exercises dependencies that Vivado only reads during synthesis or implementation. If that build still reads the original checkout, check for files named inside XDC or Tcl and for memory initialisation data. See [what the exporter collects](#export-xpr).

For a Vitis user who needs the implemented hardware rather than an editable project, use [export hw](#export-hw) on a target with a block design.

## Import a Vivado project {#import-guide .page}

Use a saved XPR with its sources still available. For a trial with known results, start in `probes/vivado` with `delivery/design.xpr` from the [export exercise](#export-guide). For your own project, substitute its path and use the Vivado release recorded in it.

### 1. Inspect the active runs

Save your work and close the project in Vivado. Check that the project, its scripts and any local tool settings are trusted. You don't need an existing `shiran.toml`.

```sh
shiran import xpr delivery/design.xpr --reference-sources --dry-run
```

For the divider, look for `synth_1` followed by `impl_1`, top `work.blinky`, three HDL files and two XDC files. Only the active pair is imported. If the listing identifies other project runs, check the selection in Vivado before continuing. A dry run still launches Vivado and checks a temporary candidate.

### 2. Try the project with shared sources

Choose a directory that doesn't exist. Keep it on the same drive as the source files so the manifest can refer to them by relative paths.

```sh
shiran import xpr delivery/design.xpr --reference-sources \
  --output trial
shiran --manifest trial/shiran.toml plan --target design
```

The imported divider has one target called `design`. Look for `order: explicit`, `bits=8` and paths into `../delivery/inputs/`. Editing one of those HDL files changes **both** builds. The IP and diagram Tcl exports, on the other hand, are snapshots.

### 3. Make an independent copy

If you want to move the sources, import again with `--copy-sources` into a different new directory:

```sh
shiran import xpr delivery/design.xpr --copy-sources \
  --output migrated
```

If you get `shiran.toml.incomplete`, stop and read `REVIEW.txt`. Resolve the [unsupported settings](#import-xpr) before enabling that manifest. For a complete import:

```sh
shiran --manifest migrated/shiran.toml check
shiran --manifest migrated/shiran.toml synth --target design
```

Compare the top, generic bindings and constraints with the managed run. Before retiring the original, run a fresh build and compare timing and behaviour too.

## Build a standalone application {#software-guide .page}

Start in `probes/vivado/bd`. The `soc` diagram connects a Zynq-7000 processing system to a counter. The application uses the board support package (BSP) generated for that design. Select Vivado and Vitis 2023.1, with the ARM bare-metal tools and Bootgen installed.

### 1. Trace the inputs

```sh
shiran plan --boot service
shiran doctor
```

The plan follows `service` to application `check`, domain `bare` and target `board`. It should show `soc_wrapper` and two C sources. There are no handwritten HDL files in this target: Vivado creates the wrapper from `soc.tcl`.

### 2. Confirm the processor

```sh
shiran processors
```

This builds the hardware and asks Vitis which processors are present in the exported XSA. Find `ps7_cortexa9_0` in the list. The domain selects this core and a standalone runtime:

```toml
[domain.bare]
target = "board"
processor = "ps7_cortexa9_0"
os = "standalone"
```

For your own design, use the reported instance name. Don't select the second core for an image which relies on the default boot loader to start the application.

### 3. Compile and link

```sh
shiran app check
```

Here `check` is the application name. Look for `Application:` and open `application.map` beside `check.elf`. Compare the placement of code and data with the memory regions in `lscript.ld`. Vitis supplies that linker script and `Xilinx.spec`.

### 4. Assemble the boot image

```sh
shiran boot service
```

If you only need `BOOT.BIN`, you can go straight to this command. It rebuilds the platform and application, then gives Bootgen the first-stage boot loader (FSBL), the bitstream from the same XSA and the application ELF. Use the path printed after `Boot image:`. The command doesn't contact a board. If Bootgen 2023.1 reports overlapping partitions, [check which partitions it names](#overlap).
