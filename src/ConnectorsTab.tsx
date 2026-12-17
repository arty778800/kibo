// v0.8.26: Settings > Connectors. MCP servers whose tools Grok can use: add one (stdio command or
// HTTP URL, or paste Claude Desktop / Cursor JSON), test it, switch it and its tools on or off,
// and choose when Grok must ask. Secret values live in Windows Credential Manager and never come
// back to this page; a saved secret shows as dots with a Replace button.
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import OrbSwitch from "@/components/orb/OrbSwitch";
import { errorText } from "./api";
import { useTaskOverrides } from "./TaskPerms";

type Transport = "stdio" | "http";
type Approval = "ask" | "read_only" | "always";
type State = "off" | "connecting" | "connected" | "error" | "needs_oauth";

interface PairView {
  key: string;
  value: string;
  secret: boolean;
  set: boolean;
}

interface ToolView {
  name: string;
  title: string;
  description: string;
  readOnly: boolean;
  enabled: boolean;
  always: boolean;
}

interface ServerView {
  id: string;
  name: string;
  enabled: boolean;
  transport: Transport;
  command: string;
  args: string[];
  env: PairView[];
  url: string;
  headers: PairView[];
  approval: Approval;
  status: { state: State; error: string; info: string };
  tools: ToolView[];
  summary: string;
}

interface ConnectorsView {
  servers: ServerView[];
  cap: number;
  offered: number;
  dropped: number;
}

interface PairDraft {
  key: string;
  value: string;
  secret: boolean;
  /** A saved secret left as it is. */
  keep: boolean;
}

interface Draft {
  name: string;
  transport: Transport;
  command: string;
  args: string;
  env: PairDraft[];
  url: string;
  headers: PairDraft[];
  enabled: boolean;
}

const STATE_LABEL: Record<State, string> = {
  off: "Off",
  connecting: "Connecting…",
  connected: "Connected",
  error: "Error",
  needs_oauth: "Needs OAuth (coming later)",
};

const SECRETISH = /token|key|secret|password|passwd|auth|bearer|credential|cookie|session/i;

const SWITCH = {
  width: 44,
  height: 24,
  radius: 12,
  trackColor: "rgba(244, 241, 234, 0.16)",
  trackOnColor: "#3ee0c8",
  thumbColor: "#f4f1ea",
  thumbOnColor: "#10231f",
} as const;

const EMPTY: Draft = { name: "", transport: "stdio", command: "", args: "", env: [], url: "", headers: [], enabled: true };

function draftOf(server: ServerView): Draft {
  const pairs = (list: PairView[]) => list.map((p) => ({ key: p.key, value: p.value, secret: p.secret, keep: p.secret && p.set }));
  return {
    name: server.name,
    transport: server.transport,
    command: server.command,
    args: server.args.join("\n"),
    env: pairs(server.env),
    url: server.url,
    headers: pairs(server.headers),
    enabled: server.enabled,
  };
}

