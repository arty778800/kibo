//! v0.8.26: MCP connectors. Sidekix is an MCP client: the user adds servers in Settings > Connectors and
//! their tools are offered to Grok next to Sidekix's own tools.
//!
//! - Two transports: stdio (a local command, spawned with no console window, in a job object so
//!   it dies with Sidekix) and Streamable HTTP (a URL plus optional headers). OAuth is not supported
//!   yet; a server that asks for it shows "needs OAuth".
//! - Servers live in `mcp_servers.json` in Sidekix's config folder. Secret values (env values and
//!   headers marked secret, or named like a token, key, secret or password) go to Windows
//!   Credential Manager; the file only says "secret". Values are never logged or sent to the page.
//! - Enabled servers connect at startup; a dropped or crashed server reconnects on the next use.
//! - Tools reach Grok as `server__tool`, with their JSON schema cleaned to what xAI accepts.
//!
//! This file has no Tauri types so it can be tested on its own; the commands and the bridge to a
//! chat request are in `connectors.rs`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use rmcp::model::CallToolRequestParams;
use rmcp::service::{RunningService, ServiceError};
use rmcp::{Peer, RoleClient, ServiceExt};

const FILE: &str = "mcp_servers.json";
/// Most connector tools offered to Grok in one request (on top of Sidekix's own).
pub const MAX_TOOLS: usize = 64;
/// xAI function names: letters, digits, `_` and `-`, at most 64 characters.
const NAME_MAX: usize = 64;
const KEYRING_SERVICE: &str = "Sidekix MCP";
/// Credential Manager service used for connector secrets before the rename to Sidekix.
const LEGACY_KEYRING_SERVICE: &str = "Kibo MCP";
const CONNECT_STDIO: Duration = Duration::from_secs(90);
const CONNECT_HTTP: Duration = Duration::from_secs(30);
const LIST_TIMEOUT: Duration = Duration::from_secs(30);
const CALL_TIMEOUT: Duration = Duration::from_secs(120);
const RESULT_CAP: usize = 40_000;

// ---------------------------------------------------------------- saved servers

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    #[default]
    Stdio,
    Http,
}

/// When a connector tool needs the user's OK.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Approval {
    /// Every call shows the Allow / Deny card (default).
    #[default]
    Ask,
    /// Tools the server marks read-only run freely; the rest ask.
    ReadOnly,
    Always,
}

/// An env variable or HTTP header. A secret's value is in Credential Manager, not here.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Pair {
    pub key: String,
    pub value: String,
    pub secret: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub transport: Transport,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<Pair>,
    pub url: String,
    pub headers: Vec<Pair>,
    pub approval: Approval,
    pub disabled_tools: Vec<String>,
    pub always_tools: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct SavedFile {
    servers: Vec<Server>,
}

static FILE_LOCK: Mutex<()> = Mutex::new(());

pub fn load_servers(dir: &Path) -> Vec<Server> {
    let _lock = FILE_LOCK.lock();
    std::fs::read_to_string(dir.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<SavedFile>(&text).ok())
        .map(|file| file.servers)
        .unwrap_or_default()
}

pub fn save_servers(dir: &Path, servers: &[Server]) -> Result<(), String> {
    let _lock = FILE_LOCK.lock();
    std::fs::create_dir_all(dir).map_err(|err| format!("Could not make the config folder: {err}"))?;
    let text = serde_json::to_string_pretty(&SavedFile { servers: servers.to_vec() }).map_err(|err| err.to_string())?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, text).map_err(|err| format!("Could not save connectors: {err}"))?;
    std::fs::rename(&tmp, dir.join(FILE)).map_err(|err| format!("Could not save connectors: {err}"))
}

/// Change one saved server in place.
pub fn update_server(dir: &Path, id: &str, change: impl FnOnce(&mut Server)) -> Result<Server, String> {
    let mut servers = load_servers(dir);
    let server = servers.iter_mut().find(|s| s.id == id).ok_or("That connector is gone.")?;
    change(server);
    let out = server.clone();
    save_servers(dir, &servers)?;
    Ok(out)
}

// ---------------------------------------------------------------- presets (v0.8.29)

const PRESETS_FILE: &str = "mcp_presets.json";
pub const PLAYWRIGHT_ID: &str = "playwright";
/// Pinned so a launch never waits on the registry or changes under the user.
pub const PLAYWRIGHT_PACKAGE: &str = "@playwright/mcp@0.0.86";

/// Playwright tools that only look, or only move between pages and tabs: they run without a card.
/// Everything else (click, type, fill_form, select, press_key, file_upload, drag, evaluate,
/// dialogs, hover...) asks.
const PLAYWRIGHT_FREE: &[&str] = &[
    "browser_navigate",
    "browser_navigate_back",
    "browser_snapshot",
    "browser_take_screenshot",
    "browser_tabs",
    "browser_wait_for",
    "browser_console_messages",
    "browser_network_requests",
    "browser_network_request",
    "browser_find",
    // v0.8.30: scrolling with the mouse wheel only scrolls; it can't click or type.
    "browser_mouse_wheel",
    "browser_navigate_forward",
    "browser_reload",
];

const PLAYWRIGHT_CONFIG: &str = "playwright-mcp.json";
/// v0.8.30: `--test-type` hides Edge's yellow "unsupported command-line flag" bar (it comes from
/// the `--disable-blink-features=AutomationControlled` switch Playwright MCP adds).
const PLAYWRIGHT_CONFIG_JSON: &str = r#"{
  "browser": {
    "launchOptions": {
      "args": ["--test-type"]
    }
  }
}
"#;

/// Write (or refresh) the Playwright MCP config next to Sidekix's settings. Returns its path.
fn playwright_config(dir: &Path) -> PathBuf {
    let path = dir.join(PLAYWRIGHT_CONFIG);
    if std::fs::read_to_string(&path).map(|t| t != PLAYWRIGHT_CONFIG_JSON).unwrap_or(true) {
        let _ = std::fs::write(&path, PLAYWRIGHT_CONFIG_JSON);
    }
    path
}

/// v0.8.30: bring a saved Playwright connector up to date: the config file (no yellow bar) and
/// the vision capability (mouse wheel). Only touches the built-in connector that still runs npx.
/// macOS: a connector saved without --browser also gets the macOS browser choice.
pub fn upgrade_playwright(dir: &Path) {
    let mut servers = load_servers(dir);
    let Some(server) = servers.iter_mut().find(|s| s.id == PLAYWRIGHT_ID) else { return };
    let mut changed = false;
    if server.command.eq_ignore_ascii_case("npx") {
        let config = playwright_config(dir).display().to_string();
        if !server.args.iter().any(|a| a == "--config") {
            server.args.push("--config".into());
            server.args.push(config);
            changed = true;
        }
        match server.args.iter().position(|a| a == "--caps") {
            Some(at) if at + 1 < server.args.len() => {
                if !server.args[at + 1].split(',').any(|c| c == "vision") {
                    server.args[at + 1].push_str(",vision");
                    changed = true;
                }
            }
            Some(_) => {}
            None => {
                server.args.push("--caps".into());
                server.args.push("vision".into());
                changed = true;
            }
        }
    }
    #[cfg(target_os = "macos")]
    if server.command.eq_ignore_ascii_case("npx") && !server.args.iter().any(|a| a == "--browser" || a.starts_with("--browser=")) {
        let at = server.args.iter().position(|a| a == PLAYWRIGHT_PACKAGE).map(|i| i + 1).unwrap_or(server.args.len());
        server.args.insert(at, "--browser".into());
        server.args.insert(at + 1, mac_browser().into());
        changed = true;
    }
    if !server.always_tools.iter().any(|t| t == "browser_mouse_wheel") && !server.disabled_tools.iter().any(|t| t == "browser_mouse_wheel") {
        server.always_tools.push("browser_mouse_wheel".into());
        changed = true;
    }
    if changed {
        let _ = save_servers(dir, &servers);
    }
}

/// The browser Playwright MCP drives on macOS. It can't drive Safari itself: its Safari-engine
/// option ("webkit") is a separate Playwright download. So: the installed Google Chrome, else
/// Microsoft Edge if installed, else Playwright's own Chromium ("chromium"; leaving --browser out
/// would still mean the Chrome channel, which fails when Chrome isn't installed).
#[cfg(target_os = "macos")]
fn mac_browser_for(chrome: bool, edge: bool) -> &'static str {
    if chrome {
        "chrome"
    } else if edge {
        "msedge"
    } else {
        "chromium"
    }
}

#[cfg(target_os = "macos")]
fn mac_browser() -> &'static str {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let installed = |app: &str| {
        Path::new("/Applications").join(app).is_dir() || home.as_ref().is_some_and(|h| h.join("Applications").join(app).is_dir())
    };
    mac_browser_for(installed("Google Chrome.app"), installed("Microsoft Edge.app"))
}

/// The "--browser" value for this platform.
fn playwright_browser() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        mac_browser()
    }
    #[cfg(not(target_os = "macos"))]
    {
        "msedge"
    }
}

