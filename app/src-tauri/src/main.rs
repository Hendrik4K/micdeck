//! MicDeck desktop app: shows whether the DJI Mic Mini is connected, switched
//! on and actually delivering sound to the PC.

// A release build on Windows is a window app: no console window next to it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod device_images;
mod device_log;
#[cfg_attr(windows, path = "dictation_win.rs")]
mod dictation;
mod engine;
#[cfg(windows)]
mod level_card_win;
#[cfg(windows)]
mod mute_sound_win;
#[cfg_attr(windows, path = "panel_bus_win.rs")]
mod panel_bus;
mod settings;
#[cfg_attr(windows, path = "setup_win.rs")]
mod setup;
#[cfg_attr(windows, path = "tray_win.rs")]
mod tray;
#[cfg(windows)]
mod autostart_win;
#[cfg(windows)]
mod tray_menu_win;
#[cfg(windows)]
mod tray_shake_win;
#[cfg(windows)]
mod window_frame_win;
#[cfg(windows)]
mod window_rest_win;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(windows)]
use audio_win::volume_key::VolumeKey;
use engine::{Engine, Mode, Output};
#[cfg(target_os = "linux")]
use ksni::blocking::{Handle, TrayMethods};
use micdeck_core::Snapshot;
use settings::{AppSetting, AppSettingsView};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
#[cfg(windows)]
use tray::Handle;

type SharedSettings = Mutex<settings::Settings>;

/// The window is on screen. Level frames only go to the page while it is.
static WINDOW_VISIBLE: AtomicBool = AtomicBool::new(false);

/// The level is measured while the window shows it or the Cinnamon applet
/// does (its ring and menu). A plain tray icon doesn't keep the microphone
/// open: on GNOME and KDE that would light the "microphone in use" sign. On
/// Windows the level card measures while it is open.
fn refresh_meter(app: &AppHandle) {
    #[cfg(windows)]
    let card = level_card_win::is_open();
    #[cfg(not(windows))]
    let card = false;
    let wanted = WINDOW_METER.load(Ordering::SeqCst) || card || panel_bus::applet_present();
    app.state::<Engine>().set_meter_wanted(wanted);
}

/// The window shows a level.
static WINDOW_METER: AtomicBool = AtomicBool::new(false);

/// Peak since the tooltip was last refreshed (at most every 250 ms).
struct TrayMeter {
    since: Option<Instant>,
    peak: f32,
    shown: String,
}
static TRAY_METER: Mutex<TrayMeter> = Mutex::new(TrayMeter { since: None, peak: f32::NEG_INFINITY, shown: String::new() });

fn tray_level(app: &AppHandle, frame: &micdeck_core::LevelFrame) {
    let peak = frame.peak_dbfs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut meter = TRAY_METER.lock().unwrap_or_else(|p| p.into_inner());
    meter.peak = meter.peak.max(peak);
    let since = *meter.since.get_or_insert_with(Instant::now);
    if since.elapsed() < Duration::from_millis(250) {
        return;
    }
    let text = tray::level_text(meter.peak);
    meter.since = Some(Instant::now());
    meter.peak = f32::NEG_INFINITY;
    if text == meter.shown {
        return;
    }
    meter.shown = text.clone();
    drop(meter);
    if let Some(tray) = app.try_state::<TrayState>().and_then(|t| t.0.clone()) {
        tray.update(|t| t.level_text = Some(text));
    }
}

/// The panel icon, if the desktop offers a tray (StatusNotifierWatcher).
struct TrayState(Option<Handle<tray::MicTray>>);

impl TrayState {
    fn active(&self) -> bool {
        self.0.as_ref().is_some_and(|h| !h.is_closed())
    }
}

/// Current state, for the first render; later changes arrive as events.
#[tauri::command]
fn get_snapshot(engine: tauri::State<'_, Engine>) -> Snapshot {
    engine.snapshot()
}

/// The UI reports whether a level meter is visible; samples are only
/// measured while one is.
/// Start the microphone session (listen, record, play back, repeat). The
/// button press is the user's consent; it ends on its own or via Stop.
#[tauri::command]
fn start_mic_test(engine: tauri::State<'_, Engine>) {
    engine.start_mic_test();
}

#[tauri::command]
fn stop_mic_test(engine: tauri::State<'_, Engine>) {
    engine.stop_mic_test();
}

#[tauri::command]
fn set_muted(muted: bool, app: AppHandle) {
    user_mute(&app, muted);
}

/// The user's own device pictures, if any (see `device_images`).
#[tauri::command(async)]
fn device_images() -> device_images::DeviceImages {
    device_images::load_all()
}

/// Copies a picture the user picked into `~/.config/micdeck/devices/`.
/// The bytes come as the raw request body, the device in a header.
#[tauri::command(async)]
fn set_device_image(request: tauri::ipc::Request<'_>) -> Result<device_images::DeviceImages, String> {
    let device = request.headers().get("device").and_then(|v| v.to_str().ok()).unwrap_or_default();
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected the picture as raw bytes".into());
    };
    device_images::save(device, bytes)
}

/// Back to the built-in picture of `device`.
#[tauri::command(async)]
fn reset_device_image(device: String) -> Result<device_images::DeviceImages, String> {
    device_images::reset(&device)
}

