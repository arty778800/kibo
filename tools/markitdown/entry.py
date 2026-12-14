"""Sidekix's MarkItDown sidecar: converts one document to Markdown on stdout.

Usage: markitdown <file>          Markdown of the file, UTF-8 on stdout; errors on stderr, exit 1.
       markitdown --version

Bundled with Sidekix as a Tauri sidecar. MarkItDown is (c) Microsoft Corporation, MIT license
(see THIRD_PARTY_NOTICES.md).
"""
import sys


def main() -> int:
    args = sys.argv[1:]
    if not args:
        print("usage: markitdown <file>", file=sys.stderr)
        return 2
    if args[0] == "--version":
        from markitdown import __version__

        print(f"markitdown {__version__} (Sidekix sidecar)")
        return 0
    try:
        sys.stdout.reconfigure(encoding="utf-8")
    except Exception:
        pass
    try:
        from markitdown import MarkItDown

        result = MarkItDown(enable_plugins=False).convert(args[0])
    except Exception as err:  # noqa: BLE001 - reported to Sidekix as plain text
        print(f"{type(err).__name__}: {err}", file=sys.stderr)
        return 1
    sys.stdout.write(result.markdown or "")
    sys.stdout.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main())
