//! Tray icon on Windows (Tauri's own tray): the MicDeck icon in the status
//! colour (a turning spinner while loading, a short shiver when the microphone
//! is muted or live again, `tray_shake_win.rs`), the level card while the mouse is
//! on it (`level_card_win.rs`), left click shows or hides the window, right
//! click opens MicDeck's own menu (`tray_menu_win.rs`). Windows' plain menu is
//! only built if that one can't be shown.

use std::ffi::c_void;
use std::fmt;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use micdeck_core::lang::tr;
use micdeck_core::Level;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::level_card_win;
use crate::tray_menu_win::{self, Action};
use crate::tray_shake_win;

pub struct MicTray {
    pub app: AppHandle,
    pub level: Level,
    pub title: String,
    pub detail: String,
    pub dictation: DictationPhase,
    /// The DJI input is muted (`None`: no input to mute).
    pub muted: Option<bool>,
    /// Live level for the tooltip; `None` while nothing is measured.
    pub level_text: Option<String>,
    /// Linux only (Cinnamon applet); never set on Windows.
    pub hidden: bool,
    /// Inputs to choose the default microphone from: endpoint id, label.
    pub inputs: Vec<(String, String)>,
    /// Endpoint id of the current default input.
    pub input: Option<String>,
}

/// The peak level as a small bar for the tooltip, e.g. `▮▮▮▮▮▮▯▯▯▯▯▯  −31 dBFS`.
pub fn level_text(dbfs: f32) -> String {
    const CELLS: usize = 12;
    const FLOOR: f32 = -60.0;
    if !dbfs.is_finite() || dbfs <= FLOOR {
        return format!("{}  −∞ dBFS", "▯".repeat(CELLS));
    }
    let filled = (((dbfs - FLOOR) / -FLOOR) * CELLS as f32).round().clamp(0.0, CELLS as f32) as usize;
    let value = (dbfs.round() as i32).to_string().replace('-', "−");
    format!("{}{}  {value} dBFS", "▮".repeat(filled), "▯".repeat(CELLS - filled))
}

/// Kept for the shared code in `main.rs`; on Windows the icon stays `Idle`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DictationPhase {
    Idle,
    Recording { since: Instant },
    Sending { since: Instant },
    Sent { since: Instant },
}

pub const SENT_SHOWN: Duration = Duration::from_millis(1_500);

impl DictationPhase {
    pub fn animated(self) -> bool {
        matches!(self, DictationPhase::Recording { .. } | DictationPhase::Sent { .. })
    }
}

/// Sizes the icons come in (made by `icons/make_icons.py`).
const SIZES: [u32; 5] = [16, 22, 24, 32, 48];

macro_rules! sizes {
    ($name:literal) => {
        [
            include_bytes!(concat!("../icons/tray/", $name, "-16.rgba")).as_slice(),
            include_bytes!(concat!("../icons/tray/", $name, "-22.rgba")).as_slice(),
            include_bytes!(concat!("../icons/tray/", $name, "-24.rgba")).as_slice(),
            include_bytes!(concat!("../icons/tray/", $name, "-32.rgba")).as_slice(),
            include_bytes!(concat!("../icons/tray/", $name, "-48.rgba")).as_slice(),
        ]
    };
}

static BITMAPS: [(&str, [&[u8]; 5]); 5] =
    [("ok", sizes!("ok")), ("warn", sizes!("warn")), ("error", sizes!("error")), ("pending", sizes!("pending")), ("muted", sizes!("muted-ring"))];

/// The loading animation: `SPIN_FRAMES` frames per size, one after another.
static SPINNER: [&[u8]; 5] = sizes!("pending-anim");

const SPIN_FRAMES: usize = 12;
const SPIN_FRAME_MS: u128 = 100;

/// The loading frame to show now.
fn spin_frame() -> usize {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    (START.get_or_init(Instant::now).elapsed().as_millis() / SPIN_FRAME_MS) as usize % SPIN_FRAMES
}

