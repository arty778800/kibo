# Third-party notices

## MarkItDown (`tools/markitdown/`, shipped as `markitdown.exe` on Windows and `markitdown` on Linux)

Microsoft's MarkItDown (MIT license) converts dropped documents to Markdown. Its license text and the libraries packed into the converter are in THIRD_PARTY_NOTICES.md, which ships with the app.

## Magic UI (`src/components/magicui/`, `src/components/orb/SpectrumBorder.tsx`)

`blur-fade.tsx` and `animated-shiny-text.tsx` are copied unchanged from Magic UI (https://magicui.design, MIT licence); the `shiny-text` keyframes are in `styles.css`. `SpectrumBorder.tsx` is Sidekix's own code that uses the ring-masking technique of Magic UI's Shine Border and Border Beam (MIT).

## designs.here "Tooltip and popover" (`src/OrbTip.tsx`, `.dh-tip` in `src/styles.css`)

The tooltip from the free designs.here design, adapted (opens below the control, dark glass colours, spring wrapper). Used under designs.here's licence (https://designs.here/licence/): use in the owner's own projects, including products that are sold; not for resale as a design kit. The sliding tab pill was built with `motion` after designs.here's Tabs design; the pointer spotlight is Sidekix's own code.

The "Grain glow" chat background (`src/components/GrainGlow.tsx`, the fallback when the ambient background is off) is designs.here's free "Grain glow" design, used under the same designs.here licence.

## Document tray card stack (`src/FanStack.tsx`, `src/fanSpring.ts`, `.dt-*` in `src/styles.css`), Sidekix's own

Since v0.8.35 the fanned card stack of the document tray is Sidekix's own code, written from scratch. `fanSpring.ts` is a closed-form damped-spring solver (under-damped, critically damped and over-damped cases, set by response and bounce) with a requestAnimationFrame driver that stops when every spring rests. `FanStack.tsx` lays out the resting handle, the spread fan of the three newest cards, the hovered or focused card coming to the front, hover, keyboard-focus and pinned opening, and keeps the fan inside the tray. The `.dt-*` styling is Sidekix's dark-glass and spectrum styling. No third-party code.

## Companion fur renderer (`src/characters/fur/`) and Tama, Sidekix's own

The fluffy companions are drawn by Sidekix's own WebGL2 renderer, written for Sidekix in v0.8.32 and reworked in v0.8.33: shell-texture fur (56 stacked shells in one instanced call) with organic strands placed by a rotated, warped 3D jittered-cell (Worley-style) lookup and clumped into tufts, signed-distance bodies meshed with surface nets, the face drawn as small procedural quads, feelings and gestures, the thinking fur ball, and mood colour. Shell texturing, signed-distance primitives, surface nets and cellular noise are standard published techniques; no third-party code is used.

**Character design.** Tama (added in v0.8.31) is original art owned by arty778800; its source is in [`tools/companions/tama/`](tools/companions/tama/).

**Ditto and Droid (v0.8.35), Sidekix's own.** Both are original companions designed for Sidekix and owned by arty778800: their shapes (`src/characters/fur/ditto.ts`, `droid.ts`), palettes, manifests (`src/assets/characters/ditto/`, `droid/`) and their dedicated WebGL shaders, the translucent gel path and the satin-ceramic bot path with the obsidian visor and LED face (`SKIN_VS`/`SKIN_FS` in `src/characters/fur/shaders.ts`), were written for Sidekix. No third-party code or art.

**Art (v0.9.0), the flagship, Sidekix's own.** Art is an original companion owned by arty778800: its shape (`src/characters/fur/art.ts`), palette, manifest (`src/assets/characters/art/`) and its dedicated single-pass "spirit" shader (satin twilight-indigo shell, aurora-to-sunrise wings, recessed champagne-gold star core with a starlight crystal, halo ring and orbiting spark: style 3 of `SKIN_FS`, `RING_VS`/`RING_FS` and `SPARK_VS`/`SPARK_FS` in `src/characters/fur/shaders.ts`) were written for Sidekix. No third-party code or art.

## Ambient chat background (`src/components/AmbientBackground.tsx`, `.orb-ambient` in `src/styles.css`), Sidekix's own

The dark-glass background behind the chat panel (v0.8.33) is plain CSS written for Sidekix: blurred radial-gradient light orbs drifting under a dark glass layer with a moving refraction sheen. No third-party code or assets.

## Avatar Lab (`@bible-strong/avatar-web`, `@bible-strong/avatar-core`) and its characters

Sidekix draws its procedural companions (Strobi, Freddy, Citrus, Nova, Grok Bot, Sunee, Cloudee,
Cubee, Onee) with the MIT-licensed renderer packages from
[Avatar Lab](https://avatars.bible-strong.app), source at
<https://github.com/smontlouis/bible-strong-avatar-lab>. The `*.avatar.json` character files in
`src/assets/characters/` were exported from the Avatar Lab Studio; the project states that what is
created with the Studio, including an exported `.avatar.json`, carries no license obligation.
The Studio itself (not included here) is AGPL-3.0.

```text
MIT License

Copyright (c) 2026 Stéphane Montlouis-Calixte and contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Tension (Motion Lab by Hunter Tyler), the Tension companion

The Tension companion (`src/characters/TensionFigure.tsx`, `src/characters/tension/fabric.ts`,
`src/assets/characters/tension/`) is ported from the live "Tension" mesh in Hunter Tyler's Motion Lab
(ht-kinetic-motion-lab, [@Huntxr_Tylxr](https://x.com/Huntxr_Tylxr)): its elastic lattice solver and cloth
shader, adapted for companion size. No image or video files are included.

## Visi (`visi-react`), the Visi companion

The Visi companion (`src/characters/VisiFigure.tsx`, `src/assets/characters/visi/`) is drawn by
[Visi](https://github.com/joshkim456/visi) by Josh Kim ([@joshkim456](https://x.com/joshkim456)), used
through the `visi-react` npm package under the MIT license. Its figures are drawn by the library's own
shader; no separate art files are included. Thank you, Josh.

The v0.9.6 changes to Sidekix's fur renderer (`src/characters/fur/renderer.ts`: lids that close faster
than they open, eyes that lead while the head follows on a damped spring, and a spring-smoothed voice
level) follow techniques from Visi; the code is Sidekix's own.

```text
MIT License

Copyright (c) 2026 joshkim456

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Rust crates added in v0.8.26 (MCP connectors)

Compiled into `sidekix.exe` from crates.io under their licences:

- `rmcp` (Model Context Protocol Rust SDK): Apache-2.0
- `process-wrap`: Apache-2.0 OR MIT
- `keyring`: MIT OR Apache-2.0
- `rustls`: Apache-2.0 OR ISC OR MIT
- `http`: MIT OR Apache-2.0

Their transitive dependencies include `reqwest` 0.13 and `sse-stream`. Licence texts are in each crate's source on crates.io. Sidekix doesn't modify any of them.

## Liquid Glass (`src/components/liquid-glass/`)

The glass menus and controls come from the Liquid Glass component set. `glass-wave-model.ts` and `glass-wave-renderer.ts` carry "MIT License. Copyright (c) 2026 Jakub Antalik". `GlassButton` and `GlassTabs` take their behaviour from UI SDK (`@ui-sdk/core`, `@ui-sdk/react`, Apache-2.0, installed from npm).

## Sidekix's own orb, switch, loader and message bar (`src/components/orb/`), v0.8.34

Written for Sidekix in v0.8.34; no third-party code:

- `OrbSphere.tsx`: the built-in orb. A WebGL2 fragment shader drawing a glass sphere with flowing light ribbons (value noise and fbm, fresnel rim, highlight, halo, listening ring, click ripple).
- `OrbSwitch.tsx`: the on/off switch used across Settings (button with `role="switch"`, CSS transitions).
- `OrbitDots.tsx`: the small "working" dots on a running task step (CSS animation).
- `VoiceBar.tsx`: the message bar's glass surface with a canvas voice wave, the shimmer status text and the mic/mute cluster.

## Push-to-talk (`src-tauri/src/rshift.rs`), Sidekix's own

Hold Right Shift to talk uses a Windows low-level keyboard hook (`WH_KEYBOARD_LL`, user32). It only reads key events and never injects keystrokes. No third-party code or model.

## Kokonut UI and SmoothUI

- `src/components/kokonutui/now-playing.tsx`: Kokonut UI "Now Playing", MIT.
- `src/components/smoothui/unlock-face-id.tsx`: SmoothUI "Unlock Face ID" (https://smoothui.dev), MIT.

## Playwright MCP (`@playwright/mcp`)

Microsoft's Playwright MCP server (https://github.com/microsoft/playwright-mcp), Apache-2.0. Sidekix does not bundle it: the Playwright browser connector (v0.8.29) runs it on demand with `npx -y @playwright/mcp@0.0.86`, which downloads the package from npm to the user's own npm cache the first time. Sidekix only speaks MCP to it. It needs Node.js and Microsoft Edge on the PC.

## Release status

Sidekix's source is private and proprietary. Every item above is either Sidekix's own or used under a licence that allows a public, commercial binary release (MIT, Apache-2.0, ISC, or designs.here's licence, which allows sold products but not resale as a design kit). No item needs its terms confirmed: nothing unlicensed or unverified is left.
