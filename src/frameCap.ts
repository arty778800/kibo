// A frame-rate ceiling for the whole orb window, used only while the chat is closed and
// nothing is happening. The orb renderers keep their own loops simple, so the ceiling
// sits one level up: requestAnimationFrame callbacks are
// held back until the next allowed slot. With the cap off, frames go straight through.
//
// Ceiling "hold" stops frames altogether: callbacks wait until the ceiling changes, and the
// last drawn frame stays on screen.
// OrbSphere limits each step to 50 ms, so caps of 20 fps or more keep its true speed.

const nativeRequest = window.requestAnimationFrame.bind(window);
const nativeCancel = window.cancelAnimationFrame.bind(window);

let gapMs = 0;
let holding = false;
const waiting = new Map<number, FrameRequestCallback>();
let lastSlot = 0;
let nextId = 1;
/** Held callbacks, by our own (negative) ids, so cancel can find them. */
const held = new Map<number, { timer: number; frame: number }>();

function cappedRequest(callback: FrameRequestCallback): number {
  if (holding) {
    const id = -nextId++;
    waiting.set(id, callback);
    return id;
  }
  if (gapMs <= 0) return nativeRequest(callback);
  const id = -nextId++;
  const wait = Math.max(0, lastSlot + gapMs - performance.now());
  const entry = { timer: 0, frame: 0 };
  entry.timer = window.setTimeout(() => {
    entry.frame = nativeRequest((time) => {
      held.delete(id);
      lastSlot = time;
      callback(time);
    });
  }, wait);
  held.set(id, entry);
  return id;
}

function cappedCancel(id: number) {
  if (id >= 0) {
    nativeCancel(id);
    return;
  }
  if (waiting.delete(id)) return;
  const entry = held.get(id);
  if (!entry) return;
  window.clearTimeout(entry.timer);
  if (entry.frame) nativeCancel(entry.frame);
  held.delete(id);
}

window.requestAnimationFrame = cappedRequest;
window.cancelAnimationFrame = cappedCancel;

/** A number is frames per second (0 or less: no ceiling). "hold" stops frames until changed. */
export function setFrameCap(cap: number | "hold") {
  holding = cap === "hold";
  gapMs = typeof cap === "number" && cap > 0 ? 1000 / cap : 0;
  if (!holding && waiting.size > 0) {
    const callbacks = [...waiting.values()];
    waiting.clear();
    for (const callback of callbacks) cappedRequest(callback);
  }
}
