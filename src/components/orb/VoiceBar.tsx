// The message bar's surface, Sidekix's own (v0.8.34).
//
// VoiceSurface: a dark glass panel with a light wave along its bottom edge drawn on a 2D canvas.
// Voice-shaped from the real mic or speech level while listening or replying, a soft scanning
// glow while Grok thinks, and nothing at rest: the frame loop stops completely when idle, hidden
// or paused, and restarts on a state change.
// ShimmerText: a light sweep across a status label (CSS only).
// MicCluster: the mic button with the mute button sliding out beside it (CSS only).
// Written for Sidekix; no third-party code.

import { useEffect, useRef, type ReactNode } from "react";

export type VoiceState = "idle" | "listening" | "thinking" | "generating";

/** The wave's colours, left to right. */
const WAVE_STOPS = ["#3ee0c8", "#38bdf8", "#818cf8", "#c084fc", "#3ee0c8"];

interface VoiceSurfaceProps {
  state: VoiceState;
  /** 0..1, or null when there is no live audio. */
  level: number | null;
  waveHeight?: number;
  paused?: boolean;
  className?: string;
  contentClassName?: string;
  children?: ReactNode;
}

export function VoiceSurface({
  state,
  level,
  waveHeight = 46,
  paused = false,
  className = "",
  contentClassName = "",
  children,
}: VoiceSurfaceProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const live = useRef({ state, level: level ?? 0, paused });
  live.current = { state, level: level ?? 0, paused };
  const kick = useRef<() => void>(() => undefined);

  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    let frame = 0;
    let running = false;
    let last = performance.now();
    let t = 0;
    let amp = 0;
    let fade = 0;
    let lvl = 0;

    const size = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const w = Math.max(1, Math.round(canvas.offsetWidth * dpr));
      const h = Math.max(1, Math.round(canvas.offsetHeight * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
      return dpr;
    };

    const draw = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const l = live.current;
      const active = l.state !== "idle" && !l.paused && !document.hidden;
      fade += ((active ? 1 : 0) - fade) * (1 - Math.exp(-dt * 7));
      lvl += (l.level - lvl) * (1 - Math.exp(-dt * 16));
      const wantAmp = l.state === "listening" || l.state === "generating" ? 0.18 + lvl * 0.82 : 0;
      amp += (wantAmp - amp) * (1 - Math.exp(-dt * 8));
      t += dt;
      const dpr = size();
      const W = canvas.width;
      const H = canvas.height;
      ctx.clearRect(0, 0, W, H);
      if (fade > 0.01) {
        const grad = ctx.createLinearGradient(0, 0, W, 0);
        WAVE_STOPS.forEach((c, i) => grad.addColorStop(i / (WAVE_STOPS.length - 1), c));
        ctx.globalCompositeOperation = "lighter";
        if (l.state === "thinking" || amp < 0.05) {
          // A soft glow sweeping along the bottom edge.
          const x = ((Math.sin(t * 1.6) + 1) / 2) * W;
          const glow = ctx.createRadialGradient(x, H, 0, x, H, W * 0.35);
          glow.addColorStop(0, `rgba(125, 211, 252, ${0.45 * fade})`);
          glow.addColorStop(1, "rgba(125, 211, 252, 0)");
          ctx.fillStyle = glow;
          ctx.fillRect(0, 0, W, H);
        }
        if (amp > 0.01) {
          for (let layer = 0; layer < 3; layer++) {
            const k = 1 - layer * 0.28;
            ctx.beginPath();
            const base = H - 2 * dpr;
            const steps = 64;
            for (let i = 0; i <= steps; i++) {
              const u = i / steps;
              const env = Math.sin(Math.PI * u);
              const y =
                base -
                env *
                  amp *
                  (H * 0.62) *
                  k *
                  (0.55 + 0.45 * Math.sin(u * (7 + layer * 3) + t * (3.2 + layer) + layer * 2.1)) *
                  (0.75 + 0.25 * Math.sin(u * 19 - t * 5 + layer));
              if (i === 0) ctx.moveTo(0, y);
              else ctx.lineTo(u * W, y);
            }
            ctx.lineTo(W, H);
            ctx.lineTo(0, H);
            ctx.closePath();
            ctx.globalAlpha = fade * (0.22 - layer * 0.05);
            ctx.fillStyle = grad;
            ctx.fill();
            ctx.globalAlpha = fade * (0.85 - layer * 0.25);
            ctx.strokeStyle = grad;
            ctx.lineWidth = (1.6 - layer * 0.4) * dpr;
            ctx.stroke();
          }
        }
        ctx.globalAlpha = 1;
        ctx.globalCompositeOperation = "source-over";
      }
      if (active || fade > 0.01) {
        frame = requestAnimationFrame(draw);
      } else {
        running = false;
        ctx.clearRect(0, 0, W, H);
      }
    };

    const start = () => {
      if (running) return;
      if (live.current.state === "idle" || live.current.paused || document.hidden) return;
      running = true;
      last = performance.now();
      frame = requestAnimationFrame(draw);
    };
    kick.current = start;
    const onVisible = () => start();
    document.addEventListener("visibilitychange", onVisible);
    start();
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, []);

  useEffect(() => kick.current(), [state, paused]);

  return (
    <div className={`voice-surface${className ? " " + className : ""}`}>
      <div className="voice-surface-wave" aria-hidden="true">
        <canvas ref={canvasRef} style={{ height: waveHeight }} />
      </div>
      <div className={`voice-surface-content${contentClassName ? " " + contentClassName : ""}`}>{children}</div>
    </div>
  );
}

export function ShimmerText({ children }: { children: ReactNode }) {
  return <span className="orb-shimmer">{children}</span>;
}

interface MicClusterProps {
  expanded: boolean;
  primaryLabel: string;
  secondaryLabel: string;
  primaryIcon: ReactNode;
  secondaryIcon: ReactNode;
  onPrimaryClick: () => void;
  onSecondaryClick: () => void;
}

export function MicCluster({
  expanded,
  primaryLabel,
  secondaryLabel,
  primaryIcon,
  secondaryIcon,
  onPrimaryClick,
  onSecondaryClick,
}: MicClusterProps) {
  return (
    <span className={`mic-cluster${expanded ? " is-open" : ""}`}>
      <button
        type="button"
        className="orb-plain cmp-icon mic-cluster-sub"
        aria-label={secondaryLabel}
        title={secondaryLabel}
        tabIndex={expanded ? 0 : -1}
        onClick={onSecondaryClick}
      >
        {secondaryIcon}
      </button>
      <button type="button" className="orb-plain cmp-icon mic-cluster-main" aria-label={primaryLabel} title={primaryLabel} onClick={onPrimaryClick}>
        {primaryIcon}
      </button>
    </span>
  );
}
