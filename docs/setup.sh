# setup.sh
# SPDX-License-Identifier: MPL-2.0
# This file was created by an AI model: gpt-6.3-astra

# Keep the manual's build and check tools out of the system installation.
set -eu

python3 -m venv target/manual/venv
target/manual/venv/bin/python -m pip install \
    pypandoc-binary==1.17 typst==0.15.2 fonttools==4.69.1 brotli==1.2.1 \
    pymupdf==1.27.2.3 playwright==1.59.0
npm install --prefix target/manual --ignore-scripts --no-save --no-package-lock \
    @fontsource/ibm-plex-sans@5.3.1 @fontsource/ibm-plex-mono@5.3.2
