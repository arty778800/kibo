//! v0.9.1 "Snap to window": drop a companion next to an app window and it suckers onto that
//! window's edge, follows it as it moves or resizes, and keeps the window as live context.
//! "Context chain": more windows can be added (Shift-drop or "+ Add window"); their text all
//! goes into the companion's context, oldest dropped first (the page trims the token budget).
//!
//! One thread polls the anchor window's frame (about 60 times a second, only while latched) and
//! moves the companion with it. It also watches every window in the chain: a closed window is
//! reported ("latch-gone", "latch-lost") and a title change ("latch-title") makes the page
//! re-read that window's content.

use crate::{overlay, winctx};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};

/// Must match companion.ts: the drawn companion's centre in the window, and its radius (CSS px).
const CENTER_Y: f64 = 96.0;
const RADIUS: f64 = 62.0;
/// How far (CSS px) from a window's left or right edge a drop still latches.
const REACH: f64 = 120.0;
/// Most text read from one window, in characters.
const MAX_TEXT: usize = 60_000;
/// Below this many characters of text, a picture of the window goes along too.
const PICTURE_BELOW: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
}

struct Latch {
    anchor: isize,
    side: Side,
    /// Where along the edge (0 top, 1 bottom) the companion sits.
    frac: f64,
    /// The user is dragging the companion: don't follow.
    hold: bool,
    /// Every window in the chain with the title last seen.
    watch: Vec<(isize, String)>,
    preview: Option<overlay::Rect>,
}

static STATE: Mutex<Latch> = Mutex::new(Latch {
    anchor: 0,
    side: Side::Right,
    frac: 0.5,
    hold: false,
    watch: Vec::new(),
    preview: None,
});
static STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    hwnd: isize,
    side: Side,
    frac: f64,
    title: String,
    process: String,
    /// Shift or Ctrl was held at the drop: add to the chain instead of starting a new one.
    add: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowRead {
    hwnd: isize,
    title: String,
    process: String,
    url: Option<String>,
    text: String,
    image_data_url: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    hwnd: isize,
    title: String,
    process: String,
}

#[derive(Clone, Serialize)]
struct TitleChange {
    hwnd: isize,
    title: String,
}

fn modifier_held() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LSHIFT, VK_SHIFT};
        unsafe {
            GetAsyncKeyState(VK_LSHIFT.0 as i32) < 0
                || GetAsyncKeyState(VK_SHIFT.0 as i32) < 0
                || GetAsyncKeyState(VK_CONTROL.0 as i32) < 0
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The companion's centre on screen, physical pixels, and the DPI scale.
fn companion_center(window: &WebviewWindow) -> Option<(i32, i32, f64)> {
    let pos = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
    let scale = window.scale_factor().ok()?;
    Some((pos.x + size.width as i32 / 2, pos.y + (CENTER_Y * scale) as i32, scale))
}

/// The window whose left or right edge the companion is near, front-most first. A window the
/// companion sits in the middle of hides anything behind it.
fn find(window: &WebviewWindow) -> Option<(isize, overlay::Rect, Side, f64)> {
    let (cx, cy, s) = companion_center(window)?;
    let reach = (REACH * s) as i32;
    let pad = (24.0 * s) as i32;
    for (hwnd, rect) in winctx::app_windows() {
        let (l, t, r, b) = rect;
        if cy < t - pad || cy > b + pad {
            continue;
        }
        let dl = (cx - l).abs();
        let dr = (cx - r).abs();
        if dl.min(dr) <= reach && cx > l - reach && cx < r + reach {
            let side = if dl < dr { Side::Left } else { Side::Right };
            let frac = ((cy - t) as f64 / (b - t).max(1) as f64).clamp(0.06, 0.94);
            return Some((hwnd, rect, side, frac));
        }
        if cx > l && cx < r {
            return None;
        }
    }
    None
}

/// Which window a drop here would latch onto. With preview, outline it (drag hover).
#[tauri::command]
pub fn latch_probe(window: WebviewWindow, preview: bool) -> Option<Probe> {
    let hit = find(&window);
    if preview {
        let mut st = STATE.lock().ok()?;
        match &hit {
            Some((_, rect, _, _)) => {
                if st.preview != Some(*rect) {
                    overlay::outline_show(*rect);
                    st.preview = Some(*rect);
                }
            }
            None => {
                if st.preview.take().is_some() {
                    overlay::outline_hide();
                }
            }
        }
    }
    let (hwnd, _, side, frac) = hit?;
    let (title, process) = winctx::describe(hwnd);
    Some(Probe { hwnd, side, frac, title, process, add: modifier_held() })
}

/// Drop the hover outline.
#[tauri::command]
pub fn latch_preview_off() {
    if let Ok(mut st) = STATE.lock() {
        if st.preview.take().is_some() {
            overlay::outline_hide();
        }
    }
}

/// Sucker onto a window's edge and follow it from now on.
#[tauri::command]
pub fn latch_attach(app: AppHandle, hwnd: isize, side: Side, frac: f64) -> Result<(), String> {
    if !winctx::alive(hwnd) {
        return Err("That window is gone.".into());
    }
    {
        let mut st = STATE.lock().map_err(|e| e.to_string())?;
        st.anchor = hwnd;
        st.side = side;
        st.frac = frac.clamp(0.06, 0.94);
        st.hold = false;
        if !st.watch.iter().any(|(h, _)| *h == hwnd) {
            st.watch.push((hwnd, winctx::title(hwnd)));
        }
        if st.preview.take().is_some() {
            overlay::outline_hide();
        }
    }
    ensure_thread(&app);
    place(&app);
    // A short glow around the window it just stuck to.
    if let Some(rect) = winctx::frame_rect(hwnd) {
        overlay::outline_show(rect);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(750));
            if overlay::outline_visible() == Some(rect) {
                overlay::outline_hide();
            }
        });
    }
    Ok(())
}

