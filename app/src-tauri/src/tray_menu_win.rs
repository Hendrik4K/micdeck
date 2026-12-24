//! The right-click menu of the taskbar icon on Windows, in MicDeck's own look.
//! Layout and motion follow the tray menu of Pi Relay: version line on top
//! (a click looks for updates), plain entries, a red "Quit" at the foot.
//!
//! The menu is a page of its own (menu.html) in a small see-through window,
//! like the level card. The page is loaded when the mouse first comes near
//! the icon. Closed it is empty, so nothing is drawn; a thread only runs while
//! the menu is open and closes it on a click elsewhere or when another window
//! comes to the front.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Listener, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::level_card_win::{cursor, hide, show, Area};

const LABEL: &str = "menu";
/// Logical px, as in TrayMenu.svelte. The page draws its shadow into a margin
/// around the menu.
const WIDTH: f64 = 264.0;
const MARGIN: f64 = 12.0;
/// Version line, three entries, "Quit", the space between them, the border.
const HEIGHT: f64 = 46.0 + 3.0 * 32.0 + 42.0 + 2.0 * 6.0 + 2.0;
/// The opened list of inputs; a longer one scrolls.
const INPUT: f64 = 30.0;
const INPUTS_SHOWN: usize = 8;
const EDGE: f64 = 8.0;

const TICK: Duration = Duration::from_millis(40);
/// The page fades out in 120 ms; then the window goes.
const FADE_OUT: Duration = Duration::from_millis(140);

static OPEN: AtomicBool = AtomicBool::new(false);
static CLOSE: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
/// The menu could not be made; the icon gets Windows' own menu instead.
static BROKEN: AtomicBool = AtomicBool::new(false);

pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

pub fn is_broken() -> bool {
    BROKEN.load(Ordering::SeqCst)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Input {
    pub name: String,
    pub label: String,
    pub current: bool,
}

/// What the menu shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct State {
    pub lang: &'static str,
    /// `None`: no input to mute.
    pub muted: Option<bool>,
    pub inputs: Vec<Input>,
}

/// What was clicked in the menu.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "what", content = "name", rename_all = "camelCase")]
pub enum Action {
    Open,
    Mute,
    /// Make this input the default microphone.
    Input(String),
    /// Show the download page of the newest version.
    Download,
    Quit,
    /// Esc, or a click beside the menu.
    Close,
}

/// New state for the open menu.
pub fn update(app: &AppHandle, state: State) {
    if is_open() {
        let _ = app.emit_to(LABEL, "micdeck:menu-state", state);
    }
}

/// Loads the page once, ahead of the first right click.
pub fn prepare(app: &AppHandle) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let app = app.clone();
    ONCE.call_once(|| {
        std::thread::spawn(move || {
            if let Err(e) = window(&app) {
                broken(&app, &e);
            }
        });
    });
}

fn broken(app: &AppHandle, e: &dyn std::fmt::Display) {
    log::warn!("no tray menu: {e}");
    BROKEN.store(true, Ordering::SeqCst);
    crate::redraw_tray(app);
}

/// Opens the menu over the icon. Called on the main thread: only hands over.
pub fn open(app: &AppHandle, rect: &tauri::Rect, state: State) {
    if is_broken() || OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    CLOSE.store(false, Ordering::SeqCst);
    let (app, icon) = (app.clone(), Area::of(rect));
    std::thread::spawn(move || {
        if let Err(e) = run(&app, icon, state) {
            broken(&app, &e);
        }
        OPEN.store(false, Ordering::SeqCst);
    });
}

fn close() {
    CLOSE.store(true, Ordering::SeqCst);
}

/// Where the window goes: the menu centred over the icon, just above the
/// taskbar, within the work area of that screen.
fn place(icon: Area, work: Area, scale: f64, inputs: usize) -> Area {
    let px = |v: f64| (v * scale).round() as i32;
    let width = px(WIDTH + 2.0 * MARGIN);
    let height = px(HEIGHT + 2.0 * MARGIN + INPUT * inputs.min(INPUTS_SHOWN) as f64);
    let spare = px(EDGE - MARGIN);
    let left = ((icon.left + icon.right - width) / 2).min(work.right - width - spare).max(work.left + spare);
    let top = (icon.top.min(work.bottom) - height).max(work.top);
    Area { left, top, right: left + width, bottom: top + height }
}

