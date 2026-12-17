//! Task-scoped temporary connector permissions.
//!
//! The user can say (typed or by voice) "allow navigate and click for this task" or
//! "temporarily allow browser_navigate for 5 minutes". Sidekix then lets those enabled connector
//! tools run without the Allow / Deny card for the current request ("this task") or until the
//! timeout ("this conversation"), and puts them back to whatever \`mcp_servers.json\` says after.
//!
//! - Overrides live in memory only. \`mcp_servers.json\` is never written, so reverting always
//!   restores the exact saved mode.
//! - An override can only promote an enabled tool to always-allow. A tool in \`disabledTools\`, a
//!   server that is off, or an unknown tool is refused.
//! - This only touches connector (\`server__tool\`) approval in \`connectors::permit\`. Windows
//!   dialog handling (\`dialogs.rs\`, the NeedsUser classifications) and the browser site
//!   permission toggle (\`autoAllowSitePermissions\` in \`perms.rs\`) are separate and untouched.

use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::mcp::{self, Approval, Server, Verdict};

/// Default time an override lives: 10 minutes.
pub const DEFAULT_TTL_MS: u64 = 10 * 60 * 1000;
/// Longest a spoken "for N minutes" can ask for: 60 minutes.
pub const MAX_TTL_MS: u64 = 60 * 60 * 1000;
/// Shortest: 1 minute.
pub const MIN_TTL_MS: u64 = 60 * 1000;

pub const EVENT: &str = "task-perms-changed";

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// The effective mode a tool had from \`mcp_servers.json\` before the override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Ask,
    ReadOnly,
    Always,
}

/// Overrides only ever promote to always-allow; there is no other variant on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OverrideMode {
    AlwaysAllow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Ends when the request that granted it finishes or is stopped.
    Task,
    /// Lasts until the timeout (or a revoke / history clear).
    Conversation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskPermissionOverride {
    pub server_id: String,
    pub server_name: String,
    pub tool_name: String,
    pub original_mode: Mode,
    pub override_mode: OverrideMode,
    pub task_id: String,
    pub scope: Scope,
    pub granted_at_ms: u64,
    pub expires_at_ms: u64,
}

/// Why a requested tool was not promoted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Disabled(String, String),
    ServerOff(String),
    Unknown(String),
    AlreadyFree(String, String),
}

#[derive(Default)]
pub struct TaskPermissionStore {
    items: Vec<TaskPermissionOverride>,
}

impl TaskPermissionStore {
    /// Drop expired overrides. Returns true when something was removed.
    pub fn prune(&mut self, now: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|o| o.expires_at_ms > now);
        self.items.len() != before
    }

    /// Promote one enabled tool. \`server\` is the saved config (read-only here).
    pub fn grant(
        &mut self,
        server: &Server,
        tool: &str,
        read_only: bool,
        known: bool,
        task_id: &str,
        scope: Scope,
        ttl_ms: u64,
        now: u64,
    ) -> Result<TaskPermissionOverride, Refusal> {
        self.prune(now);
        if !server.enabled {
            return Err(Refusal::ServerOff(server.id.clone()));
        }
        if server.disabled_tools.iter().any(|t| t == tool) {
            return Err(Refusal::Disabled(server.id.clone(), tool.to_string()));
        }
        if !known && !server.always_tools.iter().any(|t| t == tool) {
            return Err(Refusal::Unknown(tool.to_string()));
        }
        let original_mode = match mcp::decide(server, tool, read_only) {
            Verdict::Off => return Err(Refusal::Disabled(server.id.clone(), tool.to_string())),
            Verdict::Free => return Err(Refusal::AlreadyFree(server.id.clone(), tool.to_string())),
            Verdict::Ask => match server.approval {
                Approval::ReadOnly => Mode::ReadOnly,
                Approval::Always => Mode::Always,
                Approval::Ask => Mode::Ask,
            },
        };
        let ttl = if ttl_ms == 0 { DEFAULT_TTL_MS } else { ttl_ms.clamp(MIN_TTL_MS, MAX_TTL_MS) };
        let item = TaskPermissionOverride {
            server_id: server.id.clone(),
            server_name: server.name.clone(),
            tool_name: tool.to_string(),
            original_mode,
            override_mode: OverrideMode::AlwaysAllow,
            task_id: task_id.to_string(),
            scope,
            granted_at_ms: now,
            expires_at_ms: now + ttl,
        };
        self.items.retain(|o| !(o.server_id == item.server_id && o.tool_name == item.tool_name));
        self.items.push(item.clone());
        Ok(item)
    }

    /// Is there a live override for this tool? Callers must still check the saved config says Ask
    /// and the tool is enabled (see \`promote\`).
    pub fn is_active(&mut self, server_id: &str, tool: &str, now: u64) -> bool {
        self.prune(now);
        self.items.iter().any(|o| o.server_id == server_id && o.tool_name == tool)
    }

    pub fn list(&mut self, now: u64) -> Vec<TaskPermissionOverride> {
        self.prune(now);
        self.items.clone()
    }

    /// Revert one override. Returns true when it existed.
    pub fn revoke(&mut self, server_id: &str, tool: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|o| !(o.server_id == server_id && o.tool_name == tool));
        self.items.len() != before
    }

    pub fn clear(&mut self) -> bool {
        let had = !self.items.is_empty();
        self.items.clear();
        had
    }

    /// The request \`task_id\` finished, failed or was stopped: revert its task-scoped overrides.
    pub fn end_task(&mut self, task_id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|o| !(o.scope == Scope::Task && o.task_id == task_id));
        self.items.len() != before
    }
}

