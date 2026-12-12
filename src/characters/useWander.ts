// What a walking companion does on its own while nothing else is going on: now and then it
// strolls along the bottom of the screen to a new spot, and after a while of quiet it sits
// down (the Monk meditates). Driven by one-shot timers only; nothing ticks at rest.

import { useEffect, useRef, useState } from "react";
import { cancelWalk, companionMotionOn, walkBy } from "../companion";
import type { StateName } from "./registry";

const SIT_AFTER_MS = 25_000;
const SIT_AFTER_WALK_MS = 8_000;
const WALK_MIN_MS = 90_000;
const WALK_MAX_MS = 240_000;

interface WanderInput {
  enabled: boolean;
  /** Something is happening (listening, thinking, talking, chat open, hidden...). */
  busy: boolean;
  /** Bumps on any pointer activity over the companion. */
  poke: number;
}

export function useWander({ enabled, busy, poke }: WanderInput) {
  const [behavior, setBehavior] = useState<"idle" | "walking" | "sitting">("idle");
  const [facing, setFacing] = useState<"left" | "right">("right");
  const timers = useRef<number[]>([]);

  useEffect(() => {
    const clear = () => {
      timers.current.forEach((timer) => window.clearTimeout(timer));
      timers.current = [];
    };
    clear();
    if (!enabled || busy) {
      cancelWalk();
      setBehavior("idle");
      return clear;
    }
    let alive = true;
    const later = (ms: number, run: () => void) => {
      timers.current.push(window.setTimeout(() => alive && run(), ms));
    };
    const scheduleWalk = () => {
      later(WALK_MIN_MS + Math.random() * (WALK_MAX_MS - WALK_MIN_MS), () => {
        if (!companionMotionOn()) return scheduleWalk();
        const distance = (150 + Math.random() * 300) * (Math.random() < 0.5 ? -1 : 1);
        setFacing(distance < 0 ? "left" : "right");
        setBehavior("walking");
        void walkBy(distance).then((walked) => {
          if (!alive) return;
          setBehavior("idle");
          if (walked) later(SIT_AFTER_WALK_MS, () => setBehavior("sitting"));
          scheduleWalk();
        });
      });
    };
    setBehavior("idle");
    later(SIT_AFTER_MS, () => setBehavior((current) => (current === "idle" ? "sitting" : current)));
    scheduleWalk();
    return () => {
      alive = false;
      clear();
    };
  }, [enabled, busy, poke]);

  const state: StateName = behavior === "walking" ? "walking" : behavior === "sitting" ? "sitting" : "idle";
  return { state, facing };
}
