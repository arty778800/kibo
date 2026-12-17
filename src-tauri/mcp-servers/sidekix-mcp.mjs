#!/usr/bin/env node
// v0.9.7: Sidekix's built-in local MCP servers. Zero dependencies: Node's standard library only,
// so launching one never downloads anything. Usage:
//   node sidekix-mcp.mjs <markitdown|shell|search|files|sheets> <config dir> [markitdown exe]
// File access (markitdown, files, sheets, and file-reading shell commands) is limited to
// Sidekix's workspace folder and the always-allowed folders in permissions.json.
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import zlib from "node:zlib";
import readline from "node:readline";
import { spawnSync } from "node:child_process";

const MODE = process.argv[2] || "";
const CONFIG_DIR = process.argv[3] || process.cwd();
const MARKITDOWN = process.argv[4] || "";
const TEXT_CAP = 60000;

function permissions() {
  try { return JSON.parse(fs.readFileSync(path.join(CONFIG_DIR, "permissions.json"), "utf8")); } catch { return {}; }
}
// Same default as Sidekix: the Documents folder (which may be redirected, e.g. to OneDrive), then Sidekix.
function documentsDir() {
  if (process.platform === "win32") {
    try {
      const r = spawnSync("reg", ["query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders", "/v", "Personal"], { encoding: "utf8", windowsHide: true });
      const m = (r.stdout || "").match(/Personal\s+REG_(?:EXPAND_)?SZ\s+(.+)/);
      if (m) return m[1].trim().replace(/%([^%]+)%/g, (_, k) => process.env[k] ?? _);
    } catch {}
  }
  return path.join(os.homedir(), "Documents");
}
function roots() {
  const p = permissions();
  const ws = typeof p.workspace === "string" && p.workspace.trim() ? p.workspace : path.join(documentsDir(), "Sidekix");
  const list = [ws, ...(Array.isArray(p.allowedFolders) ? p.allowedFolders : [])];
  return list.map((r) => { try { return fs.realpathSync.native(r); } catch { return path.resolve(r); } });
}
function realOf(p) {
  let cur = path.resolve(p);
  const rest = [];
  while (!fs.existsSync(cur)) {
    const parent = path.dirname(cur);
    if (parent === cur) break;
    rest.unshift(path.basename(cur));
    cur = parent;
  }
  try { cur = fs.realpathSync.native(cur); } catch {}
  return path.join(cur, ...rest);
}
const norm = (p) => (process.platform === "win32" ? p.toLowerCase() : p);
function inside(p) {
  const real = norm(realOf(p));
  return roots().some((r) => { const rr = norm(r); return real === rr || real.startsWith(rr.endsWith(path.sep) ? rr : rr + path.sep); });
}
function allowedPath(p, { write = false } = {}) {
  if (typeof p !== "string" || !p.trim()) throw new Error("Give a file path.");
  const full = path.isAbsolute(p) ? p : path.join(roots()[0], p);
  if (!inside(full)) throw new Error("That path is outside Sidekix's workspace and always-allowed folders: " + p);
  if (!write && !fs.existsSync(full)) throw new Error("Not found: " + p);
  return full;
}
const cap = (s) => (s.length > TEXT_CAP ? s.slice(0, TEXT_CAP) + "\n\n[Truncated]" : s);

