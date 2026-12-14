# MarkItDown sidecar

Sidekix converts dropped documents (PDF, Word, Excel, PowerPoint, HTML, CSV, text) to Markdown
with Microsoft's [MarkItDown](https://github.com/microsoft/markitdown) (open source, MIT license)
before they go to Grok, which uses far fewer tokens than raw document text.

`build.ps1` makes a one-file PyInstaller exe at `src-tauri/binaries/markitdown-x86_64-pc-windows-msvc.exe`
(Tauri's `externalBin` naming). Run it once before `npm run tauri build`. The exe is not checked in.

To keep the sidecar small, `stubs/` replaces Magika (file-type sniffing; Sidekix passes real file
paths, so the extension is enough) and pandas (only `read_excel` + `to_html` are used, done with
openpyxl).
