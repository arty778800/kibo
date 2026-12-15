// First-run setup for someone who is not a developer.
// It is skipped when a key is already saved.

import { useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import UnlockFaceId, { type UnlockStatus } from "@/components/smoothui/unlock-face-id";
import { errorText, getSettings, saveSettings, testApiKey, type Settings } from "./api";
import { liveLevel, startMic, stopMic } from "./voice";

/** Shown when xAI turns the key down. It never includes the key. */
const KEY_ERROR = "That key didn't work. Check it and try again.";
/** The scan stays up at least this long, so a fast answer doesn't flash by. */
const SCAN_MIN_MS = 700;
const ADVANCE_MS = 900;

interface WizardProps {
  onDone: (settings: Settings) => void;
}

export function Wizard({ onDone }: WizardProps) {
  const [step, setStep] = useState(0);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState("");
  const [face, setFace] = useState<UnlockStatus>("idle");
  const [level, setLevel] = useState(0);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void getSettings()
      .then((loaded) =>
        setSettings({
          ...loaded,
          talkMode: loaded.talkMode || "hold",
          launchAtLogin: true,
        }),
      )
      .catch((err: unknown) => setError(errorText(err)));
  }, []);

  useEffect(() => {
    if (step !== 3) return;
    let frame = 0;
    let stopped = false;
    void startMic().catch((err: unknown) => setError(errorText(err)));
    const loop = () => {
      if (stopped) return;
      setLevel(liveLevel());
      frame = requestAnimationFrame(loop);
    };
    frame = requestAnimationFrame(loop);
    return () => {
      stopped = true;
      cancelAnimationFrame(frame);
      void stopMic().catch(() => undefined);
    };
  }, [step]);

  if (!settings) {
    return <p className="hint">{error || "Loading…"}</p>;
  }

  function patch(partial: Partial<Settings>) {
    setSettings((current) => (current ? { ...current, ...partial } : current));
  }

  /** Tests the key against xAI. With `advance`, a good key moves on to the next step. */
  async function checkKey(advance: boolean) {
    if (!settings || face === "scanning" || face === "success") return;
    if (settings.apiKey.trim().length < 8) return;
    setError("");
    setFace("scanning");
    const [result] = await Promise.allSettled([
      testApiKey(settings.apiKey),
      new Promise((resolve) => window.setTimeout(resolve, SCAN_MIN_MS)),
    ]);
    if (result.status === "fulfilled") {
      setFace("success");
      if (advance) window.setTimeout(() => setStep((value) => (value === 0 ? 1 : value)), ADVANCE_MS);
    } else {
      setFace("error");
    }
  }

  async function finish() {
    if (!settings) return;
    setBusy(true);
    setError("");
    try {
      const saved = await saveSettings({ ...settings, wizardDone: true });
      onDone(saved);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form
      className="wizard"
      onSubmit={(event) => {
        event.preventDefault();
        if (step === 0 && face !== "success") void checkKey(true);
        else if (step < 3) setStep((value) => value + 1);
        else void finish();
      }}
    >
      <p className="who">Step {step + 1} of 4</p>
      {step === 0 && (
        <>
          <h2>Welcome to Sidekix</h2>
          <p className="hint">
            Paste your xAI API key to start talking. Create one at console.x.ai, under API Keys. A
            SuperGrok subscription does not include API credits.
          </p>
          <UnlockFaceId
            className="wizard-face orb-plain"
            errorMessage={KEY_ERROR}
            label="Check the key"
            onScan={() => void checkKey(false)}
            size={72}
            status={face}
          />
          <p className={face === "error" ? "wizard-face-line is-error" : "wizard-face-line"} role="status">
            {face === "scanning" && "Checking the key with xAI…"}
            {face === "success" && "Connected. Grok accepted the key."}
            {face === "error" && KEY_ERROR}
          </p>
          <label htmlFor="wizard-key">xAI API key</label>
          <input
            id="wizard-key"
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={settings.apiKey}
            onChange={(event) => {
              patch({ apiKey: event.target.value });
              if (face === "error" || face === "success") setFace("idle");
            }}
            autoFocus
          />
          <div className="settings-actions">
            <button
              type="button"
              onClick={() => void openUrl("https://console.x.ai/").catch((err: unknown) => setError(errorText(err)))}
            >
              Open console.x.ai
            </button>
          </div>
        </>
      )}
      {step === 1 && (
        <>
          <h2>Who is this for?</h2>
          <label htmlFor="wizard-name">Name</label>
          <input
            id="wizard-name"
            value={settings.userName}
            onChange={(event) => patch({ userName: event.target.value })}
            autoFocus
          />
          <label htmlFor="wizard-about">About me, optional</label>
          <textarea
            id="wizard-about"
            rows={4}
            placeholder="What should Grok know? Leave this blank if you want."
            value={settings.aboutMe}
            onChange={(event) => patch({ aboutMe: event.target.value })}
          />
        </>
      )}
      {step === 2 && (
        <>
          <h2>Talk key</h2>
          <p className="hint">
            Hold the Right Shift key to talk. A keyboard macro button can hold Right Shift for you.
            A short tap still types capital letters. Ctrl+Shift+V also works.
          </p>
          <div className="check">
            <input
              id="talk-hold"
              type="radio"
              name="talk"
              checked={settings.talkMode !== "toggle"}
              onChange={() => patch({ talkMode: "hold" })}
            />
            <label htmlFor="talk-hold">Hold Right Shift to talk</label>
          </div>
          <div className="check">
            <input
              id="talk-toggle"
              type="radio"
              name="talk"
              checked={settings.talkMode === "toggle"}
              onChange={() => patch({ talkMode: "toggle" })}
            />
            <label htmlFor="talk-toggle">Tap Right Shift to start and stop</label>
          </div>
        </>
      )}
      {step === 3 && (
        <>
          <h2>Microphone</h2>
          <p className="hint">Say something. The bar should move. Allow the microphone if Windows asks.</p>
          <div className="meter" aria-hidden="true">
            <span style={{ width: `${Math.round(level * 100)}%` }} />
          </div>
          <div className="check">
            <input
              id="wizard-mute"
              type="checkbox"
              checked={!settings.muted}
              onChange={(event) => patch({ muted: !event.target.checked })}
            />
            <label htmlFor="wizard-mute">Speak Grok's replies aloud</label>
          </div>
          <div className="check">
            <input
              id="wizard-login"
              type="checkbox"
              checked={settings.launchAtLogin}
              onChange={(event) => patch({ launchAtLogin: event.target.checked })}
            />
            <label htmlFor="wizard-login">Start Sidekix when you sign in</label>
          </div>
        </>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="settings-actions">
        {step > 0 && (
          <button type="button" onClick={() => setStep((value) => value - 1)}>
            Back
          </button>
        )}
        <button
          type="submit"
          disabled={busy || (step === 0 && (face === "scanning" || settings.apiKey.trim().length < 8))}
        >
          {step === 3 ? "Finish" : step === 0 && face !== "success" ? "Check key" : "Next"}
        </button>
        {step === 0 && (
          <button
            type="button"
            className="wizard-local"
            disabled={busy}
            onClick={() => {
              void saveSettings({ ...settings, wizardDone: true })
                .then((saved) => onDone(saved))
                .catch(() => setError("Couldn't save. Try again."));
            }}
          >
            I'll use a local model (add it in Settings)
          </button>
        )}
      </div>
    </form>
  );
}
