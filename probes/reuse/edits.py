# edits.py
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

"""Compare partial VHDL rebuilds with clean controls, independently of shiran."""

import argparse
import os
import re
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

# Keep declarations separate from implementations. Each edit changes the
# reported number even if the instantiation and port types stay identical.
SOURCES = {
    "decl": """package numbers is
    constant bias : natural := 1;
    function amount return natural;
end package;
""",
    "body": """package body numbers is
    function amount return natural is
    begin
        return 2;
    end function;
end package body;
""",
    "entity": "entity leaf is port (y : out natural); end entity;\n",
    "arch": """use work.numbers.all;
architecture rtl of leaf is
begin
    y <= bias + amount + 4;
end architecture;
""",
    "bench": """entity bench is generic (extra : natural := 0); end entity;
library design;
architecture test of bench is
    signal y : natural;
begin
    dut : entity design.leaf port map (y);
    process
    begin
        wait for 1 ns;
        report "VALUE=" & natural'image(y + extra);
        std.env.finish;
    end process;
end architecture;
""",
}


class Simulator:
    """Invoke the same separate analysis, elaboration and run stages as shiran."""

    def __init__(self, name, exe):
        self.name = name
        self.exe = exe

    def stage(self, folder, action, *args, library="tests"):
        """Capture a failed stage as data: rejection is an expected observation."""
        work = f"--work={library}"
        if self.name == "nvc":
            flags = ["--std=2008", "-L.", work, action]
        else:
            flags = [action, "--std=08", work]

        result = subprocess.run(
            [self.exe, *flags, *args], cwd=folder, timeout=30,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )
        with (folder / "commands.log").open("a") as log:
            print(result.args, result.returncode, result.stdout, file=log)
        return result

    def analyse(self, folder, inputs, units):
        """Any analysis error here is a broken fixture, not an invalidation verdict."""
        for unit in units:
            library = "tests" if unit == "bench" else "design"
            result = self.stage(folder, "-a", inputs / f"{unit}.vhd", library=library)
            result.check_returncode()

    def value(self, folder, extra=0, elaborate=True):
        """Read the simulated value, not just the process status."""
        generic = f"extra={extra}"
        if self.name == "nvc":
            elab_args, run_args = ["-g", generic], []
        else:
            elab_args, run_args = [], [f"-g{generic}"]

        if elaborate and self.stage(folder, "-e", *elab_args, "bench").returncode:
            return "elaboration failed"
        run = self.stage(folder, "-r", "bench", *run_args)
        if run.returncode:
            return "run failed"
        values = re.findall(r"VALUE=(\d+)", run.stdout)
        if len(values) != 1:
            raise ValueError(f"expected one VALUE report: {run.stdout}")
        return int(values[0])


def fixture(sim, folder):
    """Start each case with a fresh analysis and its own source paths."""
    inputs = folder / "src"
    inputs.mkdir(parents=True)
    for name, source in SOURCES.items():
        (inputs / f"{name}.vhd").write_text(source)

    warm = folder / "warm"
    warm.mkdir()
    sim.analyse(warm, inputs, SOURCES)
    return inputs, warm


def check_edit(sim, case, root, unit, before, after, expected):
    """Exercise one change in isolation; never share state between cases."""
    folder = root / case
    inputs, warm = fixture(sim, folder)
    if sim.value(warm) != 7:
        raise ValueError("broken baseline")

    changed = inputs / f"{unit}.vhd"
    if after is None:
        # Omit a former provider from the plan. Leave the file on disk, just
        # as a project can drop a source without deleting it from the checkout.
        selected = [name for name in SOURCES if name != unit]
    else:
        selected = list(SOURCES)
        changed.write_text(SOURCES[unit].replace(before, after))
        sim.analyse(warm, inputs, [unit])

    old = sim.value(warm, elaborate=False)
    rebuilt = sim.value(warm)
    clean = folder / "clean"
    clean.mkdir()
    sim.analyse(clean, inputs, selected)
    control = sim.value(clean)
    if expected is None:
        if isinstance(control, int):
            raise ValueError(f"unexpected binding without {unit}")
    elif control != expected:
        raise ValueError(f"expected {expected}, got {control}")
    print(f"{case:14} {str(old):20} {str(rebuilt):20} {control}")


def check_timestamp(sim, root, edit):
    """Try to elaborate from analysis alone, without reanalysing the body."""
    case = "same stamp" if edit else "touch"
    folder = root / case
    inputs, warm = fixture(sim, folder)
    body = inputs / "body.vhd"
    original = body.stat()
    if edit:
        # Deliberately keep the length and timestamp, but change the answer.
        body.write_text(SOURCES["body"].replace("return 2;", "return 3;"))
        os.utime(body, ns=(original.st_atime_ns, original.st_mtime_ns))
        updated = body.stat()
        if (updated.st_size, updated.st_mtime_ns) != (original.st_size, original.st_mtime_ns):
            raise ValueError("could not preserve source size and timestamp")
    else:
        # Allow for tools that compare timestamps to whole seconds.
        time.sleep(1.1)
        body.touch()
        if body.stat().st_mtime_ns <= original.st_mtime_ns:
            raise ValueError("source timestamp did not advance")

    reused = sim.value(warm)
    clean = folder / "clean"
    clean.mkdir()
    sim.analyse(clean, inputs, SOURCES)
    control = sim.value(clean)
    if control != (8 if edit else 7):
        raise ValueError(f"unexpected clean result: {control}")
    print(f"{case}: reuse={reused}, clean={control}")


def check_copies(sim, root):
    """Relocate analysis alone, then specialise independent copies in turn."""
    _, base = fixture(sim, root)
    for name in ["a", "b"]:
        shutil.copytree(base, root / name)
    shutil.rmtree(base)

    values = [sim.value(root / "a", 1), sim.value(root / "b", 5),
              sim.value(root / "a", 1, elaborate=False)]
    if values != [8, 12, 8]:
        raise ValueError(f"copies not independent: {values}")
    print(f"copies A/B/A: {values}")


def main():
    """Run one backend per invocation. No project or installed files are modified."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backend", choices=["nvc", "ghdl"])
    parser.add_argument("--exe", type=Path, help="override the executable on PATH")
    args = parser.parse_args()
    sim = Simulator(args.backend, args.exe.absolute() if args.exe else args.backend)
    subprocess.run([sim.exe, "--version"], check=True)

    with tempfile.TemporaryDirectory(prefix="shiran-edits-") as tmp:
        root = Path(tmp)
        print("edit           old elaboration      re-elaborate         clean")
        check_edit(sim, "package body", root, "body", "return 2;", "return 3;", 8)
        check_edit(sim, "architecture", root, "arch", "+ 4;", "+ 6;", 9)
        check_edit(sim, "declaration", root, "decl", ":= 1;", ":= 9;", 15)
        check_edit(sim, "omit arch", root, "arch", None, None, None)
        check_timestamp(sim, root, edit=False)
        check_timestamp(sim, root, edit=True)
        check_copies(sim, root)


if __name__ == "__main__":
    main()
