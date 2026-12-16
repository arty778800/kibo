# Changelog

All notable changes to Sidekix. Versions follow the app version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.

## [Unreleased]

- **Version on hover.** Hovering the companion now shows its version (for example SIDEKIX v0.9.5) in small, faint text at the bottom of the status tip. It comes from package.json at build time, so it follows every version bump.
- **Window engagement: Grok can use what's in a window.** Ask Grok to play, use, try, click or fill in something in a window you have open (a piano page, a form, a canvas demo, an app) and it looks at the window with the same capture **Analyze this window** uses, finds the controls in the picture, and does the whole step in one batch: clicks, double-clicks, right-clicks, drags, typing, key presses (with an optional hold, for a held note) and scrolling. It then looks again to check, and repeats only what needs fixing. It's one generic skill for any window, not one per site. The first time in a request it asks **Allow Grok to click and type in <window>?** (Allow or Deny, no "always"); Allow covers that window until the request ends. Every click must land inside that window and on it (never on another window or on Sidekix), and a window that moved needs a new look. It never downloads, installs or saves anything: terminals, Registry Editor, installers, UAC, Settings, Save dialogs and browser download, settings and extension pages are off limits, keys that save, print, open downloads or close windows are refused, and a batch stops as soon as another window pops up. Turn it off with **Look at windows** and **Use windows** in **Settings > Permissions**. Windows only for now.
- **Tension, a seventh companion.** The live **Tension** mesh from Hunter Tyler's [Motion Lab](https://ht-kinetic-motion-lab.hltyler01.chatgpt.site/?loop=tension&fx=3&mix=68&hue=37&speed=1&x=0.429&y=0.481) becomes a companion: a raised woven wire sheet that a wandering lift pulls into a dome with rings of creased folds, drawn with the page's own cloth shader and spring solver. It rests in the shared mix (Mesh, intensity 68%, hue 37 degrees, speed 1x, lift held at 0.429, 0.481 on arrival). It rises with your voice while listening, folds faster with a violet dye while thinking, pulses with the spoken reply, pops gold when a reply lands, sags red on an error, and lifts wherever your cursor hovers or presses. Under reduced motion it draws each state still.
- **Visi, a sixth companion.** [Visi](https://github.com/joshkim456/visi) by Josh Kim (MIT, through the `visi-react` package) joins the crew: a glowing figure whose colours, spikes and posture follow its feelings. It listens with a curious look and small nods, thinks, gathers into a ball during a long tool run and opens back up when the answer starts, moves with the spoken reply (an accent on loud syllables), looks delighted with an up-nod when a reply finishes and deflated on an error, and watches your cursor. Click it to startle it, double-click to delight it. **Settings > Companion** offers its seven looks (Keeper, Visitor, Sprout, Sentinel, Lantern, Flame, Warden; Visitor by default) and buttons for its eleven feelings. The look is saved as `visiFigure`.
- **Smoother companions (techniques from Visi).** Art, Tama, Ditto and Droid now blink with lids that close quickly and open more slowly, sometimes blink when their gaze jumps, and look with their eyes first while the head follows on a damped spring. While a reply is spoken their mouth and a small bob follow the voice level, smoothed by a spring. Their designs are unchanged.
- **Reduced motion follows the system setting live.** Turning reduced motion on or off no longer needs a restart; Visi draws each state still under reduced motion and gets a moment of frames on each change.

## [0.9.5] - 2026-12-15

- **Local models.** **Settings > Account** has a **Local model** section under the xAI API key: turn on **Use a local model**, pick LM Studio (`http://localhost:1234/v1`), Ollama (`http://localhost:11434/v1`) or a custom OpenAI-compatible address (including another computer on your network, for example `http://192.168.1.50:1234/v1`), optionally add an API key, click **Refresh** to list the server's models, pick one and click **Test**. While it's on, chat, context-chain questions and document questions stream from the local model's `/chat/completions` instead of xAI. Images are sent when the model accepts them; if it doesn't, the question is retried without them with a note. If the server reports the model's context length, attached context is sized to fit it. Voice still uses xAI, so talking and spoken replies need an xAI key. On first launch, **I'll use a local model** lets you skip entering a key. Settings are saved with the rest of your settings.
- **Linux downloads.** Sidekix now builds for Linux x86_64 and ships an AppImage and a .deb. Companions, chat, voice through the talk shortcut, document drop with MarkItDown (bundled Linux converter, or a system `markitdown`) and local models work on Linux. Your xAI key is stored in the desktop keyring (Secret Service).
- **Window melding on Linux (X11).** On X11 sessions, dragging a companion next to a window melds it, and dragging windows onto the melded window stacks them, as on Windows (best effort; reading a window's text or taking pictures of it is Windows-only for now). **Settings > Companion** has a **Window melding** on/off switch, on by default where it's supported. On Wayland the switch is disabled with a "Not supported on this system" note.
- **Linux limits.** Hold Right Shift push-to-talk, circle to snip, highlighted-text actions and window screenshots are Windows-only for now.
- Docs, version strings and build files updated for 0.9.5.

## [0.9.4] - 2026-12-14

- **Documents become Markdown.** Drop a PDF, Word, Excel or PowerPoint file on a companion (or its chat, or use the new paperclip button); it's converted to Markdown with Microsoft's MarkItDown so it uses far fewer tokens. A chip shows the file and about how many tokens it adds, with an × to remove it. Attached documents go with each question until removed, within a ~24k-token budget (longer ones are cut with a note). HTML and CSV files are converted too.
- **Document windows in the context chain.** When a melded or stacked window is a PDF or Office document with little readable text, Sidekix looks for the file behind it (a browser's file:// address, or the title matched against Recent items, Desktop, Documents and Downloads) and converts the file instead. Best effort.
- MarkItDown (MIT license) ships as a small converter program next to Sidekix; its license is in THIRD_PARTY_NOTICES.md. If the converter is missing or fails, Sidekix falls back to its own reader for Word and PDF text, or shows an error chip.

## [0.9.3] - 2026-12-14

- **Drag windows onto the melded window to stack them.** With a companion melded into a window, drag any other window by its title bar onto it and let go: it joins the context chain and snaps into a cascaded stack behind the melded window, the goo rim gulps and the count badge goes up. While a window is dragged over the stack, the rim swells to show it will take it. Drag a stacked window back out of the stack to take it out of the chain. The stack follows the melded window when it moves or resizes.
- **The rim wraps the whole stack.** The goo now runs around the melded window and every window stacked behind it, not just the melded one.
- Shift-drop and **+ Add window** still add windows to the chain.

## [0.9.2] - 2026-12-14

- **Melt-in snap to window.** Drag a companion next to an app window and drop it: it squishes, then melts into the window, flowing into a goo rim along the border in the companion's colours with a small blob head and peeking ^^ eyes on the edge. The rim follows the window as it moves or resizes. Pull the blob out to un-meld and let go.
- **Rolling context chain.** While melted in, hold **Shift** while dropping onto another window, or choose **+ Add window**, to stack more windows whose content all goes into context. A badge shows the count, and the chat lists the windows with remove, Refresh and Unstick. The chain is capped at about 24k tokens, and the oldest content is trimmed and dropped first.
- **120k chat limit.** A question asked while stuck to windows carries their content, which could exceed the old 8,000-character message limit ("A message is too long"). The limit is now 120,000 characters.
- **Chromium text fix.** Chromium-based browsers only build their accessibility tree on the first query, so the first latch could get no text. Sidekix now reads again after a moment before falling back to a picture. The chain badge is easier to see and browser window titles drop the trailing browser name.
- **Source archives fixed.** The v0.9.1 tag pointed at a commit from before the melt-in change, so its source archives didn't contain the melt-in snap build. v0.9.2 is tagged at the commit with the full melt-in snap and context chain build.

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