/// The page to open first, from `--page=<name>` (e.g. `device`), if given.
#[tauri::command]
fn start_page() -> Option<String> {
    std::env::args().find_map(|a| a.strip_prefix("--page=").map(str::to_string))
}

/// Restart the receiver (button on the settings page, panel menu).
#[tauri::command]
fn restart_receiver(engine: tauri::State<'_, Engine>) {
    engine.restart_receiver();
}

/// Switch to another jack input (click on „Klinke“) and remember it.
#[tauri::command]
fn set_jack_input(node_name: String, app: AppHandle, engine: tauri::State<'_, Engine>) {
    engine.set_jack_choice(Some(node_name.clone()));
    if let Ok(mut s) = app.state::<SharedSettings>().lock() {
        s.jack_input = Some(node_name);
        if let Err(e) = settings::save(&s) {
            log::warn!("could not save settings: {e}");
        }
    }
}

/// Change a receiver or transmitter setting; the steps show up in snapshots.
#[tauri::command]
fn set_device_setting(id: String, value: String, engine: tauri::State<'_, Engine>) {
    engine.set_setting(id, value);
}

/// Switch MicDeck's language (flags on the App page). Texts from the backend
/// follow with the next snapshot; the panel menu redraws at once.
#[tauri::command]
fn set_language(language: micdeck_core::lang::Lang, app: AppHandle) -> AppSettingsView {
    micdeck_core::lang::set(language);
    app.state::<Engine>().refresh_texts();
    if let Ok(mut s) = app.state::<SharedSettings>().lock() {
        s.language = Some(language);
        if let Err(e) = settings::save(&s) {
            log::warn!("cannot save settings: {e}");
        }
    }
    if let Some(tray) = app.try_state::<TrayState>().and_then(|t| t.0.clone()) {
        tray.update(|_| {});
    }
    refresh_panel_settings(&app);
    let view = app_settings(&app);
    let _ = app.emit("micdeck:app-settings", view.clone());
    view
}

/// First-run steps still open (USB rule, panel icon, start menu).
#[tauri::command]
fn setup_steps() -> Vec<setup::Step> {
    setup::open_steps()
}

/// Runs one first-run step; the steps still open afterwards.
#[tauri::command]
async fn run_setup(step: setup::Step, engine: tauri::State<'_, Engine>) -> Result<Vec<setup::Step>, String> {
    // The driver touches only the control interface, but nobody's recording
    // should depend on that.
    #[cfg(windows)]
    if step == setup::Step::ControlDriver
        && let Some(apps) = engine.snapshot().audio.source.map(|s| s.capture_apps).filter(|a| !a.is_empty())
    {
        let apps = apps.join(", ");
        return Err(micdeck_core::lang::tr(
            format!("Gerade nimmt {apps} auf. Bitte erst die Aufnahme beenden."),
            format!("{apps} is recording right now. Please stop recording first."),
        ));
    }
    #[cfg(not(windows))]
    let _ = engine;
    // pkexec waits for the password dialog: not on the main thread.
    tauri::async_runtime::spawn_blocking(move || setup::run(step))
        .await
        .map_err(|e| e.to_string())??;
    Ok(setup::open_steps())
}

/// Makes the DJI input Linux's default microphone.
#[tauri::command(async)]
fn set_default_input(engine: tauri::State<'_, Engine>) -> Result<(), String> {
    let source = engine.snapshot().audio.source.ok_or_else(|| {
        micdeck_core::lang::tr("Kein DJI-Eingang gefunden.", "No DJI input found.").to_string()
    })?;
    #[cfg(windows)]
    return setup::set_default_input_by_name(&source.node_name);
    #[cfg(not(windows))]
    setup::set_default_input(source.id)
}

/// Makes any input MicDeck lists Linux's default microphone.
#[tauri::command(async)]
fn set_input(app: AppHandle, node_name: String) -> Result<(), String> {
    choose_input(&app, &node_name)
}

/// Sets the default microphone, but only to an input PipeWire listed.
pub(crate) fn choose_input(app: &AppHandle, node_name: &str) -> Result<(), String> {
    let snapshot = app.try_state::<Engine>().map(|e| e.snapshot());
    let known = snapshot.as_ref().is_some_and(|s| s.audio.inputs.iter().any(|i| i.node_name == node_name));
    if !known {
        return Err(micdeck_core::lang::tr("Diesen Eingang gibt es nicht mehr.", "This input is gone.").into());
    }
    if snapshot.is_some_and(|s| s.simulated) {
        log::info!("demo mode: not choosing {node_name}");
        return Ok(());
    }
    setup::set_default_input_by_name(node_name).inspect_err(|e| log::warn!("default input: {e}"))
}

#[tauri::command]
fn get_app_settings(app: AppHandle) -> AppSettingsView {
    app_settings(&app)
}

#[tauri::command]
fn set_app_setting(setting: AppSetting, on: bool, app: AppHandle) -> AppSettingsView {
    change_app_setting(&app, setting, on, false);
    app_settings(&app)
}

/// How loud the mute sound is, in percent. Plays it once, to hear the choice.
#[tauri::command]
fn set_mute_sound_volume(volume: u8, app: AppHandle) -> AppSettingsView {
    let volume = volume.min(100);
    if let Ok(mut s) = app.state::<SharedSettings>().lock() {
        s.mute_sound_volume = volume;
        if let Err(e) = settings::save(&s) {
            log::warn!("cannot save settings: {e}");
        }
    }
    #[cfg(windows)]
    mute_sound_win::play(true, volume);
    app_settings(&app)
}