static STORE: LazyLock<Mutex<TaskPermissionStore>> = LazyLock::new(Default::default);

fn store() -> std::sync::MutexGuard<'static, TaskPermissionStore> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Layer an override on top of the saved verdict. Only \`Ask\` can be promoted: \`Off\` (server off
/// or tool in disabledTools) and \`Free\` pass through unchanged.
pub fn promote(verdict: Verdict, server_id: &str, tool: &str) -> Verdict {
    if verdict != Verdict::Ask {
        return verdict;
    }
    if store().is_active(server_id, tool, now_ms()) {
        Verdict::Free
    } else {
        verdict
    }
}

fn emit(app: &AppHandle) {
    let list = store().list(now_ms());
    let _ = app.emit(EVENT, list);
}

/// Tools the user could name: (server id, tool name, enabled) for every enabled server.
pub fn available_tools(dir: &Path) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    for s in mcp::load_servers(dir).into_iter().filter(|s| s.enabled) {
        let mut names: Vec<String> = mcp::tools_of(&s.id).into_iter().map(|t| t.name).collect();
        for n in s.disabled_tools.iter().chain(s.always_tools.iter()) {
            if !names.contains(n) {
                names.push(n.clone());
            }
        }
        for n in names {
            let enabled = !s.disabled_tools.contains(&n);
            out.push((s.id.clone(), n, enabled));
        }
    }
    out
}

// ---------------------------------------------------------------- parser

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TempAllowRequest {
    /// (server id, tool name) of enabled tools to promote.
    pub tools: Vec<(String, String)>,
    /// Named tools that are switched off; refused.
    pub disabled: Vec<(String, String)>,
    /// Words that looked like tool names but matched nothing (or matched more than one tool).
    pub unmatched: Vec<String>,
    pub ttl_ms: u64,
    pub scope: Option<Scope>,
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .map(|w| w.to_string())
        .collect()
}

fn minutes_word(w: &str) -> Option<u64> {
    match w {
        "a" | "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "ten" => Some(10),
        "fifteen" => Some(15),
        "twenty" => Some(20),
        "thirty" => Some(30),
        _ => w.parse::<u64>().ok(),
    }
}

