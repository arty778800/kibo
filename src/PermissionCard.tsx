// v0.8.23: Grok asks before reading outside the allowed places, writing outside Sidekix's workspace,
// or overwriting a file. The card sits above the document tray until the user answers.
// v0.9.5.3: two or more waiting cards collapse into one compact card with a count, Allow all and
// Deny all, and an Expand toggle. Every card shows a 30 s countdown; unanswered cards are denied.
import { useEffect, useState } from "react";
import type { PermissionAsk } from "./api";
import { pendingLabel, secondsLeft, soonestLeft, stackView } from "./approvalStack";

const VERB: Record<PermissionAsk["action"], string> = {
  read: "read",
  write: "create",
  overwrite: "replace",
  mcp: "use",
  window: "use",
};

type Decision = "allow" | "always" | "deny";

/** A permission request plus when the card appeared (ms), for the countdown. */
export type TimedAsk = PermissionAsk & { askedAt: number };

function shortName(ask: PermissionAsk): string {
  if (ask.action === "mcp") return ask.tool || "connector tool";
  if (ask.action === "window") return ask.path;
  return ask.path.split(/[\\/]/).pop() || ask.path;
}

function useNow(active: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    setNow(Date.now());
    const timer = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(timer);
  }, [active]);
  return now;
}

function Countdown({ seconds }: { seconds: number }) {
  return (
    <span className={`perm-timer${seconds <= 5 ? " is-soon" : ""}`} aria-label={`Auto-denies in ${seconds} seconds`}>
      Auto-denies in {seconds}s
    </span>
  );
}

function SingleCard({ ask, now, onAnswer }: { ask: TimedAsk; now: number; onAnswer: (key: number, decision: Decision) => void }) {
  const timer = <Countdown seconds={secondsLeft(ask.askedAt, now)} />;
  if (ask.action === "window") {
    // v0.9.6: the window engagement skill wants to click and type in a window. Allow covers
    // that window until this request ends; there is no "always" for it.
    return (
      <div className="perm-card" role="alertdialog" aria-label={`Allow Grok to click and type in ${ask.path}?`}>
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
          {timer}
        </div>
      </div>
    );
  }
  if (ask.action === "mcp") {
    // v0.8.26: a connector (MCP) tool: server, tool and the arguments Grok wants to send.
    return (
      <div className="perm-card" role="alertdialog" aria-label={`Allow Grok to use ${ask.tool} from ${ask.server}?`}>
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
          {timer}
        </div>
      </div>
    );
  }
  const name = ask.path.split(/[\\/]/).pop() || ask.path;
  return (
    <div className="perm-card" role="alertdialog" aria-label={`Allow Grok to ${VERB[ask.action]} ${name}?`}>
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
        {timer}
      </div>
    </div>
  );
}

export function PermissionCards({
  asks,
  onAnswer,
  onAnswerAll,
}: {
  asks: TimedAsk[];
  onAnswer: (key: number, decision: Decision) => void;
  /** v0.9.5.3: answer every waiting card at once ("Allow all" / "Deny all"). */
  onAnswerAll?: (decision: "allow" | "deny") => void;
}) {
  const [expanded, setExpanded] = useState(false);
  const now = useNow(asks.length > 0);
  const view = stackView(asks.length, expanded);
  useEffect(() => {
    if (asks.length < 2 && expanded) setExpanded(false);
  }, [asks.length, expanded]);
  if (view === "none") return null;

  const answerAll = (decision: "allow" | "deny") => {
    if (onAnswerAll) onAnswerAll(decision);
    else for (const ask of asks) onAnswer(ask.key, decision);
    setExpanded(false);
  };

  if (view === "collapsed") {
    const names = asks.map(shortName);
    return (
      <div className="perm-stack" role="region" aria-label="Permission requests">
        <div className="perm-card perm-collapsed" role="alertdialog" aria-label={pendingLabel(asks.length)}>
          <button type="button" className="perm-summary" aria-expanded={false} onClick={() => setExpanded(true)} title="Show each request">
            <span className="perm-title">{pendingLabel(asks.length)}</span>
            <span className="perm-names">{names.join(", ")}</span>
            <span className="perm-expand">Expand</span>
          </button>
          <div className="perm-buttons">
            <button type="button" className="perm-allow" onClick={() => answerAll("allow")}>
              Allow all
            </button>
            <button type="button" className="perm-deny" onClick={() => answerAll("deny")}>
              Deny all
            </button>
            <Countdown seconds={soonestLeft(asks.map((a) => a.askedAt), now)} />
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="perm-stack" role="region" aria-label="Permission requests">
      {view === "expanded" && (
        <div className="perm-card perm-collapsed perm-expanded-head">
          <button type="button" className="perm-summary" aria-expanded={true} onClick={() => setExpanded(false)} title="Collapse into one card">
            <span className="perm-title">{pendingLabel(asks.length)}</span>
            <span className="perm-expand">Collapse</span>
          </button>
          <div className="perm-buttons">
            <button type="button" className="perm-allow" onClick={() => answerAll("allow")}>
              Allow all
            </button>
            <button type="button" className="perm-deny" onClick={() => answerAll("deny")}>
              Deny all
            </button>
          </div>
        </div>
      )}
      <div className="perm-list-cards">
        {asks.map((ask) => (
          <SingleCard key={ask.key} ask={ask} now={now} onAnswer={onAnswer} />
        ))}
      </div>
    </div>
  );
}
