// v0.8.21: the document tray, a slim row just above the composer.
//
// Two stacks of cards per chat tab: Context (what this chat was given: dropped and attached files,
// snips, window captures) and Output (documents Grok produced: code saved as files, answers exported
// as .md). A stack shows only when it has items, so an empty chat has no tray at all. Hover (or
// click) a stack and it pops up and fans out; the top three are fanned and "+N" opens a grid of all.

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { HugeiconsIcon } from "@hugeicons/react";
import { Cancel01Icon } from "@hugeicons/core-free-icons";
import { FAN_WIDTH, FanStack, ItemCard, type CardActions, type StackKind } from "./FanStack";
import { readDoc } from "./docActions";
import { formatSize, KIND_LABEL, type Tray, type TrayItem } from "./trayTypes";

export type DocTrayActions = Omit<CardActions, "onPreview">;

type Pop = { type: "preview"; kind: StackKind; id: string } | { type: "grid"; kind: StackKind };

const LABEL: Record<StackKind, string> = { context: "Context", output: "Output" };

function Preview({ item, kind, actions, onClose }: { item: TrayItem; kind: StackKind; actions: DocTrayActions; onClose: () => void }) {
  const [body, setBody] = useState<string | null>(item.text ?? null);
  useEffect(() => {
    setBody(item.text ?? null);
    if (kind !== "output" || !item.path) return;
    let live = true;
    void readDoc(item.path)
      .then((text) => live && setBody(text.length > 6000 ? `${text.slice(0, 6000)}\n…` : text))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [item.id, item.path, item.text, kind]);
  return (
    <div className="dt-pop dt-preview" role="dialog" aria-label={`Preview of ${item.name}`}>
      <div className="dt-pop-head">
        <span className="dt-pop-title" title={item.name}>
          {item.name}
        </span>
        <span className="dt-pop-meta">
          {KIND_LABEL[item.kind]} · {formatSize(item.size)}
        </span>
        <button type="button" className="dt-btn orb-plain" title="Close" aria-label="Close the preview" onClick={onClose}>
          <HugeiconsIcon icon={Cancel01Icon} size={14} />
        </button>
      </div>
      {item.thumb ? (
        <img className="dt-preview-img" src={item.thumb} alt={item.name} />
      ) : body ? (
        <pre className="dt-preview-text">{body}</pre>
      ) : (
        <p className="dt-preview-none">No preview is kept for this item after a restart.</p>
      )}
      {kind === "output" && (
        <div className="dt-pop-acts">
          <button type="button" className="orb-plain dt-text-btn" onClick={() => actions.onOpen(item)}>Open</button>
          <button type="button" className="orb-plain dt-text-btn" onClick={() => actions.onCopy(item)}>Copy</button>
          <button type="button" className="orb-plain dt-text-btn" onClick={() => actions.onSave(item)}>Save to folder</button>
          <button type="button" className="orb-plain dt-text-btn" onClick={() => actions.onReveal(item)}>Reveal in Explorer</button>
        </div>
      )}
    </div>
  );
}

export function DocTray({ tray, actions }: { tray: Tray; actions: DocTrayActions }) {
  const rootRef = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(480);
  const [pinned, setPinned] = useState<StackKind | null>(null);
  const [pop, setPop] = useState<Pop | null>(null);
  const both = tray.context.length > 0 && tray.outputs.length > 0;
  const any = tray.context.length > 0 || tray.outputs.length > 0;

  useLayoutEffect(() => {
    const el = rootRef.current;
    if (!el) return;
    setWidth(el.clientWidth || 480);
    const watch = new ResizeObserver(() => setWidth(el.clientWidth || 480));
    watch.observe(el);
    return () => watch.disconnect();
  }, [any]);

  // Esc, or a press anywhere outside the tray, folds everything away.
  useEffect(() => {
    if (!pinned && !pop) return;
    const close = () => {
      setPinned(null);
      setPop(null);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        close();
      }
    };
    const onDown = (event: PointerEvent) => {
      if (!rootRef.current?.contains(event.target as Node)) close();
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("pointerdown", onDown, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("pointerdown", onDown, true);
    };
  }, [pinned, pop]);

  if (!any) return null;

  const itemsOf = (kind: StackKind) => (kind === "context" ? tray.context : tray.outputs);
  const scale = Math.max(0.5, Math.min(1, (width - 12) / FAN_WIDTH));
  const cardActions: CardActions = {
    ...actions,
    onPreview: (item) => {
      const kind: StackKind = tray.context.some((c) => c.id === item.id) ? "context" : "output";
      setPop({ type: "preview", kind, id: item.id });
    },
  };

  const previewItem = pop?.type === "preview" ? itemsOf(pop.kind).find((item) => item.id === pop.id) : undefined;
  const gridItems = pop?.type === "grid" ? itemsOf(pop.kind) : [];

  const stack = (kind: StackKind) => {
    const items = itemsOf(kind);
    if (items.length === 0) return null;
    return (
      <div className="dt-slot" data-both={both ? "1" : "0"} data-kind={kind} key={kind}>
        <FanStack
          kind={kind}
          label={LABEL[kind]}
          items={items}
          scale={scale}
          pinned={pinned === kind}
          onPin={() => {
            setPop(null);
            setPinned((now) => (now === kind ? null : kind));
          }}
          onMore={() => {
            setPinned(null);
            setPop({ type: "grid", kind });
          }}
          actions={cardActions}
        />
      </div>
    );
  };

  return (
    <div className="dt-tray" ref={rootRef} role="region" aria-label="Document tray">
      {stack("context")}
      {stack("output")}
      {pop?.type === "preview" && previewItem && <Preview item={previewItem} kind={pop.kind} actions={actions} onClose={() => setPop(null)} />}
      {pop?.type === "grid" && (
        <div className="dt-pop" role="dialog" aria-label={`${LABEL[pop.kind]}: all items`}>
          <div className="dt-pop-head">
            <span className="dt-pop-title">
              {LABEL[pop.kind]} · {gridItems.length}
            </span>
            <button type="button" className="dt-btn orb-plain" title="Close" aria-label="Close the list" onClick={() => setPop(null)}>
              <HugeiconsIcon icon={Cancel01Icon} size={14} />
            </button>
          </div>
          <div className="dt-grid">
            {gridItems.map((item) => (
              <div key={item.id} className="dt-tile" data-kind={pop.kind} onClick={() => cardActions.onPreview(item)}>
                <ItemCard item={item} kind={pop.kind} actions={cardActions} live />
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
