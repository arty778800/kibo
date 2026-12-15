//! v0.9.5 Linux: window melding and stacking on X11, best effort, through EWMH properties.
//! Windows are X11 window ids. Wayland doesn't let apps list or move other apps' windows, so
//! melding is reported as unsupported there (see platform_caps in lib.rs).

#![cfg(target_os = "linux")]

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, StackMode, Window,
};
use x11rb::rust_connection::RustConnection;

struct X {
    conn: RustConnection,
    root: Window,
}

static X11: OnceLock<Option<X>> = OnceLock::new();

fn x() -> Option<&'static X> {
    X11.get_or_init(|| {
        if std::env::var_os("DISPLAY").is_none() {
            return None;
        }
        let wayland = std::env::var("XDG_SESSION_TYPE").map(|v| v.eq_ignore_ascii_case("wayland")).unwrap_or(false);
        if wayland {
            return None;
        }
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        Some(X { conn, root })
    })
    .as_ref()
}

/// An X11 session Sidekix can talk to.
pub fn available() -> bool {
    x().is_some()
}

fn atom(name: &str) -> Option<Atom> {
    let x = x()?;
    Some(x.conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom)
}

fn prop32(window: Window, name: &str, kind: AtomEnum) -> Option<Vec<u32>> {
    let x = x()?;
    let a = atom(name)?;
    let reply = x.conn.get_property(false, window, a, kind, 0, 4096).ok()?.reply().ok()?;
    reply.value32().map(|v| v.collect())
}

fn prop_atom_has(window: Window, name: &str, value: &str) -> bool {
    let Some(want) = atom(value) else { return false };
    prop32(window, name, AtomEnum::ATOM).map(|v| v.contains(&want)).unwrap_or(false)
}

fn exists(window: Window) -> bool {
    x().and_then(|x| x.conn.get_window_attributes(window).ok()?.reply().ok()).is_some()
}

fn viewable(window: Window) -> bool {
    x().and_then(|x| x.conn.get_window_attributes(window).ok()?.reply().ok())
        .map(|a| a.map_state == x11rb::protocol::xproto::MapState::VIEWABLE)
        .unwrap_or(false)
}

fn pid_of(window: Window) -> Option<u32> {
    prop32(window, "_NET_WM_PID", AtomEnum::CARDINAL)?.first().copied()
}

fn is_ours(window: Window) -> bool {
    pid_of(window) == Some(std::process::id())
}

fn title_of(window: Window) -> String {
    let Some(x) = x() else { return String::new() };
    if let Some(a) = atom("_NET_WM_NAME") {
        if let Ok(cookie) = x.conn.get_property(false, window, a, AtomEnum::ANY, 0, 1024) {
            if let Ok(reply) = cookie.reply() {
                if !reply.value.is_empty() {
                    return String::from_utf8_lossy(&reply.value).trim().to_string();
                }
            }
        }
    }
    if let Ok(cookie) = x.conn.get_property(false, window, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 1024) {
        if let Ok(reply) = cookie.reply() {
            return String::from_utf8_lossy(&reply.value).trim().to_string();
        }
    }
    String::new()
}

/// The top-level ancestor (window managers reparent clients into a frame).
fn top_level(mut win: Window) -> Window {
    let Some(x) = x() else { return win };
    for _ in 0..8 {
        let Ok(t) = x.conn.query_tree(win).map_err(|_| ()).and_then(|c| c.reply().map_err(|_| ())) else { break };
        if t.parent == x.root || t.parent == 0 {
            break;
        }
        win = t.parent;
    }
    win
}

fn frame_extents(window: Window) -> (i32, i32, i32, i32) {
    match prop32(window, "_NET_FRAME_EXTENTS", AtomEnum::CARDINAL) {
        Some(f) if f.len() >= 4 => (f[0] as i32, f[1] as i32, f[2] as i32, f[3] as i32),
        _ => (0, 0, 0, 0),
    }
}

/// Outer rect on screen, including the window manager's frame.
fn outer(window: Window) -> Option<(i32, i32, i32, i32)> {
    let x = x()?;
    let g = x.conn.get_geometry(window).ok()?.reply().ok()?;
    let t = x.conn.translate_coordinates(window, x.root, 0, 0).ok()?.reply().ok()?;
    let (mut l, mut tp, mut r, mut b) = (
        t.dst_x as i32,
        t.dst_y as i32,
        t.dst_x as i32 + g.width as i32,
        t.dst_y as i32 + g.height as i32,
    );
    let (fl, fr, ft, fb) = frame_extents(window);
    l -= fl;
    r += fr;
    tp -= ft;
    b += fb;
    Some((l, tp, r, b))
}

fn hidden(window: Window) -> bool {
    prop_atom_has(window, "_NET_WM_STATE", "_NET_WM_STATE_HIDDEN")
}

