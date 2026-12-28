//! Turns [`State`] into what the UI shows: the overall verdict, the list of
//! checks behind it, and device views. All user-facing text lives here.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::device_settings::{SettingView, WriteLogView};
use crate::lang::tr;
use crate::level::LoudnessClass;

/// Name of the operating system in user-facing texts.
const OS: &str = if cfg!(windows) { "Windows" } else { "Linux" };
use crate::model::{AudioService, AudioSource, LinkState, MeterState, MicTestState, NodeRunState};
use crate::state::{
    ReceiverEntry, State, AUDIO_SETUP_GRACE_MS, CLIP_HOLD_MS, LEVEL_STALE_MS,
    SILENCE_AFTER_MS, TELEMETRY_GRACE_MS,
};

/// Overall readiness, shown as the big traffic light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// Still gathering information.
    Pending,
    /// Connected and ready.
    Ok,
    /// Connected, but not fully ready.
    Warn,
    /// Disconnected or broken.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub level: Level,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckId {
    Usb,
    Radio,
    AudioInput,
    Mute,
    DefaultInput,
    Signal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckLevel {
    Ok,
    Warn,
    Error,
    Pending,
    /// Not applicable right now (e.g. no receiver to check).
    Inactive,
}

/// One line of the "what MicDeck checked" list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: CheckId,
    pub level: CheckLevel,
    pub label: String,
    pub value: String,
    /// What the user can do about a problem.
    pub hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiverView {
    pub key: String,
    pub name: String,
    pub usb_id: String,
    pub serial: Option<String>,
    pub firmware: Option<String>,
    pub protocol_version: Option<u8>,
    pub link: LinkState,
    /// Status frames are arriving right now.
    pub telemetry_live: bool,
    pub gain_dial_db: Option<i8>,
    /// Current value of every setting the receiver reports.
    pub settings: BTreeMap<String, String>,
    pub alsa_cards: Vec<u32>,
    /// On USB but switched off: only the control interface, no sound.
    pub switched_off: bool,
}

/// Battery as the device reports it: a 7-step gauge, no percentage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryView {
    /// Raw gauge, 1 (full) … 7 (empty, about to switch off).
    pub gauge: u8,
    /// Filled bars out of six.
    pub bars: u8,
    pub label: String,
    pub charging: bool,
    pub low: bool,
    pub critical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransmitterView {
    pub unit: u8,
    /// `None` when MicDeck has no status data, i.e. the radio state is unknown.
    pub connected: Option<bool>,
    pub name: Option<String>,
    pub serial: Option<String>,
    pub firmware: Option<String>,
    pub battery: Option<BatteryView>,
    /// Docked/charging, when the firmware reports it (even without a battery gauge).
    pub charging: Option<bool>,
    /// Raw input level the receiver reports for this transmitter (no unit).
    pub radio_level: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRef {
    pub node_name: String,
    pub description: String,
    pub is_dji: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SignalStatus {
    Unknown,
    Present,
    Silent,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalView {
    pub status: SignalStatus,
    pub peak_dbfs: Option<f32>,
    /// Smoothed RMS level over the last seconds.
    pub loudness_dbfs: Option<f32>,
    /// Plain-language label for `loudness_dbfs`, e.g. "Normale Sprechlautstärke".
    pub loudness: Option<&'static str>,
    pub loudness_class: Option<LoudnessClass>,
    pub silent_for_ms: Option<u64>,
    pub clipped_recently: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioView {
    pub service: AudioService,
    /// The DJI receiver's input, if PipeWire offers one.
    pub source: Option<AudioSource>,
    pub default_input: Option<SourceRef>,
    /// The user picked the default explicitly (vs. WirePlumber's automatic choice).
    pub default_configured: bool,
    pub inputs: Vec<SourceRef>,
    pub signal: SignalView,
    pub mic_test: MicTestState,
}

/// How the receiver reaches the PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Connection {
    /// Not found at all.
    None,
    /// USB-C: sound and status data.
    Usb,
    /// 3.5 mm jack into an analog socket: sound only.
    Jack,
}

/// One analog socket with a plug in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JackOption {
    pub node_name: String,
    /// "Front", "Back", "Line" …
    pub label: String,
}

/// The jack input in use and the others to switch to (jack mode only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JackView {
    pub node_name: String,
    pub label: String,
    pub options: Vec<JackOption>,
}

/// Everything the UI renders, produced by [`State::snapshot`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Demo data; the UI must say so prominently.
    pub simulated: bool,
    /// The demo scenario being shown, in demo mode.
    pub demo_label: Option<String>,
    pub connection: Connection,
    /// The receiver is restarting (requested by the user).
    pub restarting: bool,
    /// The jack input in use, in jack mode.
    pub jack: Option<JackView>,
    pub verdict: Verdict,
    pub checks: Vec<Check>,
    pub receiver: Option<ReceiverView>,
    /// Further DJI receivers beyond the one shown.
    pub other_receivers: usize,
    pub transmitters: Vec<TransmitterView>,
    pub audio: AudioView,
    pub meter: MeterState,
    /// Hotplug notifications failed; MicDeck polls instead.
    pub usb_watch_error: Option<String>,
    /// Receiver and transmitter settings, in the order of DJI's app.
    pub device_settings: Vec<SettingView>,
    /// Setting changes, newest first.
    pub device_log: Vec<WriteLogView>,
}

