//! "Act on highlighted text": press the hotkey, Sidekix copies whatever is highlighted in the app
//! in front (a simulated Ctrl+C), reads it, then puts the old clipboard back.
//!
//! The hotkey itself (Ctrl+Alt+E by default) is still held when the handler runs, so Sidekix
//! waits until the modifier keys are up before it sends Ctrl+C. If the clipboard doesn't
//! change within a moment, nothing was highlighted and the old clipboard is left alone.

use tauri::AppHandle;

/// Highlighted text in the app in front, or `None` when nothing was highlighted.
#[cfg(windows)]
pub fn copy(app: &AppHandle) -> Result<Option<String>, String> {
    use tauri::Manager;
    let owner = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .map(|hwnd| hwnd.0 as isize)
        .unwrap_or(0);
    win::copy_selection(owner)
}

#[cfg(not(windows))]
pub fn copy(_app: &AppHandle) -> Result<Option<String>, String> {
    Err("Highlighted text capture only works on Windows.".into())
}

/// The page asks for the same thing (palette, menu). Async so it never blocks the UI thread.
#[tauri::command]
pub async fn copy_selection(app: AppHandle) -> Result<Option<String>, String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || copy(&app))
        .await
        .map_err(|err| err.to_string())?
}

#[cfg(windows)]
mod win {
    use std::thread;
    use std::time::{Duration, Instant};

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const VK_CONTROL: u16 = 0x11;
    const VK_C: u16 = 0x43;
    /// Total bytes of the old clipboard we are willing to hold and put back.
    const MAX_SAVED: usize = 48 * 1024 * 1024;

    #[repr(C)]
    struct KeybdInput {
        vk: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra: usize,
    }

    /// INPUT is 40 bytes on 64-bit Windows: the type, padding, then the keyboard record
    /// (8-aligned), padded out to the size of the mouse record.
    #[repr(C)]
    struct Input {
        kind: u32,
        key: KeybdInput,
        _tail: [u8; 8],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        unsafe fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
        unsafe fn GetAsyncKeyState(vkey: i32) -> i16;
        unsafe fn OpenClipboard(owner: isize) -> i32;
        unsafe fn CloseClipboard() -> i32;
        unsafe fn EmptyClipboard() -> i32;
        unsafe fn GetClipboardData(format: u32) -> isize;
        unsafe fn SetClipboardData(format: u32, mem: isize) -> isize;
        unsafe fn EnumClipboardFormats(format: u32) -> u32;
        unsafe fn GetClipboardSequenceNumber() -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        unsafe fn GlobalAlloc(flags: u32, bytes: usize) -> isize;
        unsafe fn GlobalLock(mem: isize) -> *mut u8;
        unsafe fn GlobalUnlock(mem: isize) -> i32;
        unsafe fn GlobalSize(mem: isize) -> usize;
        unsafe fn GlobalFree(mem: isize) -> isize;
    }

    fn key(vk: u16, up: bool) -> Input {
        Input {
            kind: INPUT_KEYBOARD,
            key: KeybdInput { vk, scan: 0, flags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, extra: 0 },
            _tail: [0; 8],
        }
    }

    fn down(vk: i32) -> bool {
        unsafe { GetAsyncKeyState(vk) < 0 }
    }

    /// Ctrl, Alt, Shift and Win all up, or give up after a second.
    fn wait_for_modifiers_up() {
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(1200) {
            if !(down(0x10) || down(0x11) || down(0x12) || down(0x5B) || down(0x5C)) {
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        // Let the target app see the key-ups before our Ctrl+C.
        thread::sleep(Duration::from_millis(30));
    }

    fn open(owner: isize) -> bool {
        for _ in 0..25 {
            if unsafe { OpenClipboard(owner) } != 0 {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// Only formats whose data is a plain global-memory block can be copied byte for byte.
    fn savable(format: u32) -> bool {
        matches!(format, 1 | 7 | 8 | 13 | 15 | 16 | 17) || format >= 0xC000
    }

    /// Every savable format on the clipboard right now. The clipboard must be open.
    fn snapshot() -> Vec<(u32, Vec<u8>)> {
        let mut saved = Vec::new();
        let mut total = 0usize;
        let mut format = 0u32;
        loop {
            format = unsafe { EnumClipboardFormats(format) };
            if format == 0 {
                break;
            }
            if !savable(format) {
                continue;
            }
            let mem = unsafe { GetClipboardData(format) };
            if mem == 0 {
                continue;
            }
            let size = unsafe { GlobalSize(mem) };
            if size == 0 || total + size > MAX_SAVED {
                continue;
            }
            let ptr = unsafe { GlobalLock(mem) };
            if ptr.is_null() {
                continue;
            }
            let bytes = unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec();
            unsafe { GlobalUnlock(mem) };
            total += size;
            saved.push((format, bytes));
        }
        saved
    }

    /// Put the saved formats back. The clipboard must be open and owned by our window.
    fn put_back(saved: &[(u32, Vec<u8>)]) {
        unsafe { EmptyClipboard() };
        for (format, bytes) in saved {
            let mem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
            if mem == 0 {
                continue;
            }
            let ptr = unsafe { GlobalLock(mem) };
            if ptr.is_null() {
                unsafe { GlobalFree(mem) };
                continue;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
                GlobalUnlock(mem);
            }
            if unsafe { SetClipboardData(*format, mem) } == 0 {
                unsafe { GlobalFree(mem) };
            }
        }
    }

    /// The clipboard's text, or None. The clipboard must be open.
    fn read_text() -> Option<String> {
        let mem = unsafe { GetClipboardData(CF_UNICODETEXT) };
        if mem == 0 {
            return None;
        }
        let size = unsafe { GlobalSize(mem) };
        let ptr = unsafe { GlobalLock(mem) };
        if ptr.is_null() {
            return None;
        }
        let units = size / 2;
        let wide = unsafe { std::slice::from_raw_parts(ptr as *const u16, units) };
        let end = wide.iter().position(|&unit| unit == 0).unwrap_or(units);
        let text = String::from_utf16_lossy(&wide[..end]);
        unsafe { GlobalUnlock(mem) };
        Some(text)
    }

    pub fn copy_selection(owner: isize) -> Result<Option<String>, String> {
        wait_for_modifiers_up();

        if !open(owner) {
            return Err("The clipboard is busy. Try again.".into());
        }
        let saved = snapshot();
        let before = unsafe { GetClipboardSequenceNumber() };
        unsafe { CloseClipboard() };

        let keys = [key(VK_CONTROL, false), key(VK_C, false), key(VK_C, true), key(VK_CONTROL, true)];
        let sent = unsafe { SendInput(keys.len() as u32, keys.as_ptr(), std::mem::size_of::<Input>() as i32) };
        if sent != keys.len() as u32 {
            return Err("Windows didn't let Sidekix send Ctrl+C to that app.".into());
        }

        // The copy lands within a few milliseconds when something is highlighted.
        let started = Instant::now();
        let mut changed = false;
        while started.elapsed() < Duration::from_millis(700) {
            if unsafe { GetClipboardSequenceNumber() } != before {
                changed = true;
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        if !changed {
            return Ok(None);
        }
        // Give the app a moment to finish writing every format.
        thread::sleep(Duration::from_millis(40));

        if !open(owner) {
            return Err("The clipboard is busy. Try again.".into());
        }
        let text = read_text();
        put_back(&saved);
        unsafe { CloseClipboard() };
        Ok(text.filter(|text| !text.trim().is_empty()))
    }
}