fn skip_type(window: Window) -> bool {
    ["_NET_WM_WINDOW_TYPE_DESKTOP", "_NET_WM_WINDOW_TYPE_DOCK", "_NET_WM_WINDOW_TYPE_TOOLBAR", "_NET_WM_WINDOW_TYPE_MENU",
     "_NET_WM_WINDOW_TYPE_SPLASH", "_NET_WM_WINDOW_TYPE_TOOLTIP", "_NET_WM_WINDOW_TYPE_NOTIFICATION", "_NET_WM_WINDOW_TYPE_UTILITY"]
        .iter()
        .any(|t| prop_atom_has(window, "_NET_WM_WINDOW_TYPE", t))
}

fn client_list() -> Vec<Window> {
    let Some(x) = x() else { return Vec::new() };
    prop32(x.root, "_NET_CLIENT_LIST_STACKING", AtomEnum::WINDOW).unwrap_or_default()
}

fn w(raw: isize) -> Window {
    raw as u32
}

/// Real app windows, front first, with their outer frames.
pub fn app_windows() -> Vec<(isize, (i32, i32, i32, i32))> {
    let mut list = client_list();
    list.reverse();
    list.into_iter()
        .filter(|win| viewable(*win) && !hidden(*win) && !is_ours(*win) && !skip_type(*win) && !title_of(*win).is_empty())
        .filter_map(|win| outer(win).map(|rect| (win as isize, rect)))
        .collect()
}

pub fn alive(raw: isize) -> bool {
    raw != 0 && exists(w(raw)) && viewable(w(raw)) && !hidden(w(raw))
}

pub fn exists_win(raw: isize) -> bool {
    raw != 0 && exists(w(raw))
}

pub fn usable_target(raw: isize) -> bool {
    raw != 0 && exists(w(raw)) && !is_ours(w(raw))
}

pub fn frame_rect(raw: isize) -> Option<(i32, i32, i32, i32)> {
    if raw == 0 || !exists(w(raw)) {
        return None;
    }
    outer(w(raw))
}

pub fn title(raw: isize) -> String {
    if raw == 0 { String::new() } else { title_of(w(raw)) }
}

pub fn describe(raw: isize) -> (String, String) {
    let process = pid_of(w(raw))
        .and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    (title(raw), process)
}

// ---- last window the user was in (for "+ Add window") ----

static LAST: AtomicIsize = AtomicIsize::new(0);

fn active() -> Option<Window> {
    let x = x()?;
    prop32(x.root, "_NET_ACTIVE_WINDOW", AtomEnum::WINDOW)?.first().copied().filter(|v| *v != 0)
}

/// Remember the active window whenever it is not one of ours.
pub fn note_active() {
    if let Some(a) = active() {
        if !is_ours(a) {
            LAST.store(a as isize, Ordering::SeqCst);
        }
    }
}

pub fn last_target() -> Option<isize> {
    note_active();
    let last = LAST.load(Ordering::SeqCst);
    (last != 0 && alive(last)).then_some(last)
}

// ---- the meld overlay and stacked windows ----

static OVERLAY: AtomicU32 = AtomicU32::new(0);

pub fn set_overlay(id: u32) {
    OVERLAY.store(id, Ordering::SeqCst);
}

fn stacking() -> Vec<Window> {
    let Some(x) = x() else { return Vec::new() };
    x.conn.query_tree(x.root).ok().and_then(|c| c.reply().ok()).map(|t| t.children).unwrap_or_default()
}

/// Put the overlay just above the anchor in the stacking order.
pub fn overlay_above(anchor: isize) {
    let Some(x) = x() else { return };
    let overlay = OVERLAY.load(Ordering::SeqCst);
    if overlay == 0 {
        return;
    }
    let children = stacking();
    let anchor_top = top_level(w(anchor));
    let overlay_top = top_level(overlay);
    let Some(ai) = children.iter().position(|c| *c == anchor_top) else { return };
    let above = children[ai + 1..].iter().copied().find(|c| *c != overlay_top);
    let aux = match above {
        Some(sibling) => ConfigureWindowAux::new().sibling(sibling).stack_mode(StackMode::BELOW),
        None => ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
    };
    let _ = x.conn.configure_window(overlay_top, &aux);
    let _ = x.conn.flush();
}

fn send_root(event: ClientMessageEvent) {
    if let Some(x) = x() {
        let _ = x.conn.send_event(false, x.root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, event);
        let _ = x.conn.flush();
    }
}

/// Stack one window directly below another in the stacking order.
pub fn stack_below(raw: isize, below: isize) {
    let Some(x) = x() else { return };
    let aux = ConfigureWindowAux::new().sibling(top_level(w(below))).stack_mode(StackMode::BELOW);
    let _ = x.conn.configure_window(top_level(w(raw)), &aux);
    let _ = x.conn.flush();
}

