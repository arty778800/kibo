// Sidekix's document tray stack (rewritten from scratch in v0.8.35; Sidekix's own code).
//
// Each stack (Context or Output) rests as a small handle: a mini card with a count badge plus the
// stack's label and newest file. Hovering it, focusing it from the keyboard, or clicking it to pin
// it open grows the stack to full size and spreads its three newest cards into a fan. The newest
// card sits in the middle and in front, the next two lean out to the left and right, and the card
// under the pointer (or holding keyboard focus) rises and comes to the very front.
//
// Motion is driven by Sidekix's closed-form springs in ./fanSpring: one for the spread, one for the
// overall size, and a lift and a scale for each card. Transforms are written straight to the DOM,
// and the animation frames stop as soon as every spring is at rest.

import { useEffect, useLayoutEffect, useRef, useState, type FocusEvent, type MouseEvent } from "react";
import { HugeiconsIcon } from "@hugeicons/react";
import {
  AiViewIcon,
  ArrowUpRight01Icon,
  Cancel01Icon,
  Copy01Icon,
  DocumentCodeIcon,
  File02Icon,
  FolderExportIcon,
  FolderViewIcon,
  Image01Icon,
  ScissorsIcon,
} from "@hugeicons/core-free-icons";
import { advance, atRest, FrameDriver, makeSpring, type Spring } from "./fanSpring";
import { formatSize, KIND_ART, KIND_LABEL, type TrayItem, type TrayKind } from "./trayTypes";

export type StackKind = "context" | "output";

export interface CardActions {
  onPreview: (item: TrayItem) => void;
  /** Context cards: take the item out of the chat's context. */
  onRemove: (item: TrayItem) => void;
  onOpen: (item: TrayItem) => void;
  onCopy: (item: TrayItem) => void;
  onSave: (item: TrayItem) => void;
  onReveal: (item: TrayItem) => void;
}

const ICON_FOR_KIND: Record<TrayKind, typeof Image01Icon> = {
  image: Image01Icon,
  text: File02Icon,
  snip: ScissorsIcon,
  window: AiViewIcon,
  code: DocumentCodeIcon,
  markdown: File02Icon,
  file: File02Icon,
};

/** Open card width in px; the height (200) and the 18 px corners come from styles.css. */
const CARD_WIDTH = 164;
/** How far each side card travels outward from the middle when the fan is fully open, in px. */
const SIDE_REACH = 84;
/** Horizontal offset of each side card while the stack is closed, in px. */
const CLOSED_OFFSET = 6;
/** Tilt of each side card, in degrees: closed tilt plus the extra tilt added while opening. */
const CLOSED_TILT = 3;
const OPEN_TILT = 9;
/** How far the side cards drop below the middle card when open, in px. */
const SIDE_DROP = 12;
/** The hovered card rises by this many px and grows by this factor. */
const HOVER_RISE = 22;
const HOVER_GROW = 1.06;
/** Resting size: the stack matches the 56 px wide mini card on the handle. */
const REST_SCALE = 56 / CARD_WIDTH;
/** Width of the fully open fan: the middle card plus both side cards, with a little room for tilt. */
export const FAN_WIDTH = CARD_WIDTH + 2 * SIDE_REACH + 6;
/** Centre of the mini card on the handle (8 px inset + half of 56 px). */
const HANDLE_CENTRE = 36;
/** Grace period before a pointer leaving the stack folds it, in ms. */
const LEAVE_GRACE_MS = 140;

const SLOTS = [0, 1, 2] as const;

