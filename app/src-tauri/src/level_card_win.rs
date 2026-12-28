//! The level card on Windows: opens while the mouse rests on the MicDeck icon
//! in the taskbar and goes when it leaves. Look, motion and timing follow the
//! card of "Kopfhörerpegel". The card is a page of its own (card.html) in a
//! small see-through window that never takes the focus.
//!
//! Closed, nothing runs: the tray reports the mouse, a thread watches it only
//! while the card is up, and the level is measured only then.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine as _;
use micdeck_core::level::LoudnessClass;
use micdeck_core::{BatteryView, LevelFrame, SignalStatus, Snapshot};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Listener, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::engine::Engine;

pub const LABEL: &str = "card";
/// Size of the card and its distance from taskbar and screen edge, in logical px.
const WIDTH: f64 = 372.0;
const HEIGHT: f64 = 132.0;
const ABOVE: f64 = 12.0;
const EDGE: f64 = 8.0;
/// The picture behind the card reaches this far beyond it (three times the
/// blur in HoverCard.svelte), so its edges stay out of sight.
const MARGIN: f64 = 36.0;

const TICK: Duration = Duration::from_millis(33);
/// The page fades out in 250 ms; then the window goes.
const FADE_OUT: Duration = Duration::from_millis(280);
/// The gap between icon and card may be crossed in this time.
const GRACE: Duration = Duration::from_millis(300);
/// Moving towards the card keeps it, but no longer than this.
const HEADING_MAX: Duration = Duration::from_secs(1);
const BLOCKED: Duration = Duration::from_millis(1_500);

static OPEN: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
/// The card could not be made; the icon shows its text instead.
static BROKEN: AtomicBool = AtomicBool::new(false);
static SHARED: Mutex<Shared> = Mutex::new(Shared { icon: Area::EMPTY, running: false, blocked: None });

struct Shared {
    /// Where the icon was when the mouse was last on it.
    icon: Area,
    /// A thread watches the mouse.
    running: bool,
    /// After a click the card stays away until the mouse has left the icon,
    /// or until then (the tray may miss a quick leave).
    blocked: Option<Instant>,
}

impl Shared {
    fn blocked(&self) -> bool {
        self.blocked.is_some_and(|until| Instant::now() < until)
    }
}

fn shared() -> std::sync::MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

pub fn is_broken() -> bool {
    BROKEN.load(Ordering::SeqCst)
}