/// Index into `SIZES` for the notification area: the small-icon size of the
/// screen's scaling (16 px at 100 %, 24 at 150 %, 32 at 200 %), never scaled up.
fn size_index() -> usize {
    #[link(name = "user32")]
    unsafe extern "system" {
        safe fn GetSystemMetrics(index: i32) -> i32;
    }
    const SM_CXSMICON: i32 = 49;
    let want = GetSystemMetrics(SM_CXSMICON).max(16) as u32;
    SIZES.iter().position(|&s| s >= want).unwrap_or(SIZES.len() - 1)
}

/// Windows' setting "Animation effects".
fn animations_on() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, flags: u32) -> i32;
    }
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    let mut on = 1i32;
    // SAFETY: writes one BOOL into `on`.
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    ok == 0 || on != 0
}

/// What the icon currently shows; only a change touches the tray.
#[derive(Clone, PartialEq)]
struct Look {
    icon: &'static str,
    /// Frame of the loading animation (0 unless the icon is "pending").
    frame: usize,
    tooltip: String,
    muted: Option<bool>,
    inputs: Vec<(String, String)>,
    input: Option<String>,
    lang: &'static str,
    /// Windows' own menu, because ours can't be shown.
    plain_menu: bool,
}

impl Look {
    /// The microphone was just muted or is live again: the icon shivers from
    /// `old` to this look. Not while loading, and not for a new device.
    fn shakes_after(&self, old: &Look) -> bool {
        let flipped = matches!((old.muted, self.muted), (Some(a), Some(b)) if a != b);
        flipped && old.icon != self.icon && old.icon != "pending" && self.icon != "pending"
    }

    fn menu_state(&self) -> tray_menu_win::State {
        let input = |(name, label): &(String, String)| tray_menu_win::Input {
            name: name.clone(),
            label: label.clone(),
            current: self.input.as_ref() == Some(name),
        };
        tray_menu_win::State { lang: self.lang, muted: self.muted, inputs: self.inputs.iter().map(input).collect() }
    }
}

impl MicTray {
    /// Needs a redraw timer: the loading spinner turns.
    pub fn animated(&self) -> bool {
        self.dictation.animated() || self.icon_name() == "pending"
    }

    fn icon_name(&self) -> &'static str {
        if self.muted == Some(true) {
            return "muted";
        }
        match self.level {
            Level::Ok => "ok",
            Level::Warn => "warn",
            Level::Error => "error",
            Level::Pending => "pending",
        }
    }

    /// Text beside the icon, only if the level card can't be shown.
    fn tooltip(&self) -> String {
        if !level_card_win::is_broken() {
            return String::new();
        }
        // The live level answers "is sound coming in?" at a glance.
        let second = match (self.muted, &self.level_text) {
            (Some(true), _) => tr("Stummgeschaltet", "Muted").to_string(),
            (_, Some(level)) => level.clone(),
            _ => self.detail.clone(),
        };
        let mut tooltip = format!("MicDeck – {}", self.title);
        if !second.is_empty() {
            tooltip.push('\n');
            tooltip.push_str(&second);
        }
        // Windows cuts tooltips at 127 characters.
        if tooltip.chars().count() > 127 {
            tooltip = tooltip.chars().take(126).collect::<String>() + "…";
        }
        tooltip
    }

    fn look(&self) -> Look {
        let icon = self.icon_name();
        Look {
            icon,
            frame: if icon == "pending" { spin_frame() } else { 0 },
            tooltip: self.tooltip(),
            muted: self.muted,
            inputs: self.inputs.clone(),
            input: self.input.clone(),
            lang: tr("de", "en"),
            plain_menu: tray_menu_win::is_broken(),
        }
    }

    pub fn spawn(self) -> Result<Handle<MicTray>, TrayError> {
        let app = self.app.clone();
        let look = self.look();
        let icon = TrayIconBuilder::with_id("micdeck")
            .icon(image(look.icon, look.frame))
            .tooltip(&look.tooltip)
            .show_menu_on_left_click(false)
            .on_tray_icon_event(|tray, event| {
                let app = tray.app_handle();
                match event {
                    TrayIconEvent::Enter { rect, .. } | TrayIconEvent::Move { rect, .. } => {
                        tray_menu_win::prepare(app);
                        level_card_win::on_icon(app, &rect);
                    }
                    TrayIconEvent::Leave { .. } => level_card_win::left_icon(),
                    TrayIconEvent::Click { button, button_state, rect, .. } => {
                        level_card_win::dismiss();
                        if button == MouseButton::Left && button_state == MouseButtonState::Up {
                            let app = app.clone();
                            std::thread::spawn(move || crate::toggle_window(&app));
                        } else if button == MouseButton::Right
                            && button_state == MouseButtonState::Up
                            && let Some(look) = handle(app).and_then(|h| h.update(|t| t.look()))
                        {
                            tray_menu_win::open(app, &rect, look.menu_state());
                        }
                    }
                    _ => {}
                }
            })
            .on_menu_event(on_menu)
            .build(&app)
            .map_err(TrayError)?;
        Ok(Handle { tray: Arc::new(Mutex::new(self)), icon, shown: Arc::new(Mutex::new(Some(look))), drawing: Arc::default() })
    }
}

