//! v0.9.5.4: non-exclusive clicks and the Escape hard interrupt for window_act.
//!
//! Before 0.9.5.4 every window_act pointer step warped the user's real cursor with SetCursorPos
//! and pressed the button with SendInput, one step after another for up to 90 seconds, so the
//! user's own mouse kept getting yanked back to the page (and moving it during a held note turned
//! the note into a drag). Now:
//! - Clicks go through an ordered fallback chain: BrowserEvaluate (Grok clicks the element in the
//!   page with Playwright's browser_evaluate before it ever calls window_act; inside window_act this
//!   tier reports Unavailable), then UiaInvoke (UI Automation InvokePattern on the control under the
//!   point, which never moves the cursor), and only then PhysicalMouse.
//! - The physical tier never calls BlockInput or ClipCursor; it gives the mouse back the moment the
//!   user moves it, and releases capture after every click.
//! - Escape is a hard interrupt: it is polled before every step and every 25 ms during waits and
//!   holds, and stops the batch at once.

use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

/// One way to click, in the order they are tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickMethod {
    /// Playwright browser_evaluate dispatching the click on the page element (no pointer use).
    BrowserEvaluate,
    /// UI Automation InvokePattern on the element under the point (no pointer use).
    UiaInvoke,
    /// SetCursorPos + SendInput: moves the user's real pointer. Last resort.
    PhysicalMouse,
}

/// The fallback order: non-exclusive methods first, the real mouse last.
pub const ORDER: [ClickMethod; 3] = [ClickMethod::BrowserEvaluate, ClickMethod::UiaInvoke, ClickMethod::PhysicalMouse];

#[allow(dead_code)] // labels for logs; moves_cursor documents the order in tests
impl ClickMethod {
    pub fn label(self) -> &'static str {
        match self {
            ClickMethod::BrowserEvaluate => "browser_evaluate",
            ClickMethod::UiaInvoke => "UI Automation invoke",
            ClickMethod::PhysicalMouse => "physical mouse",
        }
    }

    /// Does this method touch the user's real pointer?
    pub fn moves_cursor(self) -> bool {
        matches!(self, ClickMethod::PhysicalMouse)
    }
}

/// How one method went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attempt {
    Done,
    /// Doesn't apply here (not a browser page, no invokable control, a held or right click...).
    Unavailable,
    Failed(String),
}

/// What the chain did: the method that worked (None: all failed) and every attempt in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClickPlan {
    pub used: Option<ClickMethod>,
    pub tried: Vec<(ClickMethod, Attempt)>,
}

impl ClickPlan {
    /// The last failure reason, if every method failed.
    pub fn failure(&self) -> Option<String> {
        if self.used.is_some() {
            return None;
        }
        self.tried.iter().rev().find_map(|(_, a)| match a {
            Attempt::Failed(why) => Some(why.clone()),
            _ => None,
        })
    }
}

/// Try each method in ORDER and stop at the first that works.
pub async fn click_with_fallback<F, Fut>(mut attempt: F) -> ClickPlan
where
    F: FnMut(ClickMethod) -> Fut,
    Fut: Future<Output = Attempt>,
{
    let mut tried = Vec::new();
    for method in ORDER {
        let result = attempt(method).await;
        let done = result == Attempt::Done;
        tried.push((method, result));
        if done {
            return ClickPlan { used: Some(method), tried };
        }
        // An interrupt during one tier ends the chain: never fall through to the real mouse.
        if matches!(tried.last(), Some((_, Attempt::Failed(why))) if why == INTERRUPTED) {
            break;
        }
    }
    ClickPlan { used: None, tried }
}

// ---------------------------------------------------------------- hard interrupt

/// Stop reason marker for an Escape (or requested) interrupt.
pub const INTERRUPTED: &str = "interrupted-by-user";
/// Stop reason marker for "the user moved the mouse while the physical tier was in use".
pub const USER_TOOK_MOUSE: &str = "user-took-the-mouse";
/// Waits and holds are cut into slices this long so Escape is seen quickly.
pub const SLICE_MS: u64 = 25;
/// How far (physical px) the pointer may drift from where Sidekix put it before it counts as the user's.
pub const MOVE_TOLERANCE: i32 = 4;

