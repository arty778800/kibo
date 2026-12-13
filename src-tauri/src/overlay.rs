//! Click-through glow overlays drawn natively: the teal outline around the window that is
//! about to be analyzed, and the stroke for "circle to snip".
//!
//! One thread owns both windows and runs a message loop. It sleeps in GetMessage until a
//! command arrives, so it costs nothing at idle. The windows are layered, transparent to
//! the mouse, topmost, never activated and kept off the taskbar. Fades use a short timer
//! that only runs during the fade, and are skipped when Windows animations are off.

/// Rectangle in physical screen pixels: left, top, right, bottom.
pub type Rect = (i32, i32, i32, i32);

/// Glow drawn outside the window frame, in pixels.
pub const MARGIN: i32 = 18;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Cmd {
    OutlineShow(Rect),
    OutlineHide,
    StrokeBegin,
    StrokePoint(i32, i32),
    StrokeEnd,
}

/// Teal, premultiplied BGRA for a given alpha (0..1).
fn teal(alpha: f32) -> [u8; 4] {
    let a = alpha.clamp(0.0, 1.0);
    [(200.0 * a) as u8, (224.0 * a) as u8, (62.0 * a) as u8, (255.0 * a) as u8]
}

/// Brighter core for the stroke and the outline line.
fn mint(alpha: f32) -> [u8; 4] {
    let a = alpha.clamp(0.0, 1.0);
    [(246.0 * a) as u8, (255.0 * a) as u8, (200.0 * a) as u8, (255.0 * a) as u8]
}

/// Keep the stronger of two premultiplied pixels (by alpha).
fn put(px: &mut [u8], color: [u8; 4]) {
    if color[3] > px[3] {
        px.copy_from_slice(&color);
    }
}