/// Receiver on USB but switched off (see `UsbReceiver::control_only`).
fn receiver_off_hint() -> &'static str {
    tr(
        "Der Empfänger steckt am USB, gibt aber weder Ton noch Statusdaten heraus. \
         Taste am Empfänger kurz gedrückt halten, bis er sucht – das eingeschaltete Mikrofon \
         verbindet sich dann von selbst. Reagiert er nicht, kurz im Ladecase laden.",
        "The receiver is plugged into USB but gives out neither sound nor status data. \
         Press and hold the button on the receiver briefly until it searches – the switched-on mic \
         then connects by itself. If it doesn't respond, charge it briefly in the charging case.",
    )
}

fn check(id: CheckId, level: CheckLevel, label: &str, value: impl Into<String>) -> Check {
    Check { id, level, label: label.to_string(), value: value.into(), hint: None }
}

impl Check {
    fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

fn battery_view(gauge: u8, charging: bool) -> Option<BatteryView> {
    let label = match gauge {
        1 => tr("voll", "full"),
        2 => tr("hoch", "high"),
        3 => tr("gut", "good"),
        4 => tr("mittel", "medium"),
        5 => tr("niedrig", "low"),
        6 => tr("sehr niedrig", "very low"),
        7 => tr("leer", "empty"),
        _ => return None,
    };
    Some(BatteryView {
        gauge,
        bars: 7 - gauge,
        label: label.to_string(),
        charging,
        low: gauge >= 6,
        critical: gauge == 7,
    })
}

fn unit_list(units: &[u8]) -> String {
    match units {
        [] => tr("Kein Sender verbunden", "No transmitter connected").into(),
        [u] => tr(format!("Sender {u} verbunden"), format!("Transmitter {u} connected")),
        _ => tr("Beide Sender verbunden", "Both transmitters connected").into(),
    }
}

/// What the radio check concluded, kept for the verdict.
enum Radio {
    /// No receiver, or the model has no telemetry.
    NotApplicable,
    Pending,
    /// Status data is not available; the reason is in the check.
    Unknown,
    /// Live status data: these units are connected.
    Known(Vec<u8>),
}

impl State {
    /// Everything the UI shows, as of `now_ms`.
    pub fn snapshot(&self, now_ms: u64) -> Snapshot {
        let primary = self.primary();
        let source = self.active_source();
        let jack = self.jack_source().map(|j| JackView {
            node_name: j.node_name.clone(),
            label: j.jack_label(),
            options: self
                .jack_inputs()
                .into_iter()
                .map(|s| JackOption { node_name: s.node_name.clone(), label: s.jack_label() })
                .collect(),
        });
        let connection = if jack.is_some() {
            Connection::Jack
        } else if primary.is_some() || self.dji_source().is_some() {
            Connection::Usb
        } else {
            Connection::None
        };
        let status = primary.and_then(|p| p.live_status(now_ms));
        let signal = self.signal_view(now_ms);

        let receiver_name = primary.map(|p| receiver_name(p, status));
        let transmitters: Vec<TransmitterView> = (0..2)
            .map(|i| {
                let unit = i as u8 + 1;
                let Some(st) = status else {
                    return TransmitterView {
                        unit,
                        connected: None,
                        name: None,
                        serial: None,
                        firmware: None,
                        battery: None,
                        charging: None,
                        radio_level: None,
                    };
                };
                match &st.tx[i] {
                    None => TransmitterView {
                        unit,
                        connected: Some(false),
                        name: None,
                        serial: None,
                        firmware: None,
                        battery: None,
                        charging: None,
                        radio_level: None,
                    },
                    Some(tx) => TransmitterView {
                        unit,
                        connected: Some(true),
                        name: tx.product_name.clone(),
                        serial: tx.serial.clone(),
                        firmware: tx.firmware.map(|f| f.to_string()),
                        battery: tx
                            .battery
                            .and_then(|g| battery_view(g, tx.charging.unwrap_or(false))),
                        charging: tx.charging,
                        radio_level: tx.level,
                    },
                }
            })
            .collect();

        let (usb_check, radio_check, radio) = self.usb_and_radio_checks(primary, source, &transmitters, now_ms);
        let audio_check = self.audio_input_check(primary, source, now_ms);
        let mute_check = mute_check(source);
        let default_check = self.default_check(source);
        let signal_check = self.signal_check(source, &signal, &radio);

        let verdict = self.verdict(
            primary,
            source,
            &radio,
            &signal,
            &transmitters,
            receiver_name.as_deref(),
            now_ms,
        );

        let inputs = self
            .graph
            .sources
            .iter()
            .map(|s| SourceRef {
                node_name: s.node_name.clone(),
                description: s.description.clone(),
                is_dji: self.is_receiver_source(s),
            })
            .collect::<Vec<_>>();
        let default_input = self.graph.default_source.as_ref().map(|name| {
            inputs.iter().find(|r| &r.node_name == name).cloned().unwrap_or(SourceRef {
                node_name: name.clone(),
                description: name.clone(),
                is_dji: false,
            })
        });

        Snapshot {
            simulated: self.simulated,
            demo_label: self.demo_label.clone(),
            connection,
            restarting: self.restarting(now_ms),
            jack,
            verdict,
            checks: vec![usb_check, radio_check, audio_check, mute_check, default_check, signal_check],
            receiver: primary.map(|p| ReceiverView {
                key: p.usb.key.clone(),
                name: receiver_name.clone().unwrap_or_default(),
                usb_id: format!("{:04x}:{:04x}", p.usb.vendor_id, p.usb.product_id),
                serial: status
                    .and_then(|s| s.rx.as_ref())
                    .and_then(|rx| rx.serial.clone())
                    .or_else(|| p.usb.serial.clone()),
                firmware: status
                    .and_then(|s| s.rx.as_ref())
                    .and_then(|rx| rx.firmware.map(|f| f.to_string())),
                protocol_version: status.and_then(|s| s.protocol_version),
                link: p.usb.link.clone(),
                telemetry_live: status.is_some(),
                gain_dial_db: status.and_then(|s| s.gain_dial),
                settings: status.map(|s| s.settings.clone()).unwrap_or_default(),
                alsa_cards: p.usb.alsa_cards.clone(),
                switched_off: p.usb.control_only(),
            }),
            other_receivers: self.receivers.len().saturating_sub(1),
            transmitters,
            audio: AudioView {
                service: self.audio_service.clone(),
                source: source.cloned(),
                default_input,
                default_configured: self.graph.configured_default_source.is_some(),
                inputs,
                signal,
                mic_test: self.mic_test.clone(),
            },
            meter: self.meter.clone(),
            usb_watch_error: self.usb_watch_error.clone(),
            device_settings: self.setting_views(now_ms),
            device_log: self.write_log(now_ms),
        }
    }