/// Playwright MCP arguments. Windows and Linux drive Edge ("msedge"); macOS drives the installed
/// Chrome (or Edge, or Playwright's Chromium), see mac_browser_for.
fn playwright_args(profile: &Path, config: &Path) -> Vec<String> {
    let mut args = vec!["-y".to_string(), PLAYWRIGHT_PACKAGE.to_string()];
    args.push("--browser".into());
    args.push(playwright_browser().into());
    args.extend([
        "--user-data-dir".to_string(),
        profile.display().to_string(),
        "--config".to_string(),
        config.display().to_string(),
        "--caps".to_string(),
        "vision".to_string(),
    ]);
    args
}

/// Microsoft's Playwright MCP, driving a browser in a profile of its own (never the user's own).
pub fn playwright_preset(dir: &Path) -> Server {
    let profile = dir.join("browser-profile");
    Server {
        id: PLAYWRIGHT_ID.into(),
        name: "Playwright browser".into(),
        enabled: true,
        transport: Transport::Stdio,
        command: "npx".into(),
        args: playwright_args(&profile, &playwright_config(dir)),
        approval: Approval::Ask,
        always_tools: PLAYWRIGHT_FREE.iter().map(|t| t.to_string()).collect(),
        // Runs any code on the page: off until the user switches it on.
        disabled_tools: vec!["browser_run_code_unsafe".into()],
        ..Server::default()
    }
}

// ---------------------------------------------------------------- built-in local servers (v0.9.7)

/// Zero-dependency Node script (standard library only) that serves the five built-in local
/// connectors. Written to `<config dir>/mcp-servers/sidekix-mcp.mjs` at startup.
const LOCAL_SCRIPT: &str = include_str!("../mcp-servers/sidekix-mcp.mjs");
const LOCAL_SCRIPT_DIR: &str = "mcp-servers";
const LOCAL_SCRIPT_FILE: &str = "sidekix-mcp.mjs";

/// (id, name, mode, always-allowed tools)
const LOCAL_SERVERS: &[(&str, &str, &str, &[&str])] = &[
    ("markitdown", "MarkItDown document converter", "markitdown", &["convert_to_markdown"]),
    ("shell", "Gated Windows shell (read-only)", "shell", &[]),
    ("search", "Web search", "search", &[]),
    ("files", "Filesystem (workspace and allowed folders)", "files", &[]),
    ("sheets", "Spreadsheet tools (Excel/CSV)", "sheets", &[]),
];

fn write_local_script(dir: &Path) -> PathBuf {
    let folder = dir.join(LOCAL_SCRIPT_DIR);
    let _ = std::fs::create_dir_all(&folder);
    let path = folder.join(LOCAL_SCRIPT_FILE);
    if std::fs::read_to_string(&path).map(|t| t != LOCAL_SCRIPT).unwrap_or(true) {
        let _ = std::fs::write(&path, LOCAL_SCRIPT);
    }
    path
}

/// The bundled MarkItDown converter next to sidekix.exe (or in Contents/MacOS of Sidekix.app).
fn markitdown_exe() -> PathBuf {
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default();
    let names = [
        "markitdown.exe",
        "markitdown-x86_64-pc-windows-msvc.exe",
        "markitdown",
        "markitdown-aarch64-apple-darwin",
        "markitdown-x86_64-apple-darwin",
    ];
    names.iter().map(|n| dir.join(n)).find(|p| p.is_file()).unwrap_or_else(|| dir.join(names[0]))
}

/// Standard folders where installers (Homebrew on Apple Silicon and Intel) put node, npx and
/// python3. Always added on macOS.
#[cfg(target_os = "macos")]
const MAC_EXTRA_PATH: &[&str] = &["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin"];

/// Per-user folders that version managers and manual installs use for node, relative to $HOME.
#[cfg(target_os = "macos")]
const MAC_HOME_PATH: &[&str] = &[".local/bin", ".volta/bin", ".asdf/shims", ".fnm/current/bin", ".nodenv/shims"];

/// Version order for nvm folder names like "v26.10.0": by the numbers, so v26.10 beats v26.9.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn node_version_key(name: &str) -> Vec<u64> {
    name.trim_start_matches('v').split('.').map(|part| part.parse::<u64>().unwrap_or(0)).collect()
}

/// The bin folder of the newest Node that nvm installed under <home>/.nvm/versions/node, if any.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn nvm_newest_bin(home: &Path) -> Option<PathBuf> {
    let versions = home.join(".nvm").join("versions").join("node");
    let newest = std::fs::read_dir(&versions)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("bin").is_dir())
        .max_by_key(|path| node_version_key(&path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()))?;
    Some(newest.join("bin"))
}

/// The folders to add to PATH on macOS: the standard ones, then the per-user ones that exist.
#[cfg(target_os = "macos")]
fn mac_path_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = MAC_EXTRA_PATH.iter().map(PathBuf::from).collect();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from).filter(|h| !h.as_os_str().is_empty()) {
        dirs.extend(MAC_HOME_PATH.iter().map(|rel| home.join(rel)).filter(|dir| dir.is_dir()));
        dirs.extend(nvm_newest_bin(&home));
    }
    dirs
}

/// PATH with any missing entries of extra appended, or None when nothing is missing.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn path_with<P: AsRef<Path>>(current: Option<std::ffi::OsString>, extra: &[P]) -> Option<std::ffi::OsString> {
    let mut dirs: Vec<PathBuf> = current.as_deref().map(|p| std::env::split_paths(p).collect()).unwrap_or_default();
    let before = dirs.len();
    for dir in extra {
        let dir = dir.as_ref();
        if !dir.as_os_str().is_empty() && !dirs.iter().any(|d| d == dir) {
            dirs.push(dir.to_path_buf());
        }
    }
    if dirs.len() == before {
        return None;
    }
    std::env::join_paths(dirs).ok()
}

/// macOS: an app opened from Finder or the Dock gets a bare PATH (/usr/bin:/bin:/usr/sbin:/sbin),
/// so node, npx and python3 from Homebrew or a per-user install (~/.local/bin, volta, asdf, fnm,
/// nodenv, nvm) would look missing to stdio connectors. Called once at the very start of run(),
/// before any other thread exists, so changing the environment is safe.
#[cfg(target_os = "macos")]
pub fn augment_gui_path() {
    if let Some(path) = path_with(std::env::var_os("PATH"), &mac_path_dirs()) {
        // SAFETY: runs first thing in run(), while the process is still single-threaded.
        unsafe { std::env::set_var("PATH", path) };
    }
}

/// Is Node.js installed? Checked on PATH only; nothing is downloaded.
fn node_available() -> bool {
    let Some(paths) = std::env::var_os("PATH") else { return false };
    let names: &[&str] = if cfg!(windows) { &["node.exe", "node.cmd"] } else { &["node"] };
    std::env::split_paths(&paths).any(|d| names.iter().any(|n| d.join(n).is_file()))
}

/// A built-in local connector: `node <script> <mode> <config dir> [markitdown exe]`. Enabled only
/// when Node is installed, so a missing runtime never leaves a failing connector switched on.
pub fn local_preset(dir: &Path, id: &str) -> Option<Server> {
    let (_, name, mode, always) = LOCAL_SERVERS.iter().find(|(sid, ..)| *sid == id)?;
    let mut args = vec![write_local_script(dir).display().to_string(), mode.to_string(), dir.display().to_string()];
    if *mode == "markitdown" {
        args.push(markitdown_exe().display().to_string());
    }
    Some(Server {
        id: id.to_string(),
        name: name.to_string(),
        enabled: node_available(),
        transport: Transport::Stdio,
        command: "node".into(),
        args,
        approval: Approval::Ask,
        always_tools: always.iter().map(|t| t.to_string()).collect(),
        disabled_tools: Vec::new(),
        ..Server::default()
    })
}

/// Add each built-in local connector once (tracked in mcp_presets.json). One the user removes
/// later is not put back.
fn seed_local(dir: &Path, done: &mut Vec<String>) -> Vec<Server> {
    let mut servers = load_servers(dir);
    let mut added = Vec::new();
    let mut changed = false;
    for (id, ..) in LOCAL_SERVERS {
        if done.iter().any(|d| d == id) {
            continue;
        }
        if !servers.iter().any(|s| s.id == *id) {
            if let Some(preset) = local_preset(dir, id) {
                servers.push(preset.clone());
                added.push(preset);
                changed = true;
            }
        }
        done.push(id.to_string());
    }
    if changed && save_servers(dir, &servers).is_err() {
        return Vec::new();
    }
    added
}

