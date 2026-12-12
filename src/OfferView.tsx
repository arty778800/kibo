// "Want help with this?" beside the orb, after an app showed an error dialog. Nothing is
// captured unless Yes is clicked. It hides itself after 30 seconds.

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Room around the bubble for its shadow, in CSS px. Must match .tip-root padding. */
const MARGIN = 8;

interface Offer {
  hwnd: number;
  title: string;
}

export function OfferView() {
  const [offer, setOffer] = useState<Offer | null>(null);
  const [round, setRound] = useState(0);
  const bubbleRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    document.documentElement.classList.add("tip-window");
    void invoke<Offer | null>("offer_current")
      .then((current) => current && setOffer(current))
      .catch(() => undefined);
    const stop = listen<Offer>("offer-text", (event) => {
      setOffer(event.payload);
      setRound((value) => value + 1);
    });
    return () => {
      void stop.then((unlisten) => unlisten());
    };
  }, []);

  useLayoutEffect(() => {
    const bubble = bubbleRef.current;
    if (!bubble || !offer) return;
    const rect = bubble.getBoundingClientRect();
    void invoke("offer_place", {
      width: Math.ceil(rect.width) + MARGIN * 2,
      height: Math.ceil(rect.height) + MARGIN * 2,
    }).catch(() => undefined);
    const timer = window.setTimeout(() => answer(false), 30_000);
    return () => window.clearTimeout(timer);
  }, [offer, round]);

  function answer(yes: boolean) {
    setOffer(null);
    void invoke("offer_answer", { yes }).catch(() => undefined);
  }

  if (!offer) return null;
  return (
    <div className="tip-root">
      <div ref={bubbleRef} className="tip-bubble offer-bubble" role="alertdialog" aria-labelledby="offer-head">
        <p id="offer-head" className="tip-head">
          Want help with this?
        </p>
        <p className="tip-note">{offer.title}</p>
        <div className="offer-actions">
          <button type="button" onClick={() => answer(true)}>
            Yes
          </button>
          <button type="button" className="offer-quiet" onClick={() => answer(false)}>
            Dismiss
          </button>
        </div>
      </div>
    </div>
  );
}
