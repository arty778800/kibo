// "Analyze this window" and friends, typed or spoken. Matched here on the PC, next to the
// media intents, so the phrase itself triggers a capture of the window the user was using.
// A specific question about the window ("what does this error mean") is passed on to Grok.

export interface WindowIntent {
  /** the user's own question, or null for the default "explain what's on screen". */
  question: string | null;
}

const PLAIN: RegExp[] = [
  /^(?:analy[sz]e|explain|summari[sz]e|describe|read|look at)(?: (?:this|the|my|current))? (?:window|screen|page|tab|app)$/,
  /^(?:analy[sz]e|explain|summari[sz]e|describe) (?:this|that)$/,
  /^(?:whats|what is) on (?:my|the|this) screen$/,
  /^what am i looking at$/,
  /^(?:can you )?(?:see|look at) (?:my|this|the) (?:screen|window|page)$/,
];

/** Questions that point at something on screen. */
const POINTS_AT = /\b(?:this|my|the current) (?:window|screen|page|tab|error|message|dialog|popup|code)\b|\bon (?:my|the) screen\b/;

function normalize(text: string): string {
  return text
    .toLowerCase()
    .replace(/['’]/g, "")
    .replace(/[^a-z0-9\s]+/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^(?:hey |ok |okay )?(?:orb |grok )?/, "")
    .replace(/^(?:please |can you |could you )/, "")
    .replace(/ please$/, "")
    .trim();
}

export function windowIntent(text: string): WindowIntent | null {
  const plain = normalize(text);
  if (!plain || plain.length > 140) return null;
  if (PLAIN.some((pattern) => pattern.test(plain))) return { question: null };
  if (POINTS_AT.test(plain) && plain.split(" ").length >= 3) return { question: text.trim() };
  return null;
}
