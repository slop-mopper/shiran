# check.py
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

"""Check the two rendered manuals against the manuscript and built CLI."""

import re
import shlex
import subprocess
import sys
import tomllib
from pathlib import Path

import pymupdf
from playwright.sync_api import sync_playwright

from build import DOCS, OUT, VERSION, manuscript


def check_reference(text, examples, binary):
    """Query only Clap's help tree. Never run a command copied from the manual."""
    pages = {match[1]: match[2] for match in re.finditer(
        r"^## `([a-z -]+)` (.*?)(?=^##? |\Z)", text, re.M | re.S)}
    options = {}

    def visit(command):
        help_text = subprocess.check_output([binary, "help", *command], text=True)
        name = " ".join(command)
        options[name] = set(re.findall(r"^  (?:-., |    )(--[\w-]+)", help_text, re.M))
        if command:
            assert name in pages, f"Missing command: {name}"
            required = options[name] - options[""]
            missing = required - set(re.findall(r"--[\w-]+", pages[name]))
            assert not missing, f"{name}: missing {missing}"
        if "Commands:\n" in help_text:
            listing = help_text.split("Commands:\n")[1].split("\n\n")[0]
            for child in re.findall(r"^  ([\w-]+) ", listing, re.M):
                if not command or child != "help":
                    visit([*command, child])

    visit([])
    assert set(pages) == options.keys() - {""}, "Outdated command topic"
    assert not options[""] - set(re.findall(r"--[\w-]+", text))
    assert subprocess.check_output([binary, "--version"], text=True).strip() == f"shiran {VERSION}"

    for language, code in examples:
        if language != "sh":
            continue
        for line in code.replace("\\\n", "").splitlines():
            args = shlex.split(line)
            if "shiran" not in args:
                continue
            args = args[args.index("shiran") + 1:]
            flags = {arg for arg in args if arg.startswith("--")}
            if "--manifest" in args:
                pos = args.index("--manifest")
                del args[pos:pos + 2]
            words = [arg for arg in args if not arg.startswith("-")]
            if not words:
                assert flags <= options[""], line
                continue
            name = " ".join(words[:2])
            if name not in options:
                name = words[0]
            assert name in options and flags <= options[name] | options[""], line
    print(f"CLI: {len(pages)} command topics and shell example options checked")


def check_settings(text, examples):
    """Flag missing field names in the prose and examples, not just in one or the other."""
    def keys(value):
        if isinstance(value, dict):
            for key, child in value.items():
                yield key
                yield from keys(child)
        elif isinstance(value, list):
            for child in value:
                yield from keys(child)

    configuration = text.split("\n# Configuration\n")[1]
    prose = re.sub(r"```.*?```", "", configuration, flags=re.S)
    tables = re.findall(r"^## `(\[.+?\])` ", configuration, re.M)
    for table in tables:
        tomllib.loads(table)

    # These keys are read individually or from arbitrary TOML maps. For
    # ordinary deserialised fields, check the names on the Rust input types.
    required = set("""
        schema name vivado include dependencies set project source target
        stdin stdout sleep_timer ttc_select_cntr xil_interrupt
    """.split())
    definitions = {
        "manifest/mod.rs": "Domain Application Boot SourceSet Design Profile Export Runs Target Test Simulation",
        "manifest/load.rs": "Dependency",
        "tools/config.rs": "Settings Installation Simulators",
    }
    for filename, types in definitions.items():
        source = (DOCS.parent / "src" / filename).read_text()
        for name in types.split():
            declaration = re.search(rf"\bstruct {name}\s*\{{([^}}]+)\}}", source)
            assert declaration, f"Check manual coverage for {name} in {filename}"
            fields = re.sub(r"#\[serde\(flatten\)\]\s*[^,]+,", "", declaration[1])
            required.update(re.findall(r"^\s*(?:pub )?(\w+): ", fields, re.M))

    samples = [tomllib.loads(code) for lang, code in examples if lang == "toml"]
    absent = required - set(keys(samples))
    assert not absent, f"Missing TOML examples: {absent}"
    absent = required - set(re.findall(r"\w+", prose))
    assert not absent, f"Missing field descriptions: {absent}"
    print(f"Configuration: {len(tables)} table topics, {len(samples)} TOML examples, {len(required)} field names")


