// v0.8.21: the document tray. What a chat tab was given (context) and what Grok produced (outputs).
// One item type serves both stacks. Pictures and other session-only fields never reach disk:
// `persistable` strips them before the tab is saved with the chat history.

export type TrayKind = "image" | "text" | "snip" | "window" | "code" | "markdown" | "file";

export interface TrayItem {
  id: string;
  kind: TrayKind;
  name: string;
  /** Bytes. */
  size: number;
  /** Output only: the saved file in Sidekix's documents folder. */
  path?: string;
  /** A few lines to preview. Kept with the chat. */
  text?: string;
  /** Session only: the picture (data URL) of an image, snip or window capture. */
  thumb?: string;
  /** Session only: where a not-yet-sent context item is waiting, so the cross can take it back. */
  staged?: "attachment" | "draft";
  /** Session only: the text that was put in the message box. */
  stagedText?: string;
  at: number;
}

/** A tray item as it is saved with the chat: no picture, no session fields. */
export type StoredTrayItem = Omit<TrayItem, "thumb" | "staged" | "stagedText">;

export interface Tray {
  /** Newest first. */
  context: TrayItem[];
  /** Newest first. */
  outputs: TrayItem[];
}

export const EMPTY_TRAY: Tray = { context: [], outputs: [] };

/** The most items either stack keeps. */
export const TRAY_MAX = 30;

export function newItemId(): string {
  return `i${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

/** What goes to disk with the chat: no pictures, no session fields. */
export function persistable(items: TrayItem[]): StoredTrayItem[] {
  return items.map(({ id, kind, name, size, path, text, at }) => ({ id, kind, name, size, path, text, at }));
}

export function formatSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes < 10240 ? 1 : 0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** The size a data URL's picture would have as a file. */
export function dataUrlBytes(dataUrl: string): number {
  const comma = dataUrl.indexOf(",");
  const body = comma >= 0 ? dataUrl.slice(comma + 1) : dataUrl;
  return Math.floor((body.length * 3) / 4);
}

export function utf8Bytes(text: string): number {
  return new TextEncoder().encode(text).length;
}

export const KIND_LABEL: Record<TrayKind, string> = {
  image: "Image",
  text: "Text",
  snip: "Snip",
  window: "Window",
  code: "Code",
  markdown: "Markdown",
  file: "File",
};

/** Which of the source's grainy mesh gradients (`data-av`) sits behind a kind's icon. */
export const KIND_ART: Record<TrayKind, string> = {
  image: "6",
  text: "8",
  snip: "2",
  window: "10",
  code: "3",
  markdown: "7",
  file: "8",
};

const EXT: Record<string, string> = {
  js: "js", javascript: "js", jsx: "jsx", ts: "ts", typescript: "ts", tsx: "tsx", json: "json", html: "html", css: "css",
  py: "py", python: "py", rs: "rs", rust: "rs", go: "go", java: "java", c: "c", cpp: "cpp", "c++": "cpp", cs: "cs", csharp: "cs",
  sh: "sh", bash: "sh", zsh: "sh", shell: "sh", ps1: "ps1", powershell: "ps1", bat: "bat", sql: "sql", yaml: "yaml", yml: "yml",
  toml: "toml", xml: "xml", md: "md", markdown: "md", rb: "rb", php: "php", swift: "swift", kt: "kt", lua: "lua", diff: "diff",
};

/** A file name for a code block: "snippet.py". */
export function codeFileName(lang: string): string {
  return `snippet.${EXT[lang.toLowerCase()] ?? "txt"}`;
}

/** A file name for an exported answer: its first heading or words, "how-to-sort-a-list.md". */
export function answerFileName(markdown: string): string {
  const first = markdown.split("\n").find((line) => line.trim().length > 0) ?? "";
  const words = first
    .replace(/[`*_#>\[\]()]/g, " ")
    .toLowerCase()
    .split(/[^a-z0-9]+/)
    .filter(Boolean)
    .slice(0, 6)
    .join("-")
    .slice(0, 40)
    .replace(/-+$/, "");
  return `${words || "answer"}.md`;
}

/** The fenced code blocks of a reply, in order. */
export function codeBlocksOf(markdown: string): { lang: string; code: string }[] {
  const blocks: { lang: string; code: string }[] = [];
  const pattern = /```([\w+#-]*)[^\n]*\n([\s\S]*?)```/g;
  for (const match of markdown.matchAll(pattern)) {
    const code = (match[2] ?? "").replace(/\n$/, "");
    if (code.trim()) blocks.push({ lang: (match[1] ?? "").toLowerCase(), code });
  }
  return blocks;
}

/** A reply this long gets an "export as .md" button. */
export const LONG_ANSWER = 700;

export function preview(text: string, limit = 2000): string {
  return text.length > limit ? text.slice(0, limit) : text;
}
