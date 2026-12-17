//! v0.9.5.2: playbook memory.
//!
//! After a window-engagement task succeeds (for example playing a C major scale on epiano.org),
//! Sidekix saves a compact playbook in <workspace>/playbooks/<slug>.json: the site, the
//! key-to-coordinate map read by the piano text-map pass, the tools used, and the sequence of
//! window_act steps that worked. When a later request names the same site (or has the same
//! intent on a site already seen), window_look on that site adds the saved playbook to its
//! text, so Grok can reuse the key map and the winning steps instead of working them out again.
//!
//! Playbooks are hints only. They never click anything, never change a permission, and a
//! window_act still asks the user exactly as before.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};

const DIR: &str = "playbooks";
/// Most actions kept in one playbook.
const MAX_ACTIONS: usize = 200;
/// Most keys kept in one playbook's key map.
const MAX_KEYS: usize = 96;
/// Most playbooks loaded at once.
const MAX_PLAYBOOKS: usize = 200;

/// One key of a saved key map, in the picture pixels window_act uses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeyCoord {
    /// Note name ("C4", "C#4") or keycap label ("key 'a'").
    pub key: String,
    pub x: i32,
    pub y: i32,
}

/// One step that worked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaybookAction {
    /// click, right-click, double-click, drag, move, type, key, scroll or wait.
    pub kind: String,
    /// Key of the key map under the click point, typed text, or key combo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
    /// Wait or hold in ms (for wait steps, the wait itself).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Playbook {
    /// Slug from host + intent; also the file name.
    pub id: String,
    pub site_url: String,
    /// Normalized lowercase host without "www.".
    pub host: String,
    /// Normalized task keywords.
    pub intent: String,
    #[serde(default)]
    pub key_map: Vec<KeyCoord>,
    /// Picture size the key map and coordinates were read in.
    #[serde(default)]
    pub picture: Option<(u32, u32)>,
    #[serde(default)]
    pub unlocked_tools: Vec<String>,
    #[serde(default)]
    pub actions: Vec<PlaybookAction>,
    #[serde(default)]
    pub created_at_ms: u64,
    #[serde(default)]
    pub updated_at_ms: u64,
    #[serde(default)]
    pub success_count: u32,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn playbooks_dir(workspace: &Path) -> PathBuf {
    workspace.join(DIR)
}

/// Lowercase host without scheme, port, path or a leading "www.". Accepts a bare host too.
pub fn normalize_host(site_url_or_host: &str) -> String {
    let mut s = site_url_or_host.trim().to_lowercase();
    if let Some((_, rest)) = s.split_once("://") {
        s = rest.to_string();
    }
    let s = s.trim_start_matches('/');
    let s = s.split(['/', '?', '#']).next().unwrap_or("");
    let s = s.rsplit('@').next().unwrap_or("");
    let s = s.split(':').next().unwrap_or("");
    s.strip_prefix("www.").unwrap_or(s).trim_matches('.').to_string()
}

/// Hosts named in free text, including spoken "epiano dot org".
#[allow(dead_code)]
pub fn hosts_in_text(text: &str) -> Vec<String> {
    let lowered = text.to_lowercase().replace(" dot ", ".");
    let mut out = Vec::new();
    for raw in lowered.split(|c: char| c.is_whitespace() || matches!(c, ',' | '"' | '\'' | '(' | ')' | '<' | '>' | ';' | '!' | '?')) {
        let token = raw.trim_matches(|c: char| matches!(c, '.' | ':'));
        if token.is_empty() {
            continue;
        }
        let host = normalize_host(token);
        let Some((name, tld)) = host.rsplit_once('.') else { continue };
        let tld_ok = (2..=12).contains(&tld.len()) && tld.chars().all(|c| c.is_ascii_alphabetic());
        let name_ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
        // Skip things like "0.9.5" or file names such as "notes.txt".
        const FILE_EXT: &[&str] = &["txt", "md", "pdf", "json", "png", "jpg", "docx", "csv", "exe", "rs", "ts", "tsx", "js", "py", "zip", "log"];
        if tld_ok && name_ok && !FILE_EXT.contains(&tld) && !out.contains(&host) {
            out.push(host);
        }
    }
    out
}

