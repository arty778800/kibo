//! v0.9.5.2: learned-allow memory for browser site-permission popups.
//!
//! When a browser site-permission popup ("www.epiano.org wants to ...", "Allow notifications?")
//! stopped window_act and the user answered it by hand, and that request then finished
//! successfully, Sidekix remembers the site + permission. The next time the same site shows the
//! same kind of popup, window_look / window_act add a suggestion to their note:
//! "Remembered: you allowed this before — allow again?".
//!
//! It is only a suggestion. Nothing is ever pressed or allowed because of it: the user still
//! answers the popup. The "Auto-allow browser site permissions" setting is separate and is not
//! read or changed here.
//!
//! Safety: only popups that dialogs::classify calls SitePermission are eligible. UAC, Windows
//! Security, SmartScreen, Sidekix's own cards, sign-in / login / OAuth / 2FA, password,
//! download / Save As, installer / setup and anything else are never recorded or suggested.
//!
//! Stored in learned_allows.json in Sidekix's settings folder, next to permissions.json,
//! at most MAX_LEARNED_ALLOWS entries (the least recently used is dropped first).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dialogs::{DialogKind, FrontWindow};

pub const FILE: &str = "learned_allows.json";
pub const MAX_LEARNED_ALLOWS: usize = 50;
pub const SUGGESTION: &str = "Remembered: you allowed this before — allow again?";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearnedAllow {
    /// Normalized lowercase host, e.g. "www.epiano.org".
    pub site: String,
    /// notifications, midi, microphone, camera, location, clipboard, screen, usb, bluetooth,
    /// downloads or site_permission.
    pub permission_kind: String,
    /// Human-readable description of what was allowed (the popup title).
    pub label: String,
    pub learned_at_ms: u64,
    pub last_used_ms: u64,
    pub allow_count: u32,
}

/// A one-tap hint for the user. The user still answers the popup; nothing is allowed by itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearnedAllowSuggestion {
    pub site: String,
    pub permission_kind: String,
    pub message: String,
    pub entry: LearnedAllow,
}

pub fn learned_allows_path(config_dir: &Path) -> PathBuf {
    config_dir.join(FILE)
}

/// Words that mark a dialog as never eligible, whatever else it says.
const BLOCKED_WORDS: &[&str] = &[
    "user account control",
    "windows security",
    "do you want to allow this app",
    "allow this app",
    "administrator",
    "smartscreen",
    "sidekix",
    "allow grok",
    "password",
    "sign in",
    "sign-in",
    "signin",
    "log in",
    "login",
    "oauth",
    "2fa",
    "two-factor",
    "verification code",
    "credential",
    "passkey",
    "windows hello",
    "pin",
    "install",
    "setup",
    "update",
    "save as",
    "save file",
    "download",
    "open file",
    "registry",
    "command prompt",
    "powershell",
    "terminal",
];

const BLOCKED_PROCESSES: &[&str] = &[
    "consent.exe",
    "credentialuibroker.exe",
    "lsass.exe",
    "logonui.exe",
    "securityhealthsystray.exe",
    "securityhealthservice.exe",
    "smartscreen.exe",
    "msiexec.exe",
    "systemsettings.exe",
    "pickerhost.exe",
    "openwith.exe",
];

fn has_word(text: &str, word: &str) -> bool {
    // Whole-word match for short words like "pin".
    if word.len() > 4 {
        return text.contains(word);
    }
    text.split(|c: char| !c.is_alphanumeric() && c != '-').any(|t| t == word)
}

fn blocked(text: &str) -> bool {
    let t = text.to_lowercase();
    BLOCKED_WORDS.iter().any(|w| has_word(&t, w))
}

/// Eligible ONLY for a browser site-permission popup: dialogs::classify must say SitePermission
/// for this window, and neither its title, its text nor its process may be on the blocklist.
pub fn is_eligible_site_permission(front: &FrontWindow, target: isize, dialog_text: &str) -> bool {
    if front.ours || front.hwnd == 0 {
        return false;
    }
    if crate::dialogs::classify(target, front) != DialogKind::SitePermission {
        return false;
    }
    let process = front.process.to_lowercase();
    if BLOCKED_PROCESSES.contains(&process.as_str()) {
        return false;
    }
    !blocked(&front.title) && !blocked(dialog_text)
}

