//! The small glass menu that asks "Explain, Summarize or Translate?" after Sidekix captured
//! highlighted text, a snip or a window.
//!
//! The companion window is only about 200 px wide, so a menu can't open inside it. This is a
//! separate transparent window, made the first time it's needed, that appears at the mouse
//! (clamped to the screen), shows the Liquid Glass dropdown, and hides again as soon as the user
//! picks something or clicks away. The page that asked gets a `pick-result` event.

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Window size in CSS px: a 40 px chip in the middle with room above and below for the list.
const WIDTH: f64 = 260.0;
const HEIGHT: f64 = 380.0;
/// the user walked away from it: close the menu as "no choice".
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct PickState {
    /// The request waiting for an answer, if any.
    pending: Mutex<Option<u32>>,
}

#[derive(Serialize, Clone)]
struct PickResult {
    id: u32,
    action: Option<String>,
}

fn ensure(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(window) = app.get_webview_window("pick") {
        return Ok(window);
    }
    WebviewWindowBuilder::new(app, "pick", WebviewUrl::default())
        .title("Sidekix actions")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(true)
        .visible(false)
        .inner_size(WIDTH, HEIGHT)
        .build()
        .map_err(|err| format!("Could not open the menu: {err}"))
}

/// Centre the window on the mouse, inside the work area of the screen the mouse is on.
fn place(app: &AppHandle, window: &WebviewWindow) {
    let (cx, cy) = crate::mouse::cursor();
    let monitors = app.available_monitors().unwrap_or_default();
    let monitor = monitors
        .iter()
        .find(|monitor| {
            let p = monitor.position();
            let s = monitor.size();
            cx >= p.x && cx < p.x + s.width as i32 && cy >= p.y && cy < p.y + s.height as i32
        })
        .cloned()
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let w = (WIDTH * scale).round() as i32;
    let h = (HEIGHT * scale).round() as i32;
    let x = (cx - w / 2).clamp(area.position.x, (area.position.x + area.size.width as i32 - w).max(area.position.x));
    let y = (cy - h / 2).clamp(area.position.y, (area.position.y + area.size.height as i32 - h).max(area.position.y));
    let _ = window.set_size(PhysicalSize::new(w as u32, h as u32));
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

fn finish(app: &AppHandle, id: u32, action: Option<String>) {
    let state = app.state::<PickState>();
    {
        let mut pending = state.pending.lock().expect("pick");
        if *pending != Some(id) {
            return;
        }
        *pending = None;
    }
    if let Some(window) = app.get_webview_window("pick") {
        let _ = window.hide();
    }
    let _ = app.emit("pick-result", PickResult { id, action });
}

/// Show the menu at the mouse. Async so that creating the window never blocks the main
/// thread (a Windows deadlock).
#[tauri::command]
pub async fn pick_open(app: AppHandle, state: tauri::State<'_, PickState>, id: u32) -> Result<(), String> {
    let previous = state.pending.lock().expect("pick").replace(id);
    if let Some(previous) = previous {
        let _ = app.emit("pick-result", PickResult { id: previous, action: None });
    }
    let existed = app.get_webview_window("pick").is_some();
    let window = ensure(&app)?;
    place(&app, &window);
    if existed {
        // A new window asks for the id itself once it has loaded (`pick_current`).
        let _ = app.emit_to("pick", "pick-open", id);
    }
    let watcher = app.clone();
    thread::spawn(move || {
        thread::sleep(TIMEOUT);
        finish(&watcher, id, None);
    });
    Ok(())
}

#[tauri::command]
pub fn pick_current(state: tauri::State<'_, PickState>) -> Option<u32> {
    *state.pending.lock().expect("pick")
}

/// The menu has been laid out: show it and give it the keyboard.
#[tauri::command]
pub fn pick_ready(app: AppHandle, state: tauri::State<'_, PickState>, id: u32) {
    if *state.pending.lock().expect("pick") != Some(id) {
        return;
    }
    if let Some(window) = app.get_webview_window("pick") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// the user picked `action` ("explain", "summarize", "translate", "rewrite"...) or dismissed it (`None`).
#[tauri::command]
pub fn pick_done(app: AppHandle, id: u32, action: Option<String>) {
    // The choices come from the action list (src/actions.json); anything else is dropped.
    let action = action.filter(|a| crate::actions::is_pick(a));
    finish(&app, id, action);
}
