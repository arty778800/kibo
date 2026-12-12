# Changelog

All notable changes to Kibo. Versions follow the app version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.

## [0.9.0] - 2026-12-12

The first public release of **Kibo**, a live 3D voice companion for the Windows desktop, powered by the Grok API.

- **Kibo, the flagship companion.** A winged twilight-indigo celestial spirit drawn by a new single-pass "spirit" shader: satin indigo shell with an aurora fresnel rim, scalloped aurora-teal to sunrise-gold wings, a gold-rimmed starlight chest core that pulses with the voice, and a floating gold halo ring with an orbiting star spark. While Grok thinks, Kibo curls into a glowing celestial orb.
- **Five companions.** Settings > Companion lists Kibo, Grok Bot, Tama, Ditto and Droid. New installs start with Kibo; a companion you already picked stays your choice.
- **Hold Right Shift to talk** anywhere, hold Ctrl+Shift and draw to circle something on screen, act on highlighted text in any app, and keep a per-chat workspace with the fanning document tray.
- **Kibo everywhere.** App identifier `com.kibo.app` (settings and chats in `%APPDATA%\com.kibo.app`), workspace `Documents\Kibo`, Credential Manager entries `xai-api-key.Kibo` and `Kibo MCP`, program `kibo.exe` and a "Kibo" Windows startup entry.
- **Grok speaks to you, not to a name.** Grok's instructions, tool descriptions and permission messages refer to "the user" and use the display name from Settings when one is set.
- **1-click install.** Per-user NSIS installer (no admin prompt) that fetches WebView2 silently if it is missing. Bring your own xAI API key; xAI API usage is billed separately by xAI.

## Earlier versions

Versions 0.8.0 to 0.8.35 were private development builds. Their highlights (companion renderer, push-to-talk, MCP connectors, permissions, document tray) are summarised in the README.
