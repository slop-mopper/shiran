# HDL dependency investigation

These fixtures compare parser output with compiler behaviour. They do not
implement the shiran planner. The isolated Cargo project uses the candidate
libraries only as test dependencies. See [the findings](../../INVESTIGATION.md#hdl-dependency-resolution).

From this directory, run the syntax checks without a simulator:

```sh
cargo +stable test --locked
```

## VHDL-2008 controls

The following optional Bash example uses fresh logical libraries. It gives
both compilers a known good analysis order, **not** a required order for
independent files. `selected.vhd` is a separate analysis-only control.
The simulation top is the **configuration** `checked`, not the entity
`check_top`: the configuration binds the component to another library.

```bash
set -eu
src="$PWD/vhdl"
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
for tool in ghdl nvc; do
    mkdir "$scratch/$tool"
    (
        cd "$scratch/$tool"
        for file in sizes selected shared shape dims leaf rtl bench config body; do
            case "$file" in
                dims|leaf|rtl) lib=engine ;;
                *) lib=support ;;
            esac
            if [ "$tool" = nvc ]; then
                nvc --std=2008 -L. --work="$lib" -a "$src/$file.vhd"
            else
                ghdl -a --std=08 --work="$lib" "$src/$file.vhd"
            fi
        done
        if [ "$tool" = nvc ]; then
            nvc --std=2008 -L. --work=support -e checked -r --exit-severity=error
        else
            ghdl -e --std=08 --work=support checked
            ghdl -r --std=08 --work=support checked --assert-level=error
        fi
    )
done
```

Expect `RESULT_OK` twice. In a fresh directory try moving `selected` before
`sizes`, or omitting `body` or `rtl`. Check **which phase** fails. A graph
comparison should check prerequisite relations, not an exact sorted list.

To compare with `vunit-hdl==4.7.1` installed in a disposable Python environment,
the following uses its internal `Project` API without running a simulator:

```python
from pathlib import Path
from vunit.project import Project

project = Project()
for library in ("engine", "support"):
    project.add_library(library, library)
for file in sorted(Path("vhdl").glob("*.vhd")):
    library = "engine" if file.stem in {"dims", "leaf", "rtl"} else "support"
    project.add_source_file(file, library)
for implementation in (False, True):
    graph = project.create_dependency_graph(implementation_dependencies=implementation)
    print("implementation:", implementation)
    for file in project.get_files_in_compile_order(incremental=False, dependency_graph=graph):
        deps = graph.get_direct_dependencies(file)
        print(Path(file.name).stem, sorted(Path(dep.name).stem for dep in deps))
```

## SystemVerilog controls

With one release of the Vivado tools on `PATH` and its local launch settings
applied, use a clean working directory for each variant:

```bash
set -eu
src="$PWD/sv"
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
for variant in slow fast; do
    mkdir "$scratch/$variant"
    (
        cd "$scratch/$variant"
        opts=()
        expected=3
        if [ "$variant" = fast ]; then
            opts=(-d FAST)
            expected=6
        fi
        xvlog --sv -i "$src" "${opts[@]}" "$src/packages.sv" "$src/offset.sv" "$src/bench.sv"
        xelab work.bench -s probe
        xsim probe -runall >run.log
        grep -Fx "RESULT=$expected" run.log
    )
done
```

Compiling `bench.sv` **alone** in an empty library should diagnose the
active package in `select.svh` and `offset_pkg` in the bench. Never analyse
the two headers as standalone units. `flag.svh` only defines a macro; its
presence changes which import is active.
