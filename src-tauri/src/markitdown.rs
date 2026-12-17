//! v0.9.4: documents to Markdown with Microsoft's MarkItDown (open source, MIT license), bundled as
//! a sidecar exe (tools/markitdown, Tauri externalBin "binaries/markitdown"). Markdown keeps a
//! document's headings, lists and tables but costs far fewer tokens than raw document text.
//!
//! Used for files dropped on a companion or its chat (or picked with "Attach a file"), and for
//! windows in the context chain that show a PDF or Office document with little UI Automation text:
//! Sidekix finds the file behind the window (a browser's file:// URL, or the title matched against
//! Recent items and the usual folders) and converts that instead.

use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Extensions MarkItDown converts for Sidekix.
pub const DOC_EXTS: &[&str] = &["pdf", "docx", "xlsx", "pptx", "html", "htm", "csv"];
/// Matches the page's token budget: about 24k tokens at ~4 characters a token.
pub const MAX_MD_CHARS: usize = 96_000;
const TIMEOUT: Duration = Duration::from_secs(90);

pub fn is_doc_ext(ext: &str) -> bool {
    DOC_EXTS.contains(&ext)
}

fn sidecar() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let names = [
        "markitdown.exe",
        "markitdown-x86_64-pc-windows-msvc.exe",
        "markitdown",
        "markitdown-x86_64-unknown-linux-gnu",
        // macOS: Tauri copies the sidecar into Sidekix.app/Contents/MacOS as plain "markitdown";
        // the triple names cover dev runs from target/.
        "markitdown-aarch64-apple-darwin",
        "markitdown-x86_64-apple-darwin",
    ];
    if let Some(found) = names.iter().map(|name| dir.join(name)).find(|path| path.is_file()) {
        return Some(found);
    }
    // v0.9.5: AppImage/deb layouts keep resources in usr/lib/<product>; else a system markitdown.
    for sub in ["../lib/Sidekix", "../lib/sidekix", "resources"] {
        if let Some(found) = names.iter().map(|name| dir.join(sub).join(name)).find(|path| path.is_file()) {
            return Some(found);
        }
    }
    #[cfg(not(windows))]
    if let Some(paths) = std::env::var_os("PATH") {
        if let Some(found) = std::env::split_paths(&paths).map(|p| p.join("markitdown")).find(|p| p.is_file()) {
            return Some(found);
        }
    }
    None
}

/// The Markdown of a document, through the MarkItDown sidecar.
pub fn convert(path: &Path) -> Result<String, String> {
    let exe = sidecar().ok_or("The MarkItDown converter is missing from this install.")?;
    let mut command = Command::new(exe);
    command.arg(path).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command.spawn().map_err(|err| format!("Could not start MarkItDown: {err}"))?;
    let mut stdout = child.stdout.take().ok_or("MarkItDown gave no output.")?;
    let mut stderr = child.stderr.take().ok_or("MarkItDown gave no output.")?;
    let out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        buf
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("MarkItDown took too long on this file.".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(e) => return Err(format!("MarkItDown stopped: {e}")),
        }
    };
    let out = out.join().unwrap_or_default();
    let err = err.join().unwrap_or_default();
    if !status.success() {
        let msg = String::from_utf8_lossy(&err);
        let line = msg.lines().map(str::trim).filter(|l| !l.is_empty()).find(|l| l.contains("Exception") || l.contains("Error")).unwrap_or("conversion failed");
        return Err(format!("MarkItDown couldn't convert it ({})", line.chars().take(160).collect::<String>()));
    }
    let text = String::from_utf8_lossy(&out).replace('\u{c}', "\n").replace("\r\n", "\n");
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("MarkItDown found no text in it (it may be a scanned PDF).".into());
    }
    Ok(text)
}

/// Cap Markdown at the budget, with a note saying how much was left out.
pub fn capped(markdown: String, max: usize) -> (String, bool) {
    let total = markdown.chars().count();
    if total <= max {
        return (markdown, false);
    }
    let mut cut: String = markdown.chars().take(max).collect();
    if let Some(at) = cut.rfind('\n') {
        if at > max / 2 {
            cut.truncate(at);
        }
    }
    cut.push_str(&format!(
        "\n\n[Truncated: this document is about {}k tokens; only the first ~{}k tokens are included.]",
        total / 4000,
        max / 4000
    ));
    (cut, true)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MdDoc {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub markdown: String,
    /// ~characters / 4.
    pub tokens: usize,
    pub truncated: bool,
    /// "markitdown", or "builtin" when the sidecar failed and Sidekix's own reader got the text.
    pub via: String,
}

/// A dropped or attached document as Markdown, capped at the token budget.
#[tauri::command]
pub async fn doc_to_markdown(path: String) -> Result<MdDoc, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let file = Path::new(&path);
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("document").to_string();
        let size = std::fs::metadata(file).map_err(|err| format!("Could not read {name}: {err}"))?.len();
        if size > crate::files::MAX_READ {
            return Err(format!("{name} is over 25 MB, too big to convert."));
        }
        let (markdown, via) = match convert(file) {
            Ok(text) => (text, "markitdown"),
            Err(first) => {
                // Sidekix's own reader still handles text, .docx and simple PDFs.
                let ext = crate::files::ext_of(file);
                let bytes = std::fs::read(file).map_err(|err| format!("Could not read {name}: {err}"))?;
                match crate::files::extract_text(&ext, &bytes) {
                    Ok(text) if !text.trim().is_empty() => (text, "builtin"),
                    _ => return Err(first),
                }
            }
        };
        let (markdown, truncated) = capped(markdown, MAX_MD_CHARS);
        let tokens = markdown.chars().count().div_ceil(4);
        Ok(MdDoc { name, path: crate::files::plain(file), size, markdown, tokens, truncated, via: via.into() })
    })
    .await
    .map_err(|err| format!("Converting stopped: {err}"))?
}