/// Let go of every window.
#[tauri::command]
pub fn latch_detach() {
    if let Ok(mut st) = STATE.lock() {
        st.anchor = 0;
        st.hold = false;
        st.watch.clear();
        if st.preview.take().is_some() {
            overlay::outline_hide();
        }
    }
}

/// While the user drags the companion, stop following.
#[tauri::command]
pub fn latch_hold(hold: bool) {
    if let Ok(mut st) = STATE.lock() {
        st.hold = hold;
    }
}

/// The windows in the chain, so closes and title changes get reported.
#[tauri::command]
pub fn latch_watch(app: AppHandle, hwnds: Vec<isize>) {
    if let Ok(mut st) = STATE.lock() {
        let old = std::mem::take(&mut st.watch);
        st.watch = hwnds
            .into_iter()
            .map(|h| {
                let title = old.iter().find(|(o, _)| *o == h).map(|(_, t)| t.clone()).unwrap_or_else(|| winctx::title(h));
                (h, title)
            })
            .collect();
    }
    ensure_thread(&app);
}

/// "+ Add window": the last window the user was in, or else the front-most app window, that is
/// not in the chain yet.
#[tauri::command]
pub fn latch_next_target(exclude: Vec<isize>) -> Option<Target> {
    let pick = winctx::last_target()
        .filter(|h| winctx::alive(*h) && !exclude.contains(h))
        .or_else(|| winctx::app_windows().into_iter().map(|(h, _)| h).find(|h| !exclude.contains(h)))?;
    let (title, process) = winctx::describe(pick);
    Some(Target { hwnd: pick, title, process })
}

/// Read a window for the chain: its text through UI Automation, and a picture when there is
/// little or no text (and window analysis is allowed in Settings).
#[tauri::command]
pub async fn latch_read(app: AppHandle, hwnd: isize) -> Result<WindowRead, String> {
    let allow_picture = crate::settings::load(&app).unwrap_or_default().allow_window_analysis;
    tauri::async_runtime::spawn_blocking(move || {
        if !winctx::exists(hwnd) {
            return Err("That window is gone.".to_string());
        }
        let (title, process) = winctx::describe(hwnd);
        let mut text = winctx::window_text(hwnd, MAX_TEXT).unwrap_or_default();
        if text.len() < PICTURE_BELOW {
            // Chromium builds its accessibility tree on the first UI Automation query: give it a
            // moment and read again before falling back to a picture.
            thread::sleep(Duration::from_millis(900));
            let again = winctx::window_text(hwnd, MAX_TEXT).unwrap_or_default();
            if again.len() > text.len() {
                text = again;
            }
        }
        let url = winctx::browser_url_of(hwnd);
        let mut image_data_url = None;
        if text.len() < PICTURE_BELOW && allow_picture && winctx::alive(hwnd) {
            if let Ok(shot) = winctx::shoot(hwnd) {
                image_data_url = Some(shot.data_url);
            }
        }
        if text.is_empty() && image_data_url.is_none() {
            return Err(if allow_picture {
                "I couldn't read that window.".to_string()
            } else {
                "I couldn't read text from that window. Turn on \"Allow window analysis\" in Settings to send a picture instead.".to_string()
            });
        }
        Ok(WindowRead { hwnd, title, process, url, text, image_data_url })
    })
    .await
    .map_err(|err| format!("Reading the window stopped: {err}"))?
}