/// A rectangle on the screen in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    const EMPTY: Area = Area { left: 0, top: 0, right: 0, bottom: 0 };

    pub(crate) fn of(rect: &tauri::Rect) -> Self {
        let at = rect.position.to_physical::<f64>(1.0);
        let size = rect.size.to_physical::<f64>(1.0);
        Self {
            left: at.x.round() as i32,
            top: at.y.round() as i32,
            right: (at.x + size.width).round() as i32,
            bottom: (at.y + size.height).round() as i32,
        }
    }

    pub(crate) fn holds(&self, (x, y): (i32, i32), slack: i32) -> bool {
        x >= self.left - slack && x < self.right + slack && y >= self.top - slack && y < self.bottom + slack
    }

    fn with(&self, other: Area) -> Area {
        Area {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

/// Where the card goes: centred over the icon, above the taskbar, within the
/// work area of that screen.
fn place(icon: Area, work: Area, scale: f64) -> Area {
    let px = |v: f64| (v * scale).round() as i32;
    let (width, height) = (px(WIDTH), px(HEIGHT));
    let left = ((icon.left + icon.right - width) / 2).min(work.right - width - px(EDGE)).max(work.left + px(EDGE));
    let top = icon.top.min(work.bottom) - height - px(ABOVE);
    Area { left, top, right: left + width, bottom: top + height }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Stay,
    /// Off the icon and the card: fade out.
    Fade,
    /// Back on it while it fades: show it again.
    Return,
    /// Faded: take the window away.
    Gone,
}

/// Decides from the mouse alone whether the card stays.
struct Hover {
    card: Area,
    icon: Area,
    outside: Option<Instant>,
    fading: Option<Instant>,
    /// The mouse the last time it was on the icon. One that hasn't moved
    /// since hasn't left: the icon has. (Measuring starts, Windows shows its
    /// microphone sign, and the icons beside it move up.)
    seen: Option<(i32, i32)>,
    trail: std::collections::VecDeque<(i32, i32)>,
}

impl Hover {
    fn new(card: Area, icon: Area) -> Self {
        Self { card, icon, outside: None, fading: None, seen: None, trail: Default::default() }
    }

    fn below_card(&self, (x, y): (i32, i32)) -> bool {
        x >= self.card.left && x < self.card.right && y >= self.card.bottom
    }

    /// Moving up towards the card, compared with about 0.1 s ago; along the
    /// taskbar doesn't count.
    fn heading(&mut self, mouse: (i32, i32)) -> bool {
        self.trail.push_back(mouse);
        while self.trail.len() > 4 {
            self.trail.pop_front();
        }
        let from = self.trail[0];
        let up = from.1 - mouse.1;
        up >= 4 && up * 4 >= (mouse.0 - from.0).abs() && self.below_card(mouse)
    }

    fn step(&mut self, now: Instant, mouse: (i32, i32), dismissed: bool) -> Step {
        let on_icon = self.icon.holds(mouse, 1);
        if on_icon {
            self.seen = Some(mouse);
        }
        let on = on_icon || self.seen == Some(mouse) || self.card.holds(mouse, 0);
        let heading = self.heading(mouse) && self.outside.is_none_or(|t| now - t < HEADING_MAX);
        if let Some(since) = self.fading {
            if !dismissed && (on || heading) {
                self.fading = None;
                if on {
                    self.outside = None;
                }
                return Step::Return;
            }
            return if now - since >= FADE_OUT { Step::Gone } else { Step::Stay };
        }
        if dismissed {
            self.fading = Some(now);
            return Step::Fade;
        }
        if on {
            self.outside = None;
            return Step::Stay;
        }
        let since = *self.outside.get_or_insert(now);
        if heading {
            return Step::Stay;
        }
        // Onto the icon beside it the card goes at once; only the gap below
        // the card gets a moment.
        let on_way = mouse.1 < self.icon.top && self.below_card(mouse);
        if on_way && now - since < GRACE {
            return Step::Stay;
        }
        self.fading = Some(now);
        Step::Fade
    }
}

/// What the card shows besides the level.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CardState {
    connected: bool,
    muted: bool,
    silent: bool,
    clipped: bool,
    /// The word of the audio monitor, and which one it is.
    loudness: Option<&'static str>,
    loudness_class: Option<LoudnessClass>,
    /// Of the first linked microphone.
    battery: Option<BatteryView>,
    lang: &'static str,
}

impl CardState {
    fn of(snapshot: &Snapshot) -> Self {
        let source = snapshot.audio.source.as_ref();
        let signal = &snapshot.audio.signal;
        Self {
            connected: source.is_some(),
            muted: source.is_some_and(|s| s.muted == Some(true)),
            silent: signal.status == SignalStatus::Silent,
            clipped: signal.clipped_recently,
            loudness: signal.loudness,
            loudness_class: signal.loudness_class,
            battery: snapshot
                .transmitters
                .iter()
                .find(|x| x.connected == Some(true) && x.battery.is_some())
                .and_then(|x| x.battery.clone().map(|b| BatteryView { charging: b.charging || x.charging == Some(true), ..b })),
            lang: micdeck_core::lang::tr("de", "en"),
        }
    }
}

/// The picture behind the card, placed in logical px of the card.
#[derive(Clone, Serialize)]
struct Backdrop {
    url: String,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Serialize)]
struct Opening {
    state: CardState,
    backdrop: Option<Backdrop>,
}

/// New state for the open card.
pub fn snapshot(app: &AppHandle, snapshot: &Snapshot) {
    if is_open() {
        let _ = app.emit_to(LABEL, "micdeck:card-state", CardState::of(snapshot));
    }
}

