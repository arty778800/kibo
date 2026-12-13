// OrbitDots: a tiny "working" indicator, Sidekix's own (v0.8.34).
// Eight dots in a 3x3 ring light up one after another. Pure CSS animation (`.orb-orbit` in styles.css).

import type { CSSProperties } from "react";

/** Ring order of the 3x3 cells; the centre stays empty. */
const ORDER = [0, 1, 2, 7, -1, 3, 6, 5, 4];

export interface OrbitDotsProps {
  color?: string;
  glowColor?: string;
  cellSize?: number;
  gap?: number;
  label?: string;
  className?: string;
}

export default function OrbitDots({
  color = "currentColor",
  glowColor = "transparent",
  cellSize = 4,
  gap = 1.5,
  label = "Working",
  className = "",
}: OrbitDotsProps) {
  const style = {
    "--od-color": color,
    "--od-glow": glowColor,
    "--od-size": `${cellSize}px`,
    "--od-gap": `${gap}px`,
  } as CSSProperties;
  return (
    <span className={`orb-orbit${className ? " " + className : ""}`} style={style} role="status" aria-label={label || undefined}>
      {ORDER.map((step, index) => (
        <i key={index} className={step < 0 ? "is-empty" : undefined} style={step < 0 ? undefined : ({ "--od-step": step } as CSSProperties)} />
      ))}
    </span>
  );
}
