// A procedural 2D companion from Avatar Lab (avatars.bible-strong.app), drawn by the MIT
// licensed @bible-strong/avatar-web renderer as inline SVG. Sidekix's states pick the avatar's
// states; the avatar's own idle loop does the rest.
//
// CPU: the renderer runs a frame loop only while the avatar moves. While Sidekix is idle it is
// told to settle after a few seconds (the loop stops, eyes open), and a slow timer wakes it
// for a moment now and then, so the idle cost is close to zero. Hidden, tucked away for a
// fullscreen app, or reduced motion: paused.

import { useEffect, useRef } from "react";
import { createAvatar, type AvatarController } from "@bible-strong/avatar-web";
import { entryFor, type Character, type StateName } from "./registry";

/** Must match layout.rs / companion.ts: the window width and where the feet rest in it. */
const WINDOW = 192;
const FOOT = 158;
/** Idle: freeze the pose this long after the last request, and wake it this often. */
const SETTLE_MS = 5000;
const WAKE_EVERY_MS = 22000;

/** Sidekix state to avatar state (Avatar Lab's shared catalogue). A manifest can override one. */
const AVATAR_STATE: Record<StateName, string> = {
  startup: "waking",
  idle: "idle",
  listening: "listening",
  thinking: "thinking",
  talking: "streaming",
  walking: "idle",
  sitting: "idle",
};

function resting(state: StateName) {
  return state === "idle" || state === "startup" || state === "walking" || state === "sitting";
}

export function AvatarFigure({
  character,
  state,
  running,
  error,
}: {
  character: Character;
  state: StateName;
  running: boolean;
  error: boolean;
}) {
  const host = useRef<HTMLDivElement>(null);
  const avatar = useRef<AvatarController | null>(null);
  const prev = useRef<StateName>(state);
  const size = character.avatarSize ?? 120;
  // Where the body's bottom edge sits in the square, 0..1 from the top (measured per character).
  const foot = character.footY ?? 0.92;

  const target = (s: StateName, failed: boolean, before: StateName) => {
    if (failed) return "failed";
    if (s === "idle" && (before === "thinking" || before === "talking")) return "finished";
    return entryFor(character, s).avatarState ?? AVATAR_STATE[s];
  };

  // Mount once per character and size.
  useEffect(() => {
    const el = host.current;
    if (!el || !character.avatarData) return;
    const first = target(state, error, state);
    const a = createAvatar(el, {
      character: character.avatarData as never,
      state: first,
      size,
      ariaLabel: character.name,
      paused: !running,
      settleAfterMs: resting(state) ? SETTLE_MS : 0,
    });
    avatar.current = a;
    prev.current = state;
    return () => {
      a.destroy();
      avatar.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [character.id, size]);

  // Follow Sidekix's state.
  useEffect(() => {
    const a = avatar.current;
    if (!a) return;
    const before = prev.current;
    prev.current = state;
    a.setSettleAfterMs(resting(state) && !error ? SETTLE_MS : 0);
    a.setState(target(state, error, before));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [state, error]);

  // Pause with the window.
  useEffect(() => {
    const a = avatar.current;
    if (!a) return;
    if (running) a.resume();
    else a.pause();
  }, [running]);

  // While resting, wake the avatar briefly now and then so it blinks and looks around.
  useEffect(() => {
    if (!running || !resting(state)) return;
    const timer = window.setInterval(() => avatar.current?.setState("idle"), WAKE_EVERY_MS);
    return () => window.clearInterval(timer);
  }, [running, state]);

  return (
    <div
      ref={host}
      className="char-avatar"
      aria-hidden="true"
      style={{ width: size, height: size, left: (WINDOW - size) / 2, top: FOOT - foot * size }}
    />
  );
}
