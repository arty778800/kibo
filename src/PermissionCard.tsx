// v0.8.23: Grok asks before reading outside the allowed places, writing outside Sidekix's workspace,
// or overwriting a file. The card sits above the document tray until the user answers.
import type { PermissionAsk } from "./api";

const VERB: Record<PermissionAsk["action"], string> = {
  read: "read",
  write: "create",
  overwrite: "replace",
  mcp: "use",
  window: "use",
};

export function PermissionCards({ asks, onAnswer }: { asks: PermissionAsk[]; onAnswer: (key: number, decision: "allow" | "always" | "deny") => void }) {
  if (asks.length === 0) return null;
  return (
    <div className="perm-stack" role="region" aria-label="Permission requests">
      {asks.map((ask) => {
        if (ask.action === "window") {
          // v0.9.6: the window engagement skill wants to click and type in a window. Allow covers
          // that window until this request ends; there is no "always" for it.
          return (
            <div key={ask.key} className="perm-card" role="alertdialog" aria-label={`Allow Grok to click and type in ${ask.path}?`}>
              <div className="perm-title">
                Allow Grok to click and type in <b>{ask.path}</b>?
              </div>
              <div className="perm-path">{ask.server ? `${ask.server} · ` : ""}Only inside this window, until this request ends. Nothing is downloaded or installed.</div>
              {ask.args ? <pre className="perm-args">{ask.args}</pre> : null}
              <div className="perm-buttons">
                <button type="button" className="perm-allow" onClick={() => onAnswer(ask.key, "allow")}>
                  Allow
                </button>
                <button type="button" className="perm-deny" onClick={() => onAnswer(ask.key, "deny")}>
                  Deny
                </button>
              </div>
            </div>
          );
        }
        if (ask.action === "mcp") {
          // v0.8.26: a connector (MCP) tool: server, tool and the arguments Grok wants to send.
          return (
            <div key={ask.key} className="perm-card" role="alertdialog" aria-label={`Allow Grok to use ${ask.tool} from ${ask.server}?`}>
              <div className="perm-title">
                Allow Grok to use <b>{ask.tool}</b> from {ask.server}?
              </div>
              {ask.args && ask.args !== "{}" ? <pre className="perm-args">{ask.args}</pre> : <div className="perm-path">No arguments</div>}
              <div className="perm-buttons">
                <button type="button" className="perm-allow" onClick={() => onAnswer(ask.key, "allow")}>
                  Allow
                </button>
                <button type="button" className="perm-always" title={`Don't ask again for ${ask.tool}`} onClick={() => onAnswer(ask.key, "always")}>
                  Always allow this tool
                </button>
                <button type="button" className="perm-deny" onClick={() => onAnswer(ask.key, "deny")}>
                  Deny
                </button>
              </div>
            </div>
          );
        }
        const name = ask.path.split(/[\\/]/).pop() || ask.path;
        return (
          <div key={ask.key} className="perm-card" role="alertdialog" aria-label={`Allow Grok to ${VERB[ask.action]} ${name}?`}>
            <div className="perm-title">
              Allow Grok to {VERB[ask.action]} <b>{name}</b>?
            </div>
            <div className="perm-path" title={ask.path}>
              {ask.path}
            </div>
            <div className="perm-buttons">
              <button type="button" className="perm-allow" onClick={() => onAnswer(ask.key, "allow")}>
                Allow
              </button>
              {ask.folder && (
                <button type="button" className="perm-always" title={ask.folder} onClick={() => onAnswer(ask.key, "always")}>
                  Always allow this folder
                </button>
              )}
              <button type="button" className="perm-deny" onClick={() => onAnswer(ask.key, "deny")}>
                Deny
              </button>
            </div>
          </div>
        );
      })}
    </div>
  );
}