/** What the Rust side takes. A one-line command such as "npx -y @x/server" is split for you. */
function inputOf(draft: Draft) {
  let command = draft.command.trim();
  let args = draft.args.split("\n").map((a) => a.trim()).filter(Boolean);
  if (args.length === 0 && /\s/.test(command) && !/["']/.test(command)) {
    const parts = command.split(/\s+/);
    command = parts[0];
    args = parts.slice(1);
  }
  const pairs = (list: PairDraft[]) => list.filter((p) => p.key.trim()).map((p) => ({ key: p.key.trim(), value: p.keep ? "" : p.value, secret: p.secret, keep: p.keep }));
  return { name: draft.name.trim(), transport: draft.transport, command, args, env: pairs(draft.env), url: draft.url.trim(), headers: pairs(draft.headers), enabled: draft.enabled };
}

/** Enter in a text box must not submit the Settings form around this tab. */
function stopEnter(event: KeyboardEvent<HTMLDivElement>) {
  if (event.key === "Enter" && event.target instanceof HTMLInputElement) event.preventDefault();
}

function Pairs({ label, keyHint, list, onChange }: { label: string; keyHint: string; list: PairDraft[]; onChange: (list: PairDraft[]) => void }) {
  const set = (index: number, patch: Partial<PairDraft>) => onChange(list.map((p, i) => (i === index ? { ...p, ...patch } : p)));
  return (
    <div className="cx-pairs">
      <div className="cx-pairs-head">
        <span className="set-label">{label}</span>
        <button type="button" className="cx-small" onClick={() => onChange([...list, { key: "", value: "", secret: false, keep: false }])}>
          Add
        </button>
      </div>
      {list.map((pair, index) => (
        <div key={index} className="cx-pair">
          <input
            className="cx-input cx-key"
            placeholder={keyHint}
            value={pair.key}
            aria-label={`${label} name`}
            onChange={(e) => set(index, { key: e.target.value, secret: pair.secret || SECRETISH.test(e.target.value) })}
          />
          {pair.keep ? (
            <span className="cx-masked" title="Saved in Windows Credential Manager">
              ••••••••
              <button type="button" className="cx-small" onClick={() => set(index, { keep: false, value: "" })}>
                Replace
              </button>
            </span>
          ) : (
            <input
              className="cx-input cx-value"
              type={pair.secret ? "password" : "text"}
              placeholder="Value"
              value={pair.value}
              aria-label={`${label} value`}
              autoComplete="off"
              onChange={(e) => set(index, { value: e.target.value })}
            />
          )}
          <label className="cx-secret" title="Keep in Windows Credential Manager">
            <input type="checkbox" checked={pair.secret} disabled={pair.keep} onChange={(e) => set(index, { secret: e.target.checked })} />
            Secret
          </label>
          <button type="button" className="cx-small cx-x" aria-label={`Remove ${pair.key || "row"}`} onClick={() => onChange(list.filter((_, i) => i !== index))}>
            ×
          </button>
        </div>
      ))}
    </div>
  );
}

function ServerForm({ id, initial, onSaved, onCancel }: { id: string | null; initial: Draft; onSaved: (view: ConnectorsView) => void; onCancel: () => void }) {
  const [draft, setDraft] = useState<Draft>(initial);
  const [busy, setBusy] = useState<"" | "test" | "save">("");
  const [note, setNote] = useState<{ ok: boolean; text: string } | null>(null);
  const patch = (p: Partial<Draft>) => setDraft((d) => ({ ...d, ...p }));

  async function test() {
    setBusy("test");
    setNote({ ok: true, text: "Connecting…" });
    try {
      setNote({ ok: true, text: await invoke<string>("connectors_test", { id, input: inputOf(draft) }) });
    } catch (err) {
      setNote({ ok: false, text: errorText(err) });
    } finally {
      setBusy("");
    }
  }

  async function save() {
    setBusy("save");
    try {
      onSaved(await invoke<ConnectorsView>("connectors_save", { id, input: inputOf(draft) }));
    } catch (err) {
      setNote({ ok: false, text: errorText(err) });
    } finally {
      setBusy("");
    }
  }

  return (
    <div className="cx-form" onKeyDown={stopEnter}>
      <h4 className="cx-form-title">{id ? `Edit ${initial.name}` : "Add connector"}</h4>
      <div className="cx-grid">
        <label className="set-label" htmlFor="cx-name">Name</label>
        <input id="cx-name" className="cx-input" placeholder="GitHub" value={draft.name} onChange={(e) => patch({ name: e.target.value })} />
        <span className="set-label">Transport</span>
        <div className="cx-seg" role="radiogroup" aria-label="Transport">
          {(["stdio", "http"] as const).map((t) => (
            <button key={t} type="button" role="radio" aria-checked={draft.transport === t} className={draft.transport === t ? "is-on" : ""} onClick={() => patch({ transport: t })}>
              {t === "stdio" ? "Local command" : "HTTP URL"}
            </button>
          ))}
        </div>
        {draft.transport === "stdio" ? (
          <>
            <label className="set-label" htmlFor="cx-cmd">Command</label>
            <input id="cx-cmd" className="cx-input cx-mono" placeholder="npx" value={draft.command} onChange={(e) => patch({ command: e.target.value })} />
            <label className="set-label" htmlFor="cx-args">Arguments</label>
            <textarea
              id="cx-args"
              className="cx-input cx-mono"
              rows={3}
              placeholder={"-y\n@modelcontextprotocol/server-everything"}
              value={draft.args}
              onChange={(e) => patch({ args: e.target.value })}
            />
          </>
        ) : (
          <>
            <label className="set-label" htmlFor="cx-url">URL</label>
            <input id="cx-url" className="cx-input cx-mono" placeholder="https://example.com/mcp" value={draft.url} onChange={(e) => patch({ url: e.target.value })} />
          </>
        )}
      </div>
      {draft.transport === "stdio" ? (
        <>
          <p className="set-hint">One argument per line. You can also type the whole command on one line, like <code>npx -y @modelcontextprotocol/server-everything</code>.</p>
          <Pairs label="Environment variables" keyHint="NAME" list={draft.env} onChange={(env) => patch({ env })} />
        </>
      ) : (
        <Pairs label="Headers" keyHint="Authorization" list={draft.headers} onChange={(headers) => patch({ headers })} />
      )}
      <p className="set-hint">Values marked secret (and names like token, key or password) are kept in Windows Credential Manager, not in Sidekix's settings file.</p>
      {note && (
        <p className={note.ok ? "cx-note" : "cx-note is-bad"} role="status">
          {note.text}
        </p>
      )}
      <div className="cx-actions">
        <button type="button" onClick={() => void test()} disabled={busy !== ""}>
          {busy === "test" ? "Testing…" : "Test connection"}
        </button>
        <span className="cx-grow" />
        <button type="button" onClick={onCancel}>Cancel</button>
        <button type="button" className="cx-primary" onClick={() => void save()} disabled={busy !== ""}>
          {id ? "Save" : "Add"}
        </button>
      </div>
    </div>
  );
}

function ImportForm({ onDone, onCancel }: { onDone: (view: ConnectorsView, added: string[]) => void; onCancel: () => void }) {
  const [text, setText] = useState("");
  const [error, setError] = useState("");
  async function run() {
    try {
      const out = await invoke<{ view: ConnectorsView; added: string[] }>("connectors_import", { text });
      onDone(out.view, out.added);
    } catch (err) {
      setError(errorText(err));
    }
  }
  return (
    <div className="cx-form">
      <h4 className="cx-form-title">Paste JSON</h4>
      <p className="set-hint">The <code>mcpServers</code> block from Claude Desktop's config or Cursor's <code>mcp.json</code>. Each server is added and switched on.</p>
      <textarea
        className="cx-input cx-mono cx-json"
        rows={7}
        spellCheck={false}
        placeholder={'{\n  "mcpServers": {\n    "everything": { "command": "npx", "args": ["-y", "@modelcontextprotocol/server-everything"] }\n  }\n}'}
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      {error && <p className="cx-note is-bad" role="alert">{error}</p>}
      <div className="cx-actions">
        <span className="cx-grow" />
        <button type="button" onClick={onCancel}>Cancel</button>
        <button type="button" className="cx-primary" onClick={() => void run()} disabled={!text.trim()}>
          Import
        </button>
      </div>
    </div>
  );
}

export function ConnectorsTab() {
  const [view, setView] = useState<ConnectorsView | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [mode, setMode] = useState<"" | "add" | "import">("");
  const [editing, setEditing] = useState<string | null>(null);
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const [confirm, setConfirm] = useState<string | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const tempOverrides = useTaskOverrides();

  async function call(command: string, args?: Record<string, unknown>) {
    try {
      setView(await invoke<ConnectorsView>(command, args));
      setError("");
    } catch (err) {
      setError(errorText(err));
    }
  }

  useEffect(() => {
    void call("connectors_get");
    let unlisten: (() => void) | undefined;
    let gone = false;
    void listen("mcp-changed", () => {
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => void call("connectors_get"), 120);
    }).then((off) => {
      if (gone) off();
      else unlisten = off;
    });
    return () => {
      gone = true;
      unlisten?.();
      window.clearTimeout(timer.current);
    };
  }, []);

  if (!view) return <div className="set-card">{error || "Loading…"}</div>;

  return (
    <div className="perm-tab cx-tab">
      <section className="set-card" aria-labelledby="cx-servers">
        <div className="perm-heading-row">
          <h3 id="cx-servers" className="perm-heading">MCP servers</h3>
          <div className="perm-buttons-inline">
            <button type="button" onClick={() => { setMode(mode === "import" ? "" : "import"); setEditing(null); }}>Paste JSON</button>
            <button type="button" className="cx-primary" onClick={() => { setMode(mode === "add" ? "" : "add"); setEditing(null); }}>Add connector</button>
          </div>
        </div>
        <p className="set-hint">
          Connectors give Grok more tools through the Model Context Protocol: GitHub, databases, your notes and more. Only add servers you trust: a local one runs on this PC, and a server sees what Grok sends it.
        </p>
        {notice && <p className="cx-note" role="status">{notice}</p>}
        {mode === "add" && (
          <ServerForm
            id={null}
            initial={EMPTY}
            onCancel={() => setMode("")}
            onSaved={(next) => {
              setView(next);
              setMode("");
              setNotice("");
            }}
          />
        )}
        {mode === "import" && (
          <ImportForm
            onCancel={() => setMode("")}
            onDone={(next, added) => {
              setView(next);
              setMode("");
              setNotice(`Added ${added.join(", ")}.`);
            }}
          />
        )}
        {view.dropped > 0 && (
          <p className="cx-note is-warn" role="status">
            Grok gets at most {view.cap} connector tools per request, so {view.dropped} {view.dropped === 1 ? "tool is" : "tools are"} left out. Switch off servers or tools you don't need.
          </p>
        )}
        {!view.servers.some((s) => s.id === "playwright") && (
          <p className="cx-note" role="status">
            Let Grok browse the web (Playwright in Microsoft Edge, with a profile of its own, signed in to nothing; needs Node.js).{" "}
            <button type="button" className="cx-primary" onClick={() => void call("connectors_add_browser")}>Add the browser</button>
          </p>
        )}
        {view.servers.length === 0 && mode === "" && <p className="set-hint perm-empty">No connectors yet. Add one, or paste the JSON from Claude Desktop or Cursor.</p>}
        <ul className="cx-list">
          {view.servers.map((server) => {
            const state = server.status.state;
            const expanded = !!open[server.id];
            if (editing === server.id) {
              return (
                <li key={server.id} className="cx-server is-editing">
                  <ServerForm
                    id={server.id}
                    initial={draftOf(server)}
                    onCancel={() => setEditing(null)}
                    onSaved={(next) => {
                      setView(next);
                      setEditing(null);
                    }}
                  />
                </li>
              );
            }
            return (
              <li key={server.id} className="cx-server">
                <div className="cx-row">
                  <span className={`cx-dot is-${state}`} title={STATE_LABEL[state]} aria-hidden="true" />
                  <div className="cx-main">
                    <div className="cx-name">
                      {server.name}
                      <span className="cx-badge">{server.transport === "stdio" ? "stdio" : "HTTP"}</span>
                      {state === "connected" && <span className="cx-count">{server.tools.length} {server.tools.length === 1 ? "tool" : "tools"}</span>}
                      <span className="cx-badge" title="Approval mode for this connector">
                        {server.approval === "ask" ? "Ask" : server.approval === "read_only" ? "Read-only" : "Always"}
                      </span>
                      {tempOverrides.some((o) => o.serverId === server.id) && (
                        <span className="cx-badge is-temp" title={tempOverrides.filter((o) => o.serverId === server.id).map((o) => o.toolName).join(", ")}>
                          {tempOverrides.filter((o) => o.serverId === server.id).length} temp allow
                        </span>
                      )}
                    </div>
                    <div className="cx-sub" title={server.summary}>{server.summary}</div>
                  </div>
                  <OrbSwitch
                    {...SWITCH}
                    checked={server.enabled}
                    ariaLabel={`${server.name} on`}
                    onChange={(checked: boolean) => void call("connectors_set_enabled", { id: server.id, enabled: checked })}
                  />
                </div>
                <div className={`cx-status is-${state}`}>
                  {STATE_LABEL[state]}
                  {server.status.info && state === "connected" ? ` · ${server.status.info}` : ""}
                  {server.status.error && (state === "error" || state === "needs_oauth") ? `: ${server.status.error}` : ""}
                </div>
                <div className="cx-tools-row">
                  <label className="cx-approval">
                    <span>Approval</span>
                    <select className="set-select" value={server.approval} onChange={(e) => void call("connectors_set_approval", { id: server.id, approval: e.target.value })}>
                      <option value="ask">Ask every call</option>
                      <option value="read_only">Allow read-only tools</option>
                      <option value="always">Always allow</option>
                    </select>
                  </label>
                  <span className="cx-grow" />
                  {confirm === server.id ? (
                    <span className="cx-confirm">
                      Remove {server.name}?
                      <button type="button" className="cx-danger" onClick={() => { setConfirm(null); void call("connectors_remove", { id: server.id }); }}>Remove</button>
                      <button type="button" onClick={() => setConfirm(null)}>Cancel</button>
                    </span>
                  ) : (
                    <span className="perm-buttons-inline">
                      <button type="button" onClick={() => void call("connectors_reconnect", { id: server.id })} disabled={state === "connecting"}>Reconnect</button>
                      <button type="button" onClick={() => { setEditing(server.id); setMode(""); }}>Edit</button>
                      <button type="button" onClick={() => setConfirm(server.id)}>Remove</button>
                    </span>
                  )}
                </div>
                {server.tools.length > 0 && (
                  <button type="button" className="cx-expand" aria-expanded={expanded} onClick={() => setOpen((o) => ({ ...o, [server.id]: !expanded }))}>
                    <span className="cx-chev" aria-hidden="true">{expanded ? "▾" : "▸"}</span>
                    {expanded ? "Hide tools" : `Show ${server.tools.length} tools`}
                    <span className="cx-count">{server.tools.filter((t) => t.enabled).length} on</span>
                  </button>
                )}
                {expanded && (
                  <ul className="cx-tools">
                    {server.tools.map((tool) => (
                      <li key={tool.name} className="cx-tool">
                        <div className="set-text">
                          <span className="cx-tool-name">
                            {tool.title || tool.name}
                            {tool.readOnly && <span className="cx-badge is-ro">read-only</span>}
                            {tool.always && server.approval === "ask" && <span className="cx-badge">always allowed</span>}
                          </span>
                          {tool.description && <p className="set-hint cx-desc" title={tool.description}>{tool.description}</p>}
                        </div>
                        <OrbSwitch
                          {...SWITCH}
                          checked={tool.enabled}
                          ariaLabel={`${tool.name} on`}
                          onChange={(checked: boolean) => void call("connectors_set_tool", { id: server.id, tool: tool.name, enabled: checked })}
                        />
                      </li>
                    ))}
                  </ul>
                )}
              </li>
            );
          })}
        </ul>
      </section>
      {error && <p className="error" role="alert">{error}</p>}
      <p className="set-hint perm-footer">
        Connector calls show as steps in the chat and in Permissions › Recent activity. OAuth sign-in isn't supported yet; servers that take an API key work through an env variable or an Authorization header.
      </p>
    </div>
  );
}
