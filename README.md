<div align="center">

<img src="docs/images/sidekix-banner.jpg" alt="Art, the winged celestial spirit companion: three-quarter view, front view and celestial-orb ball form" width="100%">

# Sidekix

**A live 3D voice companion for your Windows or Linux desktop, powered by the Grok API or your own local model.**

Hold **Right Shift** anywhere and just talk. No tabs. No copy-pasting. No losing your place.

### [⬇️ Download Sidekix v0.9.5](https://github.com/arty778800/sidekix/releases/latest)

<sub>Windows 10 / 11 (64-bit) installer, or Linux x86_64 AppImage / .deb · bring your own xAI API key, or use a local model</sub>

</div>

![Sidekix desktop companion demo](assets/sidekix-demo.gif)

---

## ✨ Why Sidekix

- 🎙️ **Hold Right Shift anywhere to talk.** Sidekix listens only while the key is held, and Grok answers out loud with xAI text-to-speech. No wake word, no window switching. A quick tap still types a capital letter.
- 🪽 **5 original live 3D companions.** **Art** (the flagship winged celestial spirit with a glowing starlight core, halo ring and orbiting spark), **Grok Bot**, **Tama**, **Ditto** and **Droid**, rendered natively in WebGL2 with real-time mood and voice animation. Toss one across the screen and it curls into a ball, rolls and bounces.
- ✨ **Tension (new in v0.9.6).** A seventh companion: the live Tension mesh from Hunter Tyler's Motion Lab, a woven wire sheet that folds, rises with your voice, races while Sidekix thinks and lifts under your cursor.
- ✨ **Visi (new in v0.9.6).** A sixth companion: [Visi](https://github.com/joshkim456/visi) by Josh Kim, a glowing figure whose colours, spikes and posture follow its feelings. It nods while you talk, gathers into a ball while Sidekix works, moves with the spoken reply and watches your cursor. Pick one of its seven looks in **Settings > Companion**.
- 👀 **Sees what you see.** Hold **Ctrl+Shift** and circle anything on screen, or highlight text in any app for instant *Explain, Summarize, Translate or Rewrite*.
- 🧲 **Snap to window + context chain (v0.9.3).** Drag a companion next to any app window and it melts into that window: it flows into a goo rim along the window's border in its own colours, with a little blob head peeking out on the edge, follows the window as it moves or resizes, and reads it (page or document text through UI Automation, or a picture when there's no text). Ask anything and it answers about that window, with no snipping or pasting. To add more windows, **drag them onto the melded window**: they stack behind it in a cascade, the goo rim wraps the whole stack, and they all go into one rolling context chain (drag one back out to remove it; Shift-drop and **+ Add window** work too; pull the blob out to let go); a badge shows how many are attached, and the oldest content is dropped first when the budget fills.
- 📄 **Documents as Markdown (new in v0.9.4).** Drop a PDF, Word, Excel or PowerPoint file on a companion; it's converted to Markdown with Microsoft's MarkItDown so it uses far fewer tokens. A chip shows the file and about how many tokens it adds (× removes it), and melded document windows (PDF and Office) are converted from their file when their on-screen text is thin.
- 🏠 **Local models (new in v0.9.5).** In **Settings > Account**, under your xAI API key, turn on **Use a local model** and point Sidekix at LM Studio, Ollama or any OpenAI-compatible server (on this computer or another one on your network). Chat, context-chain questions and document questions then run on your local model. Voice needs an xAI key.
- 🐧 **Linux downloads (new in v0.9.5).** Sidekix now builds for Linux x86_64 as an AppImage and a .deb. Companions, chat, voice, document drop and local models work on Linux. Window melding and stacking work in X11 sessions and can be switched on or off in **Settings > Companion**; on Wayland the switch is disabled with a note.
- 🗂️ **Per-chat workspaces and a fanning Doc Tray.** Every conversation keeps its own files, snips, outputs and native Windows actions. Hover a stack and the cards fan out.
- ⚡ **1-click per-user Windows install.** A lightweight native Rust + Tauri 2 app: 3.6 MB installer, no admin prompt, and WebView2 is handled automatically.

