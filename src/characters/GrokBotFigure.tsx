// Grok Bot 3D: the satin-black sphere with sculpted brow ridges, forehead pinch folds and
// cheek mounds (grokbot/renderer.ts), and the crisp white pill eyes mapped onto the sphere.
//
// Sidekix state  ->  Grok Bot 3D
//   startup     eyes open from shut, brows rise and settle
//   idle        smooth sphere with a faint brow contour, breathing, blinks, glances, leans toward the cursor
//   listening   brow ridges lift and arch (one a little higher), eyes widen and lean in
//   thinking    brows knit down, pinch folds between them, eyes glance up, violet rim glow
//   talking     brows and eyes bounce gently with the spoken reply's level
//   reply done  happy ^ ^ eyes, arched brows, cheeks pushed up, small hop
//   error       sharp furrowed V brows with pinch folds, wide eyes, red rim
//   click       poke: squash, startled brow raise, blink
//   double-click  delighted ^ ^ hop with arched brows
//
// CPU: one rAF loop (paced by frameCap.ts) that runs only while something moves; once the
// springs settle and no blink/glance is due it stops and a timer wakes it for the next blink.
// Hidden, tucked away for a fullscreen app, or reduced motion: held still.

import { useEffect, useRef, useState } from "react";
import { liveLevel } from "../voice";
import { AvatarFigure } from "./AvatarFigure";
import { createGrokRenderer, restPose, type GrokPose, type GrokRenderer } from "./grokbot/renderer";
import type { Character, StateName } from "./registry";

const WINDOW = 192;
const FOOT = 158;

type Mode = "rest" | "listen" | "think" | "talk" | "happy" | "error" | "startle";

interface Targets {
  browL: number;
  browR: number;
  furrow: number;
  pinch: number;
  cheek: number;
  eyeOpen: number;
  happy: number;
}

function targetsFor(mode: Mode): Targets {
  switch (mode) {
    case "listen":
      return { browL: 0.85, browR: 0.55, furrow: 0, pinch: 0, cheek: 0, eyeOpen: 1.16, happy: 0 };
    case "think":
      return { browL: -0.15, browR: -0.25, furrow: 1, pinch: 1, cheek: 0, eyeOpen: 0.82, happy: 0 };
    case "talk":
      return { browL: 0.25, browR: 0.25, furrow: 0, pinch: 0, cheek: 0.15, eyeOpen: 1, happy: 0 };
    case "happy":
      return { browL: 0.65, browR: 0.65, furrow: 0, pinch: 0, cheek: 1, eyeOpen: 1, happy: 1 };
    case "error":
      return { browL: -0.35, browR: -0.35, furrow: 1, pinch: 0.85, cheek: 0, eyeOpen: 1.22, happy: 0 };
    case "startle":
      return { browL: 1, browR: 1, furrow: 0, pinch: 0, cheek: 0, eyeOpen: 1.3, happy: 0 };
    default:
      return { browL: 0.06, browR: 0.06, furrow: 0, pinch: 0, cheek: 0, eyeOpen: 1, happy: 0 };
  }
}

const KEYS = ["browL", "browR", "furrow", "pinch", "cheek", "eyeOpen", "happy"] as const;

