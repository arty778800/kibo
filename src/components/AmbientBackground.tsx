import { useEffect, useState } from "react";

/** "drops" is the dark navy Drift look (default); "egg" is the brighter Halo look. Names kept for saved settings. */
export type AmbientShape = "drops" | "egg";

// Sidekix's own ambient dark-glass background (v0.8.33), behind the chat and settings in the panel.
// Pure CSS: three softly blurred light orbs drift slowly under a dark glass with a faint moving
// refraction sheen. Only `transform` and `opacity` animate, so the compositor does the work and
// the main thread stays idle; the animation is paused while the panel is closed or hidden, and
// dropped entirely for reduced motion.
export function AmbientBackground({ active, shape }: { active: boolean; shape: AmbientShape }) {
  const [visible, setVisible] = useState(() => !document.hidden);

  useEffect(() => {
    const onVisibility = () => setVisible(!document.hidden);
    document.addEventListener("visibilitychange", onVisibility);
    return () => document.removeEventListener("visibilitychange", onVisibility);
  }, []);

  return (
    <div className="orb-ambient" data-shape={shape} data-running={active && visible ? "1" : "0"} aria-hidden="true">
      <span className="oa-orb oa-a" />
      <span className="oa-orb oa-b" />
      <span className="oa-orb oa-c" />
      <span className="oa-sheen" />
    </div>
  );
}