/// Add the built-in connectors once. A preset the user later removes is not put back (the Connectors
/// tab has an "Add the browser" button for that). Returns the servers to start.
pub fn seed_presets(dir: &Path) -> Vec<Server> {
    let done: Vec<String> = std::fs::read_to_string(dir.join(PRESETS_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut done = done;
    let mut added = Vec::new();
    // Keep the written script current when a later build changes it (servers start after this).
    if LOCAL_SERVERS.iter().any(|(id, ..)| done.iter().any(|d| d == id)) {
        let _ = write_local_script(dir);
    }
    if done.iter().any(|id| id == PLAYWRIGHT_ID) {
        upgrade_playwright(dir);
    } else {
        let mut servers = load_servers(dir);
        if !servers.iter().any(|s| s.id == PLAYWRIGHT_ID) {
            let _ = playwright_config(dir);
            let preset = playwright_preset(dir);
            servers.push(preset.clone());
            if save_servers(dir, &servers).is_err() {
                return Vec::new();
            }
            added.push(preset);
        }
        done.push(PLAYWRIGHT_ID.to_string());
    }
    added.extend(seed_local(dir, &mut done));
    let _ = std::fs::write(dir.join(PRESETS_FILE), serde_json::to_string(&done).unwrap_or_default());
    added
}

/// The "Add the browser" button: put the Playwright connector back (or leave the saved one).
pub fn add_playwright(dir: &Path) -> Result<Server, String> {
    let mut servers = load_servers(dir);
    if let Some(found) = servers.iter().find(|s| s.id == PLAYWRIGHT_ID) {
        return Ok(found.clone());
    }
    let preset = playwright_preset(dir);
    servers.push(preset.clone());
    save_servers(dir, &servers)?;
    Ok(preset)
}

// ---------------------------------------------------------------- secrets

/// Names that hold a secret even if the user didn't tick "secret".
pub fn looks_secret(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    ["token", "key", "secret", "password", "passwd", "auth", "bearer", "credential", "cookie", "session"]
        .iter()
        .any(|word| k.contains(word))
}

fn secret_user(id: &str, kind: &str, key: &str) -> String {
    format!("{id}/{kind}/{key}")
}

fn secret_get(id: &str, kind: &str, key: &str) -> Option<String> {
    if let Some(value) = keyring::Entry::new(KEYRING_SERVICE, &secret_user(id, kind, key)).ok().and_then(|e| e.get_password().ok()) {
        return Some(value);
    }
    // Carry over a secret saved by an earlier install under the old name.
    let old = keyring::Entry::new(LEGACY_KEYRING_SERVICE, &secret_user(id, kind, key)).ok()?.get_password().ok()?;
    let _ = secret_set(id, kind, key, &old);
    Some(old)
}

fn secret_set(id: &str, kind: &str, key: &str, value: &str) -> Result<(), String> {
    keyring::Entry::new(KEYRING_SERVICE, &secret_user(id, kind, key))
        .and_then(|entry| entry.set_password(value))
        .map_err(|_| format!("Could not save the secret for {key} in Windows Credential Manager."))
}

fn secret_delete(id: &str, kind: &str, key: &str) {
    if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, &secret_user(id, kind, key)) {
        let _ = entry.delete_credential();
    }
}

pub fn secret_is_set(id: &str, kind: &str, key: &str) -> bool {
    secret_get(id, kind, key).is_some()
}

pub fn forget_secrets(server: &Server) {
    for pair in server.env.iter().filter(|p| p.secret) {
        secret_delete(&server.id, "env", &pair.key);
    }
    for pair in server.headers.iter().filter(|p| p.secret) {
        secret_delete(&server.id, "header", &pair.key);
    }
}

/// The real values, secrets read from Credential Manager.
fn resolve(id: &str, kind: &str, pairs: &[Pair]) -> Vec<(String, String)> {
    pairs
        .iter()
        .filter(|p| !p.key.trim().is_empty())
        .map(|p| {
            let value = if p.secret { secret_get(id, kind, &p.key).unwrap_or_default() } else { p.value.clone() };
            (p.key.trim().to_string(), value)
        })
        .collect()
}

// ---------------------------------------------------------------- input from the page

#[derive(Debug, Clone, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct PairInput {
    pub key: String,
    pub value: String,
    pub secret: bool,
    /// A saved secret the page didn't change ("Replace" not pressed).
    pub keep: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerInput {
    pub name: String,
    pub transport: Transport,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<PairInput>,
    pub url: String,
    pub headers: Vec<PairInput>,
    pub enabled: bool,
}

impl Default for ServerInput {
    fn default() -> Self {
        ServerInput { name: String::new(), transport: Transport::Stdio, command: String::new(), args: Vec::new(), env: Vec::new(), url: String::new(), headers: Vec::new(), enabled: true }
    }
}

pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').chars().take(24).collect::<String>();
    if out.is_empty() { "server".into() } else { out }
}

fn validate(input: &ServerInput) -> Result<(), String> {
    if input.name.trim().is_empty() {
        return Err("Give the connector a name.".into());
    }
    match input.transport {
        Transport::Stdio if input.command.trim().is_empty() => Err("Enter the command that starts the server, for example npx.".into()),
        Transport::Http if !(input.url.trim().starts_with("https://") || input.url.trim().starts_with("http://")) => {
            Err("Enter the server URL, starting with https:// (or http:// for a local server).".into())
        }
        _ => Ok(()),
    }
}

/// Add (id None) or edit a server from the page's form. Secrets go to Credential Manager.
pub fn apply_input(dir: &Path, id: Option<&str>, input: &ServerInput) -> Result<Server, String> {
    validate(input)?;
    let mut servers = load_servers(dir);
    let old = id.and_then(|id| servers.iter().find(|s| s.id == id).cloned());
    if id.is_some() && old.is_none() {
        return Err("That connector is gone.".into());
    }
    let id = match &old {
        Some(server) => server.id.clone(),
        None => {
            let base = slug(&input.name);
            let mut id = base.clone();
            let mut n = 2;
            while servers.iter().any(|s| s.id == id) {
                id = format!("{base}-{n}");
                n += 1;
            }
            id
        }
    };
    let env = store_pairs(&id, "env", &input.env, old.as_ref().map(|s| s.env.as_slice()).unwrap_or(&[]))?;
    let headers = store_pairs(&id, "header", &input.headers, old.as_ref().map(|s| s.headers.as_slice()).unwrap_or(&[]))?;
    let base = old.clone().unwrap_or_default();
    let server = Server {
        id: id.clone(),
        name: input.name.trim().to_string(),
        enabled: input.enabled,
        transport: input.transport,
        command: input.command.trim().to_string(),
        args: input.args.iter().map(|a| a.to_string()).filter(|a| !a.is_empty()).collect(),
        env,
        url: input.url.trim().to_string(),
        headers,
        ..base
    };
    match servers.iter_mut().find(|s| s.id == id) {
        Some(slot) => *slot = server.clone(),
        None => servers.push(server.clone()),
    }
    save_servers(dir, &servers)?;
    Ok(server)
}

fn store_pairs(id: &str, kind: &str, input: &[PairInput], old: &[Pair]) -> Result<Vec<Pair>, String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for pair in input {
        let key = pair.key.trim().to_string();
        if key.is_empty() || !seen.insert(key.to_ascii_lowercase()) {
            continue;
        }
        let secret = pair.secret || looks_secret(&key);
        if secret {
            let had = old.iter().any(|p| p.secret && p.key == key);
            if !(pair.keep && had) {
                secret_set(id, kind, &key, &pair.value)?;
            }
            out.push(Pair { key, value: String::new(), secret: true });
        } else {
            out.push(Pair { key, value: pair.value.clone(), secret: false });
        }
    }
    for gone in old.iter().filter(|p| p.secret && !out.iter().any(|n| n.secret && n.key == p.key)) {
        secret_delete(id, kind, &gone.key);
    }
    Ok(out)
}

/// A form that wasn't saved yet, for "Test connection": the real values, with kept secrets
/// read from the saved server.
pub fn draft(id: Option<&str>, input: &ServerInput) -> Result<(Server, Vec<(String, String)>, Vec<(String, String)>), String> {
    validate(input)?;
    let id = id.unwrap_or("draft");
    let real = |kind: &str, pairs: &[PairInput]| -> Vec<(String, String)> {
        pairs
            .iter()
            .filter(|p| !p.key.trim().is_empty())
            .map(|p| {
                let value = if p.keep { secret_get(id, kind, p.key.trim()).unwrap_or_default() } else { p.value.clone() };
                (p.key.trim().to_string(), value)
            })
            .collect()
    };
    let server = Server {
        id: id.to_string(),
        name: input.name.trim().to_string(),
        enabled: true,
        transport: input.transport,
        command: input.command.trim().to_string(),
        args: input.args.clone(),
        url: input.url.trim().to_string(),
        ..Server::default()
    };
    Ok((server, real("env", &input.env), real("header", &input.headers)))
}

// ---------------------------------------------------------------- import (Claude Desktop / Cursor)

