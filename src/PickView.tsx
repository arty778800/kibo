// The "pick" window: a small transparent window at the mouse that holds the Liquid Glass
// dropdown (Explain, Summarize, Translate). Rust creates it when something needs a choice,
// and hides it again when the choice is made or dismissed (see pick.rs).

import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { HugeiconsIcon } from "@hugeicons/react";
import { SparklesIcon } from "@hugeicons/core-free-icons";
import {
  GlassDropdownMenu,
  GlassDropdownMenuContent,
  GlassDropdownMenuItem,
  GlassDropdownMenuTrigger,
} from "@/components/liquid-glass/glass-dropdown-menu";
import { getSettings, type PickAction, type Settings } from "./api";
import { ACTIONS, iconFor, isShown, type ActionDef } from "./abilities";

/** The choices: the dropdown actions of the registry that Settings > Actions & Shortcuts leaves on. Never empty. */
async function menuChoices(): Promise<ActionDef[]> {
  const all = ACTIONS.filter((action) => action.pick && action.menu !== undefined);
  let settings: Settings | null = null;
  try {
    settings = await getSettings();
  } catch {
    settings = null;
  }
  const shown = all.filter((action) => isShown(action, settings));
  return shown.length ? shown : all.filter((action) => action.menu);
}

function PickMenu({ id, choices, onGone }: { id: number; choices: ActionDef[]; onGone: () => void }) {
  const trigger = useRef<HTMLDivElement>(null);
  const finished = useRef(false);

  function finish(action: PickAction | null) {
    if (finished.current) return;
    finished.current = true;
    void invoke("pick_done", { id, action }).finally(onGone);
  }

  useEffect(() => {
    let first = 0;
    let second = 0;
    let focused = false;
    let grace = 0;
    // The menu opens from a press on its trigger, so press it once the window is up.
    void invoke("pick_ready", { id }).catch(() => undefined);
    first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => trigger.current?.querySelector("button")?.click());
    });
    const onFocus = () => {
      focused = true;
      window.clearTimeout(grace);
    };
    // Clicking another app takes focus away: that means "never mind".
    const onBlur = () => {
      if (!focused) return;
      grace = window.setTimeout(() => {
        if (!document.hasFocus()) finish(null);
      }, 350);
    };
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    if (document.hasFocus()) focused = true;
    return () => {
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
      window.clearTimeout(grace);
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("blur", onBlur);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id]);

  return (
    <div className="pick-root">
      <div ref={trigger}>
        <GlassDropdownMenu
          tempo="quick"
          onOpenChange={(open: boolean) => {
            if (!open) window.setTimeout(() => finish(null), 220);
          }}
        >
          <GlassDropdownMenuTrigger className="orb-pick-chip text-white!">
            <HugeiconsIcon icon={SparklesIcon} />
            Ask Grok
          </GlassDropdownMenuTrigger>
          <GlassDropdownMenuContent className="orb-pick-menu text-white!">
            {choices.map((choice) => (
              <GlassDropdownMenuItem key={choice.id} onSelect={() => finish(choice.pick ?? choice.id)}>
                <HugeiconsIcon icon={iconFor(choice.icon)} />
                {choice.short ?? choice.label}
              </GlassDropdownMenuItem>
            ))}
          </GlassDropdownMenuContent>
        </GlassDropdownMenu>
      </div>
    </div>
  );
}

export function PickView() {
  const [open, setOpen] = useState<{ id: number; choices: ActionDef[] } | null>(null);

  useEffect(() => {
    document.documentElement.classList.add("pick-window");
    const openWith = (id: number) => void menuChoices().then((choices) => setOpen({ id, choices }));
    void invoke<number | null>("pick_current")
      .then((current) => current != null && openWith(current))
      .catch(() => undefined);
    const stop = listen<number>("pick-open", (event) => openWith(event.payload));
    return () => {
      void stop.then((unlisten) => unlisten());
    };
  }, []);

  if (open === null) return null;
  return <PickMenu key={open.id} id={open.id} choices={open.choices} onGone={() => setOpen(null)} />;
}
