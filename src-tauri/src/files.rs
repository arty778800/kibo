//! A file dropped on the orb. Images become a data URL for Grok's vision
//! input. Text files are inlined, trimmed so a huge log cannot flood the chat.
//!
//! v0.8.21: this is also where Sidekix writes documents (the document tray's output cards): code
//! blocks saved as files and answers exported as .md land in `documents\<tab>\` next to the
//! settings. Open, Copy, Save to folder and Reveal only ever touch files inside that folder.

use base64::Engine;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedFile {
    pub name: String,
    /// "image", "text", or "file" (v0.8.22: attached by name and path, Sidekix couldn't read its text).
    pub kind: String,
    pub text: String,
    pub image_data_url: Option<String>,
    /// File size in bytes.
    pub size: u64,
    /// Where the file is on disk.
    pub path: Option<String>,
    /// For "file": why Sidekix couldn't read it, in plain words.
    pub note: Option<String>,
}

/// The most characters of a text file that go into the message.
const MAX_TEXT_CHARS: usize = 20_000;
/// Files bigger than this are not read in (their size is still shown on the card).
const MAX_READ_BYTES: u64 = 25_000_000;

const TEXT_EXTS: &[&str] = &[
    "txt", "text", "md", "markdown", "mdx", "rst", "log", "csv", "tsv", "json", "jsonl", "jsonc", "xml", "yaml", "yml",
    "toml", "ini", "cfg", "conf", "env", "properties", "html", "htm", "css", "scss", "sass", "less", "js", "mjs", "cjs",
    "jsx", "ts", "tsx", "vue", "svelte", "py", "pyw", "rb", "php", "pl", "lua", "r", "jl", "rs", "go", "java", "kt",
    "kts", "swift", "c", "h", "cpp", "cc", "cxx", "hpp", "cs", "fs", "vb", "sh", "bash", "zsh", "fish", "ps1", "psm1",
    "bat", "cmd", "sql", "graphql", "gql", "proto", "diff", "patch", "tex", "srt", "vtt", "svg", "gradle", "cmake",
    "make", "mk", "dockerfile", "gitignore", "editorconfig",
];

fn image_mime(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => return None,
    })
}

/// Decode text: UTF-8 (with or without BOM), UTF-16 with a BOM, else lossy UTF-8. None if it looks binary.
fn decode_text(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        let le = bytes[0] == 0xFF;
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let sample = &body[..body.len().min(8000)];
    if sample.contains(&0) {
        return None;
    }
    Some(String::from_utf8_lossy(body).into_owned())
}

fn capped(text: String) -> String {
    let mut owned: String = text.chars().take(MAX_TEXT_CHARS).collect();
    if text.chars().count() > MAX_TEXT_CHARS {
        owned.push_str("\n\n[truncated]");
    }
    owned
}

/// Text of a .docx: the paragraphs of word/document.xml, tags removed.
fn docx_text(bytes: &[u8]) -> Option<String> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut xml = String::new();
    archive.by_name("word/document.xml").ok()?.read_to_string(&mut xml).ok()?;
    let mut out = String::new();
    let mut rest = xml.as_str();
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('>') else { break };
        let tag = &rest[open + 1..open + close];
        if tag.starts_with("/w:p") || tag.starts_with("w:br") || tag.starts_with("w:tab") {
            out.push(if tag.starts_with("w:tab") { '\t' } else { '\n' });
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    let text = out
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    Some(text.trim().to_string())
}

/// Text of a PDF, if the PDF reader can get it (it can fail on odd or scanned PDFs).
fn pdf_text(bytes: &[u8]) -> Option<String> {
    let result = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(bytes).ok());
    result.ok().flatten().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

fn attached(name: String, path: &Path, size: u64, note: &str) -> DroppedFile {
    DroppedFile {
        name,
        kind: "file".into(),
        text: String::new(),
        image_data_url: None,
        size,
        path: Some(path.display().to_string()),
        note: Some(note.to_string()),
    }
}

fn text_file(name: String, path: &Path, size: u64, text: String) -> DroppedFile {
    DroppedFile {
        name,
        kind: "text".into(),
        text: capped(text),
        image_data_url: None,
        size,
        path: Some(path.display().to_string()),
        note: None,
    }
}

