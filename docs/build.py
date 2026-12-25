# build.py
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

"""Build both editions of the manual from the same ordered Markdown chapters."""

import base64
import os
import re
import subprocess
import tomllib
from dataclasses import dataclass
from pathlib import Path

import pypandoc
import typst
from fontTools.ttLib import TTFont

DOCS = Path(__file__).resolve().parent
OUT = DOCS.parent / "target/manual"
TEMPLATES = DOCS / "templates"
VERSION = tomllib.loads((DOCS.parent / "Cargo.toml").read_text())["package"]["version"]


@dataclass
class Topic:
    section: str
    title: str
    slug: str
    body: str

    def link(self, attributes=""):
        return f'<a href="#{self.slug}" {attributes}>{self.title}</a>'


def manuscript():
    """Keep field addresses stable and local to their table, even for repeated keys."""
    parts = []
    for path in sorted((DOCS / "manual").glob("*.md")):
        slug = None
        for line in path.read_text().splitlines():
            if line.startswith("## "):
                match = re.fullmatch(r"## .+ \{#([a-z0-9-]+)(?: \.page)?}", line)
                if not match:
                    raise ValueError(f"Give this topic a permanent ID: {line}")
                slug = match[1]
            elif line.startswith("### "):
                key = re.sub("[^a-z0-9]+", "-", line[4:].lower()).strip("-")
                line += f" {{#{slug}-{key}}}"
            parts.append(line)
        parts.append("")
    return "\n".join(parts)


def convert(text, target):
    return subprocess.run(
        [pypandoc.get_pandoc_path(), "-f", "markdown-smart", "-t", target,
         "--syntax-highlighting=none", "--wrap=none"],
        input=text, capture_output=True, check=True, text=True,
    ).stdout


def fonts():
    """Use the same Plex faces for both editions. Typst needs uncompressed fonts."""
    directory = OUT / "fonts"
    directory.mkdir(exist_ok=True)
    css, notices = [], []
    for family in ("Sans", "Mono"):
        stem = "ibm-plex-" + family.lower()
        package = OUT / "node_modules/@fontsource" / stem
        notices.append((package / "LICENSE").read_text())
        for weight, style in [(400, "normal"), (500, "normal"), (600, "normal"),
                              (400, "italic"), (600, "italic")]:
            if style == "italic" and family == "Mono":
                continue
            path = package / "files" / f"{stem}-latin-{weight}-{style}.woff2"
            font = TTFont(path)
            font.flavor = None
            font.save(directory / (path.stem + ".ttf"))
            encoded = base64.b64encode(path.read_bytes()).decode()
            css.append(
                f'@font-face{{font-family:"IBM Plex {family}";font-style:{style};'
                f'font-weight:{weight};font-display:swap;src:url(data:font/woff2;base64,{encoded})}}'
            )
    return "\n".join(css), "\n".join(notices).replace("--", "- -")


def snippet(match):
    language, body = match.groups()
    labels = {"sh": "Shell", "text": "Syntax", "toml": "TOML", "vhdl": "VHDL",
              "tcl": "Vivado Tcl Console", "systemverilog": "SystemVerilog"}
    copy = '<button class="copy" aria-live="polite">Copy</button>'
    if language == "text":
        copy = ""
    elif language == "sh":
        body = re.sub(r"(?m)^shiran\b", '<b>shiran</b>', body)
        body = re.sub(r"--[a-z-]+", r"<span>\g<0></span>", body)
    elif language == "toml":
        body = re.sub(r'("[^"]*")', r"<span>\g<0></span>", body)
    return (f'<div class="snippet"><div class="action">{labels[language]}{copy}</div>'
            f'<pre><code>{body}</code></pre></div>')


def topics(rendered):
    """Pandoc emits one unwrapped heading line per section, topic and subheading."""
    for chapter in re.split(r"(?=<h1 )", rendered)[1:]:
        section = re.match(r"<h1 [^>]+>(.+)</h1>", chapter)[1]
        for part in re.split(r"(?=<h2 )", chapter)[1:]:
            header, body = part.split("\n", 1)
            slug, title = re.fullmatch(r'<h2 [^>]*\bid="([^"]+)"[^>]*>(.+)</h2>', header).groups()
            yield Topic(section, title, slug, body)


