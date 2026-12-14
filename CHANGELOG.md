# Changelog

All notable changes to Sidekix. Versions follow the app version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.

## [0.9.1] - 2026-12-13

- **Snap to window (meld).** Drag a companion next to an app window and drop it: it squishes, then melts into the window, flowing into a goo rim along the border in the companion's colours with a small blob head and peeking ^^ eyes on the edge. The rim follows the window as it moves or resizes, stays just above that window (windows in front of it stay in front), and hides while it's minimized. Pull the blob out to un-meld and let go; it also lets go when the window closes. While dragging, the window it would stick to is outlined.
- **Live window context.** A stuck companion reads its window right away (page or document text through UI Automation; a picture of the window when there's little text and window analysis is allowed), so questions are answered about that window with no snipping or pasting. The content is read again when the window's title changes, when it's older than 90 seconds, or on **Refresh**.
- **Context chain.** Hold Shift (or Ctrl) while dropping onto another window, or choose **+ Add window** in the right-click menu or the chat, to stack more windows. A badge on the companion shows the count; the chat lists the windows with remove buttons, **Refresh** and **Unstick**. The chain is a rolling window capped at about 24k tokens of window content, with the oldest window trimmed first.

## [0.9.0] - 2026-12-12

The first public release of **Sidekix**, a live 3D voice companion for the Windows desktop, powered by the Grok API.

- **Art, the flagship companion.** A winged twilight-indigo celestial spirit drawn by a new single-pass "spirit" shader: satin indigo shell with an aurora fresnel rim, scalloped aurora-teal to sunrise-gold wings, a gold-rimmed starlight chest core that pulses with the voice, and a floating gold halo ring with an orbiting star spark. While Grok thinks, Art curls into a glowing celestial orb.
- **Five companions.** Settings > Companion lists Art, Grok Bot, Tama, Ditto and Droid. New installs start with Art; a companion you already picked stays your choice.
- **Hold Right Shift to talk** anywhere, hold Ctrl+Shift and draw to circle something on screen, act on highlighted text in any app, and keep a per-chat workspace with the fanning document tray.
- **Sidekix everywhere.** App identifier `com.sidekix.app` (settings and chats in `%APPDATA%\com.sidekix.app`), workspace `Documents\Sidekix`, Credential Manager entries `xai-api-key.Sidekix` and `Sidekix MCP`, program `sidekix.exe` and a "Sidekix" Windows startup entry.
- **Grok speaks to you, not to a name.** Grok's instructions, tool descriptions and permission messages refer to "the user" and use the display name from Settings when one is set.
- **1-click install.** Per-user NSIS installer (no admin prompt) that fetches WebView2 silently if it is missing. Bring your own xAI API key; xAI API usage is billed separately by xAI.

## Earlier versions

Versions 0.8.0 to 0.8.35 were private development builds. Their highlights (companion renderer, push-to-talk, MCP connectors, permissions, document tray) are summarised in the README.