const STOP: &[&str] = &[
    "the", "a", "an", "and", "or", "to", "of", "in", "on", "at", "for", "from", "with", "please", "can", "you", "me", "my",
    "this", "that", "it", "is", "be", "then", "using", "use", "browser", "open", "go", "allow", "tools", "tool", "task",
    "interaction", "each", "one", "per", "dot", "org", "com", "net", "www", "https", "http", "sidekix", "grok", "now",
];

/// Task keywords: lowercase words, stop words and hosts removed, simple plural trimmed.
pub fn intent_keywords(text: &str) -> Vec<String> {
    let lowered = text.to_lowercase().replace(" dot ", ".");
    let mut out: Vec<String> = Vec::new();
    for raw in lowered.split(|c: char| !(c.is_alphanumeric() || c == '#')) {
        let mut w = raw.trim_matches('#').to_string();
        if raw.contains('#') && raw.len() <= 4 {
            w = raw.to_string();
        }
        if w.len() < 2 && !w.chars().all(|c| c.is_ascii_digit()) || w.is_empty() {
            continue;
        }
        if STOP.contains(&w.as_str()) || w.contains('.') {
            continue;
        }
        if w.len() > 4 && w.ends_with('s') && !w.ends_with("ss") {
            w.pop();
        }
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

pub fn normalize_intent(text: &str) -> String {
    intent_keywords(text).join(" ")
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(80).collect()
}

pub fn playbook_id(host: &str, intent: &str) -> String {
    let id = slugify(&format!("{} {}", normalize_host(host), intent_keywords(intent).join(" ")));
    if id.is_empty() { "playbook".into() } else { id }
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 120 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Write a playbook to <workspace>/playbooks/<id>.json (temp file + rename). If a playbook with
/// the same id exists, keeps its created time and adds to its success count.
pub fn save_playbook(workspace: &Path, playbook: &Playbook) -> Result<PathBuf, String> {
    if !safe_id(&playbook.id) {
        return Err("Bad playbook id.".into());
    }
    let dir = playbooks_dir(workspace);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create the playbooks folder: {e}"))?;
    let path = dir.join(format!("{}.json", playbook.id));
    let mut pb = playbook.clone();
    if let Some(old) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Playbook>(&t).ok()) {
        pb.created_at_ms = old.created_at_ms;
        pb.success_count = old.success_count.saturating_add(pb.success_count.max(1));
    }
    pb.key_map.truncate(MAX_KEYS);
    pb.actions.truncate(MAX_ACTIONS);
    let json = serde_json::to_string_pretty(&pb).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{}.json.tmp", playbook.id));
    std::fs::write(&tmp, json).map_err(|e| format!("Could not write the playbook: {e}"))?;
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::rename(&tmp, &path).map_err(|e| format!("Could not save the playbook: {e}"))?;
    Ok(path)
}

/// Every readable playbook. A missing folder gives an empty list; unreadable or corrupt files are skipped.
pub fn load_playbooks(workspace: &Path) -> Vec<Playbook> {
    let Ok(entries) = std::fs::read_dir(playbooks_dir(workspace)) else { return Vec::new() };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Some(pb) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Playbook>(&t).ok()) {
            if safe_id(&pb.id) {
                out.push(pb);
            }
        }
        if out.len() >= MAX_PLAYBOOKS {
            break;
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub fn delete_playbook_file(workspace: &Path, id: &str) -> Result<bool, String> {
    if !safe_id(id) {
        return Err("Bad playbook id.".into());
    }
    let path = playbooks_dir(workspace).join(format!("{id}.json"));
    if !path.exists() {
        return Ok(false);
    }
    std::fs::remove_file(&path).map(|_| true).map_err(|e| format!("Could not delete the playbook: {e}"))
}

fn overlap(a: &[String], b: &[String]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let common = a.iter().filter(|w| b.contains(w)).count() as f32;
    common / (a.len().min(b.len()) as f32)
}

/// Best playbook for a request. With a site: same host, and intent overlap at least 0.34 (or the
/// request has no keywords). Without a site: intent overlap at least 0.75 and at least two shared
/// keywords, so an unrelated request never picks up a playbook.
pub fn match_playbook<'a>(playbooks: &'a [Playbook], site_url_or_host: Option<&str>, intent: &str) -> Option<&'a Playbook> {
    let host = site_url_or_host.map(normalize_host).filter(|h| !h.is_empty());
    let words = intent_keywords(intent);
    let mut best: Option<(f32, &Playbook)> = None;
    for pb in playbooks {
        let pb_words = intent_keywords(&pb.intent);
        let score = match &host {
            Some(h) => {
                if normalize_host(&pb.host) != *h {
                    continue;
                }
                let o = overlap(&words, &pb_words);
                if !(words.is_empty() || pb_words.is_empty() || o >= 0.34) {
                    continue;
                }
                1.0 + o
            }
            None => {
                let o = overlap(&words, &pb_words);
                let shared = words.iter().filter(|w| pb_words.contains(w)).count();
                if o < 0.75 || shared < 2 {
                    continue;
                }
                o
            }
        };
        let better = match best {
            None => true,
            Some((s, b)) => score > s + 1e-6 || ((score - s).abs() <= 1e-6 && pb.success_count > b.success_count),
        };
        if better {
            best = Some((score, pb));
        }
    }
    best.map(|(_, pb)| pb)
}

/// Compact context block for window_look.
pub fn format_playbook_context(playbook: &Playbook) -> String {
    let mut out = format!(
        "\nSaved playbook \"{}\" from an earlier successful run on {} (worked {} time(s)). Reuse it instead of working the page out again; coordinates are picture pixels",
        playbook.id,
        playbook.host,
        playbook.success_count.max(1)
    );
    if let Some((w, h)) = playbook.picture {
        out.push_str(&format!(" of a {w}x{h} picture, so scale them if this picture is a different size"));
    }
    out.push('.');
    if !playbook.key_map.is_empty() {
        out.push_str("\nSaved key map: ");
        let parts: Vec<String> = playbook.key_map.iter().map(|k| format!("{} @ ({}, {})", k.key, k.x, k.y)).collect();
        out.push_str(&parts.join("; "));
    }
    if !playbook.unlocked_tools.is_empty() {
        out.push_str(&format!("\nTools used then: {}", playbook.unlocked_tools.join(", ")));
    }
    if !playbook.actions.is_empty() {
        out.push_str("\nSteps that worked: ");
        let parts: Vec<String> = playbook
            .actions
            .iter()
            .take(60)
            .map(|a| {
                let mut s = a.kind.clone();
                if let Some(t) = &a.target {
                    s.push_str(&format!(" {t}"));
                }
                if let (Some(x), Some(y)) = (a.x, a.y) {
                    if a.kind != "wait" {
                        s.push_str(&format!(" @{x},{y}"));
                    }
                }
                if let Some(ms) = a.wait_ms {
                    if a.kind == "wait" {
                        s.push_str(&format!(" {ms} ms"));
                    }
                }
                s
            })
            .collect();
        out.push_str(&parts.join("; "));
        if playbook.actions.len() > 60 {
            out.push_str(&format!("; … {} more", playbook.actions.len() - 60));
        }
    }
    out.push_str("\nPermissions are unchanged: window_act still asks the user as usual.");
    out
}

/// Parse the piano text-map pass output ("... C4 @ (50, 400) [..]; C#4 (key 'w') @ (x, y) ...").
pub fn parse_key_map(text: &str) -> Vec<KeyCoord> {
    let Some(start) = text.find("Piano key map") else { return Vec::new() };
    let body = &text[start..];
    let body = body.split_once("):").map(|(_, b)| b).unwrap_or(body);
    let mut out = Vec::new();
    for part in body.split(';') {
        let part = part.trim();
        let Some((name, rest)) = part.split_once(" @ (") else { continue };
        let Some((coords, _)) = rest.split_once(')') else { continue };
        let Some((x, y)) = coords.split_once(',') else { continue };
        let (Ok(x), Ok(y)) = (x.trim().parse::<i32>(), y.trim().parse::<i32>()) else { continue };
        let key = name.trim().trim_end_matches(" black").trim().to_string();
        if !key.is_empty() {
            out.push(KeyCoord { key, x, y });
        }
        if out.len() >= MAX_KEYS {
            break;
        }
    }
    out
}

// ---------------------------------------------------------------- per-request recording

#[derive(Default)]
struct Run {
    intent: String,
    site_url: Option<String>,
    host: Option<String>,
    picture: Option<(u32, u32)>,
    key_map: Vec<KeyCoord>,
    tools: Vec<String>,
    actions: Vec<PlaybookAction>,
    acted_ok: bool,
    stopped: bool,
    used_playbook: Option<String>,
}

static RUNS: LazyLock<Mutex<BTreeMap<u32, Run>>> = LazyLock::new(Default::default);

/// chat::ask_grok: a request started.
pub fn begin_request(request_id: u32, user_text: &str) {
    let mut runs = RUNS.lock().unwrap();
    if runs.len() > 32 {
        runs.clear();
    }
    runs.insert(
        request_id,
        Run { intent: user_text.chars().take(500).collect(), ..Run::default() },
    );
}

fn note_tool(run: &mut Run, tool: &str) {
    if !run.tools.iter().any(|t| t == tool) {
        run.tools.push(tool.to_string());
    }
}

/// window_look on a window with a page address: remember the site, the key map, and return the
/// saved playbook context for this site if one matches.
pub fn on_look(request_id: u32, workspace: &Path, url: Option<&str>, look_text: &str, picture: (u32, u32)) -> String {
    let Some(url) = url.filter(|u| u.starts_with("http")) else { return String::new() };
    let host = normalize_host(url);
    if host.is_empty() {
        return String::new();
    }
    let keys = parse_key_map(look_text);
    let intent = {
        let mut runs = RUNS.lock().unwrap();
        let Some(run) = runs.get_mut(&request_id) else { return String::new() };
        // Keep the first site acted on; a look at another site later doesn't overwrite it.
        if run.host.is_none() || (run.actions.is_empty() && run.host.as_deref() != Some(host.as_str())) {
            run.host = Some(host.clone());
            run.site_url = Some(url.to_string());
            run.picture = Some(picture);
        }
        if !keys.is_empty() && run.host.as_deref() == Some(host.as_str()) {
            run.key_map = keys;
        }
        note_tool(run, crate::engage::LOOK);
        run.intent.clone()
    };
    let books = load_playbooks(workspace);
    let Some(pb) = match_playbook(&books, Some(&host), &intent) else { return String::new() };
    if let Some(run) = RUNS.lock().unwrap().get_mut(&request_id) {
        run.used_playbook = Some(pb.id.clone());
    }
    format_playbook_context(pb)
}

fn nearest_key(keys: &[KeyCoord], x: f64, y: f64) -> Option<String> {
    keys.iter()
        .map(|k| (k, ((k.x as f64 - x).powi(2) + (k.y as f64 - y).powi(2)).sqrt()))
        .filter(|(_, d)| *d <= 40.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k.key.clone())
}

/// Compact a window_act batch into playbook steps.
pub fn compact_actions(actions: &[crate::engage::Action], keys: &[KeyCoord]) -> Vec<PlaybookAction> {
    use crate::engage::{Action, Button};
    actions
        .iter()
        .map(|a| match a {
            Action::Click { x, y, button, count, hold_ms } => PlaybookAction {
                kind: match (button, count) {
                    (Button::Right, _) => "right-click",
                    (Button::Middle, _) => "middle-click",
                    (_, 2) => "double-click",
                    _ => "click",
                }
                .into(),
                target: nearest_key(keys, *x, *y),
                x: Some(x.round() as i32),
                y: Some(y.round() as i32),
                wait_ms: (*hold_ms > 0).then_some(*hold_ms),
            },
            Action::Drag { x, y, .. } => PlaybookAction { kind: "drag".into(), target: None, x: Some(*x as i32), y: Some(*y as i32), wait_ms: None },
            Action::Move { x, y } => PlaybookAction { kind: "move".into(), target: None, x: Some(*x as i32), y: Some(*y as i32), wait_ms: None },
            Action::Type { text } => PlaybookAction { kind: "type".into(), target: Some(text.chars().take(40).collect()), x: None, y: None, wait_ms: None },
            Action::Key { combo, hold_ms, .. } => {
                PlaybookAction { kind: "key".into(), target: Some(combo.label.clone()), x: None, y: None, wait_ms: (*hold_ms > 0).then_some(*hold_ms) }
            }
            Action::Scroll { x, y, amount } => PlaybookAction {
                kind: "scroll".into(),
                target: Some(if *amount > 0 { "down".into() } else { "up".into() }),
                x: Some(*x as i32),
                y: Some(*y as i32),
                wait_ms: None,
            },
            Action::Wait { ms } => PlaybookAction { kind: "wait".into(), target: None, x: None, y: None, wait_ms: Some(*ms) },
        })
        .collect()
}

/// window_act finished a batch on the looked-at window: record the steps that ran.
pub fn on_act(request_id: u32, actions: &[crate::engage::Action], done: usize, stopped: bool) {
    let mut runs = RUNS.lock().unwrap();
    let Some(run) = runs.get_mut(&request_id) else { return };
    if run.host.is_none() {
        return;
    }
    note_tool(run, crate::engage::ACT);
    let compact = compact_actions(&actions[..done.min(actions.len())], &run.key_map);
    for step in compact {
        if run.actions.len() < MAX_ACTIONS {
            run.actions.push(step);
        }
    }
    run.acted_ok |= done > 0;
    run.stopped |= stopped;
}

/// Connector tool used in this request (for "tools used").
#[allow(dead_code)]
pub fn on_tool(request_id: u32, name: &str) {
    if let Some(run) = RUNS.lock().unwrap().get_mut(&request_id) {
        if run.host.is_some() {
            note_tool(run, name);
        }
    }
}

/// chat::ask_grok: the request finished. Saves a playbook only when the reply succeeded, a site
/// was looked at, window_act ran steps there, and no batch stopped early. Returns the saved id.
pub fn end_request(request_id: u32, workspace: &Path, succeeded: bool) -> Option<String> {
    let run = RUNS.lock().unwrap().remove(&request_id)?;
    let host = run.host.clone()?;
    if !succeeded || !run.acted_ok || run.stopped || run.actions.is_empty() {
        return None;
    }
    // Same site + same intent updates the earlier playbook instead of making a near-duplicate.
    let books = load_playbooks(workspace);
    let intent = normalize_intent(&run.intent);
    let id = books
        .iter()
        .find(|b| normalize_host(&b.host) == host && b.intent == intent)
        .map(|b| b.id.clone())
        .unwrap_or_else(|| playbook_id(&host, &run.intent));
    let now = now_ms();
    let pb = Playbook {
        id: id.clone(),
        site_url: run.site_url.unwrap_or_else(|| format!("https://{host}")),
        host,
        intent,
        key_map: run.key_map,
        picture: run.picture,
        unlocked_tools: run.tools,
        actions: run.actions,
        created_at_ms: now,
        updated_at_ms: now,
        success_count: 1,
    };
    save_playbook(workspace, &pb).ok().map(|_| id)
}

// ---------------------------------------------------------------- commands

fn workspace_of(app: &tauri::AppHandle) -> PathBuf {
    crate::tools::workspace_dir(app)
}

#[tauri::command]
pub fn list_playbooks(app: tauri::AppHandle) -> Vec<Playbook> {
    load_playbooks(&workspace_of(&app))
}

#[tauri::command]
pub fn delete_playbook(app: tauri::AppHandle, id: String) -> Result<Vec<Playbook>, String> {
    let ws = workspace_of(&app);
    delete_playbook_file(&ws, &id)?;
    Ok(load_playbooks(&ws))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sidekix-playbook-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample() -> Playbook {
        Playbook {
            id: playbook_id("www.epiano.org", "Play a C major scale from C3 to C5"),
            site_url: "https://www.epiano.org/".into(),
            host: "epiano.org".into(),
            intent: normalize_intent("Play a C major scale from C3 to C5"),
            key_map: vec![KeyCoord { key: "C3".into(), x: 50, y: 400 }, KeyCoord { key: "D3".into(), x: 150, y: 400 }],
            picture: Some((1600, 800)),
            unlocked_tools: vec!["window_look".into(), "window_act".into()],
            actions: vec![
                PlaybookAction { kind: "click".into(), target: Some("C3".into()), x: Some(50), y: Some(400), wait_ms: None },
                PlaybookAction { kind: "wait".into(), target: None, x: None, y: None, wait_ms: Some(1000) },
            ],
            created_at_ms: 1,
            updated_at_ms: 1,
            success_count: 1,
        }
    }

    #[test]
    fn saves_and_reloads_a_playbook_round_trip() {
        let ws = temp("roundtrip");
        let pb = sample();
        let path = save_playbook(&ws, &pb).unwrap();
        assert_eq!(path, playbooks_dir(&ws).join(format!("{}.json", pb.id)));
        assert!(playbooks_dir(&ws).is_dir());
        let loaded = load_playbooks(&ws);
        assert_eq!(loaded, vec![pb.clone()]);
        // Saving again keeps created time and counts the success.
        save_playbook(&ws, &pb).unwrap();
        let again = load_playbooks(&ws);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].success_count, 2);
        assert_eq!(again[0].created_at_ms, 1);
    }

    #[test]
    fn normalizes_hosts_and_finds_hosts_in_text() {
        assert_eq!(normalize_host("https://WWW.epiano.org/path?q=1"), "epiano.org");
        assert_eq!(normalize_host("epiano.org:443"), "epiano.org");
        assert_eq!(hosts_in_text("Open epiano dot org in the browser."), vec!["epiano.org"]);
        assert_eq!(hosts_in_text("Open https://www.epiano.org, then play"), vec!["epiano.org"]);
        assert!(hosts_in_text("version 0.9.5 notes.txt").is_empty());
    }

    #[test]
    fn matches_same_site_with_exact_and_similar_intent() {
        let books = vec![sample()];
        assert!(match_playbook(&books, Some("https://epiano.org/"), "Play a C major scale from C3 to C5").is_some());
        assert!(match_playbook(&books, Some("www.epiano.org"), "play the c major scale again").is_some());
        // No site named: strong intent overlap still matches.
        assert!(match_playbook(&books, None, "Play a C major scale from C3 to C5").is_some());
    }

    #[test]
    fn non_matching_site_or_intent_returns_none() {
        let books = vec![sample()];
        assert!(match_playbook(&books, Some("https://example.com"), "Play a C major scale").is_none());
        assert!(match_playbook(&books, Some("epiano.org"), "Fill in the contact form and submit").is_none());
        assert!(match_playbook(&books, None, "What is the weather today?").is_none());
        assert!(match_playbook(&[], Some("epiano.org"), "scale").is_none());
    }

    #[test]
    fn context_includes_key_map_actions_and_unlocked_tools() {
        let text = format_playbook_context(&sample());
        assert!(text.contains("C3 @ (50, 400)"), "{text}");
        assert!(text.contains("click C3 @50,400"), "{text}");
        assert!(text.contains("wait 1000 ms"), "{text}");
        assert!(text.contains("window_look, window_act"), "{text}");
        assert!(text.contains("1600x800"), "{text}");
    }

    #[test]
    fn missing_folder_and_corrupt_files_are_tolerated() {
        let ws = temp("corrupt");
        assert!(load_playbooks(&ws).is_empty());
        let pb = sample();
        save_playbook(&ws, &pb).unwrap();
        std::fs::write(playbooks_dir(&ws).join("broken.json"), "{not json").unwrap();
        std::fs::write(playbooks_dir(&ws).join("notes.txt"), "ignore").unwrap();
        assert_eq!(load_playbooks(&ws), vec![pb.clone()]);
        assert!(delete_playbook_file(&ws, "../permissions").is_err());
        assert!(delete_playbook_file(&ws, &pb.id).unwrap());
        assert!(load_playbooks(&ws).is_empty());
    }

    #[test]
    fn parses_the_piano_text_map() {
        let text = "Window: x\nPiano key map (click coords in the picture's pixels, the same as window_act; approximate, from the page's labels): C4 @ (50, 400) [0,200,100,450]; C#4 @ (100, 275) [70,200,130,350] black; D4 @ (150, 400) [100,200,200,450]";
        let keys = parse_key_map(text);
        assert_eq!(keys.len(), 3);
        assert_eq!(keys[1], KeyCoord { key: "C#4".into(), x: 100, y: 275 });
        assert!(parse_key_map("no map here").is_empty());
    }

    #[test]
    fn records_a_successful_run_and_skips_failed_or_stopped_runs() {
        let ws = temp("record");
        let map = "Piano key map (x): C3 @ (50, 400) [0,0,1,1]; D3 @ (150, 400) [0,0,1,1]; E3 @ (250, 400) [0,0,1,1]";
        let click = |x: f64| crate::engage::Action::Click { x, y: 400.0, button: crate::engage::Button::Left, count: 1, hold_ms: 0 };
        // success
        begin_request(9001, "Open epiano dot org and play a C major scale");
        assert_eq!(on_look(9001, &ws, Some("https://www.epiano.org/"), map, (1600, 800)), "");
        on_act(9001, &[click(52.0), crate::engage::Action::Wait { ms: 1000 }, click(150.0)], 3, false);
        let id = end_request(9001, &ws, true).expect("saved");
        let books = load_playbooks(&ws);
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].id, id);
        assert_eq!(books[0].host, "epiano.org");
        assert_eq!(books[0].actions[0].target.as_deref(), Some("C3"));
        assert_eq!(books[0].key_map.len(), 3);
        // next look on the site gets the saved playbook
        begin_request(9002, "play the C major scale on epiano.org");
        let ctx = on_look(9002, &ws, Some("https://epiano.org/"), "", (1600, 800));
        assert!(ctx.contains("Saved playbook"), "{ctx}");
        // stopped early: not saved
        on_act(9002, &[click(52.0)], 1, true);
        assert!(end_request(9002, &ws, true).is_none());
        // reply failed: not saved
        begin_request(9003, "play a scale on epiano.org");
        on_look(9003, &ws, Some("https://epiano.org/"), "", (1600, 800));
        on_act(9003, &[click(52.0)], 1, false);
        assert!(end_request(9003, &ws, false).is_none());
        // same intent again updates the same file
        begin_request(9004, "Open epiano dot org and play a C major scale");
        on_look(9004, &ws, Some("https://www.epiano.org/"), map, (1600, 800));
        on_act(9004, &[click(52.0)], 1, false);
        assert_eq!(end_request(9004, &ws, true).as_deref(), Some(id.as_str()));
        assert_eq!(load_playbooks(&ws).len(), 1);
        assert_eq!(load_playbooks(&ws)[0].success_count, 2);
    }
}
