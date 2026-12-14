import { useEffect, useState, type ButtonHTMLAttributes } from "react";
import { ArrowUp, Mic, Paperclip, Square, Volume2, VolumeX, X } from "lucide-react";
import { HugeiconsIcon } from "@hugeicons/react";
import { AiViewIcon, ScissorsIcon } from "@hugeicons/core-free-icons";
import { MicCluster, ShimmerText, VoiceSurface, type VoiceState } from "@/components/orb/VoiceBar";
import { GlassPopoverClose } from "@/components/liquid-glass/glass-popover";
import { liveLevel } from "./voice";

type PreviewProps = Pick<
  ButtonHTMLAttributes<HTMLButtonElement>,
  "onPointerEnter" | "onPointerLeave" | "onFocus" | "onBlur"
>;

interface ComposerProps {
  draft: string;
  placeholder: string;
  busy: boolean;
  /** Sidekix is working on something (a job checklist is running). */
  working: boolean;
  /** Grok is still writing its answer. */
  streaming: boolean;
  /** The mic is recording (Right Shift push-to-talk, the talk shortcut or the mic button). */
  listening: boolean;
  /** Grok's voice is playing. */
  speaking: boolean;
  muted: boolean;
  canSend: boolean;
  onDraft: (value: string) => void;
  onSend: () => void;
  onStop: () => void;
  onMic: () => void;
  onToggleMute: () => void;
  onQuick: (id: "snip" | "analyze" | "attach-file") => void;
  preview: PreviewProps;
  onPreview: (on: boolean) => void;
}

/**
 * v0.8.16: the message bar. One glass surface holds the text box and its buttons. Since v0.8.34 the
 * surface is Sidekix's own VoiceSurface: a light wave along its bottom edge, voice-shaped while listening
 * or replying (the real mic or speech level), a sweeping glow while Grok thinks, and nothing (no
 * frames at all) at rest. The mute button slides out beside the mic.
 *
 * It is its own component so the 15 Hz level sampling re-renders only this bar, not the thread.
 */
export function Composer({
  draft,
  placeholder,
  busy,
  working,
  streaming,
  listening,
  speaking,
  muted,
  canSend,
  onDraft,
  onSend,
  onStop,
  onMic,
  onToggleMute,
  onQuick,
  preview,
  onPreview,
}: ComposerProps) {
  const [level, setLevel] = useState(0);
  const [hover, setHover] = useState(false);

  // Mic or speech level, sampled 15 times a second only while it is moving.
  const live = listening || speaking;
  useEffect(() => {
    if (!live) {
      setLevel(0);
      return;
    }
    const timer = window.setInterval(() => {
      const next = Math.round(Math.min(1, liveLevel() * 2.2) * 20) / 20;
      setLevel((current) => (current === next ? current : next));
    }, 66);
    return () => window.clearInterval(timer);
  }, [live]);

  const state: VoiceState = listening
    ? "listening"
    : streaming || speaking
      ? "generating"
      : busy || working
        ? "thinking"
        : "idle";

  let status: React.ReactNode = null;
  if (state === "listening") status = <span>Listening…</span>;
  else if (state === "thinking") status = <ShimmerText>Thinking…</ShimmerText>;
  else if (state === "generating") status = <span>{speaking ? "Speaking…" : "Replying…"}</span>;
  else if (draft.trim()) status = <span className="opacity-70">Enter to send</span>;

  return (
    <form
      className="composer-bar"
      onSubmit={(event) => {
        event.preventDefault();
        onSend();
      }}
    >
      <label className="sr-only" htmlFor="composer">
        Message
      </label>
      <VoiceSurface
        state={state}
        level={live ? level : null}
        waveHeight={46}
        className="composer-surface"
        contentClassName="flex flex-col gap-1 px-3 pt-2 pb-1.5"
      >
        <textarea
          id="composer"
          rows={2}
          maxLength={8000}
          autoFocus
          enterKeyHint="send"
          title="Enter sends. Shift+Enter adds a line."
          placeholder={placeholder}
          value={draft}
          disabled={busy}
          onChange={(event) => onDraft(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              onSend();
            }
          }}
        />
        <div className="composer-row">
          <GlassPopoverClose
            className="cmp-icon"
            aria-label="Snip part of my screen"
            title="Snip part of my screen"
            onClick={() => onQuick("snip")}
          >
            <HugeiconsIcon icon={ScissorsIcon} size={18} />
          </GlassPopoverClose>
          <button
            type="button"
            className="orb-plain cmp-icon"
            aria-label="Attach a file"
            title="Attach a file (PDF, Word, Excel and PowerPoint become Markdown)"
            disabled={busy}
            onClick={() => onQuick("attach-file")}
          >
            <Paperclip size={17} />
          </button>
          <button
            type="button"
            className="orb-plain cmp-icon"
            aria-label="Analyze window"
            title="Analyze window"
            disabled={busy}
            {...preview}
            onClick={() => {
              onPreview(false);
              onQuick("analyze");
            }}
          >
            <HugeiconsIcon icon={AiViewIcon} size={18} />
          </button>
          <span className="composer-status" aria-live="polite">
            {status}
          </span>
          {streaming ? (
            <button type="button" className="orb-plain cmp-icon cmp-send" onClick={onStop} aria-label="Stop Grok's reply" title="Stop">
              <Square size={14} fill="currentColor" />
            </button>
          ) : (
            <button type="submit" className="orb-plain cmp-icon cmp-send" disabled={!canSend} aria-label="Send" title="Send">
              <ArrowUp size={18} />
            </button>
          )}
          <span
            className="orb-plain composer-cluster"
            onPointerEnter={() => setHover(true)}
            onPointerLeave={() => setHover(false)}
            onFocus={() => setHover(true)}
            onBlur={() => setHover(false)}
          >
            <MicCluster
              expanded={live || muted || hover}
              primaryLabel={listening ? "Stop listening and send" : "Talk to Grok"}
              secondaryLabel={muted ? "Turn Grok's voice on" : "Mute Grok's voice"}
              primaryIcon={listening ? <X className="h-[17px] w-[17px]" /> : <Mic className="h-[18px] w-[18px]" />}
              secondaryIcon={
                muted ? <VolumeX className="h-[18px] w-[18px]" /> : <Volume2 className="h-[18px] w-[18px]" />
              }
              onPrimaryClick={onMic}
              onSecondaryClick={onToggleMute}
            />
          </span>
        </div>
      </VoiceSurface>
    </form>
  );
}
