//! "Offer help when something goes wrong."
//!
//! A WinEvent hook (EVENT_SYSTEM_DIALOGSTART) tells us when any app opens a dialog box. If it
//! is a standard dialog (#32770) whose title or text reads like an error, the orb pulses and a
//! small bubble beside it asks "Want help with this?". Nothing is captured unless the user clicks
//! Yes. Each app window gets at most one offer every two minutes.
//!
//! Repeated-click detection is not included: it needs a global mouse hook all the time, and
//! Sidekix only installs one while Ctrl+Shift are held (circle to snip).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

/// Settings switch "Offer help when something goes wrong".
pub static ENABLED: AtomicBool = AtomicBool::new(true);
static APP: OnceLock<AppHandle> = OnceLock::new();
static RECENT: Mutex<Option<HashMap<isize, Instant>>> = Mutex::new(None);
static PENDING: Mutex<Option<Offer>> = Mutex::new(None);
pub const COOLDOWN: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub hwnd: isize,
    pub title: String,
}

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

const WORDS: &[&str] = &[
    "error", "failed", "failure", "not responding", "cannot", "can't", "can not", "couldn't", "could not",
    "unable", "stopped working", "exception", "problem", "invalid", "denied", "crash",
];

/// Does this dialog read like something went wrong?
pub fn looks_like_error(text: &str) -> bool {
    let lower = text.to_lowercase();
    WORDS.iter().any(|word| lower.contains(word))
}

/// True if `key` may get an offer now; records it when so.
pub fn take_cooldown(key: isize, now: Instant) -> bool {
    let mut guard = RECENT.lock().expect("help");
    let map = guard.get_or_insert_with(HashMap::new);
    map.retain(|_, at| now.duration_since(*at) < COOLDOWN);
    if map.contains_key(&key) {
        return false;
    }
    map.insert(key, now);
    true
}

/// A dialog that reads like an error just opened.
fn offer(hwnd: isize, owner: isize, title: String) {
    let Some(app) = APP.get() else { return };
    if !ENABLED.load(Ordering::Relaxed) || !take_cooldown(if owner != 0 { owner } else { hwnd }, Instant::now()) {
        return;
    }
    let offer = Offer { hwnd, title };
    *PENDING.lock().expect("help") = Some(offer.clone());
    let _ = app.emit("orb-alert", true);
    let app = app.clone();
    // Window work happens off the hook thread.
    tauri::async_runtime::spawn(async move {
        if let Err(err) = ensure(&app) {
            eprintln!("Sidekix: {err}");
            return;
        }
        let _ = app.emit_to("offer", "offer-text", &offer);
    });
}

fn ensure(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window("offer").is_some() {
        return Ok(());
    }
    WebviewWindowBuilder::new(app, "offer", WebviewUrl::default())
        .title("Sidekix help")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .inner_size(300.0, 120.0)
        .build()
        .map(|_| ())
        .map_err(|err| format!("Could not open the help bubble: {err}"))
}

#[tauri::command]
pub fn offer_current() -> Option<Offer> {
    PENDING.lock().expect("help").clone()
}

/// The bubble measured itself; put it beside the orb like the status tip.
#[tauri::command]
pub fn offer_place(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    if PENDING.lock().expect("help").is_none() {
        return Ok(());
    }
    let window = app.get_webview_window("offer").ok_or("No help bubble.")?;
    let (x, y, w, h) = crate::tip::beside_orb(&app, width, height)?;
    let _ = window.set_size(PhysicalSize::new(w, h));
    let _ = window.set_position(PhysicalPosition::new(x, y));
    let _ = window.show();
    Ok(())
}

/// Yes or Dismiss. Yes hands the window to the chat, which captures it (after the outline).
#[tauri::command]
pub fn offer_answer(app: AppHandle, yes: bool) {
    let offer = PENDING.lock().expect("help").take();
    if let Some(window) = app.get_webview_window("offer") {
        let _ = window.hide();
    }
    if let (true, Some(offer)) = (yes, offer) {
        let _ = app.emit_to("main", "help-accepted", offer);
    }
}

#[cfg(windows)]
pub fn install_dialog_hook() {
    use windows::Win32::UI::Accessibility::SetWinEventHook;
    use windows::Win32::UI::WindowsAndMessaging::{EVENT_SYSTEM_DIALOGSTART, WINEVENT_OUTOFCONTEXT};
    unsafe {
        let hook = SetWinEventHook(
            EVENT_SYSTEM_DIALOGSTART,
            EVENT_SYSTEM_DIALOGSTART,
            None,
            Some(imp::on_dialog),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        if hook.0.is_null() {
            eprintln!("Sidekix: dialog hook failed.");
        }
    }
}

#[cfg(not(windows))]
pub fn install_dialog_hook() {}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::Accessibility::HWINEVENTHOOK;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, GA_ROOTOWNER, GetAncestor, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId,
    };

    fn class_of(window: HWND) -> String {
        let mut buf = [0u16; 64];
        let len = unsafe { GetClassNameW(window, &mut buf) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    fn text_of(window: HWND) -> String {
        let mut buf = [0u16; 512];
        let len = unsafe { GetWindowTextW(window, &mut buf) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    unsafe extern "system" fn collect(child: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let text = unsafe { &mut *(lparam.0 as *mut String) };
        if class_of(child) == "Static" || class_of(child) == "DirectUIHWND" {
            text.push(' ');
            text.push_str(&text_of(child));
        }
        windows::core::BOOL::from(text.len() < 2000)
    }

    pub unsafe extern "system" fn on_dialog(
        _hook: HWINEVENTHOOK,
        _event: u32,
        window: HWND,
        _object: i32,
        _child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if window.0.is_null() || !super::ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        if pid == unsafe { GetCurrentProcessId() } || class_of(window) != "#32770" {
            return;
        }
        let title = text_of(window);
        let mut text = title.clone();
        unsafe {
            let _ = EnumChildWindows(Some(window), Some(collect), LPARAM(&mut text as *mut String as isize));
        }
        if !super::looks_like_error(&text) {
            return;
        }
        let owner = unsafe { GetAncestor(window, GA_ROOTOWNER) };
        let owner = if owner == window { 0 } else { owner.0 as isize };
        let shown = if title.trim().is_empty() { "this dialog".to_string() } else { title.trim().to_string() };
        super::offer(window.0 as isize, owner, shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_error_wording() {
        assert!(looks_like_error("Setup failed: the file cannot be found"));
        assert!(looks_like_error("Program Not Responding"));
        assert!(!looks_like_error("Save changes to Untitled?"));
    }

    #[test]
    fn two_minute_cooldown_per_window() {
        let now = Instant::now();
        assert!(take_cooldown(42, now));
        assert!(!take_cooldown(42, now + Duration::from_secs(60)));
        assert!(take_cooldown(42, now + Duration::from_secs(121)));
        assert!(take_cooldown(7, now));
    }
}