/// How far other programs are turned down while somebody speaks, in percent.
#[tauri::command]
fn set_duck_amount(amount: u8, app: AppHandle) -> AppSettingsView {
    if let Ok(mut s) = app.state::<SharedSettings>().lock() {
        s.duck_amount = amount.min(100);
        if let Err(e) = settings::save(&s) {
            log::warn!("cannot save settings: {e}");
        }
    }
    #[cfg(windows)]
    update_ducker(&app);
    app_settings(&app)
}

/// Turns other programs down while somebody speaks (`audio_win::ducker`).
#[cfg(windows)]
struct DuckerState(Mutex<audio_win::ducker::Ducker>);

#[cfg(windows)]
fn start_ducker(app: &AppHandle) {
    let Some(file) = settings::duck_file() else { return };
    let percent = app.state::<SharedSettings>().lock().map_or(0, |s| s.duck_percent());
    let handle = app.clone();
    let ducker = audio_win::ducker::Ducker::spawn(percent, file, move |yields| {
        log::info!("turning others down: {}", if yields { "Kopfhörerpegel does it" } else { "MicDeck does it" });
        settings::DUCK_YIELDS.store(yields, Ordering::SeqCst);
        let _ = handle.emit("micdeck:app-settings", app_settings(&handle));
    });
    app.manage(DuckerState(Mutex::new(ducker)));
}

#[cfg(windows)]
fn update_ducker(app: &AppHandle) {
    let percent = app.state::<SharedSettings>().lock().map_or(0, |s| s.duck_percent());
    if let Some(d) = app.try_state::<DuckerState>() {
        d.0.lock().unwrap_or_else(|p| p.into_inner()).set(percent);
    }
}

fn app_settings(app: &AppHandle) -> AppSettingsView {
    app.state::<SharedSettings>().lock().map(|s| s.view()).unwrap_or_else(|_| settings::Settings::default().view())
}

/// Changes one of MicDeck's own settings and tells the window. The panel
/// menu redraws itself after its own clicks (`from_tray`); a change made in
/// the window has to redraw it.
pub(crate) fn change_app_setting(app: &AppHandle, setting: AppSetting, on: bool, from_tray: bool) {
    if setting == AppSetting::Autostart {
        // A demo is not the MicDeck that should start.
        if !settings::AUTOSTART_AVAILABLE || app.state::<Engine>().snapshot().simulated {
            return;
        }
        if let Err(e) = settings::set_autostart(on) {
            log::warn!("cannot change autostart: {e}");
        }
    } else if let Ok(mut s) = app.state::<SharedSettings>().lock() {
        s.set(setting, on);
        if let Err(e) = settings::save(&s) {
            log::warn!("cannot save settings: {e}");
        }
    }
    #[cfg(windows)]
    match setting {
        AppSetting::SideButtonMute => watch_volume_key(app),
        AppSetting::DuckOthers => update_ducker(app),
        _ => {}
    }
    if !from_tray && let Some(tray) = app.try_state::<TrayState>().and_then(|t| t.0.clone()) {
        tray.update(|_| {});
    }
    refresh_panel_settings(app);
    let _ = app.emit("micdeck:app-settings", app_settings(app));
}

/// MicDeck's own settings, as the applet shows them.
fn refresh_panel_settings(app: &AppHandle) {
    let (dock_dictation, dock_mute) = dock_settings(app);
    let autostart = settings::autostart_enabled();
    panel_bus::update(|p| {
        p.dock_dictation = dock_dictation;
        p.dock_mute = dock_mute;
        p.autostart = autostart;
        p.lang = micdeck_core::lang::tr("de", "en").into();
    });
}

/// What the applet needs from a snapshot.
fn publish_panel(_app: &AppHandle, snapshot: &Snapshot) {
    let v = &snapshot.verdict;
    let level = serde_json::to_value(v.level).ok().and_then(|l| l.as_str().map(str::to_owned)).unwrap_or_default();
    panel_bus::update(|p| {
        p.level = level;
        p.title = v.title.clone();
        p.detail = v.detail.clone();
        p.muted = snapshot.audio.source.as_ref().and_then(|s| s.muted);
        p.receiver = snapshot.receiver.is_some();
        p.receiver_off = snapshot.receiver.as_ref().is_some_and(|r| r.switched_off);
        p.restarting = snapshot.restarting;
        p.capturing = snapshot.audio.source.as_ref().is_some_and(|s| !s.capture_apps.is_empty());
        p.input = snapshot.audio.default_input.as_ref().map(|i| i.description.clone());
        p.input_name = snapshot.audio.default_input.as_ref().map(|i| i.node_name.clone());
        p.inputs = snapshot
            .audio
            .inputs
            .iter()
            .map(|i| panel_bus::PanelInput { name: i.node_name.clone(), label: i.description.clone(), dji: i.is_dji })
            .collect();
        p.battery = snapshot
            .transmitters
            .iter()
            .find(|t| t.unit == 1 && t.connected == Some(true))
            .and_then(|t| t.battery.as_ref())
            .map(|b| panel_bus::PanelBattery { bars: b.bars, charging: b.charging, low: b.low || b.critical });
        p.simulated = snapshot.simulated;
        if p.dictation.is_empty() {
            p.dictation = "idle".into();
        }
    });
}

