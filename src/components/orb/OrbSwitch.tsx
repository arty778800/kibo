// OrbSwitch: Sidekix's own on/off switch (v0.8.34).
// A button with role="switch"; the thumb slides with a small overshoot and widens while pressed.
// Plain React and CSS (`.orb-switch` in styles.css). No third-party code.

import type { CSSProperties } from "react";

export interface OrbSwitchProps {
  checked?: boolean;
  onChange?: (checked: boolean) => void;
  id?: string;
  ariaLabel?: string;
  label?: string;
  disabled?: boolean;
  width?: number;
  height?: number;
  radius?: number;
  trackColor?: string;
  trackOnColor?: string;
  thumbColor?: string;
  thumbOnColor?: string;
  className?: string;
}

export default function OrbSwitch({
  checked = false,
  onChange,
  id,
  ariaLabel,
  label,
  disabled = false,
  width = 44,
  height = 24,
  radius,
  trackColor = "rgba(244, 241, 234, 0.16)",
  trackOnColor = "#3ee0c8",
  thumbColor = "#f4f1ea",
  thumbOnColor = "#10231f",
  className = "",
}: OrbSwitchProps) {
  const inset = Math.max(2, Math.round(height * 0.12));
  const thumb = height - inset * 2;
  const style = {
    "--sw-w": `${width}px`,
    "--sw-h": `${height}px`,
    "--sw-r": `${Math.min(radius ?? height / 2, height / 2)}px`,
    "--sw-inset": `${inset}px`,
    "--sw-thumb": `${thumb}px`,
    "--sw-travel": `${width - inset * 2 - thumb}px`,
    "--sw-track": trackColor,
    "--sw-track-on": trackOnColor,
    "--sw-knob": thumbColor || "#f4f1ea",
    "--sw-knob-on": thumbOnColor || thumbColor || "#10231f",
  } as CSSProperties;
  return (
    <button
      type="button"
      role="switch"
      id={id}
      aria-checked={checked}
      aria-label={ariaLabel ?? (label || undefined)}
      disabled={disabled}
      className={`orb-switch${checked ? " is-on" : ""}${className ? " " + className : ""}`}
      style={style}
      onClick={() => onChange?.(!checked)}
    >
      <span className="orb-switch-thumb" aria-hidden="true" />
    </button>
  );
}
