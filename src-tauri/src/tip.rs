//! The orb's status tip: a small click-through window beside the orb.
//!
//! The orb window is only 192 px, so a tip drawn inside it had to sit on top of the orb
//! and got cut off. This window is sized to the bubble (the web view measures it and
//! calls `tip_place`), sits to the right of the orb, flips to the left near the screen
//! edge, goes above or below when neither side fits, and always stays inside the work
//! area. It never takes focus or clicks.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// The lines on show; `None` while the tip is hidden.
#[derive(Default)]
pub struct TipState {
    lines: Mutex<Option<Vec<String>>>,
}

/// Sidekix center and body radius inside the 192 px orb window, in CSS px. Matches layout.rs.
const ORB_CENTER: f64 = 96.0;
const ORB_RADIUS: f64 = 66.0;
const GAP: f64 = 4.0;

fn ensure(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(window) = app.get_webview_window("tip") {
        return Ok(window);
    }
    let window = WebviewWindowBuilder::new(app, "tip", WebviewUrl::default())
        .title("Sidekix tip")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .inner_size(360.0, 200.0)
        .build()
        .map_err(|err| format!("Could not open the tip: {err}"))?;
    let _ = window.set_ignore_cursor_events(true);
    Ok(window)
}

/// Async so that creating the window never blocks the main thread (a Windows deadlock).
#[tauri::command]
pub async fn tip_show(app: AppHandle, state: tauri::State<'_, TipState>, lines: Vec<String>) -> Result<(), String> {
    *state.lines.lock().expect("tip") = Some(lines.clone());
    let existed = app.get_webview_window("tip").is_some();
    ensure(&app)?;
    if existed {
        // A new window asks for the lines itself once it has loaded (`tip_current`).
        let _ = app.emit_to("tip", "tip-text", &lines);
    }
    Ok(())
}

#[tauri::command]
pub fn tip_current(state: tauri::State<'_, TipState>) -> Option<Vec<String>> {
    state.lines.lock().expect("tip").clone()
}

#[tauri::command]
pub fn tip_hide(app: AppHandle, state: tauri::State<'_, TipState>) {
    *state.lines.lock().expect("tip") = None;
    if let Some(window) = app.get_webview_window("tip") {
        let _ = window.hide();
    }
}

/// Called by the tip view with the bubble's size in CSS px.
#[tauri::command]
pub fn tip_place(app: AppHandle, state: tauri::State<'_, TipState>, width: f64, height: f64) -> Result<(), String> {
    if state.lines.lock().expect("tip").is_none() {
        return Ok(());
    }
    let main = app.get_webview_window("main").ok_or("No orb window.")?;
    let tip = app.get_webview_window("tip").ok_or("No tip window.")?;
    if !main.is_visible().unwrap_or(false) {
        return Ok(());
    }
    let (x, y, w, h) = beside_orb(&app, width, height)?;
    let _ = tip.set_size(PhysicalSize::new(w, h));
    let _ = tip.set_position(PhysicalPosition::new(x, y));
    let _ = tip.show();
    let _ = tip.set_ignore_cursor_events(true);
    Ok(())
}

/// Where a bubble of `width` x `height` CSS px goes beside the orb: right of it, flipping left
/// near the edge, above or below when neither fits, always inside the work area. Physical px.
pub fn beside_orb(app: &AppHandle, width: f64, height: f64) -> Result<(i32, i32, u32, u32), String> {
    let main = app.get_webview_window("main").ok_or("No orb window.")?;
    let scale = main.scale_factor().map_err(|e| e.to_string())?;
    let pos = main.outer_position().map_err(|e| e.to_string())?;
    let size = main.outer_size().map_err(|e| e.to_string())?;
    let monitor = main
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("No monitor.")?;
    let area = monitor.work_area();
    let (ax, ay) = (area.position.x as f64, area.position.y as f64);
    let (aw, ah) = (area.size.width as f64, area.size.height as f64);

    let cx = pos.x as f64 + size.width as f64 / 2.0;
    let z = crate::layout::zoom();
    let cy = pos.y as f64 + ORB_CENTER * z * scale;
    let reach = (ORB_RADIUS * z + GAP) * scale;
    let w = (width * scale).ceil().min(aw);
    let h = (height * scale).ceil().min(ah);

    let (mut x, mut y);
    if cx + reach + w <= ax + aw {
        x = cx + reach;
        y = cy - h / 2.0;
    } else if cx - reach - w >= ax {
        x = cx - reach - w;
        y = cy - h / 2.0;
    } else {
        x = cx - w / 2.0;
        y = if cy - reach - h >= ay { cy - reach - h } else { cy + reach };
    }
    x = x.clamp(ax, (ax + aw - w).max(ax));
    y = y.clamp(ay, (ay + ah - h).max(ay));

    Ok((x.round() as i32, y.round() as i32, w as u32, h as u32))
}
