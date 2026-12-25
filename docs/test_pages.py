# test_pages.py
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

"""Exercise the Pages build with local release assets, without a GitHub token."""

import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from playwright.sync_api import sync_playwright

import pages


def release(tag, number, *, preview=False, draft=False):
    return {
        "id": number, "tag_name": tag, "draft": draft, "prerelease": preview,
        "assets": [{"name": name, "id": number * 10 + i, "state": "uploaded"}
                   for i, name in enumerate(pages.FILES)],
    }


class PagesTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.site = Path(temp.name) / "site"
        self.dev = pages.TARGET / "manual"
        self.html = (self.dev / "shiran.html").read_bytes()
        self.pdf = (self.dev / "shiran.pdf").read_bytes()

        # Give every archived file a distinct marker to catch use of the wrong
        # release or a development build in place of a historical manual.
        def asset(record):
            number = str(record["id"]).encode()
            if record["name"] == "shiran.html":
                return self.html + b"<!-- " + number + b" -->"
            return b"%PDF-" + number

        self.download = self.enterContext(patch.object(pages, "download", side_effect=asset))

    def test_first_publication(self):
        for i, records in enumerate([[], [release("v1.0.0-beta.1", 1)]]):
            site = self.site.with_name(str(i))
            pages.assemble(site, self.dev, records)
            self.assertIsNone(json.loads((site / "versions.json").read_text())["latest"])
            for path in (site, site / "latest", site / "dev"):
                self.assertEqual((path / "shiran.pdf").read_bytes(), self.pdf)
                self.assertIn(b"const edition = 'dev'", (path / "index.html").read_bytes())

    def test_paginated_archive(self):
        unrelated = release("unrelated", 5)
        unrelated["assets"] = []
        records = [[release("v1.9.2", 4), release("v3.0.0", 3, preview=True), unrelated],
                   [release("v2.0.0-rc.1", 2), release("v1.10.0", 1), release("v4.0.0", 6, draft=True)]]
        with patch.object(pages, "api", return_value=json.dumps(records)) as api:
            pages.assemble(self.site, self.dev, pages.releases(), "v1.9.2")
            api.assert_called_once_with("?per_page=100", "--paginate", "--slurp")
        index = json.loads((self.site / "versions.json").read_text())
        self.assertEqual(index["latest"], "v1.10.0")
        self.assertEqual([v["path"] for v in index["releases"]],
                         ["v3.0.0", "v2.0.0-rc.1", "v1.10.0", "v1.9.2"])
        self.assertEqual(self.download.call_count, 8)
        for name, number in [(".", 1), ("latest", 1), ("v1.10.0", 1), ("v1.9.2", 4),
                             ("v2.0.0-rc.1", 2), ("v3.0.0", 3)]:
            path = self.site / name
            self.assertEqual((path / "shiran.pdf").read_bytes(), f"%PDF-{number}1".encode())
            self.assertIn(f"<!-- {number}0 -->", (path / "index.html").read_text())
        self.assertEqual((self.site / "dev/shiran.pdf").read_bytes(), self.pdf)
        self.assertNotIn(b"versions.json", (self.dev / "shiran.html").read_bytes())

    def test_incomplete_archive_stops_deployment(self):
        with self.assertRaisesRegex(ValueError, "pushed tag"):
            pages.assemble(self.site, self.dev, [], "v1.0.0")
        partial = release("v1.0.0", 1)
        partial["assets"].pop()
        with self.assertRaisesRegex(ValueError, "expected both"):
            pages.assemble(self.site, self.dev, [partial])
        self.download.side_effect = OSError("download failed")
        with self.assertRaisesRegex(OSError, "download failed"):
            pages.assemble(self.site, self.dev, [release("v1.0.0", 1)])

    def test_switch_versions(self):
        records = [release("v1.0.0", 1), release("v1.1.0", 2),
                   release("v1.2.0-rc.1", 3), release("feature/<example>", 4)]
        pages.assemble(self.site, self.dev, records)
        # Simulate an older manual before the field had its own heading.
        old = self.site / "v1.0.0/index.html"
        old.write_bytes(old.read_bytes().replace(b"target-constraints", b"target-xdc"))
        base = "https://example.invalid/shiran/"
        errors = []

        def serve(route):
            name = route.request.url.removeprefix(base).split("#")[0]
            path = self.site / name
            if path.is_dir():
                path /= "index.html"
            if not path.is_file():
                errors.append(name)
                route.abort()
            else:
                route.fulfill(path=path)

        with sync_playwright() as playwright:
            browser = playwright.chromium.launch()
            page = browser.new_page(offline=True)
            page.set_default_timeout(5000)
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(base + "**", serve)
            menu = page.get_by_role("combobox", name="Manual version")

            def check(directory, value, fragment):
                page.wait_for_url(base + directory + "#" + fragment)
                self.assertEqual(menu.input_value(), value)
                self.assertTrue(page.locator("#" + fragment).is_visible())
                self.assertEqual(page.locator(".pdf").evaluate("a => a.href"),
                                 base + directory + "shiran.pdf")

            page.goto(base + "#target-part")
            check("", "v1.1.0", "target-part")
            self.assertEqual(menu.locator("option:checked").inner_text(), "v1.1.0 (latest)")
            self.assertEqual(page.locator(".edition-note").count(), 0)
            menu.select_option("v1.0.0")
            check("v1.0.0/", "v1.0.0", "target-part")
            page.goto(base + "latest/#target-constraints")
            menu.select_option("v1.0.0")
            check("v1.0.0/", "v1.0.0", "target")
            page.locator(".jump[href='#bsp']").click()
            page.locator(".edition-note a").click()
            check("latest/", "v1.1.0", "bsp")
            page.go_back()
            check("v1.0.0/", "v1.0.0", "bsp")
            menu.select_option("releases/4")
            check("releases/4/", "releases/4", "bsp")
            self.assertIn("feature/<example>", page.locator(".edition-note").inner_text())
            menu.select_option("v1.2.0-rc.1")
            check("v1.2.0-rc.1/", "v1.2.0-rc.1", "bsp")
            self.assertIn("pre-release", page.locator(".edition-note").inner_text())
            menu.select_option("dev")
            check("dev/", "dev", "bsp")
            self.assertIn("Development", page.locator(".edition-note").inner_text())
            page.evaluate("document.fonts.ready")
            for width in (320, 375, 381, 420, 620, 621, 820, 821, 940, 1200, 1440):
                page.set_viewport_size({"width": width, "height": 800})
                self.assertEqual(page.evaluate("document.documentElement.scrollWidth"), width)
                self.assertGreater(menu.bounding_box()["width"], 70)
                self.assertLessEqual(page.locator(".mode").evaluate("b => b.getBoundingClientRect().right"), width)
            browser.close()
        self.assertEqual(errors, [])


if __name__ == "__main__":
    unittest.main()
