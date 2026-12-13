// Plain media commands typed or spoken to Sidekix. These never go to Grok: a short phrase
// that is only a media command is handled on the PC, and everything else goes on as usual.

export type MediaIntent = "pause" | "play" | "next" | "previous" | "whats-playing";

const THING = "(?:the |this |that |my )?(?:music|song|songs|track|tracks|playback|media|video|audio)";

const PATTERNS: [MediaIntent, RegExp][] = [
  ["pause", new RegExp(`^(?:pause|stop)(?: ${THING})?$`)],
  ["pause", new RegExp(`^(?:stop|pause) (?:playing|playback)(?: ${THING})?$`)],
  ["play", new RegExp(`^(?:play|resume|unpause|continue)(?: ${THING})?$`)],
  ["next", new RegExp(`^(?:next|skip)(?: ${THING})?$`)],
  ["next", new RegExp(`^(?:play )?(?:the )?next (?:song|track)$`)],
  ["previous", new RegExp(`^(?:previous|prev|last|go back)(?: ${THING})?$`)],
  ["previous", new RegExp(`^(?:play )?(?:the )?(?:previous|last) (?:song|track)$`)],
  ["previous", new RegExp(`^(?:go back|back) (?:a |one )?(?:song|track)$`)],
  [
    "whats-playing",
    /^(?:whats|what is) (?:playing|this song|this track|that song|on)(?: right now| now)?$/,
  ],
  ["whats-playing", /^what (?:song|track|music) (?:is this|is playing|is that)(?: right now| now)?$/],
  ["whats-playing", /^what am i listening to(?: right now| now)?$/],
];

export function mediaIntent(text: string): MediaIntent | null {
  const plain = text
    .toLowerCase()
    .replace(/['’]/g, "")
    .replace(/[^a-z0-9\s]+/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^(?:hey |ok |okay )?(?:orb |grok )?/, "")
    .replace(/^please /, "")
    .replace(/ please$/, "")
    .trim();
  if (!plain || plain.length > 40) return null;
  for (const [intent, pattern] of PATTERNS) {
    if (pattern.test(plain)) return intent;
  }
  return null;
}
