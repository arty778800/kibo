// Feelings and gestures for Sidekix's companions: each is a function of time that returns pose values.
import { smoothstep } from "./math";

export interface Pose {
  eyeTop: number;
  eyeBottom: number;
  eyeSlant: number;
  eyeCurve: number;
  eyeScale: number;
  lookX: number;
  lookY: number;
  blush: number;
  furLen: number;
  furGrav: number;
  furMess: number;
  dy: number;
  squash: number;
  pitch: number;
  roll: number;
  yaw: number;
  shake: number;
  earOut: number;
  earBack: number;
  armL: number;
  armR: number;
  mouthW: number;
  mouthH: number;
}

/** 0 smile, 1 frown, 2 o, 3 flat, 4 wavy, 5 open smile */
export type Mouth = 0 | 1 | 2 | 3 | 4 | 5;
export type Fx = "sparkle" | "tear" | "anger" | "bang" | "zzz" | "question" | "heart";

export const REST: Pose = {
  eyeTop: 1, eyeBottom: -1, eyeSlant: 0, eyeCurve: 0, eyeScale: 1, lookX: 0, lookY: 0, blush: 1,
  furLen: 1, furGrav: 1, furMess: 0, dy: 0, squash: 0, pitch: 0, roll: 0, yaw: 0, shake: 0,
  earOut: 0, earBack: 0, armL: 0, armR: 0, mouthW: 0.07, mouthH: 0.03,
};
export const POSE_KEYS = Object.keys(REST) as (keyof Pose)[];

export interface Mood {
  dur: number;
  /** Fur-tip colour this feeling shifts toward (sRGB 0..1). */
  tint: [number, number, number];
  fx: [number, Fx][];
  mouth: (t: number) => Mouth;
  pose: (t: number) => Partial<Pose>;
}

const win = (t: number, a: number, b: number) => smoothstep(a - 0.2, a, t) * (1 - smoothstep(b, b + 0.3, t));
const bounce = (t: number, period: number) => Math.abs(Math.sin((t * Math.PI) / period));

