// v0.9.1 meld: the goo rim a stuck companion becomes. This page fills a transparent,
// click-through window laid exactly over the stuck window's frame (latch.rs keeps it there and
// just above that window in the z-order). The rim flows out from the companion's head along
// the border, wobbles gently while stuck, and flows back into the head when it is pulled out.

import { useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

interface Palette {
  body: string;
  hi: string;
  glow: string;
}

interface MeldState {
  side: "left" | "right";
  frac: number;
  phase: "in" | "out";
  delay: number;
  palette: Palette | null;
  seq: number;
  /** v0.9.3: a window is being dragged over the stack. */
  hover?: boolean;
  /** v0.9.3: bumps when a window joins the stack. */
  gulp?: number;
}

const DEFAULT_PALETTE: Palette = { body: "#101018", hi: "#4a4a5e", glow: "rgba(150,170,255,0.35)" };
/** Corner radius of the rim path, CSS px (Windows 11 windows have about 8). */
const CORNER = 9;
/** Sample spacing along the border, CSS px. */
const STEP = 5;

interface Pt {
  x: number;
  y: number;
  nx: number;
  ny: number;
}

/** A rounded rectangle walked clockwise from the top-left, by arc length. */
function frameOf(W: number, H: number) {
  const r = Math.max(1, Math.min(CORNER, W / 4, H / 4));
  const ex = Math.max(0, W - 2 * r);
  const ey = Math.max(0, H - 2 * r);
  const q = (Math.PI * r) / 2;
  const L = 2 * ex + 2 * ey + 4 * q;
  const arc = (cx: number, cy: number, a0: number, u: number): Pt => {
    const a = a0 + (u / q) * (Math.PI / 2);
    const x = cx + r * Math.cos(a);
    const y = cy + r * Math.sin(a);
    return { x, y, nx: (cx - x) / r, ny: (cy - y) / r };
  };
  const at = (s: number): Pt => {
    let u = ((s % L) + L) % L;
    if (u < ex) return { x: r + u, y: 0, nx: 0, ny: 1 };
    u -= ex;
    if (u < q) return arc(W - r, r, -Math.PI / 2, u);
    u -= q;
    if (u < ey) return { x: W, y: r + u, nx: -1, ny: 0 };
    u -= ey;
    if (u < q) return arc(W - r, H - r, 0, u);
    u -= q;
    if (u < ex) return { x: W - r - u, y: H, nx: 0, ny: -1 };
    u -= ex;
    if (u < q) return arc(r, H - r, Math.PI / 2, u);
    u -= q;
    if (u < ey) return { x: 0, y: H - r - u, nx: 1, ny: 0 };
    u -= ey;
    return arc(r, r, Math.PI, Math.min(u, q));
  };
  /** Arc length of a point on the left or right edge, \`frac\` of the way down. */
  const anchor = (side: "left" | "right", frac: number) => {
    const y = Math.min(H - r, Math.max(r, frac * H));
    return side === "right" ? ex + q + (y - r) : 2 * ex + 2 * ey + 3 * q + (H - r - y);
  };
  return { L, at, anchor };
}

const smooth = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};

export function MeldView() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const state = useRef<MeldState | null>(null);
  /** Coverage of the border: 0 = all in the head, 1 = all the way round. */
  const cover = useRef(0);
  const startAt = useRef(0);
  const fx = useRef({ hover: 0, gulpAt: -10, gulp: -1 });

  useEffect(() => {
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
    const apply = (next: MeldState | null) => {
      if (!next) return;
      const was = state.current;
      if (fx.current.gulp < 0) fx.current.gulp = next.gulp ?? 0;
      else if ((next.gulp ?? 0) !== fx.current.gulp) {
        fx.current.gulp = next.gulp ?? 0;
        fx.current.gulpAt = performance.now() / 1000;
      }
      // A state update (hover, gulp, a taller stack) while melted in keeps it melted in.
      if (was && was.phase === "in" && next.phase === "in" && next.delay === 0) {
        state.current = next;
        return;
      }
      state.current = next;
      startAt.current = performance.now() + (next.phase === "in" ? next.delay : 0);
    };
    void invoke<MeldState | null>("meld_current").then(apply).catch(() => undefined);
    const stop = listen<MeldState>("meld-state", (event) => apply(event.payload));

    let frame = 0;
    let last = performance.now();
    let lastDraw = 0;
    const tick = (now: number) => {
      frame = requestAnimationFrame(tick);
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const st = state.current;
      const canvas = canvasRef.current;
      if (!st || !canvas) return;
      // Ease the coverage toward its target: a slow flow in, a quicker slurp back out.
      const target = st.phase === "in" && now >= startAt.current ? 1 : 0;
      const speed = target > cover.current ? 1.15 : 2.6;
      cover.current += Math.sign(target - cover.current) * Math.min(Math.abs(target - cover.current), speed * dt);
      const hoverTarget = st.hover ? 1 : 0;
      fx.current.hover += (hoverTarget - fx.current.hover) * Math.min(1, dt * 10);
      const gulping = now / 1000 - fx.current.gulpAt < 1.6;
      const moving = Math.abs(target - cover.current) > 0.001 || Math.abs(hoverTarget - fx.current.hover) > 0.01 || gulping;
      // Full rate while flowing, 30 fps for the idle wobble.
      if (!moving && now - lastDraw < 33) return;
      lastDraw = now;
      draw(canvas, st, cover.current, now / 1000, fx.current.hover, now / 1000 - fx.current.gulpAt);
    };
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
      void stop.then((un) => un());
    };
  }, []);

  return <canvas ref={canvasRef} className="meld-canvas" />;
}

