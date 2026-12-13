// A quick scan and a check over the orb, about 1.2 seconds, on the first launch of each day.
// It uses SmoothUI's Unlock Face ID in controlled mode and nothing else happens behind it.

import { useEffect, useState } from "react";
import UnlockFaceId, { type UnlockStatus } from "@/components/smoothui/unlock-face-id";

const DAY_KEY = "orb.launchFaceDay";
const SCAN_MS = 600;
const FADE_AT_MS = 1000;
const END_MS = 1250;

/** True once per calendar day, and never when the system asks for reduced motion. */
export function shouldPlayLaunchFace(): boolean {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return false;
  const today = new Date().toLocaleDateString("en-CA");
  try {
    if (window.localStorage.getItem(DAY_KEY) === today) return false;
    window.localStorage.setItem(DAY_KEY, today);
  } catch {
    return false;
  }
  return true;
}

export function LaunchFace({ onDone }: { onDone: () => void }) {
  const [status, setStatus] = useState<UnlockStatus>("scanning");
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    const timers = [
      window.setTimeout(() => setStatus("success"), SCAN_MS),
      window.setTimeout(() => setLeaving(true), FADE_AT_MS),
      window.setTimeout(onDone, END_MS),
    ];
    return () => timers.forEach((timer) => window.clearTimeout(timer));
    // onDone is a stable state setter call; the sequence must run once.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className={leaving ? "launch-face orb-plain is-leaving" : "launch-face orb-plain"} aria-hidden="true">
      <UnlockFaceId status={status} size={72} label="Starting Sidekix" />
    </div>
  );
}
