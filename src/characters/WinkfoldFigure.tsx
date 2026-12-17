// Winkfold animated SVG companions (@winkfold/avatars by Aditya, MIT license).
// Each skin renders a crisp animated SVG avatar inside the 192 px orb window, with cursor
// eye-tracking / face-tilt on pointer-tracking packs (blocks, doodles, bloom, pixels, stamps, blots)
// and live state-driven reactions (delight, curious, sleepy) on profiles characters.

import { useEffect, useRef, useState } from "react";
import { Avatar, type AvatarShape, type ProfileReaction } from "@winkfold/avatars";
import "@winkfold/avatars/styles.css";
import { entryFor, type Character, type StateName } from "./registry";

const WINDOW = 192;
const FOOT = 158;
const POINTER_PACKS = new Set(["blocks", "doodles", "bloom", "stamps", "pixels", "blots"]);
const CLICK_REACTIONS: readonly ProfileReaction[] = ["delight", "curious", "sleepy"];

function packOf(avatarId: string | undefined): string {
  return avatarId?.split("/")[0] ?? "";
}

/** Drive @winkfold/avatars CSS custom properties from window-level pointer events while keeping .char-stage pointer-events: none. */
function trackPointer(el: SVGSVGElement, pack: string, clientX: number, clientY: number) {
  const box = el.getBoundingClientRect();
  if (box.width <= 0 || box.height <= 0) return;
  const nx = Math.max(-1, Math.min(1, ((clientX - box.left) / box.width - 0.5) * 2));
  const ny = Math.max(-1, Math.min(1, ((clientY - box.top) / box.height - 0.5) * 2));
  if (!el.hasAttribute("data-wf-tracking")) el.setAttribute("data-wf-tracking", "true");
  if (pack === "blocks") {
    el.style.setProperty("--wf-eye-x", `${(nx * 7.5).toFixed(2)}px`);
    el.style.setProperty("--wf-eye-y", `${(ny * 6.5).toFixed(2)}px`);
  } else if (pack === "stamps") {
    el.style.setProperty("--wf-gx", `${Math.round(nx) * 4}px`);
    el.style.setProperty("--wf-gy", `${Math.round(ny * 0.75) * 4}px`);
  } else if (pack === "pixels") {
    el.style.setProperty("--wf-shift-x", `${(nx * 4.0).toFixed(2)}px`);
    el.style.setProperty("--wf-shift-y", `${(ny * 3.0).toFixed(2)}px`);
    el.style.setProperty("--wf-tilt", `${(nx * 4.5).toFixed(2)}deg`);
  } else {
    el.style.setProperty("--wf-shift-x", `${(nx * 2.4).toFixed(2)}px`);
    el.style.setProperty("--wf-shift-y", `${(ny * 2.0).toFixed(2)}px`);
    el.style.setProperty("--wf-tilt", `${(nx * 5.5).toFixed(2)}deg`);
  }
}

function resetPointer(el: SVGSVGElement) {
  el.removeAttribute("data-wf-tracking");
  el.style.removeProperty("--wf-eye-x");
  el.style.removeProperty("--wf-eye-y");
  el.style.removeProperty("--wf-gx");
  el.style.removeProperty("--wf-gy");
  el.style.removeProperty("--wf-shift-x");
  el.style.removeProperty("--wf-shift-y");
  el.style.removeProperty("--wf-tilt");
}

