// The motion of Liquid Glass's GlassPopover (bilalgursen/liquid-glass, MIT),
// ported to plain React and CSS. These are the values from its `engine.ts`
// (MORPH, QUICK) with the overrides its popup lab lays on top (`tune.ts`).
// The physics is theirs: critically damped springs for the side that grows
// the most, a bouncier spring for the other side, and a calm spring that
// drives the corners, the frost and the focus of the content.

export interface Spring {
  x: number;
  v: number;
}

export interface SpringSpec {
  omega: number;
  zeta: number;
}

/** engine.ts `stepSpring`, unchanged. Returns true while still moving. */
export function stepSpring(s: Spring, target: number, { omega, zeta }: SpringSpec, dt: number): boolean {
  const d = s.x - target;
  if (zeta > 0.9995) {
    const b = s.v + omega * d;
    const e = Math.exp(-omega * dt);
    s.x = target + (d + b * dt) * e;
    s.v = (s.v - omega * b * dt) * e;
  } else {
    const wd = omega * Math.sqrt(1 - zeta * zeta);
    const b = (s.v + zeta * omega * d) / wd;
    const e = Math.exp(-zeta * omega * dt);
    const cos = Math.cos(wd * dt);
    const sin = Math.sin(wd * dt);
    const x = (d * cos + b * sin) * e;
    s.x = target + x;
    s.v = e * wd * (b * cos - d * sin) - zeta * omega * x;
  }
  const scale = Math.max(1, Math.abs(target));
  const settled = Math.abs(s.x - target) < 5e-4 * scale && Math.abs(s.v) < 0.005 * scale;
  if (settled) {
    s.x = target;
    s.v = 0;
  }
  return !settled;
}

/** MORPH, with tune.ts applied. */
export const MORPH = {
  /** The side that grows the most: critically damped, so it never rings. */
  main: { omega: 18, zeta: 1 } as SpringSpec,
  /** The other side follows with more bounce: it lands past the panel and comes back. */
  cross: { omega: 16, zeta: 0.58 } as SpringSpec,
  /** Corners, frost and the content's focus follow at this speed, no bounce. */
  calm: { omega: 12, zeta: 1 } as SpringSpec,
  /** Closing: one calm spring, no bounce, slowing as it lands (closeSoft). */
  close: { omega: 14, zeta: 1 } as SpringSpec,
  /** It stays round all the way until the calm follow is this far; its own corners come after. */
  cornersFrom: 0.3,
  /** The content is fully visible once the calm follow is this far. */
  contentFade: 0.75,
  /** The content starts this soft (CSS px of blur). */
  contentBlur: 5.5,
  /** Closing: the content is gone this long (seconds) after the close begins. */
  closeFade: 0.12,
  /** The options come in one after another, this far apart (seconds, GOOEY.itemsGap). */
  itemsGap: 0.06,
};

export type Tempo = "default" | "quick";

/** QUICK.morph: the same motion in less time (Emil Kowalski's timings): open in 250 ms, shut in 200. */
export const QUICK = { open: 3.4, close: 2.08 };

export const clamp = (v: number, lo = 0, hi = 1) => Math.max(lo, Math.min(hi, v));
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const smooth = (t: number) => {
  const x = clamp(t);
  return x * x * (3 - 2 * x);
};
