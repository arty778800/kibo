// Visi, a companion drawn by Josh Kim's MIT-licensed visi-react (github.com/joshkim456/visi): a glowing
// head-and-shoulders figure with two bright eyes, drawn by one WebGL shader. Sidekix's states set its
// activity and feeling; visi itself does the easing, blinking, gaze, gestures and the voice movement.
//
// Sidekix state  ->  visi
//   startup         idle, a short "warm" feeling
//   idle            idle, resting mood "calm"; now and then a brief curious or warm look
//   listening       listen, "curious"; a soft nod, tilt or glance every few seconds
//   thinking        think; after BALL_AFTER_MS (and while a tool runs) work, which gathers it into its ball;
//                   when the answer text starts to arrive it opens back up and keeps thinking
//   talking         speak, "warm", voice() fed from the spoken reply's loudness, and an accent on each
//                   loud syllable that follows a quiet moment (visi picks the gesture)
//   reply done      "delighted" for about two seconds with an up-nod
//   error           "deflated"
// A click on the figure startles it for a moment; a double-click delights it.
//
// CPU: visi draws on requestAnimationFrame, which Sidekix's frame ceiling (frameCap.ts) paces and holds
// while the window is hidden, away or locked, so the last frame stays on screen. Its own step is capped
// at 0.1 s, so it never jumps when frames come back. Under reduced motion it draws each state still
// (no blinking, following or easing); the orb stage lets a moment of frames through on each change.

import { useEffect, useRef, useState } from "react";
import { Visi, createVisi, FEELING_NAMES, FIGURE_NAMES, type FeelingName, type FigureName, type VisiStore } from "visi-react";
import { liveLevel } from "../voice";
import { isWriting, onWritingChange } from "./FluffyFigure";
import type { Character, StateName } from "./registry";

/** Must match layout.rs / companion.ts: the window width and where the feet rest in it. */
const WINDOW = 192;
const FOOT = 158;

export const VISI_FIGURES = FIGURE_NAMES;
export const VISI_FEELINGS = FEELING_NAMES;
export type VisiFigureName = FigureName;
export const DEFAULT_VISI_FIGURE: FigureName = "visitor";

/** Thinking this long (and no answer text yet) gathers Visi into its ball. visi waits another 0.6 s itself. */
const BALL_AFTER_MS = 900;
/** How often the spoken reply's loudness is read while talking. */
const VOICE_EVERY_MS = 33;
/** Loudness that counts as a syllable, the quiet before it, and the shortest gap between two accents. */
const ACCENT_LOUD = 0.32;
const ACCENT_QUIET = 0.12;
const ACCENT_GAP_MS = 650;
/** Listening: a small gesture this often (random in the range). */
const LISTEN_GESTURE_MS: [number, number] = [2600, 5200];
/** Idle: a brief look of interest this often (random in the range). */
const IDLE_LIFE_MS: [number, number] = [14000, 26000];

const between = ([a, b]: [number, number]) => a + Math.random() * (b - a);

export function isVisiFigure(value: unknown): value is FigureName {
  return typeof value === "string" && (FIGURE_NAMES as readonly string[]).includes(value);
}

// ---- the look chosen in Settings, shared with the companion on screen ----
let chosenFigure: FigureName = DEFAULT_VISI_FIGURE;
const figureListeners = new Set<(figure: FigureName) => void>();
/** Settings > Companion > Look, and the saved setting at launch. Unknown names fall back to the default. */
export function setVisiFigure(name: string | undefined) {
  const next = isVisiFigure(name) ? name : DEFAULT_VISI_FIGURE;
  if (next === chosenFigure) return;
  chosenFigure = next;
  for (const listener of figureListeners) listener(next);
}

let active: VisiStore | null = null;
/** Play one of visi's eleven feelings on the companion on screen (Settings). False if Visi isn't shown. */
export function visiPlay(feeling: FeelingName): boolean {
  if (!active) return false;
  active.feel(feeling, { hold: 2.6, over: 0.45 });
  return true;
}