/// One picture of the shiver. Drawn from the 32 px icons, which look like
/// the smaller ones but have more detail to move.
fn shake_image(from: &str, to: &str, t: f32) -> Image<'static> {
    const SOURCE: usize = 3;
    let out = SIZES[size_index()];
    let icon = |name: &str| BITMAPS.iter().find(|(n, _)| *n == name).map_or(&[][..], |(_, b)| b[SOURCE]);
    Image::new_owned(tray_shake_win::frame(icon(from), icon(to), SIZES[SOURCE], out, t), out, out)
}

fn image(name: &str, frame: usize) -> Image<'static> {
    let i = size_index();
    let size = SIZES[i];
    let rgba = if name == "pending" {
        let len = (size * size * 4) as usize;
        &SPINNER[i][frame * len..(frame + 1) * len]
    } else {
        BITMAPS.iter().find(|(n, _)| *n == name).map_or(&[][..], |(_, b)| b[i])
    };
    Image::new_owned(rgba.to_vec(), size, size)
}

/// Menu ids of the input entries: `input:<index into Look::inputs>`.
const INPUT_PREFIX: &str = "input:";

fn menu(app: &AppHandle, look: &Look) -> tauri::Result<Menu<Wry>> {
    let mute_label = if look.muted == Some(true) { tr("Stummschaltung aufheben", "Unmute") } else { tr("Stummschalten", "Mute") };
    let inputs: Vec<CheckMenuItem<Wry>> = look
        .inputs
        .iter()
        .enumerate()
        .map(|(i, (name, label))| {
            CheckMenuItem::with_id(app, format!("{INPUT_PREFIX}{i}"), label, true, look.input.as_ref() == Some(name), None::<&str>)
        })
        .collect::<tauri::Result<_>>()?;
    let input_refs: Vec<&dyn IsMenuItem<Wry>> = inputs.iter().map(|i| i as &dyn IsMenuItem<Wry>).collect();
    let input_menu = Submenu::with_items(app, tr("Audioeingang", "Audio input"), !inputs.is_empty(), &input_refs)?;
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", tr("MicDeck öffnen", "Open MicDeck"), true, None::<&str>)?,
            &MenuItem::with_id(app, "mute", mute_label, look.muted.is_some(), None::<&str>)?,
            &input_menu,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", tr("Beenden", "Quit"), true, None::<&str>)?,
        ],
    )
}

fn handle(app: &AppHandle) -> Option<Handle<MicTray>> {
    app.try_state::<crate::TrayState>().and_then(|t| t.0.clone())
}

/// Page with the newest installer, for the version line of the menu.
const DOWNLOAD: &str = "https://github.com/Hendrik4K/micdeck/releases/latest";