/// Signed distance from a pixel center to a rounded rectangle (negative inside).
fn rounded_rect_sd(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (x - cx).abs() - (hw - r);
    let qy = (y - cy).abs() - (hh - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// Paint the outline into a w*h BGRA buffer: a crisp line on the frame, a soft glow outside
/// and a faint one inside. Only the band near the frame is touched.
pub fn paint_outline(buf: &mut [u8], w: i32, h: i32, margin: i32) {
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (hw, hh) = ((w - 2 * margin) as f32 / 2.0, (h - 2 * margin) as f32 / 2.0);
    let band = margin;
    let pixel = |buf: &mut [u8], x: i32, y: i32| {
        let sd = rounded_rect_sd(x as f32 + 0.5, y as f32 + 0.5, cx, cy, hw, hh, 9.0);
        let color = if sd.abs() <= 1.2 {
            mint(0.95)
        } else if sd > 0.0 {
            teal(0.55 * (-(sd - 1.2) / 5.5).exp())
        } else {
            teal(0.28 * ((sd + 1.2) / 3.0).exp())
        };
        if color[3] > 2 {
            let i = ((y * w + x) * 4) as usize;
            put(&mut buf[i..i + 4], color);
        }
    };
    for y in 0..h {
        let inner_row = y >= 2 * band && y < h - 2 * band;
        if inner_row {
            for x in (0..(2 * band).min(w)).chain((w - 2 * band).max(0)..w) {
                pixel(buf, x, y);
            }
        } else {
            for x in 0..w {
                pixel(buf, x, y);
            }
        }
    }
}

/// Stamp one stroke segment (from a to b) into a w*h buffer. Returns the touched box.
pub fn paint_segment(buf: &mut [u8], w: i32, h: i32, a: (f32, f32), b: (f32, f32)) -> Rect {
    const CORE: f32 = 2.6;
    const GLOW: f32 = 11.0;
    let left = (a.0.min(b.0) - GLOW).floor().max(0.0) as i32;
    let top = (a.1.min(b.1) - GLOW).floor().max(0.0) as i32;
    let right = (a.0.max(b.0) + GLOW).ceil().min(w as f32) as i32;
    let bottom = (a.1.max(b.1) + GLOW).ceil().min(h as f32) as i32;
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = (dx * dx + dy * dy).max(1e-6);
    for y in top..bottom {
        for x in left..right {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0);
            let (qx, qy) = (a.0 + t * dx - px, a.1 + t * dy - py);
            let d = (qx * qx + qy * qy).sqrt();
            let color = if d <= CORE {
                mint(0.97)
            } else if d < GLOW {
                let k = 1.0 - (d - CORE) / (GLOW - CORE);
                teal(0.6 * k * k)
            } else {
                continue;
            };
            let i = ((y * w + x) * 4) as usize;
            put(&mut buf[i..i + 4], color);
        }
    }
    (left, top, right, bottom)
}

#[cfg(windows)]
pub use imp::{outline_hide, outline_show, outline_visible, stroke_begin, stroke_end, stroke_point};

#[cfg(not(windows))]
pub fn outline_show(_rect: Rect) {}
#[cfg(not(windows))]
pub fn outline_hide() {}
#[cfg(not(windows))]
pub fn outline_visible() -> Option<Rect> {
    None
}
#[cfg(not(windows))]
pub fn stroke_begin() {}
#[cfg(not(windows))]
pub fn stroke_point(_x: i32, _y: i32) {}
#[cfg(not(windows))]
pub fn stroke_end() {}

#[cfg(windows)]
mod imp {
    use super::{Cmd, MARGIN, Rect, paint_outline, paint_segment};
    use std::collections::VecDeque;
    use std::sync::{Mutex, OnceLock};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
        CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC,
        SelectObject,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics,
        HTTRANSPARENT, KillTimer, MSG, PostThreadMessageW, RegisterClassExW, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SPI_GETCLIENTAREAANIMATION, SW_SHOWNOACTIVATE,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, PM_NOREMOVE, PeekMessageW, SetTimer, ShowWindow, SystemParametersInfoW, TranslateMessage,
        ULW_ALPHA, UpdateLayeredWindow, WM_APP, WM_NCHITTEST, WM_TIMER, WM_USER, WNDCLASSEXW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };
    use windows::core::w;

    const WAKE: u32 = WM_APP + 41;
    const FADE_TIMER: usize = 1;
    const FLUSH_TIMER: usize = 2;
    const FADE_STEP: u8 = 34; // about 130 ms from 0 to 255 at 16 ms per tick

    static QUEUE: Mutex<VecDeque<Cmd>> = Mutex::new(VecDeque::new());
    static THREAD: OnceLock<u32> = OnceLock::new();
    static SHOWN: Mutex<Option<Rect>> = Mutex::new(None);

    fn send(cmd: Cmd) {
        let thread = *THREAD.get_or_init(start);
        QUEUE.lock().expect("overlay").push_back(cmd);
        unsafe {
            let _ = PostThreadMessageW(thread, WAKE, WPARAM(0), LPARAM(0));
        }
    }

    pub fn outline_show(rect: Rect) {
        *SHOWN.lock().expect("overlay") = Some(rect);
        send(Cmd::OutlineShow(rect));
    }
    pub fn outline_hide() {
        *SHOWN.lock().expect("overlay") = None;
        send(Cmd::OutlineHide);
    }
    pub fn outline_visible() -> Option<Rect> {
        *SHOWN.lock().expect("overlay")
    }
    pub fn stroke_begin() {
        send(Cmd::StrokeBegin);
    }
    pub fn stroke_point(x: i32, y: i32) {
        send(Cmd::StrokePoint(x, y));
    }
    pub fn stroke_end() {
        send(Cmd::StrokeEnd);
    }

    /// A layered window plus the DIB it shows.
    struct Surface {
        hwnd: HWND,
        dc: HDC,
        bitmap: HBITMAP,
        old: HGDIOBJ,
        bits: *mut u8,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        alpha: u8,
        target: u8,
    }

    impl Surface {
        fn pixels(&mut self) -> &mut [u8] {
            unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) }
        }

        fn present(&self, full: bool) {
            unsafe {
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: self.alpha,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                if full {
                    let screen = GetDC(None);
                    let pos = POINT { x: self.x, y: self.y };
                    let size = SIZE { cx: self.w, cy: self.h };
                    let src = POINT { x: 0, y: 0 };
                    let _ = UpdateLayeredWindow(
                        self.hwnd,
                        Some(screen),
                        Some(&pos),
                        Some(&size),
                        Some(self.dc),
                        Some(&src),
                        COLORREF(0),
                        Some(&blend),
                        ULW_ALPHA,
                    );
                    ReleaseDC(None, screen);
                } else {
                    let _ = UpdateLayeredWindow(self.hwnd, None, None, None, None, None, COLORREF(0), Some(&blend), ULW_ALPHA);
                }
            }
        }

        fn destroy(self) {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
                SelectObject(self.dc, self.old);
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
                let _ = DeleteDC(self.dc);
            }
        }
    }

    fn animations_on() -> bool {
        let mut on = windows::core::BOOL(1);
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some(&mut on as *mut _ as *mut core::ffi::c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        on.as_bool()
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_NCHITTEST {
            return LRESULT(HTTRANSPARENT as isize);
        }
        if msg == WM_TIMER {
            STATE.with(|state| state.borrow_mut().on_timer(hwnd, wparam.0));
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn surface(x: i32, y: i32, w: i32, h: i32) -> Option<Surface> {
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("SidekixGlowOverlay"),
                w!("Sidekix overlay"),
                WS_POPUP,
                x,
                y,
                w,
                h,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            ReleaseDC(None, screen);
            let info = BITMAPINFO {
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
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                let _ = DestroyWindow(hwnd);
                return None;
            };
            let old = SelectObject(dc, HGDIOBJ(bitmap.0));
            std::ptr::write_bytes(bits as *mut u8, 0, (w * h * 4) as usize);
            Some(Surface { hwnd, dc, bitmap, old, bits: bits as *mut u8, x, y, w, h, alpha: 0, target: 0 })
        }
    }

    #[derive(Default)]
    struct State {
        outline: Option<Surface>,
        stroke: Option<Surface>,
        last: Option<(f32, f32)>,
        dirty: bool,
        fade: bool,
    }

    thread_local! {
        static STATE: std::cell::RefCell<State> = std::cell::RefCell::new(State::default());
    }

    impl State {
        fn run(&mut self, cmd: Cmd) {
            match cmd {
                Cmd::OutlineShow(rect) => {
                    if let Some(old) = self.outline.take() {
                        old.destroy();
                    }
                    let (l, t, r, b) = rect;
                    let (x, y, w, h) = (l - MARGIN, t - MARGIN, r - l + 2 * MARGIN, b - t + 2 * MARGIN);
                    let Some(mut s) = surface(x, y, w, h) else { return };
                    let (sw, sh) = (s.w, s.h);
                    paint_outline(s.pixels(), sw, sh, MARGIN);
                    let fade = self.fade;
                    s.alpha = if fade { 0 } else { 255 };
                    s.target = 255;
                    s.present(true);
                    unsafe {
                        let _ = ShowWindow(s.hwnd, SW_SHOWNOACTIVATE);
                        if fade {
                            SetTimer(Some(s.hwnd), FADE_TIMER, 16, None);
                        }
                    }
                    self.outline = Some(s);
                }
                Cmd::OutlineHide => {
                    let fade = self.fade;
                    if let Some(s) = self.outline.as_mut() {
                        s.target = 0;
                        if fade && s.alpha > 0 {
                            unsafe {
                                SetTimer(Some(s.hwnd), FADE_TIMER, 16, None);
                            }
                        } else if let Some(s) = self.outline.take() {
                            s.destroy();
                        }
                    }
                }
                Cmd::StrokeBegin => {
                    if let Some(old) = self.stroke.take() {
                        old.destroy();
                    }
                    let (x, y, w, h) = unsafe {
                        (
                            GetSystemMetrics(SM_XVIRTUALSCREEN),
                            GetSystemMetrics(SM_YVIRTUALSCREEN),
                            GetSystemMetrics(SM_CXVIRTUALSCREEN),
                            GetSystemMetrics(SM_CYVIRTUALSCREEN),
                        )
                    };
                    let Some(mut s) = surface(x, y, w.max(1), h.max(1)) else { return };
                    s.alpha = 255;
                    s.target = 255;
                    s.present(true);
                    unsafe {
                        let _ = ShowWindow(s.hwnd, SW_SHOWNOACTIVATE);
                        SetTimer(Some(s.hwnd), FLUSH_TIMER, 16, None);
                    }
                    self.stroke = Some(s);
                    self.last = None;
                    self.dirty = false;
                }
                Cmd::StrokePoint(px, py) => {
                    let Some(s) = self.stroke.as_mut() else { return };
                    let p = ((px - s.x) as f32, (py - s.y) as f32);
                    let a = self.last.unwrap_or(p);
                    let (sw, sh) = (s.w, s.h);
                    paint_segment(s.pixels(), sw, sh, a, p);
                    self.last = Some(p);
                    self.dirty = true;
                }
                Cmd::StrokeEnd => {
                    if let Some(s) = self.stroke.take() {
                        unsafe {
                            let _ = KillTimer(Some(s.hwnd), FLUSH_TIMER);
                        }
                        s.destroy();
                    }
                    self.last = None;
                    self.dirty = false;
                }
            }
        }

        fn on_timer(&mut self, hwnd: HWND, id: usize) {
            if id == FLUSH_TIMER {
                if let Some(s) = self.stroke.as_ref() {
                    if s.hwnd == hwnd && self.dirty {
                        s.present(true);
                        self.dirty = false;
                    }
                }
                return;
            }
            let mut finished = false;
            if let Some(s) = self.outline.as_mut() {
                if s.hwnd != hwnd {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), id);
                    }
                    return;
                }
                if s.alpha < s.target {
                    s.alpha = s.alpha.saturating_add(FADE_STEP).min(s.target);
                } else if s.alpha > s.target {
                    s.alpha = s.alpha.saturating_sub(FADE_STEP).max(s.target);
                }
                s.present(false);
                if s.alpha == s.target {
                    unsafe {
                        let _ = KillTimer(Some(s.hwnd), FADE_TIMER);
                    }
                    finished = s.target == 0;
                }
            } else {
                unsafe {
                    let _ = KillTimer(Some(hwnd), id);
                }
            }
            if finished {
                if let Some(s) = self.outline.take() {
                    s.destroy();
                }
            }
        }
    }

    fn start() -> u32 {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                lpszClassName: w!("SidekixGlowOverlay"),
                ..Default::default()
            };
            RegisterClassExW(&class);
            // Create this thread's message queue before anyone posts to it.
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
            let _ = tx.send(GetCurrentThreadId());
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.hwnd.0.is_null() && msg.message == WAKE {
                    let fade = animations_on();
                    loop {
                        let next = QUEUE.lock().expect("overlay").pop_front();
                        let Some(cmd) = next else { break };
                        STATE.with(|state| {
                            let mut state = state.borrow_mut();
                            state.fade = fade;
                            state.run(cmd);
                        });
                    }
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
        rx.recv().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_is_bright_on_the_frame_and_clear_inside() {
        let (w, h, m) = (200, 120, MARGIN);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        paint_outline(&mut buf, w, h, m);
        let at = |x: i32, y: i32| buf[((y * w + x) * 4 + 3) as usize];
        assert!(at(w / 2, m) > 200, "frame line");
        assert_eq!(at(w / 2, h / 2), 0, "center untouched");
        assert!(at(w / 2, m - 6) > 0 && at(w / 2, m - 6) < at(w / 2, m), "glow fades outward");
    }

    #[test]
    fn segment_paints_along_the_line() {
        let (w, h) = (100, 100);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let rect = paint_segment(&mut buf, w, h, (10.0, 50.0), (90.0, 50.0));
        assert_eq!(buf[((50 * w + 50) * 4 + 3) as usize], (255.0f32 * 0.97) as u8);
        assert_eq!(buf[((10 * w + 50) * 4 + 3) as usize], 0);
        assert!(rect.0 <= 10 && rect.2 >= 90);
    }
}