/// Watches a mute MicDeck made, to warn when another program lifts it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum MuteWatch {
    Off,
    /// Asked PipeWire to mute; waiting until the input reports it.
    Requested(Instant),
    /// Muted by MicDeck; unmuting from elsewhere gets announced.
    Armed,
}

static MUTE_WATCH: Mutex<MuteWatch> = Mutex::new(MuteWatch::Off);

/// Mute or unmute the DJI input. In PipeWire this also flips the receiver's
/// own USB mute switch, so no program receives sound while muted.
pub(crate) fn apply_mute(app: &AppHandle, muted: bool) {
    *MUTE_WATCH.lock().unwrap_or_else(|p| p.into_inner()) =
        if muted { MuteWatch::Requested(Instant::now()) } else { MuteWatch::Off };
    // Muting again (charging case) keeps a mute the user made themselves:
    // that one must never be released for other programs.
    if !muted {
        MUTED_BY_USER.store(false, Ordering::SeqCst);
    }
    app.state::<Engine>().set_muted(muted);
}

/// The user's own mute button (window or panel menu). A mute made this way is
/// never lifted for other programs.
pub(crate) fn user_mute(app: &AppHandle, muted: bool) {
    *RELEASE.lock().unwrap_or_else(|p| p.into_inner()) = None;
    apply_mute(app, muted);
    MUTED_BY_USER.store(muted, Ordering::SeqCst);
}

/// A short press of the button on the side of the transmitter: mutes, or
/// lifts the mute. Same path as the mute button, so window, tray icon and
/// level card always agree.
#[cfg(windows)]
fn listen_to_side_button(app: &AppHandle) {
    use usb_link::side_button::Event;
    /// Presses closer together count once.
    const BOUNCE: Duration = Duration::from_millis(200);
    let app = app.clone();
    let last = Mutex::new(None::<Instant>);
    app.manage(SideButton { volume: VolumeKey::new(audio_win::volume_guard::spawn()), heard: AtomicBool::new(false) });
    usb_link::side_button::spawn(move |event| {
        let button = app.state::<SideButton>();
        let at = match event {
            Event::Pressed(at) => at,
            Event::Listening | Event::Gone => {
                button.heard.store(event == Event::Listening, Ordering::SeqCst);
                return watch_volume_key(&app);
            }
        };
        if !app.state::<SharedSettings>().lock().is_ok_and(|s| s.side_button_mute) {
            return;
        }
        button.volume.pressed(at);
        let mut last = last.lock().unwrap_or_else(|p| p.into_inner());
        if last.replace(at).is_some_and(|l| at.duration_since(l) < BOUNCE) {
            return;
        }
        if let Some(muted) = app.state::<Engine>().snapshot().audio.source.and_then(|s| s.muted) {
            log::info!("side button: {}", if muted { "unmute" } else { "mute" });
            user_mute(&app, !muted);
        }
    });
}

/// The side button and the volume key Windows makes of it.
#[cfg(windows)]
struct SideButton {
    volume: VolumeKey,
    /// The receiver is plugged in and its button is heard.
    heard: AtomicBool,
}

/// The volume key is looked at only while the side button mutes.
#[cfg(windows)]
fn watch_volume_key(app: &AppHandle) {
    let Some(button) = app.try_state::<SideButton>() else { return };
    let wanted = app.state::<SharedSettings>().lock().is_ok_and(|s| s.side_button_mute);
    button.volume.watch(wanted && button.heard.load(Ordering::SeqCst));
}

/// The current mute was made by the user, not by the charging case.
static MUTED_BY_USER: AtomicBool = AtomicBool::new(false);

/// A temporary release: transmitter 1 sits in its charging case, MicDeck had
/// muted the input for that, and another program started recording.
struct Release {
    /// A re-mute check is already scheduled.
    ending: bool,
}

static RELEASE: Mutex<Option<Release>> = Mutex::new(None);

/// How long no program may record before a release ends.
const RELEASE_GRACE: Duration = Duration::from_secs(2);

fn transmitter_docked(snapshot: &Snapshot) -> bool {
    snapshot.transmitters.iter().any(|t| t.unit == 1 && t.connected == Some(true) && t.charging == Some(true))
}

/// Called with every snapshot. While the input is muted because transmitter 1
/// sits in its case ("Im Ladecase stumm"), a program that starts recording
/// gets the microphone without asking (logged, no desktop notification), and
/// MicDeck mutes again once no program records any more.
fn check_release(app: &AppHandle, snapshot: &Snapshot) {
    let Some(source) = &snapshot.audio.source else { return };
    let docked = transmitter_docked(snapshot);
    let mut release = RELEASE.lock().unwrap_or_else(|p| p.into_inner());
    match release.as_mut() {
        None => {
            let case_muted = docked
                && source.muted == Some(true)
                && !MUTED_BY_USER.load(Ordering::SeqCst)
                && !snapshot.simulated
                && dock_settings(app).1;
            if !case_muted || source.capture_apps.is_empty() {
                return;
            }
            *release = Some(Release { ending: false });
            drop(release);
            let apps = source.capture_apps.join(", ");
            log::info!("released the microphone for {apps}");
            apply_mute(app, false);
        }
        // Taken out of the case: from now on the case logic decides.
        Some(_) if !docked => *release = None,
        Some(r) if source.capture_apps.is_empty() && !r.ending => {
            r.ending = true;
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(RELEASE_GRACE);
                let snapshot = app.state::<Engine>().snapshot();
                let mut release = RELEASE.lock().unwrap_or_else(|p| p.into_inner());
                let Some(r) = release.as_mut() else { return };
                let still_recording = snapshot.audio.source.as_ref().is_some_and(|s| !s.capture_apps.is_empty());
                if still_recording {
                    r.ending = false;
                    return;
                }
                *release = None;
                drop(release);
                if transmitter_docked(&snapshot) {
                    log::info!("recording ended, muting again");
                    apply_mute(&app, true);
                }
            });
        }
        Some(_) => {}
    }
}