def page(topic, neighbours):
    body = re.sub(r'<pre class="(\w+)"><code>(.*?)</code></pre>', snippet, topic.body, flags=re.S)
    local = "".join(f'<a href="#{key}">{title}</a>'
                    for key, title in re.findall(r'<h3 id="([^"]+)">(.+?)</h3>', body))
    body = body.replace('<h3 id=', '<h3 tabindex="-1" id=')
    return f"""<section class="chapter" id="{topic.slug}">
<div class="topic"><article>
<div class="eyebrow">{topic.section}</div>
<h2 tabindex="-1">{topic.title}</h2>
{body}</article><nav class="adjacent" aria-label="Adjacent topics">{neighbours}</nav></div>
<nav class="outline" aria-label="On this page"><div>On this page</div>{local}</nav>
</section>"""


def screen(text, css, notices):
    all_topics = list(topics(convert(text, "html5")))
    groups, pages = {}, []
    for i, topic in enumerate(all_topics):
        groups.setdefault(topic.section, []).append(topic.link('class="jump"'))
        neighbours = ""
        if i:
            neighbours += all_topics[i-1].link('rel="prev"')
        if i + 1 < len(all_topics):
            neighbours += all_topics[i+1].link('rel="next"')
        pages.append(page(topic, neighbours))
    nav = "\n".join(f'<details open><summary>{section}</summary>{"".join(links)}</details>'
                    for section, links in groups.items())
    output = (TEMPLATES / "manual.html").read_text()
    for key, value in {
        "VERSION": VERSION, "FONTS": css, "NOTICES": notices, "NAV": nav,
        "PAGES": "\n".join(pages), "HOME": all_topics[0].slug,
    }.items():
        output = output.replace(f"@@{key}@@", value)
    anchors = re.findall(r' id="([^"]+)"', output)
    missing = set(re.findall(r'href="#([^"]+)"', output)) - set(anchors)
    duplicates = {key for key in anchors if anchors.count(key) > 1}
    if missing or duplicates:
        raise ValueError(f"Broken links: {missing}; duplicate IDs: {duplicates}")
    (OUT / "shiran.html").write_text(output)
    print(f"HTML: {len(groups)} sections, {len(pages)} topics")


def paper(text):
    # Mark print breaks and callouts before conversion: the Typst writer drops
    # heading classes and the distinction between the two kinds of fenced div.
    text = re.sub(r"(?m)^(## .+) \.page}", r"PRINTBREAK\n\n\1}", text)
    text = re.sub(r"(?m)^::: (check|caution)\n", r"::: \1\nNOTICE\1 ", text)
    content = convert(text, "typst").replace("PRINTBREAK\n", "#pagebreak(weak:true)\n")
    content = re.sub(r"(?m)^= ", "#pagebreak(weak:true)\n= ", content)
    content = re.sub(r"#block\[\s*NOTICE(check|caution) ", r'#notice("\1")[', content)
    content = content.replace("columns: (50%, 50%)", "columns: (32%, 68%)")
    content = content.replace("table.hline(),", "")
    template = (TEMPLATES / "manual.typ").read_text().replace("@@VERSION@@", VERSION)
    source = OUT / "manual.typ"
    source.write_text(template + "\n" + content)
    # Keep the body face explicit so a missing font does not silently reflow the book.
    serif = Path(os.environ.get("MANUAL_SERIF_DIR", "/usr/share/fonts/truetype/liberation"))
    for face in ("Regular", "Bold", "Italic"):
        if not (serif / f"LiberationSerif-{face}.ttf").is_file():
            raise SystemExit(f"Missing Liberation Serif {face} in {serif}; set MANUAL_SERIF_DIR")
    _, warnings = typst.compile_with_warnings(
        str(source), output=str(OUT / "shiran.pdf"), ignore_system_fonts=True,
        font_paths=[str(OUT / "fonts"), str(serif)],
    )
    for warning in warnings:
        print(warning)
    if warnings:
        raise SystemExit("Check the Typst warnings before distributing the manual")
    print("PDF:", OUT / "shiran.pdf")


if __name__ == "__main__":
    document = manuscript()
    screen(document, *fonts())
    paper(document)
