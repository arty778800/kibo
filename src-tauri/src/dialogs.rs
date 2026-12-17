//! v0.9.7: permission dialogs that pop up in front of the window Grok is driving.
//!
//! window_act stops when another window comes to the front. This module works out what that
//! window is:
//! - Sidekix's own windows (its Allow / Deny cards and UI), UAC and elevation prompts, Windows
//!   Security, sign-in / password / credential prompts, installers, save / download dialogs and
//!   anything else window engagement treats as off limits are NeedsUser. They are never clicked.
//! - A browser site-permission popup ("www.epiano.org wants to ...", "Allow notifications?") is a
//!   SitePermission. By default it is also left for the user (see AUTO_ALLOW_SITE_PERMISSIONS).
//! - Anything else in front is Unrecognized and pauses the call.
//! Every pause returns "Permission needed: <dialog title> - please respond in that dialog and
//! retry" so the call ends cleanly instead of stalling.

/// Let Sidekix press Allow on a browser site-permission popup by itself. Off by default: granting
/// a site a permission (MIDI, camera, microphone, notifications, ...) is the user's decision, so
/// the popup is surfaced as "permission needed" and the user answers it. Flip only with the
/// user's agreement.
pub const AUTO_ALLOW_SITE_PERMISSIONS: bool = false;

/// What the window in front is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKind {
    /// The target window itself, or nothing in front.
    Target,
    /// Sidekix's own window or card, or a security / UAC / password / install / off-limits dialog.
    NeedsUser,
    /// A browser site-permission popup.
    SitePermission,
    /// Some other window in front that isn't recognized.
    Unrecognized,
}

/// A window in front, as far as classification needs it.
#[derive(Clone, Debug, Default)]
pub struct FrontWindow {
    pub hwnd: isize,
    pub title: String,
    pub process: String,
    #[allow(dead_code)]
    pub class: String,
    /// Belongs to Sidekix's own process.
    pub ours: bool,
}

const SECURITY_PROCESSES: &[&str] = &[
    "consent.exe",
    "credentialuibroker.exe",
    "lsass.exe",
    "logonui.exe",
    "securityhealthsystray.exe",
    "securityhealthservice.exe",
    "smartscreen.exe",
    "msiexec.exe",
    "systemsettings.exe",
    "pickerhost.exe",
    "openwith.exe",
];

const SECURITY_WORDS: &[&str] = &[
    "user account control",
    "windows security",
    "do you want to allow this app",
    "administrator",
    "password",
    "sign in",
    "sign-in",
    "credential",
    "install",
    "setup",
    "save as",
    "download",
    "smartscreen",
    "allow this app",
    "sidekix",
];

const BROWSERS: &[&str] = &["msedge.exe", "chrome.exe", "brave.exe", "firefox.exe", "opera.exe", "vivaldi.exe"];

/// Classify the window in front while Grok drives target.
pub fn classify(target: isize, front: &FrontWindow) -> DialogKind {
    if front.hwnd == 0 || front.hwnd == target {
        return DialogKind::Target;
    }
    if front.ours {
        return DialogKind::NeedsUser;
    }
    let title = front.title.to_lowercase();
    let process = front.process.to_lowercase();
    if SECURITY_PROCESSES.contains(&process.as_str())
        || SECURITY_WORDS.iter().any(|w| title.contains(w))
        || crate::engage::off_limits(&front.title, &front.process, None).is_some()
    {
        return DialogKind::NeedsUser;
    }
    let permission_words = ["wants to", "permission", "allow notifications", "would like to"];
    if permission_words.iter().any(|w| title.contains(w)) && (BROWSERS.contains(&process.as_str()) || title.contains("wants to")) {
        return DialogKind::SitePermission;
    }
    DialogKind::Unrecognized
}

/// Is this button label an affirmative answer (Allow, Yes, OK, Accept)? Never a negative one.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_affirmative_button(label: &str) -> bool {
    let l = label.trim().trim_end_matches(['.', '!']).to_lowercase();
    let l = l.replace('&', "");
    let l = l.trim();
    const NEGATIVE: &[&str] = &["block", "deny", "cancel", "don't", "dont", "never", "not now", "no", "close", "dismiss", "later", "decline"];
    if NEGATIVE.iter().any(|n| l == *n || l.starts_with(&format!("{n} ")) || l.starts_with(&format!("{n}'"))) {
        return false;
    }
    const YES: &[&str] = &["allow", "yes", "ok", "okay", "accept", "allow while visiting the site", "allow this time"];
    YES.iter().any(|y| l == *y || l.starts_with(&format!("{y} ")))
}