static ABORT: AtomicBool = AtomicBool::new(false);
/// UiaInvoke misses in a row this batch; after UIA_MAX_MISSES the tier is skipped (keeps tunes in time).
static UIA_MISSES: AtomicUsize = AtomicUsize::new(0);
pub const UIA_MAX_MISSES: usize = 3;
/// Where the physical tier last put the pointer during this batch.
static POINTER_AT: LazyLock<Mutex<Option<(i32, i32)>>> = LazyLock::new(|| Mutex::new(None));

/// Start of a batch: clear the latch and forget the pointer.
pub fn reset() {
    ABORT.store(false, Ordering::SeqCst);
    UIA_MISSES.store(0, Ordering::SeqCst);
    *POINTER_AT.lock().unwrap() = None;
}

/// Is the UiaInvoke tier still worth a try in this batch?
pub fn uia_worth_trying() -> bool {
    UIA_MISSES.load(Ordering::SeqCst) < UIA_MAX_MISSES
}

/// Count UiaInvoke misses in a row (a success resets the count).
pub fn note_uia(attempt: &Attempt) {
    if *attempt == Attempt::Done {
        UIA_MISSES.store(0, Ordering::SeqCst);
    } else {
        UIA_MISSES.fetch_add(1, Ordering::SeqCst);
    }
}

/// Ask the running batch to stop (a cancelled request, the Stop button...).
#[allow(dead_code)]
pub fn request_abort() {
    ABORT.store(true, Ordering::SeqCst);
}

/// Has the user pressed Escape (or has a stop been requested)? Latches until reset().
pub fn interrupted() -> bool {
    if ABORT.load(Ordering::SeqCst) {
        return true;
    }
    if escape_down() {
        ABORT.store(true, Ordering::SeqCst);
        return true;
    }
    false
}

/// The physical tier moved the pointer here.
pub fn note_pointer(at: (i32, i32)) {
    *POINTER_AT.lock().unwrap() = Some(at);
}

pub fn pointer_at() -> Option<(i32, i32)> {
    *POINTER_AT.lock().unwrap()
}

/// Did the user move the pointer away from where Sidekix last put it?
pub fn user_moved(last: Option<(i32, i32)>, now: (i32, i32)) -> bool {
    match last {
        Some((x, y)) => (now.0 - x).abs() > MOVE_TOLERANCE || (now.1 - y).abs() > MOVE_TOLERANCE,
        None => false,
    }
}

/// Sleep ms in SLICE_MS slices, checking interrupted() before each slice and at the end.
/// Err(()) as soon as it is interrupted.
pub async fn sliced_wait<I, S, SF>(ms: u64, mut interrupted: I, mut sleep: S) -> Result<(), ()>
where
    I: FnMut() -> bool,
    S: FnMut(u64) -> SF,
    SF: Future<Output = ()>,
{
    let mut left = ms;
    loop {
        if interrupted() {
            return Err(());
        }
        if left == 0 {
            return Ok(());
        }
        let slice = left.min(SLICE_MS);
        sleep(slice).await;
        left -= slice;
    }
}

/// The real-clock version used by window_act.
pub async fn pause(ms: u64) -> Result<(), ()> {
    sliced_wait(ms, interrupted, |s| tokio::time::sleep(std::time::Duration::from_millis(s))).await
}

/// Why a sequence halted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Halt<E> {
    Interrupted,
    Other(E),
}

/// Run total steps. Before every step the interrupt is checked; an interrupt (before a step or
/// from inside one, e.g. during a wait slice) calls release() and stops at once.
/// Ok(total) or Err((steps completed, why)).
pub async fn run_sequence<E, St, SF, I, R>(total: usize, mut step: St, mut interrupted: I, mut release: R) -> Result<usize, (usize, Halt<E>)>
where
    St: FnMut(usize) -> SF,
    SF: Future<Output = Result<(), Halt<E>>>,
    I: FnMut() -> bool,
    R: FnMut(),
{
    for i in 0..total {
        if interrupted() {
            release();
            return Err((i, Halt::Interrupted));
        }
        match step(i).await {
            Ok(()) => {}
            Err(Halt::Interrupted) => {
                release();
                return Err((i, Halt::Interrupted));
            }
            Err(other) => return Err((i, other)),
        }
    }
    Ok(total)
}