/// Reads the `mcpServers` JSON that Claude Desktop, Cursor (`mcp.json`) and others use. Also
/// takes VS Code's `servers`, or the bare map of servers.
pub fn parse_import(text: &str) -> Result<Vec<ServerInput>, String> {
    let value: Value = serde_json::from_str(text.trim()).map_err(|err| format!("That isn't valid JSON: {err}"))?;
    let map = value
        .get("mcpServers")
        .or_else(|| value.get("servers"))
        .or_else(|| value.pointer("/mcp/servers"))
        .unwrap_or(&value)
        .as_object()
        .ok_or("Expected an \"mcpServers\" object.")?;
    let mut out = Vec::new();
    for (name, entry) in map {
        let Some(obj) = entry.as_object() else { continue };
        let strings = |key: &str| -> Vec<(String, String)> {
            obj.get(key)
                .and_then(Value::as_object)
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect())
                .unwrap_or_default()
        };
        let pairs = |list: Vec<(String, String)>| -> Vec<PairInput> {
            list.into_iter().map(|(key, value)| PairInput { secret: looks_secret(&key), key, value, keep: false }).collect()
        };
        let enabled = !obj.get("disabled").and_then(Value::as_bool).unwrap_or(false);
        if let Some(command) = obj.get("command").and_then(Value::as_str) {
            let args = obj
                .get("args")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect())
                .unwrap_or_default();
            out.push(ServerInput { name: name.clone(), transport: Transport::Stdio, command: command.to_string(), args, env: pairs(strings("env")), enabled, ..ServerInput::default() });
        } else if let Some(url) = ["url", "serverUrl", "httpUrl"].iter().find_map(|k| obj.get(*k).and_then(Value::as_str)) {
            out.push(ServerInput { name: name.clone(), transport: Transport::Http, url: url.to_string(), headers: pairs(strings("headers")), enabled, ..ServerInput::default() });
        }
    }
    if out.is_empty() {
        return Err("No servers found. Paste the part with \"mcpServers\": { ... }.".into());
    }
    Ok(out)
}

// ---------------------------------------------------------------- names and schemas for xAI

fn fnv(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

fn sanitize(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

/// `server__tool`, cleaned to xAI's function-name rules and kept unique within `taken`.
pub fn tool_name(server_id: &str, tool: &str, taken: &HashSet<String>) -> String {
    let full = format!("{}__{}", sanitize(server_id), sanitize(tool));
    let mut name = if full.len() > NAME_MAX { format!("{}_{:08x}", &full[..NAME_MAX - 9], fnv(&full)) } else { full };
    let mut n = 2;
    while taken.contains(&name) {
        let tail = format!("_{n}");
        let keep = name.len().min(NAME_MAX - tail.len());
        name = format!("{}{tail}", &name[..keep]);
        n += 1;
    }
    name
}

const SCHEMA_KEYS: &[&str] = &[
    "type", "description", "properties", "required", "items", "enum", "const", "anyOf", "oneOf", "allOf",
    "minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum", "minLength", "maxLength", "pattern", "format",
    "default", "additionalProperties", "title", "minItems", "maxItems", "uniqueItems", "multipleOf", "nullable",
];
const FORMATS: &[&str] = &["date-time", "date", "time", "email", "uri", "uuid", "ipv4", "ipv6", "hostname"];

/// A tool's input schema, cleaned for xAI: local `$ref`s inlined, unsupported keywords and
/// formats dropped, and always an object with `properties` at the top.
pub fn clean_schema(schema: &Value) -> Value {
    let mut defs = Map::new();
    for key in ["$defs", "definitions"] {
        if let Some(map) = schema.get(key).and_then(Value::as_object) {
            for (name, def) in map {
                defs.insert(format!("#/{key}/{name}"), def.clone());
            }
        }
    }
    let mut out = clean_node(schema, &defs, 0);
    if out.get("type").and_then(Value::as_str) != Some("object") {
        out = json!({ "type": "object", "properties": {} });
    }
    if !out.get("properties").is_some_and(Value::is_object) {
        out["properties"] = json!({});
    }
    out
}

fn clean_node(node: &Value, defs: &Map<String, Value>, depth: usize) -> Value {
    if depth > 12 {
        return json!({});
    }
    let Some(map) = node.as_object() else {
        return if node.as_bool() == Some(true) { json!({}) } else { node.clone() };
    };
    if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
        let mut target = defs.get(reference).map(|t| clean_node(t, defs, depth + 1)).unwrap_or_else(|| json!({}));
        if let (Some(desc), Some(obj)) = (map.get("description"), target.as_object_mut()) {
            obj.insert("description".into(), desc.clone());
        }
        return target;
    }
    let mut out = Map::new();
    for (key, value) in map {
        if !SCHEMA_KEYS.contains(&key.as_str()) {
            continue;
        }
        let cleaned = match key.as_str() {
            "properties" => {
                let Some(props) = value.as_object() else { continue };
                Value::Object(props.iter().map(|(k, v)| (k.clone(), clean_node(v, defs, depth + 1))).collect())
            }
            "items" | "additionalProperties" => {
                if value.is_object() { clean_node(value, defs, depth + 1) } else { value.clone() }
            }
            "anyOf" | "oneOf" | "allOf" => {
                let Some(list) = value.as_array() else { continue };
                Value::Array(list.iter().map(|v| clean_node(v, defs, depth + 1)).collect())
            }
            "required" => {
                let Some(list) = value.as_array() else { continue };
                Value::Array(list.iter().filter(|v| v.is_string()).cloned().collect())
            }
            "format" => {
                if value.as_str().is_some_and(|f| FORMATS.contains(&f)) { value.clone() } else { continue }
            }
            _ => value.clone(),
        };
        out.insert(key.clone(), cleaned);
    }
    Value::Object(out)
}

// ---------------------------------------------------------------- approvals

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Free,
    Ask,
    Off,
}

pub fn decide(server: &Server, tool: &str, read_only: bool) -> Verdict {
    if !server.enabled || server.disabled_tools.iter().any(|t| t == tool) {
        return Verdict::Off;
    }
    if server.always_tools.iter().any(|t| t == tool) {
        return Verdict::Free;
    }
    match server.approval {
        Approval::Always => Verdict::Free,
        Approval::ReadOnly if read_only => Verdict::Free,
        _ => Verdict::Ask,
    }
}

// ---------------------------------------------------------------- live connections

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// off, connecting, connected, error, needs_oauth.
    pub state: &'static str,
    pub error: String,
    /// "server-name 1.2.3" from the server's hello.
    pub info: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub name: String,
    pub title: String,
    pub description: String,
    pub read_only: bool,
    #[serde(skip)]
    pub schema: Value,
}

struct Live {
    service: tokio::sync::Mutex<Option<RunningService<RoleClient, ()>>>,
    peer: Peer<RoleClient>,
    tools: Vec<ToolInfo>,
}

#[derive(Default)]
struct Slot {
    live: Option<Arc<Live>>,
    status: Status,
    generation: u64,
    last_try: Option<Instant>,
}

static SLOTS: LazyLock<Mutex<HashMap<String, Slot>>> = LazyLock::new(Default::default);
type Notify = Box<dyn Fn() + Send + Sync>;
static NOTIFY: LazyLock<Mutex<Option<Notify>>> = LazyLock::new(Default::default);

/// Called whenever a server's status changes (the app emits `mcp-changed`).
pub fn set_notifier(f: impl Fn() + Send + Sync + 'static) {
    *NOTIFY.lock().unwrap() = Some(Box::new(f));
}

fn notify() {
    if let Some(f) = NOTIFY.lock().unwrap().as_ref() {
        f();
    }
}

pub fn status_of(id: &str) -> Status {
    let slots = SLOTS.lock().unwrap();
    match slots.get(id) {
        Some(slot) => {
            let mut status = slot.status.clone();
            if status.state == "connected" && slot.live.as_ref().is_some_and(|l| l.peer.is_transport_closed()) {
                status = Status { state: "error", error: "The server stopped. It reconnects on the next use, or press Reconnect.".into(), info: status.info };
            }
            if status.state.is_empty() { Status { state: "off", ..Status::default() } } else { status }
        }
        None => Status { state: "off", ..Status::default() },
    }
}

pub fn tools_of(id: &str) -> Vec<ToolInfo> {
    SLOTS.lock().unwrap().get(id).and_then(|s| s.live.as_ref().map(|l| l.tools.clone())).unwrap_or_default()
}

async fn shut(live: Arc<Live>) {
    if let Some(service) = live.service.lock().await.take() {
        let _ = tokio::time::timeout(Duration::from_secs(5), service.cancel()).await;
    }
}

/// Close a server's connection and mark it off.
/// Show "connecting" right away, before the background connect starts.
pub fn mark_connecting(id: &str) {
    let mut slots = SLOTS.lock().unwrap();
    slots.entry(id.to_string()).or_default().status = Status { state: "connecting", ..Status::default() };
}

pub async fn disconnect(id: &str) {
    let old = {
        let mut slots = SLOTS.lock().unwrap();
        let slot = slots.entry(id.to_string()).or_default();
        slot.generation += 1;
        slot.status = Status { state: "off", ..Status::default() };
        slot.live.take()
    };
    if let Some(live) = old {
        shut(live).await;
    }
    notify();
}

pub async fn forget(id: &str) {
    disconnect(id).await;
    SLOTS.lock().unwrap().remove(id);
    notify();
}