**Plus:** open apps (QuickBooks, Outlook, Excel) and web pages by voice, control music, web and X search, automatic research briefs with sources, MCP connectors, a **Ctrl+K** command palette, rebindable hotkeys, and it gets out of the way when a fullscreen game is running.

## 🚀 Install in 3 steps

### Windows

1. **Download** [`Sidekix_0.9.5_x64-setup.exe`](https://github.com/arty778800/sidekix/releases/latest).
2. **Double-click it.** It installs just for you, with no admin prompt. If SmartScreen says it protected your PC, click **More info → Run anyway** (the installer isn't code-signed yet).
3. **Paste your xAI API key** from [console.x.ai](https://console.x.ai) when Sidekix opens, then **hold Right Shift and talk.**

### Linux (x86_64)

- **AppImage:** download the AppImage from the release, make it executable with `chmod +x Sidekix_0.9.5_amd64.AppImage` and run it with `./Sidekix_0.9.5_amd64.AppImage`.
- **.deb** (Ubuntu, Debian and similar): download the .deb from the release, then install it with `sudo apt install ./Sidekix_0.9.5_amd64.deb`.

Linux needs WebKitGTK 4.1 (the .deb installs it as a dependency; most desktops already have it). On Linux your xAI key is stored in the desktop keyring (Secret Service).

## 🖥️ Local models

1. Start a local server. **LM Studio:** open the **Developer** tab and click **Start server** (default port 1234). **Ollama:** run `ollama serve` (default port 11434) after pulling a model with `ollama pull`.
2. In Sidekix, open **Settings > Account**, find **Local model** under your xAI API key, turn on **Use a local model**, and pick **LM Studio**, **Ollama** or **Custom**. For a server on another computer, use its address, for example `http://192.168.1.50:1234/v1`.
3. Click **Refresh**, pick a model, click **Test**, then **Save**.

Local models handle chat, including questions about melded or stacked windows (Windows, and Linux X11) and dropped documents. Voice (talking and spoken replies) uses xAI, so it needs an xAI key. If the server reports the model's context length, Sidekix sizes attached context to fit it. On first launch you can choose **I'll use a local model** instead of entering a key.

New to Sidekix? [docs/SETUP.md](docs/SETUP.md) walks through first launch, companions and troubleshooting.

## 🔑 API key and billing

Sidekix runs on **your own xAI API key** from [console.x.ai](https://console.x.ai). API usage is billed by xAI **separately** from SuperGrok or X Premium; those subscriptions do not include API credits.

The key is stored **only on your computer**, in Windows Credential Manager or the Linux desktop keyring. It is never bundled into the app, never committed to this repo, and never sent anywhere except xAI.

## ⌨️ Default shortcuts

| Shortcut | Action |
| --- | --- |
| Right Shift (hold) | Talk to Grok (push-to-talk) |
| Ctrl+Shift (hold) + draw | Circle something on screen to ask about it |
| Ctrl+Alt+O | Show / hide Sidekix |
| Ctrl+Alt+S | Snip part of the screen |
| Ctrl+Alt+A | Analyze the window in front |
| Ctrl+Alt+E | Act on highlighted text |
| Ctrl+Shift+K | Command palette (Ctrl+K inside the panel) |

Every global shortcut can be changed in **Settings > Actions & Shortcuts**.

## 🔒 Privacy and security

- Sidekix talks **only to xAI** (`api.x.ai`), to the local model server you set up yourself, and to any MCP connector servers you add yourself. Snips and captures are sent for that request and are not saved to disk.
- Push-to-talk records only while Right Shift is held; the keyboard hook never records or logs other keys.
- Chat history (`%APPDATA%\com.sidekix.app\history.json`) and logs stay on your PC. **Clear history** in Settings deletes the history.
- Grok can search the web and X and open apps; it will not delete files or run commands. MCP connector calls ask first unless you change a server's approval mode.

See [SECURITY.md](SECURITY.md) for reporting issues.

## 🧹 Uninstall

1. Turn off **Start Sidekix when you sign in** in Sidekix's Settings, quit Sidekix from the tray, then go to **Settings > Apps > Installed apps > Sidekix > Uninstall**.
2. To remove your data too: delete `%APPDATA%\com.sidekix.app` and `Documents\Sidekix`, remove the `Sidekix` entries (`xai-api-key.Sidekix`, `Sidekix MCP`) from **Credential Manager > Windows Credentials**, and revoke the key at [console.x.ai](https://console.x.ai) if you won't use it again.

## 🛠️ Build from source

Needs [Node.js](https://nodejs.org) LTS, [Rust](https://rustup.rs) (stable, MSVC) and the Visual Studio 2022 C++ Build Tools (*Desktop development with C++*).

```powershell
git clone https://github.com/arty778800/sidekix.git
cd sidekix
npm install
powershell -ExecutionPolicy Bypass -File tools\markitdown\build.ps1   # MarkItDown converter (needs Python 3.10+)
npm run tauri build
```

The installer lands in `src-tauri\target\release\bundle\nsis\`.

On Linux (x86_64), install the [Tauri Linux prerequisites](https://tauri.app/start/prerequisites/) (WebKitGTK 4.1, libayatana-appindicator, librsvg, patchelf), run `tools/markitdown/build.sh` to build the MarkItDown converter, then `npm run tauri build -- --bundles appimage,deb`. The packages land in `src-tauri/target/release/bundle/appimage/` and `.../bundle/deb/`. The bare program is `src-tauri\target\release\sidekix.exe` on Windows, or `src-tauri/target/release/sidekix` on Linux. For hot-reload development, run `dev.cmd` (see [DEV.md](DEV.md)).

<details>
<summary>Project structure</summary>

```text
src/                      React + TypeScript frontend
├─ App.tsx                Chat, voice, tabs, drag-and-drop, menus
├─ OrbStage.tsx           The companion window and its animations
├─ ChatPopover.tsx        The chat panel (Liquid Glass popover)
├─ DocTray.tsx            Per-chat document tray (Context and Output stacks)
├─ characters/            Companion bank and the spirit/fur/gel/bot renderer
└─ components/            Liquid Glass UI and other UI pieces
src-tauri/                Rust backend (Tauri 2)
├─ src/lib.rs             Windows, tray, hotkeys, modes
├─ src/chat.rs            Streaming chat with xAI
├─ src/voice.rs           Speech-to-text and text-to-speech (xAI)
├─ src/rshift.rs          Hold Right Shift push-to-talk
├─ src/circle.rs          Circle to snip (Ctrl+Shift + draw)
├─ src/selection.rs       Act on highlighted text
└─ src/snip.rs            Screen snip
```

</details>

## 🙏 Credits

- [MarkItDown](https://github.com/microsoft/markitdown) by Microsoft (MIT license) converts documents to Markdown; see THIRD_PARTY_NOTICES.md
- [Tauri](https://tauri.app) (MIT / Apache-2.0): desktop shell.
- **Liquid Glass UI** (MIT, Jakub Antalik) on **UI SDK** (`@ui-sdk`, Apache-2.0): glass menus and controls.
- **designs.here** "Grain glow": the animated grain background behind the panel.
- **Tension** by Hunter Tyler (Motion Lab, [@Huntxr_Tylxr](https://x.com/Huntxr_Tylxr)): the Tension companion, ported from the Motion Lab's live mesh.
- **Visi** by Josh Kim ([github.com/joshkim456/visi](https://github.com/joshkim456/visi)): the Visi companion, drawn by the MIT-licensed `visi-react` package.
- **Avatar Lab** by Stéphane Montlouis-Calixte ([avatars.bible-strong.app](https://avatars.bible-strong.app)): the Grok Bot companion and the MIT-licensed `@bible-strong/avatar-web` renderer.
- **Kokonut UI** (Now Playing, MIT) and **SmoothUI** (Unlock Face ID, MIT): UI components.
- Art, Tama, Ditto, Droid, the companion renderer, the chat background and the tray are original work. Full notices: [THIRD_PARTY.md](THIRD_PARTY.md).

## 📄 License

Copyright © 2026 arty778800. All rights reserved. See [LICENSE](LICENSE).

*Sidekix is an independent, unofficial project and is not affiliated with, endorsed by, or sponsored by xAI. "Grok", "Grok Bot", and "xAI" are trademarks of xAI Corp.; the Grok Bot companion is included as an unofficial fan option.*
