# *shiran* user manual

For a first project, start with [the installation and host requirements](manual/01-start.md)
and [the tutorials](manual/02-tutorials.md). The tutorials use the small designs
in [`probes/`](../probes/). They don't require a board.

The reference covers the [command line and project inspection](manual/03-cli.md),
[simulation and FPGA builds](manual/04-hdl.md), [Vivado projects, IP and block
designs](manual/05-vivado.md), and [Zynq software and hardware access](manual/06-software.md).
The Configuration section spans four source files: [projects and tests](manual/07-project.md),
[hardware](manual/08-hardware.md), [software](manual/09-software.md) and
[machine settings](manual/10-settings.md).

The links between topics use addresses within the finished manual. To follow
them, build either edition below.

## Build both editions

These instructions are for maintainers on Linux. Reading the manual and using
*shiran* don't require any of the documentation tools.

From the repository root, with Python 3.11 or later, `pip`, `venv` and `npm`
installed, prepare the build directory:

```sh
mkdir -p target/manual
python3 -m venv target/manual/venv
. target/manual/venv/bin/activate
python -m pip install pypandoc-binary==1.17 typst==0.15.2 \
  fonttools==4.69.1 brotli==1.2.1
npm install --prefix target/manual --ignore-scripts --no-save --no-package-lock \
  @fontsource/ibm-plex-sans@5.3.1 @fontsource/ibm-plex-mono@5.3.2
```

The PDF uses Liberation Serif for body text. Install the regular, italic and
bold TrueType faces. The default directory is `/usr/share/fonts/truetype/liberation`.
If your distribution puts `LiberationSerif-Regular.ttf` elsewhere, set
`MANUAL_SERIF_DIR` to the directory containing those files.

With the virtual environment active, run:

```sh
python docs/build.py
```

- Open `target/manual/shiran.html` directly in a browser. The file contains
  all the topics, fonts, styles and scripts. Press `/` to search. A bookmark
  such as `shiran.html#target-part` opens a particular field.
- Open `target/manual/shiran.pdf` for the A4 edition. Pandoc converts the
  same manuscript to Typst, which sets the pages, contents and bookmarks
  independently of the browser layout.

Either file can be distributed on its own. Both use the version in
[`Cargo.toml`](../Cargo.toml). Keep generated files under `target/`.

## Check an edition

Build the CLI from the same checkout. The checks require PyMuPDF, Playwright
and its Chromium headless shell. On a minimal Linux host, install Chromium's
shared-library prerequisites as described in the Playwright installation
instructions.

```sh
cargo build --locked
python -m pip install pymupdf==1.27.2.3 playwright==1.59.0
python -m playwright install chromium --only-shell
python docs/check.py
```

If Cargo uses another target directory, pass the executable path as the sole
argument to `docs/check.py`. The script reads the CLI's help and version,
checks example syntax and reference coverage, opens the HTML offline and checks
the PDF links, page bounds and code examples. It doesn't execute commands from
the manuscript or run FPGA tools. Test changed procedures separately in a
writable copy of the relevant example.

## Add or change a topic

Edit the numbered Markdown files in `manual/` in reading order. Use a level-one
heading for a major section and a level-two heading for each topic. A section
can continue across a file boundary. For example, the hardware configuration
tables belong to Configuration, so `08-hardware.md` starts at level two.

Give each topic a permanent address, for example `## Build the divider {#build-guide}`.
Link to it with `[Build the divider](#build-guide)`. A level-three heading gets
the topic ID followed by a hyphen and the heading text in lower case, with
punctuation and spaces replaced by hyphens. This gives repeated field names
such as `sources` a distinct address in each table.

Use `.page` after the topic ID inside the braces to start a fresh PDF page
where the natural break would split an example or procedure. The class doesn't
affect HTML navigation. After editing, rebuild both files before running the
checks.
