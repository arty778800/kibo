//! Chat transcript on disk. Pictures are not stored: a dropped image can be
//! many megabytes, and the next launch only needs the words.
//!
//! Windows: `%APPDATA%\com.sidekix.app\history.json`

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StoredTurn {
    pub role: String,
    pub content: String,
}

pub fn path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|err| format!("Could not find the settings folder: {err}"))?;
    Ok(dir.join("history.json"))
}

pub fn load_from(path: &Path) -> Result<Vec<StoredTurn>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path).map_err(|err| format!("Could not read history: {err}"))?;
    let mut turns: Vec<StoredTurn> = serde_json::from_str(&text).unwrap_or_default();
    turns.retain(|turn| turn.role == "user" || turn.role == "assistant");
    if turns.len() > 200 {
        let extra = turns.len() - 200;
        turns.drain(0..extra);
    }
    Ok(turns)
}

pub fn save_to(path: &Path, turns: &[StoredTurn]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Could not create the settings folder: {err}"))?;
    }
    let kept: Vec<&StoredTurn> = turns
        .iter()
        .rev()
        .filter(|turn| turn.role == "user" || turn.role == "assistant")
        .take(200)
        .collect();
    let mut ordered: Vec<&StoredTurn> = kept.into_iter().collect();
    ordered.reverse();
    let json = serde_json::to_vec_pretty(&ordered)
        .map_err(|err| format!("Could not write history: {err}"))?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|err| format!("Could not write history: {err}"))?;
    file.write_all(&json)
        .map_err(|err| format!("Could not write history: {err}"))?;
    Ok(())
}

/// A card in a tab's document tray (v0.8.21). Pictures are never stored: only the name, size,
/// a few lines to preview and, for an output, where the saved file is.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct TrayItem {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub size: u64,
    pub path: Option<String>,
    pub text: Option<String>,
    pub at: u64,
}

const MAX_TRAY_ITEMS: usize = 30;

fn clean_tray(items: Vec<TrayItem>) -> Vec<TrayItem> {
    items
        .into_iter()
        .filter(|item| {
            !item.id.is_empty()
                && item.id.len() <= 32
                && item.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                && matches!(item.kind.as_str(), "image" | "text" | "snip" | "window" | "code" | "markdown" | "file")
        })
        .take(MAX_TRAY_ITEMS)
        .map(|mut item| {
            item.name = item.name.chars().take(120).collect();
            item.path = item.path.filter(|p| p.len() <= 400);
            item.text = item
                .text
                .filter(|t| !t.contains("data:image/"))
                .map(|t| t.chars().take(2000).collect());
            item
        })
        .collect()
}

/// One chat tab: its own turns, kept apart from every other tab (v0.8.8), and its document tray
/// (v0.8.21): `context` is what the chat was given, `outputs` the documents Grok produced.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StoredTab {
    pub id: String,
    pub messages: Vec<StoredTurn>,
    #[serde(default)]
    pub context: Vec<TrayItem>,
    #[serde(default)]
    pub outputs: Vec<TrayItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StoredTabs {
    pub tabs: Vec<StoredTab>,
    pub active: String,
}

const MAX_TABS: usize = 12;

fn clean_turns(turns: Vec<StoredTurn>) -> Vec<StoredTurn> {
    let mut turns: Vec<StoredTurn> = turns
        .into_iter()
        .filter(|turn| turn.role == "user" || turn.role == "assistant")
        .map(|mut turn| {
            // A picture never lands in the file.
            if turn.content.contains("data:image/") {
                turn.content = "(image)".into();
            }
            turn.content = turn.content.chars().take(8000).collect();
            turn
        })
        .collect();
    if turns.len() > 200 {
        let extra = turns.len() - 200;
        turns.drain(0..extra);
    }
    turns
}

fn clean_tabs(mut tabs: StoredTabs) -> StoredTabs {
    let mut seen = std::collections::HashSet::new();
    let mut kept = Vec::new();
    for tab in tabs.tabs.drain(..) {
        let id_ok = !tab.id.is_empty() && tab.id.len() <= 32 && tab.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !id_ok || !seen.insert(tab.id.clone()) || kept.len() >= MAX_TABS {
            continue;
        }
        kept.push(StoredTab {
            id: tab.id,
            messages: clean_turns(tab.messages),
            context: clean_tray(tab.context),
            outputs: clean_tray(tab.outputs),
        });
    }
    if kept.is_empty() {
        kept.push(StoredTab { id: "t1".into(), messages: Vec::new(), context: Vec::new(), outputs: Vec::new() });
    }
    let active = if kept.iter().any(|tab| tab.id == tabs.active) { tabs.active } else { kept[0].id.clone() };
    StoredTabs { tabs: kept, active }
}

