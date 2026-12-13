// Sidekix's own spring motion for the document tray (rewritten from scratch in v0.8.35).
//
// A damped harmonic oscillator, evaluated in closed form rather than integrated step by step:
// for a state (offset from the target, velocity) and an elapsed time, the exact solution of
//   x'' + 2 * zeta * omega * x' + omega^2 * x = 0
// is written down directly. That makes the motion frame-rate independent and stable for any
// time step, and lets a spring report by itself when it has come to rest.
//
// Springs are described by two intuitive numbers:
//   response: seconds for the motion to cover most of the distance (smaller = snappier)
//   bounce:   0 is critically damped (no overshoot), up to just under 1 is loose and springy,
//             below 0 is overdamped (slower, no overshoot).
// With prefers-reduced-motion, every spring is critically damped so nothing bounces.

export interface Spring {
  /** Current value. */
  value: number;
  /** Current velocity, units per second. */
  speed: number;
  /** Where the spring is heading. */
  goal: number;
  /** Angular frequency, radians per second. */
  omega: number;
  /** Damping ratio. */
  zeta: number;
  /** Rest tolerance for the value. */
  tol: number;
}

const calmMotion = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

export function makeSpring(value: number, response: number, bounce: number, tol = 0.001): Spring {
  const omega = (2 * Math.PI) / Math.max(response, 0.01);
  const zeta = calmMotion ? 1 : Math.max(0.05, 1 - bounce);
  return { value, speed: 0, goal: value, omega, zeta, tol };
}

/** Advance one spring by `dt` seconds using the analytic solution. */
export function advance(s: Spring, dt: number): void {
  if (dt <= 0) return;
  const { omega, zeta } = s;
  const offset = s.value - s.goal;
  const v0 = s.speed;
  if (zeta < 1 - 1e-6) {
    // Under-damped: a decaying oscillation.
    const wd = omega * Math.sqrt(1 - zeta * zeta);
    const decay = Math.exp(-zeta * omega * dt);
    const cos = Math.cos(wd * dt);
    const sin = Math.sin(wd * dt);
    const b = (v0 + zeta * omega * offset) / wd;
    s.value = s.goal + decay * (offset * cos + b * sin);
    s.speed = decay * (v0 * cos - (zeta * omega * b + wd * offset) * sin);
  } else if (zeta > 1 + 1e-6) {
    // Over-damped: two real exponential decays.
    const root = omega * Math.sqrt(zeta * zeta - 1);
    const r1 = -zeta * omega + root;
    const r2 = -zeta * omega - root;
    const c2 = (v0 - r1 * offset) / (r2 - r1);
    const c1 = offset - c2;
    const e1 = c1 * Math.exp(r1 * dt);
    const e2 = c2 * Math.exp(r2 * dt);
    s.value = s.goal + e1 + e2;
    s.speed = r1 * e1 + r2 * e2;
  } else {
    // Critically damped.
    const decay = Math.exp(-omega * dt);
    const b = v0 + omega * offset;
    s.value = s.goal + decay * (offset + b * dt);
    s.speed = decay * (v0 - omega * b * dt);
  }
}

/** Snap a spring that is close enough and slow enough onto its goal. True once it rests. */
export function atRest(s: Spring): boolean {
  const near = Math.abs(s.value - s.goal) <= s.tol;
  const slow = Math.abs(s.speed) <= Math.max(s.tol * 60, s.omega * s.tol * 4);
  if (near && slow) {
    s.value = s.goal;
    s.speed = 0;
    return true;
  }
  return false;
}

/**
 * Drives a requestAnimationFrame loop only while something is moving. `tick` receives the
 * elapsed seconds and returns true while it wants more frames.
 */
export class FrameDriver {
  private handle = 0;
  private previous = 0;

  constructor(private tick: (dt: number) => boolean) {}

  get running(): boolean {
    return this.handle !== 0;
  }

  wake(): void {
    if (this.handle) return;
    this.previous = performance.now();
    this.handle = requestAnimationFrame(this.onFrame);
  }

  halt(): void {
    if (this.handle) cancelAnimationFrame(this.handle);
    this.handle = 0;
  }

  private onFrame = (now: number): void => {
    // Clamp long gaps (a hidden window, a stalled frame) so motion never jumps wildly.
    const dt = Math.min(Math.max((now - this.previous) / 1000, 0), 1 / 20);
    this.previous = now;
    this.handle = this.tick(dt) ? requestAnimationFrame(this.onFrame) : 0;
  };
}