export function VisiFigure({
  character,
  state,
  running,
  still,
  error,
}: {
  character: Character;
  state: StateName;
  running: boolean;
  /** Reduced motion: each state drawn still. */
  still: boolean;
  error: boolean;
}) {
  const [figure, setFigure] = useState<FigureName>(() => chosenFigure);
  const [visi] = useState(() =>
    createVisi({ figure: chosenFigure, restingMood: "calm", followPointer: true }),
  );
  const canvasBox = useRef<HTMLDivElement>(null);
  const live = useRef({ state, error, running });
  live.current = { state, error, running };
  const before = useRef<StateName>(state);
  const size = character.visiSize ?? 176;
  // Where the body's soft lower edge sits in the square, 0..1 from the top (measured on the figures).
  const foot = character.footY ?? 0.9;

  // The look from Settings.
  useEffect(() => {
    figureListeners.add(setFigure);
    return () => {
      figureListeners.delete(setFigure);
    };
  }, []);
  useEffect(() => {
    try {
      visi.character({ figure });
    } catch {
      // A figure name visi doesn't know: keep the current one.
    }
  }, [visi, figure]);

  useEffect(() => {
    active = visi;
    return () => {
      if (active === visi) active = null;
    };
  }, [visi]);

  // Follow Sidekix's state.
  useEffect(() => {
    const prev = before.current;
    before.current = state;
    const timers: number[] = [];
    const later = (fn: () => void, ms: number) => timers.push(window.setTimeout(fn, ms));
    const every = (fn: () => void, range: [number, number]) => {
      const next = () =>
        later(() => {
          fn();
          next();
        }, between(range));
      next();
    };
    let voiceTimer = 0;
    const cleanups: (() => void)[] = [];

    if (error) {
      visi.idle();
      visi.feel("deflated", { hold: 3.5, over: 0.5 });
    } else if (state === "listening") {
      visi.listen();
      visi.feel("curious", { over: 0.35 });
      every(() => {
        const pick = Math.random();
        visi.accent(pick < 0.55 ? "soft-nod" : pick < 0.8 ? "tilt" : "glance");
      }, LISTEN_GESTURE_MS);
    } else if (state === "thinking") {
      visi.think();
      visi.feel(null);
      let ballTimer = 0;
      const sync = () => {
        window.clearTimeout(ballTimer);
        if (isWriting()) {
          // The answer has started: open up and keep thinking while it streams.
          visi.think();
          return;
        }
        ballTimer = window.setTimeout(() => visi.work(), BALL_AFTER_MS);
      };
      sync();
      const stop = onWritingChange(sync);
      cleanups.push(() => {
        stop();
        window.clearTimeout(ballTimer);
      });
    } else if (state === "talking") {
      visi.speak();
      visi.feel("warm", { over: 0.5 });
      let quietSince = performance.now();
      let lastAccent = 0;
      voiceTimer = window.setInterval(() => {
        if (!live.current.running) return;
        const level = Math.min(1, liveLevel() * 1.6);
        visi.voice(level);
        const now = performance.now();
        if (level < ACCENT_QUIET) quietSince = now;
        else if (level > ACCENT_LOUD && now - quietSince < 220 && now - lastAccent > ACCENT_GAP_MS) {
          lastAccent = now;
          visi.accent();
        }
      }, VOICE_EVERY_MS);
    } else if (state === "startup") {
      visi.idle();
      visi.feel("warm", { hold: 2, over: 0.4 });
    } else if (prev === "thinking" || prev === "talking" || prev === "listening") {
      // Reply finished: a small celebration. Accents only play while listening or speaking, so it
      // speaks silently for a moment (voice 0 keeps it still) to give the up-nod.
      visi.speak();
      visi.voice(0);
      visi.feel("delighted", { hold: 2.2, over: 0.4 });
      later(() => visi.accent("up-nod"), 60);
      later(() => visi.idle(), 1400);
      every(idleLife, IDLE_LIFE_MS);
    } else {
      visi.idle();
      every(idleLife, IDLE_LIFE_MS);
    }

    function idleLife() {
      const s = live.current;
      if (!s.running || s.error || s.state !== "idle") return;
      if (visi.state.feeling) return;
      visi.feel(Math.random() < 0.6 ? "curious" : "warm", { hold: 2.2, over: 0.8 });
    }

    return () => {
      for (const t of timers) window.clearTimeout(t);
      window.clearInterval(voiceTimer);
      for (const clean of cleanups) clean();
    };
  }, [visi, state, error]);

  // A click on the figure startles it a little; a double-click delights it.
  useEffect(() => {
    const inside = (event: MouseEvent) => {
      const box = canvasBox.current?.getBoundingClientRect();
      if (!box) return false;
      // The figure fills the middle of its square.
      const x = (event.clientX - box.left) / box.width;
      const y = (event.clientY - box.top) / box.height;
      return x > 0.22 && x < 0.78 && y > 0.12 && y < foot;
    };
    // A click (not the start of a drag) startles it for a moment.
    let pressed: { x: number; y: number; t: number } | null = null;
    const down = (event: PointerEvent) => {
      pressed = event.button === 0 && inside(event) ? { x: event.clientX, y: event.clientY, t: performance.now() } : null;
    };
    const up = (event: PointerEvent) => {
      const p = pressed;
      pressed = null;
      if (!p || !live.current.running || live.current.error || live.current.state !== "idle") return;
      if (Math.abs(event.clientX - p.x) + Math.abs(event.clientY - p.y) > 6 || performance.now() - p.t > 400) return;
      visi.feel("startled", { hold: 0.7, over: 0.2 });
    };
    const double = (event: MouseEvent) => {
      if (!live.current.running || !inside(event) || live.current.error) return;
      visi.feel("delighted", { hold: 2, over: 0.3 });
    };
    window.addEventListener("pointerdown", down, { passive: true, capture: true });
    window.addEventListener("pointerup", up, { passive: true, capture: true });
    window.addEventListener("dblclick", double, { passive: true, capture: true });
    return () => {
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("pointerup", up, true);
      window.removeEventListener("dblclick", double, true);
    };
  }, [visi, foot]);

  return (
    <div
      ref={canvasBox}
      className="char-visi"
      aria-hidden="true"
      data-running={running ? "1" : "0"}
      style={{ position: "absolute", width: size, height: size, left: (WINDOW - size) / 2, top: FOOT - foot * size, pointerEvents: "none" }}
    >
      <Visi visi={visi} still={still} label={character.name} />
    </div>
  );
}