/// A file from a drop or the "Attach a file" picker. v0.8.22: any file is accepted. Pictures
/// attach as pictures, text and code files are read in, Word and PDF files get their text pulled
/// out when that works, and anything else is attached by name and path with a note.
#[tauri::command]
pub fn read_drop(path: String) -> Result<DroppedFile, String> {
    let path = Path::new(&path);
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file")
        .to_string();
    if path.is_dir() {
        return Err(format!("{name} is a folder. Drop the files inside it instead."));
    }
    let size = fs::metadata(path).map_err(|err| format!("Could not read {name}: {err}"))?.len();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if size > MAX_READ_BYTES {
        return Ok(attached(name, path, size, "over 25 MB, so Sidekix didn't read it in"));
    }
    let bytes = fs::read(path).map_err(|err| format!("Could not read {name}: {err}"))?;
    if let Some(mime) = image_mime(&ext) {
        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
        return Ok(DroppedFile {
            name,
            kind: "image".into(),
            text: String::new(),
            image_data_url: Some(format!("data:{mime};base64,{encoded}")),
            size,
            path: Some(path.display().to_string()),
            note: None,
        });
    }
    Ok(match extract_text(&ext, &bytes) {
        Ok(text) => text_file(name, path, size, text),
        Err(note) => attached(name, path, size, note),
    })
}

/// The whole text of a file's bytes (text and code, UTF-16, .docx, .pdf), or a plain note on why
/// not. Shared by drops and by Grok's `read_file` tool (v0.8.23).
pub fn extract_text(ext: &str, bytes: &[u8]) -> Result<String, &'static str> {
    match ext {
        "docx" => {
            return match docx_text(bytes) {
                Some(text) if !text.is_empty() => Ok(text),
                _ => Err("Sidekix couldn't read the text of this Word file"),
            };
        }
        "pdf" => return pdf_text(bytes).ok_or("Sidekix couldn't read the text of this PDF (it may be scanned)"),
        "doc" => return Err("old Word format; save it as .docx or .txt to let Sidekix read it"),
        _ => {}
    }
    if image_mime(ext).is_some() {
        return Err("a picture, not a text file");
    }
    let known_text = TEXT_EXTS.contains(&ext) || ext.is_empty();
    match decode_text(bytes) {
        Some(text) if known_text || !text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) => Ok(text),
        _ => Err("not a text file, so Sidekix attached it by name"),
    }
}

/// The lower-case extension of a path ("" when it has none).
pub fn ext_of(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// A file type Sidekix reads as plain text.
pub fn is_text_ext(ext: &str) -> bool {
    TEXT_EXTS.contains(&ext)
}

pub fn is_image(path: &Path) -> bool {
    image_mime(&ext_of(path)).is_some()
}

/// The biggest file Sidekix reads in.
pub const MAX_READ: u64 = MAX_READ_BYTES;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub name: String,
    pub path: String,
    pub size: u64,
    /// "image", "text" (Sidekix can read it: text, code, .docx, .pdf) or "file".
    pub kind: String,
}

/// v0.8.23: what a dropped or attached file is, without reading it. Files go into the chat's
/// context as references (name, path, size, type); Grok reads them itself with `read_file`.
#[tauri::command]
pub fn file_info(path: String) -> Result<FileInfo, String> {
    let path = Path::new(&path);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
    if path.is_dir() {
        return Err(format!("{name} is a folder. Drop the files inside it instead."));
    }
    let meta = fs::metadata(path).map_err(|err| format!("Could not read {name}: {err}"))?;
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let ext = ext_of(path);
    let kind = if image_mime(&ext).is_some() {
        "image"
    } else if TEXT_EXTS.contains(&ext.as_str()) || matches!(ext.as_str(), "" | "docx" | "pdf") {
        "text"
    } else {
        "file"
    };
    Ok(FileInfo { name, path: plain(&real), size: meta.len(), kind: kind.into() })
}

// ---- documents Sidekix writes (v0.8.21) ----

/// The biggest document Sidekix writes or reads back.
const MAX_DOC_BYTES: usize = 2_000_000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDoc {
    pub name: String,
    pub path: String,
    pub size: u64,
}

fn docs_root(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|err| format!("Could not find Sidekix's folder: {err}"))?;
    Ok(dir.join("documents"))
}

/// A file name that is safe on Windows: no path parts, no odd characters, not a device name.
fn clean_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let mut out: String = base
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else if c.is_whitespace() { '-' } else { '_' })
        .collect();
    out = out.trim_matches(|c| c == '.' || c == '-' || c == '_').chars().take(80).collect();
    let stem = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if out.is_empty() {
        return "document.txt".into();
    }
    if reserved {
        out.insert(0, '_');
    }
    out
}