const CRC = (() => { const t = new Uint32Array(256); for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; t[n] = c >>> 0; } return t; })();
function crc32(buf) { let c = 0xffffffff; for (const b of buf) c = CRC[(c ^ b) & 0xff] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; }
function zipRead(buf) {
  let eocd = -1;
  for (let i = buf.length - 22; i >= Math.max(0, buf.length - 66000); i--) if (buf.readUInt32LE(i) === 0x06054b50) { eocd = i; break; }
  if (eocd < 0) throw new Error("Not a valid .xlsx file.");
  const count = buf.readUInt16LE(eocd + 10);
  let off = buf.readUInt32LE(eocd + 16);
  const out = {};
  for (let n = 0; n < count; n++) {
    if (buf.readUInt32LE(off) !== 0x02014b50) break;
    const method = buf.readUInt16LE(off + 10), csize = buf.readUInt32LE(off + 20);
    const nlen = buf.readUInt16LE(off + 28), xlen = buf.readUInt16LE(off + 30), clen = buf.readUInt16LE(off + 32);
    const local = buf.readUInt32LE(off + 42);
    const name = buf.slice(off + 46, off + 46 + nlen).toString("utf8");
    const start = local + 30 + buf.readUInt16LE(local + 26) + buf.readUInt16LE(local + 28);
    const data = buf.slice(start, start + csize);
    out[name] = method === 8 ? zlib.inflateRawSync(data) : Buffer.from(data);
    off += 46 + nlen + xlen + clen;
  }
  return out;
}
function zipWrite(files) {
  const parts = [], central = [];
  let offset = 0;
  for (const [name, text] of Object.entries(files)) {
    const raw = Buffer.from(text, "utf8"), def = zlib.deflateRawSync(raw), nm = Buffer.from(name, "utf8"), crc = crc32(raw);
    const lh = Buffer.alloc(30);
    lh.writeUInt32LE(0x04034b50, 0); lh.writeUInt16LE(20, 4); lh.writeUInt16LE(0, 6); lh.writeUInt16LE(8, 8);
    lh.writeUInt16LE(0, 10); lh.writeUInt16LE(0x21, 12); lh.writeUInt32LE(crc, 14); lh.writeUInt32LE(def.length, 18);
    lh.writeUInt32LE(raw.length, 22); lh.writeUInt16LE(nm.length, 26); lh.writeUInt16LE(0, 28);
    const ch = Buffer.alloc(46);
    ch.writeUInt32LE(0x02014b50, 0); ch.writeUInt16LE(20, 4); ch.writeUInt16LE(20, 6); ch.writeUInt16LE(0, 8); ch.writeUInt16LE(8, 10);
    ch.writeUInt16LE(0, 12); ch.writeUInt16LE(0x21, 14); ch.writeUInt32LE(crc, 16); ch.writeUInt32LE(def.length, 20);
    ch.writeUInt32LE(raw.length, 24); ch.writeUInt16LE(nm.length, 28); ch.writeUInt32LE(0, 38); ch.writeUInt32LE(offset, 42);
    parts.push(lh, nm, def); central.push(ch, nm);
    offset += lh.length + nm.length + def.length;
  }
  const cd = Buffer.concat(central);
  const end = Buffer.alloc(22);
  const n = Object.keys(files).length;
  end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(n, 8); end.writeUInt16LE(n, 10);
  end.writeUInt32LE(cd.length, 12); end.writeUInt32LE(offset, 16);
  return Buffer.concat([...parts, cd, end]);
}

