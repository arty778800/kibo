// Checks the action list (src/actions.json) against the code that uses it. Run: npm run check:actions
// - every entry is well formed, ids are unique, every default shortcut is used once
// - every icon exists in @hugeicons/core-free-icons and in the icon table of src/abilities.ts
// - every action has a handler in App.tsx (or is a setting row, or one Rust runs itself)
// - every dropdown choice has a prompt in src/pickActions.ts
// - every voice phrase compiles, and sample phrases land on the right action
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const actions = JSON.parse(read("src/actions.json"));
const problems = [];
const bad = (message) => problems.push(message);

const ids = new Set();
const chords = new Map();
for (const a of actions) {
  for (const key of ["id", "label", "icon", "category"]) if (!a[key] || typeof a[key] !== "string") bad(`${a.id ?? "?"}: missing ${key}`);
  if (ids.has(a.id)) bad(`duplicate id ${a.id}`);
  ids.add(a.id);
  if (a.hotkey) {
    const key = a.hotkey.toLowerCase();
    if (chords.has(key)) bad(`${a.id} and ${chords.get(key)} share the default shortcut ${a.hotkey}`);
    chords.set(key, a.id);
  }
  if (a.setting && (!a.gesture || a.hotkey)) bad(`${a.id}: a setting row needs a gesture and no hotkey`);
  if (a.pick && a.menu === undefined) bad(`${a.id}: a dropdown choice needs "menu"`);
}

const icons = require("@hugeicons/core-free-icons");
const abilitiesSrc = read("src/abilities.ts");
const table = abilitiesSrc.slice(abilitiesSrc.indexOf("const ICONS"), abilitiesSrc.indexOf("export function iconFor"));
for (const a of actions) {
  if (!(a.icon in icons)) bad(`${a.id}: icon ${a.icon} is not in @hugeicons/core-free-icons`);
  if (!new RegExp(`\\b${a.icon}\\b`).test(table)) bad(`${a.id}: icon ${a.icon} is not in the icon table of src/abilities.ts`);
}

const app = read("src/App.tsx");
const start = app.indexOf("const runners: Record<string, ActionRunner> = {");
const end = app.indexOf("const runnersRef", start);
const block = app.slice(start, end);
const handled = new Set([...block.matchAll(/^ {4}(?:"([a-z-]+)"|([a-zA-Z]+)):/gm)].map((m) => m[1] ?? m[2]));
for (const a of actions) {
  if (a.setting) {
    if (handled.has(a.id)) bad(`${a.id}: a setting row must not also have a handler`);
  } else if (!handled.has(a.id)) bad(`${a.id}: no handler in App.tsx`);
}
for (const id of handled) if (!ids.has(id)) bad(`App.tsx has a handler for ${id}, which is not in actions.json`);

const picks = read("src/pickActions.ts");
for (const a of actions.filter((x) => x.pick)) {
  const n = picks.split(new RegExp(`\\b${a.pick}:`)).length - 1;
  if (n < 2) bad(`${a.pick}: needs a text prompt and an image prompt in src/pickActions.ts`);
}

const intents = read("src/intents.ts");
const target = /const TARGET =\s*"([^"]+)"/.exec(intents)?.[1];
if (!target) bad("could not read TARGET from src/intents.ts");
const compiled = [];
for (const a of actions)
  for (const phrase of a.phrases ?? []) {
    try {
      compiled.push([a.id, new RegExp(phrase.replace("{target}", target ?? ""))]);
    } catch (err) {
      bad(`${a.id}: phrase ${phrase} does not compile (${err.message})`);
    }
  }
const first = (text) => compiled.find(([, re]) => re.test(text))?.[0] ?? null;
const samples = [
  ["snip", "snip"],
  ["take a screenshot", "snip"],
  ["capture the screen", "snip"],
  ["summarize the highlighted text", "summarize"],
  ["explain the selected text", "explain"],
  ["translate what i highlighted", "translate"],
  ["rewrite the selection", "rewrite"],
  ["act on the highlighted text", "selection"],
  ["new chat", "new-chat"],
  ["open settings", "settings"],
  ["open the command palette", "palette"],
  ["mute", "mute"],
  ["open notepad", "open-app"],
  ["launch visual studio code", "open-app"],
  ["hows my pc", "pc-stats"],
  ["pc stats", "pc-stats"],
  ["attach a file", "attach-file"],
  ["switch companion", "switch-companion"],
  ["save that", "save-output"],
  ["export the last answer as a file", "save-output"],
  ["clear context", "clear-context"],
  ["remove the attachments", "clear-context"],
  ["explain this", null],
  ["what is the capital of france", null],
  ["summarize this article for me", null],
];
for (const [text, want] of samples) {
  const got = first(text);
  if (got !== want) bad(`phrase "${text}" went to ${got}, expected ${want}`);
}

if (problems.length) {
  console.error(`check-actions: ${problems.length} problem(s)\n - ${problems.join("\n - ")}`);
  process.exit(1);
}
console.log(`check-actions: ${actions.length} actions OK (${handled.size} handlers, ${compiled.length} phrases)`);