    fn signal_view(&self, now_ms: u64) -> SignalView {
        let s = &self.signal;
        let running = matches!(self.meter, MeterState::Running { .. });
        let fresh = s.last_frame_ms.is_some_and(|t| now_ms.saturating_sub(t) <= LEVEL_STALE_MS);
        if !(running && fresh) {
            return SignalView {
                status: SignalStatus::Unknown,
                peak_dbfs: None,
                loudness_dbfs: None,
                loudness: None,
                loudness_class: None,
                silent_for_ms: None,
                clipped_recently: false,
            };
        }
        let silent_for = s.silent_since_ms.map(|t| now_ms.saturating_sub(t));
        let status = match silent_for {
            Some(d) if d >= SILENCE_AFTER_MS => SignalStatus::Silent,
            _ if s.last_sound_ms.is_some() => SignalStatus::Present,
            _ => SignalStatus::Unknown,
        };
        SignalView {
            status,
            peak_dbfs: s.last_peak_dbfs,
            // Rounded so the snapshot (and the UI) only changes when the value does.
            loudness_dbfs: s.loudness.dbfs().map(f32::round),
            loudness: s.loudness.class().map(|c| c.label()),
            loudness_class: s.loudness.class(),
            silent_for_ms: silent_for,
            clipped_recently: s.last_clip_ms.is_some_and(|t| now_ms.saturating_sub(t) <= CLIP_HOLD_MS),
        }
    }

