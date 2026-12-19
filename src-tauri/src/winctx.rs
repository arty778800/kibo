//! "Analyze this window": which window the user was using, and a picture of it.
//!
//! A WinEvent hook (EVENT_SYSTEM_FOREGROUND) remembers the last foreground window that is not
//! one of Sidekix's own. It is event-driven: Windows calls us when the foreground changes, nothing
//! polls. Nothing is captured until the user asks: the hotkey, the chat button, the right-click
//! menu, or a phrase like "analyze this window". The picture stays in memory, is sent to xAI
//! with the chat turn, and is never written to disk.

use serde::Serialize;

/// Longest side of the picture sent to Grok, in pixels.
pub const MAX_SIDE: u32 = 1600;
pub const NO_WINDOW: &str = "I don't see a window to analyze.";

/// What the page gets back: a JPEG data URL plus what the window is.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowShot {
    pub data_url: String,
    pub title: String,
    pub process: String,
    pub url: Option<String>,
    pub width: u32,
    pub height: u32,
}

/// Size that fits inside `max` on the long side, keeping the aspect ratio.
pub fn fit_within(width: u32, height: u32, max: u32) -> (u32, u32) {
    let long = width.max(height);
    if long <= max || long == 0 {
        return (width.max(1), height.max(1));
    }
    let scale = max as f64 / long as f64;
    (
        ((width as f64 * scale).round() as u32).max(1),
        ((height as f64 * scale).round() as u32).max(1),
    )
}

/// Browsers whose address bar we try to read.
pub fn is_browser(process: &str) -> bool {
    matches!(
        process.to_ascii_lowercase().as_str(),
        "chrome.exe"
            | "msedge.exe"
            | "brave.exe"
            | "firefox.exe"
            | "google chrome"
            | "safari"
            | "microsoft edge"
            | "brave browser"
            | "firefox"
            | "arc"
            | "vivaldi"
            | "opera"
    )
}

/// Downscale and encode as JPEG, returned as a data URL.
pub fn encode_jpeg(image: image::RgbaImage) -> Result<(String, u32, u32), String> {
    use base64::Engine;
    let (w, h) = fit_within(image.width(), image.height(), MAX_SIDE);
    let image = if (w, h) != (image.width(), image.height()) {
        image::imageops::resize(&image, w, h, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let rgb = image::DynamicImage::ImageRgba8(image).to_rgb8();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 82)
        .encode(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)
        .map_err(|err| format!("Could not encode the window picture: {err}"))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&jpeg);
    Ok((format!("data:image/jpeg;base64,{b64}"), w, h))
}

#[cfg(target_os = "windows")]
pub use imp::{alive, app_windows, browser_url_of, capture_area, current_target, describe, exists, frame_rect, front_target_skipping, last_target, shoot, start_watch, title, usable_target, window_text};

#[cfg(target_os = "macos")]
pub use crate::macos_win::{
    alive, app_windows, browser_url_of, capture_area, current_target, describe, exists, frame_rect,
    front_target_skipping, last_target, shoot, start_watch, title, usable_target, window_text,
};