/// Does what was chosen in the menu. Window and audio calls wait for the main
/// thread, which may be the caller: they get a thread of their own.
pub fn act(app: &AppHandle, action: Action) {
    let handle = handle(app);
    let app = app.clone();
    std::thread::spawn(move || match action {
        Action::Open => crate::show_window(&app),
        Action::Mute => {
            let muted = handle.and_then(|h| h.update(|t| t.muted)).flatten();
            crate::user_mute(&app, muted != Some(true));
        }
        Action::Input(name) => {
            let _ = crate::choose_input(&app, &name);
        }
        Action::Download => browse(DOWNLOAD),
        Action::Quit => app.exit(0),
        Action::Close => {}
    });
}

/// Opens a page in the default browser.
fn browse(url: &str) {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(hwnd: *mut c_void, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> isize;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, url) = (wide("open"), wide(url));
    // SAFETY: both strings end with a zero and outlive the call.
    let code = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), url.as_ptr(), null(), null(), 1) };
    if code <= 32 {
        log::warn!("cannot open the browser: {code}");
    }
}

/// Windows' own menu.
fn on_menu(app: &AppHandle, event: MenuEvent) {
    let action = match event.id().as_ref() {
        "open" => Some(Action::Open),
        "mute" => Some(Action::Mute),
        "quit" => Some(Action::Quit),
        other => other
            .strip_prefix(INPUT_PREFIX)
            .and_then(|i| i.parse::<usize>().ok())
            .and_then(|i| handle(app)?.update(|t| t.inputs.get(i).map(|(n, _)| n.clone()))?)
            .map(Action::Input),
    };
    if let Some(action) = action {
        act(app, action);
    }
    // Redraw, so a check mark the click flipped matches the real state again.
    if let Some(h) = handle(app) {
        h.redraw_menu();
    }
}

/// Like `ksni::blocking::Handle`: change the tray's state, and the icon follows.
pub struct Handle<T> {
    tray: Arc<Mutex<T>>,
    icon: TrayIcon,
    shown: Arc<Mutex<Option<Look>>>,
    /// Counts changes of the icon, so a running shiver notices a newer one.
    drawing: Arc<AtomicU32>,
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        Self { tray: self.tray.clone(), icon: self.icon.clone(), shown: self.shown.clone(), drawing: self.drawing.clone() }
    }
}

impl Handle<MicTray> {
    pub fn update<R>(&self, f: impl FnOnce(&mut MicTray) -> R) -> Option<R> {
        // Never hold the lock while talking to the tray: that runs on the
        // main thread, which may be waiting for this lock in `on_menu`.
        let (result, look, app) = {
            let mut tray = self.tray.lock().unwrap_or_else(|p| p.into_inner());
            let result = f(&mut tray);
            (result, tray.look(), tray.app.clone())
        };
        let mut shown = self.shown.lock().unwrap_or_else(|p| p.into_inner());
        if shown.as_ref() != Some(&look) {
            let old = shown.replace(look.clone());
            drop(shown);
            if old.as_ref().is_none_or(|o| o.icon != look.icon || o.frame != look.frame) {
                let drawing = self.drawing.fetch_add(1, Ordering::SeqCst) + 1;
                match &old {
                    Some(old) if look.shakes_after(old) && animations_on() => self.shake(drawing, old.icon, look.icon),
                    _ => {
                        let _ = self.icon.set_icon(Some(image(look.icon, look.frame)));
                    }
                }
            }
            if old.as_ref().is_none_or(|o| o.tooltip != look.tooltip) {
                let _ = self.icon.set_tooltip(Some(&look.tooltip));
            }
            let menu_changed = old
                .as_ref()
                .is_none_or(|o| o.muted != look.muted || o.inputs != look.inputs || o.input != look.input || o.lang != look.lang || o.plain_menu != look.plain_menu);
            if menu_changed {
                tray_menu_win::update(&app, look.menu_state());
                if look.plain_menu && let Ok(m) = menu(&app, &look) {
                    let _ = self.icon.set_menu(Some(m));
                }
            }
        }
        Some(result)
    }