    fn usb_and_radio_checks(
        &self,
        primary: Option<&ReceiverEntry>,
        source: Option<&AudioSource>,
        transmitters: &[TransmitterView],
        now_ms: u64,
    ) -> (Check, Check, Radio) {
        let usb_label = tr("Empfänger (USB)", "Receiver (USB)");
        let radio_label = tr("Funkverbindung", "Radio link");

        if let Some(j) = self.jack_source() {
            let usb = check(CheckId::Usb, CheckLevel::Ok, usb_label, tr(format!("Über Klinke · {}", j.jack_label()), format!("Via jack · {}", j.jack_label()))).hint(
                tr(
                    "Der Empfänger hängt am analogen Eingang: Ton kommt an, aber keine Daten. Akku, \
                     Statuslämpchen und Geräteeinstellungen gibt es nur über USB-C.",
                    "The receiver is connected to the analog input: sound comes in, but no data. Battery, \
                     status light and device settings are only available over USB-C.",
                ),
            );
            let radio = check(CheckId::Radio, CheckLevel::Inactive, radio_label, tr("Nur über USB-C", "Only over USB-C"));
            return (usb, radio, Radio::NotApplicable);
        }
        let Some(p) = primary else {
            let usb = if !self.usb_ready {
                check(CheckId::Usb, CheckLevel::Pending, usb_label, tr("Wird gesucht …", "Searching …"))
            } else if source.is_some() {
                check(CheckId::Usb, CheckLevel::Ok, usb_label, tr("Über das Audiosystem erkannt", "Detected via the audio system"))
                    .hint(tr("USB-Details sind gerade nicht verfügbar.", "USB details aren't available right now."))
            } else {
                check(CheckId::Usb, CheckLevel::Error, usb_label, tr("Nicht angeschlossen", "Not connected")).hint(
                    tr(
                        "Empfänger mit einem USB-C-Datenkabel an den PC anschließen. \
                         Reine Ladekabel übertragen keine Daten.",
                        "Connect the receiver to the PC with a USB-C data cable. \
                         Charge-only cables don't carry data.",
                    ),
                )
            };
            let radio = check(CheckId::Radio, CheckLevel::Inactive, radio_label, "–");
            return (usb, radio, Radio::NotApplicable);
        };

        let usb_id = format!("{:04x}:{:04x}", p.usb.vendor_id, p.usb.product_id);
        let usb = match &p.usb.model_name {
            _ if p.usb.control_only() => check(CheckId::Usb, CheckLevel::Warn, usb_label, tr("Ausgeschaltet", "Switched off")).hint(receiver_off_hint()),
            Some(name) => check(CheckId::Usb, CheckLevel::Ok, usb_label, tr(format!("{name} angeschlossen"), format!("{name} connected"))),
            None => check(CheckId::Usb, CheckLevel::Warn, usb_label, tr(format!("Unbekanntes DJI-Gerät ({usb_id})"), format!("Unknown DJI device ({usb_id})")))
                .hint(tr("MicDeck kennt dieses Modell noch nicht. Ton und Pegel werden trotzdem geprüft.", "MicDeck doesn't know this model yet. Sound and level are still checked.")),
        };

        let (radio_check, radio) = match &p.usb.link {
            LinkState::Unsupported => (
                check(CheckId::Radio, CheckLevel::Inactive, radio_label, tr("Für dieses Modell nicht verfügbar", "Not available for this model")),
                Radio::NotApplicable,
            ),
            LinkState::Opening => (
                check(CheckId::Radio, CheckLevel::Pending, radio_label, tr("Verbinde …", "Connecting …")),
                Radio::Pending,
            ),
            LinkState::PermissionDenied => (
                check(CheckId::Radio, CheckLevel::Warn, radio_label, tr("Keine Berechtigung für Statusdaten", "No permission for status data")).hint(
                    tr(
                        "Für Funkstatus und Akku braucht MicDeck einmalig eine udev-Regel \
                         (siehe Einrichtung). Ton und Pegel funktionieren auch ohne.",
                        "For radio status and battery, MicDeck needs a one-time udev rule \
                         (see Setup). Sound and level work without it too.",
                    ),
                ),
                Radio::Unknown,
            ),
            LinkState::NoDriver => (
                check(CheckId::Radio, CheckLevel::Inactive, radio_label, tr("Noch nicht eingerichtet", "Not set up yet")).hint(
                    tr(
                        "Funkstatus, Akku und Geräteeinstellungen laufen über die Steuerschnittstelle \
                         des Empfängers. Windows lädt dafür von sich aus keinen Treiber (siehe Einrichtung). \
                         Ton, Pegel und Stummschalten funktionieren auch ohne.",
                        "Radio status, battery and device settings go through the receiver's control \
                         interface. Windows loads no driver for it by itself (see Setup). Sound, level \
                         and mute work without it.",
                    ),
                ),
                Radio::NotApplicable,
            ),
            LinkState::Busy => (
                check(CheckId::Radio, CheckLevel::Warn, radio_label, tr("Von anderem Programm belegt", "In use by another program")).hint(
                    tr(
                        "Ein anderes Programm nutzt die Steuerschnittstelle des Empfängers \
                         (z. B. DJI Mic Control oder dji-mic-mo im Browser). Schließe es, \
                         dann verbindet sich MicDeck automatisch.",
                        "Another program is using the receiver's control interface \
                         (e.g. DJI Mic Control or dji-mic-mo in the browser). Close it \
                         and MicDeck connects automatically.",
                    ),
                ),
                Radio::Unknown,
            ),
            LinkState::Failed { message } => (
                check(CheckId::Radio, CheckLevel::Warn, radio_label, tr("Steuerverbindung gestört", "Control link disrupted"))
                    .hint(tr(format!("{message}. Empfänger einmal aus- und wieder einstecken."), format!("{message}. Unplug the receiver and plug it back in."))),
                Radio::Unknown,
            ),
            LinkState::Open if p.usb.control_only() && p.live_status(now_ms).is_none() => (
                check(CheckId::Radio, CheckLevel::Inactive, radio_label, tr("Empfänger aus", "Receiver off")),
                Radio::Unknown,
            ),
            LinkState::Open => {
                if p.live_status(now_ms).is_some() {
                    let units: Vec<u8> = transmitters
                        .iter()
                        .filter(|t| t.connected == Some(true))
                        .map(|t| t.unit)
                        .collect();
                    let c = if units.is_empty() {
                        check(CheckId::Radio, CheckLevel::Warn, radio_label, unit_list(&units)).hint(
                            tr(
                                "Sender einschalten (Einschalttaste) und prüfen, ob sie mit diesem \
                                 Empfänger gekoppelt sind. Ohne Sender liefert der Empfänger nur Stille.",
                                "Switch on the transmitters (power button) and check that they're paired \
                                 with this receiver. Without a transmitter the receiver only delivers silence.",
                            ),
                        )
                    } else {
                        check(CheckId::Radio, CheckLevel::Ok, radio_label, unit_list(&units))
                    };
                    (c, Radio::Known(units))
                } else if [p.link_open_ms, p.last_frame_ms]
                    .iter()
                    .flatten()
                    .any(|&t| now_ms.saturating_sub(t) < TELEMETRY_GRACE_MS)
                {
                    // Just opened, or a short gap in an otherwise working stream.
                    (
                        check(CheckId::Radio, CheckLevel::Pending, radio_label, tr("Warte auf Statusdaten …", "Waiting for status data …")),
                        Radio::Pending,
                    )
                } else {
                    (
                        check(CheckId::Radio, CheckLevel::Warn, radio_label, tr("Keine Statusdaten", "No status data")).hint(
                            tr(
                                "Der Empfänger sendet keine lesbaren Statusdaten – vermutlich eine \
                                 Firmware, die MicDeck noch nicht kennt. Ton und Pegel werden trotzdem geprüft.",
                                "The receiver isn't sending readable status data – probably a \
                                 firmware MicDeck doesn't know yet. Sound and level are still checked.",
                            ),
                        ),
                        Radio::Unknown,
                    )
                }
            }
        };
        (usb, radio_check, radio)
    }

