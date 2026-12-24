//! Panel icon (StatusNotifierItem, via ksni): a microphone in the status
//! colour, the verdict as tooltip, left click shows or hides the window.
//! While dictation runs it shows an animated sonar (a lime dot with a ring
//! travelling outwards), then a progress bar while the message is sent, then
//! a tick. Tauri's own tray gets no click events on Cinnamon, hence ksni.

use ksni::menu::{CheckmarkItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use std::time::{Duration, Instant};

use ksni::{Icon, MenuItem, Status, ToolTip, Tray};
use micdeck_core::lang::tr;
use micdeck_core::Level;
use tauri::{AppHandle, Manager};

use crate::settings::{self, AppSetting};
use crate::SharedSettings;

pub struct MicTray {
    pub app: AppHandle,
    pub level: Level,
    pub title: String,
    pub detail: String,
    pub dictation: DictationPhase,
    /// The DJI input is muted (`None`: no input to mute).
    pub muted: Option<bool>,
    /// Live level for the tooltip (see [`level_text`]); `None` while nothing
    /// is measured.
    pub level_text: Option<String>,
    /// The Cinnamon applet shows MicDeck instead (see `panel_bus`).
    pub hidden: bool,
    /// Inputs to choose the default microphone from: node name, label.
    pub inputs: Vec<(String, String)>,
    /// Node name of the current default input.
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

/// What the icon shows for the charging-case dictation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DictationPhase {
    Idle,
    Recording { since: Instant },
    Sending { since: Instant },
    Sent { since: Instant },
}

/// How long the tick stays before the microphone returns.
pub const SENT_SHOWN: Duration = Duration::from_millis(1_500);

impl DictationPhase {
    /// Needs a timer: the sonar moves, and the tick returns to the
    /// microphone after `SENT_SHOWN`.
    pub fn animated(self) -> bool {
        matches!(self, DictationPhase::Recording { .. } | DictationPhase::Sent { .. })
    }
}

/// Panel sizes the icons come in.
const SIZES: [i32; 5] = [16, 22, 24, 32, 48];

/// One icon in all `SIZES`, as raw RGBA (made by `icons/make_icons.py`).
macro_rules! tray_bitmap {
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

/// The loading animation: `SPIN_FRAMES` frames per size, one after another.
static SPINNER: [&[u8]; 5] = [
    include_bytes!("../icons/tray/pending-anim-16.rgba").as_slice(),
    include_bytes!("../icons/tray/pending-anim-22.rgba").as_slice(),
    include_bytes!("../icons/tray/pending-anim-24.rgba").as_slice(),
    include_bytes!("../icons/tray/pending-anim-32.rgba").as_slice(),
    include_bytes!("../icons/tray/pending-anim-48.rgba").as_slice(),
];

/// Frames of the loading animation, and how long each one shows.
pub const SPIN_FRAMES: usize = 12;
pub const SPIN_FRAME: Duration = Duration::from_millis(100);

/// The loading frame to show now (all icons turn in step).
pub fn spin_frame() -> usize {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let elapsed = START.get_or_init(Instant::now).elapsed();
    (elapsed.as_millis() / SPIN_FRAME.as_millis()) as usize % SPIN_FRAMES
}

/// One frame of the loading animation in all `SIZES`, as ARGB.
fn spinner(frame: usize) -> Vec<Icon> {
    SIZES
        .iter()
        .zip(SPINNER)
        .map(|(&size, all)| {
            let len = (size * size * 4) as usize;
            let rgba = &all[frame * len..(frame + 1) * len];
            Icon { width: size, height: size, data: rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect() }
        })
        .collect()
}

/// The panel icon set (see THIRD_PARTY.md for where it comes from).
static BITMAPS: [(&str, [&[u8]; 5]); 8] = [
    ("ok", tray_bitmap!("ok")),
    ("warn", tray_bitmap!("warn")),
    ("error", tray_bitmap!("error")),
    ("pending", tray_bitmap!("pending")),
    ("muted", tray_bitmap!("muted")),
    ("recording", tray_bitmap!("recording")),
    ("sending", tray_bitmap!("sending")),
    ("sent", tray_bitmap!("sent")),
];

/// All sizes of one icon, converted to the ARGB (big endian) the panel wants.
fn bitmap(name: &str) -> Vec<Icon> {
    let Some((_, sizes)) = BITMAPS.iter().find(|(n, _)| *n == name) else { return Vec::new() };
    SIZES
        .iter()
        .zip(sizes)
        .map(|(&size, rgba)| Icon {
            width: size,
            height: size,
            data: rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect(),
        })
        .collect()
}

/// Lime of the dictation phases.
const LIME: [u8; 3] = [0xd1, 0xfe, 0x17];

/// One frame of the dictation sonar in every panel size, as ARGB: a lime dot
/// and one faint ring that travels outwards every 2.6 s (style "C, very
/// subtle", chosen on 06.11.2026).
fn sonar(elapsed: Duration) -> Vec<Icon> {
    const DOT: f32 = 0.13;
    const PERIOD_S: f32 = 2.6;
    const RING_ALPHA: f32 = 0.35;
    let phase = (elapsed.as_secs_f32() / PERIOD_S).fract();
    let radius = DOT + 0.06 + phase * (0.45 - DOT - 0.06);
    let fade = (phase / 0.15).min(1.0) * (1.0 - phase);
    SIZES
        .iter()
        .map(|&size| {
            let s = size as f32;
            let stroke = (1.0 / s).max(0.04);
            // Share of a pixel covered by a shape `d` (in icon units) away.
            let cover = |d: f32| (0.5 - d * s).clamp(0.0, 1.0);
            let data = (0..size * size)
                .flat_map(|i| {
                    let (x, y) = (((i % size) as f32 + 0.5) / s - 0.5, ((i / size) as f32 + 0.5) / s - 0.5);
                    let d = x.hypot(y);
                    let alpha = cover(d - DOT).max(cover((d - radius).abs() - stroke / 2.0) * fade * RING_ALPHA);
                    [(alpha * 255.0).round() as u8, LIME[0], LIME[1], LIME[2]]
                })
                .collect();
            Icon { width: size, height: size, data }
        })
        .collect()
}

impl MicTray {
    /// Needs a redraw timer: dictation sonar and tick, or the loading spinner.
    pub fn animated(&self) -> bool {
        self.dictation.animated() || self.icon_name() == "pending"
    }

    fn icon_name(&self) -> &'static str {
        match self.dictation {
            DictationPhase::Recording { .. } => "recording",
            DictationPhase::Sending { .. } => "sending",
            DictationPhase::Sent { .. } => "sent",
            DictationPhase::Idle if self.muted == Some(true) => "muted",
            DictationPhase::Idle => match self.level {
                Level::Ok => "ok",
                Level::Warn => "warn",
                Level::Error => "error",
                Level::Pending => "pending",
            },
        }
    }
}

impl Tray for MicTray {
    fn id(&self) -> String {
        "micdeck".into()
    }

    fn title(&self) -> String {
        "MicDeck".into()
    }

    fn status(&self) -> Status {
        if self.hidden { Status::Passive } else { Status::Active }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        match self.dictation {
            DictationPhase::Recording { since } => sonar(since.elapsed()),
            _ if self.icon_name() == "pending" => spinner(spin_frame()),
            _ => bitmap(self.icon_name()),
        }
    }

    fn tool_tip(&self) -> ToolTip {
        let (title, description) = match self.dictation {
            DictationPhase::Idle => {
                // The live level answers "is sound coming in?" at a glance.
                let description = match (self.muted, &self.level_text) {
                    (Some(true), _) => tr("Stummgeschaltet", "Muted").to_string(),
                    (_, Some(level)) => level.clone(),
                    _ => self.detail.clone(),
                };
                (format!("MicDeck – {}", self.title), description)
            }
            DictationPhase::Recording { .. } => {
                (
                    tr("MicDeck – Diktat läuft", "MicDeck – Dictation running").into(),
                    tr(
                        "Sender zurück ins Ladecase legen, um abzuschicken.",
                        "Put the transmitter back in the charging case to send.",
                    )
                    .into(),
                )
            }
            DictationPhase::Sending { .. } => (tr("MicDeck – Wird gesendet …", "MicDeck – Sending …").into(), String::new()),
            DictationPhase::Sent { .. } => (tr("MicDeck – Gesendet", "MicDeck – Sent").into(), String::new()),
        };
        ToolTip { title, description, ..Default::default() }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        off_tray(&self.app, crate::toggle_window);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let (dock_dictation, dock_mute) = self
            .app
            .state::<SharedSettings>()
            .lock()
            .map(|s| (s.dock_dictation, s.dock_mute))
            .unwrap_or((false, false));
        let autostart = settings::autostart_enabled();
        let autostart_label = if settings::AUTOSTART_AVAILABLE {
            tr("Beim Anmelden starten", "Start at login")
        } else {
            tr("Beim Anmelden starten (nur installierte App)", "Start at login (installed app only)")
        };
        let mute_label = match self.muted {
            Some(true) => tr("Stummschaltung aufheben", "Unmute"),
            _ => tr("Stummschalten", "Mute"),
        };
        vec![
            StandardItem {
                label: tr("MicDeck öffnen", "Open MicDeck").into(),
                activate: Box::new(|t: &mut Self| off_tray(&t.app, crate::show_window)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: mute_label.into(),
                enabled: self.muted.is_some(),
                activate: Box::new(|t: &mut Self| {
                    let mute = t.muted != Some(true);
                    off_tray(&t.app, move |app| crate::user_mute(app, mute))
                }),
                ..Default::default()
            }
            .into(),
            self.input_menu(),
            MenuItem::Separator,
            CheckmarkItem {
                label: tr("Diktat über Ladecase (Claude)", "Dictation via charging case (Claude)").into(),
                checked: dock_dictation,
                activate: Box::new(move |t: &mut Self| {
                    crate::change_app_setting(&t.app, AppSetting::DockDictation, !dock_dictation, true)
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: tr("Im Ladecase stumm", "Muted in charging case").into(),
                checked: dock_mute,
                activate: Box::new(move |t: &mut Self| {
                    crate::change_app_setting(&t.app, AppSetting::DockMute, !dock_mute, true)
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: autostart_label.into(),
                enabled: settings::AUTOSTART_AVAILABLE,
                checked: autostart,
                activate: Box::new(move |t: &mut Self| {
                    crate::change_app_setting(&t.app, AppSetting::Autostart, !autostart, true)
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr("Empfänger neu starten", "Restart receiver").into(),
                activate: Box::new(|t: &mut Self| {
                    if let Some(engine) = t.app.try_state::<crate::engine::Engine>() {
                        engine.restart_receiver();
                    }
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: tr("Beenden", "Quit").into(),
                activate: Box::new(|t: &mut Self| t.app.exit(0)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

impl MicTray {
    /// "Audio input" with one radio item per input; picking one makes it
    /// the desktop's default microphone.
    fn input_menu(&self) -> MenuItem<Self> {
        let selected = self.inputs.iter().position(|(name, _)| Some(name) == self.input.as_ref()).unwrap_or(usize::MAX);
        SubMenu {
            label: tr("Audioeingang", "Audio input").into(),
            enabled: !self.inputs.is_empty(),
            submenu: vec![RadioGroup {
                selected,
                select: Box::new(|t: &mut Self, i| {
                    if let Some((name, _)) = t.inputs.get(i).cloned() {
                        off_tray(&t.app, move |app| {
                            let _ = crate::choose_input(app, &name);
                        });
                    }
                }),
                options: self
                    .inputs
                    .iter()
                    .map(|(_, label)| RadioItem { label: label.replace('_', "__"), ..Default::default() })
                    .collect(),
            }
            .into()],
            ..Default::default()
        }
        .into()
    }
}

/// Runs `f` on its own thread. ksni holds the tray's lock during a click;
/// window calls wait for the main thread, and the main thread may be waiting
/// for that same lock (`tray.update`), which would freeze both for good.
fn off_tray(app: &AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || f(&app));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_text_is_a_bar_with_the_value() {
        assert_eq!(level_text(-120.0), "▯▯▯▯▯▯▯▯▯▯▯▯  −∞ dBFS");
        assert_eq!(level_text(-30.0), "▮▮▮▮▮▮▯▯▯▯▯▯  −30 dBFS");
        assert_eq!(level_text(0.0), "▮▮▮▮▮▮▮▮▮▮▮▮  0 dBFS");
    }

    #[test]
    fn every_icon_has_every_size() {
        for (name, _) in BITMAPS {
            let icons = bitmap(name);
            assert_eq!(icons.len(), SIZES.len(), "{name}");
            for icon in icons {
                assert_eq!(icon.data.len(), (icon.width * icon.height * 4) as usize, "{name}");
                let alphas: Vec<u8> = icon.data.iter().step_by(4).copied().collect();
                assert!(alphas.contains(&0) && alphas.iter().any(|&a| a > 200), "{name} needs a shape on a clear background");
            }
        }
    }

    #[test]
    fn spinner_has_every_frame_in_every_size() {
        for (all, size) in SPINNER.iter().zip(SIZES) {
            assert_eq!(all.len(), (size * size * 4) as usize * SPIN_FRAMES, "{size}");
        }
        let (first, next) = (spinner(0), spinner(1));
        assert_eq!(first.len(), SIZES.len());
        assert_ne!(first[4].data, next[4].data, "the spinner turns");
    }

    #[test]
    fn sonar_has_a_solid_dot_and_a_moving_ring() {
        let early = sonar(Duration::from_millis(500));
        let late = sonar(Duration::from_millis(1_800));
        assert_eq!(early.len(), SIZES.len());
        for (a, b) in early.iter().zip(&late) {
            let size = a.width as usize;
            let alpha = |icon: &Icon, x: usize, y: usize| icon.data[(y * size + x) * 4];
            assert_eq!(a.data.len(), size * size * 4);
            assert_eq!(alpha(a, size / 2, size / 2), 255, "dot in the middle");
            assert_eq!(alpha(a, 0, 0), 0, "clear corner");
            assert_ne!(a.data, b.data, "the ring moves");
        }
    }
}