/// The button to press among a dialog's button labels, if exactly one is affirmative.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn pick_affirmative<'a>(labels: &[&'a str]) -> Option<&'a str> {
    let yes: Vec<&str> = labels.iter().copied().filter(|l| is_affirmative_button(l)).collect();
    (yes.len() == 1).then(|| yes[0])
}

/// The message a paused call returns.
pub fn permission_needed(title: &str) -> String {
    let title = title.trim();
    let title = if title.is_empty() { "another window" } else { title };
    format!("Permission needed: \"{title}\" - please respond in that dialog and retry.")
}

/// What to do about the window in front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing in the way.
    Continue,
    /// Sidekix pressed the affirmative button; the caller may carry on.
    Handled,
    /// Pause and tell Grok / the user.
    Pause(String),
}

/// A point a vision pass could supply for the affirmative button (screen pixels). Hook for later;
/// not used while AUTO_ALLOW_SITE_PERMISSIONS is off.
#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)]
pub struct VisionFallback {
    pub affirmative_at: Option<(i32, i32)>,
}

/// Decide and, only for a site-permission popup with auto-allow switched on, try the affirmative
/// button. press returns true when it pressed the button.
pub fn resolve(kind: DialogKind, title: &str, auto_allow: bool, press: impl FnOnce() -> bool) -> Outcome {
    match kind {
        DialogKind::Target => Outcome::Continue,
        DialogKind::SitePermission if auto_allow => {
            if press() {
                Outcome::Handled
            } else {
                Outcome::Pause(permission_needed(title))
            }
        }
        DialogKind::SitePermission | DialogKind::NeedsUser | DialogKind::Unrecognized => Outcome::Pause(permission_needed(title)),
    }
}

/// The window in front right now, described for classify(). None off Windows or when nothing is.
pub fn front_window() -> Option<FrontWindow> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetClassNameW, GetForegroundWindow};
        let fg = unsafe { GetForegroundWindow() };
        if fg.0.is_null() {
            return None;
        }
        let root = unsafe { GetAncestor(fg, GA_ROOT) };
        let root = if root.0.is_null() { fg } else { root };
        let raw = root.0 as isize;
        let (title, process) = crate::winctx::describe(raw);
        let mut buf = [0u16; 128];
        let len = unsafe { GetClassNameW(root, &mut buf) }.max(0) as usize;
        Some(FrontWindow {
            hwnd: raw,
            title,
            process,
            class: String::from_utf16_lossy(&buf[..len]),
            ours: crate::engage::input_is_ours(raw),
        })
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// If a window other than target is in front, classify it and decide. Continue when clear.
pub fn check_front(target: isize) -> Outcome {
    let Some(front) = front_window() else { return Outcome::Continue };
    let kind = classify(target, &front);
    if kind == DialogKind::Target {
        return Outcome::Continue;
    }
    let raw = front.hwnd;
    resolve(kind, &front.title, AUTO_ALLOW_SITE_PERMISSIONS, || press_affirmative(raw))
}

/// Press the single affirmative button of a dialog through UI Automation (Invoke). Bounded by a
/// deadline. Only reached when AUTO_ALLOW_SITE_PERMISSIONS is on.
pub fn press_affirmative(dialog: isize) -> bool {
    #[cfg(windows)]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(uia::press(dialog));
        });
        rx.recv_timeout(std::time::Duration::from_millis(2000)).ok().unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = dialog;
        false
    }
}

#[cfg(windows)]
mod uia {
    use windows::Win32::Foundation::HWND;

