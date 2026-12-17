//! v0.9.7: piano key map for window_look.
//!
//! When window_look pictures a window that looks like a virtual piano (the title or page address
//! says "piano", "epiano", "virtual keyboard", ...), it also reads the labels the page exposes
//! through UI Automation (key names with their screen rectangles) and builds a compact
//! key-to-note map: each key's note, its keycap letter, a click point and an approximate box, all
//! in the picture pixels window_act expects. The map goes into window_look's text next to the
//! screenshot, so Grok can go straight to sequencing notes instead of measuring keys in the
//! picture. It is only a hint: Grok still drives the window with window_act as before.
//!
//! Everything here is best effort and bounded (element cap, deadline on its own thread). If the
//! page exposes no key labels, window_look gets a one-line note and is otherwise unchanged.

use std::time::Duration;

/// Most UI Automation elements looked at in one pass.
const MAX_ELEMENTS: usize = 1500;
/// Longest the extraction may take before window_look moves on without a map.
const DEADLINE: Duration = Duration::from_millis(1500);
/// Most keys listed in the map.
const MAX_KEYS: usize = 96;
/// Fewest keycap labels that count as a keyboard row.
const MIN_ROW: usize = 6;

/// One labeled element read from the window. The rect is in physical screen pixels
/// (left, top, right, bottom), the same space as the window's visible frame.
pub type Labeled = (String, (i32, i32, i32, i32));

/// The window picture: its visible frame on screen and the size of the picture sent to Grok.
#[derive(Clone, Copy, Debug)]
pub struct Picture {
    pub frame: (i32, i32, i32, i32),
    pub width: u32,
    pub height: u32,
}

/// Does this window look like a virtual piano? Case-insensitive keywords in the title or address.
pub fn is_virtual_piano_window(title: &str, url_or_text: Option<&str>) -> bool {
    const WORDS: &[&str] = &[
        "piano",
        "epiano",
        "virtual keyboard",
        "virtual-keyboard",
        "online pianist",
        "pianu",
        "keyboard piano",
        "musicca",
    ];
    let title = title.to_lowercase();
    let url = url_or_text.unwrap_or("").to_lowercase();
    WORDS.iter().any(|w| title.contains(w) || url.contains(w))
}

/// A piano key found on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    /// Scientific pitch, e.g. "C4" or "C#4", if the label gave one.
    pub note: Option<String>,
    /// The keycap letter/character printed on the key, if the label gave one.
    pub keycap: Option<String>,
    /// Click point in picture pixels.
    pub click: (i32, i32),
    /// Approximate box in picture pixels [left, top, right, bottom].
    pub bbox: [i32; 4],
    black: bool,
}

/// A note like C4, C#4, Db4, F-sharp-3: (normalized name, is black key).
fn parse_note(token: &str) -> Option<(String, bool)> {
    let t = token.trim().trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | '.' | ':' | '"' | '\''));
    let mut chars = t.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    if !('A'..='G').contains(&letter) {
        return None;
    }
    let rest: Vec<char> = chars.collect();
    let (acc, octave) = match rest.as_slice() {
        [o] if o.is_ascii_digit() => (None, *o),
        [a, o] if o.is_ascii_digit() => (Some(*a), *o),
        _ => return None,
    };
    let acc = match acc {
        None => String::new(),
        Some('#') | Some('♯') => "#".to_string(),
        Some('b') | Some('♭') => "b".to_string(),
        _ => return None,
    };
    let black = !acc.is_empty();
    Some((format!("{letter}{acc}{octave}"), black))
}

#[derive(Clone, Debug)]
struct Raw {
    note: Option<String>,
    keycap: Option<String>,
    black: bool,
    rect: (i32, i32, i32, i32),
}

fn center(r: (i32, i32, i32, i32)) -> (f64, f64) {
    ((r.0 + r.2) as f64 / 2.0, (r.1 + r.3) as f64 / 2.0)
}

fn valid(r: (i32, i32, i32, i32)) -> bool {
    r.2 - r.0 >= 2 && r.3 - r.1 >= 2
}

fn inside(frame: (i32, i32, i32, i32), p: (f64, f64)) -> bool {
    p.0 >= frame.0 as f64 && p.0 < frame.2 as f64 && p.1 >= frame.1 as f64 && p.1 < frame.3 as f64
}

