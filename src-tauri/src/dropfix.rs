#![cfg(target_os = "windows")]
//! v0.8.22: file drops from Explorer, repaired.
//!
//! Windows hands an OLE drag to the drop target registered on the window directly under the
//! cursor, and a child window without one gets nothing (parents are not asked). Sidekix's window is a
//! stack of WebView2 child windows, and the one on top, `Chrome_RenderWidgetHostHWND` (where the
//! page's mouse input goes), had no drop target: wry registers its targets once, while the webview
//! is being built, and that window is created or replaced later. So Explorer showed the "no drop"
//! cursor over the chat panel and no drop event ever reached the page.
//!
//! The fix runs on the window's own thread: every couple of seconds it walks Sidekix's child windows
//! and registers a drop target on each one that has none. Windows that already have one (wry's)
//! are left alone, so a drop is reported once, either by wry's `tauri://drag-drop` or by the
//! `orb-file-drop` event from here. Both end in the same page handler.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::core::{implement, w, BOOL};
extern crate windows_core;
use windows::Win32::Foundation::{DRAGDROP_E_ALREADYREGISTERED, HANDLE, HWND, LPARAM, POINTL};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetClassNameW, GetPropW};

static APP: OnceLock<AppHandle> = OnceLock::new();
/// Drop targets Sidekix registered itself, so they stay alive as long as the app.
static OURS: AtomicUsize = AtomicUsize::new(0);
static ENTERS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Serialize)]
struct DropPayload {
    #[serde(rename = "type")]
    kind: &'static str,
    paths: Vec<String>,
}

fn log(text: &str) {
    if let Some(app) = APP.get() {
        crate::rshift::log(app, text);
    }
}

fn emit(kind: &'static str, paths: Vec<String>) {
    if let Some(app) = APP.get() {
        let _ = app.emit("orb-file-drop", DropPayload { kind, paths });
    }
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn has_drop_target(hwnd: HWND) -> bool {
    let prop: HANDLE = unsafe { GetPropW(hwnd, w!("OleDropTargetInterface")) };
    !prop.is_invalid()
}

/// The file paths in a drag's data, from CF_HDROP.
fn paths_of(data: &windows::core::Ref<'_, IDataObject>) -> Vec<String> {
    let Some(data) = data.as_ref() else {
        return Vec::new();
    };
    let format = FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let mut medium = match unsafe { data.GetData(&format) } {
        Ok(medium) => medium,
        Err(_) => return Vec::new(),
    };
    let mut paths = Vec::new();
    unsafe {
        let hdrop = HDROP(medium.u.hGlobal.0);
        let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
        for i in 0..count {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            if len == 0 {
                continue;
            }
            let mut buf = vec![0u16; len + 1];
            let got = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
            paths.push(String::from_utf16_lossy(&buf[..got.min(len)]));
        }
        ReleaseStgMedium(&mut medium);
    }
    paths
}

#[implement(IDropTarget)]
struct OrbDropTarget {
    hwnd: isize,
}

impl OrbDropTarget {
    fn who(&self) -> String {
        class_name(HWND(self.hwnd as *mut c_void))
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for OrbDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: windows::core::Ref<'_, IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let paths = paths_of(&pdataobj);
        let ok = !paths.is_empty();
        unsafe { *pdweffect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        if ok {
            ENTERS.fetch_add(1, Ordering::Relaxed);
            log(&format!("drop: drag entered {} ({} file(s))", self.who(), paths.len()));
            emit("enter", paths);
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        unsafe { *pdweffect = DROPEFFECT_COPY };
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        emit("leave", Vec::new());
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: windows::core::Ref<'_, IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let paths = paths_of(&pdataobj);
        unsafe { *pdweffect = if paths.is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_COPY } };
        log(&format!("drop: dropped on {} ({} file(s))", self.who(), paths.len()));
        emit("drop", paths);
        Ok(())
    }
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    list.push(hwnd);
    true.into()
}

/// Register Sidekix's drop target on every child window of `top` that has none. Main thread only.
fn repair(top: HWND, verbose: bool) {
    let mut kids: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumChildWindows(Some(top), Some(collect), LPARAM(&mut kids as *mut Vec<HWND> as isize));
    }
    let mut report = Vec::new();
    for hwnd in kids {
        let class = class_name(hwnd);
        if has_drop_target(hwnd) {
            if verbose {
                report.push(format!("{class}=registered"));
            }
            continue;
        }
        let target: IDropTarget = OrbDropTarget { hwnd: hwnd.0 as isize }.into();
        match unsafe { RegisterDragDrop(hwnd, &target) } {
            Ok(()) => {
                // OLE holds its own reference; keep ours for the life of the app.
                std::mem::forget(target);
                OURS.fetch_add(1, Ordering::Relaxed);
                log(&format!("drop: added a drop target on {class}"));
                report.push(format!("{class}=added"));
            }
            Err(err) if err.code() == DRAGDROP_E_ALREADYREGISTERED => {
                report.push(format!("{class}=registered"));
            }
            Err(err) => {
                log(&format!("drop: could not add a drop target on {class}: {err}"));
            }
        }
    }
    if verbose {
        log(&format!("drop: window check: {}", report.join(", ")));
    }
}

fn main_hwnd(app: &AppHandle) -> Option<HWND> {
    let window = app.get_webview_window("main")?;
    let raw = window.hwnd().ok()?;
    Some(HWND(raw.0 as *mut c_void))
}

/// Start the repair loop. Call once from setup.
pub fn start(app: AppHandle) {
    let _ = APP.set(app.clone());
    std::thread::spawn(move || {
        let mut round = 0usize;
        loop {
            std::thread::sleep(Duration::from_millis(if round == 0 { 1500 } else { 2500 }));
            let handle = app.clone();
            let verbose = round < 2;
            let _ = app.run_on_main_thread(move || {
                if let Some(hwnd) = main_hwnd(&handle) {
                    repair(hwnd, verbose);
                }
            });
            round += 1;
        }
    });
}

/// The page logs its side of a drop here, so one log file tells the whole story.
#[tauri::command]
pub fn drop_log(app: AppHandle, text: String) {
    crate::rshift::log(&app, &format!("drop: {}", text.chars().take(300).collect::<String>()));
}
