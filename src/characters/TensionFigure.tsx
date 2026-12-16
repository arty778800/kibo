// Tension, a companion ported from Hunter Tyler's Motion Lab (the live "Tension" mesh): a raised
// black-and-white woven wire sheet that a wandering lift pulls into a dome with rings of creased folds.
// Its resting look is the shared mix loop=tension&fx=3&mix=68&hue=37&speed=1&x=0.429&y=0.481: the Mesh
// effect, intensity 68% (lift 0.952), a 37° copper dye, normal speed, and on arrival the lift held at
// (0.429, 0.481) for 1.9 s before it starts to wander on the page's Lissajous path.
//
// Sidekix state  ->  Tension
//   startup         the shared mix: lift pinned at (0.429, 0.481) for 1.9 s, then wanders
//   idle            the shared mix (mix 68, hue 37, speed 1), wandering lift
//   listening       a lift under the middle of the sheet that rises with the mic level, slower (0.8x),
//                   the dye warming a little with the voice
//   thinking        wandering lift at 1.7x speed, a little lower (0.8), dye drifts toward violet;
//                   once the answer text starts to arrive it eases back to 1.3x
//   talking         a lift in the middle pulsing with the spoken reply's level (0.45..1.3), 1.2x speed
//   walking         wandering at 1.3x; sitting: 0.6x and a gentle lift
//   reply done      a "pop": a full lift in the middle for 0.9 s and a gold flash (dye 55) for ~2 s
//   error           the sheet sags (lift 0.35, 0.45x) and the dye turns red
// The pointer lifts the sheet where it hovers (gently) and fully while pressed or dragging the
// companion; a click sends a quick fold ring out from the click.
//
// CPU: one rAF loop that frameCap.ts paces and holds while the window is hidden, away or locked.
// Under reduced motion the sheet settles off-screen and each state is drawn still.

import { useEffect, useRef } from "react";
import { liveLevel } from "../voice";
import { isWriting } from "./FluffyFigure";
import { Fabric } from "./tension/fabric";
import type { Character, StateName } from "./registry";

/** Must match layout.rs / companion.ts: the window width and where the feet rest in it. */
const WINDOW = 192;
const FOOT = 158;

/** The shared Motion Lab mix this companion rests in. */
export const TENSION_MIX = { loop: "tension", fx: 3, mix: 68, hue: 37, speed: 1, x: 0.429, y: 0.481 } as const;
/** The page turns mix (0..100) into lift with mix * 0.014. */
const LIFT = TENSION_MIX.mix * 0.014;

interface Look {
  intensity: number;
  speed: number;
  dye: number;
}

function lookFor(state: StateName, error: boolean, level: number, writing: boolean): Look {
  if (error) return { intensity: 0.35, speed: 0.45, dye: 355 };
  switch (state) {
    case "listening":
      return { intensity: LIFT * (0.7 + 0.8 * level), speed: 0.8, dye: TENSION_MIX.hue + 25 * level };
    case "thinking":
      return { intensity: 0.8, speed: writing ? 1.3 : 1.7, dye: -70 };
    case "talking":
      return { intensity: 0.45 + 0.85 * level, speed: 1.2, dye: 50 + 20 * level };
    case "walking":
      return { intensity: LIFT, speed: 1.3, dye: TENSION_MIX.hue };
    case "sitting":
      return { intensity: 0.6, speed: 0.6, dye: TENSION_MIX.hue };
    default:
      return { intensity: LIFT, speed: TENSION_MIX.speed, dye: TENSION_MIX.hue };
  }
}

