//! Tells the page when nobody can see the window, so it stops drawing. The
//! web view itself only notices a hidden window: minimized or behind other
//! windows it kept drawing at the monitor's full rate.

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

type Hwnd = *mut c_void;

/// Checked this often, and faster while resting: a window that comes back
/// should move again at once.
const EVERY: Duration = Duration::from_millis(250);
const EVERY_RESTING: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Rest {
    /// Hidden, minimized or completely behind other windows.
    Covered,
    /// Another program fills a screen, most likely a game.
    Fullscreen,
}

static REST: Mutex<Option<Rest>> = Mutex::new(None);

pub fn current() -> Option<Rest> {
    *REST.lock().unwrap_or_else(|p| p.into_inner())
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Area {
    fn overlap(self, other: Area) -> Option<Area> {
        let both = Area {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (both.left < both.right && both.top < both.bottom).then_some(both)
    }

    fn contains(self, other: Area) -> bool {
        self.left <= other.left && self.top <= other.top && self.right >= other.right && self.bottom >= other.bottom
    }

    /// What is left of this area behind `cover`: up to four pieces.
    fn without(self, cover: Area) -> Vec<Area> {
        let Some(hole) = self.overlap(cover) else { return vec![self] };
        [
            Area { bottom: hole.top, ..self },
            Area { top: hole.bottom, ..self },
            Area { top: hole.top, bottom: hole.bottom, right: hole.left, ..self },
            Area { top: hole.top, bottom: hole.bottom, left: hole.right, ..self },
        ]
        .into_iter()
        .filter(|a| a.left < a.right && a.top < a.bottom)
        .collect()
    }
}

struct Screen {
    whole: Area,
    /// Without the taskbar.
    work: Area,
}

/// A window that hides what lies behind it.
struct Cover {
    area: Area,
    /// Has no title bar and doesn't belong to the desktop itself.
    bare: bool,
}

/// `above` and `below` are the windows in front of and behind ours, front to
/// back. `ours` is `None` while our window is hidden or minimized; `focused`
/// says that it is the one in use.
fn rest(ours: Option<Area>, focused: bool, above: &[Cover], below: &[Cover], screens: &[Screen]) -> Option<Rest> {
    let Some(ours) = ours else { return Some(Rest::Covered) };
    // Only what is on a screen can be seen.
    let mut seen: Vec<Area> = screens.iter().filter_map(|s| ours.overlap(s.whole)).collect();
    for cover in above {
        seen = seen.into_iter().flat_map(|a| a.without(cover.area)).collect();
    }
    if seen.is_empty() {
        return Some(Rest::Covered);
    }
    // The frontmost window that fills a screen decides: a game behind a
    // maximized browser doesn't count.
    let game = screens.iter().any(|s| {
        above.iter().chain(below).find(|c| c.area.contains(s.work)).is_some_and(|c| c.bare && c.area.contains(s.whole))
    });
    (game && !focused).then_some(Rest::Fullscreen)
}

#[repr(C)]
struct MonitorInfo {
    size: u32,
    whole: Area,
    work: Area,
    flags: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(proc: unsafe extern "system" fn(Hwnd, isize) -> i32, data: isize) -> i32;
    fn EnumDisplayMonitors(
        dc: *mut c_void,
        clip: *const Area,
        proc: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut Area, isize) -> i32,
        data: isize,
    ) -> i32;
    fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MonitorInfo) -> i32;
    fn IsWindowVisible(hwnd: Hwnd) -> i32;
    fn IsIconic(hwnd: Hwnd) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn GetWindowLongW(hwnd: Hwnd, index: i32) -> i32;
    fn GetClassNameW(hwnd: Hwnd, name: *mut u16, size: i32) -> i32;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmGetWindowAttribute(hwnd: Hwnd, attribute: u32, value: *mut c_void, size: u32) -> i32;
}

/// On screen, not minimized and not on another virtual desktop.
fn shown(hwnd: Hwnd) -> bool {
    const DWMWA_CLOAKED: u32 = 14;
    let mut cloaked = 0u32;
    // SAFETY: a stale handle only makes the calls fail; `cloaked` is a live
    // u32 and the size says so.
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return false;
        }
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
    }
    cloaked == 0
}

/// The window without its invisible resize borders.
fn area(hwnd: Hwnd) -> Option<Area> {
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    let mut area = Area::default();
    // SAFETY: `area` has the layout of RECT and the size says so.
    let result = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut area).cast(), size_of::<Area>() as u32)
    };
    (result == 0).then_some(area)
}

/// Only windows that surely let nothing through count: taking a see-through
/// one for solid would freeze a window somebody looks at.
fn cover(hwnd: Hwnd) -> Option<Cover> {
    const GWL_STYLE: i32 = -16;
    const GWL_EXSTYLE: i32 = -20;
    const WS_CAPTION: i32 = 0x00C0_0000;
    const WS_EX_TRANSPARENT: i32 = 0x20;
    const WS_EX_TOOLWINDOW: i32 = 0x80;
    const WS_EX_LAYERED: i32 = 0x8_0000;
    const WS_EX_NOREDIRECTIONBITMAP: i32 = 0x20_0000;
    const DESKTOP: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];
    if !shown(hwnd) {
        return None;
    }
    // SAFETY: both only read; a stale handle gives 0.
    let (style, extended) = unsafe { (GetWindowLongW(hwnd, GWL_STYLE), GetWindowLongW(hwnd, GWL_EXSTYLE)) };
    let caption = style & WS_CAPTION == WS_CAPTION;
    if extended & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_LAYERED) != 0
        || (extended & WS_EX_NOREDIRECTIONBITMAP != 0 && !caption)
    {
        return None;
    }
    let mut name = [0u16; 64];
    // SAFETY: the buffer is live and its length is passed along.
    let length = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    let name = String::from_utf16_lossy(&name[..length.max(0) as usize]);
    if DESKTOP.contains(&name.as_str()) {
        return None;
    }
    Some(Cover { area: area(hwnd)?, bare: !caption })
}