export const MOODS: Record<string, Mood> = {
  happy: {
    dur: 3.6,
    tint: [1, 0.74, 0.26],
    fx: [[0.05, "sparkle"], [1.2, "sparkle"], [2.4, "sparkle"]],
    mouth: () => 5,
    pose: (t) => {
      const w = win(t, 0.3, 3.0);
      const b = bounce(t, 0.45);
      return {
        eyeCurve: 1, eyeScale: 1.05, blush: 1.8, furLen: 1.06, dy: 0.07 * b * w, squash: (0.05 * b - 0.025) * w,
        roll: 0.12 * Math.sin(t * 5.2), armL: 0.7 + 0.45 * Math.sin(t * 12), armR: 0.7 + 0.45 * Math.sin(t * 12 + Math.PI),
        earOut: 0.14 * Math.sin(t * 10), mouthW: 0.11, mouthH: 0.075 + 0.012 * Math.sin(t * 16),
      };
    },
  },
  sad: {
    dur: 4.6,
    tint: [0.33, 0.55, 1],
    fx: [[0.7, "tear"], [2.3, "tear"]],
    mouth: () => 1,
    pose: () => ({
      eyeTop: 0.3, eyeSlant: -0.45, lookY: -0.35, blush: 0.5, furGrav: 2, furLen: 0.95, dy: -0.02, squash: 0.04,
      pitch: 0.12, earBack: 0.55, earOut: -0.3, armL: -0.25, armR: -0.25, mouthW: 0.07, mouthH: 0.035,
    }),
  },
  angry: {
    dur: 3.6,
    tint: [1, 0.26, 0.16],
    fx: [[0.15, "anger"], [1.5, "anger"]],
    mouth: () => 4,
    pose: (t) => ({
      eyeTop: 0.45, eyeSlant: 0.6, furMess: 1, furLen: 1.15, shake: 0.025 * win(t, 0.3, 1.6), squash: -0.04,
      earOut: 0.35, earBack: 0.3, armL: 0.35, armR: 0.35, blush: 0.3, mouthW: 0.08, mouthH: 0.03,
    }),
  },
  surprised: {
    dur: 3.2,
    tint: [0.5, 0.92, 1],
    fx: [[0.05, "bang"]],
    mouth: () => 2,
    pose: (t) => ({
      dy: 0.12 * Math.exp(-(((t - 0.18) / 0.12) ** 2)), eyeScale: 1.35, lookY: 0.1, furLen: 1.3, earBack: -0.25,
      earOut: -0.12, armL: 1, armR: 1, squash: -0.06 * win(t, 0.1, 2.6), mouthW: 0.045, mouthH: 0.06,
    }),
  },
  sleepy: {
    dur: 5.4,
    tint: [0.56, 0.48, 0.96],
    fx: [[1.8, "zzz"], [2.7, "zzz"], [3.6, "zzz"], [4.5, "zzz"]],
    mouth: (t) => (t > 1 && t < 2.1 ? 2 : 3),
    pose: (t) => {
      const c = smoothstep(0.3, 1.6, t);
      const yawn = t > 1 && t < 2.1;
      return {
        eyeTop: 1 - 1.9 * c, eyeSlant: -0.15, pitch: 0.14 * c + 0.05 * Math.sin(t * 1.6), furGrav: 1.6, earBack: 0.45 * c,
        earOut: -0.2 * c, armL: -0.15, armR: -0.15, squash: 0.05 * c, mouthW: 0.05, mouthH: yawn ? 0.09 : 0.01,
      };
    },
  },
  curious: {
    dur: 3.8,
    tint: [0.28, 0.95, 0.84],
    fx: [[0.3, "question"]],
    mouth: () => 2,
    pose: (t) => ({
      roll: 0.24 * win(t, 0.3, 3.3), lookX: 0.55, lookY: 0.25, eyeScale: 1.15, earOut: 0.08 * Math.sin(t * 7),
      earBack: -0.15, yaw: 0.15, mouthW: 0.04, mouthH: 0.045,
    }),
  },
  excited: {
    dur: 3.6,
    tint: [1, 0.4, 0.56],
    fx: [[0.05, "sparkle"], [0.6, "sparkle"], [1.2, "sparkle"], [1.8, "sparkle"], [2.4, "sparkle"]],
    mouth: () => 5,
    pose: (t) => {
      const w = win(t, 0.2, 3.0);
      const b = bounce(t, 0.32);
      return {
        dy: 0.12 * b * w, squash: (0.07 * b - 0.035) * w, eyeScale: 1.25, armL: 1.2 + 0.45 * Math.sin(t * 18),
        armR: 1.2 + 0.45 * Math.sin(t * 18 + Math.PI), furLen: 1.2, blush: 1.5, earOut: 0.18 * Math.sin(t * 14),
        mouthW: 0.12, mouthH: 0.09,
      };
    },
  },
  confused: {
    dur: 4,
    tint: [0.72, 0.46, 1],
    fx: [[0.25, "question"], [1.9, "question"]],
    mouth: () => 4,
    pose: (t) => {
      const w = win(t, 0.3, 3.5);
      return {
        roll: 0.2 * Math.sin(t * 2.2) * w, lookX: 0.4 * Math.sin(t * 1.7), lookY: 0.15, eyeSlant: 0.25 * Math.sin(t * 2.2),
        earOut: 0.15 * Math.sin(t * 2.2 + 1), earBack: 0.1, mouthW: 0.07, mouthH: 0.03,
      };
    },
  },
  shy: {
    dur: 4.4,
    tint: [1, 0.55, 0.72],
    fx: [],
    mouth: () => 0,
    pose: () => ({
      lookX: -0.55, lookY: -0.4, blush: 2.6, eyeTop: 0.55, roll: -0.12, yaw: -0.3, squash: 0.05, armL: 0.55, armR: 0.55,
      earBack: 0.35, mouthW: 0.04, mouthH: 0.02,
    }),
  },
  love: {
    dur: 4.6,
    tint: [1, 0.36, 0.62],
    fx: [[0.2, "heart"], [0.8, "heart"], [1.4, "heart"], [2, "heart"], [2.6, "heart"], [3.2, "heart"]],
    mouth: () => 0,
    pose: (t) => ({
      eyeCurve: 1, blush: 2.2, roll: 0.1 * Math.sin(t * 3), dy: 0.04 * bounce(t, 0.6), armL: 0.5, armR: 0.5,
      earOut: 0.1 * Math.sin(t * 6), mouthW: 0.08, mouthH: 0.05,
    }),
  },
};

export const MOOD_NAMES = Object.keys(MOODS);

export interface Gesture {
  dur: number;
  /** Values added to the pose. */
  add: (t: number) => Partial<Pose>;
}

const easeInOut = (x: number) => (x < 0.5 ? 2 * x * x : 1 - (-2 * x + 2) ** 2 / 2);

export const GESTURES: Record<string, Gesture> = {
  wave: {
    dur: 1.9,
    add: (t) => {
      const e = win(t, 0.15, 1.5);
      return { armR: 1.7 * e + 0.35 * Math.sin(t * 13) * e, roll: -0.06 * e, eyeCurve: 0.6 * e };
    },
  },
  hop: {
    dur: 1,
    add: (t) => {
      if (t < 0.15) return { squash: 0.12 * Math.sin((t / 0.15) * (Math.PI / 2)) };
      if (t < 0.7) return { dy: 0.28 * Math.sin((Math.PI * (t - 0.15)) / 0.55), squash: -0.06 };
      return { squash: 0.1 * Math.exp(-(t - 0.7) * 10) * Math.cos((t - 0.7) * 30) };
    },
  },
  spin: {
    dur: 1.4,
    add: (t) => {
      const x = Math.min(1, t / 1.2);
      return { yaw: 2 * Math.PI * easeInOut(x), dy: 0.1 * Math.sin(Math.PI * x) };
    },
  },
  poke: {
    dur: 0.8,
    add: (t) => ({ squash: 0.14 * Math.exp(-t * 5) * Math.cos(t * 22), eyeTop: t < 0.35 ? -1.6 : 0 }),
  },
};