/// `name`, or `name-2.ext`, `name-3.ext`... the first one that is free in `dir`.
fn unique_in(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(at) if at > 0 => (&name[..at], &name[at..]),
        _ => (name, ""),
    };
    for n in 2..1000 {
        let next = dir.join(format!("{stem}-{n}{ext}"));
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{stem}-{}{ext}", std::process::id()))
}

/// v0.8.23: a document an Output card may open: one Sidekix saved in its documents folder, or a
/// file Grok wrote with `write_file` (the workspace, folders the user always allowed, or a file they
/// allowed one at a time, which Sidekix remembers).
fn doc_path(app: &AppHandle, path: &str) -> Result<PathBuf, String> {
    if let Ok(found) = inside(&docs_root(app)?, path) {
        return Ok(found);
    }
    let wanted = fs::canonicalize(path).map_err(|_| "That document is no longer there.".to_string())?;
    if wanted.is_file() && crate::tools::is_known_output(app, &wanted) {
        Ok(wanted)
    } else {
        Err("Sidekix only opens documents it saved itself.".into())
    }
}

/// `path` as a real path inside `root`, or an error. Symlinks and `..` are resolved first.
fn inside(root: &Path, path: &str) -> Result<PathBuf, String> {
    let wanted = fs::canonicalize(path).map_err(|_| "That document is no longer there.".to_string())?;
    let root = fs::canonicalize(root).map_err(|_| "Sidekix has not saved any documents yet.".to_string())?;
    if wanted.starts_with(&root) && wanted.is_file() {
        Ok(wanted)
    } else {
        Err("Sidekix only opens documents it saved itself.".into())
    }
}

