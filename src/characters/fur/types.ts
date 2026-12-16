// The controller FluffyFigure drives (Sidekix's own fur renderer).
export type FluffyMood = "happy" | "sad" | "angry" | "surprised" | "sleepy" | "curious" | "excited" | "confused" | "shy" | "love";
export type GlowKind = "listening" | "talking";

export interface FluffyOptions {
  character?: string;
  theme?: "light" | "dark" | "auto" | "transparent";
  [key: string]: unknown;
}

export interface FluffyHooks {
  onMood?: (mood: string | null) => void;
  onCharacter?: (id: string) => void;
  /** Largest pixel ratio to draw at (at least 2 is always used). */
  maxDpr?: number;
  /** Kept for compatibility: only the shown character is ever built. */
  prebuild?: boolean;
  /** false: no drop-in on start. */
  drop?: boolean;
}

export interface FluffyDebug {
  /** `mood` is `{ name, t }` while a feeling plays; set `t` to loop part of it, or `mood` to null to end it. */
  state: { mood: { name: string; t: number; fired: number } | null; [key: string]: unknown };
  freeze(on: boolean): void;
  advance(seconds: number): void;
  finger(x: number, y: number, inside: boolean): void;
  pokeAt(x: number, y: number): boolean;
  frame(id?: string): Record<string, number>;
}

export interface FluffyController {
  ok: boolean;
  ready: Promise<void>;
  canvas: HTMLCanvasElement;
  readonly character: string;
  set(values: Record<string, unknown>): void;
  values(): Record<string, unknown>;
  express(mood: string): void;
  /** Curl into a fur ball (true) or pop back (false). Eased both ways. */
  ball(on: boolean): void;
  /** v0.8.32: a soft pulsing rim glow while listening (cool) or talking (warm); null turns it off. */
  glow(kind: GlowKind | null): void;
  /** v0.9.6: the spoken reply's loudness, 0..1, while talking; null when it stops. Smoothed inside. */
  voice?(level: number | null): void;
  hop(): void;
  wave(): void;
  spin(): void;
  poke(): void;
  choose(id: string): void;
  zoom: number;
  stills(size: { width: number; height: number }): Promise<Record<string, string>>;
  dispose(): void;
  debug: FluffyDebug;
}