fn run(app: &AppHandle, icon: Area, state: State) -> tauri::Result<()> {
    let window = window(app)?;
    let asked = Instant::now();
    while !READY.load(Ordering::SeqCst) {
        if asked.elapsed() > Duration::from_secs(10) {
            // From the next click on it is Windows' own menu.
            broken(app, &"its page did not load");
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    let middle = ((icon.left + icon.right) / 2, (icon.top + icon.bottom) / 2);
    let Some(monitor) = app.monitor_from_point(middle.0.into(), middle.1.into())? else { return Ok(()) };
    let work = monitor.work_area();
    let work = Area {
        left: work.position.x,
        top: work.position.y,
        right: work.position.x + work.size.width as i32,
        bottom: work.position.y + work.size.height as i32,
    };
    let hwnd = window.hwnd()?.0;
    let at = place(icon, work, monitor.scale_factor(), state.inputs.len());
    show(hwnd, at);
    app.emit_to(LABEL, "micdeck:menu-open", state)?;
    // To the front, so the keys work. Windows may refuse; then a click
    // elsewhere still closes the menu. (`window.set_focus` does nothing for a
    // window that wasn't shown through Tauri.)
    // SAFETY: own window, which lives as long as the program.
    if unsafe { SetForegroundWindow(hwnd) } != 0 {
        // Without it the mouse still works.
        let _ = window.as_ref().set_focus();
    }

    let mut front = false;
    let mut held = true;
    while !CLOSE.load(Ordering::SeqCst) {
        std::thread::sleep(TICK);
        // SAFETY: no arguments; the handle is only compared.
        if unsafe { GetForegroundWindow() } == hwnd {
            front = true;
        } else if front {
            break;
        }
        // The click that opened it may still be down.
        let down = button_down();
        if down && !held && cursor().is_some_and(|mouse| !at.holds(mouse, 0)) {
            break;
        }
        held = down;
    }
    app.emit_to(LABEL, "micdeck:menu-fade", ())?;
    std::thread::sleep(FADE_OUT);
    // The page empties itself, so the next opening starts clear.
    app.emit_to(LABEL, "micdeck:menu-close", ())?;
    hide(hwnd);
    Ok(())
}

/// Left, right or middle mouse button.
fn button_down() -> bool {
    [1, 2, 4].iter().any(|&key| GetAsyncKeyState(key) < 0)
}

/// The menu's window; made once.
fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(window) = app.get_webview_window(LABEL) {
        return Ok(window);
    }
    app.once_any("micdeck:menu-ready", |_| READY.store(true, Ordering::SeqCst));
    let handle = app.clone();
    app.listen_any("micdeck:menu-do", move |event| {
        if !is_open() {
            return;
        }
        match serde_json::from_str::<Action>(event.payload()) {
            Ok(action) => {
                close();
                crate::tray::act(&handle, action);
            }
            Err(e) => log::warn!("tray menu: {e}"),
        }
    });
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("menu.html".into()))
        .title("MicDeck")
        .inner_size(WIDTH + 2.0 * MARGIN, HEIGHT + 2.0 * MARGIN)
        .visible(false)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .build()
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> *mut c_void;
    fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    safe fn GetAsyncKeyState(key: i32) -> i16;
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Area = Area { left: 0, top: 0, right: 2560, bottom: 1392 };

    #[test]
    fn sits_on_the_taskbar_and_stays_on_the_screen() {
        let icon = Area { left: 2000, top: 1400, right: 2024, bottom: 1440 };
        let at = place(icon, WORK, 1.0, 0);
        assert_eq!((at.left + at.right) / 2, 2012);
        assert_eq!(at.bottom, 1392);
        // The menu itself, without its margin, keeps 8 px from the edge.
        let corner = Area { left: 2530, right: 2554, ..icon };
        assert_eq!(place(corner, WORK, 1.0, 0).right - 12, 2560 - 8);
        assert_eq!(place(icon, WORK, 1.0, 3).top, at.top - 90);
        assert_eq!(place(icon, WORK, 1.0, 50), place(icon, WORK, 1.0, 8));
    }

    #[test]
    fn a_low_screen_keeps_the_top_in_sight() {
        let work = Area { bottom: 300, ..WORK };
        let icon = Area { left: 100, top: 310, right: 124, bottom: 340 };
        assert_eq!(place(icon, work, 1.5, 8).top, 0);
    }

    #[test]
    fn reads_what_the_page_sends() {
        let read = |s: &str| serde_json::from_str::<Action>(s).ok();
        assert_eq!(read(r#"{"what":"mute"}"#), Some(Action::Mute));
        assert_eq!(read(r#"{"what":"input","name":"{0.0.1}"}"#), Some(Action::Input("{0.0.1}".into())));
        assert_eq!(read(r#"{"what":"format"}"#), None);
    }
}