export function GrokBotFigure(props: {
  character: Character;
  state: StateName;
  running: boolean;
  still: boolean;
  error: boolean;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const renderer = useRef<GrokRenderer | null>(null);
  const [failed, setFailed] = useState(false);
  const live = useRef(props);
  live.current = props;
  const prev = useRef<StateName>(props.state);
  /** Timed reactions: happy after a reply, poke, delight. */
  const react = useRef<{ kind: "happy" | "startle" | "delight" | null; until: number; start: number }>({ kind: null, until: 0, start: 0 });
  const pointer = useRef({ x: 0, y: 0, seen: false });
  const wake = useRef<() => void>(() => {});

  const size = props.character.avatarSize ? Math.max(props.character.avatarSize, 128) : 128;
  const foot = props.character.footY ?? 0.905;

  // Create the renderer.
  useEffect(() => {
    const el = canvas.current;
    if (!el) return;
    const r = createGrokRenderer(el);
    if (!r.ok) {
      setFailed(true);
      r.dispose();
      return;
    }
    renderer.current = r;
    r.resize(size, Math.min(2, window.devicePixelRatio || 1));
    return () => {
      renderer.current = null;
      r.dispose();
    };
  }, [size]);

  // State changes: reply finished -> happy for a moment; startup -> eyes open.
  const startupAt = useRef(performance.now());
  useEffect(() => {
    const before = prev.current;
    prev.current = props.state;
    if (props.error) return;
    if (props.state === "startup") startupAt.current = performance.now();
    if (props.state === "idle" && (before === "thinking" || before === "talking" || before === "listening")) {
      const now = performance.now();
      react.current = { kind: "happy", until: now + 2400, start: now };
    }
    wake.current();
  }, [props.state, props.error]);

  useEffect(() => {
    wake.current();
  }, [props.running, props.still]);

  // Pointer: eyes and head follow the cursor over the window; click pokes, double-click delights.
  useEffect(() => {
    let down: { x: number; y: number; t: number } | null = null;
    const local = (e: MouseEvent) => {
      const box = canvas.current?.getBoundingClientRect();
      if (!box || box.width < 2) return null;
      const nx = ((e.clientX - box.left) / box.width) * 2 - 1;
      const ny = ((e.clientY - box.top) / box.height) * 2 - 1;
      return { nx, ny, inside: Math.abs(nx) < 0.95 && Math.abs(ny) < 0.95 };
    };
    const move = (e: PointerEvent) => {
      pointer.current = { x: e.clientX, y: e.clientY, seen: true };
      wake.current();
    };
    const leave = () => {
      pointer.current.seen = false;
      wake.current();
    };
    const pd = (e: PointerEvent) => {
      const p = local(e);
      down = e.button === 0 && p?.inside ? { x: e.clientX, y: e.clientY, t: performance.now() } : null;
    };
    const pu = (e: PointerEvent) => {
      const d = down;
      down = null;
      if (!d || !live.current.running || live.current.still) return;
      if (Math.abs(e.clientX - d.x) + Math.abs(e.clientY - d.y) > 6 || performance.now() - d.t > 400) return;
      const p = local(e);
      if (!p?.inside) return;
      const now = performance.now();
      if (react.current.kind !== "delight" || now > react.current.until) react.current = { kind: "startle", until: now + 650, start: now };
      wake.current();
    };
    const dbl = (e: MouseEvent) => {
      const p = local(e);
      if (!p?.inside || !live.current.running || live.current.still) return;
      const now = performance.now();
      react.current = { kind: "delight", until: now + 1500, start: now };
      wake.current();
    };
    window.addEventListener("pointermove", move, { passive: true, capture: true });
    window.addEventListener("pointerdown", pd, { passive: true, capture: true });
    window.addEventListener("pointerup", pu, { passive: true, capture: true });
    window.addEventListener("dblclick", dbl, { passive: true });
    document.documentElement.addEventListener("pointerleave", leave);
    window.addEventListener("blur", leave);
    return () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerdown", pd, true);
      window.removeEventListener("pointerup", pu, true);
      window.removeEventListener("dblclick", dbl);
      document.documentElement.removeEventListener("pointerleave", leave);
      window.removeEventListener("blur", leave);
    };
  }, []);

  // Animation loop.
  useEffect(() => {
    const pose: GrokPose = restPose();
    const cur: Targets = targetsFor("rest");
    let raf = 0;
    let timer = 0;
    let last = performance.now();
    let blinkAt = performance.now() + 1800;
    let blinkStart = -1;
    let glanceAt = performance.now() + 5000;
    const glance = { x: 0, y: 0, until: 0 };
    const look = { x: 0, y: 0, yaw: 0, pitch: 0 };
    let voice = 0;
    let disposed = false;

    const modeNow = (now: number): Mode => {
      const s = live.current;
      if (s.error) return "error";
      const r = react.current;
      if (now < r.until && (r.kind === "startle" || r.kind === "delight")) return r.kind === "startle" ? "startle" : "happy";
      if (s.state === "listening") return "listen";
      if (s.state === "thinking") return "think";
      if (s.state === "talking") return "talk";
      if (now < r.until && r.kind === "happy") return "happy";
      return "rest";
    };

    const drawStill = () => {
      const r = renderer.current;
      if (!r) return;
      const m = live.current.error ? "error" : live.current.state === "listening" ? "listen" : live.current.state === "thinking" ? "think" : live.current.state === "talking" ? "talk" : "rest";
      Object.assign(pose, restPose(), targetsFor(m));
      if (m === "think") {
        pose.glow = [0.55, 0.32, 0.95];
        pose.glowAmt = 0.75;
        pose.gazeY = 0.05;
      }
      if (m === "error") {
        pose.glow = [1, 0.22, 0.2];
        pose.glowAmt = 0.7;
      }
      r.draw(pose);
    };

    const tick = (now: number) => {
      raf = 0;
      const r = renderer.current;
      if (disposed || !r) return;
      const dt = Math.min(0.05, Math.max(0.001, (now - last) / 1000));
      last = now;
      const s = live.current;
      const t = now / 1000;
      const mode = modeNow(now);
      const goal = targetsFor(mode);

      // startup: eyes open
      const sinceStart = (now - startupAt.current) / 1000;
      if (s.state === "startup" && sinceStart < 0.9) goal.eyeOpen *= Math.min(1, 0.05 + sinceStart / 0.6);

      // blinks
      if (blinkStart < 0 && now >= blinkAt && mode !== "happy") blinkStart = now;
      let blink = 1;
      if (blinkStart >= 0) {
        const b = (now - blinkStart) / 260;
        if (b >= 1) {
          blinkStart = -1;
          blinkAt = now + 2600 + Math.random() * 3800;
        } else blink = Math.abs(b * 2 - 1) * 0.92 + 0.06;
      }
      if (mode !== "happy") goal.eyeOpen *= blink;

      const k = 1 - Math.exp(-dt * (mode === "startle" ? 18 : 9));
      for (const key of KEYS) cur[key] += (goal[key] - cur[key]) * k;
      Object.assign(pose, cur);

      // voice level
      const vocal = s.state === "talking" || s.state === "listening";
      const raw = vocal ? Math.min(1, liveLevel() * (s.state === "talking" ? 1.6 : 2.2)) : 0;
      voice += (raw - voice) * (1 - Math.exp(-dt * 16));

      // gaze: cursor over the window, plus idle glances
      let gx = 0, gy = 0, px = 0, py = 0;
      const box = canvas.current?.getBoundingClientRect();
      if (pointer.current.seen && box && box.width > 2) {
        px = Math.max(-1, Math.min(1, (pointer.current.x - (box.left + box.width / 2)) / (box.width * 1.6)));
        py = Math.max(-1, Math.min(1, (pointer.current.y - (box.top + box.height / 2)) / (box.height * 1.6)));
        gx = px * 0.07;
        gy = -py * 0.05;
      }
      if (mode === "rest" && now >= glanceAt) {
        glance.x = (Math.random() - 0.5) * 0.12;
        glance.y = (Math.random() - 0.5) * 0.05;
        glance.until = now + 900 + Math.random() * 900;
        glanceAt = glance.until + 2500 + Math.random() * 4000;
      }
      if (now < glance.until && mode === "rest") {
        gx += glance.x;
        gy += glance.y;
      }
      if (mode === "think") {
        gx += 0.05;
        gy += 0.055;
      }
      if (mode === "listen") gy += 0.01;
      const kl = 1 - Math.exp(-dt * 7);
      look.x += (gx - look.x) * kl;
      look.y += (gy - look.y) * kl;
      look.yaw += (px * 0.28 + (now < glance.until ? glance.x * 1.5 : 0) - look.yaw) * kl;
      look.pitch += (-py * 0.18 - look.pitch) * kl;
      pose.gazeX = look.x;
      pose.gazeY = look.y;
      pose.yaw = look.yaw;
      pose.pitch = look.pitch;
      pose.roll = -look.yaw * 0.18 + (mode === "think" ? 0.07 : 0) + (mode === "listen" ? -0.05 : 0);

      // body: breathing, talking bounce, hops
      const breathe = Math.sin((t * 2 * Math.PI) / 3.6);
      let sx = 1 - breathe * 0.008;
      let sy = 1 + breathe * 0.012;
      let hop = 0;
      if (mode === "talk") {
        sy += voice * 0.035;
        sx -= voice * 0.02;
        pose.browL += voice * 0.22;
        pose.browR += voice * 0.22;
        pose.eyeScaleY = 1 + voice * 0.08;
      } else if (mode === "listen") {
        sy += voice * 0.015;
        pose.eyeScaleY = 1;
      } else pose.eyeScaleY = 1;
      pose.eyeScaleX = 1;
      const rc = react.current;
      if (now < rc.until && rc.kind === "happy") {
        const u = (now - rc.start) / 1000;
        hop = Math.max(0, Math.sin(u * Math.PI * 1.3)) * Math.exp(-u * 1.6) * 0.06;
      }
      if (now < rc.until && rc.kind === "delight") {
        const u = (now - rc.start) / 1000;
        hop = Math.abs(Math.sin(u * Math.PI * 2.2)) * Math.exp(-u * 1.8) * 0.08;
      }
      if (now < rc.until && rc.kind === "startle") {
        const u = (now - rc.start) / 650;
        const q = Math.sin(u * Math.PI);
        sx += 0.07 * q;
        sy -= 0.09 * q;
      }
      sy += hop;
      sx -= hop * 0.5;
      pose.scaleX = sx;
      pose.scaleY = sy;

      // glow
      if (mode === "think") {
        pose.glow = [0.55, 0.32, 0.95];
        pose.glowAmt += (0.55 + 0.25 * Math.sin(t * 2.4) - pose.glowAmt) * kl;
      } else if (mode === "error") {
        pose.glow = [1, 0.22, 0.2];
        pose.glowAmt += (0.7 - pose.glowAmt) * kl;
      } else pose.glowAmt += (0 - pose.glowAmt) * kl;

      r.draw(pose);

      // keep going while running; otherwise stop after drawing this frame
      if (!s.running || s.still) return;
      raf = requestAnimationFrame(tick);
    };

    const start = () => {
      window.clearTimeout(timer);
      if (disposed || raf) return;
      last = performance.now();
      raf = requestAnimationFrame(tick);
    };
    wake.current = start;

    if (props.still || !props.running) {
      drawStill();
      // renderer may not exist yet on first mount; draw on next frame too
      const id = requestAnimationFrame(() => drawStill());
      return () => {
        disposed = true;
        cancelAnimationFrame(id);
      };
    }
    start();
    // if the renderer is created after this effect, make sure a frame is drawn
    const id = window.setTimeout(start, 50);
    return () => {
      disposed = true;
      window.clearTimeout(id);
      window.clearTimeout(timer);
      if (raf) cancelAnimationFrame(raf);
      wake.current = () => {};
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.running, props.still, props.still ? props.state : null, props.still ? props.error : null]);

  return (
    <>
      <div
        className="char-grokbot3d"
        aria-hidden="true"
        style={{ position: "absolute", width: size, height: size, left: (WINDOW - size) / 2, top: FOOT - foot * size, pointerEvents: "none" }}
      >
        <canvas ref={canvas} aria-label={props.character.name} style={{ width: "100%", height: "100%", display: "block" }} />
      </div>
      {failed && <AvatarFigure character={props.character} state={props.state} running={props.running && !props.still} error={props.error} />}
    </>
  );
}