/// (Re)connect a saved server; the result lands in its status.
pub async fn connect(server: &Server) {
    let (generation, old) = {
        let mut slots = SLOTS.lock().unwrap();
        let slot = slots.entry(server.id.clone()).or_default();
        slot.generation += 1;
        slot.status = Status { state: "connecting", ..Status::default() };
        slot.last_try = Some(Instant::now());
        (slot.generation, slot.live.take())
    };
    notify();
    if let Some(live) = old {
        shut(live).await;
    }
    let env = resolve(&server.id, "env", &server.env);
    let headers = resolve(&server.id, "header", &server.headers);
    let result = open(server, &env, &headers).await;
    let stale = {
        let mut slots = SLOTS.lock().unwrap();
        let slot = slots.entry(server.id.clone()).or_default();
        if slot.generation != generation {
            result.ok().map(|(live, _)| Arc::new(live))
        } else {
            match result {
                Ok(live) => {
                    slot.status = Status { state: "connected", error: String::new(), info: live.1.clone() };
                    slot.live = Some(Arc::new(live.0));
                }
                Err(err) => slot.status = failure(err),
            }
            None
        }
    };
    if let Some(live) = stale {
        shut(live).await;
    }
    notify();
}

fn failure(err: String) -> Status {
    let lower = err.to_ascii_lowercase();
    if lower.contains("authrequired") || lower.contains("401") || lower.contains("unauthorized") || lower.contains("www-authenticate") || lower.contains("oauth") {
        Status { state: "needs_oauth", error: "This server needs OAuth sign-in, which Sidekix doesn't support yet (coming later). If it takes an API key, add it as an Authorization header instead.".into(), info: String::new() }
    } else {
        Status { state: "error", error: err, info: String::new() }
    }
}

/// Try a form without saving it: connect, list tools, close.
pub async fn test(server: &Server, env: &[(String, String)], headers: &[(String, String)]) -> Result<String, String> {
    match open(server, env, headers).await {
        Ok((live, info)) => {
            let count = live.tools.len();
            shut(Arc::new(live)).await;
            let who = if info.is_empty() { String::new() } else { format!(" to {info}") };
            Ok(format!("Connected{who}: {count} tool{}.", if count == 1 { "" } else { "s" }))
        }
        Err(err) => Err(failure(err).error),
    }
}

fn tail(lines: &Mutex<Vec<String>>) -> String {
    let lines = lines.lock().unwrap();
    let text = lines.iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" / ");
    if text.is_empty() { String::new() } else { format!(" Server said: {}", text.chars().take(300).collect::<String>()) }
}

/// Why a stdio command can't start. Node and npx get a plain-English fix.
fn missing_command(command: &str) -> String {
    let base = command.rsplit(['\\', '/']).next().unwrap_or(command).to_ascii_lowercase();
    let base = base.trim_end_matches(".cmd").trim_end_matches(".exe");
    if matches!(base, "npx" | "node" | "npm") {
        format!("Node.js isn't installed (Sidekix can't find \"{base}\"), and this connector needs it. Install the LTS version from https://nodejs.org, restart Sidekix, and it will connect. Until then Grok can still open pages with open_url.")
    } else {
        format!("Can't find \"{command}\". Is it installed and on PATH?")
    }
}

async fn open(server: &Server, env: &[(String, String)], headers: &[(String, String)]) -> Result<(Live, String), String> {
    // reqwest 0.13 (inside rmcp) needs a process-wide TLS provider; Sidekix uses ring everywhere.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let stderr_lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let service = match server.transport {
        Transport::Stdio => {
            use process_wrap::tokio::{CommandWrap, KillOnDrop};
            let mut command = rmcp::transport::which_command(&server.command)
                .map_err(|_| missing_command(&server.command))?;
            command.args(&server.args);
            for (key, value) in env {
                command.env(key, value);
            }
            let mut wrap = CommandWrap::from(command);
            #[cfg(windows)]
            {
                // No console window, and in a job object so the server dies with Sidekix.
                wrap.wrap(process_wrap::tokio::CreationFlags(0x0800_0000));
                wrap.wrap(process_wrap::tokio::JobObject);
            }
            wrap.wrap(KillOnDrop);
            let (process, stderr) = rmcp::transport::TokioChildProcess::builder(wrap)
                .stderr(std::process::Stdio::piped())
                .spawn()
                .map_err(|err| format!("Could not start \"{}\": {err}", server.command))?;
            if let Some(stderr) = stderr {
                let lines = stderr_lines.clone();
                tokio::spawn(async move {
                    use tokio::io::{AsyncBufReadExt, BufReader};
                    let mut reader = BufReader::new(stderr).lines();
                    while let Ok(Some(line)) = reader.next_line().await {
                        let line = line.trim().to_string();
                        if line.is_empty() {
                            continue;
                        }
                        let mut lines = lines.lock().unwrap();
                        lines.push(line);
                        if lines.len() > 20 {
                            lines.remove(0);
                        }
                    }
                });
            }
            match tokio::time::timeout(CONNECT_STDIO, ().serve(process)).await {
                Err(_) => return Err(format!("The server didn't answer within {} seconds.{}", CONNECT_STDIO.as_secs(), tail(&stderr_lines))),
                Ok(Err(err)) => return Err(format!("The server didn't start: {err}.{}", tail(&stderr_lines))),
                Ok(Ok(service)) => service,
            }
        }
        Transport::Http => {
            use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
            use rmcp::transport::StreamableHttpClientTransport;
            let mut config = StreamableHttpClientTransportConfig::with_uri(server.url.clone());
            let mut custom = HashMap::new();
            for (key, value) in headers {
                if key.eq_ignore_ascii_case("authorization") && value.len() > 7 && value[..7].eq_ignore_ascii_case("bearer ") {
                    config = config.auth_header(value[7..].trim().to_string());
                    continue;
                }
                let name = http::HeaderName::from_bytes(key.as_bytes()).map_err(|_| format!("\"{key}\" isn't a valid header name."))?;
                let value = http::HeaderValue::from_str(value).map_err(|_| format!("The value of header \"{key}\" has characters a header can't carry."))?;
                custom.insert(name, value);
            }
            config = config.custom_headers(custom);
            let transport = StreamableHttpClientTransport::from_config(config);
            match tokio::time::timeout(CONNECT_HTTP, ().serve(transport)).await {
                Err(_) => return Err(format!("The server didn't answer within {} seconds.", CONNECT_HTTP.as_secs())),
                Ok(Err(err)) => return Err(format!("Could not connect: {err} ({err:?})").chars().take(600).collect()),
                Ok(Ok(service)) => service,
            }
        }
    };
    let info = service
        .peer_info()
        .and_then(|info| serde_json::to_value(&*info).ok())
        .map(|v| {
            let name = v.pointer("/serverInfo/name").and_then(Value::as_str).unwrap_or("").to_string();
            let version = v.pointer("/serverInfo/version").and_then(Value::as_str).unwrap_or("");
            if version.is_empty() { name } else { format!("{name} {version}") }
        })
        .unwrap_or_default();
    let tools = match tokio::time::timeout(LIST_TIMEOUT, service.peer().list_all_tools()).await {
        Err(_) => {
            let _ = service.cancel().await;
            return Err("The server connected but didn't list its tools in time.".into());
        }
        Ok(Err(err)) => {
            let _ = service.cancel().await;
            return Err(format!("The server connected but listing tools failed: {err}"));
        }
        Ok(Ok(tools)) => tools,
    };
    let tools = tools
        .into_iter()
        .filter_map(|tool| serde_json::to_value(&tool).ok())
        .map(|v| ToolInfo {
            name: v.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
            title: v.get("title").or_else(|| v.pointer("/annotations/title")).and_then(Value::as_str).unwrap_or("").to_string(),
            description: v.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
            read_only: v.pointer("/annotations/readOnlyHint").and_then(Value::as_bool).unwrap_or(false),
            schema: v.get("inputSchema").cloned().unwrap_or_else(|| json!({})),
        })
        .filter(|t| !t.name.is_empty())
        .collect();
    let peer = service.peer().clone();
    Ok((Live { service: tokio::sync::Mutex::new(Some(service)), peer, tools }, info))
}

/// The live connection, connecting first if needed (enabled servers only).
async fn ensure(server: &Server) -> Result<Arc<Live>, String> {
    let have = SLOTS.lock().unwrap().get(&server.id).and_then(|s| s.live.clone());
    if let Some(live) = have {
        if !live.peer.is_transport_closed() {
            return Ok(live);
        }
    }
    connect(server).await;
    let slots = SLOTS.lock().unwrap();
    let slot = slots.get(&server.id);
    match slot.and_then(|s| s.live.clone()) {
        Some(live) => Ok(live),
        None => Err(slot.map(|s| s.status.error.clone()).filter(|e| !e.is_empty()).unwrap_or_else(|| "Could not connect.".into())),
    }
}

/// Connect every enabled server (at startup).
pub async fn connect_enabled(dir: &Path) {
    let servers = load_servers(dir);
    let tasks = servers.into_iter().filter(|s| s.enabled).map(|s| async move { connect(&s).await });
    futures_util::future::join_all(tasks).await;
}

