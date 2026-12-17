# Sidekix on macOS (port in progress, `mac-port` branch)

This is Phase 1 of the macOS port: Sidekix builds, bundles and runs on a Mac, with chat, voice,
MCP connectors (including the Playwright browser) and the companion window. The desktop features
that read or drive other apps' windows are still Windows-only (see "What works" below). Help
building them out is welcome.

## Get the build

1. Open the repo's **Actions** tab, then **macOS build**, then the latest green run on `mac-port`.
2. Download the **sidekix-macos-arm64-dmg** artifact (Apple Silicon: M1, M2, M3, M4). Unzip it to
   get `Sidekix_<version>_aarch64.dmg`. A run started by hand with the
   `universal-apple-darwin` option also works on Intel Macs.
3. Open the .dmg and drag **Sidekix** into **Applications**.

## Open it the first time (ad-hoc signed)

The build is ad-hoc signed, not signed with an Apple Developer ID or notarized, so Gatekeeper
blocks the first launch.

- Right-click (or Control-click) **Sidekix** in Applications and choose **Open**, then **Open**
  again. On macOS 15 or later, if that offers no Open button: try to open it once, then go to
  **System Settings > Privacy & Security** and click **Open Anyway**.
- If macOS says the app "is damaged and can't be opened", clear the download quarantine flag
  and open it again:

  ```sh
  xattr -cr /Applications/Sidekix.app
  ```

Grant **Microphone** when asked (voice chat). Each new build is a new ad-hoc signature, so macOS
may ask again after you update.

Sidekix keeps a normal Dock icon on macOS for now, so it is easy to find, quit and give
permissions to while testing. Its settings live in
`~/Library/Application Support/com.sidekix.app/`, and the xAI API key in the macOS Keychain.

## What works on macOS (Phase 1)

- The companion window, the chat panel, the tray menu, start at login
- Chat with Grok, and voice in and out through xAI (the mic records MP4/AAC in WKWebView)
- Shortcut combos such as Ctrl+Shift+V from Settings > Shortcuts
- MCP connectors. A Finder-launched app gets a bare PATH, so Sidekix adds `/opt/homebrew/bin`
  and `/usr/local/bin` so Homebrew's `node`/`npx` are found. The Playwright browser
  connector uses Google Chrome on macOS (Edge on Windows). Install Node.js LTS and Chrome first.
- Opening links (default browser), apps (by name, from /Applications) and files (`open`,
  Reveal in Finder)
- Attaching files; document conversion through the bundled MarkItDown sidecar

## Not on macOS yet (Phase 2)

| Feature | Windows uses | macOS plan |
| --- | --- | --- |
| Hold Right Shift to talk, bare modifier keys, circle to snip | low-level keyboard/mouse hooks (rshift.rs, circle.rs) | CGEventTap (Input Monitoring / Accessibility permission) |
| Analyze window, screen snip, area capture | GDI/DWM capture, xcap (winctx.rs, snip.rs) | ScreenCaptureKit or xcap (Screen Recording permission) |
| Window engagement: look, click, type (engage.rs, clickpath.rs) | SendInput, UI Automation | CGEvent + Accessibility (AXUIElement) |
| Highlighted-text capture (selection.rs) | simulated Ctrl+C | simulated Cmd+C via CGEvent |
| Window melding and stacking (latch.rs) | SetWindowPos z-order | CGWindowList + AX (approximate z-order) |
| Fullscreen fade, outline overlays, now-playing, dialog helper | Win32, WinRT | NSWorkspace / transparent windows / to be decided |

On macOS these report "not available on this system yet" instead of failing.

## Build it yourself on a Mac

```sh
xcode-select --install                     # Apple's command line tools
curl https://sh.rustup.rs -sSf | sh        # Rust (or: brew install rustup)
brew install node python@3.12
git clone https://github.com/arty778800/sidekix.git && cd sidekix
git checkout mac-port
npm ci
bash tools/markitdown/build-macos.sh       # makes src-tauri/binaries/markitdown-<your Mac's triple>
npm run tauri dev                          # dev mode with hot reload
npx tauri build --bundles app,dmg          # release .app and .dmg in src-tauri/target/release/bundle/
```

The sidecar must exist before any cargo or tauri command, because the build checks for it.

## Signing later

For friends beyond testers, a paid Apple Developer account allows a Developer ID signature plus
notarization (Tauri reads the `APPLE_CERTIFICATE`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`,
`APPLE_PASSWORD` and `APPLE_TEAM_ID` secrets), which removes the Gatekeeper steps above.
Until then `bundle.macOS.signingIdentity` is `"-"` (ad-hoc), with `src-tauri/Entitlements.plist`
granting the microphone under the hardened runtime.
