# Set up Sidekix

Sidekix is a live 3D companion that stays on top of the desktop, connected to the Grok API. Hold the Right Shift key and talk. Grok answers out loud and writes the reply in the chat.

Sidekix needs your own xAI API key from [console.x.ai](https://console.x.ai). API usage is billed separately by xAI; a SuperGrok subscription does not include API credits.

## Install

1. **Download** `Sidekix_0.9.4_x64-setup.exe` from the [latest release](https://github.com/arty778800/sidekix/releases/latest).
2. **Double-click it.** It installs just for you, with no admin prompt. If SmartScreen says it protected your PC, click **More info → Run anyway** (the installer isn't code-signed yet).
3. **Paste your xAI API key** from [console.x.ai](https://console.x.ai) when Sidekix opens, then **hold Right Shift to talk!**

The companion appears at the bottom of the screen, on the taskbar. If the PC is missing the Microsoft Edge WebView2 Runtime, the installer downloads it for you.

## First launch

Sidekix asks a few questions once:

1. Paste an xAI API key. A SuperGrok subscription does not include API credits. Create a key at [console.x.ai](https://console.x.ai), on the API Keys page, then click **Check key**.
2. Type your name. The "about me" box is optional; leave it blank if you want.
3. Leave the talk key on **Hold Right Shift**.
4. Say something and check that the microphone bar moves. Leave **Speak Grok's replies aloud** on. Leave **Start Sidekix when Windows starts** on if the companion should be there after sign-in.

Click **Finish**.

## Talk

Hold the Right Shift key. After a brief moment the companion shows that it is listening and the chat opens. Let go, and Grok answers.

A quick tap of Right Shift still types a capital letter; that does not start a recording. Ctrl+Shift+V is the older talk shortcut and works the same way.

To use a macro key on the keyboard, set that button to hold Right Shift (the keyboard software may list it as "Right Shift").

Push-to-Talk (Hold Right Shift) can be switched off in Settings > Voice. Left Shift never starts it. There is no wake word: nothing listens until you hold the key.

## Companions

Open the chat, click **Settings** and choose **Companion** to pick one of five live 3D companions: **Art** (the flagship and default: a winged celestial spirit with a glowing gold starlight core and a floating halo), **Grok Bot**, **Tama** (plush fur), **Ditto** (translucent gel) or **Droid** (a desk bot with a glowing LED face). A companion you picked in an earlier version stays your choice. You can drag a companion around the screen and toss it; it curls into a ball, rolls and bounces.

## Ask about what's on screen

- **Circle to snip:** hold **Ctrl+Shift** and draw a circle around anything on screen with the left mouse button.
- **Snip part of the screen** (Ctrl+Alt+S) or **Analyze window** (Ctrl+Alt+A).
- **Highlighted text:** select text in any app, then press Ctrl+Alt+E (or use the small menu that appears) to explain, summarize, translate or rewrite it.

Each chat keeps its own **Context** (files, snips and captures it was given) and **Output** (documents Grok made) in the document tray above the message bar. Hover a stack to fan out its cards.

## What you can ask

- Ordinary questions.
- "Research …", "look into …" or "deep dive …" for a short written brief with links. Sidekix picks the research path automatically.
- "Open QuickBooks", "open Outlook" or "open Excel".
- "Open https://…" for a web page.

Grok can search the web and X. It will not delete files or run commands.

## Default shortcuts

| Shortcut | Action |
| --- | --- |
| Right Shift (hold) | Talk to Grok |
| Ctrl+Shift (hold) + draw | Circle something on screen to ask about it |
| Ctrl+Alt+O | Show / hide Sidekix |
| Ctrl+Alt+S | Snip part of the screen |
| Ctrl+Alt+A | Analyze window |
| Ctrl+Alt+E | Act on highlighted text |
| Ctrl+Shift+K | Command palette |

All shortcuts can be changed in **Settings > Shortcuts**.

## If something is wrong

| What you see | What to do |
| --- | --- |
| Windows blocked the installer | Click **More info**, then **Run anyway**. |
| Check key fails | The key is missing, expired or has no API credits. Make a new key at [console.x.ai](https://console.x.ai). |
| The microphone bar does not move | Open Start, search for "Microphone privacy", and allow desktop apps to use the microphone. Then try the test again. |
| Right Shift types a capital and does not talk | Hold it a little longer, by itself. Do not press another key while holding it. |
| The companion is gone | Press Ctrl+Alt+O, or click the Sidekix icon by the clock and choose **Show / Hide**. |
| Sidekix should not open at sign-in | Open the chat, click **Settings**, and clear **Start Sidekix when Windows starts**. |