/// Call one tool. Ok: the MCP result as JSON. Retries once after a crash or dropped connection.
pub async fn call(server: &Server, tool: &str, args: Map<String, Value>) -> Result<Value, String> {
    for attempt in 0..2 {
        let live = ensure(server).await?;
        let params = CallToolRequestParams::new(tool.to_string()).with_arguments(args.clone());
        match tokio::time::timeout(CALL_TIMEOUT, live.peer.call_tool(params)).await {
            Err(_) => return Err(format!("The tool didn't finish within {} seconds.", CALL_TIMEOUT.as_secs())),
            Ok(Ok(result)) => return serde_json::to_value(&result).map_err(|err| err.to_string()),
            Ok(Err(ServiceError::McpError(err))) => return Err(err.message.to_string()),
            Ok(Err(err)) => {
                if attempt == 0 && live.peer.is_transport_closed() {
                    continue;
                }
                return Err(err.to_string());
            }
        }
    }
    Err("The server keeps dropping the connection.".into())
}

// ---------------------------------------------------------------- what Grok is offered

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub server_id: String,
    pub server_name: String,
    pub tool: String,
    pub read_only: bool,
}

#[derive(Debug, Default)]
pub struct Offer {
    pub defs: Vec<Value>,
    pub map: HashMap<String, Target>,
    /// Tools left out because of `MAX_TOOLS`.
    pub dropped: usize,
}

/// The function definitions for the enabled servers' tools that aren't switched off.
pub fn build_offer(servers: &[Server], tools: &dyn Fn(&str) -> Vec<ToolInfo>) -> Offer {
    let mut offer = Offer::default();
    let mut taken = HashSet::new();
    for server in servers.iter().filter(|s| s.enabled) {
        for tool in tools(&server.id) {
            if server.disabled_tools.iter().any(|t| *t == tool.name) {
                continue;
            }
            if offer.defs.len() >= MAX_TOOLS {
                offer.dropped += 1;
                continue;
            }
            let name = tool_name(&server.id, &tool.name, &taken);
            taken.insert(name.clone());
            let about = if tool.description.trim().is_empty() { tool.title.clone() } else { tool.description.clone() };
            let description: String = format!("[{} connector] {}", server.name, about.trim()).chars().take(1000).collect();
            offer.defs.push(json!({
                "type": "function",
                "name": name,
                "description": description,
                "parameters": clean_schema(&tool.schema),
            }));
            offer.map.insert(name, Target { server_id: server.id.clone(), server_name: server.name.clone(), tool: tool.name.clone(), read_only: tool.read_only });
        }
    }
    offer
}

/// Offer for one chat request. Enabled servers that aren't connected get a (re)connect; the
/// request waits a few seconds for servers that are still connecting.
pub async fn offer(dir: &Path) -> Offer {
    let servers = load_servers(dir);
    let mut waiting = Vec::new();
    for server in servers.iter().filter(|s| s.enabled) {
        let (state, recent) = {
            let slots = SLOTS.lock().unwrap();
            let slot = slots.get(&server.id);
            (
                slot.map(|s| s.status.state).unwrap_or("off"),
                slot.and_then(|s| s.last_try).is_some_and(|t| t.elapsed() < Duration::from_secs(60)),
            )
        };
        let closed = status_of(&server.id).state == "error" && state == "connected";
        if state == "connecting" || state.is_empty() || state == "off" || closed || (state == "error" && !recent) {
            let server = server.clone();
            let needs_start = state != "connecting";
            waiting.push(tokio::spawn(async move {
                if needs_start {
                    connect(&server).await;
                } else {
                    while status_of(&server.id).state == "connecting" {
                        tokio::time::sleep(Duration::from_millis(200)).await;
                    }
                }
            }));
        }
    }
    if !waiting.is_empty() {
        let _ = tokio::time::timeout(Duration::from_secs(6), futures_util::future::join_all(waiting)).await;
    }
    build_offer(&servers, &tools_of)
}

/// How many tools the enabled servers would offer, and how many the cap leaves out.
pub fn offer_counts(dir: &Path) -> (usize, usize) {
    let offer = build_offer(&load_servers(dir), &tools_of);
    (offer.defs.len(), offer.dropped)
}

// ---------------------------------------------------------------- results back to Grok

/// Width and height of a PNG, GIF or JPEG from its first bytes. None: unknown format.
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() >= 24 && bytes.starts_with(b"\x89PNG") {
        let be = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        return Some((be(16), be(20)));
    }
    if bytes.len() >= 10 && bytes.starts_with(b"GIF8") {
        return Some((u16::from_le_bytes([bytes[6], bytes[7]]) as u32, u16::from_le_bytes([bytes[8], bytes[9]]) as u32));
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
            if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC {
                let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]) as u32;
                return Some((w, h));
            }
            i += 2 + len;
        }
    }
    None
}

/// xAI refuses images under 512 pixels in total; such a picture is described instead.
const MIN_PIXELS: u64 = 512;

fn image_dims(data: &str) -> Option<(u32, u32)> {
    use base64::Engine;
    let head: String = data.chars().filter(|c| !c.is_whitespace()).take(87_380).collect();
    let head = &head[..head.len() / 4 * 4];
    let bytes = base64::engine::general_purpose::STANDARD.decode(head).ok()?;
    image_size(&bytes)
}

