// Drag the frameless window, but let a small movement count as a click.
//
// `startDragging` gives the mouse to Windows. If we called it on every
// pointer-down, a click would never fire. So we wait until the pointer
// moves 6 pixels, and only then start the drag.

import type { PointerEvent as ReactPointerEvent } from "react";
import { dragWindow } from "./api";

const DRAG_AFTER_PX = 6;

export function beginDragOrClick(
  event: ReactPointerEvent<HTMLElement>,
  onClick?: () => void,
  /** Return true to handle the drag yourself (the orb's toss physics). */
  onDragStart?: (vx: number, vy: number) => boolean | void,
): void {
  if (event.button !== 0) return;
  // Cancelling pointerdown also cancels the fake click that would follow,
  // so a drag cannot also open the chat.
  event.preventDefault();
  const el = event.currentTarget;
  el.focus();
  el.setPointerCapture(event.pointerId);
  const startX = event.screenX;
  const startY = event.screenY;
  let dragging = false;

  const stopListening = () => {
    el.removeEventListener("pointermove", onMove);
    el.removeEventListener("pointerup", onUp);
    el.removeEventListener("pointercancel", onUp);
  };

  const onUp = (ev: PointerEvent) => {
    stopListening();
    if (el.hasPointerCapture(ev.pointerId)) {
      el.releasePointerCapture(ev.pointerId);
    }
    if (!dragging) onClick?.();
  };

  const onMove = (ev: PointerEvent) => {
    if (dragging) return;
    const dx = ev.screenX - startX;
    const dy = ev.screenY - startY;
    if (dx * dx + dy * dy < DRAG_AFTER_PX * DRAG_AFTER_PX) return;
    dragging = true;
    stopListening();
    if (el.hasPointerCapture(ev.pointerId)) {
      el.releasePointerCapture(ev.pointerId);
    }
    const handled = onDragStart?.(ev.screenX - startX, ev.screenY - startY);
    if (!handled) void dragWindow();
  };

  el.addEventListener("pointermove", onMove);
  el.addEventListener("pointerup", onUp);
  el.addEventListener("pointercancel", onUp);
}