/// Live level for the open card.
pub fn level(app: &AppHandle, frame: &LevelFrame) {
    if is_open() {
        let peak = frame.peak_dbfs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let _ = app.emit_to(LABEL, "micdeck:card-level", peak.max(-120.0));
    }
}

/// The mouse is on the icon. Called on the main thread: only hands over.
pub fn on_icon(app: &AppHandle, rect: &tauri::Rect) {
    let mut s = shared();
    if s.blocked() || is_broken() || crate::tray_menu_win::is_open() {
        return;
    }
    s.icon = Area::of(rect);
    if s.running {
        return;
    }
    s.running = true;
    drop(s);
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = run(&app) {
            log::warn!("no level card: {e}");
            BROKEN.store(true, Ordering::SeqCst);
        }
        OPEN.store(false, Ordering::SeqCst);
        crate::refresh_meter(&app);
        shared().running = false;
        if is_broken() {
            crate::redraw_tray(&app);
        }
    });
}

pub fn left_icon() {
    shared().blocked = None;
}

/// A click opens the window or the menu: the card makes room.
pub fn dismiss() {
    shared().blocked = Some(Instant::now() + BLOCKED);
}

fn run(app: &AppHandle) -> tauri::Result<()> {
    let window = window(app)?;
    // Right after the start the page may still be loading.
    let asked = Instant::now();
    while !READY.load(Ordering::SeqCst) {
        if asked.elapsed() > Duration::from_secs(10) {
            log::warn!("the level card's page did not load");
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    let (icon, blocked) = {
        let s = shared();
        (s.icon, s.blocked())
    };
    if blocked || !cursor().is_some_and(|m| icon.holds(m, 1)) {
        return Ok(());
    }

    let middle = ((icon.left + icon.right) / 2, (icon.top + icon.bottom) / 2);
    let Some(monitor) = app.monitor_from_point(middle.0.into(), middle.1.into())? else { return Ok(()) };
    let scale = monitor.scale_factor();
    let work = monitor.work_area();
    let work = Area {
        left: work.position.x,
        top: work.position.y,
        right: work.position.x + work.size.width as i32,
        bottom: work.position.y + work.size.height as i32,
    };
    let card = place(icon, work, scale);
    let backdrop = behind(card, scale);
    let hwnd = window.hwnd()?.0;
    show(hwnd, card);
    OPEN.store(true, Ordering::SeqCst);
    let state = CardState::of(&app.state::<Engine>().snapshot());
    app.emit_to(LABEL, "micdeck:card-open", Opening { state, backdrop })?;
    crate::refresh_meter(app);

    let mut hover = Hover::new(card, icon);
    let mut tick = 0u32;
    loop {
        std::thread::sleep(TICK);
        tick += 1;
        stay_on_top(hwnd);
        if tick.is_multiple_of(8)
            && let Some(rect) = crate::tray_rect(app)
        {
            // Both places count: the icon may move while the card is open.
            hover.icon = icon.with(Area::of(&rect));
        }
        let Some(mouse) = cursor() else { continue };
        match hover.step(Instant::now(), mouse, shared().blocked()) {
            Step::Stay => {}
            Step::Fade => app.emit_to(LABEL, "micdeck:card-show", false)?,
            Step::Return => app.emit_to(LABEL, "micdeck:card-show", true)?,
            Step::Gone => break,
        }
    }
    // The page empties itself, so the next opening starts clear.
    app.emit_to(LABEL, "micdeck:card-close", ())?;
    hide(hwnd);
    Ok(())
}

/// Loads the card's page a little after the start, so the first card opens as
/// fast as every other one. Hidden and empty it only takes some memory.
pub fn prepare(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        if let Err(e) = window(&app) {
            log::warn!("no level card: {e}");
            BROKEN.store(true, Ordering::SeqCst);
            crate::redraw_tray(&app);
        }
    });
}

