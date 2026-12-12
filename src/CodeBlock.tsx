// v0.8.6: fenced code blocks in Grok's replies, with a light regex highlighter and a copy button.
// Highlighting only runs when a block renders; nothing runs at idle.

import { isValidElement, useState, type ReactNode } from "react";
import { AnimatePresence, motion } from "motion/react";
import { HugeiconsIcon } from "@hugeicons/react";
import { Copy01Icon, Download04Icon } from "@hugeicons/core-free-icons";

export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

const COPY_SPRING = { type: "spring", stiffness: 520, damping: 24 } as const;

/** v0.8.18: springs on hover and press; the copy icon turns into a check that draws itself. */
export function CopyButton({ text, label, className = "" }: { text: string; label: string; className?: string }) {
  const [done, setDone] = useState(false);
  return (
    <motion.button
      type="button"
      className={`copy-btn orb-plain${done ? " is-done" : ""} ${className}`}
      aria-label={done ? "Copied" : label}
      title={done ? "Copied" : label}
      whileHover={{ scale: 1.06 }}
      whileTap={{ scale: 0.9 }}
      transition={COPY_SPRING}
      onClick={() => {
        void copyText(text).then((ok) => {
          if (!ok) return;
          setDone(true);
          window.setTimeout(() => setDone(false), 1600);
        });
      }}
    >
      <span className="copy-ico" aria-hidden="true">
        <AnimatePresence mode="popLayout" initial={false}>
          {done ? (
            <motion.svg
              key="ok"
              viewBox="0 0 16 16"
              width="14"
              height="14"
              initial={{ scale: 0.3, opacity: 0, rotate: -40 }}
              animate={{ scale: 1, opacity: 1, rotate: 0 }}
              exit={{ scale: 0.3, opacity: 0 }}
              transition={COPY_SPRING}
            >
              <motion.path
                d="M3.4 8.6l3 3 6.2-7"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.9"
                strokeLinecap="round"
                strokeLinejoin="round"
                initial={{ pathLength: 0 }}
                animate={{ pathLength: 1 }}
                transition={{ duration: 0.3, ease: "easeOut" }}
              />
            </motion.svg>
          ) : (
            <motion.span
              key="copy"
              className="copy-ico-in"
              initial={{ scale: 0.3, opacity: 0, rotate: 40 }}
              animate={{ scale: 1, opacity: 1, rotate: 0 }}
              exit={{ scale: 0.3, opacity: 0 }}
              transition={COPY_SPRING}
            >
              <HugeiconsIcon icon={Copy01Icon} size={14} />
            </motion.span>
          )}
        </AnimatePresence>
      </span>
      <AnimatePresence mode="wait" initial={false}>
        <motion.span
          key={done ? "copied" : "copy"}
          initial={{ opacity: 0, y: 4 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -4 }}
          transition={{ duration: 0.12 }}
        >
          {done ? "Copied" : "Copy"}
        </motion.span>
      </AnimatePresence>
    </motion.button>
  );
}

/** Plain text of React children (react-markdown passes the code as strings). */
export function textOf(node: ReactNode): string {
  if (node === null || node === undefined || typeof node === "boolean") return "";
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(textOf).join("");
  if (isValidElement<{ children?: ReactNode }>(node)) return textOf(node.props.children);
  return "";
}

const KEYWORDS: Record<string, string> = {
  js: "async await break case catch class const continue debugger default delete do else export extends finally for from function get if import in instanceof let new of return set static super switch this throw try typeof var void while with yield true false null undefined",
  py: "and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield True False None self",
  rust: "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where",
  go: "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var nil true false",
  sql: "select from where insert into values update set delete create table alter drop join left right inner outer on group by order having limit offset as and or not null is in like distinct union all case when then else end primary key foreign references index",
  sh: "if then else elif fi for while do done case esac function in echo export local return exit",
  css: "",
  json: "true false null",
  html: "",
};