/// Windows paths from `canonicalize` start with `\\?\`; Explorer and the shell do not want that.
pub fn plain(path: &Path) -> String {
    let text = path.display().to_string();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

fn tab_dir_name(tab: &str) -> String {
    let ok = !tab.is_empty() && tab.len() <= 32 && tab.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok { tab.to_string() } else { "misc".into() }
}

/// Write a document into this chat's folder. The name is made safe and unique.
#[tauri::command]
pub fn save_document(app: AppHandle, tab: String, name: String, content: String) -> Result<SavedDoc, String> {
    if content.len() > MAX_DOC_BYTES {
        return Err("That is over 2 MB, too big to save as a document.".into());
    }
    let dir = docs_root(&app)?.join(tab_dir_name(&tab));
    fs::create_dir_all(&dir).map_err(|err| format!("Could not make the documents folder: {err}"))?;
    let path = unique_in(&dir, &clean_name(&name));
    fs::write(&path, content.as_bytes()).map_err(|err| format!("Could not save the document: {err}"))?;
    Ok(SavedDoc {
        name: path.file_name().and_then(|n| n.to_str()).unwrap_or("document").to_string(),
        path: plain(&path),
        size: content.len() as u64,
    })
}

/// The text of a document Sidekix saved (for a preview or Copy).
#[tauri::command]
pub fn doc_read(app: AppHandle, path: String) -> Result<String, String> {
    let path = doc_path(&app, &path)?;
    let bytes = fs::read(&path).map_err(|err| format!("Could not read the document: {err}"))?;
    if bytes.len() > MAX_DOC_BYTES {
        return Err("That document is too big to read back.".into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Open the document with whatever Windows uses for that file type.
#[tauri::command]
pub fn doc_open(app: AppHandle, path: String) -> Result<(), String> {
    let path = doc_path(&app, &path)?;
    open_with_shell(&plain(&path))
}

/// Show the document selected in an Explorer window.
#[tauri::command]
pub fn doc_reveal(app: AppHandle, path: String) -> Result<(), String> {
    let path = doc_path(&app, &path)?;
    reveal_in_explorer(&plain(&path))
}

/// Copy the document into a folder the user picked. Never overwrites: a taken name gets "-2".
#[tauri::command]
pub fn doc_save_to(app: AppHandle, path: String, folder: String) -> Result<String, String> {
    let path = doc_path(&app, &path)?;
    let folder = PathBuf::from(&folder);
    if !folder.is_dir() {
        return Err("That folder isn't there any more.".into());
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("document.txt");
    let target = unique_in(&folder, name);
    fs::copy(&path, &target).map_err(|err| format!("Could not save the copy: {err}"))?;
    Ok(plain(&target))
}

#[cfg(windows)]
fn open_with_shell(path: &str) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open the document: {err}"))
}

#[cfg(target_os = "macos")]
fn open_with_shell(path: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open the document: {err}"))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn open_with_shell(path: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open the document: {err}"))
}

#[cfg(windows)]
fn reveal_in_explorer(path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open Explorer: {err}"))
}

/// macOS: select the file in a Finder window.
#[cfg(target_os = "macos")]
fn reveal_in_explorer(path: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open Finder: {err}"))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn reveal_in_explorer(path: &str) -> Result<(), String> {
    let folder = Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from(path));
    std::process::Command::new("xdg-open")
        .arg(folder)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not open the folder: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_safe() {
        assert_eq!(clean_name("snippet.py"), "snippet.py");
        assert_eq!(clean_name("../../evil.bat"), "evil.bat");
        assert_eq!(clean_name("C:\\Windows\\system32\\x.dll"), "x.dll");
        assert_eq!(clean_name("my answer: part 1?.md"), "my-answer_-part-1_.md");
        assert_eq!(clean_name("..."), "document.txt");
        assert_eq!(clean_name("con.txt"), "_con.txt");
        assert_eq!(clean_name("COM1"), "_COM1");
        assert!(clean_name(&"a".repeat(300)).len() <= 80);
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let dir = std::env::temp_dir().join(format!("orb-docs-unique-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let first = unique_in(&dir, "snippet.py");
        assert_eq!(first.file_name().unwrap(), "snippet.py");
        fs::write(&first, "a").unwrap();
        let second = unique_in(&dir, "snippet.py");
        assert_eq!(second.file_name().unwrap(), "snippet-2.py");
        fs::write(&second, "b").unwrap();
        assert_eq!(unique_in(&dir, "snippet.py").file_name().unwrap(), "snippet-3.py");
        assert_eq!(unique_in(&dir, "README").file_name().unwrap(), "README");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_files_inside_the_documents_folder_are_allowed() {
        let base = std::env::temp_dir().join(format!("orb-docs-inside-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("documents");
        fs::create_dir_all(root.join("t1")).unwrap();
        let ours = root.join("t1").join("a.md");
        let theirs = base.join("secret.txt");
        fs::write(&ours, "x").unwrap();
        fs::write(&theirs, "y").unwrap();
        assert!(inside(&root, &ours.display().to_string()).is_ok());
        // Outside the folder, a ".." trip back out, a folder, and a missing file are all refused.
        assert!(inside(&root, &theirs.display().to_string()).is_err());
        let sneaky = root.join("t1").join("..").join("..").join("secret.txt");
        assert!(inside(&root, &sneaky.display().to_string()).is_err());
        assert!(inside(&root, &root.join("t1").display().to_string()).is_err());
        assert!(inside(&root, &root.join("t1").join("nope.md").display().to_string()).is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn tab_folders_cannot_climb() {
        assert_eq!(tab_dir_name("t1"), "t1");
        assert_eq!(tab_dir_name("../x"), "misc");
        assert_eq!(tab_dir_name(""), "misc");
    }
}

#[cfg(test)]
mod read_tests {
    use super::*;

    fn temp(name: &str, bytes: &[u8]) -> String {
        let dir = std::env::temp_dir().join(format!("orb-read-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path.display().to_string()
    }

    #[test]
    fn a_txt_file_is_read_in() {
        let file = read_drop(temp("notes.txt", b"hello orb")).unwrap();
        assert_eq!(file.kind, "text");
        assert_eq!(file.text, "hello orb");
        assert_eq!(file.size, 9);
    }

    #[test]
    fn utf16_notepad_files_are_read_in() {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "hi there".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let file = read_drop(temp("wide.txt", &bytes)).unwrap();
        assert_eq!(file.kind, "text");
        assert_eq!(file.text, "hi there");
    }

    #[test]
    fn code_and_unknown_text_are_read_other_files_attach_by_name() {
        assert_eq!(read_drop(temp("main.rs", b"fn main() {}")).unwrap().kind, "text");
        assert_eq!(read_drop(temp("noext", b"plain words")).unwrap().kind, "text");
        let bin = read_drop(temp("program.exe", &[0x4d, 0x5a, 0, 0, 1, 2])).unwrap();
        assert_eq!(bin.kind, "file");
        assert!(bin.note.is_some() && bin.path.is_some());
    }

    #[test]
    fn a_folder_is_refused_with_a_hint() {
        let dir = std::env::temp_dir();
        assert!(read_drop(dir.display().to_string()).unwrap_err().contains("folder"));
    }
}