/// Recognize "allow X for this task", "temporarily allow X", "allow X for 5 minutes", ...
/// Returns None when the message is not a temporary-allow request.
pub fn parse_temp_allow_request(text: &str, available_tools: &[(String, String, bool)]) -> Option<TempAllowRequest> {
    let w = words(text);
    let allow_at = w.iter().position(|x| x == "allow")?;
    // Negations are never grants.
    if w[..allow_at].iter().any(|x| x == "don" || x == "dont" || x == "not" || x == "never" || x == "disallow") {
        return None;
    }
    let temporary = w[..allow_at].iter().rev().take(2).any(|x| x == "temporarily" || x == "temporary");
    let tail = &w[allow_at + 1..];

    let mut scope = None;
    let mut ttl = DEFAULT_TTL_MS;
    let mut end = tail.len();
    for i in 0..tail.len() {
        if tail[i] == "for" {
            let rest = &tail[i + 1..];
            if rest.len() >= 2 && (rest[0] == "this" || rest[0] == "the") && (rest[1] == "task" || rest[1] == "conversation" || rest[1] == "chat" || rest[1] == "session") {
                scope = Some(if rest[1] == "task" { Scope::Task } else { Scope::Conversation });
                end = i;
                break;
            }
            if let Some(n) = rest.first().and_then(|x| minutes_word(x)) {
                if let Some(unit) = rest.get(1) {
                    let ms = match unit.as_str() {
                        "minute" | "minutes" | "min" | "mins" => Some(n * 60_000),
                        "hour" | "hours" => Some(n * 3_600_000),
                        _ => None,
                    };
                    if let Some(ms) = ms {
                        ttl = ms;
                        scope = Some(Scope::Conversation);
                        end = i;
                        break;
                    }
                }
            }
        }
    }
    if !temporary && scope.is_none() {
        return None;
    }
    if scope.is_none() {
        scope = Some(Scope::Conversation);
    }

    let mut req = TempAllowRequest { ttl_ms: ttl.clamp(MIN_TTL_MS, MAX_TTL_MS), scope, ..Default::default() };
    let skip = ["and", "the", "tool", "tools", "please", "also", "then", "plus", "browser", "connector"];
    let names = &tail[..end];
    let mut i = 0;
    while i < names.len() {
        let word = &names[i];
        if skip.contains(&word.as_str()) {
            i += 1;
            continue;
        }
        // "browser navigate" / "browser_navigate", and two-word tails like "navigate back".
        let mut candidates = vec![word.clone()];
        if word == "browser" {
            i += 1;
            continue;
        }
        if i + 1 < names.len() {
            candidates.insert(0, format!("{}_{}", word, names[i + 1]));
        }
        let mut matched = false;
        for (k, cand) in candidates.iter().enumerate() {
            let hits: Vec<&(String, String, bool)> = available_tools
                .iter()
                .filter(|(_, name, _)| {
                    let n = name.to_lowercase();
                    n == *cand || n == format!("browser_{cand}") || n.strip_prefix("browser_").is_some_and(|s| s == cand)
                })
                .collect();
            if hits.is_empty() {
                continue;
            }
            let enabled: Vec<&&(String, String, bool)> = hits.iter().filter(|h| h.2).collect();
            if hits.len() > 1 && enabled.len() != 1 {
                req.unmatched.push(cand.clone());
            } else if enabled.len() == 1 || (enabled.is_empty() && hits.len() == 1) {
                let h = if enabled.len() == 1 { *enabled[0] } else { hits[0] };
                let entry = (h.0.clone(), h.1.clone());
                let list = if h.2 { &mut req.tools } else { &mut req.disabled };
                if !list.contains(&entry) {
                    list.push(entry);
                }
            }
            matched = true;
            // consumed a two-word name?
            if k == 0 && candidates.len() == 2 {
                i += 1;
            }
            break;
        }
        if !matched && !(word == "it" || word == "them") {
            req.unmatched.push(word.clone());
        }
        i += 1;
    }
    Some(req)
}