/// Same check from text alone (no window): a browser-process window with this title.
#[cfg_attr(not(test), allow(dead_code))]
pub fn is_eligible_for_learned_allow(dialog_title: &str, dialog_text: &str) -> bool {
    let front = FrontWindow { hwnd: 2, title: dialog_title.to_string(), process: "msedge.exe".into(), class: String::new(), ours: false };
    is_eligible_site_permission(&front, 1, dialog_text)
}

/// Lowercase host from a popup title such as "www.epiano.org wants to" or an address.
pub fn site_from_title(title: &str) -> Option<String> {
    let lowered = title.to_lowercase();
    for raw in lowered.split_whitespace() {
        let token = raw.trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ')' | ',' | ':' | '.'));
        let host = token.split_once("://").map(|(_, r)| r).unwrap_or(token);
        let host = host.split(['/', '?', '#']).next().unwrap_or("");
        let host = host.split(':').next().unwrap_or("");
        if let Some((name, tld)) = host.rsplit_once('.') {
            if !name.is_empty()
                && (2..=12).contains(&tld.len())
                && tld.chars().all(|c| c.is_ascii_alphabetic())
                && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
            {
                return Some(host.to_string());
            }
        }
    }
    None
}

fn same_site(a: &str, b: &str) -> bool {
    crate::playbook::normalize_host(a) == crate::playbook::normalize_host(b)
}

/// Permission category from the popup title/text.
pub fn permission_kind(title: &str, text: &str) -> String {
    let t = format!("{} {}", title.to_lowercase(), text.to_lowercase());
    const KINDS: &[(&str, &[&str])] = &[
        ("notifications", &["notification"]),
        ("midi", &["midi"]),
        ("camera", &["camera"]),
        ("microphone", &["microphone"]),
        ("location", &["location"]),
        ("clipboard", &["clipboard"]),
        ("screen", &["screen capture", "share your screen"]),
        ("usb", &["usb"]),
        ("bluetooth", &["bluetooth"]),
    ];
    for (kind, words) in KINDS {
        if words.iter().any(|w| t.contains(w)) {
            return kind.to_string();
        }
    }
    "site_permission".into()
}

fn read(path: &Path) -> Vec<LearnedAllow> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<LearnedAllow>>(&t).ok())
        .unwrap_or_default()
}

fn write(path: &Path, list: &[LearnedAllow]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not open Sidekix's settings folder: {e}"))?;
    }
    let json = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("Could not write learned allows: {e}"))?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path).map_err(|e| format!("Could not save learned allows: {e}"))
}

fn evict(list: &mut Vec<LearnedAllow>) {
    while list.len() > MAX_LEARNED_ALLOWS {
        let oldest = list
            .iter()
            .enumerate()
            .min_by_key(|(_, e)| (e.last_used_ms, e.learned_at_ms))
            .map(|(i, _)| i)
            .unwrap_or(0);
        list.remove(oldest);
    }
}

fn record_checked(path: &Path, site: &str, dialog_title: &str, dialog_text: &str, now_ms: u64) -> Result<bool, String> {
    let site = {
        let s = site.trim().to_lowercase();
        if s.is_empty() { site_from_title(dialog_title).unwrap_or_default() } else { s }
    };
    if site.is_empty() {
        return Ok(false);
    }
    let kind = permission_kind(dialog_title, dialog_text);
    let mut list = read(path);
    if let Some(e) = list.iter_mut().find(|e| same_site(&e.site, &site) && e.permission_kind == kind) {
        e.allow_count = e.allow_count.saturating_add(1);
        e.last_used_ms = now_ms;
    } else {
        let label: String = dialog_title.trim().chars().take(160).collect();
        list.push(LearnedAllow { site, permission_kind: kind, label, learned_at_ms: now_ms, last_used_ms: now_ms, allow_count: 1 });
        evict(&mut list);
    }
    write(path, &list)?;
    Ok(true)
}

/// Remember a site-permission popup the user allowed by hand (call only after the task
/// succeeded). Ok(false) when the popup isn't an eligible browser site-permission popup.
#[cfg_attr(not(test), allow(dead_code))]
pub fn record_learned_allow(path: &Path, site: &str, dialog_title: &str, dialog_text: &str, now_ms: u64) -> Result<bool, String> {
    if !is_eligible_for_learned_allow(dialog_title, dialog_text) {
        return Ok(false);
    }
    record_checked(path, site, dialog_title, dialog_text, now_ms)
}

