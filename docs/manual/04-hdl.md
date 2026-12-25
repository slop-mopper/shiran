# Simulation and FPGA builds

## `test` {#test}

Run all the test and simulator pairs declared in the root project, or restrict the run to one test, one simulator or both.

```text
shiran test [NAME] [--simulator nvc|ghdl|xsim] [--waves] [--no-cache]
```

From `probes/sim`, the first command runs the `vhdl` test with both NVC and GHDL. The second runs only GHDL. The third uses a different manifest and needs Vivado 2023.1.

```sh
shiran test
shiran test vhdl --simulator ghdl --waves
shiran --manifest xsim.toml test mixed --waves
```

### `NAME` and `--simulator`

`NAME` is the key in `[test.NAME]`, not the top-level entity. A simulator filter narrows the declared list. It can't supply a missing declaration. The command fails if no pairs remain, or if any selected pair fails.

NVC and GHDL take VHDL-2008. XSim also accepts Verilog, SystemVerilog and mixed HDL. *shiran* looks beside the pinned Vivado launcher for `xvhdl` for VHDL, `xvlog` for Verilog and SystemVerilog, and `xelab` and `xsim` for all XSim tests. A test doesn't need an FPGA part or a GUI.

### `--waves`

Record `trace.vcd` for NVC or GHDL, or `trace.wdb` for XSim. A missing or empty requested trace fails the run. Look for `Waveform:` in the output. Each pair keeps its own directory under `.shiran/run-*/`, for example `vhdl-ghdl/`. Start with `simulate.log` there if the test didn't finish.

### `--no-cache`