/** Card contents shared by the fan and the "all items" grid: art, kind and size, name, buttons. */
export function ItemCard({ item, kind, actions, live }: { item: TrayItem; kind: StackKind; actions: CardActions; live: boolean }) {
  const tab = live ? 0 : -1;
  const act = (fn: (item: TrayItem) => void) => (event: MouseEvent) => {
    event.stopPropagation();
    fn(item);
  };
  const art = item.thumb ? (
    <img src={item.thumb} alt="" draggable={false} />
  ) : (
    <HugeiconsIcon icon={ICON_FOR_KIND[item.kind]} size={36} />
  );

  return (
    <>
      <div className="dt-art" data-av={KIND_ART[item.kind]}>
        {art}
        {kind === "context" ? (
          <button
            type="button"
            className="dt-x orb-plain"
            tabIndex={tab}
            title="Remove from this chat's context"
            aria-label={`Remove ${item.name} from this chat's context`}
            onClick={act(actions.onRemove)}
          >
            <HugeiconsIcon icon={Cancel01Icon} size={12} />
          </button>
        ) : null}
      </div>
      <p className="dt-n">
        {KIND_LABEL[item.kind]} · {formatSize(item.size)}
      </p>
      <p className="dt-t" title={item.name}>
        {item.name}
      </p>
      {kind === "output" ? (
        <div className="dt-acts">
          <button type="button" className="dt-btn orb-plain" tabIndex={tab} title="Open" aria-label={`Open ${item.name}`} onClick={act(actions.onOpen)}>
            <HugeiconsIcon icon={ArrowUpRight01Icon} size={17} />
          </button>
          <button type="button" className="dt-btn orb-plain" tabIndex={tab} title="Copy" aria-label={`Copy ${item.name}`} onClick={act(actions.onCopy)}>
            <HugeiconsIcon icon={Copy01Icon} size={17} />
          </button>
          <button type="button" className="dt-btn orb-plain" tabIndex={tab} title="Save to folder" aria-label={`Save ${item.name} to a folder`} onClick={act(actions.onSave)}>
            <HugeiconsIcon icon={FolderExportIcon} size={17} />
          </button>
          <button type="button" className="dt-btn orb-plain" tabIndex={tab} title="Reveal in Explorer" aria-label={`Reveal ${item.name} in Explorer`} onClick={act(actions.onReveal)}>
            <HugeiconsIcon icon={FolderViewIcon} size={17} />
          </button>
        </div>
      ) : null}
    </>
  );
}

/** Everything the animation owns. Slot order is left, middle, right. */
interface Motion {
  spread: Spring;
  size: Spring;
  rise: Spring[];
  grow: Spring[];
  front: number;
}

function createMotion(): Motion {
  return {
    spread: makeSpring(0, 0.42, 0.18, 0.0006),
    size: makeSpring(REST_SCALE, 0.38, 0.12, 0.0004),
    rise: SLOTS.map(() => makeSpring(0, 0.3, 0.22, 0.02)),
    grow: SLOTS.map(() => makeSpring(1, 0.3, 0.16, 0.0004)),
    front: -1,
  };
}

function depthOf(slot: number, front: number): number {
  if (slot === front) return 5;
  return slot === 1 ? 3 : 2;
}

interface FanStackProps {
  kind: StackKind;
  label: string;
  /** Newest first. */
  items: TrayItem[];
  /** Scale of the open fan (1 = full-size cards). */
  scale: number;
  pinned: boolean;
  onPin: () => void;
  onMore: () => void;
  actions: CardActions;
}