/// Apply a parsed request for \`task_id\`. Returns the granted overrides.
pub fn apply_request(dir: &Path, req: &TempAllowRequest, task_id: &str) -> (Vec<TaskPermissionOverride>, Vec<Refusal>) {
    let servers = mcp::load_servers(dir);
    let now = now_ms();
    let mut granted = Vec::new();
    let mut refused: Vec<Refusal> = req.disabled.iter().map(|(s, t)| Refusal::Disabled(s.clone(), t.clone())).collect();
    let scope = req.scope.unwrap_or(Scope::Task);
    let mut st = store();
    for (sid, tool) in &req.tools {
        let Some(server) = servers.iter().find(|s| &s.id == sid) else {
            refused.push(Refusal::Unknown(tool.clone()));
            continue;
        };
        let info = mcp::tools_of(sid);
        // A server that isn't connected lists no tools; the parser only names tools it was given.
        let known = info.is_empty() || info.iter().any(|t| &t.name == tool);
        let read_only = info.iter().find(|t| &t.name == tool).map(|t| t.read_only).unwrap_or(false);
        match st.grant(server, tool, read_only, known, task_id, scope, req.ttl_ms, now) {
            Ok(o) => granted.push(o),
            Err(Refusal::AlreadyFree(..)) => {}
            Err(e) => refused.push(e),
        }
    }
    (granted, refused)
}

/// Called from \`chat::ask_grok\` with the newest user message.
pub fn on_user_message(app: &AppHandle, text: &str, task_id: &str) {
    let Ok(dir) = app.path().app_config_dir() else { return };
    let tools = available_tools(&dir);
    let Some(req) = parse_temp_allow_request(text, &tools) else { return };
    let (granted, refused) = apply_request(&dir, &req, task_id);
    if !granted.is_empty() || !refused.is_empty() {
        emit(app);
    }
}

/// Called when a request finishes, fails or is stopped.
pub fn on_task_end(app: &AppHandle, task_id: &str) {
    let changed = {
        let mut st = store();
        let a = st.end_task(task_id);
        let b = st.prune(now_ms());
        a || b
    };
    if changed {
        emit(app);
    }
}

