# pages.py
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

"""Assemble a fresh Pages tree from the checked master build and GitHub Releases."""

import json
import os
import re
import subprocess
from dataclasses import dataclass
from pathlib import Path

DOCS = Path(__file__).resolve().parent
TARGET = DOCS.parent / "target"
FILES = ("shiran.html", "shiran.pdf")
VERSION = re.compile(
    r"v?([0-9]+)\.([0-9]+)\.([0-9]+)(-[a-zA-Z0-9.-]+)?(?:\+[a-zA-Z0-9.-]+)?"
)


def api(endpoint, *options):
    """Use the workflow's read-only token for this repository's releases only."""
    repo = os.environ["GH_REPO"]
    return subprocess.check_output(["gh", "api", f"repos/{repo}/releases{endpoint}", *options])


def releases():
    pages = json.loads(api("?per_page=100", "--paginate", "--slurp"))
    return [release for page in pages for release in page]


def download(asset):
    data = api(f"/assets/{int(asset['id'])}", "-H", "Accept: application/octet-stream")
    if len(data) != asset["size"]:
        raise ValueError(f"Incomplete download of asset {asset['id']}")
    return data


@dataclass
class Edition:
    tag: str
    path: str
    number: tuple
    prerelease: bool
    assets: dict

    def index_entry(self):
        return {"tag": self.tag, "path": self.path, "prerelease": self.prerelease}


def editions(records):
    """Order numbered releases by version, not publication date or tag spelling."""
    manuals = []
    for release in records:
        if release["draft"]:
            continue
        tag = release["tag_name"]
        assets = {a["name"]: a for a in release["assets"] if a["name"] in FILES}
        if not assets:
            continue
        if len(assets) != len(FILES) or any(a["state"] != "uploaded" for a in assets.values()):
            raise ValueError(f"{tag}: expected both {' and '.join(FILES)}")

        # Arbitrary tags can contain slashes or collide with dev and latest.
        # Only use a tag as a directory name when it matches the version grammar.
        match = VERSION.fullmatch(tag)
        number = tuple(map(int, match.groups()[:3])) if match else ()
        preview = release["prerelease"] or bool(match and match[4])
        release_id = int(release["id"])
        path = tag if match else f"releases/{release_id}"
        manuals.append(Edition(tag, path, number, preview, assets))
    return sorted(manuals, key=lambda item: (item.number, not item.prerelease), reverse=True)


def publish(site, path, edition, html, pdf):
    """Add the online controls to the Pages copy only. Leave release assets intact."""
    if b"</head>" not in html or not pdf.startswith(b"%PDF-"):
        raise ValueError(f"{edition}: invalid manual download")
    controls = (DOCS / "templates/versions.html").read_text()
    root = "../" * len(Path(path).parts) or "./"
    controls = controls.replace("@@ROOT@@", root).replace("@@EDITION@@", edition)
    directory = site / path
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "index.html").write_bytes(html.replace(b"</head>", controls.encode() + b"</head>", 1))
    (directory / "shiran.pdf").write_bytes(pdf)


def assemble(site, development, records, expected_tag=""):
    """Build all directories together. A failed download must stop deployment."""
    manuals = editions(records)
    if expected_tag and not any(item.tag == expected_tag for item in manuals):
        raise ValueError(f"No published manual for the pushed tag {expected_tag}")

    latest = next((item.path for item in manuals if item.number and not item.prerelease), None)
    index = {"latest": latest, "releases": [item.index_entry() for item in manuals]}
    site.mkdir()
    (site / "versions.json").write_text(json.dumps(index, indent=2) + "\n")

    def stage(edition, html, pdf):
        destinations = [edition]
        if edition == (latest or "dev"):
            destinations.extend([".", "latest"])
        for path in destinations:
            publish(site, path, edition, html, pdf)

    stage("dev", (development / "shiran.html").read_bytes(), (development / "shiran.pdf").read_bytes())
    for item in manuals:
        stage(item.path, download(item.assets["shiran.html"]), download(item.assets["shiran.pdf"]))
    print(f"Published tree: dev, {len(manuals)} releases; default: {latest or 'dev'}")


if __name__ == "__main__":
    assemble(TARGET / "site", TARGET / "manual", releases(), os.getenv("RELEASE_TAG"))