/// Called with every snapshot: arms the watch once the mute took effect and
/// reports when someone else lifts it.
fn check_mute_watch(muted: Option<bool>) {
    let mut watch = MUTE_WATCH.lock().unwrap_or_else(|p| p.into_inner());
    *watch = match (*watch, muted) {
        (MuteWatch::Requested(_), Some(true)) => MuteWatch::Armed,
        (MuteWatch::Requested(at), _) if at.elapsed() > Duration::from_secs(3) => MuteWatch::Off,
        (MuteWatch::Armed, Some(false)) => {
            log::warn!("mute lifted by another program");
            MuteWatch::Off
        }
        (other, _) => other,
    };
}

/// The window ends below the page: the frontend reports how tall the page is
/// (logical px), the width stays as the user set it. Never taller than the
/// screen; a maximized or snapped window is left alone.
#[tauri::command]
fn fit_height(window: tauri::WebviewWindow, height: f64) {
    resize_window(&window, None, height);
}

/// The size the user gave the window before (logical px).
#[tauri::command]
fn set_window_size(window: tauri::WebviewWindow, width: f64, height: f64) {
    resize_window(&window, Some(width), height);
}

/// Where a glide to this page height would end, in physical px; `None` while
/// the window is maximized or snapped.
#[cfg(windows)]
fn glide_goal(window: &tauri::WebviewWindow, height: f64) -> Option<f64> {
    if window_place(window.clone()) != "free" || !height.is_finite() {
        return None;
    }
    let mut goal = height.max(300.0) * window.scale_factor().unwrap_or(1.0);
    if let Ok(Some(monitor)) = window.current_monitor() {
        goal = goal.min(f64::from(monitor.size().height) - 90.0 * monitor.scale_factor());
    }
    Some(goal)
}

/// Before the window glides: the page gets the room it will need (logical px),
/// the window stays. On Linux both keep the same size.
#[tauri::command]
fn hold_page(window: tauri::WebviewWindow, height: f64) {
    #[cfg(windows)]
    if let Some(goal) = glide_goal(&window, height) {
        window_frame_win::hold_page(&window, goal.ceil() as i32);
    }
    #[cfg(not(windows))]
    fit_height(window, height);
}

/// Glides the window to another page height. `fit_height` ends it.
#[tauri::command]
fn glide_height(window: tauri::WebviewWindow, height: f64, ms: u32) {
    #[cfg(windows)]
    if let Some(goal) = glide_goal(&window, height) {
        window_frame_win::glide(&window, goal.ceil(), Duration::from_millis(ms.into()));
    }
    #[cfg(not(windows))]
    let _ = (window, height, ms);
}

/// The window follows a page that is opening or closing something.
#[tauri::command]
fn follow_height(window: tauri::WebviewWindow, height: f64) {
    #[cfg(windows)]
    if let Some(goal) = glide_goal(&window, height) {
        window_frame_win::follow(&window, goal.ceil() as i32);
    }
    #[cfg(not(windows))]
    fit_height(window, height);
}

fn resize_window(window: &tauri::WebviewWindow, width: Option<f64>, height: f64) {
    #[cfg(windows)]
    window_frame_win::release_page(window);
    if window_place(window.clone()) != "free" || !height.is_finite() || width.is_some_and(|w| !w.is_finite()) {
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let Ok(size) = window.inner_size() else { return };
    let (now_wide, now_high) = (f64::from(size.width) / scale, f64::from(size.height) / scale);
    let mut wide = width.map_or(now_wide, |w| w.max(744.0).round());
    let mut high = height.max(300.0).round();
    if let Ok(Some(monitor)) = window.current_monitor() {
        let screen = monitor.size().to_logical::<f64>(monitor.scale_factor());
        if width.is_some() {
            wide = wide.min(screen.width);
        }
        // Leave room for the title bar and the panel.
        high = high.min(screen.height - 90.0);
    }
    // One pixel counts: a window that ends too early shows a scroll bar.
    if (high - now_high).abs() >= 1.0 || (wide - now_wide).abs() >= 1.0 {
        let _ = window.set_size(tauri::LogicalSize::new(wide, high));
    }
}

/// How the window sits on the screen: "maximized", "snapped" (Windows, to a
/// screen edge) or "free". On Windows the page draws the window's corners,
/// round only while it is free.
#[tauri::command]
fn window_place(window: tauri::WebviewWindow) -> &'static str {
    if window.is_maximized().unwrap_or(false) {
        return "maximized";
    }
    #[cfg(windows)]
    if window_frame_win::is_snapped(&window) {
        return "snapped";
    }
    "free"
}