export function FanStack({ kind, label, items, scale, pinned, onPin, onMore, actions }: FanStackProps) {
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const open = hovered || focused || pinned;

  const stackRef = useRef<HTMLDivElement>(null);
  const fanRef = useRef<HTMLDivElement>(null);
  const cards = useRef<(HTMLDivElement | null)[]>([null, null, null]);
  const motion = useRef<Motion>(createMotion());
  const driver = useRef<FrameDriver | null>(null);
  const leaveTimer = useRef(0);
  const latestScale = useRef(scale);
  latestScale.current = scale;

  // Slot assignment: newest in the middle, second newest on the left, third on the right.
  const bySlot: (TrayItem | undefined)[] = [items[1], items[0], items[2]];
  const hiddenCount = items.length - 3;

  function draw(): void {
    const m = motion.current;
    const fan = fanRef.current;
    if (fan) fan.style.transform = `scale(${m.size.value.toFixed(4)})`;
    for (const slot of SLOTS) {
      const el = cards.current[slot];
      if (!el) continue;
      const side = slot - 1;
      const spread = m.spread.value;
      const dx = side * (CLOSED_OFFSET + spread * (SIDE_REACH - CLOSED_OFFSET));
      const dy = Math.abs(side) * spread * SIDE_DROP + m.rise[slot].value;
      const tilt = side * (CLOSED_TILT + spread * OPEN_TILT);
      el.style.transform = `translate(${dx.toFixed(2)}px, ${dy.toFixed(2)}px) rotate(${tilt.toFixed(3)}deg) scale(${m.grow[slot].value.toFixed(4)})`;
    }
  }

  function animator(): FrameDriver {
    if (!driver.current) {
      driver.current = new FrameDriver((dt) => {
        const m = motion.current;
        const springs = [m.spread, m.size, ...m.rise, ...m.grow];
        for (const s of springs) advance(s, dt);
        let busy = false;
        for (const s of springs) if (!atRest(s)) busy = true;
        draw();
        return busy;
      });
    }
    return driver.current;
  }

  function applyDepth(): void {
    const front = motion.current.front;
    for (const slot of SLOTS) {
      const el = cards.current[slot];
      if (!el) continue;
      el.style.zIndex = String(depthOf(slot, front));
      el.classList.toggle("is-hot", slot === front);
    }
  }

  /** Bring one card to the front and lift it; -1 puts every card back down. */
  function bringForward(slot: number): void {
    const m = motion.current;
    if (m.front === slot) return;
    m.front = slot;
    for (const i of SLOTS) {
      m.rise[i].goal = i === slot ? -HOVER_RISE : 0;
      m.grow[i].goal = i === slot ? HOVER_GROW : 1;
    }
    applyDepth();
    animator().wake();
  }

  /**
   * Place the fan so it is centred over the mini card, but nudge it sideways when that would push
   * it past either edge of the tray.
   */
  function placeFan(fanScale: number): void {
    const stack = stackRef.current;
    const fan = fanRef.current;
    const slot = stack?.parentElement;
    if (!stack || !fan || !slot) return;
    const trayWidth = slot.parentElement?.clientWidth ?? 0;
    const halfWidth = (FAN_WIDTH / 2) * fanScale + 6;
    let centre = HANDLE_CENTRE;
    if (trayWidth > 0) {
      const leftLimit = halfWidth - slot.offsetLeft;
      const rightLimit = trayWidth - slot.offsetLeft - halfWidth;
      centre = Math.max(centre, leftLimit);
      centre = Math.min(centre, rightLimit);
      centre = Math.max(centre, leftLimit);
    }
    fan.style.left = `${centre.toFixed(1)}px`;
  }

  // Opening and closing: retarget the spread and size springs.
  useEffect(() => {
    const m = motion.current;
    placeFan(scale);
    m.spread.goal = open ? 1 : 0;
    m.size.goal = open ? scale : REST_SCALE;
    if (!open) bringForward(-1);
    animator().wake();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, scale]);

  // Cards that were just added or swapped get their current transform before the browser paints.
  useLayoutEffect(() => {
    placeFan(latestScale.current);
    draw();
    applyDepth();
  });

  useEffect(
    () => () => {
      driver.current?.halt();
      window.clearTimeout(leaveTimer.current);
    },
    [],
  );

  const pointerIn = () => {
    window.clearTimeout(leaveTimer.current);
    setHovered(true);
  };
  const pointerOut = () => {
    window.clearTimeout(leaveTimer.current);
    leaveTimer.current = window.setTimeout(() => setHovered(false), LEAVE_GRACE_MS);
  };

  // Keyboard: focus arriving from outside opens the stack; focus moving inside keeps it open.
  const focusIn = (event: FocusEvent<HTMLDivElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setFocused(true);
  };
  const focusOut = (event: FocusEvent<HTMLDivElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
      setFocused(false);
      bringForward(-1);
    }
  };

  const totalSize = items.reduce((sum, item) => sum + item.size, 0);
  const countText = `${items.length} ${items.length === 1 ? "item" : "items"}`;

  return (
    <div
      ref={stackRef}
      className={`dt-hit${open ? " is-open" : ""}`}
      data-kind={kind}
      onPointerEnter={pointerIn}
      onPointerLeave={pointerOut}
      onFocus={focusIn}
      onBlur={focusOut}
    >
      <button
        type="button"
        className="dt-toggle orb-plain"
        aria-expanded={open}
        aria-label={`${label}: ${countText}. ${pinned ? "Close" : "Open"}`}
        onClick={onPin}
      />
      <div className="dt-fan" ref={fanRef}>
        {bySlot.map((item, slot) =>
          item ? (
            <div
              key={item.id}
              ref={(el) => {
                cards.current[slot] = el;
              }}
              className="dt-card"
              data-i={slot}
              role="group"
              aria-label={item.name}
              onPointerEnter={() => {
                if (open) bringForward(slot);
              }}
              onFocus={() => {
                if (open) bringForward(slot);
              }}
              onClick={() => {
                if (open) actions.onPreview(item);
              }}
            >
              <ItemCard item={item} kind={kind} actions={actions} live={open} />
            </div>
          ) : null,
        )}
        {hiddenCount > 0 ? (
          <button type="button" className="dt-more orb-plain" tabIndex={open ? 0 : -1} aria-label={`Show all ${items.length} items`} onClick={onMore}>
            +${hiddenCount} more
          </button>
        ) : null}
      </div>
      <div className="dt-handle" aria-hidden="true">
        <span className="dt-art dt-mini" data-av={KIND_ART[items[0].kind]}>
          {items[0].thumb ? <img src={items[0].thumb} alt="" draggable={false} /> : <HugeiconsIcon icon={ICON_FOR_KIND[items[0].kind]} size={24} />}
          <span className="dt-badge">{items.length}</span>
        </span>
        <span className="dt-handle-text">
          <span className="dt-label">{label}</span>
          <span className="dt-handle-name">{items[0].name}</span>
          <span className="dt-handle-meta">
            {countText} · {formatSize(totalSize)}
          </span>
        </span>
      </div>
    </div>
  );
}
