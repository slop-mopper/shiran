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
them, open the manual on GitHub Pages, download `shiran.html` or `shiran.pdf`
from a GitHub Release, or build either edition below.

## Publishing on GitHub

In the repository's **Settings → Pages**, set **Build and deployment → Source**
to **GitHub Actions**. Under **Settings → Environments → github-pages**, check
that the deployment rules allow `master` and release tags.

The [User manual workflow](../.github/workflows/manual.yml) builds and checks
both editions on each branch and tag push. You can download the `manual`
artefact from the workflow run. Only `master` and tags update GitHub Pages.

| Address relative to the site root | Manual |
| --- | --- |
| `dev/` | Current `master`, including when the workflow runs for a tag |
| `v1.2.0/` | The `v1.2.0` release, for example |
| `latest/` and the site root | Highest stable version, or `dev/` until the first stable release |

Each directory contains `index.html` and `shiran.pdf`. The version selector
reads `versions.json` from the site root. It appears only in the Pages copies.

### Publish a release

Update the version in `Cargo.toml` before tagging. Both editions print that
version. Use a tag such as `v1.2.0` or `v1.3.0-rc.1` (the `v` is optional).
The workflow creates a GitHub Release with generated notes and attaches
`shiran.html` and `shiran.pdf`. It marks new releases with a suffix such as
`-rc.1` as pre-releases. If the release already exists, the workflow replaces
only those two assets and leaves its settings and notes alone.

After publication, [the site builder](pages.py) downloads both files from
each published release that has a manual. It compares the three version
numbers, so publishing `v1.9.2` after `v1.10.0` won't change `latest/`.
Tags with a pre-release suffix and releases marked as pre-releases on GitHub
are excluded from that comparison. Other tag formats appear in the selector
under their tag names, but use `releases/<release ID>/` as their address and
can't become the default.

Keep the two files on each release. The site builder skips drafts and releases
without either file. If just one file is missing or a download fails, the
deployment stops and the previous site remains available. Restore the missing
asset and re-run the workflow. A Pages failure doesn't undo a release.

## Build both editions

These instructions are for maintainers on Linux. Reading the manual and using
*shiran* don't require any of the documentation tools.

From the repository root, with Python 3.11 or later, `pip`, `venv` and `npm`
installed, prepare the build directory:

```sh
sh docs/setup.sh
. target/manual/venv/bin/activate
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

Either file can be distributed on its own. If you serve the HTML over HTTP
or HTTPS, put `shiran.pdf` in the same directory for the PDF link. Keep
generated files under `target/`.

## Check an edition

Build the CLI from the same checkout. `docs/setup.sh` installs PyMuPDF and
Playwright in the virtual environment. With that environment active, install
the Chromium headless shell and check the two files:

```sh
cargo build --locked
python -m playwright install chromium --only-shell
python docs/check.py
python docs/test_pages.py
```

The Pages tests use local release fixtures and Chromium to check the version
selector, links between editions and the choice of stable version. They don't
contact GitHub.

On a minimal Ubuntu host, add `--with-deps` to the Playwright install command
to install Chromium's system dependencies, including Liberation Serif. This
requires administrator privileges.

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
