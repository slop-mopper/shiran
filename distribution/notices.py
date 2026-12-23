# notices.py
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

"""Check third-party licences against the locked, cached Cargo archives.

Release maintenance only. Neither building nor running Shiran invokes Python.
"""

import argparse
import hashlib
import io
import json
from pathlib import Path
import subprocess
import tarfile
import tomllib


ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "distribution/THIRD-PARTY.txt"
TARGETS = ("x86_64-unknown-linux-musl", "x86_64-pc-windows-msvc")
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def dependencies(target):
    """Use Cargo's target edges, excluding dev dependencies and host tools."""
    cargo = ["cargo", "+stable"]
    options = ["--locked", "--offline"]
    tree = subprocess.check_output(
        cargo + ["tree", *options, "--target", target, "--edges", "normal,no-proc-macro",
                 "--prefix", "none", "--format", "{p}"], cwd=ROOT, text=True)
    data = json.loads(subprocess.check_output(
        cargo + ["metadata", *options, "--format-version", "1", "--filter-platform", target],
        cwd=ROOT))
    packages = {f"{p['name']} v{p['version']}": p for p in data["packages"]}
    for line in tree.splitlines():
        # {p} can have a source path or Cargo's (*) deduplication marker.
        package = packages[" ".join(line.split()[:2])]
        if package["id"] != data["resolve"]["root"]:
            if package["source"] != REGISTRY:
                raise ValueError(f"review non-registry dependency: {package['id']}")
            yield package


def read_texts(package, checksum):
    """Check the original archive against Cargo.lock. Never unpack its paths."""
    directory = Path(package["manifest_path"]).parent
    index = directory.parent
    name = f"{package['name']}-{package['version']}"
    if index.parent.name != "src" or directory.name != name:
        raise ValueError(f"{name}: expected a normal unpacked Cargo registry")
    archive = index.parent.parent / "cache" / index.name / f"{name}.crate"
    data = archive.read_bytes()
    if hashlib.sha256(data).hexdigest() != checksum:
        raise ValueError(f"{name}: archive differs from Cargo.lock")

    texts = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as crate:
        for item in crate:
            if not item.isfile() or not Path(item.name).name.upper().startswith(
                    ("LICENCE", "LICENSE", "COPYRIGHT", "NOTICE")):
                continue
            text = crate.extractfile(item).read().decode("utf-8")
            texts[item.name.removeprefix(f"{name}/")] = "\n".join(
                line.rstrip() for line in text.splitlines()).strip("\n")
    return texts


def generate():
    """Use one shared Apache text where offered. Review new licence combinations."""
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    sums = {(p["name"], p["version"]): p["checksum"] for p in lock["package"]
            if p.get("source") == REGISTRY}
    packages = {(p["name"], p["version"]): p for target in TARGETS for p in dependencies(target)}
    apache = []
    apache_text = None
    documents = {}
    output = ["Shiran — third-party licences", ""]
    for (name, version), package in sorted(packages.items()):
        ident = f"{name} {version}"
        terms = package["license"]
        texts = read_texts(package, sums[name, version])
        if terms == "MPL-2.0" and name == "vhdl_syntax":
            output.extend([
                f"{ident} — Mozilla Public License 2.0",
                "https://www.mozilla.org/MPL/2.0/",
                "Unmodified source, including original notices:",
                f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
                "",
            ])
        elif terms in {
            "Apache-2.0", "Apache-2.0 OR MIT", "MIT OR Apache-2.0", "MIT/Apache-2.0",
            "Apache-2.0/MIT", "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
            "CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception",
            "CC0-1.0 OR MIT-0 OR Apache-2.0",
        }:
            apache.append(ident)
            # Use a single standard text, not a crate-specific completed appendix.
            template = texts.get("LICENSE-APACHE", "")
            if not apache_text and "Copyright [yyyy]" in template and "Apache License" in template:
                apache_text = template
            if name == "nonzero_ext":
                # This crate puts its attribution in the appendix.
                _, marker, attribution = texts["LICENSE.txt"].rpartition("Copyright")
                if not marker:
                    raise ValueError(f"review changed attribution for {ident}")
                documents[ident] = marker + attribution
        elif terms in {"MIT", "Unlicense OR MIT", "Zlib"}:
            documents[ident] = texts.get("LICENSE-MIT") or texts["LICENSE"]
        else:
            raise ValueError(f"review licence for {ident}: {terms}")

        for path, text in texts.items():
            if Path(path).name.upper().startswith(("NOTICE", "COPYRIGHT")):
                documents[f"{ident}/{path}"] = text

    if not apache_text:
        raise ValueError("no standard Apache-2.0 text in the selected packages")
    output.extend([
        "Apache License, Version 2.0",
        "Rust standard library — Copyright (c) The Rust Project Contributors",
        *apache, "", apache_text,
    ])
    for title, text in sorted(documents.items()):
        if not text:
            raise ValueError(f"empty notice for {title}")
        output.extend(["", title, "", text])
    return ("\n".join(output) + "\n").encode()


def main():
    """Default to a read-only release check. Replacements require --write."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--write", action="store_true", help="refresh THIRD-PARTY.txt")
    args = cli.parse_args()
    contents = generate()
    if args.write:
        OUTPUT.write_bytes(contents)
    elif not OUTPUT.is_file() or OUTPUT.read_bytes() != contents:
        raise SystemExit("stale licences; review and run distribution/notices.py --write")
    print(f"{OUTPUT.name}: {len(contents)} bytes")


if __name__ == "__main__":
    main()