export function TensionFigure({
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
  const canvas = useRef<HTMLCanvasElement>(null);
  const fabric = useRef<Fabric | null>(null);
  const live = useRef({ state, error, running, still });
  live.current = { state, error, running, still };
  const before = useRef<StateName>(state);
  /** Eased look, a gold flash after a reply, and the spring-smoothed voice level. */
  const look = useRef<Look>({ intensity: LIFT, speed: 1, dye: TENSION_MIX.hue });
  const flashUntil = useRef(0);
  const voice = useRef({ value: 0, velocity: 0 });
  const size = character.tensionSize ?? 184;
  const foot = character.footY ?? 0.9;

  // The sheet, and the shared mix's opening pose.
  useEffect(() => {
    const el = canvas.current;
    if (!el) return;
    const ratio = Math.min(2, window.devicePixelRatio || 1);
    el.width = el.height = Math.round(size * ratio);
    const sheet = new Fabric(el, { scale: 0.8 });
    fabric.current = sheet;
    sheet.touch("mix", TENSION_MIX.x, TENSION_MIX.y);
    sheet.pin(1.9);
    return () => {
      fabric.current = null;
      sheet.dispose();
    };
  }, [size]);

  // Follow Sidekix's state.
  useEffect(() => {
    const sheet = fabric.current;
    const prev = before.current;
    before.current = state;
    if (!sheet) return;
    sheet.release("voice");
    if (error) return;
    if (state === "startup") {
      sheet.touch("mix", TENSION_MIX.x, TENSION_MIX.y);
      sheet.pin(1.9);
    } else if (state === "listening" || state === "talking") {
      sheet.touch("voice", 0.5, 0.47, 0.5);
    } else if (state === "idle" && (prev === "thinking" || prev === "talking" || prev === "listening")) {
      // Reply finished: a pop in the middle and a gold flash.
      sheet.touch("mix", 0.5, 0.48, 1.22);
      sheet.pin(0.9);
      flashUntil.current = performance.now() + 2000;
    }
  }, [state, error]);

  // The pointer: hover lifts gently, a press (or dragging the companion) lifts fully, a click sends a ring.
  useEffect(() => {
    let pressed = false;
    let downAt: { x: number; y: number; t: number } | null = null;
    const where = (event: PointerEvent) => {
      const box = canvas.current?.getBoundingClientRect();
      if (!box) return null;
      const u = (event.clientX - box.left) / box.width;
      const v = (event.clientY - box.top) / box.height;
      return u > 0.06 && u < 0.94 && v > 0.06 && v < 0.94 ? { u, v } : null;
    };
    const move = (event: PointerEvent) => {
      const sheet = fabric.current;
      if (!sheet || live.current.error) return;
      const at = where(event);
      if (at) sheet.touch("pointer", at.u, at.v, pressed ? 1.14 : 0.55);
      else if (!pressed) sheet.release("pointer");
    };
    const down = (event: PointerEvent) => {
      const at = where(event);
      if (event.button !== 0 || !at) return;
      pressed = true;
      downAt = { x: event.clientX, y: event.clientY, t: performance.now() };
      move(event);
    };
    const up = (event: PointerEvent) => {
      const sheet = fabric.current;
      pressed = false;
      const p = downAt;
      downAt = null;
      if (!sheet) return;
      const at = where(event);
      if (at) sheet.touch("pointer", at.u, at.v, 0.55);
      else sheet.release("pointer");
      if (p && at && Math.abs(event.clientX - p.x) + Math.abs(event.clientY - p.y) < 6 && performance.now() - p.t < 400) {
        sheet.touch("mix", at.u, at.v, 1.22);
        sheet.pin(0.5);
      }
    };
    const leave = () => {
      if (!pressed) fabric.current?.release("pointer");
    };
    window.addEventListener("pointermove", move, { passive: true, capture: true });
    window.addEventListener("pointerdown", down, { passive: true, capture: true });
    window.addEventListener("pointerup", up, { passive: true, capture: true });
    document.documentElement.addEventListener("pointerleave", leave);
    window.addEventListener("blur", leave);
    return () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("pointerup", up, true);
      document.documentElement.removeEventListener("pointerleave", leave);
      window.removeEventListener("blur", leave);
    };
  }, []);

  // Draw: one rAF loop while running; reduced motion settles the sheet and draws it still.
  useEffect(() => {
    const sheet = fabric.current;
    if (!sheet) return;
    const target = (dt: number) => {
      const s = live.current;
      const vocal = s.state === "listening" || s.state === "talking";
      // Spring-smoothed voice level (stiff enough to follow syllables, damped so it doesn't buzz).
      const raw = vocal ? Math.min(1, liveLevel() * (s.state === "talking" ? 1.6 : 2.2)) : 0;
      const v = voice.current;
      v.velocity += (raw - v.value) * 260 * dt - v.velocity * 24 * dt;
      v.value = Math.max(0, Math.min(1.2, v.value + v.velocity * dt));
      const goal = lookFor(s.state, s.error, v.value, isWriting());
      if (performance.now() < flashUntil.current) goal.dye = 55;
      const l = look.current;
      const ease = 1 - Math.exp(-dt * 3.2);
      l.intensity += (goal.intensity - l.intensity) * (vocal ? 1 - Math.exp(-dt * 18) : ease);
      l.speed += (goal.speed - l.speed) * ease;
      l.dye += (goal.dye - l.dye) * (1 - Math.exp(-dt * 2.4));
      return l;
    };
    if (still) {
      const l = lookFor(state, error, 0, false);
      look.current = { ...l };
      for (let t = 0; t < 1.6; t += 1 / 30) sheet.step((1 / 30) * l.speed, true, l.intensity);
      sheet.render(l.dye);
      return;
    }
    if (!running) {
      sheet.render(look.current.dye);
      return;
    }
    let frame = 0;
    let last = performance.now();
    const tick = (now: number) => {
      const dt = Math.min(0.1, Math.max(0, (now - last) / 1000));
      last = now;
      const l = target(dt);
      sheet.step(dt * l.speed, true, l.intensity);
      sheet.render(l.dye);
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [running, still, still ? state : null, still ? error : null]);

  return (
    <div
      className="char-tension"
      aria-hidden="true"
      data-running={running ? "1" : "0"}
      style={{ position: "absolute", width: size, height: size, left: (WINDOW - size) / 2, top: FOOT - foot * size, pointerEvents: "none" }}
    >
      <canvas
        ref={canvas}
        aria-label={character.name}
        style={{ width: "100%", height: "100%", display: "block", filter: "drop-shadow(0 6px 10px rgba(0,0,0,0.35))" }}
      />
    </div>
  );
}