// Off Windows/macOS: Linux reads windows through X11 (x11.rs).
#[cfg(target_os = "linux")]
pub fn app_windows() -> Vec<(isize, (i32, i32, i32, i32))> {
    crate::x11::app_windows()
}
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn app_windows() -> Vec<(isize, (i32, i32, i32, i32))> {
    Vec::new()
}
#[cfg(target_os = "linux")]
pub fn alive(_hwnd: isize) -> bool {
    crate::x11::alive(_hwnd)
}
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn alive(_hwnd: isize) -> bool {
    false
}
#[cfg(target_os = "linux")]
pub fn exists(_hwnd: isize) -> bool {
    crate::x11::exists_win(_hwnd)
}
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn exists(_hwnd: isize) -> bool {
    false
}
#[cfg(target_os = "linux")]
pub fn title(_hwnd: isize) -> String {
    crate::x11::title(_hwnd)
}
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn title(_hwnd: isize) -> String {
    String::new()
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn window_text(_hwnd: isize, _max: usize) -> Option<String> {
    None
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn browser_url_of(_hwnd: isize) -> Option<String> {
    None
}

/// v0.9.1: squeeze UI Automation text: trim lines, drop empty runs, cap at `max` characters.
pub fn tidy_text(raw: &str, max: usize) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line);
        out.push('\n');
        if out.len() >= max {
            break;
        }
    }
    if out.len() > max {
        let mut cut = max;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
    }
    out.trim().to_string()
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn start_watch() {}
#[cfg(target_os = "linux")]
pub fn last_target() -> Option<isize> {
    crate::x11::last_target()
}
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn last_target() -> Option<isize> {
    None
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn current_target() -> Option<isize> {
    None
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn shoot(_hwnd: isize) -> Result<WindowShot, String> {
    Err("Window analysis isn't available on this system yet.".into())
}
#[cfg(target_os = "linux")]
pub fn frame_rect(_hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    crate::x11::frame_rect(_hwnd)
}
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn frame_rect(_hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    None
}
#[cfg(target_os = "linux")]
pub fn describe(_hwnd: isize) -> (String, String) {
    crate::x11::describe(_hwnd)
}
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn describe(_hwnd: isize) -> (String, String) {
    (String::new(), String::new())
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn front_target_skipping(_skip: &[&str]) -> Option<isize> {
    None
}

#[cfg(target_os = "linux")]
pub fn usable_target(_hwnd: isize) -> bool {
    crate::x11::usable_target(_hwnd)
}
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub fn usable_target(_hwnd: isize) -> bool {
    false
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn capture_area(_l: i32, _t: i32, _r: i32, _b: i32) -> Result<image::RgbaImage, String> {
    Err("Circle to snip isn't available on this system yet.".into())
}

#[cfg(target_os = "windows")]
mod imp {
    use super::{NO_WINDOW, WindowShot, encode_jpeg, is_browser};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;
    use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SRCCOPY,
        SelectObject,
    };
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    use windows::Win32::UI::WindowsAndMessaging::{
        EVENT_SYSTEM_FOREGROUND, GA_ROOT, GetAncestor, GetClassNameW, GetForegroundWindow, GetMessageW,
        GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, MSG,
        WINEVENT_OUTOFCONTEXT,
    };
    use windows::core::PWSTR;

    /// Last foreground window that isn't Sidekix's. 0 means none yet.
    static LAST: AtomicIsize = AtomicIsize::new(0);
    const PW_RENDERFULLCONTENT: u32 = 2;

    fn hwnd(raw: isize) -> HWND {
        HWND(raw as *mut core::ffi::c_void)
    }

    fn is_ours(window: HWND) -> bool {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        pid == unsafe { GetCurrentProcessId() }
    }

    fn is_shell(window: HWND) -> bool {
        let mut buf = [0u16; 128];
        let len = unsafe { GetClassNameW(window, &mut buf) };
        if len <= 0 {
            return false;
        }
        matches!(
            String::from_utf16_lossy(&buf[..len as usize]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        )
    }

    unsafe extern "system" fn on_foreground(
        _hook: HWINEVENTHOOK,
        _event: u32,
        window: HWND,
        _object: i32,
        _child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if window.0.is_null() || is_ours(window) || is_shell(window) {
            return;
        }
        let root = unsafe { GetAncestor(window, GA_ROOT) };
        let root = if root.0.is_null() { window } else { root };
        LAST.store(root.0 as isize, Ordering::Relaxed);
    }

    /// One thread with a message loop; Windows calls `on_foreground` on it.
    pub fn start_watch() {
        std::thread::spawn(|| unsafe {
            let start = GetForegroundWindow();
            if !start.0.is_null() && !is_ours(start) && !is_shell(start) {
                LAST.store(start.0 as isize, Ordering::Relaxed);
            }
            let hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(on_foreground),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            if hook.0.is_null() {
                eprintln!("Sidekix: foreground hook failed.");
                return;
            }
            // "Offer help": a new dialog box anywhere. Event-driven, like the foreground hook.
            crate::help::install_dialog_hook();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        });
    }

    pub fn last_target() -> Option<isize> {
        let raw = LAST.load(Ordering::Relaxed);
        (raw != 0).then_some(raw)
    }

    /// The window in front right now (the hotkey case); Sidekix itself falls back to the last one.
    pub fn current_target() -> Option<isize> {
        let window = unsafe { GetForegroundWindow() };
        if window.0.is_null() || is_ours(window) || is_shell(window) {
            return last_target();
        }
        Some(window.0 as isize)
    }

    fn usable(window: HWND) -> bool {
        unsafe {
            if !IsWindow(Some(window)).as_bool() || !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
                return false;
            }
            let mut cloaked = 0u32;
            let ok = DwmGetWindowAttribute(
                window,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
            !(ok.is_ok() && cloaked != 0)
        }
    }

    /// The front-most real app window whose process name doesn't contain any of `skip`
    /// (lowercase), walking down the z-order. For other apps asking about "this window":
    /// their own window (a desktop pet, say) is usually the one in front.
    pub fn front_target_skipping(skip: &[&str]) -> Option<isize> {
        use windows::Win32::UI::WindowsAndMessaging::{GW_HWNDNEXT, GWL_EXSTYLE, GetTopWindow, GetWindow, GetWindowLongW, WS_EX_TOOLWINDOW};
        let fits = |window: HWND| {
            if window.0.is_null() || !usable(window) || is_ours(window) || is_shell(window) || title_of(window).is_empty() {
                return false;
            }
            let ex = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
            if ex & WS_EX_TOOLWINDOW.0 != 0 {
                return false;
            }
            let process = process_of(window).to_lowercase();
            !skip.iter().any(|name| process.contains(name))
        };
        let front = unsafe { GetForegroundWindow() };
        if fits(front) {
            return Some(front.0 as isize);
        }
        let mut window = unsafe { GetTopWindow(None) }.ok()?;
        for _ in 0..600 {
            if fits(window) {
                return Some(window.0 as isize);
            }
            window = unsafe { GetWindow(window, GW_HWNDNEXT) }.ok()?;
        }
        None
    }

    pub fn usable_target(raw: isize) -> bool {
        raw != 0 && usable(hwnd(raw)) && !is_ours(hwnd(raw))
    }

    /// The visible frame of a window in physical screen pixels (left, top, right, bottom).
    pub fn frame_rect(raw: isize) -> Option<(i32, i32, i32, i32)> {
        let window = hwnd(raw);
        unsafe {
            let mut outer = RECT::default();
            GetWindowRect(window, &mut outer).ok()?;
            let mut frame = outer;
            let _ = DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut frame as *mut RECT as *mut core::ffi::c_void,
                std::mem::size_of::<RECT>() as u32,
            );
            (frame.right - frame.left >= 8 && frame.bottom - frame.top >= 8)
                .then_some((frame.left, frame.top, frame.right, frame.bottom))
        }
    }

    /// Title and process name, for the checklist and the help bubble.
    pub fn describe(raw: isize) -> (String, String) {
        let window = hwnd(raw);
        (title_of(window), process_of(window))
    }

    /// Pixels of a screen rectangle (physical virtual-screen coordinates), all monitors.
    pub fn capture_area(left: i32, top: i32, right: i32, bottom: i32) -> Result<image::RgbaImage, String> {
        let (w, h) = (right - left, bottom - top);
        if w < 8 || h < 8 || w > 32768 || h > 32768 {
            return Err("That area is too small to capture.".into());
        }
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, HGDIOBJ(bitmap.0));
            let _ = BitBlt(mem, 0, 0, w, h, Some(screen), left, top, SRCCOPY | CAPTUREBLT);
            let pixels = read_bits(mem, bitmap, w, h);
            SelectObject(mem, old);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            let bgra = pixels.ok_or("Could not read the screen.")?;
            let mut image = image::RgbaImage::new(w as u32, h as u32);
            for (dst, src) in image.as_mut().chunks_exact_mut(4).zip(bgra.chunks_exact(4)) {
                dst.copy_from_slice(&[src[2], src[1], src[0], 255]);
            }
            Ok(image)
        }
    }

    fn title_of(window: HWND) -> String {
        let mut buf = [0u16; 512];
        let len = unsafe { GetWindowTextW(window, &mut buf) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize]).trim().to_string()
    }

    fn process_of(window: HWND) -> String {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size) };
        let _ = unsafe { CloseHandle(handle) };
        if ok.is_err() {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        path.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }

    /// Pixels of one window: PrintWindow with full content first, then a copy of its screen area.
    fn capture(window: HWND) -> Result<image::RgbaImage, String> {
        unsafe {
            let mut outer = RECT::default();
            GetWindowRect(window, &mut outer).map_err(|_| NO_WINDOW.to_string())?;
            // The visible frame, without the invisible resize borders Windows 10/11 add.
            let mut frame = outer;
            let _ = DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut frame as *mut RECT as *mut core::ffi::c_void,
                std::mem::size_of::<RECT>() as u32,
            );
            let (ow, oh) = (outer.right - outer.left, outer.bottom - outer.top);
            if ow < 8 || oh < 8 || ow > 16384 || oh > 16384 {
                return Err(NO_WINDOW.into());
            }
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, ow, oh);
            let old = SelectObject(mem, HGDIOBJ(bitmap.0));
            let printed = PrintWindow(window, mem, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
            let mut pixels = read_bits(mem, bitmap, ow, oh);
            if !printed || pixels.as_ref().map(|p| looks_blank(p)).unwrap_or(true) {
                // Fallback: whatever is on screen in that rectangle.
                let _ = BitBlt(mem, 0, 0, ow, oh, Some(screen), outer.left, outer.top, SRCCOPY | CAPTUREBLT);
                pixels = read_bits(mem, bitmap, ow, oh);
            }
            SelectObject(mem, old);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            let bgra = pixels.ok_or("Could not read the window picture.")?;
            let mut full = image::RgbaImage::new(ow as u32, oh as u32);
            for (dst, src) in full.as_mut().chunks_exact_mut(4).zip(bgra.chunks_exact(4)) {
                dst.copy_from_slice(&[src[2], src[1], src[0], 255]);
            }
            // Crop to the visible frame.
            let x = (frame.left - outer.left).clamp(0, ow - 1) as u32;
            let y = (frame.top - outer.top).clamp(0, oh - 1) as u32;
            let w = ((frame.right - frame.left).max(1) as u32).min(ow as u32 - x);
            let h = ((frame.bottom - frame.top).max(1) as u32).min(oh as u32 - y);
            Ok(image::imageops::crop_imm(&full, x, y, w, h).to_image())
        }
    }

    unsafe fn read_bits(mem: HDC, bitmap: HBITMAP, w: i32, h: i32) -> Option<Vec<u8>> {
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = unsafe {
            GetDIBits(mem, bitmap, 0, h as u32, Some(buf.as_mut_ptr() as *mut core::ffi::c_void), &mut info, DIB_RGB_COLORS)
        };
        (lines == h).then_some(buf)
    }

    /// PrintWindow can "succeed" with an all-black picture for some apps.
    fn looks_blank(bgra: &[u8]) -> bool {
        bgra.chunks_exact(4).step_by(97).all(|p| p[0] < 4 && p[1] < 4 && p[2] < 4)
    }

    /// Address-bar text through UI Automation, on its own thread with a deadline.
    fn browser_url(raw: isize) -> Option<String> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_url(raw));
        });
        rx.recv_timeout(Duration::from_millis(1500)).ok().flatten()
    }

    fn read_url(raw: isize) -> Option<String> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationValuePattern, TreeScope_Descendants, UIA_ControlTypePropertyId,
            UIA_EditControlTypeId, UIA_ValuePatternId,
        };
        use windows::Win32::System::Variant::VARIANT;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let root = uia.ElementFromHandle(hwnd(raw)).ok()?;
            let condition = uia
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_EditControlTypeId.0))
                .ok()?;
            let edit = root.FindFirst(TreeScope_Descendants, &condition).ok()?;
            let pattern: IUIAutomationValuePattern = edit.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
            let value = pattern.CurrentValue().ok()?.to_string();
            let value = value.trim().to_string();
            (!value.is_empty() && value.len() < 2048).then_some(value)
        }
    }

    // ---- v0.9.1 snap to window -------------------------------------------------------------

    /// Real app windows in z-order (front first) with their visible frames.
    pub fn app_windows() -> Vec<(isize, (i32, i32, i32, i32))> {
        use windows::Win32::UI::WindowsAndMessaging::{GW_HWNDNEXT, GWL_EXSTYLE, GetTopWindow, GetWindow, GetWindowLongW, WS_EX_TOOLWINDOW};
        let mut out = Vec::new();
        let Ok(mut window) = (unsafe { GetTopWindow(None) }) else { return out };
        for _ in 0..800 {
            if !window.0.is_null() && usable(window) && !is_ours(window) && !is_shell(window) && !title_of(window).is_empty() {
                let ex = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
                if ex & WS_EX_TOOLWINDOW.0 == 0 {
                    if let Some(rect) = frame_rect(window.0 as isize) {
                        out.push((window.0 as isize, rect));
                    }
                }
            }
            match unsafe { GetWindow(window, GW_HWNDNEXT) } {
                Ok(next) if !next.0.is_null() => window = next,
                _ => break,
            }
        }
        out
    }

    /// Visible, not minimized, not cloaked.
    pub fn alive(raw: isize) -> bool {
        raw != 0 && usable(hwnd(raw))
    }

    /// The window still exists (it may be minimized).
    pub fn exists(raw: isize) -> bool {
        raw != 0 && unsafe { IsWindow(Some(hwnd(raw))).as_bool() }
    }

    pub fn title(raw: isize) -> String {
        title_of(hwnd(raw))
    }

    pub fn browser_url_of(raw: isize) -> Option<String> {
        if is_browser(&process_of(hwnd(raw))) { browser_url(raw) } else { None }
    }

    /// The window's text through UI Automation (a document's TextPattern first, then the names
    /// of its text elements), on its own thread with a deadline.
    pub fn window_text(raw: isize, max: usize) -> Option<String> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_text(raw, max));
        });
        rx.recv_timeout(Duration::from_millis(3500)).ok().flatten()
    }

    fn read_text(raw: isize, max: usize) -> Option<String> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::System::Variant::VARIANT;
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationTextPattern, TreeScope_Descendants, UIA_ControlTypePropertyId,
            UIA_DocumentControlTypeId, UIA_TextControlTypeId, UIA_TextPatternId,
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let root = uia.ElementFromHandle(hwnd(raw)).ok()?;
            let mut best = String::new();
            if let Ok(cond) = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DocumentControlTypeId.0)) {
                if let Ok(docs) = root.FindAll(TreeScope_Descendants, &cond) {
                    let n = docs.Length().unwrap_or(0);
                    for i in 0..n.min(8) {
                        let Ok(doc) = docs.GetElement(i) else { continue };
                        let Ok(pattern) = doc.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) else { continue };
                        let Ok(range) = pattern.DocumentRange() else { continue };
                        if let Ok(text) = range.GetText(max as i32) {
                            let text = text.to_string();
                            if text.trim().len() > best.trim().len() {
                                best = text;
                            }
                        }
                    }
                }
            }
            if best.trim().len() < 200 {
                // Fallback: the names of the window's text elements, in tree order.
                if let Ok(cond) = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TextControlTypeId.0)) {
                    if let Ok(items) = root.FindAll(TreeScope_Descendants, &cond) {
                        let n = items.Length().unwrap_or(0);
                        let mut joined = String::new();
                        for i in 0..n.min(4000) {
                            let Ok(item) = items.GetElement(i) else { continue };
                            let Ok(name) = item.CurrentName() else { continue };
                            let name = name.to_string();
                            let name = name.trim();
                            if name.is_empty() {
                                continue;
                            }
                            joined.push_str(name);
                            joined.push('\n');
                            if joined.len() > max {
                                break;
                            }
                        }
                        if joined.trim().len() > best.trim().len() {
                            best = joined;
                        }
                    }
                }
            }
            let text = super::tidy_text(&best, max);
            (!text.is_empty()).then_some(text)
        }
    }

    pub fn shoot(raw: isize) -> Result<WindowShot, String> {
        let window = hwnd(raw);
        if raw == 0 || !usable(window) || is_ours(window) {
            return Err(NO_WINDOW.into());
        }
        let title = title_of(window);
        let process = process_of(window);
        let picture = capture(window)?;
        let url = if is_browser(&process) { browser_url(raw) } else { None };
        let (data_url, width, height) = encode_jpeg(picture)?;
        Ok(WindowShot { data_url, title, process, url, width, height })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_small_windows_and_shrinks_big_ones() {
        assert_eq!(fit_within(800, 600, 1600), (800, 600));
        assert_eq!(fit_within(2560, 1080, 1600), (1600, 675));
        assert_eq!(fit_within(1080, 2560, 1600), (675, 1600));
    }

    #[test]
    fn knows_the_browsers() {
        assert!(is_browser("chrome.exe"));
        assert!(is_browser("MSEDGE.EXE"));
        assert!(!is_browser("notepad.exe"));
    }

    #[test]
    fn encodes_a_jpeg_data_url() {
        let picture = image::RgbaImage::from_pixel(3200, 100, image::Rgba([10, 20, 30, 255]));
        let (url, w, h) = encode_jpeg(picture).unwrap();
        assert!(url.starts_with("data:image/jpeg;base64,"));
        assert_eq!((w, h), (1600, 50));
    }
}