/// An MCP tool result as text for Grok, plus images (mime, base64) to show it.
pub fn result_text(result: &Value) -> (String, Vec<(String, String)>) {
    let mut parts = Vec::new();
    let mut images = Vec::new();
    for block in result.get("content").and_then(Value::as_array).into_iter().flatten() {
        let kind = block.get("type").and_then(Value::as_str).unwrap_or("");
        match kind {
            "text" => parts.push(block.get("text").and_then(Value::as_str).unwrap_or("").to_string()),
            "image" => {
                let mime = block.get("mimeType").and_then(Value::as_str).unwrap_or("image/png").to_string();
                let data = block.get("data").and_then(Value::as_str).unwrap_or("");
                let kb = data.len() * 3 / 4 / 1024;
                let dims = image_dims(data);
                let size = dims.map(|(w, h)| format!(", {w}x{h} px")).unwrap_or_default();
                let too_small = dims.is_some_and(|(w, h)| (w as u64) * (h as u64) < MIN_PIXELS);
                if too_small {
                    parts.push(format!("[image ({mime}{size}): too small to show]"));
                } else if images.len() < 2 && !data.is_empty() && data.len() < 5_000_000 && mime.starts_with("image/") {
                    images.push((mime.clone(), data.to_string()));
                    parts.push(format!("[image ({mime}{size}, {kb} KB): attached below]"));
                } else {
                    parts.push(format!("[image ({mime}, {kb} KB): not shown]"));
                }
            }
            "audio" => parts.push("[audio clip: not shown]".into()),
            "resource" => {
                let res = block.get("resource").cloned().unwrap_or(Value::Null);
                match res.get("text").and_then(Value::as_str) {
                    Some(text) => parts.push(text.to_string()),
                    None => parts.push(format!("[resource {}]", res.get("uri").and_then(Value::as_str).unwrap_or(""))),
                }
            }
            "resource_link" => parts.push(format!(
                "[link: {} {}]",
                block.get("name").and_then(Value::as_str).unwrap_or(""),
                block.get("uri").and_then(Value::as_str).unwrap_or("")
            )),
            _ => {}
        }
    }
    if parts.iter().all(|p| p.trim().is_empty()) {
        if let Some(structured) = result.get("structuredContent").filter(|v| !v.is_null()) {
            parts = vec![structured.to_string()];
        }
    }
    let mut text = parts.join("\n");
    if text.trim().is_empty() {
        text = "(the tool returned nothing)".into();
    }
    if text.chars().count() > RESULT_CAP {
        text = text.chars().take(RESULT_CAP).collect::<String>() + "\n…(cut off)";
    }
    if result.get("isError").and_then(Value::as_bool).unwrap_or(false) {
        text = format!("error: {text}");
    }
    (text, images)
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gui_path_gets_missing_homebrew_folders_once() {
        let joined = std::env::join_paths(["/usr/bin", "/bin"]).unwrap();
        let added = path_with(Some(joined), &["/opt/homebrew/bin", "/usr/local/bin"]).unwrap();
        let dirs: Vec<PathBuf> = std::env::split_paths(&added).collect();
        assert_eq!(dirs, ["/usr/bin", "/bin", "/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
        assert!(path_with(Some(added), &["/opt/homebrew/bin", "/usr/local/bin"]).is_none());
        assert_eq!(path_with(None, &["/opt/homebrew/bin"]).map(PathBuf::from), Some(PathBuf::from("/opt/homebrew/bin")));
    }

    #[test]
    fn nvm_newest_node_is_picked_by_version_numbers() {
        let dir = temp("nvm");
        let versions = dir.join(".nvm").join("versions").join("node");
        for v in ["v9.11.2", "v26.9.0", "v26.10.0", "v20.1.0"] {
            std::fs::create_dir_all(versions.join(v).join("bin")).unwrap();
        }
        // A version folder without bin is ignored.
        std::fs::create_dir_all(versions.join("v30.0.0")).unwrap();
        assert_eq!(nvm_newest_bin(&dir), Some(versions.join("v26.10.0").join("bin")));
        assert_eq!(nvm_newest_bin(&temp("no-nvm")), None);
        let home = PathBuf::from("/Users/me");
        let added = path_with(Some(std::env::join_paths(["/usr/bin", "/bin"]).unwrap()), &[home.join(".local/bin")]).unwrap();
        let dirs: Vec<PathBuf> = std::env::split_paths(&added).collect();
        assert_eq!(dirs, [PathBuf::from("/usr/bin"), PathBuf::from("/bin"), home.join(".local/bin")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_browser_prefers_installed_chrome_then_edge() {
        assert_eq!(mac_browser_for(true, false), "chrome");
        assert_eq!(mac_browser_for(true, true), "chrome");
        assert_eq!(mac_browser_for(false, true), "msedge");
        assert_eq!(mac_browser_for(false, false), "chromium");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_saved_macos_browser_connector_without_a_browser_gets_one() {
        let dir = temp("mac-browser");
        let mut old = playwright_preset(&dir);
        let at = old.args.iter().position(|a| a == "--browser").unwrap();
        old.args.drain(at..at + 2);
        save_servers(&dir, &[old]).unwrap();
        std::fs::write(dir.join(PRESETS_FILE), "[\"playwright\"]").unwrap();
        seed_presets(&dir);
        let saved = load_servers(&dir);
        let args = &saved[0].args;
        let at = args.iter().position(|a| a == "--browser").expect("browser added");
        assert_eq!(args[at - 1], PLAYWRIGHT_PACKAGE);
        assert_eq!(args[at + 1], mac_browser());
        upgrade_playwright(&dir);
        assert_eq!(load_servers(&dir)[0].args, *args, "added once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn playwright_uses_edge_except_on_macos() {
        let args = playwright_args(Path::new("profile"), Path::new("cfg.json"));
        assert_eq!(&args[..2], ["-y", PLAYWRIGHT_PACKAGE]);
        let at = args.iter().position(|a| a == "--browser").expect("a browser is named");
        if cfg!(target_os = "macos") {
            assert!(["chrome", "msedge", "chromium"].contains(&args[at + 1].as_str()), "{}", args[at + 1]);
        } else {
            assert_eq!(args[at + 1], "msedge");
        }
        assert!(args.windows(2).any(|w| w[0] == "--caps" && w[1] == "vision"));
        assert!(args.windows(2).any(|w| w[0] == "--user-data-dir" && w[1] == "profile"));
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("orb-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_browser_preset_is_added_once_and_stays_removed() {
        let dir = temp("preset");
        let added = seed_presets(&dir);
        assert_eq!(added.len(), 1 + LOCAL_SERVERS.len());
        let saved = load_servers(&dir);
        assert_eq!(saved.len(), 1 + LOCAL_SERVERS.len());
        let pw = &saved[0];
        assert!(pw.enabled && pw.id == PLAYWRIGHT_ID && pw.command == "npx");
        assert!(pw.args.iter().any(|a| a == "--browser"));
        assert_eq!(pw.args.iter().any(|a| a == "msedge"), !cfg!(target_os = "macos") || playwright_browser() == "msedge");
        assert!(pw.args.iter().any(|a| a == PLAYWRIGHT_PACKAGE));
        let at = pw.args.iter().position(|a| a == "--user-data-dir").unwrap();
        assert!(pw.args[at + 1].ends_with("browser-profile"), "its own profile folder");
        // A second launch adds nothing; removing it keeps it removed.
        assert!(seed_presets(&dir).is_empty());
        save_servers(&dir, &[]).unwrap();
        assert!(seed_presets(&dir).is_empty() && load_servers(&dir).is_empty());
        // The button puts it back, once.
        assert_eq!(add_playwright(&dir).unwrap().id, PLAYWRIGHT_ID);
        assert_eq!(add_playwright(&dir).unwrap().id, PLAYWRIGHT_ID);
        assert_eq!(load_servers(&dir).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn browser_tools_that_look_run_free_and_tools_that_act_ask() {
        let pw = playwright_preset(&temp("verdicts"));
        for free in ["browser_navigate", "browser_navigate_back", "browser_snapshot", "browser_take_screenshot", "browser_tabs", "browser_wait_for", "browser_console_messages", "browser_network_requests"] {
            assert_eq!(decide(&pw, free, true), Verdict::Free, "{free}");
        }
        for acts in ["browser_click", "browser_type", "browser_fill_form", "browser_select_option", "browser_press_key", "browser_file_upload", "browser_drag", "browser_evaluate", "browser_handle_dialog", "browser_hover"] {
            assert_eq!(decide(&pw, acts, false), Verdict::Ask, "{acts}");
        }
        assert_eq!(decide(&pw, "browser_run_code_unsafe", false), Verdict::Off);
    }

    #[test]
    fn a_saved_browser_connector_gets_the_config_and_the_wheel() {
        let dir = temp("upgrade");
        // A v0.8.29-style saved connector, plus one tool the user allowed themselves.
        let mut old = playwright_preset(&dir);
        old.args.truncate(6);
        old.always_tools.retain(|t| t != "browser_mouse_wheel");
        old.always_tools.push("browser_press_key".into());
        save_servers(&dir, &[old]).unwrap();
        std::fs::write(dir.join(PRESETS_FILE), "[\"playwright\"]").unwrap();
        seed_presets(&dir);
        let saved = load_servers(&dir);
        let pw = &saved[0];
        let at = pw.args.iter().position(|a| a == "--config").unwrap();
        assert!(pw.args[at + 1].ends_with(PLAYWRIGHT_CONFIG));
        assert!(std::fs::read_to_string(dir.join(PLAYWRIGHT_CONFIG)).unwrap().contains("--test-type"));
        let caps = pw.args.iter().position(|a| a == "--caps").unwrap();
        assert_eq!(pw.args[caps + 1], "vision");
        assert!(pw.always_tools.iter().any(|t| t == "browser_mouse_wheel"));
        assert!(pw.always_tools.iter().any(|t| t == "browser_press_key"), "the user's own choice stays");
        // Running again changes nothing (no duplicate args).
        upgrade_playwright(&dir);
        let again = load_servers(&dir);
        assert_eq!(again[0].args, pw.args);
        assert_eq!(again[0].always_tools, pw.always_tools);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scrolling_with_the_wheel_is_free_and_clicking_still_asks() {
        let pw = playwright_preset(&temp("wheel"));
        assert_eq!(decide(&pw, "browser_mouse_wheel", false), Verdict::Free);
        for acts in ["browser_click", "browser_type", "browser_mouse_click_xy"] {
            assert_eq!(decide(&pw, acts, false), Verdict::Ask, "{acts}");
        }
    }

    #[test]
    fn a_missing_node_gets_a_plain_message() {
        assert!(missing_command("npx").contains("Node.js isn't installed"));
        assert!(missing_command(r"C:\Program Files\nodejs\npx.cmd").contains("nodejs.org"));
        assert!(missing_command("uvx").starts_with("Can't find"));
    }

    /// Real run on a PC with Node: `cargo test --lib -- --ignored e2e_playwright`.
    #[test]
    #[ignore]
    fn e2e_playwright_starts_and_lists_its_tools() {
        let dir = temp("e2e");
        let pw = playwright_preset(&dir);
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let out = rt.block_on(test(&pw, &[], &[])).expect("Playwright MCP should start");
        println!("{out}");
        assert!(out.starts_with("Connected"), "{out}");
    }

    fn server(id: &str, approval: Approval) -> Server {
        Server { id: id.into(), name: id.to_uppercase(), enabled: true, approval, ..Server::default() }
    }

    fn tool(name: &str, read_only: bool) -> ToolInfo {
        ToolInfo { name: name.into(), title: String::new(), description: format!("Does {name}"), read_only, schema: json!({"type": "object", "properties": {"q": {"type": "string"}}}) }
    }

    #[test]
    fn names_are_namespaced_sanitized_short_and_unique() {
        let mut taken = HashSet::new();
        assert_eq!(tool_name("github", "search_issues", &taken), "github__search_issues");
        assert_eq!(tool_name("my server", "get.file/v2", &taken), "my_server__get_file_v2");
        let long = tool_name("a-really-long-server-name", &"x".repeat(80), &taken);
        assert!(long.len() <= 64 && long.starts_with("a-really-long-server-name__"));
        assert!(long.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
        taken.insert("github__search_issues".to_string());
        assert_eq!(tool_name("github", "search_issues", &taken), "github__search_issues_2");
        assert_eq!(slug("GitHub (work)!"), "github-work");
        assert_eq!(slug("  "), "server");
    }

    #[test]
    fn schemas_are_cleaned_for_xai() {
        let raw = json!({
            "$schema": "http://json-schema.org/draft-07/schema#",
            "type": "object",
            "properties": {
                "url": {"type": "string", "format": "uri", "examples": ["x"]},
                "when": {"type": "string", "format": "weird-format"},
                "opts": {"$ref": "#/$defs/Opts", "description": "Options"},
                "tags": {"type": "array", "items": {"type": "string", "deprecated": true}}
            },
            "required": ["url", 3],
            "additionalProperties": false,
            "$defs": {"Opts": {"type": "object", "properties": {"deep": {"type": "boolean"}}}}
        });
        let clean = clean_schema(&raw);
        assert!(clean.get("$schema").is_none() && clean.get("$defs").is_none());
        assert_eq!(clean["properties"]["url"], json!({"type": "string", "format": "uri"}));
        assert_eq!(clean["properties"]["when"], json!({"type": "string"}));
        assert_eq!(clean["properties"]["opts"]["properties"]["deep"]["type"], "boolean");
        assert_eq!(clean["properties"]["opts"]["description"], "Options");
        assert_eq!(clean["properties"]["tags"]["items"], json!({"type": "string"}));
        assert_eq!(clean["required"], json!(["url"]));
        assert_eq!(clean["additionalProperties"], json!(false));
        assert_eq!(clean_schema(&json!({})), json!({"type": "object", "properties": {}}));
        assert_eq!(clean_schema(&json!({"type": "object"})), json!({"type": "object", "properties": {}}));
        // A self-referencing schema stops instead of looping.
        let looped = json!({"type": "object", "properties": {"n": {"$ref": "#/definitions/N"}}, "definitions": {"N": {"type": "object", "properties": {"next": {"$ref": "#/definitions/N"}}}}});
        assert_eq!(clean_schema(&looped)["type"], "object");
    }

    #[test]
    fn approval_modes() {
        let ask = server("s", Approval::Ask);
        assert_eq!(decide(&ask, "read", true), Verdict::Ask);
        let ro = server("s", Approval::ReadOnly);
        assert_eq!(decide(&ro, "read", true), Verdict::Free);
        assert_eq!(decide(&ro, "write", false), Verdict::Ask);
        let always = server("s", Approval::Always);
        assert_eq!(decide(&always, "write", false), Verdict::Free);
        let mut picked = server("s", Approval::Ask);
        picked.always_tools = vec!["write".into()];
        assert_eq!(decide(&picked, "write", false), Verdict::Free);
        assert_eq!(decide(&picked, "other", false), Verdict::Ask);
        picked.disabled_tools = vec!["write".into()];
        assert_eq!(decide(&picked, "write", false), Verdict::Off);
        let mut off = server("s", Approval::Always);
        off.enabled = false;
        assert_eq!(decide(&off, "read", true), Verdict::Off);
    }

    #[test]
    fn imports_claude_and_cursor_json() {
        let text = r#"{"mcpServers": {
            "github": {"command": "npx", "args": ["-y", "@modelcontextprotocol/server-github"], "env": {"GITHUB_PERSONAL_ACCESS_TOKEN": "ghp_x", "LOG_LEVEL": "info"}},
            "remote": {"url": "https://mcp.example.com/mcp", "headers": {"Authorization": "Bearer abc", "X-Team": "ops"}},
            "old": {"command": "uvx", "args": ["mcp-server-time"], "disabled": true},
            "junk": 5
        }}"#;
        let list = parse_import(text).unwrap();
        assert_eq!(list.len(), 3);
        let gh = list.iter().find(|s| s.name == "github").unwrap();
        assert_eq!(gh.transport, Transport::Stdio);
        assert_eq!(gh.args, vec!["-y", "@modelcontextprotocol/server-github"]);
        assert!(gh.env.iter().find(|p| p.key == "GITHUB_PERSONAL_ACCESS_TOKEN").unwrap().secret);
        assert!(!gh.env.iter().find(|p| p.key == "LOG_LEVEL").unwrap().secret);
        let remote = list.iter().find(|s| s.name == "remote").unwrap();
        assert_eq!(remote.transport, Transport::Http);
        assert!(remote.headers.iter().find(|p| p.key == "Authorization").unwrap().secret);
        assert!(!remote.headers.iter().find(|p| p.key == "X-Team").unwrap().secret);
        assert!(!list.iter().find(|s| s.name == "old").unwrap().enabled);
        // VS Code's "servers" and a bare map work too; junk is refused.
        assert_eq!(parse_import(r#"{"servers": {"t": {"command": "x"}}}"#).unwrap().len(), 1);
        assert_eq!(parse_import(r#"{"t": {"url": "http://localhost:3001/mcp"}}"#).unwrap()[0].transport, Transport::Http);
        assert!(parse_import("{}").is_err());
        assert!(parse_import("not json").is_err());
    }

    #[test]
    fn secret_names_and_offer_cap() {
        assert!(looks_secret("GITHUB_TOKEN") && looks_secret("api_key") && looks_secret("Authorization") && looks_secret("DB_PASSWORD"));
        assert!(!looks_secret("PATH") && !looks_secret("LOG_LEVEL") && !looks_secret("X-Team"));
        let mut a = server("a", Approval::Ask);
        a.disabled_tools = vec!["t1".into()];
        let mut b = server("b", Approval::Ask);
        b.enabled = false;
        let many = |id: &str| -> Vec<ToolInfo> { (0..50).map(|i| tool(&format!("{id}t{i}"), false)).collect() };
        let c = server("c", Approval::Ask);
        let d = server("d", Approval::Ask);
        let offer = build_offer(&[a, b, c, d], &|id| if id == "a" { vec![tool("t1", true), tool("t2", true)] } else { many(id) });
        assert_eq!(offer.defs.len(), MAX_TOOLS);
        assert_eq!(offer.dropped, 1 + 50 + 50 - MAX_TOOLS);
        assert!(offer.map.contains_key("a__t2") && !offer.map.contains_key("a__t1"));
        assert!(!offer.map.keys().any(|k| k.starts_with("b__")));
        assert_eq!(offer.map["a__t2"], Target { server_id: "a".into(), server_name: "A".into(), tool: "t2".into(), read_only: true });
        assert_eq!(offer.defs[0]["parameters"]["type"], "object");
    }

    #[test]
    fn results_become_text() {
        let (text, images) = result_text(&json!({"content": [{"type": "text", "text": "hi"}, {"type": "image", "data": "aGVsbG8=", "mimeType": "image/png"}, {"type": "resource_link", "name": "doc", "uri": "file:///x"}]}));
        assert!(text.starts_with("hi\n[image (image/png"));
        assert!(text.contains("[link: doc file:///x]"));
        assert_eq!(images, vec![("image/png".to_string(), "aGVsbG8=".to_string())]);
        assert_eq!(result_text(&json!({"content": [{"type": "text", "text": "bad"}], "isError": true})).0, "error: bad");
        assert_eq!(result_text(&json!({"content": [], "structuredContent": {"a": 1}})).0, "{\"a\":1}");
        assert_eq!(result_text(&json!({})).0, "(the tool returned nothing)");
        // A 20x20 PNG is under xAI's 512-pixel minimum: described, not attached.
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&20u32.to_be_bytes());
        png.extend_from_slice(&20u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        use base64::Engine;
        let small = base64::engine::general_purpose::STANDARD.encode(&png);
        let (text, images) = result_text(&json!({"content": [{"type": "image", "data": small, "mimeType": "image/png"}]}));
        assert_eq!(text, "[image (image/png, 20x20 px): too small to show]");
        assert!(images.is_empty());
        let mut big = png.clone();
        big[16..20].copy_from_slice(&640u32.to_be_bytes());
        big[20..24].copy_from_slice(&480u32.to_be_bytes());
        assert_eq!(image_size(&big), Some((640, 480)));
    }

    #[test]
    fn local_connectors_are_added_once_next_to_an_existing_browser_connector() {
        let dir = temp("local");
        // An install that already has the browser connector seeded.
        save_servers(&dir, &[playwright_preset(&dir)]).unwrap();
        std::fs::write(dir.join(PRESETS_FILE), "[\"playwright\"]").unwrap();
        let added = seed_presets(&dir);
        assert_eq!(added.len(), LOCAL_SERVERS.len());
        let saved = load_servers(&dir);
        assert_eq!(saved.len(), 1 + LOCAL_SERVERS.len());
        assert_eq!(saved[0].id, PLAYWRIGHT_ID);
        assert!(dir.join(LOCAL_SCRIPT_DIR).join(LOCAL_SCRIPT_FILE).is_file());
        for s in &saved[1..] {
            assert_eq!(s.command, "node", "{}", s.id);
            assert!(!s.args.iter().any(|a| a == "-y" || a.starts_with("http")), "{}: never fetches a package", s.id);
            assert_eq!(s.approval, Approval::Ask, "{}", s.id);
            assert_eq!(s.enabled, node_available(), "{}", s.id);
        }
        let md = saved.iter().find(|s| s.id == "markitdown").unwrap();
        assert_eq!(md.always_tools, vec!["convert_to_markdown".to_string()]);
        assert!(md.args.last().unwrap().contains("markitdown"));
        // Second launch adds nothing; a removed one stays removed.
        assert!(seed_presets(&dir).is_empty());
        let kept: Vec<Server> = load_servers(&dir).into_iter().filter(|s| s.id != "shell").collect();
        save_servers(&dir, &kept).unwrap();
        seed_presets(&dir);
        assert!(!load_servers(&dir).iter().any(|s| s.id == "shell"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