/// What window_act tells Grok after an Escape.
pub fn interrupted_message(done: usize, total: usize) -> String {
    format!("Interrupted by user (Escape pressed) after {done}/{total} actions — stopped immediately. Don't retry unless the user asks.")
}

/// What window_act tells Grok when the user grabbed the mouse.
pub fn took_mouse_message(done: usize, total: usize) -> String {
    format!("Stopped after {done}/{total} actions because the user moved the mouse — Sidekix gave the pointer back. Don't retry unless the user asks; prefer browser_evaluate or key presses that leave the mouse alone.")
}

// ---------------------------------------------------------------- UI Automation tier (pure checks)

#[cfg_attr(not(windows), allow(dead_code))]
/// Control types whose Invoke means "click" (Button, Hyperlink, MenuItem, SplitButton).
pub fn uia_invokable(control_type: i32) -> bool {
    matches!(control_type, 50000 | 50005 | 50011 | 50031)
}

#[cfg_attr(not(windows), allow(dead_code))]
/// The element must hold the point and be small next to the window (never a whole page or pane).
pub fn small_target(rect: (i32, i32, i32, i32), frame: (i32, i32, i32, i32), point: (i32, i32)) -> bool {
    let (l, t, r, b) = rect;
    if r <= l || b <= t || point.0 < l || point.0 >= r || point.1 < t || point.1 >= b {
        return false;
    }
    let area = (r - l) as i64 * (b - t) as i64;
    let frame_area = ((frame.2 - frame.0).max(1) as i64) * ((frame.3 - frame.1).max(1) as i64);
    area * 4 <= frame_area
}

// ---------------------------------------------------------------- platform

#[cfg(windows)]
fn escape_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 }
}

#[cfg(target_os = "macos")]
fn escape_down() -> bool {
    crate::macos_win::escape_down()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn escape_down() -> bool {
    false
}

/// Let go of any mouse capture or cursor clip at once. Sidekix never clips or blocks input,
/// but this makes sure nothing is left holding the pointer after an interrupt or a click.
#[cfg(windows)]
pub fn release_pointer() {
    unsafe {
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        let _ = windows::Win32::UI::WindowsAndMessaging::ClipCursor(None);
    }
}

#[cfg(not(windows))]
pub fn release_pointer() {}

/// UiaInvoke tier: invoke the control under (x, y) without touching the pointer. Runs on its own
/// thread with a deadline; a late answer is cancelled before Invoke so a click never lands twice.
#[cfg(windows)]
pub fn uia_invoke_at(x: i32, y: i32, frame: (i32, i32, i32, i32)) -> Attempt {
    use std::sync::Arc;
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(uia::invoke(x, y, frame, &flag));
    });
    match rx.recv_timeout(std::time::Duration::from_millis(600)) {
        Ok(a) => a,
        Err(_) => {
            cancelled.store(true, Ordering::SeqCst);
            Attempt::Unavailable
        }
    }
}

#[cfg(not(windows))]
pub fn uia_invoke_at(_x: i32, _y: i32, _frame: (i32, i32, i32, i32)) -> Attempt {
    Attempt::Unavailable
}