/// The card's window; made once.
fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(window) = app.get_webview_window(LABEL) {
        return Ok(window);
    }
    app.once_any("micdeck:card-ready", |_| READY.store(true, Ordering::SeqCst));
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("card.html".into()))
        .title("MicDeck")
        .inner_size(WIDTH, HEIGHT)
        .visible(false)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .focusable(false)
        .build()
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetCursorPos(point: *mut [i32; 2]) -> i32;
    fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseDC(hwnd: *mut c_void, dc: *mut c_void) -> i32;
    fn SetWindowPos(hwnd: *mut c_void, after: *mut c_void, x: i32, y: i32, width: i32, height: i32, flags: u32) -> i32;
    fn GetWindow(hwnd: *mut c_void, which: u32) -> *mut c_void;
    fn IsWindowVisible(hwnd: *mut c_void) -> i32;
    fn GetWindowRect(hwnd: *mut c_void, rect: *mut [i32; 4]) -> i32;
    fn GetClassNameW(hwnd: *mut c_void, name: *mut u16, len: i32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: *mut c_void) -> *mut c_void;
    fn CreateCompatibleBitmap(dc: *mut c_void, width: i32, height: i32) -> *mut c_void;
    fn SelectObject(dc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn BitBlt(to: *mut c_void, x: i32, y: i32, w: i32, h: i32, from: *mut c_void, fx: i32, fy: i32, mode: u32) -> i32;
    fn GetDIBits(dc: *mut c_void, bitmap: *mut c_void, start: u32, lines: u32, bits: *mut u8, info: *mut u8, usage: u32) -> i32;
    fn DeleteObject(object: *mut c_void) -> i32;
    fn DeleteDC(dc: *mut c_void) -> i32;
}

pub(crate) fn cursor() -> Option<(i32, i32)> {
    let mut at = [0; 2];
    // SAFETY: `at` has the layout of POINT and outlives the call. It fails
    // while the lock screen is up.
    (unsafe { GetCursorPos(&mut at) } != 0).then_some((at[0], at[1]))
}

const NO_ACTIVATE: u32 = 0x0010;
const TOPMOST: isize = -1;

/// Windows sometimes opens an empty tooltip for the icon: a small grey box on
/// top of the card. The icon can't refuse it (Windows 11 ignores version 4 of
/// the tray messages), so the card goes above whatever covers it.
fn stay_on_top(hwnd: *mut c_void) {
    const NO_SIZE_NO_MOVE: u32 = 0x0001 | 0x0002;
    let Some(above) = covering(hwnd) else { return };
    // Once per start is enough to see in the log what it was.
    static NOTED: std::sync::Once = std::sync::Once::new();
    NOTED.call_once(|| log::info!("level card was covered by {above}"));
    // SAFETY: own window, as in `show`.
    unsafe {
        SetWindowPos(hwnd, TOPMOST as *mut c_void, 0, 0, 0, 0, NO_ACTIVATE | NO_SIZE_NO_MOVE);
    }
}

/// Class and size of a visible window that lies over part of `hwnd`.
fn covering(hwnd: *mut c_void) -> Option<String> {
    const PREVIOUS: u32 = 3;
    /// The order may change while it is read; never walk in circles.
    const MOST: usize = 500;
    let own = place_of(hwnd)?;
    let mut above = hwnd;
    for _ in 0..MOST {
        // SAFETY: a handle that is gone only makes the call fail.
        above = unsafe { GetWindow(above, PREVIOUS) };
        if above.is_null() {
            return None;
        }
        // SAFETY: as above.
        if unsafe { IsWindowVisible(above) } == 0 {
            continue;
        }
        let Some(at) = place_of(above) else { continue };
        if at.left < own.right && own.left < at.right && at.top < own.bottom && own.top < at.bottom {
            let mut name = [0u16; 64];
            // SAFETY: `name` has room for the given length.
            let len = unsafe { GetClassNameW(above, name.as_mut_ptr(), name.len() as i32) };
            let name = String::from_utf16_lossy(&name[..usize::try_from(len).unwrap_or(0)]);
            return Some(format!("{name} ({} × {} px)", at.right - at.left, at.bottom - at.top));
        }
    }
    None
}

