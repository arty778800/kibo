// Desktop crew: extra companion windows ("buddy-1", "buddy-2", ...) spawned from
// Settings > Companion > Desktop crew. Each is a transparent, frameless, always-on-top,
// skip-taskbar window like the main companion, drawn by BuddyStage.tsx. They live only while
// Sidekix runs (nothing is saved), and quitting Sidekix closes them with the process.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::layout;

pub const PREFIX: &str = "buddy-";
/// Upper bound on extra companions, so a stuck button cannot open windows forever.
const MAX_BUDDIES: usize = 24;
/// Gap between neighbouring crew members along the taskbar, logical px.
const CREW_GAP: f64 = 8.0;

static NEXT_ID: AtomicU32 = AtomicU32::new(1);
/// (label, skin) in spawn order.
static BUDDIES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuddyInfo {
    pub id: String,
    pub skin: String,
}

pub fn is_buddy(label: &str) -> bool {
    label.starts_with(PREFIX)
}

fn list() -> Vec<BuddyInfo> {
    BUDDIES
        .lock()
        .map(|buddies| {
            buddies
                .iter()
                .map(|(id, skin)| BuddyInfo {
                    id: id.clone(),
                    skin: skin.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn changed(app: &AppHandle) {
    let _ = app.emit("crew-changed", list());
}

/// A buddy window went away (Dismiss, or closed any other way).
pub fn on_destroyed(app: &AppHandle, label: &str) {
    if !is_buddy(label) {
        return;
    }
    let removed = BUDDIES
        .lock()
        .map(|mut buddies| {
            let before = buddies.len();
            buddies.retain(|(id, _)| id != label);
            before != buddies.len()
        })
        .unwrap_or(false);
    if removed {
        changed(app);
    }
}

/// Where the crew stands: the main companion's screen work area and scale, and the
/// horizontal span the main companion occupies (so new buddies do not land on it).
struct CrewArea {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    scale: f64,
    main_left: f64,
    main_right: f64,
}

fn crew_area(app: &AppHandle) -> Result<CrewArea, String> {
    let main = app.get_webview_window("main").ok_or("No companion window.")?;
    let monitor = main
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())
        .ok_or("No monitor.")?;
    let wa = monitor.work_area();
    let scale = main.scale_factor().unwrap_or(1.0);
    let (mx, mw) = match (main.outer_position(), main.outer_size()) {
        (Ok(p), Ok(s)) => (p.x as f64, s.width as f64),
        _ => (wa.position.x as f64 + wa.size.width as f64, 0.0),
    };
    Ok(CrewArea {
        x: wa.position.x as f64,
        y: wa.position.y as f64,
        w: wa.size.width as f64,
        h: wa.size.height as f64,
        scale,
        main_left: mx,
        main_right: mx + mw,
    })
}

/// Slots along the bottom edge, alternating left and right of the main companion,
/// starting on the side with more room. Physical pixels, window top-left.
fn slot_position(area: &CrewArea, taken: &[(f64, f64)], size: (f64, f64)) -> (i32, i32) {
    let (w, h) = size;
    let step = w + CREW_GAP * area.scale;
    let _ = h;
    let y = layout::resting_y(area.y as i32, area.h as i32, area.scale) as f64;
    let fits = |x: f64| x >= area.x - 1.0 && x + w <= area.x + area.w + 1.0;
    let free = |x: f64| {
        taken
            .iter()
            .all(|(tx, ty)| (tx - x).abs() > step * 0.5 || (ty - y).abs() > h * 0.5)
    };
    let left_room = area.main_left - area.x;
    let right_room = area.x + area.w - area.main_right;
    let first_left = left_room >= right_room;
    let mut candidates = Vec::new();
    for k in 0..MAX_BUDDIES {
        let left = area.main_left - step * (k as f64 + 1.0);
        let right = area.main_right + step * k as f64;
        if first_left {
            candidates.push(left);
            candidates.push(right);
        } else {
            candidates.push(right);
            candidates.push(left);
        }
    }
    // Prefer a free slot; otherwise any slot on screen; otherwise the left edge.
    let pick = candidates
        .iter()
        .copied()
        .find(|x| fits(*x) && free(*x))
        .or_else(|| candidates.iter().copied().find(|x| fits(*x)))
        .unwrap_or(area.x);
    let x = pick.max(area.x).min(area.x + area.w - w);
    (x.round() as i32, y.round() as i32)
}

fn spawn_one(app: &AppHandle, skin: &str) -> Result<(), String> {
    let area = crew_area(app)?;
    let taken: Vec<(f64, f64)> = list()
        .iter()
        .filter_map(|b| app.get_webview_window(&b.id))
        .filter_map(|w| w.outer_position().ok())
        .map(|p| (p.x as f64, p.y as f64))
        .collect();
    if list().len() >= MAX_BUDDIES {
        return Err("The desktop crew is full.".into());
    }
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    let label = format!("{PREFIX}{id}");
    let (lw, lh) = layout::collapsed_size();
    let window = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title("Sidekix crew")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .inner_size(lw, lh)
        .build()
        .map_err(|err| format!("Could not spawn a companion: {err}"))?;
    let size = window
        .outer_size()
        .map(|s| (s.width as f64, s.height as f64))
        .unwrap_or((lw * area.scale, lh * area.scale));
    let (x, y) = slot_position(&area, &taken, size);
    let _ = window.set_position(PhysicalPosition::new(x, y));
    if let Ok(mut buddies) = BUDDIES.lock() {
        buddies.push((label.clone(), skin.to_string()));
    }
    // Stay hidden with the main companion while a fullscreen app has tucked it away.
    let main_visible = app
        .get_webview_window("main")
        .and_then(|m| m.is_visible().ok())
        .unwrap_or(true);
    if main_visible {
        let _ = window.show();
    }
    Ok(())
}

fn clean_skin(skin: &str) -> String {
    let skin = skin.trim();
    if skin.is_empty() || skin.len() > 40 || !skin.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        "art".to_string()
    } else {
        skin.to_string()
    }
}

/// Spawn one extra companion with this skin.
#[tauri::command]
pub async fn buddy_spawn(app: AppHandle, skin: String) -> Result<Vec<BuddyInfo>, String> {
    spawn_one(&app, &clean_skin(&skin))?;
    changed(&app);
    Ok(list())
}

/// Spawn each of these skins once (skins already in the crew are skipped).
#[tauri::command]
pub async fn buddy_spawn_many(app: AppHandle, skins: Vec<String>) -> Result<Vec<BuddyInfo>, String> {
    let mut error = None;
    for skin in skins {
        let skin = clean_skin(&skin);
        if list().iter().any(|b| b.skin == skin) {
            continue;
        }
        if let Err(err) = spawn_one(&app, &skin) {
            error = Some(err);
            break;
        }
    }
    changed(&app);
    match error {
        Some(err) if list().is_empty() => Err(err),
        _ => Ok(list()),
    }
}

#[tauri::command]
pub fn buddy_list() -> Vec<BuddyInfo> {
    list()
}

/// What an extra companion window shows: its own skin.
#[tauri::command]
pub fn buddy_self(window: WebviewWindow) -> Option<BuddyInfo> {
    let label = window.label().to_string();
    list().into_iter().find(|b| b.id == label)
}

#[tauri::command]
pub fn buddy_set_skin(app: AppHandle, window: WebviewWindow, id: Option<String>, skin: String) -> Result<Vec<BuddyInfo>, String> {
    // From the buddy itself (no id) or from Settings (with the id).
    let id = id.unwrap_or_else(|| window.label().to_string());
    if !is_buddy(&id) {
        return Err("Not a crew companion.".into());
    }
    let skin = clean_skin(&skin);
    if let Ok(mut buddies) = BUDDIES.lock() {
        if let Some(entry) = buddies.iter_mut().find(|(label, _)| *label == id) {
            entry.1 = skin.clone();
        }
    }
    let _ = app.emit_to(id.as_str(), "buddy-skin", skin);
    changed(&app);
    Ok(list())
}

#[tauri::command]
pub fn buddy_dismiss(app: AppHandle, window: WebviewWindow, id: Option<String>) -> Result<Vec<BuddyInfo>, String> {
    // Called from a buddy itself (no id) or from Settings (with the id).
    let label = match id {
        Some(id) => id,
        None => window.label().to_string(),
    };
    if !is_buddy(&label) {
        return Err("Not a crew companion.".into());
    }
    if let Some(buddy) = app.get_webview_window(&label) {
        buddy.destroy().map_err(|err| err.to_string())?;
    }
    on_destroyed(&app, &label);
    Ok(list())
}

#[tauri::command]
pub fn buddy_dismiss_all(app: AppHandle) -> Vec<BuddyInfo> {
    for buddy in list() {
        if let Some(window) = app.get_webview_window(&buddy.id) {
            let _ = window.destroy();
        }
        on_destroyed(&app, &buddy.id);
    }
    list()
}

/// Right-click > Open Settings on a crew companion: bring Sidekix up on Settings > Companion.
#[tauri::command]
pub fn buddy_open_settings(app: AppHandle) {
    crate::open_for_page(&app);
    let _ = app.emit_to("main", "ability", "settings-companion");
}

/// Fullscreen autohide: hide or show the whole crew with the main companion.
pub fn set_visible(app: &AppHandle, visible: bool) {
    for buddy in list() {
        if let Some(window) = app.get_webview_window(&buddy.id) {
            let _ = if visible { window.show() } else { window.hide() };
        }
    }
}

/// Settings > Companion size changed: resize every crew window, keeping its foot on the taskbar.
pub fn rescale(app: &AppHandle) {
    let (lw, lh) = layout::collapsed_size();
    for buddy in list() {
        let Some(window) = app.get_webview_window(&buddy.id) else {
            continue;
        };
        let scale = window.scale_factor().unwrap_or(1.0);
        let (Ok(pos), Ok(old)) = (window.outer_position(), window.outer_size()) else {
            continue;
        };
        let (nw, nh) = ((lw * scale).round() as i32, (lh * scale).round() as i32);
        let x = pos.x + (old.width as i32 - nw) / 2;
        let y = pos.y + old.height as i32 - nh;
        let _ = window.set_size(tauri::PhysicalSize::new(nw.max(1) as u32, nh.max(1) as u32));
        let (x, y) = layout::clamp_collapsed_position(&window, x, y);
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    let _ = app.emit("crew-settings", ());
}
