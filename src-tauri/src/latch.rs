//! v0.9.1 "Snap to window": drop a companion next to an app window and it suckers onto that
//! window's edge, follows it as it moves or resizes, and keeps the window as live context.
//! "Context chain": more windows can be added (Shift-drop or "+ Add window"); their text all
//! goes into the companion's context, oldest dropped first (the page trims the token budget).
//!
//! One thread polls the anchor window's frame (about 60 times a second, only while latched) and
//! moves the companion with it. It also watches every window in the chain: a closed window is
//! reported ("latch-gone", "latch-lost") and a title change ("latch-title") makes the page
//! re-read that window's content.
//!
//! Meld: once stuck, the companion melts into the window. A transparent, click-through overlay
//! window ("meld", MeldView.tsx) is laid exactly over the window's frame, kept just above it in
//! the z-order, and draws a goo rim in the companion's colours along the border. The companion
//! window itself shrinks to a small blob head with peeking eyes on the edge (still draggable:
//! pulling it out un-melds and lets go).

use crate::{overlay, winctx};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Must match companion.ts: the drawn companion's centre in the window (CSS px).
const CENTER_Y: f64 = 96.0;
/// The meld head sits this far (CSS px, before companion zoom) above the companion's foot.
const HEAD_UP: f64 = 38.0;
/// How far inside the window's border the head's centre rides (CSS px).
const HEAD_INSET: f64 = 14.0;
/// Room kept above and below the head along the edge (CSS px).
const HEAD_ROOM: f64 = 44.0;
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
/// The meld overlay's HWND (0: not created yet), and a counter so a late hide never hides a
/// newer meld.
static MELD_HWND: AtomicIsize = AtomicIsize::new(0);
static MELD_SEQ: AtomicU64 = AtomicU64::new(0);
static MELD: Mutex<Option<MeldState>> = Mutex::new(None);

/// What the meld overlay draws.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeldState {
    side: Side,
    frac: f64,
    /// "in": flow into the border; "out": pull back into the head.
    phase: &'static str,
    /// Wait this long (ms) before flowing in, so the squish plays first.
    delay: u32,
    /// The companion's colours: body, highlight, glow (CSS colours).
    palette: serde_json::Value,
    seq: u64,
}

/// Where the head is drawn inside the companion window, CSS px.
#[derive(Clone, Serialize)]
pub struct HeadPoint {
    x: f64,
    y: f64,
}

fn head_point() -> (f64, f64) {
    let (fx, fy) = crate::layout::WindowMode::Orb.orb_center();
    (fx, fy - HEAD_UP * crate::layout::zoom())
}

fn set_meld_phase(app: &AppHandle, phase: &'static str, delay: u32) {
    let state = {
        let Ok(mut guard) = MELD.lock() else { return };
        let Some(state) = guard.as_mut() else { return };
        state.phase = phase;
        state.delay = delay;
        state.seq = MELD_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
        state.clone()
    };
    let _ = app.emit_to("meld", "meld-state", state);
}

/// The meld overlay page asks for the state once it has loaded.
#[tauri::command]
pub fn meld_current() -> Option<MeldState> {
    MELD.lock().ok().and_then(|guard| guard.clone())
}

fn ensure_meld(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window("meld").is_some() {
        return Ok(());
    }
    let window = WebviewWindowBuilder::new(app, "meld", WebviewUrl::default())
        .title("Sidekix meld")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(false)
        .resizable(false)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .inner_size(16.0, 16.0)
        .build()
        .map_err(|err| format!("Could not open the meld overlay: {err}"))?;
    let _ = window.set_ignore_cursor_events(true);
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        MELD_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
    }
    Ok(())
}

/// Lay the overlay exactly over the anchor's frame, just above it in the z-order (not topmost,
/// so windows in front of the anchor stay in front of the goo too). Hidden while minimized.
static OV_SHOWN: AtomicBool = AtomicBool::new(false);

/// Show or hide the overlay through Tauri (so WebView2 knows it is visible), only on change.
fn overlay_visible(app: &AppHandle, show: bool) {
    if OV_SHOWN.swap(show, Ordering::SeqCst) == show {
        return;
    }
    if let Some(window) = app.get_webview_window("meld") {
        if show {
            let _ = window.show();
            let _ = window.set_ignore_cursor_events(true);
        } else {
            let _ = window.hide();
        }
    }
}