fn place_of(hwnd: *mut c_void) -> Option<Area> {
    let mut at = [0; 4];
    // SAFETY: `at` has the layout of RECT and outlives the call.
    (unsafe { GetWindowRect(hwnd, &mut at) } != 0).then_some(Area { left: at[0], top: at[1], right: at[2], bottom: at[3] })
}

pub(crate) fn show(hwnd: *mut c_void, at: Area) {
    const SHOW_WINDOW: u32 = 0x0040;
    // SAFETY: own window, which lives as long as the program.
    unsafe {
        SetWindowPos(hwnd, TOPMOST as *mut c_void, at.left, at.top, at.right - at.left, at.bottom - at.top, NO_ACTIVATE | SHOW_WINDOW);
    }
}

pub(crate) fn hide(hwnd: *mut c_void) {
    // SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_HIDEWINDOW
    const HIDE: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0080;
    // SAFETY: as in `show`.
    unsafe {
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, NO_ACTIVATE | HIDE);
    }
}

/// A picture of the screen where the card will be, for its frosted glass. It
/// only goes to the card's own page and is gone when the card closes.
fn behind(card: Area, scale: f64) -> Option<Backdrop> {
    let margin = (MARGIN * scale).ceil() as i32;
    let (w, h) = (card.right - card.left + 2 * margin, card.bottom - card.top + 2 * margin);
    let bmp = screen(card.left - margin, card.top - margin, w, h)?;
    Some(Backdrop {
        url: format!("data:image/bmp;base64,{}", base64::engine::general_purpose::STANDARD.encode(bmp)),
        left: -f64::from(margin) / scale,
        top: -f64::from(margin) / scale,
        width: f64::from(w) / scale,
        height: f64::from(h) / scale,
    })
}