fn in_orb_mode(app: &AppHandle) -> bool {
    app.state::<crate::AppState>()
        .inner
        .lock()
        .map(|runtime| matches!(runtime.mode, crate::layout::WindowMode::Orb))
        .unwrap_or(false)
}

/// Put the companion on the anchor's edge. Only in orb mode (the chat and menu own the window).
fn place(app: &AppHandle) {
    let (anchor, side, frac, hold) = match STATE.lock() {
        Ok(st) => (st.anchor, st.side, st.frac, st.hold),
        Err(_) => return,
    };
    if anchor == 0 || hold || !in_orb_mode(app) || !winctx::alive(anchor) {
        return;
    }
    let Some(window) = app.get_webview_window("main") else { return };
    let Some((l, t, r, b)) = winctx::frame_rect(anchor) else { return };
    let (Ok(size), Ok(s), Ok(now)) = (window.outer_size(), window.scale_factor(), window.outer_position()) else { return };
    let rad = RADIUS * s;
    let (lf, tf, rf, bf) = (l as f64, t as f64, r as f64, b as f64);
    let cy = if bf - tf > rad * 2.0 { (tf + frac * (bf - tf)).clamp(tf + rad, bf - rad) } else { (tf + bf) / 2.0 };
    // Half a body outside the edge, the suction cup on the frame.
    let mut cx = match side {
        Side::Right => rf + rad * 0.45,
        Side::Left => lf - rad * 0.45,
    };
    // A window flush with the screen edge: sit just inside it instead.
    if let Ok(monitors) = window.available_monitors() {
        let (mx, my) = ((lf + rf) / 2.0, (tf + bf) / 2.0);
        let area = monitors
            .iter()
            .map(|m| m.work_area())
            .find(|wa| {
                let (ax, ay) = (wa.position.x as f64, wa.position.y as f64);
                mx >= ax && mx < ax + wa.size.width as f64 && my >= ay && my < ay + wa.size.height as f64
            });
        if let Some(wa) = area {
            let (ax, aw) = (wa.position.x as f64, wa.size.width as f64);
            if cx + rad > ax + aw {
                cx = rf - rad * 0.8;
            }
            if cx - rad < ax {
                cx = lf + rad * 0.8;
            }
        }
    }
    let x = (cx - size.width as f64 / 2.0).round() as i32;
    let y = (cy - CENTER_Y * s).round() as i32;
    if now.x != x || now.y != y {
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

fn ensure_thread(app: &AppHandle) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        let mut tick: u32 = 0;
        loop {
            let (anchor, watch) = match STATE.lock() {
                Ok(st) => (st.anchor, st.watch.clone()),
                Err(_) => return,
            };
            if anchor == 0 && watch.is_empty() {
                thread::sleep(Duration::from_millis(250));
                continue;
            }
            tick = tick.wrapping_add(1);
            if anchor != 0 && !winctx::exists(anchor) {
                if let Ok(mut st) = STATE.lock() {
                    if st.anchor == anchor {
                        st.anchor = 0;
                    }
                    st.watch.retain(|(h, _)| *h != anchor);
                }
                let _ = app.emit("latch-lost", anchor);
                continue;
            }
            place(&app);
            // Titles and closes, about four times a second.
            if tick % 15 == 0 {
                for (hwnd, title) in watch {
                    if hwnd == anchor {
                        // checked above
                    } else if !winctx::exists(hwnd) {
                        if let Ok(mut st) = STATE.lock() {
                            st.watch.retain(|(h, _)| *h != hwnd);
                        }
                        let _ = app.emit("latch-gone", hwnd);
                        continue;
                    }
                    let now = winctx::title(hwnd);
                    if now != title && !now.is_empty() {
                        if let Ok(mut st) = STATE.lock() {
                            if let Some(entry) = st.watch.iter_mut().find(|(h, _)| *h == hwnd) {
                                entry.1 = now.clone();
                            }
                        }
                        let _ = app.emit("latch-title", TitleChange { hwnd, title: now });
                    }
                }
            }
            thread::sleep(Duration::from_millis(16));
        }
    });
}