    fn audio_input_check(
        &self,
        primary: Option<&ReceiverEntry>,
        source: Option<&AudioSource>,
        now_ms: u64,
    ) -> Check {
        let label = tr("Audioeingang", "Audio input");
        match &self.audio_service {
            AudioService::Unavailable { reason } if cfg!(windows) => {
                check(CheckId::AudioInput, CheckLevel::Error, label, tr("Windows-Audio nicht erreichbar", "Windows audio not reachable")).hint(
                    tr(
                        format!("{reason}. Ab- und wieder anmelden oder den PC neu starten."),
                        format!("{reason}. Sign out and back in, or restart the PC."),
                    ),
                )
            }
            AudioService::Unavailable { reason } => {
                check(CheckId::AudioInput, CheckLevel::Error, label, tr("PipeWire nicht erreichbar", "PipeWire not reachable")).hint(
                    tr(
                        format!(
                            "{reason}. Ab- und wieder anmelden oder im Terminal \
                             „systemctl --user restart pipewire wireplumber“ ausführen."
                        ),
                        format!(
                            "{reason}. Log out and back in, or run \
                             \"systemctl --user restart pipewire wireplumber\" in a terminal."
                        ),
                    ),
                )
            }
            AudioService::Connecting => {
                check(CheckId::AudioInput, CheckLevel::Pending, label, if cfg!(windows) {
                    tr("Verbinde mit Windows-Audio …", "Connecting to Windows audio …")
                } else {
                    tr("Verbinde mit PipeWire …", "Connecting to PipeWire …")
                })
            }
            AudioService::Available => match (source, primary) {
                (Some(s), _) if s.state == Some(NodeRunState::Error) => {
                    check(CheckId::AudioInput, CheckLevel::Warn, label, tr(format!("„{}“ meldet einen Fehler", s.description), format!("\"{}\" reports an error", s.description)))
                        .hint(tr("Empfänger einmal aus- und wieder einstecken.", "Unplug the receiver and plug it back in."))
                }
                (Some(s), _) => check(CheckId::AudioInput, CheckLevel::Ok, label, tr(format!("„{}“", s.description), format!("\"{}\"", s.description))),
                (None, Some(p)) if p.usb.control_only() => {
                    check(CheckId::AudioInput, CheckLevel::Error, label, tr("Empfänger ist aus", "Receiver is off")).hint(receiver_off_hint())
                }
                (None, Some(p)) if now_ms.saturating_sub(p.attached_ms) < AUDIO_SETUP_GRACE_MS => {
                    check(CheckId::AudioInput, CheckLevel::Pending, label, tr("Wird eingerichtet …", "Setting up …"))
                }
                (None, Some(p)) if p.usb.alsa_cards.is_empty() && !p.usb.audio_driver_bound() => {
                    check(CheckId::AudioInput, CheckLevel::Error, label, tr("Kein Audiotreiber geladen", "No audio driver loaded")).hint(
                        if cfg!(windows) {
                            tr(
                                "Windows erkennt das USB-Gerät, aber nicht als Audiogerät. Einen anderen \
                                 USB-Anschluss oder ein anderes Kabel probieren und den Empfänger neu einstecken.",
                                "Windows detects the USB device, but not as an audio device. Try a different \
                                 USB port or cable and plug the receiver back in.",
                            )
                        } else {
                            tr(
                                "Linux erkennt das USB-Gerät, aber nicht als Audiogerät. Einen anderen \
                                 USB-Anschluss oder ein anderes Kabel probieren und den Empfänger neu einstecken.",
                                "Linux detects the USB device, but not as an audio device. Try a different \
                                 USB port or cable and plug the receiver back in.",
                            )
                        },
                    )
                }
                (None, Some(_)) => {
                    check(CheckId::AudioInput, CheckLevel::Error, label, tr("Im Audiosystem nicht verfügbar", "Not available in the audio system")).hint(
                        tr(
                            "Das Gerät ist als Soundkarte bekannt, bietet aber keinen Eingang an. In den \
                             Toneinstellungen beim Gerät ein Profil mit Eingang wählen (nicht „Aus“).",
                            "The device is known as a sound card but offers no input. In the sound \
                             settings, pick a profile with input for the device (not \"Off\").",
                        ),
                    )
                }
                (None, None) => check(CheckId::AudioInput, CheckLevel::Inactive, label, "–"),
            },
        }
    }

