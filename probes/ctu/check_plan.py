# check_plan.py
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

"""Compare the pinned CTU standalone bench with VUnit, independently of simulation."""

import json
import random
import subprocess
import sys
from pathlib import Path
from tempfile import NamedTemporaryFile

from vunit.project import Project


def expected_sources():
    """Read only the library and file entries used in this snapshot's source lists."""
    sources = {}
    for manifest in (
        "src/slf_rtl.yml",
        "test/slf_tb_common.yml",
        "test/slf_tb_dependencies_simple.yml",
        "test/slf_tb_top_simple.yml",
    ):
        path = Path(manifest)
        lines = path.read_text().splitlines()
        library = next(line.split()[1] for line in lines if line.startswith("library:"))
        for line in lines:
            if line.strip().startswith("- file:"):
                source = path.parent / line.split(":", 1)[1].strip()
                sources[source.as_posix()] = library

    if len(sources) != 302:
        raise ValueError("expected the pinned 302-file CTU source set")
    return sources


def check_edges(sources, rank):
    """VUnit may order unrelated units differently. Check prerequisites, not positions."""
    project = Project()
    for library in set(sources.values()):
        project.add_library(library, library)

    files = {name: project.add_source_file(name, sources[name]) for name in sorted(sources, reverse=True)}
    graph = project.create_dependency_graph()
    count = 0
    for name, source in files.items():
        for dependency in graph.get_direct_dependencies(source):
            if rank[dependency.name] >= rank[name]:
                raise ValueError(f"{dependency.name} must precede {name}")
            count += 1

    # Catch a partial reference scan rather than accepting fewer checks silently.
    if count != 1426:
        raise ValueError(f"expected 1426 analysis edges from VUnit 4.7.1, got {count}")
    print(f"{len(rank)} files, {count} direct VUnit analysis dependencies satisfied")


def shuffled_plan(binary, sources, seed):
    """Replace globs with shuffled explicit selections, still using inferred order."""
    paths = sorted(sources)
    random.Random(seed).shuffle(paths)

    # Keep the temporary manifest beside feature.toml so the source root is unchanged.
    with NamedTemporaryFile(mode="w", dir=".", suffix=".toml") as manifest:
        manifest.write('schema = 1\nname = "shuffle"\n')
        for name in ("rtl", "tb"):
            library = f"ctu_can_fd_{name}"
            files = [path for path in paths if sources[path] == library]
            manifest.write(f'[set.{name}]\nlibrary = "{library}"\nfiles = {json.dumps(files)}\n')

        manifest.write('[test.loopback]\ntop = "ctu_can_fd_tb.tb_top_ctu_can_fd"\nsources = ["@rtl", "@tb"]\n')
        manifest.flush()
        return subprocess.check_output([binary, "--manifest", manifest.name, "sources"])


def main(binary):
    """Run from the staged CTU directory with a path to the shiran executable."""
    baseline = subprocess.check_output([binary, "--manifest", "feature.toml", "sources", "--test", "loopback"])
    rows = [line.split("\t") for line in baseline.decode().splitlines()]
    sources = expected_sources()
    if len(rows) != len(sources) or {path: lib for _, lib, path in rows} != sources:
        raise ValueError("shiran's file selection or library assignments differ from CTU's lists")

    check_edges(sources, {path: i for i, (_, _, path) in enumerate(rows)})
    for seed in range(5):
        if shuffled_plan(binary, sources, seed) != baseline:
            raise ValueError(f"plan changed for seed {seed}")
    print("5 identical shuffled plans")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 check_plan.py /path/to/shiran")
    main(sys.argv[1])