def check_paper(examples):
    """Compare contents destinations and printed folios with the PDF outline."""
    with pymupdf.open(OUT / "shiran.pdf") as pdf:
        headings = [(title, p) for level, title, p in pdf.get_toc() if level <= 2][1:]
        contents = {}
        printed = []
        body = []
        for i, page in enumerate(pdf, 1):
            links = page.get_links()
            assert any(link.get("nameddest") == "contents" for link in links), i
            assert all(0 <= link["page"] < len(pdf) for link in links), i
            for x, y, right, bottom, text, *_ in page.get_text("blocks"):
                assert x >= 58 and right <= 538 and y >= 20 and bottom <= 819, (i, text)
            if i < headings[0][1]:
                # Typst can emit several link rectangles for one contents entry.
                for link in links:
                    if link["nameddest"] != "contents":
                        contents[link["nameddest"]] = link["page"] + 1
                printed += [int(n) for n in re.findall(r"\. +(\d+) *$", page.get_text(), re.M)]
            else:
                body.append(page.get_text())
        assert printed == list(contents.values()) == [p for _, p in headings]
        lines = {line.rstrip() for page in body for line in page.splitlines()}
        for _, code in examples:
            for line in code.splitlines():
                assert not line or line in lines, f"Missing or wrapped PDF example: {line}"
        print(f"PDF: {len(pdf)} pages, {len(contents)} contents entries, links and examples checked")


def check_screen(examples):
    """Read the saved file offline, including through a direct link without scripts."""
    uri = (OUT / "shiran.html").as_uri()
    errors = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        page = browser.new_page(offline=True)
        page.set_default_timeout(5000)
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("request", lambda req: errors.append(req.url) if req.url != uri else None)
        page.goto(uri)
        page.evaluate("document.fonts.ready")
        assert page.locator("pre code").all_text_contents() == [code for _, code in examples]
        topics = page.locator(".chapter").evaluate_all("items => items.map(it => it.id)")
        assert page.locator(".jump").count() == len(topics)
        assert page.locator("details:has(.jump[href='#root']) .jump").all_text_contents() == [
            node.text_content() for node in page.locator("article:has(.eyebrow:text-is('Configuration')) h2").all()
        ]

        def expect(slug):
            page.wait_for_selector(f"#{slug}:visible")
            assert page.locator(".chapter:visible").count() == 1
            page.wait_for_selector(f'.jump[aria-current=true][href="#{slug}"]', state="attached")

        expect("start")
        assert page.locator(".pdf").is_hidden()
        page.locator("#start a[href='#import-guide']").click()
        expect("import-guide")
        page.go_back()
        expect("start")
        page.go_forward()
        expect("import-guide")
        page.keyboard.press("/")
        page.locator("dialog input").fill("library_files")
        page.keyboard.press("Enter")
        expect("installation-table")
        page.reload()
        expect("installation-table")
        assert page.url.endswith("#installation-table-library-files")
        page.locator(".mode").click()
        assert page.locator("html").get_attribute("data-theme") == "dark"
        page.set_viewport_size({"width": 360, "height": 700})
        page.locator(".mobile").click()
        page.locator(".jump[href='#bsp']").click()
        expect("bsp")
        button = page.locator("#bsp .copy").first
        button.click()
        page.wait_for_function("document.querySelector('#bsp .copy').textContent !== 'Copy'")

        for width in (320, 420, 600, 820, 821, 940, 1200, 1440):
            page.set_viewport_size({"width": width, "height": 860})
            for slug in topics:
                overflow = page.evaluate("""id => {
                    location.hash = id;
                    const doc = document.documentElement;
                    return doc.scrollWidth - doc.clientWidth;
                }""", slug)
                assert overflow == 0, (width, slug, overflow)
        plain = browser.new_page(offline=True, java_script_enabled=False)
        plain.goto(uri + "#target-part")
        assert plain.locator(".chapter:visible").get_attribute("id") == "target"

        # Serve the same bytes at a project site URL without contacting GitHub.
        site = "https://example.invalid/shiran/"
        hosted = browser.new_page(offline=True)
        hosted.route(site, lambda route: route.fulfill(path=OUT / "shiran.html"))
        hosted.goto(site)
        pdf = hosted.locator(".pdf")
        assert pdf.is_visible() and pdf.evaluate("link => link.href") == site + "shiran.pdf"
        browser.close()
    assert not errors, errors
    print(f"HTML: {len(topics)} topics, offline navigation, search, copy and layout checked")


if __name__ == "__main__":
    source = manuscript()
    snippets = re.findall(r"```(\w+)\n(.*?)\n```", source, re.S)
    runner = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT.parent / "debug/shiran"
    check_reference(source, snippets, runner.resolve())
    check_settings(source, snippets)
    check_paper(snippets)
    check_screen(snippets)
