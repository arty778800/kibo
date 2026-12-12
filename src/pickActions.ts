// What Grok is asked once the user picks a choice from the glass menu (Explain, Summarize, Translate,
// Rewrite). The choices themselves come from the action list (src/actions.json).

import { ACTION_BY_ID } from "./abilities";
import type { PickAction } from "./api";

export function pickLabel(action: PickAction): string {
  return ACTION_BY_ID.get(action)?.short ?? action;
}

/** Highlighted text: the prompt goes in front of the text itself. */
const TEXT_PROMPT: Record<string, string> = {
  explain: "Explain this plainly:",
  summarize: "Summarize this in a few sentences:",
  translate: "Translate this into natural English. If it is already English, translate it into Spanish.",
  rewrite: "Rewrite this so it reads clearly and naturally. Keep the meaning and the language. Reply with the rewritten text only:",
};

/** A snip or a window: what to do with the picture. */
const IMAGE_PROMPT: Record<string, string> = {
  explain: "Explain what this shows, plainly.",
  summarize: "Summarize what this shows in a few sentences.",
  translate: "Translate any text in this into natural English. If it is already English, translate it into Spanish.",
  rewrite: "Rewrite any text in this so it reads clearly and naturally. Keep the meaning and the language. Reply with the rewritten text only.",
};

export function textPrompt(action: PickAction): string {
  return TEXT_PROMPT[action] ?? TEXT_PROMPT.explain ?? "";
}

export function imagePrompt(action: PickAction): string {
  return IMAGE_PROMPT[action] ?? IMAGE_PROMPT.explain ?? "";
}