export function WinkfoldFigure({
  character,
  state,
  running,
  still,
  error,
}: {
  character: Character;
  state: StateName;
  running: boolean;
  still: boolean;
  error: boolean;
}) {
  const boxRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const live = useRef({ state, error, running, still });
  live.current = { state, error, running, still };
  const prevState = useRef<StateName>(state);

  const [popping, setPopping] = useState(false);
  const [pulseReaction, setPulseReaction] = useState<ProfileReaction | null>(null);
  const reactionIdx = useRef(0);

  const size = character.winkfoldSize ?? 124;
  const foot = character.footY ?? 0.94;
  const shape = (character.winkfoldShape ?? "circle") as AvatarShape;
  const pack = packOf(character.winkfold);
  const entry = entryFor(character, state);
  const aura = error ? "error" : entry.aura;
  const active = running && !still;

  // Reply finished: brief delight pulse on profiles and a gentle pop on all packs.
  useEffect(() => {
    const prev = prevState.current;
    prevState.current = state;
    if (!active || error) return;
    if (state === "idle" && (prev === "thinking" || prev === "talking")) {
      setPopping(true);
      const t1 = window.setTimeout(() => setPopping(false), 520);
      let t2: number | undefined;
      if (pack === "profiles") {
        setPulseReaction("delight");
        t2 = window.setTimeout(() => setPulseReaction(null), 1900);
      }
      return () => {
        window.clearTimeout(t1);
        if (t2 !== undefined) window.clearTimeout(t2);
      };
    }
  }, [state, active, error, pack]);

  // Cursor eye-tracking / face-tilt via window events (keeps .char-stage pointer-events: none for drag/hit-testing).
  useEffect(() => {
    if (!active || !POINTER_PACKS.has(pack)) {
      if (svgRef.current) resetPointer(svgRef.current);
      return;
    }
    const move = (event: PointerEvent) => {
      if (svgRef.current) trackPointer(svgRef.current, pack, event.clientX, event.clientY);
    };
    const leave = () => {
      if (svgRef.current) resetPointer(svgRef.current);
    };
    window.addEventListener("pointermove", move, { passive: true, capture: true });
    document.documentElement.addEventListener("pointerleave", leave);
    window.addEventListener("blur", leave);
    return () => {
      window.removeEventListener("pointermove", move, true);
      document.documentElement.removeEventListener("pointerleave", leave);
      window.removeEventListener("blur", leave);
      if (svgRef.current) resetPointer(svgRef.current);
    };
  }, [active, pack]);

  // Quick click (not a drag) triggers a playful pop beat (and cycles reaction on profiles).
  useEffect(() => {
    let pressed: { x: number; y: number; t: number } | null = null;
    let popTimer: number | undefined;
    let reactTimer: number | undefined;
    const inside = (event: PointerEvent) => {
      const box = boxRef.current?.getBoundingClientRect();
      if (!box) return false;
      return (
        event.clientX >= box.left &&
        event.clientX <= box.right &&
        event.clientY >= box.top &&
        event.clientY <= box.bottom
      );
    };
    const down = (event: PointerEvent) => {
      pressed = event.button === 0 && inside(event) ? { x: event.clientX, y: event.clientY, t: performance.now() } : null;
    };
    const up = (event: PointerEvent) => {
      const p = pressed;
      pressed = null;
      if (!p || !live.current.running || live.current.still) return;
      if (Math.abs(event.clientX - p.x) + Math.abs(event.clientY - p.y) > 6 || performance.now() - p.t > 400) return;
      window.clearTimeout(popTimer);
      setPopping(false);
      window.requestAnimationFrame(() => {
        setPopping(true);
        popTimer = window.setTimeout(() => setPopping(false), 460);
      });
      if (pack === "profiles") {
        window.clearTimeout(reactTimer);
        const next = CLICK_REACTIONS[reactionIdx.current % CLICK_REACTIONS.length];
        reactionIdx.current += 1;
        setPulseReaction(next);
        reactTimer = window.setTimeout(() => setPulseReaction(null), 1600);
      }
    };
    window.addEventListener("pointerdown", down, { passive: true, capture: true });
    window.addEventListener("pointerup", up, { passive: true, capture: true });
    return () => {
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("pointerup", up, true);
      window.clearTimeout(popTimer);
      window.clearTimeout(reactTimer);
    };
  }, [pack]);

  // Map Sidekix state to Winkfold profile reaction (only applies to profiles pack).
  const stateReaction: ProfileReaction | null =
    pack !== "profiles"
      ? null
      : error
        ? "sleepy"
        : pulseReaction
          ? pulseReaction
          : state === "listening" || state === "thinking"
            ? "curious"
            : state === "talking" || state === "startup"
              ? "delight"
              : null;

  return (
    <>
      {aura && <div className={`char-aura is-${aura}`} aria-hidden="true" />}
      <div
        ref={boxRef}
        className="char-winkfold"
        aria-hidden="true"
        data-running={active ? "1" : "0"}
        data-state={state}
        data-error={error ? "1" : "0"}
        data-pop={popping ? "1" : "0"}
        style={{
          position: "absolute",
          width: size,
          height: size,
          left: (WINDOW - size) / 2,
          top: FOOT - foot * size,
          pointerEvents: "none",
        }}
      >
        <div className="char-winkfold-body">
          <Avatar
            ref={svgRef}
            avatar={character.winkfold}
            size={size}
            shape={shape}
            motion={active ? "always" : "off"}
            interactive={active}
            reaction={stateReaction}
            embedStyles={false}
            style={{ display: "block" }}
          />
        </div>
      </div>
    </>
  );
}
