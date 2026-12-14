// v0.9.1: the context chain in the chat panel: which windows the companion is stuck to,
// remove any of them, add another, refresh, or unstick.

import { approxTokens, CHAIN_TOKEN_CAP, shortTitle, type ChainItem } from "./latch";

interface LatchStripProps {
  chain: ChainItem[];
  onRemove: (hwnd: number) => void;
  onAdd: () => void;
  onRefresh: () => void;
  onDetach: () => void;
}

export function LatchStrip({ chain, onRemove, onAdd, onRefresh, onDetach }: LatchStripProps) {
  const total = chain.reduce((sum, item) => sum + approxTokens(item), 0);
  const k = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n));
  return (
    <section className="latch-strip" aria-label="Windows this companion is stuck to">
      <header>
        <span className="latch-strip-title">
          <span className="latch-dot" aria-hidden="true" />
          Stuck to {chain.length} window{chain.length === 1 ? "" : "s"}
        </span>
        <span className={`latch-strip-tokens${total > CHAIN_TOKEN_CAP ? " is-over" : ""}`} title="Rolling context: the oldest window is trimmed first">
          ~{k(Math.min(total, CHAIN_TOKEN_CAP))} / {k(CHAIN_TOKEN_CAP)} tokens
        </span>
      </header>
      <ol>
        {chain.map((item, index) => (
          <li key={item.hwnd} title={item.title}>
            <span className="latch-idx">{index + 1}</span>
            <span className="latch-name">{shortTitle(item.title)}</span>
            <span className="latch-state">
              {item.reading ? "reading…" : item.error ? "unreadable" : item.text ? `${k(approxTokens(item))} tok` : item.imageDataUrl ? "picture" : ""}
            </span>
            <button type="button" className="latch-x" aria-label={`Remove ${item.title}`} onClick={() => onRemove(item.hwnd)}>
              ×
            </button>
          </li>
        ))}
      </ol>
      <div className="latch-actions">
        <button type="button" onClick={onAdd}>+ Add window</button>
        <button type="button" onClick={onRefresh}>Refresh</button>
        <button type="button" onClick={onDetach}>Unstick</button>
      </div>
    </section>
  );
}