/// Whether anybody can see the window; changes come as `micdeck:rest`.
#[cfg(windows)]
#[tauri::command]
fn window_rest() -> Option<window_rest_win::Rest> {
    window_rest_win::current()
}

/// Elsewhere the web view knows it by itself.
#[cfg(not(windows))]
#[tauri::command]
fn window_rest() -> Option<()> {
    None
}

#[tauri::command]
fn set_meter_wanted(wanted: bool, app: AppHandle) {
    WINDOW_METER.store(wanted, Ordering::SeqCst);
    refresh_meter(&app);
}

pub(crate) fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
    WINDOW_VISIBLE.store(true, Ordering::SeqCst);
    WINDOW_METER.store(true, Ordering::SeqCst);
    refresh_meter(app);
}

/// Hide to the panel. The level meter stops unless the Cinnamon applet
/// shows it: nothing is measured while nobody looks.
pub(crate) fn hide_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    WINDOW_VISIBLE.store(false, Ordering::SeqCst);
    WINDOW_METER.store(false, Ordering::SeqCst);
    refresh_meter(app);
}

/// Where the icon sits in the taskbar, in physical pixels.
#[cfg(windows)]
fn tray_rect(app: &AppHandle) -> Option<tauri::Rect> {
    app.tray_by_id("micdeck")?.rect().ok()?
}

#[cfg(windows)]
fn redraw_tray(app: &AppHandle) {
    if let Some(tray) = app.try_state::<TrayState>().and_then(|t| t.0.clone()) {
        tray.update(|_| {});
    }
}

/// Not from a tray callback directly: asking the window waits for the main
/// thread, which may itself wait for the tray (see `tray.rs`).
pub(crate) fn toggle_window(app: &AppHandle) {
    let visible = app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(false);
    if visible { hide_window(app) } else { show_window(app) }
}


/// MicDeck started a dictation that hasn't been stopped yet.
static DICTATING: AtomicBool = AtomicBool::new(false);
/// Held while a dictation shortcut is being pressed.
static DICTATION_RUNNING: Mutex<()> = Mutex::new(());
/// The panel-icon animation thread is running.
static ANIMATING: AtomicBool = AtomicBool::new(false);

/// Show a dictation phase in the panel icon; animated phases get a 10 fps
/// redraw thread that ends by itself when the icon is back to normal.
fn set_dictation_phase(app: &AppHandle, phase: tray::DictationPhase) {
    use tray::DictationPhase;
    let name = match phase {
        DictationPhase::Idle => "idle",
        DictationPhase::Recording { .. } => "recording",
        DictationPhase::Sending { .. } => "sending",
        DictationPhase::Sent { .. } => "sent",
    };
    panel_bus::update(|p| p.dictation = name.into());
    let Some(tray) = app.try_state::<TrayState>().and_then(|t| t.0.clone()) else { return };
    tray.update(|t| t.dictation = phase);
    animate_tray(&tray);
}

/// Starts the 10 fps redraw thread if the icon moves (dictation, loading
/// spinner); it ends by itself when the icon stands still again.
fn animate_tray(tray: &Handle<tray::MicTray>) {
    use tray::DictationPhase;
    if tray.update(|t| t.animated()) != Some(true) || ANIMATING.swap(true, Ordering::SeqCst) {
        return;
    }
    let tray = tray.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(100));
        let animated = tray.update(|t| {
            if let DictationPhase::Sent { since } = t.dictation
                && since.elapsed() >= tray::SENT_SHOWN
            {
                t.dictation = DictationPhase::Idle;
            }
            t.animated()
        });
        if animated != Some(true) {
            ANIMATING.store(false, Ordering::SeqCst);
            // The icon may have started moving again just now; keep going.
            if tray.update(|t| t.animated()) == Some(true) && !ANIMATING.swap(true, Ordering::SeqCst) {
                continue;
            }
            break;
        }
    });
}

fn dock_settings(app: &AppHandle) -> (bool, bool) {
    app.state::<SharedSettings>().lock().map(|s| (s.dock_dictation, s.dock_mute)).unwrap_or((false, false))
}

/// Transmitter 1 taken out of / put back into its charging case. Taking it
/// out unmutes before dictation starts; putting it back mutes only after a
/// running dictation has been sent, so its last words are not lost.
fn on_dock(app: &AppHandle, event: micdeck_core::dock::DockEvent) {
    use micdeck_core::dock::DockEvent;
    let (dictation, dock_mute) = dock_settings(app);
    match event {
        DockEvent::TakenOut { unit: 1 } => {
            if dock_mute {
                apply_mute(app, false);
            }
            if dictation {
                dock_dictation(app.clone(), event);
            }
        }
        DockEvent::PutBack { unit: 1 } => {
            if dictation && DICTATING.load(Ordering::SeqCst) {
                // Mutes afterwards if wanted (see `dock_dictation`).
                dock_dictation(app.clone(), event);
            } else if dock_mute {
                apply_mute(app, true);
            }
        }
        _ => {}
    }
}

