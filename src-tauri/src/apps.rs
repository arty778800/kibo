#![cfg_attr(not(windows), allow(dead_code))]
//! Find a Start Menu shortcut by a spoken name and open it.
//! The model never gets to choose an executable path.

use std::path::PathBuf;
#[cfg(any(windows, target_os = "macos"))]
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub name: String,
    pub path: PathBuf,
}

/// Higher is a better match. Zero means "don't open this".
pub fn score(query: &str, name: &str) -> i32 {
    let query = normalize(query);
    let name = normalize(name);
    if query.is_empty() || name.is_empty() {
        return 0;
    }
    if name == query {
        return 100;
    }
    if name.starts_with(&query) || query.starts_with(&name) {
        return 80;
    }
    if name.contains(&query) || query.contains(&name) {
        return 70;
    }
    let words: Vec<&str> = query.split_whitespace().filter(|w| w.len() > 1).collect();
    if words.is_empty() {
        return 0;
    }
    let hits = words.iter().filter(|word| name.contains(*word)).count();
    if hits == words.len() {
        60
    } else if hits > 0 {
        20 + hits as i32 * 10
    } else {
        0
    }
}

pub fn best_match<'a>(query: &str, shortcuts: &'a [Shortcut]) -> Option<&'a Shortcut> {
    shortcuts
        .iter()
        .filter_map(|shortcut| {
            let score = score(query, &shortcut.name);
            (score >= 50).then_some((score, shortcut))
        })
        .max_by_key(|(score, shortcut)| (*score, shortcut.name.len()))
        .map(|(_, shortcut)| shortcut)
}

fn normalize(value: &str) -> String {
    value
        .trim()
        .trim_start_matches("open ")
        .trim_start_matches("launch ")
        .trim_start_matches("start ")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn is_safe_http_url(value: &str) -> bool {
    let value = value.trim();
    let Some(rest) = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
    else {
        return false;
    };
    !rest.is_empty()
        && value.len() < 2000
        && !value.contains(' ')
        && !value.contains('\n')
        && !value.contains('\0')
}

#[cfg(windows)]
pub fn open_url(url: &str) -> Result<String, String> {
    if !is_safe_http_url(url) {
        return Err("That is not an http or https address.".into());
    }
    shell_open(url)?;
    Ok(format!("Opening {url}."))
}

/// macOS: hand the address to the default browser through the open command.
#[cfg(target_os = "macos")]
pub fn open_url(url: &str) -> Result<String, String> {
    if !is_safe_http_url(url) {
        return Err("That is not an http or https address.".into());
    }
    std::process::Command::new("open")
        .arg(url.trim())
        .spawn()
        .map_err(|err| format!("macOS couldn't open that: {err}"))?;
    Ok(format!("Opening {}.", url.trim()))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn open_url(url: &str) -> Result<String, String> {
    if !is_safe_http_url(url) {
        return Err("That is not an http or https address.".into());
    }
    Err("Opening links from Grok is set up for Windows.".into())
}

#[cfg(windows)]
pub fn open_app(name: &str) -> Result<String, String> {
    let shortcuts = start_menu_shortcuts();
    let Some(shortcut) = best_match(name, &shortcuts) else {
        return Err(format!("Couldn't find an app named \"{name}\" in the Start Menu."));
    };
    shell_open(&shortcut.path.display().to_string())?;
    Ok(format!("Opening {}.", shortcut.name))
}

/// macOS: match the spoken name against installed .app bundles (as the Start Menu is matched on
/// Windows), then "open -a" the bundle that was found. The model still never picks a path.
#[cfg(target_os = "macos")]
pub fn open_app(name: &str) -> Result<String, String> {
    let bundles = mac_app_bundles();
    let Some(app) = best_match(name, &bundles) else {
        return Err(format!("Couldn't find an app named \"{name}\" in Applications."));
    };
    std::process::Command::new("open")
        .arg("-a")
        .arg(&app.path)
        .spawn()
        .map_err(|err| format!("macOS couldn't open {}: {err}", app.name))?;
    Ok(format!("Opening {}.", app.name))
}

#[cfg(target_os = "macos")]
fn mac_app_bundles() -> Vec<Shortcut> {
    let mut roots = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }
    let mut found = Vec::new();
    for root in roots {
        collect_apps(&root, 0, &mut found);
    }
    found
}

/// .app bundles under dir, also one folder deep (Utilities, vendor folders like "Adobe X").
#[cfg(target_os = "macos")]
fn collect_apps(dir: &Path, depth: u8, out: &mut Vec<Shortcut>) {
    if depth > 1 || out.len() > 2000 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("app") {
            if let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) {
                out.push(Shortcut { name: name.to_string(), path });
            }
        } else if path.is_dir() {
            collect_apps(&path, depth + 1, out);
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn open_app(name: &str) -> Result<String, String> {
    let _ = name;
    Err("Opening apps is set up for Windows.".into())
}

#[cfg(windows)]
fn start_menu_shortcuts() -> Vec<Shortcut> {
    let mut roots = Vec::new();
    if let Ok(program_data) = std::env::var("ProgramData") {
        roots.push(PathBuf::from(program_data).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(app_data) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(app_data).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    let mut found = Vec::new();
    for root in roots {
        collect_lnks(&root, 0, &mut found);
    }
    found
}

#[cfg(windows)]
fn collect_lnks(dir: &Path, depth: u8, out: &mut Vec<Shortcut>) {
    if depth > 6 || out.len() > 2000 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_lnks(&path, depth + 1, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("lnk") {
            if let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) {
                out.push(Shortcut {
                    name: name.to_string(),
                    path,
                });
            }
        }
    }
}

#[cfg(windows)]
fn shell_open(target: &str) -> Result<(), String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let file = HSTRING::from(target);
    let result = unsafe {
        ShellExecuteW(
            None::<HWND>,
            w!("open"),
            &file,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (result.0 as isize) > 32 {
        Ok(())
    } else {
        Err("Windows couldn't open that.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_quickbooks_from_a_spoken_name() {
        let shortcuts = vec![
            Shortcut {
                name: "Outlook".into(),
                path: "outlook.lnk".into(),
            },
            Shortcut {
                name: "QuickBooks".into(),
                path: "qb.lnk".into(),
            },
            Shortcut {
                name: "Excel".into(),
                path: "excel.lnk".into(),
            },
        ];
        let found = best_match("open QuickBooks", &shortcuts).unwrap();
        assert_eq!(found.name, "QuickBooks");
    }

    #[test]
    fn rejects_a_vague_or_unsafe_name() {
        let shortcuts = vec![Shortcut {
            name: "Notepad".into(),
            path: "notepad.lnk".into(),
        }];
        assert!(best_match("zzz", &shortcuts).is_none());
        assert!(!is_safe_http_url("file:///C:/Windows/notepad.exe"));
        assert!(!is_safe_http_url("javascript:alert(1)"));
        assert!(!is_safe_http_url("data:text/html,hi"));
        assert!(!is_safe_http_url("ms-msdt:/id"));
        assert!(!is_safe_http_url("https://"));
        assert!(is_safe_http_url("http://store.steampowered.com/app/620/"));
        assert!(!is_safe_http_url("notepad"));
        assert!(is_safe_http_url("https://console.x.ai"));
    }
}