    fn default_check(&self, source: Option<&AudioSource>) -> Check {
        let label = tr("Standard-Mikrofon", "Default microphone");
        let Some(s) = source else {
            return check(CheckId::DefaultInput, CheckLevel::Inactive, label, "–");
        };
        match &self.graph.default_source {
            Some(d) if *d == s.node_name => {
                check(CheckId::DefaultInput, CheckLevel::Ok, label, tr("Ist Standard-Mikrofon", "Is the default microphone"))
            }
            Some(d) => {
                let other = self
                    .graph
                    .sources
                    .iter()
                    .find(|x| &x.node_name == d)
                    .map(|x| x.description.clone())
                    .unwrap_or_else(|| d.clone());
                check(CheckId::DefaultInput, CheckLevel::Warn, label, tr(format!("Standard ist „{other}“"), format!("Default is \"{other}\""))).hint(
                    tr(
                        "Programme, die das Standard-Mikrofon nutzen (z. B. Discord oder der Browser), \
                         hören den DJI-Empfänger nicht. In den Toneinstellungen unter „Eingabe“ den \
                         DJI-Empfänger auswählen.",
                        "Programs that use the default microphone (e.g. Discord or the browser) \
                         won't hear the DJI receiver. In the sound settings under \"Input\", \
                         select the DJI receiver.",
                    ),
                )
            }
            None => check(CheckId::DefaultInput, CheckLevel::Warn, label, tr("Kein Standard festgelegt", "No default set")).hint(
                tr(
                    format!(
                        "{OS} hat gerade kein Standard-Mikrofon; Programme wählen dann selbst eins. \
                         In den Toneinstellungen unter „Eingabe“ den DJI-Empfänger auswählen."
                    ),
                    format!(
                        "{OS} has no default microphone right now; programs then pick one themselves. \
                         In the sound settings under \"Input\", select the DJI receiver."
                    ),
                ),
            ),
        }
    }