const ALIASES: Record<string, string> = {
  javascript: "js", jsx: "js", ts: "js", typescript: "js", tsx: "js", mjs: "js", cjs: "js",
  python: "py", py: "py",
  rs: "rust", rust: "rust",
  golang: "go", go: "go",
  sql: "sql", postgres: "sql", mysql: "sql",
  bash: "sh", sh: "sh", shell: "sh", zsh: "sh", powershell: "sh", ps1: "sh",
  json: "json", css: "css", html: "html", xml: "html",
  c: "js", cpp: "js", "c++": "js", java: "js", cs: "js", csharp: "js", kotlin: "js", swift: "js", php: "js",
};

type Token = { kind: string; text: string };

/** One pass: comments, strings, numbers, keywords, function calls. */
function tokenize(code: string, lang: string): Token[] {
  const family = ALIASES[lang] ?? "";
  const hashComment = family === "py" || family === "sh";
  const dashComment = family === "sql";
  const pattern = new RegExp(
    [
      hashComment ? "(?<comment>#[^\\n]*)" : dashComment ? "(?<comment>--[^\\n]*)" : "(?<comment>//[^\\n]*|/\\*[\\s\\S]*?\\*/)",
      "(?<string>\"(?:\\\\.|[^\"\\\\\\n])*\"|'(?:\\\\.|[^'\\\\\\n])*'|`(?:\\\\.|[^`\\\\])*`)",
      "(?<number>\\b\\d+(?:\\.\\d+)?\\b)",
      "(?<word>[A-Za-z_$][\\w$]*)",
    ].join("|"),
    "g",
  );
  const keywords = new Set((KEYWORDS[family] ?? "").split(" ").filter(Boolean));
  const out: Token[] = [];
  let last = 0;
  for (const match of code.matchAll(pattern)) {
    const index = match.index ?? 0;
    if (index > last) out.push({ kind: "plain", text: code.slice(last, index) });
    const groups = match.groups ?? {};
    if (groups.comment) out.push({ kind: "comment", text: match[0] });
    else if (groups.string) out.push({ kind: "string", text: match[0] });
    else if (groups.number) out.push({ kind: "number", text: match[0] });
    else if (groups.word) {
      const word = match[0];
      const after = code.slice(index + word.length).match(/^\s*\(/);
      if (keywords.has(word) || (family === "sql" && keywords.has(word.toLowerCase()))) out.push({ kind: "keyword", text: word });
      else if (after) out.push({ kind: "fn", text: word });
      else out.push({ kind: "plain", text: word });
    }
    last = index + match[0].length;
  }
  if (last < code.length) out.push({ kind: "plain", text: code.slice(last) });
  return out;
}

/** `onSave` (v0.8.21): save the block as a file; it becomes a card in the chat's Output tray. */
export function CodeBlock({ code, lang, onSave }: { code: string; lang: string; onSave?: (lang: string, code: string) => void }) {
  const clean = code.replace(/\n$/, "");
  const known = !!ALIASES[lang];
  const tokens = known ? tokenize(clean, lang) : [{ kind: "plain", text: clean }];
  return (
    <div className="code-block">
      <div className="code-head">
        <span className="code-lang">{lang || "code"}</span>
        <span className="code-tools">
          {onSave && (
            <button type="button" className="copy-btn orb-plain" title="Save as a file" aria-label="Save this code as a file" onClick={() => onSave(lang, clean)}>
              <span className="copy-ico" aria-hidden="true">
                <HugeiconsIcon icon={Download04Icon} size={14} />
              </span>
            </button>
          )}
          <CopyButton text={clean} label="Copy code" />
        </span>
      </div>
      <pre>
        <code>
          {tokens.map((token, index) =>
            token.kind === "plain" ? (
              token.text
            ) : (
              <span key={index} className={`tok-${token.kind}`}>
                {token.text}
              </span>
            ),
          )}
        </code>
      </pre>
    </div>
  );
}