/// The tabs file, or an old flat list of turns turned into one tab (the old file is kept once).
pub fn load_tabs_from(path: &Path) -> Result<StoredTabs, String> {
    let empty = || clean_tabs(StoredTabs { tabs: Vec::new(), active: String::new() });
    if !path.exists() {
        return Ok(empty());
    }
    let text = fs::read_to_string(path).map_err(|err| format!("Could not read history: {err}"))?;
    if let Ok(tabs) = serde_json::from_str::<StoredTabs>(&text) {
        return Ok(clean_tabs(tabs));
    }
    if let Ok(turns) = serde_json::from_str::<Vec<StoredTurn>>(&text) {
        let backup = path.with_file_name("history.json.bak-v087");
        if !backup.exists() {
            let _ = fs::copy(path, &backup);
        }
        return Ok(clean_tabs(StoredTabs { tabs: vec![StoredTab { id: "t1".into(), messages: turns, context: Vec::new(), outputs: Vec::new() }], active: "t1".into() }));
    }
    Ok(empty())
}

pub fn save_tabs_to(path: &Path, tabs: StoredTabs) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("Could not create the settings folder: {err}"))?;
    }
    let json = serde_json::to_vec_pretty(&clean_tabs(tabs)).map_err(|err| format!("Could not write history: {err}"))?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|err| format!("Could not write history: {err}"))?;
    file.write_all(&json).map_err(|err| format!("Could not write history: {err}"))?;
    Ok(())
}

#[tauri::command]
pub fn load_tabs(app: AppHandle) -> Result<StoredTabs, String> {
    load_tabs_from(&path(&app)?)
}

#[tauri::command]
pub fn save_tabs(app: AppHandle, tabs: StoredTabs) -> Result<(), String> {
    save_tabs_to(&path(&app)?, tabs)
}

#[tauri::command]
pub fn load_history(app: AppHandle) -> Result<Vec<StoredTurn>, String> {
    load_from(&path(&app)?)
}

#[tauri::command]
pub fn save_history(app: AppHandle, messages: Vec<StoredTurn>) -> Result<(), String> {
    // Drop anything that looks like a data URL so a picture never lands in the file.
    let cleaned: Vec<StoredTurn> = messages
        .into_iter()
        .map(|mut turn| {
            if turn.content.contains("data:image/") {
                turn.content = "(image)".into();
            }
            turn.content = turn.content.chars().take(8000).collect();
            turn
        })
        .collect();
    save_to(&path(&app)?, &cleaned)
}

#[tauri::command]
pub fn clear_history(app: AppHandle) -> Result<(), String> {
    // Clearing the conversation ends any temporary connector allows.
    crate::task_perms::clear_all(&app);
    let path = path(&app)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|err| format!("Could not clear history: {err}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_is_saved_per_tab_and_cleaned() {
        let item = |id: &str, kind: &str| TrayItem {
            id: id.into(),
            kind: kind.into(),
            name: "a.md".into(),
            size: 12,
            path: Some("C:\\x\\a.md".into()),
            text: Some("hello".into()),
            at: 1,
        };
        let mut tab = StoredTab { id: "t1".into(), messages: Vec::new(), context: vec![item("c1", "image"), item("bad id", "text"), item("c3", "exe")], outputs: Vec::new() };
        tab.outputs = (0..40).map(|n| item(&format!("o{n}"), "markdown")).collect();
        tab.context[0].text = Some("data:image/png;base64,AAAA".into());
        let tabs = clean_tabs(StoredTabs { tabs: vec![tab, StoredTab { id: "t2".into(), messages: Vec::new(), context: Vec::new(), outputs: Vec::new() }], active: "t1".into() });
        assert_eq!(tabs.tabs[0].context.len(), 1, "a bad id and an unknown kind are dropped");
        assert_eq!(tabs.tabs[0].context[0].text, None, "a picture never lands in the file");
        assert_eq!(tabs.tabs[0].outputs.len(), 30);
        assert!(tabs.tabs[1].outputs.is_empty());
        // An older file without a tray still loads.
        let old: StoredTabs = serde_json::from_str(r#"{"tabs":[{"id":"t1","messages":[]}],"active":"t1"}"#).unwrap();
        assert!(old.tabs[0].context.is_empty() && old.tabs[0].outputs.is_empty());
    }

    #[test]
    fn keeps_only_the_newest_two_hundred() {
        let dir = std::env::temp_dir().join(format!("orb-history-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.json");
        let turns: Vec<StoredTurn> = (0..250)
            .map(|index| StoredTurn {
                role: if index % 2 == 0 { "user" } else { "assistant" }.into(),
                content: format!("n{index}"),
            })
            .collect();
        save_to(&path, &turns).unwrap();
        let loaded = load_from(&path).unwrap();
        assert_eq!(loaded.len(), 200);
        assert_eq!(loaded[0].content, "n50");
        assert_eq!(loaded.last().unwrap().content, "n249");
        let _ = fs::remove_dir_all(&dir);
    }
}