pub fn clear_all(app: &AppHandle) {
    if store().clear() {
        emit(app);
    }
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub fn get_task_permission_overrides(app: AppHandle) -> Vec<TaskPermissionOverride> {
    let (list, pruned) = {
        let mut st = store();
        let before = st.items.len();
        let list = st.list(now_ms());
        (list, st.items.len() != before)
    };
    if pruned {
        let _ = app.emit(EVENT, &list);
    }
    list
}

#[tauri::command]
pub fn revoke_task_permission_override(app: AppHandle, server_id: String, tool_name: String) -> Vec<TaskPermissionOverride> {
    store().revoke(&server_id, &tool_name);
    let list = store().list(now_ms());
    let _ = app.emit(EVENT, &list);
    list
}

#[tauri::command]
pub fn clear_task_permission_overrides(app: AppHandle) -> Vec<TaskPermissionOverride> {
    store().clear();
    let _ = app.emit(EVENT, Vec::<TaskPermissionOverride>::new());
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn browser() -> Server {
        Server {
            id: "playwright".into(),
            name: "Playwright browser".into(),
            enabled: true,
            approval: Approval::Ask,
            disabled_tools: vec!["browser_run_code_unsafe".into(), "browser_close".into()],
            always_tools: vec!["browser_snapshot".into()],
            ..Server::default()
        }
    }

    fn tools() -> Vec<(String, String, bool)> {
        ["browser_navigate", "browser_click", "browser_navigate_back", "browser_type", "browser_snapshot"]
            .iter()
            .map(|t| ("playwright".to_string(), t.to_string(), true))
            .chain(["browser_run_code_unsafe", "browser_close"].iter().map(|t| ("playwright".to_string(), t.to_string(), false)))
            .collect()
    }

    #[test]
    fn grant_then_active_lookup_hits() {
        let mut st = TaskPermissionStore::default();
        let o = st.grant(&browser(), "browser_click", false, true, "7", Scope::Task, 0, 1_000).unwrap();
        assert_eq!(o.original_mode, Mode::Ask);
        assert_eq!(o.override_mode, OverrideMode::AlwaysAllow);
        assert_eq!(o.expires_at_ms, 1_000 + DEFAULT_TTL_MS);
        assert!(st.is_active("playwright", "browser_click", 2_000));
        assert!(!st.is_active("playwright", "browser_navigate", 2_000));
        assert_eq!(promote_in(&mut st, Verdict::Ask, "playwright", "browser_click", 2_000), Verdict::Free);
    }

    fn promote_in(st: &mut TaskPermissionStore, v: Verdict, s: &str, t: &str, now: u64) -> Verdict {
        if v == Verdict::Ask && st.is_active(s, t, now) { Verdict::Free } else { v }
    }

    #[test]
    fn timeout_expiry_auto_reverts_to_original_mode() {
        let mut st = TaskPermissionStore::default();
        st.grant(&browser(), "browser_click", false, true, "1", Scope::Conversation, 0, 0).unwrap();
        assert!(st.is_active("playwright", "browser_click", DEFAULT_TTL_MS - 1));
        assert!(!st.is_active("playwright", "browser_click", DEFAULT_TTL_MS));
        assert!(st.list(DEFAULT_TTL_MS).is_empty());
        assert_eq!(mcp::decide(&browser(), "browser_click", false), Verdict::Ask);
    }

    #[test]
    fn custom_minutes_ttl_is_used_and_clamped() {
        let mut st = TaskPermissionStore::default();
        let o = st.grant(&browser(), "browser_click", false, true, "1", Scope::Conversation, 5 * 60_000, 0).unwrap();
        assert_eq!(o.expires_at_ms, 5 * 60_000);
        let o = st.grant(&browser(), "browser_navigate", false, true, "1", Scope::Conversation, 24 * 3_600_000, 0).unwrap();
        assert_eq!(o.expires_at_ms, MAX_TTL_MS);
    }

    #[test]
    fn task_end_reverts_only_that_tasks_task_scoped_overrides() {
        let mut st = TaskPermissionStore::default();
        st.grant(&browser(), "browser_click", false, true, "1", Scope::Task, 0, 0).unwrap();
        st.grant(&browser(), "browser_navigate", false, true, "2", Scope::Task, 0, 0).unwrap();
        st.grant(&browser(), "browser_type", false, true, "1", Scope::Conversation, 0, 0).unwrap();
        assert!(st.end_task("1"));
        assert!(!st.is_active("playwright", "browser_click", 1));
        assert!(st.is_active("playwright", "browser_navigate", 1), "another task's override stays");
        assert!(st.is_active("playwright", "browser_type", 1), "conversation scope lasts until timeout");
        assert!(st.clear());
        assert!(st.list(1).is_empty());
    }

    #[test]
    fn disabled_tools_cannot_be_promoted() {
        let mut st = TaskPermissionStore::default();
        let b = browser();
        assert_eq!(st.grant(&b, "browser_run_code_unsafe", false, true, "1", Scope::Task, 0, 0), Err(Refusal::Disabled("playwright".into(), "browser_run_code_unsafe".into())));
        assert_eq!(st.grant(&b, "browser_close", false, true, "1", Scope::Task, 0, 0), Err(Refusal::Disabled("playwright".into(), "browser_close".into())));
        let files = Server { id: "files".into(), enabled: true, disabled_tools: vec!["write_file".into()], ..Server::default() };
        assert!(matches!(st.grant(&files, "write_file", false, true, "1", Scope::Task, 0, 0), Err(Refusal::Disabled(..))));
        let off = Server { enabled: false, ..browser() };
        assert_eq!(st.grant(&off, "browser_click", false, true, "1", Scope::Task, 0, 0), Err(Refusal::ServerOff("playwright".into())));
        assert!(st.list(0).is_empty());
        // Even if an override existed, an Off verdict is never promoted.
        assert_eq!(promote_in(&mut st, Verdict::Off, "playwright", "browser_run_code_unsafe", 0), Verdict::Off);
    }

    #[test]
    fn unknown_and_already_free_tools_are_not_added() {
        let mut st = TaskPermissionStore::default();
        assert_eq!(st.grant(&browser(), "browser_launch_rockets", false, false, "1", Scope::Task, 0, 0), Err(Refusal::Unknown("browser_launch_rockets".into())));
        assert!(matches!(st.grant(&browser(), "browser_snapshot", true, true, "1", Scope::Task, 0, 0), Err(Refusal::AlreadyFree(..))));
        let always = Server { approval: Approval::Always, ..browser() };
        assert!(matches!(st.grant(&always, "browser_click", false, true, "1", Scope::Task, 0, 0), Err(Refusal::AlreadyFree(..))));
        assert!(st.list(0).is_empty());
    }

    #[test]
    fn read_only_mode_records_original_read_only() {
        let mut st = TaskPermissionStore::default();
        let ro = Server { approval: Approval::ReadOnly, always_tools: vec![], ..browser() };
        let o = st.grant(&ro, "browser_click", false, true, "1", Scope::Task, 0, 0).unwrap();
        assert_eq!(o.original_mode, Mode::ReadOnly);
    }

    #[test]
    fn overrides_never_touch_mcp_servers_json() {
        let dir = std::env::temp_dir().join(format!("sidekix-task-perms-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        mcp::save_servers(&dir, &[browser()]).unwrap();
        let path = dir.join("mcp_servers.json");
        let before = std::fs::read(&path).unwrap();
        let req = parse_temp_allow_request("allow navigate and click for this task", &tools()).unwrap();
        let (granted, refused) = apply_request(&dir, &req, "9");
        assert_eq!(granted.len(), 2, "{refused:?}");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        clear_task_permission_overrides_for_test();
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn clear_task_permission_overrides_for_test() {
        store().clear();
    }

    #[test]
    fn parser_allow_navigate_and_click_for_this_task() {
        let r = parse_temp_allow_request("allow navigate and click for this task", &tools()).unwrap();
        assert_eq!(r.tools, vec![("playwright".into(), "browser_navigate".into()), ("playwright".into(), "browser_click".into())]);
        assert_eq!(r.scope, Some(Scope::Task));
        assert_eq!(r.ttl_ms, DEFAULT_TTL_MS);
    }

    #[test]
    fn parser_temporarily_allow_exact_name_for_minutes() {
        let r = parse_temp_allow_request("Temporarily allow browser_navigate for 5 minutes", &tools()).unwrap();
        assert_eq!(r.tools, vec![("playwright".into(), "browser_navigate".into())]);
        assert_eq!(r.ttl_ms, 5 * 60_000);
        let r = parse_temp_allow_request("temporarily allow navigate for this conversation", &tools()).unwrap();
        assert_eq!(r.scope, Some(Scope::Conversation));
        let r = parse_temp_allow_request("allow navigate back for this task", &tools()).unwrap();
        assert_eq!(r.tools, vec![("playwright".into(), "browser_navigate_back".into())]);
    }

    #[test]
    fn parser_refuses_disabled_and_ignores_unknown() {
        let r = parse_temp_allow_request("temporarily allow browser_run_code_unsafe and click", &tools()).unwrap();
        assert_eq!(r.disabled, vec![("playwright".into(), "browser_run_code_unsafe".into())]);
        assert_eq!(r.tools, vec![("playwright".into(), "browser_click".into())]);
        let r = parse_temp_allow_request("allow frobnicate for this task", &tools()).unwrap();
        assert!(r.tools.is_empty());
        assert_eq!(r.unmatched, vec!["frobnicate".to_string()]);
    }

    #[test]
    fn parser_normal_prompts_and_negations_return_none() {
        for text in [
            "click the login button",
            "navigate to example.com",
            "Allow cookies on this page",
            "don't allow click for this task",
            "what tools can you use?",
        ] {
            assert!(parse_temp_allow_request(text, &tools()).is_none(), "{text}");
        }
    }

    #[test]
    fn dialog_and_site_permission_safety_are_independent() {
        // Granting connector overrides does not change dialog classification or site permissions.
        let mut st = TaskPermissionStore::default();
        st.grant(&browser(), "browser_click", false, true, "1", Scope::Task, 0, 0).unwrap();
        assert!(!crate::perms::Permissions::default().auto_allow_site_permissions);
        let src = include_str!("task_perms.rs");
        let body = src.split("#[cfg(test)]").next().unwrap();
        assert!(!body.contains("dialogs::"));
        assert!(!body.contains("auto_allow_site"));
        assert!(!body.contains("save_servers"));
        assert!(!body.contains("update_server"));
    }
}