// ---- the file behind a document window ----

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The local path in a .lnk shortcut (its LinkInfo's LocalBasePath), enough for Recent items.
fn lnk_target(lnk: &Path) -> Option<PathBuf> {
    let data = std::fs::read(lnk).ok()?;
    let u32_at = |at: usize| -> Option<u32> { data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) };
    let u16_at = |at: usize| -> Option<u16> { data.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])) };
    if u32_at(0)? != 0x4C {
        return None;
    }
    let flags = u32_at(0x14)?;
    let mut at = 0x4C;
    if flags & 1 != 0 {
        at += 2 + u16_at(at)? as usize;
    }
    if flags & 2 == 0 {
        return None;
    }
    let info = at;
    let header = u32_at(info + 4)? as usize;
    let info_flags = u32_at(info + 8)?;
    if info_flags & 1 == 0 {
        return None;
    }
    if header >= 0x24 {
        let off = u32_at(info + 0x1C)? as usize;
        if off != 0 {
            let mut units = Vec::new();
            let mut p = info + off;
            while let Some(u) = u16_at(p) {
                if u == 0 {
                    break;
                }
                units.push(u);
                p += 2;
            }
            return Some(PathBuf::from(String::from_utf16_lossy(&units)));
        }
    }
    let off = u32_at(info + 0x10)? as usize;
    let start = info + off;
    let end = start + data.get(start..)?.iter().position(|b| *b == 0)?;
    Some(PathBuf::from(String::from_utf8_lossy(&data[start..end]).into_owned()))
}

/// Best effort: the document file a window shows, for PDF readers, Office and browsers.
pub fn doc_behind_window(title: &str, process: &str, url: Option<&str>) -> Option<PathBuf> {
    if let Some(url) = url {
        let lower = url.to_ascii_lowercase();
        if lower.starts_with("file:///") {
            let raw = &url["file:///".len()..];
            let raw = raw.split(['#', '?']).next().unwrap_or(raw);
            let path = PathBuf::from(percent_decode(raw).replace('/', "\\"));
            if path.is_file() && is_doc_ext(&crate::files::ext_of(&path)) {
                return Some(path);
            }
        }
    }
    let proc = process.to_ascii_lowercase();
    let exts: &[&str] = if proc.contains("winword") {
        &["docx"]
    } else if proc.contains("excel") {
        &["xlsx", "csv"]
    } else if proc.contains("powerpnt") {
        &["pptx"]
    } else if proc.contains("acro") || proc.contains("foxit") || proc.contains("sumatra") || proc.contains("pdf") {
        &["pdf"]
    } else if title.to_ascii_lowercase().contains(".pdf") {
        &["pdf"]
    } else {
        return None;
    };
    let mut name = title.split(" - ").next().unwrap_or(title).trim().to_string();
    for cut in [" \u{2022} ", " \u{00b7} ", " [", "  "] {
        if let Some(at) = name.find(cut) {
            name.truncate(at);
        }
    }
    let name = name.trim().trim_start_matches('*').trim().to_string();
    if name.is_empty() || name.contains(['\\', '/', ':', '"', '<', '>', '|', '?']) {
        return None;
    }
    let has_ext = is_doc_ext(&crate::files::ext_of(Path::new(&name)));
    let candidates: Vec<String> = if has_ext { vec![name.clone()] } else { exts.iter().map(|e| format!("{name}.{e}")).collect() };
    let env = |k: &str| std::env::var(k).ok().map(PathBuf::from);
    if let Some(appdata) = env("APPDATA") {
        let recent = appdata.join(r"Microsoft\Windows\Recent");
        for c in &candidates {
            if let Some(target) = lnk_target(&recent.join(format!("{c}.lnk"))) {
                if target.is_file() {
                    return Some(target);
                }
            }
        }
    }
    let mut dirs = Vec::new();
    if let Some(home) = env("USERPROFILE").or_else(|| env("HOME")) {
        for d in ["Desktop", "Documents", "Downloads", r"OneDrive\Desktop", r"OneDrive\Documents"] {
            dirs.push(home.join(d));
        }
    }
    for dir in dirs {
        for c in &candidates {
            let path = dir.join(c);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}