#[cfg(windows)]
fn follow_overlay(app: &AppHandle, anchor: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_HWNDPREV, GetWindow, GetWindowRect, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SetWindowPos,
    };
    let raw = MELD_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let overlay = HWND(raw as *mut core::ffi::c_void);
    let target = HWND(anchor as *mut core::ffi::c_void);
    unsafe {
        if !winctx::alive(anchor) {
            overlay_visible(app, false);
            return;
        }
        let Some((l, t, r, b)) = winctx::frame_rect(anchor) else { return };
        let mut now = windows::Win32::Foundation::RECT::default();
        let _ = GetWindowRect(overlay, &mut now);
        let moved = (now.left, now.top, now.right, now.bottom) != (l, t, r, b);
        let prev = GetWindow(target, GW_HWNDPREV).unwrap_or_default();
        let z_ok = prev == overlay;
        if !moved && z_ok {
            overlay_visible(app, true);
            return;
        }
        // Insert after the window above the anchor = directly above the anchor.
        let after = if prev.0.is_null() || prev == overlay { None } else { Some(prev) };
        let mut flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
        let insert = match after {
            Some(window) => Some(window),
            None if z_ok => {
                flags |= windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER;
                None
            }
            None => Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOP),
        };
        let _ = SetWindowPos(overlay, insert, l, t, r - l, b - t, flags);
    }
    overlay_visible(app, true);
}

#[cfg(not(windows))]
fn follow_overlay(_app: &AppHandle, _anchor: isize) {}

fn hide_overlay_later(app: &AppHandle) {
    let seq = MELD_SEQ.load(Ordering::SeqCst);
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(800));
        let anchor = STATE.lock().map(|st| st.anchor).unwrap_or(0);
        if anchor == 0 && MELD_SEQ.load(Ordering::SeqCst) == seq {
            overlay_visible(&app, false);
        }
    });
}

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

/// Sucker onto a window's edge, melt into its border, and follow it from now on. Async so that
/// creating the overlay window never blocks the main thread.
#[tauri::command]
pub async fn latch_attach(
    app: AppHandle,
    hwnd: isize,
    side: Side,
    frac: f64,
    palette: Option<serde_json::Value>,
) -> Result<HeadPoint, String> {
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
    let frac = frac.clamp(0.06, 0.94);
    if let Ok(mut guard) = MELD.lock() {
        let palette = palette.or_else(|| guard.as_ref().map(|state| state.palette.clone())).unwrap_or(serde_json::Value::Null);
        *guard = Some(MeldState { side, frac, phase: "in", delay: 0, palette, seq: 0 });
    }
    ensure_meld(&app)?;
    ensure_thread(&app);
    place(&app);
    follow_overlay(&app, hwnd);
    set_meld_phase(&app, "in", 320);
    let (x, y) = head_point();
    Ok(HeadPoint { x, y })
}

/// Let go of every window.
#[tauri::command]
pub fn latch_detach(app: AppHandle) {
    set_meld_phase(&app, "out", 0);
    hide_overlay_later(&app);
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
pub fn latch_hold(app: AppHandle, hold: bool) {
    let was = STATE.lock().map(|mut st| std::mem::replace(&mut st.hold, hold)).unwrap_or(false);
    if hold && !was {
        // Pulled out: the goo flows back into the companion.
        set_meld_phase(&app, "out", 0);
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
    let (Ok(s), Ok(now)) = (window.scale_factor(), window.outer_position()) else { return };
    let (lf, tf, rf, bf) = (l as f64, t as f64, r as f64, b as f64);
    let room = HEAD_ROOM * s;
    let cy = if bf - tf > room * 2.0 { (tf + frac * (bf - tf)).clamp(tf + room, bf - room) } else { (tf + bf) / 2.0 };
    // The head rides just inside the border, melted into it.
    let cx = match side {
        Side::Right => rf - HEAD_INSET * s,
        Side::Left => lf + HEAD_INSET * s,
    };
    let (hx, hy) = head_point();
    let x = (cx - hx * s).round() as i32;
    let y = (cy - hy * s).round() as i32;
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
                set_meld_phase(&app, "out", 0);
                hide_overlay_later(&app);
                let _ = app.emit("latch-lost", anchor);
                continue;
            }
            place(&app);
            if anchor != 0 {
                follow_overlay(&app, anchor);
            }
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
