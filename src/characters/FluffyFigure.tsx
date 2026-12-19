// A fluffy companion drawn by Sidekix's own WebGL2 shell-texture fur renderer (src/characters/fur, v0.8.32),
// at full quality (56 shells) into a square canvas whose body bottom rests on the foot line.
//
// What the renderer offers:
//   moods     happy, sad, angry, surprised, sleepy, curious, excited, confused, shy, love
//             (3 to 5 s each: face, ears, arms, fur, particles, and a fur-tip colour shift per feeling),
//             a crossfade between moods, and a fur-ball morph (`ball(on)`) with a slow colour swirl
//   gestures  wave, hop, spin, poke                     (one-shots)
//   glow      a soft pulsing rim light: cool while listening, warm while talking (`glow(kind)`)
//   always on blinking, breathing, looking around, following the pointer, parting the fur under it
// Sidekix's states are built from those:
//   startup     the drop-in the character does on creation, then a wave
//   idle        breathing, blinking and looking around; now and then a hop, wave, spin, poke, happy or sleepy
//   listening   "surprised" held at its plateau (eyes wide, ears up, fur fluffed, mouth a small o) + cool rim glow
//   thinking    gaze up and to the side; after 500 ms (and while a tool runs) it curls into a fur ball that
//               rolls, pulses and swirls with colour, and pops back with a hop when the answer starts to arrive
//   talking     "happy" looped inside its talking part (smile that wobbles, arms flapping, little bounces) + warm glow
//   reply done  happy + hop
//   error       sad (tear)
// Hover wakes the character, waves once in a while and makes it look at the cursor and lets the
// cursor part the fur; a click pokes it, a double-click hops.
//
// CPU: the frame loop is frozen whenever nothing is moving (the last frame stays on the canvas) and
// woken briefly now and then.

import { useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { createFluffy } from "./fur/renderer";
import type { FluffyController } from "./fur/types";
import type { Character, StateName } from "./registry";
import { liveLevel } from "../voice";

/** Must match layout.rs / companion.ts: the window width and where the feet rest in it. */
const WINDOW = 192;
const FOOT = 158;

export const FLUFFY_EMOTIONS = ["happy", "sad", "angry", "surprised", "sleepy", "curious", "excited", "confused", "shy", "love"] as const;
export const FLUFFY_GESTURES = ["wave", "hop", "spin", "poke"] as const;
export type FluffyPlay = (typeof FLUFFY_EMOTIONS)[number] | (typeof FLUFFY_GESTURES)[number];

/** Seconds a gesture or mood keeps the frame loop awake (its own length plus a little). */
const AWAKE_S: Record<FluffyPlay, number> = {
  happy: 4.4,
  sad: 5.2,
  angry: 4.4,
  surprised: 4,
  sleepy: 6.2,
  curious: 4.6,
  excited: 4.4,
  confused: 4.8,
  shy: 5.2,
  love: 5.4,
  wave: 2.4,
  hop: 2.2,
  spin: 3.4,
  poke: 2.4,
};

/** Idle: freeze this long after the last motion, and give the character a moment of life this often. */
const SETTLE_MS = 3200;
const LIFE_EVERY_MS = 9000;
const LIFE_FOR_MS = 2200;
/** Idle variety gestures come every 25 to 60 seconds. */
const VARIETY_MIN_MS = 25_000;
const VARIETY_MAX_MS = 60_000;
const VARIETY_POOL: FluffyPlay[] = ["wave", "wave", "wave", "hop", "hop", "hop", "happy", "happy", "poke", "poke", "spin", "sleepy"];
/** Hover waves at most this often. */
const HOVER_WAVE_MS = 14_000;

/** Parts of a mood that loop while Sidekix is listening or talking: [from, to] seconds into the mood. */
const HOLD: Record<string, [number, number]> = { surprised: [0.9, 1.5], happy: [0.6, 2.4] };

/** Thinking this long before the fur-ball morph starts, so quick replies don't flicker. */
const BALL_AFTER_MS = 500;
/** The preview holds the ball this long. */
const BALL_PREVIEW_MS = 3200;
/** Small pause between the ball opening and the hop. */
const BALL_HOP_MS = 220;

let active: ((kind: FluffyPlay) => void) | null = null;
let activeBall: ((on: boolean) => void) | null = null;
const writingListeners = new Set<() => void>();
let writing = false;

/** Sidekix's answer text has started (true) or a tool step began / the turn ended (false). */
export function fluffyWriting(on: boolean) {
  if (writing === on) return;
  writing = on;
  for (const listener of [...writingListeners]) listener();
}

/** True while Sidekix's answer text is arriving (shared by every companion renderer). */
export function isWriting() {
  return writing;
}

/** Calls `listener` when the answer text starts or stops arriving. Returns the call that stops it. */
export function onWritingChange(listener: () => void) {
  writingListeners.add(listener);
  return () => {
    writingListeners.delete(listener);
  };
}

/** Talking: how often the spoken reply's loudness is passed to the fur renderer (v0.9.6, after visi). */
const VOICE_EVERY_MS = 33;

/** Every feeling plus the fur ball, in the order the Settings preview cycles through. */
export const FLUFFY_PREVIEW = [...FLUFFY_EMOTIONS, "ball"] as const;
export type FluffyPreview = (typeof FLUFFY_PREVIEW)[number];
/** How long the Settings preview shows each one. */
export const FLUFFY_PREVIEW_MS: Record<FluffyPreview, number> = {
  happy: 3800,
  sad: 4800,
  angry: 3800,
  surprised: 3400,
  sleepy: 5600,
  curious: 4000,
  excited: 3800,
  confused: 4200,
  shy: 4600,
  love: 4800,
  ball: BALL_PREVIEW_MS + 1200,
};

/** Settings preview: play one feeling, or curl into the ball for a few seconds. */
export function fluffyPreview(kind: FluffyPreview): boolean {
  if (kind === "ball") {
    if (!activeBall) return false;
    activeBall(true);
    return true;
  }
  return fluffyPlay(kind);
}

/** Play a mood or gesture on the companion on screen (Settings > Companion). No-op if it isn't a Fluffy Friend. */
export function fluffyPlay(kind: FluffyPlay): boolean {
  if (!active) return false;
  active(kind);
  return true;
}

function resting(state: StateName) {
  return state === "idle" || state === "startup" || state === "walking" || state === "sitting";
}

export function FluffyFigure({
  character,
  state,
  running,
  error,
}: {
  character: Character;
  state: StateName;
  running: boolean;
  error: boolean;
}) {
  const host = useRef<HTMLDivElement>(null);
  const api = useRef<{ apply: (s: StateName, failed: boolean) => void; run: (on: boolean) => void } | null>(null);
  const size = character.fluffySize ?? 176;
  const foot = character.footY ?? 0.9;
  const first = useRef({ state, error, running });
  first.current = { state, error, running };

  // Mount once per character.
  useEffect(() => {
    const el = host.current;
    const id = character.fluffy;
    if (!el || !id) return;
    // Full quality: the canvas is drawn at the screen's pixel ratio, and at least 2x, never downscaled.
    const dpr = Math.min(3, Math.max(1, window.devicePixelRatio || 1));
    let f: FluffyController;
    try {
      f = createFluffy(
        el,
        { character: id, theme: "transparent", canTurn: false, canPoke: false, canHop: false, canPet: true, follow: true, vignette: 0 },
        { maxDpr: dpr, prebuild: false, onMood: (mood) => (el.dataset.mood = mood ?? "") },
      );
    } catch (err) {
      void invoke("orb_log", { text: `fluffy: could not start (${err instanceof Error ? err.message : String(err)})` }).catch(() => undefined);
      return;
    }
    if (!f.ok) {
      void invoke("orb_log", { text: "fluffy: WebGL2 is not available" }).catch(() => undefined);
      return;
    }

    const box: HTMLDivElement = el;
    const fluffy = f as FluffyController & { ball?: (on: boolean) => void };
    let disposed = false;
    let ready = false;
    let running = first.current.running;
    let current: StateName = first.current.state;
    let failed = first.current.error;
    let frozen = false;
    let settleTimer = 0;
    let lifeTimer = 0;
    let varietyTimer = 0;
    let holdTimer = 0;
    let gazeTimer = 0;
    let ballTimer = 0;
    let ballPreview = 0;
    let balled = false;
    const timeouts: number[] = [];
    let lastHoverWave = 0;

    const freeze = (on: boolean) => {
      if (frozen === on) return;
      frozen = on;
      f.debug.freeze(on);
    };
    /** Keep the frame loop running for `ms` (forever when 0). */
    const wake = (ms: number) => {
      window.clearTimeout(settleTimer);
      settleTimer = 0;
      if (!running || !ready) return;
      freeze(false);
      // The ball rolls and pulses the whole time it is shown.
      // Idle companions stay gently alive (breathing, blinks, glances) instead of freezing on a
      // still frame between occasional wake-ups. The loop is still stopped while paused
      // (hidden, fullscreen app, reduced motion), and the frame ceiling caps idle frames.
      void ms;
    };
    const later = (fn: () => void, ms: number) => {
      const t = window.setTimeout(fn, ms);
      timeouts.push(t);
    };

    let voiceTimer = 0;
    /** Talking: the mouth and a small bob follow the spoken reply's loudness. */
    const startVoice = () => {
      window.clearInterval(voiceTimer);
      voiceTimer = window.setInterval(() => f.voice?.(Math.min(1, liveLevel() * 1.6)), VOICE_EVERY_MS);
    };
    const stopVoice = () => {
      window.clearInterval(voiceTimer);
      voiceTimer = 0;
      f.voice?.(null);
    };
    const stopHold = () => {
      window.clearInterval(holdTimer);
      holdTimer = 0;
    };
    const clearMood = () => {
      stopHold();
      f.debug.state.mood = null;
    };
    /** Loop part of a mood, so it can last as long as Sidekix is listening or talking. */
    const hold = (mood: string) => {
      stopHold();
      const part = HOLD[mood];
      if (!part) return;
      holdTimer = window.setInterval(() => {
        const m = f.debug.state.mood;
        if (m && m.name === mood && m.t > part[1]) m.t = part[0];
      }, 40);
    };
    const stopGaze = () => {
      window.clearInterval(gazeTimer);
      gazeTimer = 0;
      f.debug.finger(0, 0, false);
    };
    /** Thinking: look up and to the side. The follow-the-pointer hook is aimed past the body. */
    const startGaze = () => {
      stopGaze();
      const aim = () => f.debug.finger(0.85, 0.8, true);
      aim();
      gazeTimer = window.setInterval(aim, 1200);
    };

    // ---- fur ball (v0.8.28) ----
    const ballIn = () => {
      if (!ready || !running || balled || !fluffy.ball) return;
      balled = true;
      stopHold();
      stopGaze();
      clearMood();
      box.dataset.ball = "1";
      fluffy.ball(true);
      wake(0);
    };
    const ballOut = (hop: boolean) => {
      window.clearTimeout(ballTimer);
      ballTimer = 0;
      window.clearTimeout(ballPreview);
      ballPreview = 0;
      if (!balled) return;
      balled = false;
      box.dataset.ball = "";
      fluffy.ball?.(false);
      if (hop) later(() => f.hop(), BALL_HOP_MS);
      if (current === "thinking" && !failed) startGaze();
      wake(current === "idle" || resting(current) ? 2600 : 0);
    };
    /** Ball while Sidekix thinks or runs a tool, once that has lasted BALL_AFTER_MS. */
    const syncBall = () => {
      if (ballPreview) return;
      const want = running && current === "thinking" && !failed && !writing;
      if (want) {
        if (!balled && !ballTimer) {
          ballTimer = window.setTimeout(() => {
            ballTimer = 0;
            if (running && current === "thinking" && !failed && !writing) ballIn();
          }, BALL_AFTER_MS);
        }
      } else {
        window.clearTimeout(ballTimer);
        ballTimer = 0;
        if (balled) ballOut(true);
      }
    };
    const previewBall = (on: boolean) => {
      if (!on || !ready || !running) return;
      window.clearTimeout(ballPreview);
      ballIn();
      ballPreview = window.setTimeout(() => {
        ballPreview = 0;
        if (current === "thinking" && !writing && !failed) return;
        ballOut(true);
      }, BALL_PREVIEW_MS);
    };

    const play = (kind: FluffyPlay) => {
      if (!ready || !running) return;
      if (balled) ballOut(false);
      stopHold();
      stopGaze();
      if ((FLUFFY_EMOTIONS as readonly string[]).includes(kind)) {
        clearMood();
        f.express(kind);
      } else if (kind === "wave") f.wave();
      else if (kind === "hop") f.hop();
      else if (kind === "spin") f.spin();
      else f.poke();
      wake(AWAKE_S[kind] * 1000);
      if (!resting(current)) later(() => apply(current, failed), AWAKE_S[kind] * 1000 - 400);
    };

    const scheduleLife = () => {
      window.clearInterval(lifeTimer);
      window.clearTimeout(varietyTimer);
      lifeTimer = 0;
      varietyTimer = 0;
      if (!running || !resting(current) || failed) return;
      lifeTimer = window.setInterval(() => wake(LIFE_FOR_MS), LIFE_EVERY_MS);
      const next = () => {
        varietyTimer = window.setTimeout(
          () => {
            if (resting(current) && !failed) play(VARIETY_POOL[Math.floor(Math.random() * VARIETY_POOL.length)]);
            next();
          },
          VARIETY_MIN_MS + Math.random() * (VARIETY_MAX_MS - VARIETY_MIN_MS),
        );
      };
      next();
    };

    let before: StateName = current;
    function apply(s: StateName, isFailed: boolean) {
      if (!ready) {
        current = s;
        failed = isFailed;
        return;
      }
      const prev = before;
      box.dataset.fstate = isFailed ? "error" : s;
      before = s;
      current = s;
      failed = isFailed;
      stopHold();
      stopGaze();
      stopVoice();
      f.glow(!running || isFailed ? null : s === "listening" ? "listening" : s === "talking" ? "talking" : null);
      if (!running) return;
      syncBall();
      if (isFailed) {
        clearMood();
        f.express("sad");
        wake(AWAKE_S.sad * 1000);
        scheduleLife();
        return;
      }
      if (s === "listening") {
        clearMood();
        f.express("surprised");
        hold("surprised");
        wake(0);
      } else if (s === "thinking") {
        if (!balled) {
          clearMood();
          startGaze();
        }
        wake(0);
      } else if (s === "talking") {
        clearMood();
        f.express("happy");
        hold("happy");
        startVoice();
        wake(0);
      } else {
        if (prev === "thinking" || prev === "talking" || prev === "listening") {
          // Reply finished: a small celebration.
          clearMood();
          f.express("happy");
          f.hop();
          wake(AWAKE_S.happy * 1000);
        } else if (s === "startup") {
          f.wave();
          wake(AWAKE_S.wave * 1000);
        } else {
          wake(SETTLE_MS);
        }
      }
      scheduleLife();
    }

    const run = (on: boolean) => {
      running = on;
      if (!ready) return;
      if (!on) {
        window.clearTimeout(settleTimer);
        stopHold();
        stopGaze();
        stopVoice();
        window.clearInterval(lifeTimer);
        window.clearTimeout(varietyTimer);
        window.clearTimeout(ballTimer);
        ballTimer = 0;
        freeze(true);
      } else {
        apply(current, failed);
      }
    };
    api.current = { apply, run };
    activeBall = previewBall;
    const stopWriting = onWritingChange(syncBall);

    // ---- pointer: hover wakes and waves, the cursor parts the fur, click pokes, double-click hops ----
    let inside = false;
    let down: { x: number; y: number; t: number } | null = null;
    const local = (event: PointerEvent | MouseEvent) => {
      const r = el.getBoundingClientRect();
      if (r.width < 2 || r.height < 2) return null;
      const nx = ((event.clientX - r.left) / r.width) * 2 - 1;
      const ny = -(((event.clientY - r.top) / r.height) * 2 - 1);
      return { nx, ny, inside: Math.abs(nx) <= 1 && Math.abs(ny) <= 1 };
    };
    const onMove = (event: PointerEvent) => {
      if (!ready || !running || disposed) return;
      const p = local(event);
      if (!p) return;
      if (p.inside && resting(current) && !failed) {
        if (!inside) {
          inside = true;
          const now = performance.now();
          if (now - lastHoverWave > HOVER_WAVE_MS) {
            lastHoverWave = now;
            f.wave();
          }
        }
        wake(2600);
        f.debug.finger(p.nx, p.ny, true);
      } else if (inside) {
        inside = false;
        f.debug.finger(p.nx, p.ny, false);
        wake(1200);
      }
    };
    const onDown = (event: PointerEvent) => {
      const p = local(event);
      down = p && p.inside ? { x: event.clientX, y: event.clientY, t: performance.now() } : null;
    };
    const onUp = (event: PointerEvent) => {
      const d = down;
      down = null;
      if (!d || !ready || !running) return;
      if (Math.abs(event.clientX - d.x) + Math.abs(event.clientY - d.y) > 6 || performance.now() - d.t > 400) return;
      const p = local(event);
      if (!p || !p.inside) return;
      wake(AWAKE_S.poke * 1000);
      if (!f.debug.pokeAt(p.nx, p.ny)) f.poke();
    };
    const onDouble = (event: MouseEvent) => {
      const p = local(event);
      if (!p || !p.inside || !ready || !running) return;
      f.hop();
      wake(AWAKE_S.hop * 1000);
    };
    window.addEventListener("pointermove", onMove, { passive: true });
    window.addEventListener("pointerdown", onDown, { passive: true, capture: true });
    window.addEventListener("pointerup", onUp, { passive: true, capture: true });
    window.addEventListener("dblclick", onDouble, { passive: true });

    active = play;
    void f.ready.then(() => {
      if (disposed) return;
      ready = true;
      if (!running) {
        // Paused (hidden, fullscreen app, reduced motion): draw the first frame and hold it.
        window.setTimeout(() => freeze(true), 400);
        return;
      }
      // Startup: the drop-in plays on its own; add the wave once it has landed.
      later(() => {
        if (disposed) return;
        before = "startup";
        apply(current === "idle" ? "startup" : current, failed);
      }, 900);
    });

    return () => {
      disposed = true;
      if (active === play) active = null;
      if (activeBall === previewBall) activeBall = null;
      stopWriting();
      stopVoice();
      window.clearTimeout(ballTimer);
      window.clearTimeout(ballPreview);
      api.current = null;
      window.clearTimeout(settleTimer);
      window.clearInterval(lifeTimer);
      window.clearTimeout(varietyTimer);
      stopHold();
      window.clearInterval(gazeTimer);
      timeouts.forEach((t) => window.clearTimeout(t));
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerdown", onDown, true);
      window.removeEventListener("pointerup", onUp, true);
      window.removeEventListener("dblclick", onDouble);
      try {
        f.dispose();
      } catch {
        // Already gone.
      }
    };
  }, [character.id, size]);

  // Follow Sidekix's state.
  useEffect(() => {
    api.current?.apply(state, error);
  }, [state, error]);

  // Pause with the window.
  useEffect(() => {
    api.current?.run(running);
  }, [running]);

  return (
    <div
      ref={host}
      className="char-fluffy"
      aria-hidden="true"
      style={{ width: size, height: size, left: (WINDOW - size) / 2, top: FOOT - foot * size }}
    />
  );
}
