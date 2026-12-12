//! Notices when a game (or any other app) covers a whole monitor.
//!
//! Windows only. A borderless fullscreen window is the same size as its
//! monitor. A normal maximized window stops above the taskbar, so it does
//! not count, and the desktop window is ignored by its class name.
//!
//! On Linux this always returns false. `cargo check` on Linux still runs
//! the rectangle test below.

use tauri::WebviewWindow;

/// Pixel rectangle in the same coordinates Windows uses for windows and monitors.
///
/// On Linux the Win32 caller is not compiled, so this type is only used by tests.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// True when `window` covers `monitor`, allowing a few pixels of slack.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn covers_monitor(window: PxRect, monitor: PxRect) -> bool {
    window.left <= monitor.left.saturating_add(8)
        && window.top <= monitor.top.saturating_add(8)
        && window.right >= monitor.right.saturating_sub(8)
        && window.bottom >= monitor.bottom.saturating_sub(8)
}

pub fn other_app_is_fullscreen(window: &WebviewWindow) -> bool {
    #[cfg(target_os = "windows")]
    {
        return windows_impl::other_app_is_fullscreen(window);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
        false
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::{PxRect, covers_monitor};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use tauri::WebviewWindow;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, IsIconic, IsWindowVisible,
    };

    pub fn other_app_is_fullscreen(window: &WebviewWindow) -> bool {
        let Some(ours) = our_hwnd(window) else {
            return false;
        };
        // Read-only queries. The handles come from Windows itself, or from
        // our own window, and we never change them.
        unsafe { foreground_covers_its_monitor(ours) }
    }

    fn our_hwnd(window: &WebviewWindow) -> Option<isize> {
        let handle = window.window_handle().ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
            _ => None,
        }
    }

    /// Edition 2024 does not treat the body of an `unsafe fn` as unsafe,
    /// so the Win32 calls sit in an explicit block.
    unsafe fn foreground_covers_its_monitor(ours: isize) -> bool {
        unsafe {
            let foreground = GetForegroundWindow();
            if foreground.0.is_null() || foreground.0 as isize == ours {
                return false;
            }
            if !IsWindowVisible(foreground).as_bool() || IsIconic(foreground).as_bool() {
                return false;
            }
            if is_desktop_or_taskbar(foreground) {
                return false;
            }
            let mut window_rect = RECT::default();
            if GetWindowRect(foreground, &mut window_rect).is_err() {
                return false;
            }
            let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
            if monitor.0.is_null() {
                return false;
            }
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return false;
            }
            covers_monitor(rect_from(window_rect), rect_from(info.rcMonitor))
        }
    }

    unsafe fn is_desktop_or_taskbar(hwnd: HWND) -> bool {
        unsafe {
            let mut buf = [0u16; 256];
            let len = GetClassNameW(hwnd, &mut buf);
            if len <= 0 {
                return false;
            }
            let class = String::from_utf16_lossy(&buf[..len as usize]);
            matches!(
                class.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            )
        }
    }

    fn rect_from(rect: RECT) -> PxRect {
        PxRect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_borderless_game_covers_the_monitor() {
        let monitor = PxRect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1080,
        };
        let game = monitor;
        assert!(covers_monitor(game, monitor));
    }

    #[test]
    fn a_maximized_window_leaves_the_taskbar_alone() {
        let monitor = PxRect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1080,
        };
        // Work area ends about 40px above the bottom, where the taskbar is.
        let maximized = PxRect {
            left: -2,
            top: -2,
            right: 2562,
            bottom: 1040,
        };
        assert!(!covers_monitor(maximized, monitor));
    }
}