struct Search {
    ours: Hwnd,
    passed: bool,
    above: Vec<Cover>,
    below: Vec<Cover>,
}

unsafe extern "system" fn each_window(hwnd: Hwnd, data: isize) -> i32 {
    // SAFETY: `data` is the `Search` that `look` keeps alive during the call.
    let search = unsafe { &mut *(data as *mut Search) };
    if hwnd == search.ours {
        search.passed = true;
    } else if let Some(cover) = cover(hwnd) {
        if search.passed { &mut search.below } else { &mut search.above }.push(cover);
    }
    1
}

unsafe extern "system" fn each_screen(monitor: *mut c_void, _: *mut c_void, _: *mut Area, data: isize) -> i32 {
    let mut info =
        MonitorInfo { size: size_of::<MonitorInfo>() as u32, whole: Area::default(), work: Area::default(), flags: 0 };
    // SAFETY: `info` has the layout of MONITORINFO with its size filled in;
    // `data` is the list that `look` keeps alive during the call.
    unsafe {
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            (*(data as *mut Vec<Screen>)).push(Screen { whole: info.whole, work: info.work });
        }
    }
    1
}

fn look(ours: Hwnd) -> Option<Rest> {
    if !shown(ours) {
        return Some(Rest::Covered);
    }
    let mut search = Search { ours, passed: false, above: Vec::new(), below: Vec::new() };
    let mut screens: Vec<Screen> = Vec::new();
    // SAFETY: both call back only before they return, while `search` and
    // `screens` are alive and not used otherwise.
    let focused = unsafe {
        EnumWindows(each_window, (&raw mut search) as isize);
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), each_screen, (&raw mut screens) as isize);
        GetForegroundWindow() == ours
    };
    // No answer about our window: better draw.
    let place = area(ours).filter(|_| search.passed && !screens.is_empty())?;
    rest(Some(place), focused, &search.above, &search.below, &screens)
}

/// Watches the main window for as long as the program runs.
pub fn watch(app: &AppHandle) {
    let Some(hwnd) = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize) else { return };
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            let now = look(hwnd as Hwnd);
            if current() != now {
                *REST.lock().unwrap_or_else(|p| p.into_inner()) = now;
                let _ = app.emit_to("main", "micdeck:rest", now);
            }
            std::thread::sleep(if now.is_some() { EVERY_RESTING } else { EVERY });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }
    const OURS: Area = at(100, 100, 1300, 800);

    fn screens() -> Vec<Screen> {
        vec![
            Screen { whole: at(0, 0, 2560, 1440), work: at(0, 0, 2560, 1392) },
            Screen { whole: at(-1280, 0, 0, 1024), work: at(-1280, 0, 0, 976) },
        ]
    }
    const fn window(area: Area) -> Cover {
        Cover { area, bare: false }
    }
    const fn game(area: Area) -> Cover {
        Cover { area, bare: true }
    }

    #[test]
    fn hidden_or_minimized_rests() {
        assert_eq!(rest(None, false, &[], &[], &screens()), Some(Rest::Covered));
    }

    #[test]
    fn rests_only_when_nothing_of_it_can_be_seen() {
        let left = window(at(0, 0, 700, 1000));
        let right = window(at(700, 0, 1400, 1000));
        let gap = window(at(702, 0, 1400, 1000));
        assert_eq!(rest(Some(OURS), false, &[], &[], &screens()), None);
        assert_eq!(rest(Some(OURS), false, &[window(at(0, 0, 700, 1000)), gap], &[], &screens()), None);
        assert_eq!(rest(Some(OURS), false, &[left, right], &[], &screens()), Some(Rest::Covered));
    }

    #[test]
    fn a_part_off_the_screens_does_not_count_as_seen() {
        let ours = at(2000, 900, 3200, 1600);
        assert_eq!(rest(Some(ours), false, &[window(at(1900, 800, 2560, 1440))], &[], &screens()), Some(Rest::Covered));
    }

    #[test]
    fn a_maximized_window_behind_changes_nothing() {
        assert_eq!(rest(Some(OURS), false, &[], &[window(at(0, 0, 2560, 1392))], &screens()), None);
    }

    #[test]
    fn a_game_on_the_other_screen_pauses_unless_micdeck_is_in_use() {
        let ours = at(-1200, 100, -100, 800);
        let below = [game(at(0, 0, 2560, 1440))];
        assert_eq!(rest(Some(ours), false, &[], &below, &screens()), Some(Rest::Fullscreen));
        assert_eq!(rest(Some(ours), true, &[], &below, &screens()), None);
    }

    #[test]
    fn a_game_behind_a_maximized_window_does_not_count() {
        let ours = at(-1200, 100, -100, 800);
        let below = [window(at(0, 0, 2560, 1392)), game(at(0, 0, 2560, 1440))];
        assert_eq!(rest(Some(ours), false, &[], &below, &screens()), None);
    }
}
