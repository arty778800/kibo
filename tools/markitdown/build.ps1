# Builds the MarkItDown sidecar into src-tauri\binaries\markitdown-x86_64-pc-windows-msvc.exe.
# Needs Python 3.10+ (py launcher or python on PATH). Everything stays in tools\markitdown\.venv.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$py = if (Get-Command py -ErrorAction SilentlyContinue) { 'py' } else { 'python' }
if (-not (Test-Path .venv)) { & $py -m venv .venv }
$vpy = Join-Path $PSScriptRoot '.venv\Scripts\python.exe'
& $vpy -m pip install -q --disable-pip-version-check markitdown==0.1.10 --no-deps
& $vpy -m pip install -q --disable-pip-version-check -r requirements.txt
$out = Join-Path $PSScriptRoot '..\..\src-tauri\binaries'
New-Item -ItemType Directory -Force $out | Out-Null
& $vpy -m PyInstaller --noconfirm --clean --onefile --console --name markitdown-x86_64-pc-windows-msvc `
  --paths stubs --additional-hooks-dir hooks --hidden-import magika --hidden-import pandas `
  --exclude-module numpy --exclude-module onnxruntime --exclude-module tkinter --exclude-module unittest `
  --exclude-module pydoc --exclude-module xlrd --exclude-module olefile `
  --distpath $out --workpath build-tmp --specpath build-tmp entry.py
if ($LASTEXITCODE -ne 0) { throw 'PyInstaller failed' }
Get-Item (Join-Path $out 'markitdown-x86_64-pc-windows-msvc.exe') | Select-Object FullName, Length
