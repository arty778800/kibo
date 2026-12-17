// Task-scoped temporary connector allows ("allow navigate and click for this task").
// One shared hook reads the active overrides from Rust and follows the `task-perms-changed` event,
// so the chat pill, the Connectors cards and Settings > Permissions all show the same thing.
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface TaskOverride {
  serverId: string;
  serverName: string;
  toolName: string;
  originalMode: "ask" | "read_only" | "always";
  overrideMode: "always_allow";
  taskId: string;
  scope: "task" | "conversation";
  grantedAtMs: number;
  expiresAtMs: number;
}

export function useTaskOverrides(): TaskOverride[] {
  const [items, setItems] = useState<TaskOverride[]>([]);
  useEffect(() => {
    let gone = false;
    let unlisten: (() => void) | undefined;
    const load = () =>
      invoke<TaskOverride[]>("get_task_permission_overrides")
        .then((list) => {
          if (!gone) setItems(list);
        })
        .catch(() => undefined);
    void load();
    void listen<TaskOverride[]>("task-perms-changed", (event) => {
      if (!gone) setItems(Array.isArray(event.payload) ? event.payload : []);
    }).then((off) => {
      if (gone) off();
      else unlisten = off;
    });
    // Expiry happens in Rust on the next read, so poll while something is shown.
    const timer = window.setInterval(() => void load(), 5000);
    return () => {
      gone = true;
      unlisten?.();
      window.clearInterval(timer);
    };
  }, []);
  return items;
}

function useNow(active: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [active]);
  return now;
}

export function remaining(expiresAtMs: number, now: number): string {
  const secs = Math.max(0, Math.ceil((expiresAtMs - now) / 1000));
  return `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, "0")}`;
}

export function revokeOverride(serverId: string, toolName: string) {
  return invoke("revoke_task_permission_override", { serverId, toolName }).catch(() => undefined);
}

export function revokeAllOverrides() {
  return invoke("clear_task_permission_overrides").catch(() => undefined);
}

/** Small pill above the chat's permission cards while temporary allows are active. */
export function TaskPermsPill() {
  const items = useTaskOverrides();
  const now = useNow(items.length > 0);
  if (items.length === 0) return null;
  return (
    <div className="task-perms-pill" role="status" aria-live="polite">
      <span className="cx-badge is-temp">
        {items.length} temp {items.length === 1 ? "allow" : "allows"}
      </span>
      <ul className="task-perms-list">
        {items.map((o) => (
          <li key={`${o.serverId}/${o.toolName}`}>
            <span title={`${o.serverName}: was ${o.originalMode === "read_only" ? "read-only" : o.originalMode}, ${o.scope === "task" ? "until this task ends" : "until the timeout"}`}>
              {o.toolName}
            </span>
            <span className="task-perms-time">{remaining(o.expiresAtMs, now)}</span>
            <button type="button" className="orb-plain" onClick={() => void revokeOverride(o.serverId, o.toolName)} aria-label={`Revoke temporary allow for ${o.toolName}`}>
              Revoke
            </button>
          </li>
        ))}
      </ul>
      {items.length > 1 && (
        <button type="button" onClick={() => void revokeAllOverrides()}>Revoke all</button>
      )}
    </div>
  );
}

/** Settings > Permissions: "Temporary overrides" section. */
export function TaskPermsSection() {
  const items = useTaskOverrides();
  const now = useNow(items.length > 0);
  return (
    <section className="set-card" aria-labelledby="perm-temp">
      <div className="perm-heading-row">
        <h3 id="perm-temp" className="perm-heading">Temporary overrides</h3>
        {items.length > 0 && (
          <div className="perm-buttons-inline">
            <button type="button" onClick={() => void revokeAllOverrides()}>Revoke all</button>
          </div>
        )}
      </div>
      {items.length === 0 ? (
        <p className="set-hint perm-empty">None. Say "allow navigate and click for this task" to let connector tools run without asking for one task (at most 10 minutes).</p>
      ) : (
        <ul className="perm-list">
          {items.map((o) => (
            <li key={`${o.serverId}/${o.toolName}`} className="perm-folder-row">
              <div className="set-text">
                <span className="cx-tool-name">
                  {o.serverName} · {o.toolName}
                  <span className="cx-badge is-temp">always allowed for now</span>
                </span>
                <p className="set-hint">
                  Was {o.originalMode === "read_only" ? "read-only" : o.originalMode} · {o.scope === "task" ? "until this task ends or " : ""}
                  {remaining(o.expiresAtMs, now)} left
                </p>
              </div>
              <button type="button" onClick={() => void revokeOverride(o.serverId, o.toolName)}>Revoke</button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export function useRevokeOne() {
  return useCallback((serverId: string, toolName: string) => revokeOverride(serverId, toolName), []);
}