/// Part of the screen as a BMP file (32 bit, top row first).
fn screen(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
    const FILE: usize = 14;
    const INFO: usize = 40;
    const SRCCOPY: u32 = 0x00CC_0020;
    let pixels = usize::try_from(w).ok()? * usize::try_from(h).ok()? * 4;
    let mut bmp = Vec::with_capacity(FILE + INFO + pixels);
    bmp.extend(b"BM");
    for v in [(FILE + INFO + pixels) as u32, 0, (FILE + INFO) as u32, INFO as u32, w as u32, (-h) as u32] {
        bmp.extend(v.to_le_bytes());
    }
    bmp.extend(1u16.to_le_bytes());
    bmp.extend(32u16.to_le_bytes());
    bmp.resize(FILE + INFO + pixels, 0);
    let (head, bits) = bmp.split_at_mut(FILE + INFO);
    // SAFETY: every handle is released again; `bits` holds h rows of w pixels
    // of 4 bytes, as the header (a BITMAPINFOHEADER) says.
    let rows = unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bitmap);
        let copied = BitBlt(dc, 0, 0, w, h, screen, x, y, SRCCOPY);
        SelectObject(dc, old);
        let rows = if copied == 0 { 0 } else { GetDIBits(dc, bitmap, 0, h as u32, bits.as_mut_ptr(), head[FILE..].as_mut_ptr(), 0) };
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        rows
    };
    (rows == h).then_some(bmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: Area = Area { left: 2000, top: 1400, right: 2024, bottom: 1440 };
    const WORK: Area = Area { left: 0, top: 0, right: 2560, bottom: 1392 };

    /// Runs the mouse through `path` (ms, x, y), one step per entry.
    fn steps(path: &[(u64, i32, i32)]) -> Vec<Step> {
        let start = Instant::now();
        let mut hover = Hover::new(place(ICON, WORK, 1.0), ICON);
        path.iter().map(|&(ms, x, y)| hover.step(start + Duration::from_millis(ms), (x, y), false)).collect()
    }

    /// Two real windows far outside the screen: the later one covers the
    /// first, until the first goes above it.
    #[test]
    fn goes_above_what_covers_it() {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn CreateWindowExW(
                ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
                parent: *mut c_void, menu: *mut c_void, instance: *mut c_void, param: *const c_void,
            ) -> *mut c_void;
            fn DestroyWindow(hwnd: *mut c_void) -> i32;
        }
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let window = |x: i32, w: i32, h: i32| {
            // WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, WS_POPUP | WS_VISIBLE
            // SAFETY: a plain window of Windows' own class.
            let hwnd = unsafe {
                CreateWindowExW(
                    0x0800_0088, class.as_ptr(), std::ptr::null(), 0x9000_0000, x, -30_000, w, h,
                    std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(),
                )
            };
            assert!(!hwnd.is_null());
            show(hwnd, Area { left: x, top: -30_000, right: x + w, bottom: -30_000 + h });
            hwnd
        };
        let card = window(-30_000, 372, 132);
        let beside = window(-29_000, 18, 15);
        assert_eq!(covering(card), None);
        let tip = window(-29_800, 18, 15);
        assert_eq!(covering(card).as_deref(), Some("Static (18 × 15 px)"));
        stay_on_top(card);
        assert_eq!(covering(card), None);
        assert!(covering(tip).is_some());
        for hwnd in [card, beside, tip] {
            // SAFETY: made above on this thread.
            unsafe { DestroyWindow(hwnd) };
        }
    }

    #[test]
    fn sits_above_the_taskbar_and_on_the_screen() {
        let card = place(ICON, WORK, 1.0);
        assert_eq!(card, Area { left: 1826, top: 1248, right: 2198, bottom: 1380 });
        let corner = Area { left: 2530, right: 2554, ..ICON };
        assert_eq!(place(corner, WORK, 1.0).right, 2552);
        assert_eq!(place(ICON, WORK, 1.5).bottom, 1392 - 18);
    }

    #[test]
    fn goes_at_once_beside_the_icon() {
        assert_eq!(steps(&[(0, 2010, 1420), (33, 2040, 1420)]), [Step::Stay, Step::Fade]);
    }

    #[test]
    fn the_gap_below_the_card_gets_a_moment() {
        let path = [(0, 2010, 1420), (33, 2010, 1390), (233, 2010, 1390), (266, 2010, 1390), (300, 2010, 1390), (400, 2010, 1390)];
        assert_eq!(steps(&path), [Step::Stay, Step::Stay, Step::Stay, Step::Stay, Step::Stay, Step::Fade]);
    }

    #[test]
    fn stays_on_the_card() {
        assert_eq!(steps(&[(0, 2010, 1420), (33, 2010, 1385), (66, 2010, 1300), (9_000, 1900, 1260)]), [Step::Stay; 4]);
    }

    #[test]
    fn landing_on_it_while_it_fades_brings_it_back() {
        let path = [(0, 2010, 1420), (33, 2040, 1420), (100, 2010, 1300), (133, 2010, 1300)];
        assert_eq!(steps(&path), [Step::Stay, Step::Fade, Step::Return, Step::Stay]);
        assert_eq!(steps(&[(0, 2010, 1420), (33, 2040, 1420), (100, 2300, 900), (320, 2300, 900)])[2..], [Step::Stay, Step::Gone]);
    }

    #[test]
    fn a_resting_mouse_has_not_left_when_the_icon_moves() {
        let mut hover = Hover::new(place(ICON, WORK, 1.0), ICON);
        let now = Instant::now();
        assert_eq!(hover.step(now, (2010, 1420), false), Step::Stay);
        hover.icon = Area { left: 1960, right: 1984, ..ICON };
        assert_eq!(hover.step(now + TICK, (2010, 1420), false), Step::Stay);
        assert_eq!(hover.step(now + 2 * TICK, (2012, 1420), false), Step::Fade);
    }

    #[test]
    fn a_click_sends_it_away_for_good() {
        let mut hover = Hover::new(place(ICON, WORK, 1.0), ICON);
        let now = Instant::now();
        assert_eq!(hover.step(now, (2010, 1420), true), Step::Fade);
        assert_eq!(hover.step(now + TICK, (2010, 1420), true), Step::Stay);
        assert_eq!(hover.step(now + FADE_OUT, (2010, 1420), true), Step::Gone);
    }
}