/// Un-maximize if needed, then move and resize so the outer frame lands on (l, t, r, b), and
/// stack it just below the given window.
pub fn place_window(raw: isize, below: isize, l: i32, t: i32, r: i32, b: i32) {
    let Some(x) = x() else { return };
    let win = w(raw);
    if prop_atom_has(win, "_NET_WM_STATE", "_NET_WM_STATE_MAXIMIZED_VERT") || prop_atom_has(win, "_NET_WM_STATE", "_NET_WM_STATE_MAXIMIZED_HORZ") {
        if let (Some(msg), Some(a), Some(bv)) = (atom("_NET_WM_STATE"), atom("_NET_WM_STATE_MAXIMIZED_VERT"), atom("_NET_WM_STATE_MAXIMIZED_HORZ")) {
            send_root(ClientMessageEvent::new(32, win, msg, [0u32, a, bv, 1, 0]));
        }
    }
    let (fl, fr, ft, fb) = frame_extents(win);
    let width = (r - l - fl - fr).max(50) as u32;
    let height = (b - t - ft - fb).max(50) as u32;
    // Ask the window manager to move the frame (static gravity: x, y is the frame position).
    if let Some(mover) = atom("_NET_MOVERESIZE_WINDOW") {
        let flags: u32 = (1 << 8) | (1 << 9) | (1 << 10) | (1 << 11) | 10;
        send_root(ClientMessageEvent::new(32, win, mover, [flags, (l + fl) as u32, (t + ft) as u32, width, height]));
    }
    let _ = x.conn.configure_window(win, &ConfigureWindowAux::new().x(l + fl).y(t + ft).width(width).height(height));
    let _ = x.conn.flush();
    stack_below(raw, below);
}

pub fn work_area_top() -> i32 {
    let Some(x) = x() else { return 0 };
    prop32(x.root, "_NET_WORKAREA", AtomEnum::CARDINAL).and_then(|v| v.get(1).copied()).unwrap_or(0) as i32
}

pub fn cursor() -> Option<(i32, i32)> {
    let x = x()?;
    let p = x.conn.query_pointer(x.root).ok()?.reply().ok()?;
    Some((p.root_x as i32, p.root_y as i32))
}

pub fn shift_or_ctrl() -> bool {
    let Some(x) = x() else { return false };
    let Ok(p) = x.conn.query_pointer(x.root).map_err(|_| ()).and_then(|c| c.reply().map_err(|_| ())) else { return false };
    let m = u16::from(p.mask);
    m & (1 | 4) != 0 // Shift | Control
}

// ---- window moves: polling (rect changes while a window is active, then still for ~250 ms) ----

pub enum MoveEvent {
    Moving(isize),
    Ended(isize),
}

struct MoveWatch {
    last: Vec<(isize, (i32, i32, i32, i32))>,
    moving: isize,
    still: u32,
    stacked: Vec<isize>,
}

static WATCH: Mutex<MoveWatch> = Mutex::new(MoveWatch { last: Vec::new(), moving: 0, still: 0, stacked: Vec::new() });

/// Which window is being moved by the user right now (0: none).
pub fn moving() -> isize {
    WATCH.lock().map(|w| w.moving).unwrap_or(0)
}

pub fn set_stacked(list: Vec<isize>) {
    if let Ok(mut w) = WATCH.lock() {
        w.stacked = list;
    }
}

/// Poll about every 50 ms.
pub fn poll_moves(anchor: isize) -> Vec<MoveEvent> {
    let Ok(mut watch) = WATCH.lock() else { return Vec::new() };
    let mut events = Vec::new();
    if anchor == 0 {
        watch.moving = 0;
        watch.last.clear();
        return events;
    }
    note_active();
    let now: Vec<(isize, (i32, i32, i32, i32))> = client_list()
        .into_iter()
        .filter(|win| !is_ours(*win))
        .filter_map(|win| outer(win).map(|r| (win as isize, r)))
        .collect();
    if watch.moving == 0 {
        let act = active().map(|a| a as isize).unwrap_or(0);
        for (h, rect) in &now {
            if *h == anchor || !usable_target(*h) {
                continue;
            }
            let Some((_, before)) = watch.last.iter().find(|(o, _)| o == h) else { continue };
            let same_size = before.2 - before.0 == rect.2 - rect.0 && before.3 - before.1 == rect.3 - rect.1;
            if before != rect && same_size && (*h == act || watch.stacked.contains(h)) {
                watch.moving = *h;
                watch.still = 0;
                events.push(MoveEvent::Moving(*h));
                break;
            }
        }
    } else {
        let m = watch.moving;
        let before = watch.last.iter().find(|(h, _)| *h == m).map(|(_, r)| *r);
        let rect = now.iter().find(|(h, _)| *h == m).map(|(_, r)| *r);
        if rect.is_none() {
            watch.moving = 0;
        } else if before == rect {
            watch.still += 1;
            if watch.still >= 5 {
                watch.moving = 0;
                events.push(MoveEvent::Ended(m));
            }
        } else {
            watch.still = 0;
            events.push(MoveEvent::Moving(m));
        }
    }
    watch.last = now;
    events
}

/// A window of process pid whose title matches (hidden ones too).
pub fn find_own_window(pid: u32, title: &str) -> Option<isize> {
    let x = x()?;
    let tree = x.conn.query_tree(x.root).ok()?.reply().ok()?;
    for top in tree.children {
        let mut candidates = vec![top];
        if let Ok(t) = x.conn.query_tree(top).map_err(|_| ()).and_then(|c| c.reply().map_err(|_| ())) {
            candidates.extend(t.children);
        }
        for c in candidates {
            if pid_of(c) == Some(pid) && title_of(c) == title {
                return Some(c as isize);
            }
        }
    }
    None
}
