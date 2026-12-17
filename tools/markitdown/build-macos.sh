#!/usr/bin/env bash
# Builds the MarkItDown sidecar for macOS into src-tauri/binaries/markitdown-<triple>
# (Tauri's externalBin naming). The triple defaults to this Mac's own (aarch64-apple-darwin on
# Apple Silicon, x86_64-apple-darwin on Intel); pass one to override the name.
# Needs Python 3.10+ (python3 on PATH; uv is used when present). Keeps its venv in .venv-macos.
set -euo pipefail
cd "$(dirname "$0")"
triple="${1:-}"
if [ -z "$triple" ]; then
  case "$(uname -m)" in
    arm64) triple=aarch64-apple-darwin ;;
    x86_64) triple=x86_64-apple-darwin ;;
    *) echo "Unknown Mac architecture: $(uname -m)" >&2; exit 1 ;;
  esac
fi
name="markitdown-$triple"
if [ ! -x .venv-macos/bin/python ]; then
  if command -v uv >/dev/null; then uv venv -q .venv-macos; else python3 -m venv .venv-macos; fi
fi
py=.venv-macos/bin/python
if command -v uv >/dev/null; then
  uv pip install -q --python "$py" markitdown==0.1.10 --no-deps && uv pip install -q --python "$py" -r requirements.txt
else
  "$py" -m pip install -q --disable-pip-version-check markitdown==0.1.10 --no-deps
  "$py" -m pip install -q --disable-pip-version-check -r requirements.txt
fi
out=../../src-tauri/binaries
mkdir -p "$out"
.venv-macos/bin/pyinstaller --noconfirm --clean --onefile --console --name "$name" \
  --paths stubs --additional-hooks-dir hooks --hidden-import magika --hidden-import pandas \
  --exclude-module numpy --exclude-module onnxruntime --exclude-module tkinter --exclude-module unittest \
  --exclude-module pydoc --exclude-module xlrd --exclude-module olefile \
  --distpath "$out" --workpath build-tmp-macos --specpath build-tmp-macos entry.py
ls -l "$out/$name"