function draw(canvas: HTMLCanvasElement, st: MeldState, c: number, t: number, hover = 0, sinceGulp = 99) {
  const dpr = window.devicePixelRatio || 1;
  const W = window.innerWidth;
  const H = window.innerHeight;
  if (canvas.width !== Math.round(W * dpr) || canvas.height !== Math.round(H * dpr)) {
    canvas.width = Math.round(W * dpr);
    canvas.height = Math.round(H * dpr);
  }
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, W, H);
  if (c <= 0.002 || W < 40 || H < 40) return;
  const pal = st.palette ?? DEFAULT_PALETTE;
  const f = frameOf(W, H);
  const s0 = f.anchor(st.side, st.frac);
  const ease = 1 - Math.pow(1 - c, 3);
  const spread = ease * (f.L / 2 + 160);
  const n = Math.max(40, Math.ceil(f.L / STEP));
  const outer: Pt[] = [];
  const thick: number[] = [];
  for (let i = 0; i <= n; i++) {
    const s = (i / n) * f.L;
    let d = Math.abs(s - s0) % f.L;
    d = Math.min(d, f.L - d);
    const front = smooth(spread, spread - 150, d);
    const wobble = 1.8 * Math.sin(d * 0.034 - t * 2.1) + 1.2 * Math.sin(d * 0.013 + t * 1.25) + 0.8 * Math.sin(d * 0.09 - t * 3.3);
    // A bead of goo at the leading edge while it is still flowing.
    const bead = (1 - ease) * 7 * Math.exp(-(((d - (spread - 70)) / 34) ** 2));
    // The neck: a thick bulge around the head so the rim melts into it.
    const neck = ease * 30 * Math.exp(-((d / 62) ** 2)) + ease * 8 * Math.exp(-((d / 150) ** 2));
    const base = 8 + wobble;
    // Hover: the rim swells and breathes, ready to swallow the window.
    const swell = hover * (4 + 2.5 * Math.sin(t * 9 - d * 0.02));
    // Gulp: a wave of goo races round the stack from the head.
    const reach = sinceGulp * 1400;
    const gulp = sinceGulp < 1.6 ? 12 * Math.exp(-(((d - reach) / 70) ** 2)) * (1 - sinceGulp / 1.6) + 10 * Math.exp(-((sinceGulp / 0.25) ** 2)) * Math.exp(-((d / 120) ** 2)) : 0;
    thick.push(Math.max(0, front * (base + bead + swell + gulp) + neck));
    outer.push(f.at(s));
  }
  const band = (k: number) => {
    ctx.beginPath();
    outer.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
    for (let i = outer.length - 1; i >= 0; i--) {
      const p = outer[i];
      const w = thick[i] * k;
      ctx.lineTo(p.x + p.nx * w, p.y + p.ny * w);
    }
    ctx.closePath();
  };
  // Body with a soft glow.
  ctx.save();
  ctx.shadowColor = pal.glow;
  ctx.shadowBlur = 20 + hover * 18 + (sinceGulp < 0.8 ? 16 * (1 - sinceGulp / 0.8) : 0);
  ctx.fillStyle = pal.body;
  band(1);
  ctx.fill();
  ctx.restore();
  // Inner sheen: a lighter line riding inside the goo.
  ctx.save();
  ctx.globalAlpha = 0.55;
  ctx.strokeStyle = pal.hi;
  ctx.lineWidth = 1.6;
  ctx.lineCap = "round";
  ctx.beginPath();
  let pen = false;
  outer.forEach((p, i) => {
    const w = thick[i];
    if (w < 4) {
      pen = false;
      return;
    }
    const x = p.x + p.nx * w * 0.62;
    const y = p.y + p.ny * w * 0.62;
    if (!pen) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
    pen = true;
  });
  ctx.stroke();
  ctx.restore();
  // A thin bright lip on the inside edge.
  ctx.save();
  ctx.globalAlpha = 0.35;
  ctx.strokeStyle = pal.glow;
  ctx.lineWidth = 1;
  ctx.beginPath();
  pen = false;
  outer.forEach((p, i) => {
    const w = thick[i];
    if (w < 2) {
      pen = false;
      return;
    }
    const x = p.x + p.nx * w;
    const y = p.y + p.ny * w;
    if (!pen) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
    pen = true;
  });
  ctx.stroke();
  ctx.restore();
}
