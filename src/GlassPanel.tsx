// The chat panel as a Liquid Glass popover. The orb is the trigger: the panel
// starts as a glass circle the size of the orb, right where the orb is, and
// grows into the full panel on springs (a little past on the cross side, then
// settled). The corners go from round to the panel's own as it settles, and
// the content comes into focus after the shape mostly has. Closing plays it
// back: the content goes first, then the glass slides into the orb.
//
// The window is already its full size when this mounts (Rust grows it first,
// keeping the orb on the same pixel) and shrinks only after `onFolded`, so
// nothing jumps. The loop only runs while the glass is moving.

import { useLayoutEffect, useRef, type ReactNode } from "react";
import { MORPH, QUICK, clamp, lerp, smooth, stepSpring, type Spring, type Tempo } from "./popover";

interface GlassPanelProps {
  closing: boolean;
  onFolded: () => void;
  tempo?: Tempo;
  label?: string;
  children: ReactNode;
}

const ORB_DIAMETER = 84;
/** How far the bouncy side may overshoot the window's margin, CSS px. */
const MAX_PAST = 6;
const FINAL_RADIUS = 22;

const spring = (x = 0): Spring => ({ x, v: 0 });

export function GlassPanel({ closing, onFolded, tempo = "default", label, children }: GlassPanelProps) {
  const rootRef = useRef<HTMLElement>(null);
  const glassRef = useRef<HTMLDivElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  const st = useRef({
    px: spring(),
    py: spring(),
    c: spring(),
    closeT: 0,
    raf: 0,
    last: 0,
    folded: false,
    closing: false,
  });
  const foldedRef = useRef(onFolded);
  foldedRef.current = onFolded;
  const tempoRef = useRef(tempo);
  tempoRef.current = tempo;
  const closingProp = useRef(closing);
  closingProp.current = closing;

  useLayoutEffect(() => {
    const root = rootRef.current;
    const glass = glassRef.current;
    const body = bodyRef.current;
    if (!root || !glass || !body) return;
    const s = st.current;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

    const geometry = () => {
      const W = root.clientWidth;
      const H = root.clientHeight;
      const rr = root.getBoundingClientRect();
      const slot = document.querySelector(".orb-slot")?.getBoundingClientRect();
      const cx = slot ? slot.left + slot.width / 2 - rr.left : W / 2;
      const cy = slot ? slot.top + slot.height / 2 - rr.top : -48;
      return { W, H, cx, cy };
    };

    const settledStyle = () => {
      glass.style.cssText = "";
      glass.style.opacity = "1";
      body.style.clipPath = "";
      body.style.opacity = "1";
      body.style.filter = "";
      body.style.transform = "";
      body.style.pointerEvents = "";
    };

    const paint = () => {
      const { W, H, cx, cy } = geometry();
      const half = ORB_DIAMETER / 2;
      const dxs = W - ORB_DIAMETER;
      const dys = H - ORB_DIAMETER;
      const pastX = dxs > 0 ? MAX_PAST / dxs : 0;
      const pastY = dys > 0 ? MAX_PAST / dys : 0;
      const px = clamp(s.px.x, 0, 1 + pastX);
      const py = clamp(s.py.x, 0, 1 + pastY);
      const l = lerp(cx - half, 0, px);
      const r = lerp(cx + half, W, px);
      const t = lerp(cy - half, 0, py);
      const b = lerp(cy + half, H, py);
      const w = Math.max(1, r - l);
      const h = Math.max(1, b - t);
      const c = clamp(s.c.x);
      const corner = smooth((c - MORPH.cornersFrom) / (1 - MORPH.cornersFrom));
      const radius = Math.min(lerp(Math.min(w, h) / 2, FINAL_RADIUS, corner), Math.min(w, h) / 2);

      glass.style.left = `${l.toFixed(2)}px`;
      glass.style.top = `${t.toFixed(2)}px`;
      glass.style.width = `${w.toFixed(2)}px`;
      glass.style.height = `${h.toFixed(2)}px`;
      glass.style.right = "auto";
      glass.style.bottom = "auto";
      glass.style.borderRadius = `${radius.toFixed(2)}px`;
      glass.style.opacity = c > 0.002 || px > 0.002 ? "1" : "0";

      let alpha = smooth((c - 0.35) / (MORPH.contentFade - 0.35));
      if (s.closing) alpha = Math.min(alpha, clamp(1 - s.closeT / MORPH.closeFade));
      body.style.opacity = alpha.toFixed(3);
      const blur = MORPH.contentBlur * (1 - alpha);
      body.style.filter = blur > 0.05 ? `blur(${blur.toFixed(2)}px)` : "";
      body.style.transform = `scale(${lerp(0.9, 1, smooth(c)).toFixed(4)})`;
      body.style.transformOrigin = `${cx.toFixed(1)}px ${cy.toFixed(1)}px`;
      body.style.clipPath = `inset(${t.toFixed(2)}px ${(W - r).toFixed(2)}px ${(H - b).toFixed(2)}px ${l.toFixed(2)}px round ${radius.toFixed(2)}px)`;
      body.style.pointerEvents = alpha > 0.9 && !s.closing ? "" : "none";
    };

    const tick = (now: number) => {
      const dt = Math.min(0.033, Math.max(0.001, (now - (s.last || now)) / 1000));
      s.last = now;
      const { W, H } = geometry();
      const pace = tempoRef.current === "quick" ? (s.closing ? QUICK.close : QUICK.open) : 1;
      const h = dt * pace;
      const target = s.closing ? 0 : 1;
      let moving: boolean;
      if (s.closing) {
        s.closeT += dt;
        const a = stepSpring(s.px, 0, MORPH.close, h);
        const b = stepSpring(s.py, 0, MORPH.close, h);
        const c = stepSpring(s.c, 0, MORPH.close, h);
        moving = a || b || c;
      } else {
        // The side that grows the most is critically damped; the other bounces.
        const widthLeads = W - ORB_DIAMETER >= H - ORB_DIAMETER;
        const a = stepSpring(s.px, target, widthLeads ? MORPH.main : MORPH.cross, h);
        const b = stepSpring(s.py, target, widthLeads ? MORPH.cross : MORPH.main, h);
        const c = stepSpring(s.c, target, MORPH.calm, h);
        moving = a || b || c;
      }
      if (moving) {
        paint();
        s.raf = requestAnimationFrame(tick);
        return;
      }
      s.raf = 0;
      s.last = 0;
      if (s.closing) {
        glass.style.opacity = "0";
        body.style.opacity = "0";
        body.style.pointerEvents = "none";
        if (!s.folded) {
          s.folded = true;
          foldedRef.current();
        }
      } else {
        settledStyle();
      }
    };

    const run = () => {
      if (!s.raf) {
        s.last = 0;
        s.raf = requestAnimationFrame(tick);
      }
    };

    const sync = () => {
      const want = closingProp.current;
      if (want === s.closing && s.raf === 0 && s.folded === false && !want) return;
      if (want && !s.closing) {
        s.closing = true;
        s.closeT = 0;
        s.folded = false;
        if (reduce) {
          s.folded = true;
          s.px.x = s.py.x = s.c.x = 0;
          paint();
          glass.style.opacity = "0";
          body.style.opacity = "0";
          foldedRef.current();
          return;
        }
        run();
      } else if (!want && s.closing) {
        // Opened again before it finished folding: carry on from where it is.
        s.closing = false;
        s.folded = false;
        run();
      }
    };
    syncRef.current = sync;

    if (reduce) {
      s.px.x = s.py.x = s.c.x = 1;
      settledStyle();
    } else {
      // First frame is the seed: a circle on the orb, content not yet visible.
      paint();
      run();
    }

    const resize = new ResizeObserver(() => {
      if (!s.raf && !s.closing) settledStyle();
    });
    resize.observe(root);

    return () => {
      cancelAnimationFrame(s.raf);
      s.raf = 0;
      resize.disconnect();
    };
  }, []);

  const syncRef = useRef<() => void>(() => undefined);
  useLayoutEffect(() => {
    syncRef.current();
  }, [closing]);

  return (
    <section className="panel" ref={rootRef} aria-label={label ?? "Chat with Grok"}>
      <div className="panel-glass" ref={glassRef} aria-hidden="true" />
      <div className="panel-body" ref={bodyRef}>
        {children}
      </div>
    </section>
  );
}