Skip reading and writing the persistent [analysis cache](#cache). This doesn't turn off analysis sharing between compatible tests in the same invocation. The simulator still elaborates and runs each test separately, with or without this option.

## Completing a testbench {#completion .page}

A test needs both a successful process exit and evidence that the bench finished successfully. An assertion error or failure, a stop, a quiet end with no more events, or a limit reached without a finish does not count. A finish executed at the time bound does count.

### NVC and GHDL

End the successful path with `std.env.finish` or `std.env.finish(0)`. Neither simulator needs a special success message. For example, inside a VHDL-2008 process:

```vhdl
assert value = x"2" report "wrong wrap-around" severity failure;
std.env.finish;
```

Don't print imitations of simulator diagnostics. In particular GHDL writes the finish line to the same stream as TextIO. If the bench stops advancing, check the clock and pending events before increasing [the limits](#simulation).

### XSim

Print the exact `xsim_pass` message after the last successful check and **before** finish. With the default message, use this for a VHDL top:

```vhdl
report "SHIRAN_PASS" severity note;
std.env.finish;
```

For a Verilog or SystemVerilog module top, print the line without the VHDL `Note:` prefix:

```systemverilog
$display("SHIRAN_PASS");
$finish;
```

An existing bench can keep its own success message. Set [xsim_pass](#simulation-xsim-pass) to the message text. *shiran* checks the entire simulation log for error, failure and fatal diagnostics, including those before the message or after it. `$stop` isn't `$finish`.

::: caution
In the XSim releases tested, a success note followed by VHDL `finish(1)` looked like the same note followed by `finish(0)`. Never print the success message on a failing path. In SystemVerilog use `$error` or `$fatal` for a failed check. The argument to `$finish` selects diagnostic output, not a test status.
:::

## Reusing analysis {#cache .page}

NVC and GHDL can reuse a complete set of analysed libraries. They never reuse a pass result. To compare a normal run with a fresh analysis, run these commands in `probes/sim`:

```sh
shiran test vhdl --simulator nvc
shiran test vhdl --simulator nvc
shiran test vhdl --simulator nvc --no-cache
```

### Reading the cache messages

`CACHE hit` means *shiran* verified and copied a complete analysis from a previous run. `CACHE miss` means it has to analyse the sources. Changing a generic needn't invalidate analysis, but changing a source byte, omitting a file or changing the analysis order invalidates the whole set.

`REUSE` refers to a successful analysis earlier in this invocation. The jobs must use the same simulator, wall limit and ordered file and library plan. Elaboration and simulation use private copies. XSim analyses each job separately.

### When the launcher is a script

The persistent cache accounts for analysis arguments, file contents, tool identity, reported libraries and the inherited environment. Even an unrelated environment change can cause a miss. Keep sources and tools stable throughout a run.

If the launcher is a wrapper, list its underlying binary and any other inputs the simulator doesn't report. For example, for a wrapper that reads a separate configuration file on Linux:

```sh
export SHIRAN_NVC_CACHE_INPUTS=/opt/nvc/bin/nvc:/etc/nvc/site.conf
```

Use `SHIRAN_GHDL_CACHE_INPUTS` for GHDL. Supply absolute paths separated by `:` on Linux or `;` on Windows. Directories are hashed recursively. Avoid paths containing the build outputs. Unknown layouts and unavailable inputs disable persistence. For wrappers with inputs you can't enumerate, use `--no-cache`.

### Reclaiming space

There is no automatic eviction. When no jobs are running you can remove `.shiran/cache/` without removing the run logs. Keep this cache local and trusted; its checksums detect accidental damage, not malicious substitutions.

## `synth` {#synth .page}

Run Vivado through synthesis and stop at a design checkpoint. From `probes/vivado`:

```sh
shiran synth --target board --profile small
```

The same selection rules apply to `synth`, `impl` and `build`. Omit `--target NAME` only if there's a single hardware target. `--profile NAME` applies one profile enabled by that target. Otherwise the base settings apply. Tests don't influence this selection.

Vivado recreates the selected IP and diagrams, reads the HDL and any XDC, then synthesises the top. The outputs include `synth.dcp` and `synth-utilisation.rpt`. XDC is optional at this stage.

Each command starts a fresh non-project session under `.shiran/build-*/` beside the root manifest. Check `build.tcl` and `vivado.log` there if a stage fails. A Vivado session has a 12-hour wall limit. Errors and critical warnings fail the build.

## `impl` {#impl}

Synthesise, optimise, place and route, then check timing. In `probes/vivado`:

```sh
shiran impl --target board --profile small
```

Implementation requires XDC and constrained setup and hold paths. It checks routing and the worst slack for both checks. Look for `routed.dcp`, `route.rpt`, `timing.rpt`, `utilisation.rpt` and `slack.txt` beside the synthesis outputs. A checkpoint can exist even when a later check fails. `--allow-failed-timing-closure` changes only the [negative-slack decision](#timing).

## `build` {#build}

Run implementation and generate a bitstream without connecting to hardware. `bitstream` is an alias for `build`.

```sh
shiran build --target board --profile small
```

The command prints the path to `design.bit`. Designs with routed debug cores also produce `design.ltx` and `debug.txt`. Keep the three files together if you intend to [attach Hardware Manager](#debug). As for `impl`, `--allow-failed-timing-closure` permits [negative slack](#timing) for a diagnostic build.

## Timing failures {#timing .page}

If either setup or hold slack is negative, a normal implementation fails. To investigate, find the build directory printed by the failed command. Check the clock periods and endpoints in `timing.rpt` and the route status in `route.rpt`.

### `--allow-failed-timing-closure`

Use this switch only if you need an output despite a known timing failure. For example, to examine the routed result of the `small` profile:

```sh
shiran impl --target board --profile small \
  --allow-failed-timing-closure
```

For this invocation *shiran* can continue after measuring negative setup or hold slack. It reports the failed timing with a warning instead of an ordinary timing pass. This doesn't relax the clock in the design. The output can still malfunction at the specified frequency.

### Where the exception applies

`impl`, `build` (including `bitstream`), `export hw`, `processors`, `platform`, `app` and `boot` accept the switch. The software commands pass it to the prerequisite hardware build. It isn't a project setting and doesn't carry over to the next run. Neither `program` nor `flash` accepts it.

The switch doesn't allow missing or invalid timing measurements, incomplete routing, design rule violations that block bitstream generation, or Vivado errors and critical warnings. Even when the measured slacks are positive, check the report for unconstrained interfaces and missing clocks.