/// Charging-case trigger: out = start dictation in Claude, back in = stop and
/// send. Only transmitter 1, so a second one can't toggle the same dictation.
fn dock_dictation(app: AppHandle, event: micdeck_core::dock::DockEvent) {
    use micdeck_core::dock::DockEvent;
    use tray::DictationPhase;
    let action = match event {
        DockEvent::TakenOut { unit: 1 } => dictation::Action::Start,
        // Only stop what MicDeck started: if starting failed, pressing the
        // toggle now would start a dictation and send an empty message.
        DockEvent::PutBack { unit: 1 } if DICTATING.load(Ordering::SeqCst) => dictation::Action::StopAndSend,
        _ => return,
    };
    std::thread::spawn(move || {
        // The shortcut is a toggle: two actions must never interleave.
        let _one_at_a_time = DICTATION_RUNNING.lock().unwrap_or_else(|p| p.into_inner());
        if let dictation::Action::StopAndSend = action {
            set_dictation_phase(&app, DictationPhase::Sending { since: Instant::now() });
        }
        let result = dictation::run(action);
        // Sending takes about 3 s; mute only if the transmitter is still in
        // its case by then.
        if matches!(action, dictation::Action::StopAndSend)
            && dock_settings(&app).1
            && transmitter_docked(&app.state::<Engine>().snapshot())
        {
            apply_mute(&app, true);
        }
        match result {
            Ok(()) => {
                log::info!("dictation {action:?} triggered");
                let (dictating, phase) = match action {
                    dictation::Action::Start => (true, DictationPhase::Recording { since: Instant::now() }),
                    dictation::Action::StopAndSend => (false, DictationPhase::Sent { since: Instant::now() }),
                };
                DICTATING.store(dictating, Ordering::SeqCst);
                set_dictation_phase(&app, phase);
            }
            Err(message) => {
                log::warn!("dictation {action:?} failed: {message}");
                DICTATING.store(false, Ordering::SeqCst);
                set_dictation_phase(&app, DictationPhase::Idle);
            }
        }
    });
}