/// Record with the real window, so the process and Sidekix-window checks apply too.
pub fn record_front(path: &Path, front: &FrontWindow, target: isize, site: &str, dialog_text: &str, now_ms: u64) -> Result<bool, String> {
    if !is_eligible_site_permission(front, target, dialog_text) {
        return Ok(false);
    }
    record_checked(path, site, &front.title, dialog_text, now_ms)
}

fn find_checked(path: &Path, site: &str, dialog_title: &str, dialog_text: &str) -> Option<LearnedAllowSuggestion> {
    let site = if site.trim().is_empty() { site_from_title(dialog_title)? } else { site.trim().to_lowercase() };
    let kind = permission_kind(dialog_title, dialog_text);
    let entry = read(path).into_iter().find(|e| same_site(&e.site, site.as_str()) && e.permission_kind == kind)?;
    Some(LearnedAllowSuggestion {
        site: entry.site.clone(),
        permission_kind: entry.permission_kind.clone(),
        message: SUGGESTION.to_string(),
        entry,
    })
}

/// One-tap suggestion if this popup is an eligible site-permission popup that was learned before.
/// Never allows anything.
#[cfg_attr(not(test), allow(dead_code))]
pub fn find_learned_allow(path: &Path, site: &str, dialog_title: &str, dialog_text: &str) -> Option<LearnedAllowSuggestion> {
    if !is_eligible_for_learned_allow(dialog_title, dialog_text) {
        return None;
    }
    find_checked(path, site, dialog_title, dialog_text)
}

pub fn find_front(path: &Path, front: &FrontWindow, target: isize, site: &str, dialog_text: &str) -> Option<LearnedAllowSuggestion> {
    if !is_eligible_site_permission(front, target, dialog_text) {
        return None;
    }
    find_checked(path, site, &front.title, dialog_text)
}

pub fn list_learned_allows(path: &Path) -> Vec<LearnedAllow> {
    let mut list = read(path);
    list.sort_by(|a, b| b.last_used_ms.cmp(&a.last_used_ms));
    list
}

pub fn remove_learned_allow(path: &Path, site: &str, permission_kind: &str) -> Result<bool, String> {
    let mut list = read(path);
    let before = list.len();
    list.retain(|e| !(same_site(&e.site, site) && e.permission_kind == permission_kind));
    let removed = list.len() != before;
    if removed {
        write(path, &list)?;
    }
    Ok(removed)
}

pub fn clear_learned_allows(path: &Path) -> Result<(), String> {
    if path.exists() {
        write(path, &[])?;
    }
    Ok(())
}

// ---------------------------------------------------------------- runtime hooks

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};
use tauri::{AppHandle, Emitter, Manager};

/// A site-permission popup seen during a request, waiting to learn whether the user answered it.
#[derive(Clone, Debug)]
struct Pending {
    front: FrontWindow,
    target: isize,
    site: String,
    cleared: bool,
}

static PENDING: LazyLock<Mutex<BTreeMap<u32, Vec<Pending>>>> = LazyLock::new(Default::default);
static CONFIG_DIR: LazyLock<Mutex<Option<PathBuf>>> = LazyLock::new(Default::default);
/// The chat request window_act is running for (window_act runs one batch at a time per request;
/// with overlapping requests the newest one is used).
static CURRENT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Request id of the newest request, for code paths without a ToolCtx.
pub fn current_request() -> u32 {
    CURRENT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Suggestion for the window in front during window_act, using the settings folder remembered
/// at the start of the request.
pub fn suggestion_note_current(target: isize) -> String {
    let dir = CONFIG_DIR.lock().unwrap().clone();
    suggestion_note(dir.as_deref(), target, current_request())
}

fn config_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok()
}

/// If the window in front of the target is a browser site-permission popup that was learned
/// before, the suggestion text to add to the pause note. Read-only; never presses anything.
pub fn suggestion_note(app_config: Option<&Path>, target: isize, request_id: u32) -> String {
    let Some(front) = crate::dialogs::front_window() else { return String::new() };
    if crate::dialogs::classify(target, &front) != DialogKind::SitePermission {
        return String::new();
    }
    let site = site_from_title(&front.title).unwrap_or_default();
    {
        let mut pending = PENDING.lock().unwrap();
        let list = pending.entry(request_id).or_default();
        if !list.iter().any(|p| p.front.title == front.title) {
            list.push(Pending { front: front.clone(), target, site: site.clone(), cleared: false });
        }
    }
    let Some(dir) = app_config else { return String::new() };
    match find_front(&learned_allows_path(dir), &front, target, &site, "") {
        Some(s) => format!(" {}", s.message),
        None => String::new(),
    }
}