/// Split a label into words.
fn words(label: &str) -> Vec<String> {
    label
        .split(|c: char| c.is_whitespace() || matches!(c, '/' | '|' | ',' | ':' | '(' | ')' | '[' | ']'))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Read one label: a note in it, and a keycap character in it.
fn read_label(label: &str) -> (Option<(String, bool)>, Option<String>) {
    let label = label.trim();
    if label.is_empty() || label.chars().count() > 40 {
        return (None, None);
    }
    let mut note = None;
    let mut keycap = None;
    for part in words(label) {
        if let Some(n) = parse_note(&part) {
            if note.is_none() {
                note = Some(n);
            }
            continue;
        }
        let mut cs = part.chars();
        if let (Some(c), None) = (cs.next(), cs.next()) {
            let c = c.to_ascii_lowercase();
            if (c.is_ascii_alphanumeric() || ";',./\\-=".contains(c)) && keycap.is_none() {
                keycap = Some(c.to_string());
            }
        }
    }
    (note, keycap)
}

/// Screen point to picture pixels (origin top-left of the picture), the space window_act uses.
fn to_picture(pic: &Picture, x: f64, y: f64) -> (i32, i32) {
    let (l, t, r, b) = pic.frame;
    let sx = pic.width as f64 / (r - l).max(1) as f64;
    let sy = pic.height as f64 / (b - t).max(1) as f64;
    (
        (((x - l as f64) * sx).round() as i32).clamp(0, pic.width.saturating_sub(1) as i32),
        (((y - t as f64) * sy).round() as i32).clamp(0, pic.height.saturating_sub(1) as i32),
    )
}

/// Build the keys from labeled elements. Pure: no window access.
pub fn build_keys(elements: &[Labeled], pic: &Picture) -> Vec<Key> {
    let (fl, ft, fr, fb) = pic.frame;
    let frame_w = (fr - fl).max(1) as f64;
    let frame_h = (fb - ft).max(1) as f64;
    let mut merged: Vec<Raw> = Vec::new();
    let mut caps: Vec<Raw> = Vec::new();
    for (label, rect) in elements.iter().take(MAX_ELEMENTS) {
        let rect = *rect;
        if !valid(rect) || !inside(pic.frame, center(rect)) {
            continue;
        }
        // A label covering most of the window is a container, not a key.
        if (rect.2 - rect.0) as f64 > frame_w * 0.5 || (rect.3 - rect.1) as f64 > frame_h * 0.9 {
            continue;
        }
        let (note, keycap) = read_label(label);
        match note {
            Some((n, black)) => merged.push(Raw { note: Some(n), keycap, black, rect }),
            None => {
                if let Some(k) = keycap {
                    caps.push(Raw { note: None, keycap: Some(k), black: false, rect });
                }
            }
        }
    }

    // Keycaps only count when they line up in a horizontal keyboard row.
    let caps = keyboard_row(caps);

    // Attach each keycap to the note key it sits on (same column, overlapping vertically).
    let mut loose = Vec::new();
    for cap in caps {
        let (cx, cy) = center(cap.rect);
        let hit = merged.iter_mut().find(|k| {
            k.note.is_some()
                && cx >= k.rect.0 as f64
                && cx <= k.rect.2 as f64
                && cy >= k.rect.1 as f64 - 4.0
                && cy <= k.rect.3 as f64 + 4.0
        });
        match hit {
            Some(k) => {
                if k.keycap.is_none() {
                    k.keycap = cap.keycap;
                }
            }
            None => loose.push(cap),
        }
    }
    // Without note labels, the keycap row itself is the keyboard.
    if merged.iter().filter(|k| k.note.is_some()).count() < 3 && loose.len() >= MIN_ROW {
        merged.extend(loose);
    }

    // Deduplicate: same note, or boxes that mostly overlap; keep the smaller (innermost) box.
    merged.sort_by_key(|k| (k.rect.2 - k.rect.0) as i64 * (k.rect.3 - k.rect.1) as i64);
    let mut kept: Vec<Raw> = Vec::new();
    for k in merged {
        let dup = kept.iter().any(|o| {
            (k.note.is_some() && o.note == k.note)
                || (k.note.is_none() && o.note.is_none() && k.keycap == o.keycap && overlaps(&k.rect, &o.rect) > 0.5)
                || overlaps(&k.rect, &o.rect) > 0.8
        });
        if !dup {
            kept.push(k);
        } else if let Some(o) =
            kept.iter_mut().find(|o| o.keycap.is_none() && k.keycap.is_some() && overlaps(&k.rect, &o.rect) > 0.5)
        {
            o.keycap = k.keycap.clone();
        }
    }

    // Left to right.
    kept.sort_by(|a, b| center(a.rect).0.partial_cmp(&center(b.rect).0).unwrap_or(std::cmp::Ordering::Equal));
    kept.truncate(MAX_KEYS);

    kept.into_iter()
        .map(|k| {
            let (cx, _) = center(k.rect);
            // White keys: click in the lower part, below where black keys end. Black keys: middle.
            let cy = if k.black { center(k.rect).1 } else { k.rect.1 as f64 + (k.rect.3 - k.rect.1) as f64 * 0.8 };
            let tl = to_picture(pic, k.rect.0 as f64, k.rect.1 as f64);
            let br = to_picture(pic, k.rect.2 as f64, k.rect.3 as f64);
            Key { note: k.note, keycap: k.keycap, click: to_picture(pic, cx, cy), bbox: [tl.0, tl.1, br.0, br.1], black: k.black }
        })
        .collect()
}

/// Share of the smaller box covered by the overlap.
fn overlaps(a: &(i32, i32, i32, i32), b: &(i32, i32, i32, i32)) -> f64 {
    let w = (a.2.min(b.2) - a.0.max(b.0)).max(0) as f64;
    let h = (a.3.min(b.3) - a.1.max(b.1)).max(0) as f64;
    let small = (((a.2 - a.0) * (a.3 - a.1)).min((b.2 - b.0) * (b.3 - b.1))).max(1) as f64;
    w * h / small
}

/// Keep keycap candidates that form a horizontal row: at least MIN_ROW of them with similar
/// vertical centers and similar heights.
fn keyboard_row(caps: Vec<Raw>) -> Vec<Raw> {
    if caps.len() < MIN_ROW {
        return Vec::new();
    }
    let mut best: Vec<Raw> = Vec::new();
    for anchor in &caps {
        let (_, ay) = center(anchor.rect);
        let ah = (anchor.rect.3 - anchor.rect.1) as f64;
        let row: Vec<Raw> = caps
            .iter()
            .filter(|c| {
                let (_, cy) = center(c.rect);
                let ch = (c.rect.3 - c.rect.1) as f64;
                (cy - ay).abs() <= ah.max(ch) * 0.6 && ch >= ah * 0.5 && ch <= ah * 2.0
            })
            .cloned()
            .collect();
        if row.len() > best.len() {
            best = row;
        }
    }
    if best.len() >= MIN_ROW { best } else { Vec::new() }
}

/// The compact text block for window_look, or None when fewer than 3 keys were found.
pub fn format_map(keys: &[Key]) -> Option<String> {
    if keys.len() < 3 {
        return None;
    }
    let mut out = String::from(
        "Piano key map (click coords in the picture's pixels, the same as window_act; approximate, from the page's labels):",
    );
    let mut first = true;
    for k in keys {
        let name = match (&k.note, &k.keycap) {
            (Some(n), Some(c)) => format!("{n} (key '{c}')"),
            (Some(n), None) => n.clone(),
            (None, Some(c)) => format!("key '{c}'"),
            (None, None) => continue,
        };
        out.push_str(if first { " " } else { "; " });
        first = false;
        out.push_str(&format!(
            "{name} @ ({}, {}) [{},{},{},{}]{}",
            k.click.0,
            k.click.1,
            k.bbox[0],
            k.bbox[1],
            k.bbox[2],
            k.bbox[3],
            if k.black { " black" } else { "" }
        ));
    }
    Some(out)
}

/// The text window_look appends for a piano window. Empty when the window isn't a piano.
/// elements is None when extraction wasn't possible or timed out.
pub fn look_note(title: &str, url: Option<&str>, elements: Option<&[Labeled]>, pic: &Picture) -> String {
    if !is_virtual_piano_window(title, url) {
        return String::new();
    }
    let keys = elements.map(|e| build_keys(e, pic)).unwrap_or_default();
    match format_map(&keys) {
        Some(map) => format!("\n{map}"),
        None => "\nPiano page detected, but it exposes no key labels, so there is no key map; read the keys from the picture.".to_string(),
    }
}

/// The note for window_look: detect, extract (bounded) and format. Never fails.
pub fn look_suffix(hwnd: isize, title: &str, url: Option<&str>, frame: (i32, i32, i32, i32), width: u32, height: u32) -> String {
    if !is_virtual_piano_window(title, url) {
        return String::new();
    }
    let elements = extract(hwnd);
    look_note(title, url, elements.as_deref(), &Picture { frame, width, height })
}

/// Labeled elements of a window through UI Automation, bounded by a deadline. None off Windows.
pub fn extract(hwnd: isize) -> Option<Vec<Labeled>> {
    #[cfg(windows)]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(uia::labeled_elements(hwnd));
        });
        rx.recv_timeout(DEADLINE).ok().flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, DEADLINE);
        None
    }
}

