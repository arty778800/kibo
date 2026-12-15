#!/usr/bin/env bash
# Builds the MarkItDown sidecar for Linux into src-tauri/binaries/markitdown-x86_64-unknown-linux-gnu
# (Tauri's externalBin naming). Needs Python 3.10+ and uv or python3-venv. Keeps its venv in .venv-linux.
set -euo pipefail
cd "$(dirname "$0")"
if [ ! -x .venv-linux/bin/python ]; then
  if command -v uv >/dev/null; then uv venv -q .venv-linux; else python3 -m venv .venv-linux; fi
fi
py=.venv-linux/bin/python
if command -v uv >/dev/null; then
  uv pip install -q --python "$py" markitdown==0.1.10 --no-deps && uv pip install -q --python "$py" -r requirements.txt
else
  "$py" -m pip install -q markitdown==0.1.10 --no-deps && "$py" -m pip install -q -r requirements.txt
fi
out=../../src-tauri/binaries
mkdir -p "$out"
.venv-linux/bin/pyinstaller --noconfirm --clean --onefile --console --name markitdown-x86_64-unknown-linux-gnu \
  --paths stubs --additional-hooks-dir hooks --hidden-import magika --hidden-import pandas \
  --exclude-module numpy --exclude-module onnxruntime --exclude-module tkinter --exclude-module unittest \
  --exclude-module pydoc --exclude-module xlrd --exclude-module olefile \
  --distpath "$out" --workpath build-tmp-linux --specpath build-tmp-linux entry.py
ls -l "$out/markitdown-x86_64-unknown-linux-gnu"