/// Later in the same request: a pending popup that is no longer in front was answered.
pub fn note_progress(request_id: u32) {
    let front = crate::dialogs::front_window();
    if let Some(list) = PENDING.lock().unwrap().get_mut(&request_id) {
        for p in list.iter_mut() {
            match &front {
                None => p.cleared = true,
                Some(f) if f.hwnd != p.front.hwnd => p.cleared = true,
                _ => {}
            }
        }
    }
}

pub fn begin_request(app: &AppHandle, request_id: u32) {
    if let Some(dir) = config_dir(app) {
        *CONFIG_DIR.lock().unwrap() = Some(dir);
    }
    CURRENT.store(request_id, std::sync::atomic::Ordering::Relaxed);
    let mut pending = PENDING.lock().unwrap();
    if pending.len() > 32 {
        pending.clear();
    }
    pending.remove(&request_id);
}

/// Request finished. Records pending popups only when the request succeeded and the popup was
/// answered (gone) before the end, and only if it is an eligible site-permission popup.
pub fn end_request(app: &AppHandle, request_id: u32, succeeded: bool) -> usize {
    let list = PENDING.lock().unwrap().remove(&request_id).unwrap_or_default();
    if !succeeded || list.is_empty() {
        return 0;
    }
    let Some(dir) = config_dir(app) else { return 0 };
    let path = learned_allows_path(&dir);
    let now = crate::playbook::now_ms();
    let mut n = 0;
    for p in list {
        if p.cleared && record_front(&path, &p.front, p.target, &p.site, "", now).unwrap_or(false) {
            n += 1;
        }
    }
    if n > 0 {
        let _ = app.emit("learned-allows", list_learned_allows(&path));
    }
    n
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub fn get_learned_allows(app: AppHandle) -> Vec<LearnedAllow> {
    config_dir(&app).map(|d| list_learned_allows(&learned_allows_path(&d))).unwrap_or_default()
}

#[tauri::command]
pub fn remove_learned_allow_entry(app: AppHandle, site: String, permission_kind: String) -> Result<Vec<LearnedAllow>, String> {
    let dir = config_dir(&app).ok_or("Could not find Sidekix's settings folder.")?;
    let path = learned_allows_path(&dir);
    remove_learned_allow(&path, &site, &permission_kind)?;
    Ok(list_learned_allows(&path))
}

#[tauri::command]
pub fn clear_learned_allows_all(app: AppHandle) -> Result<Vec<LearnedAllow>, String> {
    let dir = config_dir(&app).ok_or("Could not find Sidekix's settings folder.")?;
    clear_learned_allows(&learned_allows_path(&dir))?;
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sidekix-learned-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        learned_allows_path(&dir)
    }

    fn win(title: &str, process: &str, ours: bool) -> FrontWindow {
        FrontWindow { hwnd: 2, title: title.into(), process: process.into(), class: String::new(), ours }
    }

    #[test]
    fn records_and_suggests_without_auto_allowing() {
        let path = temp("flow");
        assert!(find_learned_allow(&path, "www.epiano.org", "www.epiano.org wants to use your MIDI devices", "").is_none());
        assert!(record_learned_allow(&path, "www.epiano.org", "www.epiano.org wants to use your MIDI devices", "", 10).unwrap());
        let s = find_learned_allow(&path, "epiano.org", "www.epiano.org wants to use your MIDI devices", "").expect("suggestion");
        assert_eq!(s.message, "Remembered: you allowed this before — allow again?");
        assert_eq!(s.permission_kind, "midi");
        // A different permission on the same site is not suggested.
        assert!(find_learned_allow(&path, "www.epiano.org", "www.epiano.org wants to show notifications", "").is_none());
        // Recording again bumps the count instead of duplicating.
        record_learned_allow(&path, "www.epiano.org", "www.epiano.org wants to use your MIDI devices", "", 20).unwrap();
        let list = list_learned_allows(&path);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].allow_count, 2);
        assert_eq!(list[0].learned_at_ms, 10);
    }

    #[test]
    fn caps_at_fifty_and_evicts_the_least_recently_used() {
        let path = temp("cap");
        for i in 0..50u64 {
            let site = format!("site{i}.example.com");
            assert!(record_learned_allow(&path, &site, &format!("{site} wants to show notifications"), "", 100 + i).unwrap());
        }
        assert_eq!(list_learned_allows(&path).len(), 50);
        // Touch site0 so it is no longer the least recently used.
        record_learned_allow(&path, "site0.example.com", "site0.example.com wants to show notifications", "", 1000).unwrap();
        record_learned_allow(&path, "new.example.com", "new.example.com wants to show notifications", "", 2000).unwrap();
        let list = list_learned_allows(&path);
        assert_eq!(list.len(), MAX_LEARNED_ALLOWS);
        assert!(list.iter().any(|e| e.site == "site0.example.com"));
        assert!(list.iter().any(|e| e.site == "new.example.com"));
        assert!(!list.iter().any(|e| e.site == "site1.example.com"));
    }

    #[test]
    fn removes_one_and_clears_all() {
        let path = temp("remove");
        record_learned_allow(&path, "a.example.com", "a.example.com wants to show notifications", "", 1).unwrap();
        record_learned_allow(&path, "a.example.com", "a.example.com wants to use your camera", "", 2).unwrap();
        record_learned_allow(&path, "b.example.com", "b.example.com wants to use your microphone", "", 3).unwrap();
        assert!(remove_learned_allow(&path, "a.example.com", "camera").unwrap());
        assert!(!remove_learned_allow(&path, "a.example.com", "camera").unwrap());
        assert_eq!(list_learned_allows(&path).len(), 2);
        clear_learned_allows(&path).unwrap();
        assert!(list_learned_allows(&path).is_empty());
        // Missing or corrupt file reads as empty.
        std::fs::write(&path, "garbage").unwrap();
        assert!(list_learned_allows(&path).is_empty());
    }

    #[test]
    fn accepts_only_browser_site_permission_popups() {
        assert!(is_eligible_for_learned_allow("www.epiano.org wants to", "Use your MIDI devices"));
        assert!(is_eligible_for_learned_allow("Allow notifications?", ""));
        assert!(is_eligible_site_permission(&win("www.epiano.org wants to", "chrome.exe", false), 1, ""));
        assert!(!is_eligible_site_permission(&win("www.epiano.org wants to", "chrome.exe", true), 1, ""));
        assert!(!is_eligible_for_learned_allow("Some other window", ""));
    }

    #[test]
    fn rejects_uac_security_signin_download_installer_and_sidekix_dialogs() {
        let path = temp("safety");
        let bad: &[(&str, &str)] = &[
            ("User Account Control", "Do you want to allow this app to make changes to your device?"),
            ("Do you want to allow this app from an unknown publisher to make changes?", ""),
            ("Windows Security", "wants to make changes"),
            ("Windows protected your PC (SmartScreen)", "permission"),
            ("Sign in", "example.com wants to sign in"),
            ("Sign in with Google - permission", ""),
            ("Login - wants to", "password"),
            ("Enter your password", "wants to"),
            ("Save As", "permission"),
            ("Downloads", "wants to download"),
            ("example.com wants to download file.exe", ""),
            ("Setup - Install", "wants to"),
            ("Installer wants to make changes", ""),
            ("Sidekix", "Allow Grok to click and type in Virtual Piano?"),
            ("Allow Grok to click and type in Virtual Piano?", "permission"),
        ];
        for (title, text) in bad {
            assert!(!is_eligible_for_learned_allow(title, text), "should reject: {title} / {text}");
            assert!(!record_learned_allow(&path, "example.com", title, text, 1).unwrap(), "should not record: {title}");
            assert!(find_learned_allow(&path, "example.com", title, text).is_none());
        }
        assert!(list_learned_allows(&path).is_empty());
        // Real windows: security processes and Sidekix's own windows.
        assert!(!is_eligible_site_permission(&win("www.epiano.org wants to", "consent.exe", false), 1, ""));
        assert!(!is_eligible_site_permission(&win("Allow notifications?", "smartscreen.exe", false), 1, ""));
        assert!(!record_front(&path, &win("www.epiano.org wants to", "msedge.exe", true), 1, "epiano.org", "", 1).unwrap());
        assert!(find_front(&path, &win("User Account Control", "consent.exe", false), 1, "x", "").is_none());
        assert!(list_learned_allows(&path).is_empty());
    }

    #[test]
    fn reads_the_site_from_popup_titles() {
        assert_eq!(site_from_title("www.epiano.org wants to").as_deref(), Some("www.epiano.org"));
        assert_eq!(site_from_title("Allow notifications?").as_deref(), None);
        assert_eq!(permission_kind("x wants to", "Show notifications"), "notifications");
        assert_eq!(permission_kind("x wants to use your camera and microphone", ""), "camera");
    }
}