    /// Lets the icon shiver from one look to the next, on a thread of its own
    /// that lives for less than a second.
    fn shake(&self, drawing: u32, from: &'static str, to: &'static str) {
        let handle = self.clone();
        let run = move || {
            let start = Instant::now();
            let newest = || handle.drawing.load(Ordering::SeqCst) == drawing;
            loop {
                let t = start.elapsed().as_secs_f32() / tray_shake_win::LENGTH.as_secs_f32();
                if t >= 1.0 || !newest() {
                    break;
                }
                let _ = handle.icon.set_icon(Some(shake_image(from, to, t)));
                std::thread::sleep(tray_shake_win::STEP);
            }
            // Always ends with what is right now. A newer change may have
            // drawn its icon just before the last picture from here.
            let shown = handle.shown.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|l| (l.icon, l.frame));
            if let Some((icon, frame)) = shown {
                let _ = handle.icon.set_icon(Some(image(icon, frame)));
            }
        };
        if let Err(e) = std::thread::Builder::new().name("tray-shake".into()).spawn(run) {
            log::warn!("tray icon cannot shake: {e}");
            let _ = self.icon.set_icon(Some(image(to, 0)));
        }
    }

    fn redraw_menu(&self) {
        let look = self.shown.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let app = self.tray.lock().unwrap_or_else(|p| p.into_inner()).app.clone();
        if let Some(look) = look
            && let Ok(m) = menu(&app, &look)
        {
            let _ = self.icon.set_menu(Some(m));
        }
    }

    pub fn is_closed(&self) -> bool {
        false
    }
}

#[derive(Debug)]
pub struct TrayError(tauri::Error);

impl fmt::Display for TrayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(icon: &'static str, muted: Option<bool>) -> Look {
        Look { icon, frame: 0, tooltip: String::new(), muted, inputs: vec![], input: None, lang: "de", plain_menu: false }
    }

    #[test]
    fn shakes_only_when_the_mute_switches() {
        let (live, muted) = (look("ok", Some(false)), look("muted", Some(true)));
        assert!(muted.shakes_after(&live) && live.shakes_after(&muted));
        assert!(!look("warn", Some(false)).shakes_after(&live), "another status");
        assert!(!muted.shakes_after(&look("error", None)), "a device that was just plugged in");
        assert!(!muted.shakes_after(&look("pending", Some(false))), "loading");
    }

    /// Writes the pictures of the shiver to `target/shake` for a look at them:
    /// `cargo test -p micdeck -- --ignored shake_pictures`.
    #[test]
    #[ignore = "writes files"]
    fn shake_pictures() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shake");
        std::fs::create_dir_all(&dir).unwrap();
        let icon = |name: &str| BITMAPS.iter().find(|(n, _)| *n == name).unwrap().1[3];
        let steps = (tray_shake_win::LENGTH.as_millis() / tray_shake_win::STEP.as_millis()) as usize;
        for (name, from, to) in [("mute", "ok", "muted"), ("unmute", "muted", "ok")] {
            for out in [16, 32, 128] {
                let all: Vec<u8> = (0..=steps).flat_map(|i| tray_shake_win::frame(icon(from), icon(to), 32, out, i as f32 / steps as f32)).collect();
                std::fs::write(dir.join(format!("{name}-{out}.rgba")), all).unwrap();
            }
        }
    }

    #[test]
    fn every_icon_has_all_sizes_and_frames() {
        for (name, sizes) in &BITMAPS {
            for (bytes, size) in sizes.iter().zip(SIZES) {
                assert_eq!(bytes.len(), (size * size * 4) as usize, "{name} {size}");
            }
        }
        for (bytes, size) in SPINNER.iter().zip(SIZES) {
            assert_eq!(bytes.len(), (size * size * 4) as usize * SPIN_FRAMES, "spinner {size}");
        }
    }
}