    fn signal_check(&self, source: Option<&AudioSource>, signal: &SignalView, radio: &Radio) -> Check {
        let label = tr("Ton kommt an", "Sound coming in");
        if source.is_none() {
            return check(CheckId::Signal, CheckLevel::Inactive, label, "–");
        }
        match signal.status {
            SignalStatus::Present if signal.clipped_recently => {
                check(CheckId::Signal, CheckLevel::Warn, label, tr("Übersteuert", "Clipping")).hint(
                    tr("Der Pegel erreicht 0 dBFS. Gain am Empfänger senken oder mehr Abstand zum Mikrofon halten.", "The level reaches 0 dBFS. Lower the gain on the receiver or keep more distance from the mic."),
                )
            }
            SignalStatus::Present => {
                let value = match (signal.loudness, signal.loudness_dbfs) {
                    (Some(label), Some(db)) => format!("{label} · Ø\u{a0}{}\u{a0}dB", format!("{db:.0}").replace('-', "−")),
                    _ => tr("Ja", "Yes").into(),
                };
                check(CheckId::Signal, CheckLevel::Ok, label, value)
            }
            SignalStatus::Silent => {
                let muted = source.is_some_and(|s| s.muted == Some(true));
                let zero_volume = source.is_some_and(|s| s.volume.is_some_and(|v| v <= 0.0));
                let hint = match radio {
                    // The mute check already says how to fix this; don't send
                    // people off to replug hardware that works.
                    _ if muted => tr("Der Eingang ist stummgeschaltet, deshalb kommt nur Stille an.", "The input is muted, so only silence comes in."),
                    _ if zero_volume => tr("Die Eingangslautstärke steht auf 0\u{a0}%, deshalb kommt nur Stille an.", "The input volume is at 0\u{a0}%, so only silence comes in."),
                    Radio::Known(units) if units.is_empty() => {
                        tr("Es ist kein Sender verbunden, deshalb liefert der Empfänger nur Stille.", "No transmitter is connected, so the receiver only delivers silence.")
                    }
                    Radio::Known(_) => {
                        tr(
                            "Ein Sender ist verbunden, trotzdem kommt nur Stille an. Sender aus- und \
                             wieder einschalten; hilft das nicht, den Empfänger neu einstecken.",
                            "A transmitter is connected, but only silence comes in. Switch the \
                             transmitter off and on again; if that doesn't help, replug the receiver.",
                        )
                    }
                    _ => tr("Es kommt nur digitale Stille an. Ist ein Sender eingeschaltet?", "Only digital silence is coming in. Is a transmitter switched on?"),
                };
                check(CheckId::Signal, CheckLevel::Warn, label, tr("Nur Stille", "Only silence")).hint(hint)
            }
            SignalStatus::Unknown => match &self.meter {
                MeterState::Failed { message } => {
                    check(CheckId::Signal, CheckLevel::Warn, label, tr("Pegelmessung fehlgeschlagen", "Level measurement failed")).hint(message.clone())
                }
                _ if !self.meter_wanted => {
                    check(CheckId::Signal, CheckLevel::Inactive, label, tr("Pegelmessung pausiert", "Level measurement paused"))
                }
                _ => check(CheckId::Signal, CheckLevel::Pending, label, tr("Wird gemessen …", "Measuring …")),
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn verdict(
        &self,
        primary: Option<&ReceiverEntry>,
        source: Option<&AudioSource>,
        radio: &Radio,
        signal: &SignalView,
        transmitters: &[TransmitterView],
        receiver_name: Option<&str>,
        now_ms: u64,
    ) -> Verdict {
        let v = |level, title: &str, detail: String| Verdict { level, title: title.into(), detail };

        if let AudioService::Unavailable { .. } = self.audio_service {
            return v(
                Level::Error,
                tr("Audiosystem nicht erreichbar", "Audio system not reachable"),
                if cfg!(windows) {
                    tr("Windows-Audio läuft nicht – gerade kann kein Programm aufnehmen.", "Windows audio isn't running – no program can record right now.")
                } else {
                    tr("PipeWire läuft nicht – gerade kann kein Programm aufnehmen.", "PipeWire isn't running – no program can record right now.")
                }
                .into(),
            );
        }
        if self.restarting(now_ms) {
            return v(
                Level::Pending,
                tr("Startet neu …", "Restarting …"),
                tr("Der Empfänger startet neu – das Mikrofon verbindet sich gleich wieder.", "The receiver is restarting – the mic will reconnect in a moment.").into(),
            );
        }
        if !self.usb_ready || self.audio_service == AudioService::Connecting {
            return v(Level::Pending, tr("Wird geprüft …", "Checking …"), tr("MicDeck sucht nach dem Empfänger.", "MicDeck is looking for the receiver.").into());
        }
        let Some(s) = source else {
            return match primary {
                None => v(Level::Error, tr("Nicht verbunden", "Not connected"), tr("Kein DJI-Empfänger am USB gefunden.", "No DJI receiver found on USB.").into()),
                Some(p) if p.usb.control_only() => v(
                    Level::Error,
                    tr("Empfänger ist aus", "Receiver is off"),
                    tr("Taste am Empfänger kurz gedrückt halten, bis er sucht – das Mikrofon verbindet sich dann.", "Press and hold the button on the receiver briefly until it searches – the mic then connects.").into(),
                ),
                Some(p) if now_ms.saturating_sub(p.attached_ms) < AUDIO_SETUP_GRACE_MS => v(
                    Level::Pending,
                    tr("Empfänger erkannt", "Receiver detected"),
                    tr("Der Audioeingang wird eingerichtet …", "Setting up the audio input …").into(),
                ),
                Some(_) => v(
                    Level::Error,
                    tr("Kein Audioeingang", "No audio input"),
                    tr(
                        format!("Der Empfänger steckt am USB, aber {OS} stellt keinen Audioeingang bereit."),
                        format!("The receiver is plugged into USB, but {OS} provides no audio input."),
                    ),
                ),
            };
        };

        if s.muted == Some(true) {
            return v(Level::Warn, tr("Stummgeschaltet", "Muted"), tr(format!("Der DJI-Eingang ist in {OS} stummgeschaltet."), format!("The DJI input is muted in {OS}.")));
        }
        if matches!(radio, Radio::Known(units) if units.is_empty()) {
            return v(
                Level::Warn,
                tr("Verbunden – kein Sender aktiv", "Connected – no transmitter active"),
                tr("Der Empfänger ist bereit, aber kein Sender ist eingeschaltet. Es kommt kein Ton an.", "The receiver is ready, but no transmitter is switched on. No sound is coming in.").into(),
            );
        }
        if signal.status == SignalStatus::Silent {
            return v(
                Level::Warn,
                tr("Verbunden – aber kein Ton", "Connected – but no sound"),
                tr("Am PC kommt nur digitale Stille an.", "Only digital silence is reaching the PC.").into(),
            );
        }
        if s.volume.is_some_and(|vol| vol <= 0.0) {
            return v(Level::Warn, tr("Lautstärke auf 0 %", "Volume at 0 %"), tr("Der DJI-Eingang ist ganz leise gestellt.", "The DJI input is turned all the way down.").into());
        }
        if self.graph.default_source.as_deref() != Some(s.node_name.as_str()) {
            return v(
                Level::Warn,
                tr("Nicht als Standard ausgewählt", "Not selected as default"),
                tr("Programme, die das Standard-Mikrofon nutzen, hören ein anderes Gerät.", "Programs that use the default microphone hear a different device.").into(),
            );
        }
        if let Some(j) = self.jack_source() {
            return v(Level::Ok, tr("Einsatzbereit", "Ready"), tr(format!("Über Klinke ({}) · Ton ohne Gerätedaten", j.jack_label()), format!("Via jack ({}) · sound without device data", j.jack_label())));
        }
        if let Some(t) = transmitters.iter().find(|t| t.battery.as_ref().is_some_and(|b| b.critical)) {
            return v(
                Level::Warn,
                tr("Akku fast leer", "Battery almost empty"),
                tr(format!("Sender {} schaltet sich gleich ab.", t.unit), format!("Transmitter {} is about to switch off.", t.unit)),
            );
        }
        let sound_confirmed = signal.status == SignalStatus::Present;
        match radio {
            Radio::Pending if !sound_confirmed => {
                return v(Level::Pending, tr("Wird geprüft …", "Checking …"), tr("Warte auf Daten vom Empfänger.", "Waiting for data from the receiver.").into());
            }
            Radio::Unknown | Radio::NotApplicable if !sound_confirmed => {
                return v(
                    Level::Warn,
                    tr("Verbunden – Sender-Status unbekannt", "Connected – transmitter status unknown"),
                    tr("Ob ein Sender sendet, lässt sich gerade nicht prüfen.", "Whether a transmitter is sending can't be checked right now.").into(),
                );
            }
            _ => {}
        }

        let mut parts = vec![receiver_name.unwrap_or(tr("DJI-Empfänger", "DJI receiver")).to_string()];
        if let Radio::Known(units) = radio {
            parts.push(unit_list(units));
        }
        if sound_confirmed {
            parts.push(tr("Ton kommt an", "Sound coming in").into());
        }
        v(Level::Ok, tr("Einsatzbereit", "Ready"), parts.join(" · "))
    }
}

fn mute_check(source: Option<&AudioSource>) -> Check {
    let label = tr("Lautstärke", "Volume");
    let Some(s) = source else {
        return check(CheckId::Mute, CheckLevel::Inactive, label, "–");
    };
    if s.muted == Some(true) {
        return check(CheckId::Mute, CheckLevel::Warn, label, tr("Stummgeschaltet", "Muted"))
            .hint(tr("In den Toneinstellungen unter „Eingabe“ die Stummschaltung aufheben.", "Unmute it in the sound settings under \"Input\"."));
    }
    // No-break space keeps "100 %" together when the value wraps.
    match s.volume {
        Some(v) if v <= 0.0 => check(CheckId::Mute, CheckLevel::Warn, label, "0\u{a0}%")
            .hint(tr("In den Toneinstellungen die Eingangslautstärke erhöhen.", "Raise the input volume in the sound settings.")),
        Some(v) => check(CheckId::Mute, CheckLevel::Ok, label, tr(format!("{:.0}\u{a0}% · nicht stumm", v * 100.0), format!("{:.0}\u{a0}% · not muted", v * 100.0))),
        None => check(CheckId::Mute, CheckLevel::Ok, label, tr("Nicht stumm", "Not muted")),
    }
}

fn receiver_name(p: &ReceiverEntry, status: Option<&dji_protocol::DeviceStatus>) -> String {
    status
        .and_then(|s| s.rx.as_ref())
        .and_then(|rx| rx.product_name.clone())
        .or_else(|| p.usb.model_name.clone())
        .or_else(|| p.usb.product_string.clone())
        .unwrap_or_else(|| tr("DJI-Empfänger", "DJI receiver").into())
}