function parseCsv(text, delim = ",") {
  const rows = []; let row = [], cell = "", q = false;
  text = text.replace(/^\uFEFF/, "");
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (q) { if (c === '"') { if (text[i + 1] === '"') { cell += '"'; i++; } else q = false; } else cell += c; }
    else if (c === '"') q = true;
    else if (c === delim) { row.push(cell); cell = ""; }
    else if (c === "\n" || c === "\r") { if (c === "\r" && text[i + 1] === "\n") i++; row.push(cell); rows.push(row); row = []; cell = ""; }
    else cell += c;
  }
  if (cell !== "" || row.length) { row.push(cell); rows.push(row); }
  return rows;
}
function toCsv(rows) {
  return rows.map((r) => r.map((v) => { v = v == null ? "" : String(v); return /[",\r\n]/.test(v) ? '"' + v.replace(/"/g, '""') + '"' : v; }).join(",")).join("\r\n") + "\r\n";
}
const unesc = (s) => s.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&#(\d+);/g, (_, d) => String.fromCodePoint(+d)).replace(/&amp;/g, "&");
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
function colIndex(ref) { let n = 0; for (const ch of ref.replace(/\d+/g, "")) n = n * 26 + (ch.charCodeAt(0) - 64); return n - 1; }
function colName(i) { let s = ""; i++; while (i > 0) { const m = (i - 1) % 26; s = String.fromCharCode(65 + m) + s; i = Math.floor((i - 1) / 26); } return s; }
function readXlsx(file, sheetName) {
  const z = zipRead(fs.readFileSync(file));
  const wb = (z["xl/workbook.xml"] || Buffer.alloc(0)).toString("utf8");
  const rels = (z["xl/_rels/workbook.xml.rels"] || Buffer.alloc(0)).toString("utf8");
  const relTags = [...rels.matchAll(/<Relationship\b[^>]*>/g)].map((r) => r[0]);
  const sheets = [...wb.matchAll(/<sheet\b[^>]*>/g)].map((m) => {
    const tag = m[0]; const name = unesc((tag.match(/\bname="([^"]*)"/) || [])[1] || "");
    const rid = (tag.match(/\br:id="([^"]*)"/) || [])[1];
    const rel = relTags.find((r) => new RegExp('\\bId="' + rid + '"').test(r));
    let target = rel ? (rel.match(/\bTarget="([^"]*)"/) || [])[1] : null;
    if (target) target = target.startsWith("/") ? target.slice(1) : "xl/" + target.replace(/^\.\//, "");
    return { name, target };
  });
  const pick = sheetName ? sheets.find((s) => s.name === sheetName) : sheets[0];
  if (!pick) throw new Error("Sheet not found. Sheets: " + sheets.map((s) => s.name).join(", "));
  const shared = [];
  const ss = (z["xl/sharedStrings.xml"] || Buffer.alloc(0)).toString("utf8");
  for (const si of ss.matchAll(/<si\b[^>]*>([\s\S]*?)<\/si>/g)) shared.push(unesc([...si[1].matchAll(/<t\b[^>]*>([\s\S]*?)<\/t>/g)].map((t) => t[1]).join("")));
  const xml = (z[pick.target] || Buffer.alloc(0)).toString("utf8");
  const rows = [];
  for (const rm of xml.matchAll(/<row\b([^>]*?)(?:\/>|>([\s\S]*?)<\/row>)/g)) {
    const attrs = rm[1] || ""; const rIdx = +((attrs.match(/\br="(\d+)"/) || [])[1] || rows.length + 1) - 1;
    const row = [];
    for (const cm of (rm[2] || "").matchAll(/<c\b([^>]*?)(?:\/>|>([\s\S]*?)<\/c>)/g)) {
      const a = cm[1], body = cm[2] || ""; const ref = (a.match(/\br="([A-Z]+\d+)"/) || [])[1];
      const ci = ref ? colIndex(ref) : row.length; const t = (a.match(/\bt="([^"]*)"/) || [])[1];
      let v = (body.match(/<v\b[^>]*>([\s\S]*?)<\/v>/) || [])[1];
      if (t === "s") v = shared[+v] ?? "";
      else if (t === "inlineStr") v = unesc([...body.matchAll(/<t\b[^>]*>([\s\S]*?)<\/t>/g)].map((x) => x[1]).join(""));
      else if (t === "b") v = v === "1" ? "TRUE" : "FALSE";
      else v = v == null ? "" : unesc(v);
      row[ci] = v;
    }
    rows[rIdx] = Array.from(row, (x) => x ?? "");
  }
  return { sheets: sheets.map((s) => s.name), sheet: pick.name, rows: Array.from(rows, (r) => r || []) };
}
function writeXlsx(rows) {
  const body = rows.map((r, ri) => '<row r="' + (ri + 1) + '">' + r.map((v, ci) => {
    const ref = colName(ci) + (ri + 1);
    if (v === "" || v == null) return "";
    if (typeof v === "number" || (typeof v === "string" && /^-?\d+(\.\d+)?$/.test(v) && v.length < 16)) return '<c r="' + ref + '"><v>' + v + "</v></c>";
    return '<c r="' + ref + '" t="inlineStr"><is><t xml:space="preserve">' + esc(v) + "</t></is></c>";
  }).join("") + "</row>").join("");
  return zipWrite({
    "[Content_Types].xml": '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>',
    "_rels/.rels": '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>',
    "xl/workbook.xml": '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>',
    "xl/_rels/workbook.xml.rels": '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>',
    "xl/worksheets/sheet1.xml": '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>' + body + "</sheetData></worksheet>",
  });
}
function tableText(rows, maxRows = 200) {
  const shown = rows.slice(0, maxRows).map((r) => r.join("\t")).join("\n");
  return cap(shown + (rows.length > maxRows ? "\n[" + (rows.length - maxRows) + " more rows]" : ""));
}

const SHELL_OK = ["dir", "type", "echo", "ver", "vol", "whoami", "hostname", "where", "findstr", "tree", "fc", "cd", "chdir", "date", "time", "systeminfo", "tasklist", "ipconfig", "getmac", "driverquery"];
const SHELL_FILE_ARGS = ["type", "findstr", "tree", "fc", "dir", "cd", "chdir"];
function splitArgs(line) {
  const out = []; let cur = "", q = false, any = false;
  for (const c of line) { if (c === '"') { q = !q; any = true; } else if (!q && /\s/.test(c)) { if (cur || any) out.push(cur); cur = ""; any = false; } else cur += c; }
  if (cur || any) out.push(cur);
  return out;
}
function runShell(command) {
  if (process.platform !== "win32") throw new Error("The gated shell runs on Windows only.");
  if (typeof command !== "string" || !command.trim()) throw new Error("Give a command.");
  if (/[&|<>^%\r\n`]/.test(command)) throw new Error("Denied: only one plain read-only command is allowed (no &, |, <, >, ^, % or new lines).");
  const parts = splitArgs(command.trim());
  const verb = parts[0].toLowerCase().replace(/\.exe$/, "");
  if (!SHELL_OK.includes(verb)) throw new Error('Denied: "' + parts[0] + '" is not on the read-only allowlist (' + SHELL_OK.join(", ") + ").");
  const args = parts.slice(1);
  if (["date", "time"].includes(verb) && !args.some((a) => a.toLowerCase() === "/t")) throw new Error("Denied: " + verb + " is only allowed with /t (show, don't set).");
  if (SHELL_FILE_ARGS.includes(verb)) {
    const plain = args.filter((a) => !a.startsWith("/"));
    for (const a of plain) {
      if (verb === "findstr" && a === plain[0] && plain.length > 1) continue;
      const full = path.isAbsolute(a) ? a : path.join(roots()[0], a);
      const probe = /[*?]/.test(a) ? path.dirname(full) : full;
      if (!inside(probe)) throw new Error("Denied: outside the workspace and allowed folders: " + a);
    }
  }
  fs.mkdirSync(roots()[0], { recursive: true });
  const r = spawnSync(process.env.ComSpec || "cmd.exe", ["/d", "/s", "/c", '"' + command.trim() + '"'], { cwd: roots()[0], windowsVerbatimArguments: true, encoding: "utf8", timeout: 20000, windowsHide: true, maxBuffer: 8 << 20 });
  if (r.error) throw new Error("Could not run it: " + r.error.message);
  return cap(((r.stdout || "") + (r.stderr ? "\n" + r.stderr : "")).trim() + "\n[exit code " + r.status + "]");
}

function bingUrl(href) {
  href = unesc(href);
  try {
    const u = new URL(href, "https://www.bing.com").searchParams.get("u");
    if (u && u.startsWith("a1")) {
      const b = u.slice(2).replace(/-/g, "+").replace(/_/g, "/");
      return Buffer.from(b + "=".repeat((4 - (b.length % 4)) % 4), "base64").toString("utf8");
    }
  } catch {}
  return href;
}
const stripTags = (s) => unesc(s.replace(/<[^>]+>/g, "")).replace(/\s+/g, " ").trim();
async function bingSearch(query, limit) {
  const res = await fetch("https://www.bing.com/search?q=" + encodeURIComponent(query), { headers: { "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36 Edg/131.0", Accept: "text/html", "Accept-Language": "en-US,en;q=0.9" }, signal: AbortSignal.timeout(20000) });
  if (!res.ok) throw new Error("Search failed: HTTP " + res.status);
  const html = await res.text();
  const out = [];
  for (const b of html.split('<li class="b_algo"').slice(1)) {
    const h = b.match(/<h2[^>]*>\s*<a[^>]*href="([^"]+)"[^>]*>([\s\S]*?)<\/a>/);
    if (!h) continue;
    const p = b.match(/<p\b[^>]*>([\s\S]*?)<\/p>/);
    out.push({ title: stripTags(h[2]), url: bingUrl(h[1]), snippet: p ? stripTags(p[1]) : "" });
    if (out.length >= limit) break;
  }
  return out;
}
async function ddgSearch(query, limit) {
  const res = await fetch("https://html.duckduckgo.com/html/?q=" + encodeURIComponent(query), { headers: { "User-Agent": "Mozilla/5.0" }, signal: AbortSignal.timeout(20000) });
  if (!res.ok) return [];
  const html = await res.text();
  const out = [];
  for (const b of html.split(/class="result\s/).slice(1)) {
    const a = b.match(/class="result__a"[^>]*href="([^"]+)"[^>]*>([\s\S]*?)<\/a>/);
    if (!a) continue;
    let url = unesc(a[1]);
    const u = url.match(/[?&]uddg=([^&]+)/); if (u) url = decodeURIComponent(u[1]);
    const sn = b.match(/class="result__snippet"[^>]*>([\s\S]*?)<\/a>/);
    out.push({ title: stripTags(a[2]), url, snippet: sn ? stripTags(sn[1]) : "" });
    if (out.length >= limit) break;
  }
  return out;
}
async function webSearch(query, count = 5) {
  if (typeof query !== "string" || !query.trim()) throw new Error("Give a search query.");
  const limit = Math.min(Math.max(+count || 5, 1), 10);
  let out = [];
  try { out = await bingSearch(query, limit); } catch {}
  if (!out.length) { try { out = await ddgSearch(query, limit); } catch {} }
  if (!out.length) return "No results.";
  return out.map((r, i) => (i + 1) + ". " + r.title + "\n   " + r.url + (r.snippet ? "\n   " + r.snippet : "")).join("\n");
}

const S = (props, req = []) => ({ type: "object", properties: props, required: req });
const RO = { readOnlyHint: true };
const MODES = {
  markitdown: {
    name: "MarkItDown document converter",
    tools: [{ name: "convert_to_markdown", description: "Convert a document (PDF, Word, Excel, PowerPoint, HTML, CSV) in Sidekix's workspace or allowed folders to Markdown. Read-only.", inputSchema: S({ path: { type: "string", description: "File path, absolute or relative to the workspace." } }, ["path"]), annotations: RO }],
    async call(name, a) {
      if (name !== "convert_to_markdown") throw new Error("Unknown tool.");
      const file = allowedPath(a.path);
      if (!MARKITDOWN || !fs.existsSync(MARKITDOWN)) throw new Error("The MarkItDown converter is missing from this install.");
      const r = spawnSync(MARKITDOWN, [file], { encoding: "utf8", timeout: 90000, windowsHide: true, maxBuffer: 64 << 20 });
      if (r.error) throw new Error("Could not start MarkItDown: " + r.error.message);
      if (r.status !== 0) throw new Error("MarkItDown couldn't convert it: " + (r.stderr || "").trim().slice(0, 300));
      return cap((r.stdout || "").trim() || "(no text)");
    },
  },
  shell: {
    name: "Gated Windows shell",
    tools: [{ name: "run_readonly_command", description: "Run ONE read-only Windows command from the allowlist: " + SHELL_OK.join(", ") + ". No chaining, pipes or redirection. File arguments must be in the workspace or allowed folders.", inputSchema: S({ command: { type: "string" } }, ["command"]), annotations: RO }],
    async call(name, a) { if (name !== "run_readonly_command") throw new Error("Unknown tool."); return runShell(a.command); },
  },
  search: {
    name: "Web search",
    tools: [{ name: "web_search", description: "Search the web and return result titles, links and snippets.", inputSchema: S({ query: { type: "string" }, count: { type: "number", description: "1-10, default 5" } }, ["query"]), annotations: RO }],
    async call(name, a) { if (name !== "web_search") throw new Error("Unknown tool."); return webSearch(a.query, a.count); },
  },
  files: {
    name: "Filesystem (workspace and allowed folders)",
    tools: [
      { name: "list_directory", description: "List a folder in the workspace or allowed folders.", inputSchema: S({ path: { type: "string" } }), annotations: RO },
      { name: "read_file", description: "Read a text file in the workspace or allowed folders.", inputSchema: S({ path: { type: "string" } }, ["path"]), annotations: RO },
      { name: "search_files", description: "Find files by name substring under a folder in the workspace or allowed folders.", inputSchema: S({ query: { type: "string" }, path: { type: "string" } }, ["query"]), annotations: RO },
      { name: "get_file_info", description: "Size, dates and type of a file or folder.", inputSchema: S({ path: { type: "string" } }, ["path"]), annotations: RO },
      { name: "list_allowed_folders", description: "The folders this server may use.", inputSchema: S({}), annotations: RO },
      { name: "write_file", description: "Create or replace a text file in the workspace or allowed folders.", inputSchema: S({ path: { type: "string" }, content: { type: "string" } }, ["path", "content"]) },
      { name: "create_directory", description: "Create a folder in the workspace or allowed folders.", inputSchema: S({ path: { type: "string" } }, ["path"]) },
    ],
    async call(name, a) {
      switch (name) {
        case "list_allowed_folders": return roots().join("\n");
        case "list_directory": {
          const dir = allowedPath(a.path || roots()[0]);
          return fs.readdirSync(dir, { withFileTypes: true }).map((e) => (e.isDirectory() ? "[dir] " : "      ") + e.name).join("\n") || "(empty)";
        }
        case "read_file": { const f = allowedPath(a.path); if (fs.statSync(f).size > 20 << 20) throw new Error("File too large."); return cap(fs.readFileSync(f, "utf8")); }
        case "get_file_info": { const f = allowedPath(a.path); const s = fs.statSync(f); return JSON.stringify({ path: f, type: s.isDirectory() ? "folder" : "file", size: s.size, modified: s.mtime.toISOString() }, null, 2); }
        case "search_files": {
          const start = allowedPath(a.path || roots()[0]); const q = String(a.query || "").toLowerCase(); const hits = [];
          const walk = (d, depth) => { if (depth > 12 || hits.length >= 200) return; for (const e of fs.readdirSync(d, { withFileTypes: true })) { const p = path.join(d, e.name); if (e.name.toLowerCase().includes(q)) hits.push(p); if (e.isDirectory() && inside(p)) walk(p, depth + 1); } };
          walk(start, 0); return hits.join("\n") || "No matches.";
        }
        case "write_file": { const f = allowedPath(a.path, { write: true }); fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, String(a.content ?? ""), "utf8"); return "Wrote " + f; }
        case "create_directory": { const f = allowedPath(a.path, { write: true }); fs.mkdirSync(f, { recursive: true }); return "Created " + f; }
        default: throw new Error("Unknown tool.");
      }
    },
  },
  sheets: {
    name: "Spreadsheet tools (Excel/CSV)",
    tools: [
      { name: "read_spreadsheet", description: "Read a .csv, .tsv or .xlsx file in the workspace or allowed folders as rows.", inputSchema: S({ path: { type: "string" }, sheet: { type: "string", description: ".xlsx sheet name (default first)" }, max_rows: { type: "number" } }, ["path"]), annotations: RO },
      { name: "list_sheets", description: "List the sheet names in an .xlsx file.", inputSchema: S({ path: { type: "string" } }, ["path"]), annotations: RO },
      { name: "write_spreadsheet", description: "Write rows (array of arrays) to a .csv or .xlsx file in the workspace or allowed folders.", inputSchema: S({ path: { type: "string" }, rows: { type: "array", items: { type: "array" } } }, ["path", "rows"]) },
    ],
    async call(name, a) {
      const ext = (p) => path.extname(String(p || "")).toLowerCase();
      if (name === "read_spreadsheet" || name === "list_sheets") {
        const f = allowedPath(a.path);
        if (ext(f) === ".xlsx") { const x = readXlsx(f, a.sheet); return name === "list_sheets" ? x.sheets.join("\n") : "Sheet: " + x.sheet + " (" + x.rows.length + " rows)\n" + tableText(x.rows, +a.max_rows || 200); }
        if (name === "list_sheets") throw new Error("Only .xlsx files have sheets.");
        if (![".csv", ".tsv", ".txt"].includes(ext(f))) throw new Error("Use a .csv, .tsv or .xlsx file.");
        const rows = parseCsv(fs.readFileSync(f, "utf8"), ext(f) === ".tsv" ? "\t" : ",");
        return rows.length + " rows\n" + tableText(rows, +a.max_rows || 200);
      }
      if (name === "write_spreadsheet") {
        if (!Array.isArray(a.rows)) throw new Error("rows must be an array of arrays.");
        const rows = a.rows.map((r) => (Array.isArray(r) ? r : [r]));
        const f = allowedPath(a.path, { write: true });
        fs.mkdirSync(path.dirname(f), { recursive: true });
        if (ext(f) === ".xlsx") fs.writeFileSync(f, writeXlsx(rows));
        else if (ext(f) === ".csv") fs.writeFileSync(f, toCsv(rows), "utf8");
        else throw new Error("Write to a .csv or .xlsx file.");
        return "Wrote " + rows.length + " rows to " + f;
      }
      throw new Error("Unknown tool.");
    },
  },
};
const server = MODES[MODE];

function send(msg) { process.stdout.write(JSON.stringify(msg) + "\n"); }
const rl = readline.createInterface({ input: process.stdin });
rl.on("line", async (line) => {
  line = line.trim(); if (!line) return;
  let req; try { req = JSON.parse(line); } catch { return; }
  if (req.id === undefined || req.id === null) return;
  const reply = (result) => send({ jsonrpc: "2.0", id: req.id, result });
  const fail = (code, message) => send({ jsonrpc: "2.0", id: req.id, error: { code, message } });
  if (!server) return fail(-32603, "Unknown mode: " + MODE);
  switch (req.method) {
    case "initialize": return reply({ protocolVersion: (req.params && req.params.protocolVersion) || "2025-06-18", capabilities: { tools: {} }, serverInfo: { name: server.name, version: "0.9.7" } });
    case "ping": return reply({});
    case "tools/list": return reply({ tools: server.tools });
    case "tools/call": {
      const { name, arguments: args } = req.params || {};
      try { return reply({ content: [{ type: "text", text: String(await server.call(name, args || {})) }] }); }
      catch (err) { return reply({ content: [{ type: "text", text: "Error: " + (err && err.message ? err.message : String(err)) }], isError: true }); }
    }
    default: return fail(-32601, "Method not found: " + req.method);
  }
});
