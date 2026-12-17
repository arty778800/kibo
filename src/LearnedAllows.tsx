// v0.9.5.2: Settings > Permissions > "Learned allows". Browser site-permission popups the user
// answered by hand before a task that succeeded. They only produce a reminder
// ("Remembered: you allowed this before — allow again?") the next time; nothing is allowed by itself.
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface LearnedAllow {
  site: string;
  permissionKind: string;
  label: string;
  learnedAtMs: number;
  lastUsedMs: number;
  allowCount: number;
}

function errorText(err: unknown): string {
  return typeof err === "string" ? err : err instanceof Error ? err.message : String(err);
}

export function LearnedAllowsSection() {
  const [items, setItems] = useState<LearnedAllow[]>([]);
  const [error, setError] = useState("");

  const refresh = useCallback(() => {
    invoke<LearnedAllow[]>("get_learned_allows")
      .then((list) => setItems(list))
      .catch((err: unknown) => setError(errorText(err)));
  }, []);

  useEffect(() => {
    refresh();
    const un = listen<LearnedAllow[]>("learned-allows", (event) => setItems(event.payload));
    return () => {
      void un.then((f) => f());
    };
  }, [refresh]);

  async function remove(site: string, permissionKind: string) {
    try {
      setItems(await invoke<LearnedAllow[]>("remove_learned_allow_entry", { site, permissionKind }));
      setError("");
    } catch (err) {
      setError(errorText(err));
    }
  }

  async function clearAll() {
    try {
      setItems(await invoke<LearnedAllow[]>("clear_learned_allows_all"));
      setError("");
    } catch (err) {
      setError(errorText(err));
    }
  }

  return (
    <section className="set-card" aria-labelledby="perm-learned">
      <div className="perm-heading-row">
        <h3 id="perm-learned" className="perm-heading">Learned allows</h3>
        {items.length > 0 && (
          <div className="perm-buttons-inline">
            <button type="button" onClick={() => void clearAll()}>Clear all</button>
          </div>
        )}
      </div>
      <p className="set-hint">
        Browser site permissions you allowed by hand before a task that worked (up to 50). Next time the same site asks for the
        same permission, Sidekix reminds you: "Remembered: you allowed this before — allow again?" You still answer the popup
        yourself. Never used for UAC, security, sign-in, download or installer dialogs.
      </p>
      {error && <p className="set-hint">{error}</p>}
      {items.length === 0 ? (
        <p className="set-hint perm-empty">None yet.</p>
      ) : (
        <ul className="perm-list">
          {items.map((e) => (
            <li key={e.site + "/" + e.permissionKind} className="perm-folder-row">
              <div className="set-text">
                <span className="cx-tool-name">
                  {e.site} · {e.permissionKind.replace("_", " ")}
                  {e.allowCount > 1 && <span className="cx-badge">×{e.allowCount}</span>}
                </span>
                <p className="set-hint" title={e.label}>
                  {e.label || "Site permission"} · last {new Date(e.lastUsedMs).toLocaleString()}
                </p>
              </div>
              <button type="button" onClick={() => void remove(e.site, e.permissionKind)} aria-label={"Remove " + e.site + " " + e.permissionKind}>
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