#[cfg(windows)]
mod uia {
    use super::Attempt;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, UIA_InvokePatternId};

    pub fn invoke(x: i32, y: i32, frame: (i32, i32, i32, i32), cancelled: &AtomicBool) -> Attempt {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else {
                return Attempt::Unavailable;
            };
            let Ok(el) = uia.ElementFromPoint(POINT { x, y }) else { return Attempt::Unavailable };
            let Ok(kind) = el.CurrentControlType() else { return Attempt::Unavailable };
            if !super::uia_invokable(kind.0) {
                return Attempt::Unavailable;
            }
            let Ok(r) = el.CurrentBoundingRectangle() else { return Attempt::Unavailable };
            if !super::small_target((r.left, r.top, r.right, r.bottom), frame, (x, y)) {
                return Attempt::Unavailable;
            }
            if !el.CurrentIsEnabled().map(|e| e.as_bool()).unwrap_or(false) {
                return Attempt::Unavailable;
            }
            let Ok(pattern) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) else {
                return Attempt::Unavailable;
            };
            if cancelled.load(Ordering::SeqCst) {
                return Attempt::Unavailable;
            }
            match pattern.Invoke() {
                Ok(()) => Attempt::Done,
                Err(e) => Attempt::Failed(format!("UI Automation invoke failed: {e}")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn block<F: Future>(f: F) -> F::Output {
        tauri::async_runtime::block_on(f)
    }

    fn chain(results: [Attempt; 3]) -> (ClickPlan, Vec<ClickMethod>) {
        let calls = RefCell::new(Vec::new());
        let plan = block(click_with_fallback(|m| {
            calls.borrow_mut().push(m);
            let i = ORDER.iter().position(|o| *o == m).unwrap();
            let r = results[i].clone();
            async move { r }
        }));
        (plan, calls.into_inner())
    }

    #[test]
    fn order_is_non_exclusive_first_and_physical_last() {
        assert_eq!(ORDER, [ClickMethod::BrowserEvaluate, ClickMethod::UiaInvoke, ClickMethod::PhysicalMouse]);
        assert!(!ORDER[0].moves_cursor() && !ORDER[1].moves_cursor() && ORDER[2].moves_cursor());
    }

    #[test]
    fn stops_at_browser_evaluate_when_it_works() {
        let (plan, calls) = chain([Attempt::Done, Attempt::Done, Attempt::Done]);
        assert_eq!(plan.used, Some(ClickMethod::BrowserEvaluate));
        assert_eq!(calls, vec![ClickMethod::BrowserEvaluate]);
    }

    #[test]
    fn falls_to_uia_without_touching_the_mouse() {
        for first in [Attempt::Unavailable, Attempt::Failed("no page".into())] {
            let (plan, calls) = chain([first, Attempt::Done, Attempt::Done]);
            assert_eq!(plan.used, Some(ClickMethod::UiaInvoke));
            assert_eq!(calls, vec![ClickMethod::BrowserEvaluate, ClickMethod::UiaInvoke]);
            assert!(!calls.contains(&ClickMethod::PhysicalMouse));
        }
    }

    #[test]
    fn physical_mouse_only_when_both_earlier_tiers_fail() {
        let (plan, calls) = chain([Attempt::Unavailable, Attempt::Failed("not invokable".into()), Attempt::Done]);
        assert_eq!(plan.used, Some(ClickMethod::PhysicalMouse));
        assert_eq!(calls, ORDER.to_vec());
        assert_eq!(plan.failure(), None);
        let (plan, _) = chain([Attempt::Unavailable, Attempt::Unavailable, Attempt::Failed("covered".into())]);
        assert_eq!(plan.used, None);
        assert_eq!(plan.failure().as_deref(), Some("covered"));
    }

    #[test]
    fn an_interrupt_in_a_tier_never_falls_through_to_the_mouse() {
        let (plan, calls) = chain([Attempt::Unavailable, Attempt::Failed(INTERRUPTED.into()), Attempt::Done]);
        assert_eq!(plan.used, None);
        assert_eq!(calls, vec![ClickMethod::BrowserEvaluate, ClickMethod::UiaInvoke]);
        assert_eq!(plan.failure().as_deref(), Some(INTERRUPTED));
    }

    #[test]
    fn interrupt_aborts_before_the_next_step() {
        let ran = RefCell::new(Vec::new());
        let checks = RefCell::new(0usize);
        let released = RefCell::new(0usize);
        let out = block(run_sequence::<String, _, _, _, _>(
            5,
            |i| {
                ran.borrow_mut().push(i);
                async { Ok(()) }
            },
            || {
                *checks.borrow_mut() += 1;
                *checks.borrow() > 2 // Escape seen before the third step
            },
            || *released.borrow_mut() += 1,
        ));
        assert_eq!(out, Err((2, Halt::Interrupted)));
        assert_eq!(*ran.borrow(), vec![0, 1]);
        assert_eq!(*released.borrow(), 1);
        assert_eq!(interrupted_message(2, 5), "Interrupted by user (Escape pressed) after 2/5 actions — stopped immediately. Don't retry unless the user asks.");
    }

    #[test]
    fn interrupt_during_a_wait_slice_stops_mid_sequence_and_releases() {
        let slept = RefCell::new(Vec::new());
        let polls = RefCell::new(0usize);
        let released = RefCell::new(0usize);
        let interrupted_at = |n: usize| *polls.borrow() >= n;
        let out = block(run_sequence::<String, _, _, _, _>(
            4,
            |i| {
                let slept = &slept;
                let polls = &polls;
                async move {
                    if i == 1 {
                        // A 1000 ms wait: Escape comes in after three slices.
                        sliced_wait(
                            1000,
                            || {
                                *polls.borrow_mut() += 1;
                                *polls.borrow() > 3
                            },
                            |s| {
                                slept.borrow_mut().push(s);
                                async {}
                            },
                        )
                        .await
                        .map_err(|_| Halt::Interrupted)
                    } else {
                        Ok(())
                    }
                }
            },
            || false,
            || *released.borrow_mut() += 1,
        ));
        assert!(interrupted_at(4));
        assert_eq!(out, Err((1, Halt::Interrupted)));
        assert_eq!(*slept.borrow(), vec![SLICE_MS, SLICE_MS, SLICE_MS]);
        assert_eq!(*released.borrow(), 1);
    }

    #[test]
    fn uninterrupted_runs_report_every_step_and_waits_finish() {
        let out = block(run_sequence::<String, _, _, _, _>(3, |_| async { Ok(()) }, || false, || panic!("no release")));
        assert_eq!(out, Ok(3));
        let slept = RefCell::new(0u64);
        let r = block(sliced_wait(
            110,
            || false,
            |s| {
                *slept.borrow_mut() += s;
                async {}
            },
        ));
        assert_eq!(r, Ok(()));
        assert_eq!(*slept.borrow(), 110);
        // Other stops pass through without the interrupt release.
        let out = block(run_sequence(2, |i| async move { if i == 1 { Err(Halt::Other("covered")) } else { Ok(()) } }, || false, || panic!("no release")));
        assert_eq!(out, Err((1, Halt::Other("covered"))));
    }

    #[test]
    fn the_latch_holds_until_reset() {
        reset();
        assert!(!interrupted());
        request_abort();
        assert!(interrupted());
        reset();
        assert!(!interrupted());
        assert_eq!(pointer_at(), None);
        // UIA misses: skipped after UIA_MAX_MISSES in a row, a success resets.
        for _ in 0..UIA_MAX_MISSES - 1 {
            note_uia(&Attempt::Unavailable);
        }
        assert!(uia_worth_trying());
        note_uia(&Attempt::Done);
        for _ in 0..UIA_MAX_MISSES {
            note_uia(&Attempt::Unavailable);
        }
        assert!(!uia_worth_trying());
        reset();
        assert!(uia_worth_trying());
    }

    #[test]
    fn a_moved_pointer_is_the_users() {
        assert!(!user_moved(None, (10, 10)));
        assert!(!user_moved(Some((100, 100)), (103, 97)));
        assert!(user_moved(Some((100, 100)), (140, 100)));
    }

    #[test]
    fn uia_only_invokes_small_real_controls() {
        assert!(uia_invokable(50000) && uia_invokable(50005));
        assert!(!uia_invokable(50033) && !uia_invokable(50030) && !uia_invokable(50026)); // pane, document, group
        let frame = (0, 0, 1000, 800);
        assert!(small_target((100, 100, 150, 300), frame, (120, 200)));
        assert!(!small_target((100, 100, 150, 300), frame, (10, 10)));
        assert!(!small_target((0, 0, 1000, 800), frame, (500, 400)));
    }
}
