//! Swallows the "volume up" key Windows makes of a press on the transmitter's
//! side button (see `usb_link::side_button`), before anything reacts to it:
//! no volume step, no lifted mute, no volume display on the screen.
//!
//! Windows does not say which device a key came from. A volume key is held
//! back for a moment, and swallowed only if the receiver itself reports a
//! press of its button at the same time. Volume keys of keyboards and
//! headphones pass. Of all other keys only the number is compared, nothing
//! is stored or passed on.
//!
//! The hook is there only while it is wanted (`watch`). Should Windows drop
//! it, `volume_guard` still takes the volume step back.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_VOLUME_UP;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT,
    MSG, PM_NOREMOVE, WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

use crate::volume_guard::VolumeGuard;

/// How long a volume key is held back for its press to show up. Not noticed
/// with a real volume key, and far below what Windows allows a hook (300 ms).
const HOLD: Duration = Duration::from_millis(25);
/// A press waits this long for its key.
const FRESH: Duration = Duration::from_millis(100);

/// Presses of the side button whose key has not come yet.
struct Presses {
    waiting: Mutex<Vec<Instant>>,
    arrived: Condvar,
}

impl Presses {
    const fn new() -> Self {
        Self { waiting: Mutex::new(Vec::new()), arrived: Condvar::new() }
    }

    fn add(&self, at: Instant) {
        self.waiting.lock().unwrap_or_else(|p| p.into_inner()).push(at);
        self.arrived.notify_all();
    }

    fn clear(&self) {
        self.waiting.lock().unwrap_or_else(|p| p.into_inner()).clear();
    }

    /// Uses up one press for a key that came just now, waiting for it at
    /// most `hold`. False when the key belongs to no press.
    fn take(&self, hold: Duration) -> bool {
        let until = Instant::now() + hold;
        let mut waiting = self.waiting.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            let now = Instant::now();
            waiting.retain(|at| now.saturating_duration_since(*at) <= FRESH);
            if !waiting.is_empty() {
                waiting.remove(0);
                return true;
            }
            if now >= until {
                return false;
            }
            waiting = self.arrived.wait_timeout(waiting, until - now).unwrap_or_else(|p| p.into_inner()).0;
        }
    }
}

static PRESSES: Presses = Presses::new();
static GUARD: OnceLock<VolumeGuard> = OnceLock::new();
/// The key went down unseen, so its release is not shown to anyone either.
static SWALLOWED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn on_key(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: with HC_ACTION, Windows passes a valid KBDLLHOOKSTRUCT.
        let key = unsafe { (*(data.0 as *const KBDLLHOOKSTRUCT)).vkCode };
        if key == VK_VOLUME_UP.0 as u32 {
            let swallow = if matches!(message.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
                let ours = PRESSES.take(HOLD);
                SWALLOWED.store(ours, Ordering::Relaxed);
                if ours && let Some(guard) = GUARD.get() {
                    guard.swallowed();
                }
                ours
            } else {
                SWALLOWED.swap(false, Ordering::Relaxed)
            };
            if swallow {
                return LRESULT(1);
            }
        }
    }
    // SAFETY: the arguments are handed on as they came.
    unsafe { CallNextHookEx(None, code, message, data) }
}

struct Watcher {
    thread_id: u32,
    thread: JoinHandle<()>,
}

/// Keeps the volume key of the side button away from Windows.
pub struct VolumeKey {
    guard: VolumeGuard,
    watcher: Mutex<Option<Watcher>>,
}

impl VolumeKey {
    /// Nothing is watched until `watch(true)`.
    pub fn new(guard: VolumeGuard) -> Self {
        let _ = GUARD.set(guard.clone());
        Self { guard, watcher: Mutex::new(None) }
    }

    /// The button was pressed: the volume key that comes with it is
    /// swallowed, or its step undone if it got through.
    pub fn pressed(&self, at: Instant) {
        // The guard first: it has to know the press before it is used up.
        self.guard.pressed(at);
        if self.watcher.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
            PRESSES.add(at);
        }
    }

    /// Starts or stops looking at the volume key.
    pub fn watch(&self, on: bool) {
        let mut watcher = self.watcher.lock().unwrap_or_else(|p| p.into_inner());
        if on == watcher.is_some() {
            return;
        }
        if on {
            *watcher = start();
        } else if let Some(w) = watcher.take() {
            // SAFETY: the thread has a message queue, `start` waited for it.
            if unsafe { PostThreadMessageW(w.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) }.is_ok() {
                let _ = w.thread.join();
            }
            PRESSES.clear();
            log::info!("volume key: no longer watched");
        }
    }
}

impl Drop for VolumeKey {
    fn drop(&mut self) {
        self.watch(false);
    }
}

/// Sets the hook on a thread of its own; Windows calls it there.
fn start() -> Option<Watcher> {
    let (tx, rx) = mpsc::channel();
    let run = move || {
        // SAFETY: plain calls; the hook is taken off by the thread that set
        // it, after its message loop has ended.
        unsafe {
            // Keys wait for this thread, so it must not wait for others.
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            let hook = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0) {
                Ok(hook) => hook,
                Err(e) => return log::warn!("volume key: cannot be watched: {e}"),
            };
            let mut msg = MSG::default();
            // Creates the message queue before anyone posts to it.
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            let _ = tx.send(GetCurrentThreadId());
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
            let _ = UnhookWindowsHookEx(hook);
        }
    };
    let thread = std::thread::Builder::new()
        .name("volume-key".into())
        .spawn(run)
        .map_err(|e| log::warn!("volume key not available: {e}"))
        .ok()?;
    let thread_id = rx.recv().ok()?;
    log::info!("volume key: watched for the side button");
    Some(Watcher { thread_id, thread })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_millis(5);

    #[test]
    fn a_key_without_a_press_passes() {
        assert!(!Presses::new().take(SHORT));
    }

    #[test]
    fn a_press_swallows_exactly_one_key() {
        let p = Presses::new();
        p.add(Instant::now());
        assert!(p.take(SHORT));
        assert!(!p.take(SHORT));
        p.add(Instant::now());
        p.add(Instant::now());
        assert!(p.take(SHORT) && p.take(SHORT));
        assert!(!p.take(SHORT));
    }

    #[test]
    fn a_key_waits_for_a_press_that_comes_a_little_later() {
        let p = Presses::new();
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(SHORT);
                p.add(Instant::now());
            });
            assert!(p.take(Duration::from_secs(5)));
        });
    }

    #[test]
    fn an_old_press_swallows_nothing() {
        let p = Presses::new();
        p.add(Instant::now() - FRESH - SHORT);
        assert!(!p.take(SHORT));
    }
}
