// v0.9.4: documents dropped on a companion or its chat, converted to Markdown by MarkItDown. Each
// chip shows the file and about how many tokens it adds; × takes it out. They go with every
// question until removed, within DOC_TOKEN_CAP.

export interface DocChip {
  id: string;
  name: string;
  path: string;
  /** Converting right now. */
  converting?: boolean;
  markdown?: string;
  tokens?: number;
  truncated?: boolean;
  /** Why it could not be converted. */
  error?: string;
}

/** Same budget as the context chain. */
export const DOC_TOKEN_CAP = 24_000;

const k = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n));

/** The Markdown of every ready document, oldest first, within the budget. */
export function buildDocContext(docs: DocChip[]): string | null {
  const ready = docs.filter((doc) => doc.markdown);
  if (!ready.length) return null;
  let budget = DOC_TOKEN_CAP * 4;
  const parts: string[] = [];
  for (const doc of ready) {
    if (budget <= 200) {
      parts.push(`### ${doc.name}\n[Left out: over the ~${k(DOC_TOKEN_CAP)}-token document budget.]`);
      continue;
    }
    let body = doc.markdown ?? "";
    if (body.length > budget) body = `${body.slice(0, budget)}\n\n[Truncated to fit the ~${k(DOC_TOKEN_CAP)}-token document budget.]`;
    budget -= body.length;
    parts.push(`### ${doc.name}\n${body}`);
  }
  return `Documents I attached (converted to Markdown):\n\n${parts.join("\n\n")}`;
}

interface DocChipsProps {
  docs: DocChip[];
  onRemove: (id: string) => void;
}

export function DocChips({ docs, onRemove }: DocChipsProps) {
  if (!docs.length) return null;
  return (
    <div className="doc-chips" aria-label="Attached documents">
      {docs.map((doc) => (
        <span key={doc.id} className={`doc-chip${doc.error ? " is-error" : ""}`} title={doc.error ?? (doc.truncated ? `${doc.path}\nTruncated to fit the token budget` : doc.path)}>
          <span className="doc-chip-icon" aria-hidden="true">{doc.error ? "!" : "MD"}</span>
          <span className="doc-chip-name">{doc.name}</span>
          <span className="doc-chip-meta">
            {doc.converting ? "converting…" : doc.error ? "couldn't convert" : `~${k(doc.tokens ?? 0)} tokens${doc.truncated ? " (cut)" : ""}`}
          </span>
          <button type="button" className="doc-chip-x" aria-label={`Remove ${doc.name}`} onClick={() => onRemove(doc.id)}>
            ×
          </button>
        </span>
      ))}
    </div>
  );
}