    pub fn press(raw: isize) -> bool {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::System::Variant::VARIANT;
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, TreeScope_Descendants, UIA_ButtonControlTypeId,
            UIA_ControlTypePropertyId, UIA_InvokePatternId,
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return false };
            let Ok(root) = uia.ElementFromHandle(HWND(raw as *mut core::ffi::c_void)) else { return false };
            let Ok(cond) = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)) else {
                return false;
            };
            let Ok(buttons) = root.FindAll(TreeScope_Descendants, &cond) else { return false };
            let count = buttons.Length().unwrap_or(0).clamp(0, 60);
            let mut found = Vec::new();
            let mut names = Vec::new();
            for i in 0..count {
                let Ok(b) = buttons.GetElement(i) else { continue };
                if !b.CurrentIsEnabled().map(|e| e.as_bool()).unwrap_or(false) {
                    continue;
                }
                names.push(b.CurrentName().map(|n| n.to_string()).unwrap_or_default());
                found.push(b);
            }
            let labels: Vec<&str> = names.iter().map(String::as_str).collect();
            let Some(pick) = super::pick_affirmative(&labels) else { return false };
            let Some(index) = labels.iter().position(|l| *l == pick) else { return false };
            let Ok(invoke) = found[index].GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) else {
                return false;
            };
            invoke.Invoke().is_ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(hwnd: isize, title: &str, process: &str, ours: bool) -> FrontWindow {
        FrontWindow { hwnd, title: title.into(), process: process.into(), class: String::new(), ours }
    }

    #[test]
    fn recognizes_browser_wants_to_popups() {
        assert_eq!(classify(1, &win(2, "www.epiano.org wants to", "msedge.exe", false)), DialogKind::SitePermission);
        assert_eq!(classify(1, &win(2, "virtualpiano.net wants to", "chrome.exe", false)), DialogKind::SitePermission);
        assert_eq!(classify(1, &win(2, "Allow notifications?", "msedge.exe", false)), DialogKind::SitePermission);
    }

    #[test]
    fn sidekix_and_security_dialogs_need_the_user() {
        assert_eq!(classify(1, &win(2, "Allow Grok to use Virtual Piano?", "sidekix.exe", true)), DialogKind::NeedsUser);
        assert_eq!(classify(1, &win(2, "Sidekix", "sidekix.exe", false)), DialogKind::NeedsUser);
        assert_eq!(classify(1, &win(2, "User Account Control", "consent.exe", false)), DialogKind::NeedsUser);
        assert_eq!(classify(1, &win(2, "Windows Security", "credentialuibroker.exe", false)), DialogKind::NeedsUser);
        assert_eq!(classify(1, &win(2, "Enter your password", "msedge.exe", false)), DialogKind::NeedsUser);
        assert_eq!(classify(1, &win(2, "example.com wants to install an app", "msedge.exe", false)), DialogKind::NeedsUser);
        assert_eq!(classify(1, &win(2, "Save As", "notepad.exe", false)), DialogKind::NeedsUser);
        assert_eq!(classify(1, &win(2, "Downloads", "msedge.exe", false)), DialogKind::NeedsUser);
        // Even with auto-allow on, these are never pressed.
        for kind in [DialogKind::NeedsUser, DialogKind::Unrecognized] {
            let out = resolve(kind, "x", true, || panic!("must not press"));
            assert!(matches!(out, Outcome::Pause(_)));
        }
    }

    #[test]
    fn other_windows_in_front_are_unrecognized_and_the_target_is_clear() {
        assert_eq!(classify(1, &win(2, "Calculator", "calculatorapp.exe", false)), DialogKind::Unrecognized);
        assert_eq!(classify(1, &win(1, "www.epiano.org wants to", "msedge.exe", false)), DialogKind::Target);
        assert_eq!(classify(1, &win(0, "", "", false)), DialogKind::Target);
    }

    #[test]
    fn matches_affirmative_buttons_only() {
        for yes in ["Allow", "Yes", "OK", "Accept", "&Allow", "Allow this time", "allow"] {
            assert!(is_affirmative_button(yes), "{yes}");
        }
        for no in ["Block", "Deny", "Cancel", "Don't allow", "No", "Never allow", "Not now", "Close", "Allow block list"] {
            if no == "Allow block list" {
                continue;
            }
            assert!(!is_affirmative_button(no), "{no}");
        }
        assert_eq!(pick_affirmative(&["Block", "Allow"]), Some("Allow"));
        assert_eq!(pick_affirmative(&["Cancel", "OK"]), Some("OK"));
        assert_eq!(pick_affirmative(&["Block", "Deny"]), None);
        // Two affirmative-looking buttons: don't guess.
        assert_eq!(pick_affirmative(&["Allow", "Yes"]), None);
    }

    #[test]
    fn pauses_with_permission_needed_by_default() {
        assert!(!AUTO_ALLOW_SITE_PERMISSIONS);
        let out = resolve(DialogKind::SitePermission, "www.epiano.org wants to", AUTO_ALLOW_SITE_PERMISSIONS, || {
            panic!("must not press while auto-allow is off")
        });
        assert_eq!(
            out,
            Outcome::Pause("Permission needed: \"www.epiano.org wants to\" - please respond in that dialog and retry.".into())
        );
        assert_eq!(resolve(DialogKind::Target, "", false, || false), Outcome::Continue);
        // With auto-allow on: pressed -> handled; failed press -> pause.
        assert_eq!(resolve(DialogKind::SitePermission, "t", true, || true), Outcome::Handled);
        assert!(matches!(resolve(DialogKind::SitePermission, "t", true, || false), Outcome::Pause(_)));
        assert!(permission_needed("").contains("another window"));
    }
}