/// A second start (Start menu, desktop icon, "Open MicDeck" in the setup)
/// only hands its request to the running MicDeck. Windows would keep that
/// one's window behind the window in front; this start may still bring
/// windows forward, so it passes that right on.
#[cfg(windows)]
fn allow_foreground_for_running_instance() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(process_id: u32) -> i32;
    }
    const ASFW_ANY: u32 = u32::MAX;
    // SAFETY: plain Win32 call without pointers.
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // `--winusb=install|remove`: the short-lived helper MicDeck starts as
    // administrator (see `usb_link::winusb`). No window, no tray.
    #[cfg(windows)]
    if let Some(action) = usb_link::winusb::Action::from_args(std::env::args().skip(1)) {
        std::process::exit(action.run() as i32);
    }

    let mode = match Mode::from_args(std::env::args().skip(1)) {
        Ok(mode) => mode,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    // `--quit` (Windows setup, before it replaces or removes the program):
    // a running MicDeck closes the way "Quit" in its menu does. Without one
    // there is nothing to do.
    #[cfg(windows)]
    let quit_only = std::env::args().any(|a| a == "--quit");
    #[cfg(windows)]
    allow_foreground_for_running_instance();
    // `--hidden` (used by autostart): start in the panel only.
    let start_hidden = std::env::args().any(|a| a == "--hidden");
    let live = matches!(mode, Mode::Live);

    let mut builder = tauri::Builder::default();
    // Only one live MicDeck: a second start (menu, desktop icon) brings the
    // running window forward instead of competing for the receiver. Demo
    // instances touch no hardware and may run alongside.
    if live {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            log::info!("second start {args:?}");
            #[cfg(windows)]
            if args.iter().any(|a| a == "--quit") {
                app.exit(0);
                return;
            }
            if !args.iter().any(|a| a == "--hidden") {
                // Not from inside the plugin's callback, where showing the
                // window has no effect; the panel icon does it the same way.
                let app = app.clone();
                std::thread::spawn(move || show_window(&app));
            }
        }));
    }
    builder
        .setup(move |app| {
            #[cfg(windows)]
            if quit_only {
                // No MicDeck was running (the plugin would have handed the
                // request over and ended this process): stop right here.
                std::process::exit(0);
            }
            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("main") {
                window_frame_win::prepare(&window);
                window_rest_win::watch(app.handle());
            }
            #[cfg(windows)]
            if live && settings::AUTOSTART_AVAILABLE {
                autostart_win::refresh();
            }
            let loaded = settings::load();
            micdeck_core::lang::set(loaded.effective_language());
            app.manage::<SharedSettings>(Mutex::new(loaded));

            let handle = app.handle().clone();
            // Only touch the panel icon when what it shows changes.
            let last_tray = Mutex::new(None);
            let engine = Engine::start(mode, move |output| {
                let result = match output {
                    Output::Snapshot(snapshot) => {
                        let v = &snapshot.verdict;
                        let muted = snapshot.audio.source.as_ref().and_then(|s| s.muted);
                        check_mute_watch(muted);
                        #[cfg(windows)]
                        if live {
                            let input = snapshot.audio.source.as_ref().and_then(|s| Some((s.node_name.as_str(), s.muted?)));
                            mute_sound_win::snapshot(input, || {
                                let settings = handle.try_state::<SharedSettings>()?;
                                let settings = settings.lock().ok()?;
                                settings.mute_sound.then_some(settings.mute_sound_volume)
                            });
                        }
                        check_release(&handle, &snapshot);
                        let measuring = matches!(snapshot.meter, micdeck_core::MeterState::Running { .. });
                        let inputs: Vec<(String, String)> =
                            snapshot.audio.inputs.iter().map(|i| (i.node_name.clone(), i.description.clone())).collect();
                        let input = snapshot.audio.default_input.as_ref().map(|i| i.node_name.clone());
                        let tray_text = (v.level, v.title.clone(), v.detail.clone(), muted, measuring, inputs, input);
                        let mut last = last_tray.lock().unwrap_or_else(|p| p.into_inner());
                        if last.as_ref() != Some(&tray_text) {
                            if let Some(tray) = handle.try_state::<TrayState>().and_then(|t| t.0.clone()) {
                                let (level, title, detail, muted, measuring, inputs, input) = tray_text.clone();
                                tray.update(|t| {
                                    t.level = level;
                                    t.title = title;
                                    t.detail = detail;
                                    t.muted = muted;
                                    t.inputs = inputs;
                                    t.input = input;
                                    if !measuring {
                                        t.level_text = None;
                                    }
                                });
                                animate_tray(&tray);
                                if !measuring {
                                    TRAY_METER.lock().unwrap_or_else(|p| p.into_inner()).shown.clear();
                                }
                            }
                            *last = Some(tray_text);
                        }
                        drop(last);
                        publish_panel(&handle, &snapshot);
                        #[cfg(windows)]
                        level_card_win::snapshot(&handle, &snapshot);
                        handle.emit("micdeck:snapshot", snapshot)
                    }
                    Output::Level(frame) => {
                        tray_level(&handle, &frame);
                        #[cfg(windows)]
                        level_card_win::level(&handle, &frame);
                        panel_bus::level(frame.peak_dbfs.iter().copied().fold(f32::NEG_INFINITY, f32::max));
                        // A hidden page needn't redraw 30 times a second.
                        if WINDOW_VISIBLE.load(Ordering::SeqCst) { handle.emit("micdeck:level", frame) } else { Ok(()) }
                    }
                    Output::Dock(event) => {
                        on_dock(&handle, event);
                        Ok(())
                    }
                };
                if let Err(e) = result {
                    log::debug!("event not delivered: {e}");
                }
            });
            let first = engine.snapshot().verdict;
            // The jack input picked last time (receiver on its 3.5 mm output).
            let jack = app.state::<SharedSettings>().lock().ok().and_then(|s| s.jack_input.clone());
            if jack.is_some() {
                engine.set_jack_choice(jack);
            }
            app.manage(engine);

            let tray = tray::MicTray {
                app: app.handle().clone(),
                level: first.level,
                title: first.title,
                detail: first.detail,
                dictation: tray::DictationPhase::Idle,
                muted: None,
                level_text: None,
                hidden: false,
                inputs: Vec::new(),
                input: None,
            }
            .spawn();
            let tray = match tray {
                Ok(handle) => Some(handle),
                Err(e) => {
                    log::warn!("no panel icon, window only: {e}");
                    None
                }
            };
            let has_tray = tray.is_some();
            if let Some(tray) = &tray {
                animate_tray(tray);
            }
            app.manage(TrayState(tray));
            #[cfg(windows)]
            if has_tray {
                level_card_win::prepare(app.handle());
            }
            // The Cinnamon applet: while it runs, the panel icon steps aside.
            // A demo instance stays off the bus: the applet belongs to the
            // live MicDeck.
            if live {
                #[cfg(windows)]
                {
                    listen_to_side_button(app.handle());
                    start_ducker(app.handle());
                }
                std::thread::spawn(setup::refresh);
                let applet_app = app.handle().clone();
                panel_bus::start(app.handle().clone(), move |present| {
                    if let Some(tray) = applet_app.try_state::<TrayState>().and_then(|t| t.0.clone()) {
                        tray.update(|t| t.hidden = present);
                    }
                    refresh_meter(&applet_app);
                });
                refresh_panel_settings(app.handle());
            }

            // Without a panel icon the window is the only way back in.
            if !start_hidden || !has_tray {
                show_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                if window.label() != "main" {
                    api.prevent_close();
                    return;
                }
                if app.state::<TrayState>().active() || panel_bus::applet_present() {
                    api.prevent_close();
                    hide_window(app);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_meter_wanted,
            fit_height,
            set_window_size,
            hold_page,
            glide_height,
            follow_height,
            window_place,
            window_rest,
            set_muted,
            start_mic_test,
            stop_mic_test,
            set_device_setting,
            set_jack_input,
            restart_receiver,
            get_app_settings,
            set_app_setting,
            set_mute_sound_volume,
            set_duck_amount,
            set_language,
            setup_steps,
            run_setup,
            set_default_input,
            set_input,
            start_page,
            device_images,
            set_device_image,
            reset_device_image
        ])
        .build(tauri::generate_context!())
        .expect("MicDeck could not start")
        .run(|_app, _event| {
            // Quitting ends the process without dropping anything: volumes
            // that are turned down right now have to go back first.
            #[cfg(windows)]
            if let tauri::RunEvent::Exit = _event
                && let Some(d) = _app.try_state::<DuckerState>()
            {
                d.0.lock().unwrap_or_else(|p| p.into_inner()).stop();
            }
        });
}