#[cfg(windows)]
mod uia {
    use super::{Labeled, MAX_ELEMENTS};
    use windows::Win32::Foundation::HWND;

    pub fn labeled_elements(raw: isize) -> Option<Vec<Labeled>> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_BoundingRectanglePropertyId, UIA_IsOffscreenPropertyId,
            UIA_NamePropertyId,
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let root = uia.ElementFromHandle(HWND(raw as *mut core::ffi::c_void)).ok()?;
            let cache = uia.CreateCacheRequest().ok()?;
            let _ = cache.AddProperty(UIA_NamePropertyId);
            let _ = cache.AddProperty(UIA_BoundingRectanglePropertyId);
            let _ = cache.AddProperty(UIA_IsOffscreenPropertyId);
            let all = root.FindAllBuildCache(TreeScope_Descendants, &uia.CreateTrueCondition().ok()?, &cache).ok()?;
            let count = (all.Length().ok()?).max(0) as usize;
            let mut out = Vec::new();
            for i in 0..count.min(MAX_ELEMENTS) {
                let Ok(el) = all.GetElement(i as i32) else { continue };
                if el.CachedIsOffscreen().map(|b| b.as_bool()).unwrap_or(false) {
                    continue;
                }
                let name = el.CachedName().map(|n| n.to_string()).unwrap_or_default();
                if name.trim().is_empty() {
                    continue;
                }
                let Ok(r) = el.CachedBoundingRectangle() else { continue };
                out.push((name, (r.left, r.top, r.right, r.bottom)));
            }
            Some(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIC: Picture = Picture { frame: (0, 0, 1000, 500), width: 1000, height: 500 };

    fn key(label: &str, l: i32, t: i32, r: i32, b: i32) -> Labeled {
        (label.to_string(), (l, t, r, b))
    }

    #[test]
    fn detects_virtual_piano_windows() {
        assert!(is_virtual_piano_window("Virtual Piano Online | ePiano - Personal - Microsoft Edge", None));
        assert!(is_virtual_piano_window("Play", Some("https://virtualpiano.net/")));
        assert!(is_virtual_piano_window("Virtual Keyboard", None));
        assert!(is_virtual_piano_window("Online Pianist - learn", None));
        assert!(is_virtual_piano_window("Pianu", None));
        assert!(is_virtual_piano_window("PIANO", None));
    }

    #[test]
    fn ignores_windows_that_are_not_pianos() {
        assert!(!is_virtual_piano_window("Inbox - Outlook", Some("https://outlook.live.com/mail")));
        assert!(!is_virtual_piano_window("Notepad", None));
        assert!(!is_virtual_piano_window("Pianist biography - Wikipedia", Some("https://en.wikipedia.org/wiki/Pianist")));
        assert!(!is_virtual_piano_window("Keyboard shortcuts - Google Chrome", Some("chrome://settings")));
    }

    #[test]
    fn reads_notes() {
        assert_eq!(parse_note("C4"), Some(("C4".into(), false)));
        assert_eq!(parse_note("c#4"), Some(("C#4".into(), true)));
        assert_eq!(parse_note("Db4"), Some(("Db4".into(), true)));
        assert_eq!(parse_note("F♯3"), Some(("F#3".into(), true)));
        assert_eq!(parse_note("B♭5"), Some(("Bb5".into(), true)));
        assert_eq!(parse_note("H4"), None);
        assert_eq!(parse_note("C"), None);
        assert_eq!(parse_note("Cx4"), None);
    }

    #[test]
    fn builds_a_sorted_map_from_note_labels() {
        // Out of order on purpose, plus noise.
        let els = vec![
            key("E4", 200, 200, 300, 450),
            key("C4", 0, 200, 100, 450),
            key("D4", 100, 200, 200, 450),
            key("C#4", 70, 200, 130, 350),
            key("Sign in", 800, 10, 950, 40),
            key("Virtual Piano Online", 0, 0, 1000, 480), // container, dropped
            key("F9", 5000, 5000, 5100, 5100),            // off the window, dropped
        ];
        let keys = build_keys(&els, &PIC);
        let notes: Vec<_> = keys.iter().map(|k| k.note.clone().unwrap()).collect();
        assert_eq!(notes, vec!["C4", "C#4", "D4", "E4"]);
        // White key click is low on the key, black key click in its middle.
        assert_eq!(keys[0].click, (50, 400));
        assert_eq!(keys[1].click, (100, 275));
        assert!(keys[1].black && !keys[0].black);
        assert_eq!(keys[0].bbox, [0, 200, 100, 450]);
    }

    #[test]
    fn maps_screen_rects_into_a_downscaled_picture() {
        // Window at (100, 50) on screen, 2000x1000 frame shown as a 1000x500 picture (half size).
        let pic = Picture { frame: (100, 50, 2100, 1050), width: 1000, height: 500 };
        let els = vec![key("C4", 100, 450, 300, 950), key("D4", 300, 450, 500, 950), key("E4", 500, 450, 700, 950)];
        let keys = build_keys(&els, &pic);
        assert_eq!(keys.len(), 3);
        // C4 center x = 200 -> (200-100)/2 = 50; y = 450 + 0.8*500 = 850 -> (850-50)/2 = 400.
        assert_eq!(keys[0].click, (50, 400));
        assert_eq!(keys[0].bbox, [0, 200, 100, 450]);
        assert_eq!(keys[2].click, (250, 400));
    }

    #[test]
    fn attaches_keycaps_to_note_keys_and_drops_duplicates() {
        let els = vec![
            key("C4", 0, 200, 100, 450),
            key("a", 40, 410, 60, 430),
            key("D4", 100, 200, 200, 450),
            key("s", 140, 410, 160, 430),
            key("E4", 200, 200, 300, 450),
            key("C4", 0, 200, 100, 450), // duplicate label of the same key
            key("d", 240, 410, 260, 430),
            key("f", 340, 410, 360, 430),
            key("g", 440, 410, 460, 430),
            key("h", 540, 410, 560, 430),
        ];
        let keys = build_keys(&els, &PIC);
        assert_eq!(keys.len(), 3);
        assert_eq!(keys[0].keycap.as_deref(), Some("a"));
        assert_eq!(keys[1].keycap.as_deref(), Some("s"));
        assert_eq!(keys[2].keycap.as_deref(), Some("d"));
    }

    #[test]
    fn uses_a_keycap_row_when_there_are_no_note_labels() {
        let mut els: Vec<Labeled> = Vec::new();
        for (i, c) in "asdfghjk".chars().enumerate() {
            let l = i as i32 * 100;
            els.push(key(&c.to_string(), l, 200, l + 100, 450));
        }
        // A scattered single letter elsewhere isn't part of the row.
        els.push(key("x", 900, 10, 920, 30));
        let keys = build_keys(&els, &PIC);
        assert_eq!(keys.len(), 8);
        assert_eq!(keys[0].keycap.as_deref(), Some("a"));
        assert!(keys[0].note.is_none());
        let text = format_map(&keys).unwrap();
        assert!(text.contains("key 'a' @ (50, 400)"), "{text}");
    }

    #[test]
    fn formats_compactly() {
        let els = vec![key("C4", 0, 200, 100, 450), key("C#4", 70, 200, 130, 350), key("D4", 100, 200, 200, 450)];
        let text = format_map(&build_keys(&els, &PIC)).unwrap();
        assert_eq!(
            text,
            "Piano key map (click coords in the picture's pixels, the same as window_act; approximate, from the page's labels): C4 @ (50, 400) [0,200,100,450]; C#4 @ (100, 275) [70,200,130,350] black; D4 @ (150, 400) [100,200,200,450]"
        );
    }

    #[test]
    fn handles_no_keys_gracefully() {
        let none: Vec<Labeled> = Vec::new();
        assert!(build_keys(&none, &PIC).is_empty());
        assert_eq!(format_map(&[]), None);
        let noise = vec![key("Play", 10, 10, 60, 40), key("Menu", 70, 10, 120, 40)];
        let note = look_note("Virtual Piano", Some("https://www.epiano.org"), Some(&noise), &PIC);
        assert!(note.contains("no key labels"));
        let timed_out = look_note("Virtual Piano", None, None, &PIC);
        assert!(timed_out.contains("no key labels"));
        // Not a piano: nothing appended at all.
        assert_eq!(look_note("Notepad", None, Some(&noise), &PIC), "");
    }
}
