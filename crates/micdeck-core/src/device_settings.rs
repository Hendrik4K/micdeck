//! The receiver and transmitter settings MicDeck shows, laid out like the
//! device settings page of DJI's phone app, and the rules for when one can be
//! changed. Only settings marked [`Access::Writable`] are ever sent; the USB
//! adapter checks [`writable`] again right before writing.

use serde::Serialize;

use crate::lang::tr;
use crate::model::WritePhase;
use crate::state::{State, WRITE_KEEP_MS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Receiver,
    Transmitter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// MicDeck changes it over USB and reads the result back.
    Writable,
    /// Shown, but never sent; the text (German, English) says why.
    Locked(&'static str, &'static str),
}

/// One setting as MicDeck offers it. `id` and the option values are the
/// setting table's (`dji_protocol`); everything else is MicDeck's wording.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub id: &'static str,
    pub group: Group,
    /// German; [`Spec::label`] gives the active language.
    pub label: &'static str,
    pub label_en: &'static str,
    /// German; [`Spec::description`] gives the active language.
    pub description: &'static str,
    pub description_en: &'static str,
    /// `(value, German label)`; `off`/`on` make a switch. The English label
    /// comes from [`option_label`].
    pub options: &'static [(&'static str, &'static str)],
    pub access: Access,
    /// The receiver only reports this while a transmitter is connected.
    pub needs_transmitter: bool,
}

const SWITCH: &[(&str, &str)] = &[("off", "Aus"), ("on", "An")];

impl Spec {
    /// The label in the active language.
    pub fn label(&self) -> &'static str {
        tr(self.label, self.label_en)
    }

    /// The description in the active language.
    pub fn description(&self) -> &'static str {
        tr(self.description, self.description_en)
    }
}

/// An option's German label from [`Spec::options`] in the active language.
pub fn option_label(de: &'static str) -> &'static str {
    let en = match de {
        "Aus" => "Off",
        "An" => "On",
        "Einfach" => "Basic",
        "Stark" => "Strong",
        "Voll" => "Rich",
        "Hell" => "Bright",
        // Mono, Stereo, Standard read the same in English.
        other => other,
    };
    tr(de, en)
}

/// In the order of DJI's app.
pub const SPECS: &[Spec] = &[
    Spec {
        id: "noise-cancel-power",
        group: Group::Receiver,
        label: "Rauschminderung",
        label_en: "Noise reduction",
        description: "Filtert Umgebungsgeräusche heraus. Ein kurzer Druck auf die Sendertaste schaltet sie ebenfalls um.",
        description_en: "Filters out background noise. A short press on the transmitter button also toggles it.",
        options: SWITCH,
        access: Access::Writable,
        needs_transmitter: false,
    },
    Spec {
        id: "noise-cancel",
        group: Group::Receiver,
        label: "Geräuschunterdrückung",
        label_en: "Noise cancelling",
        description: "Einfach bewahrt die Klangtreue in ruhigen Räumen, Stark filtert mehr Lärm, etwa draußen.",
        description_en: "Basic keeps the sound natural in quiet rooms, Strong filters more noise, e.g. outdoors.",
        options: &[("basic", "Einfach"), ("strong", "Stark")],
        access: Access::Writable,
        needs_transmitter: false,
    },
    Spec {
        id: "stereo",
        group: Group::Receiver,
        label: "Audio-Kanal",
        label_en: "Audio channel",
        description: "Stereo legt Sender 1 auf links und Sender 2 auf rechts.",
        description_en: "Stereo puts transmitter 1 on the left and transmitter 2 on the right.",
        options: &[("mono", "Mono"), ("stereo", "Stereo")],
        access: Access::Writable,
        needs_transmitter: false,
    },
    Spec {
        id: "safety-track",
        group: Group::Receiver,
        label: "Backup-Aufnahme",
        label_en: "Backup recording",
        description: "Nimmt eine zweite, leisere Spur als Reserve auf. Die Spuren trennst du später beim Schnitt.",
        description_en: "Records a second, quieter track as a backup. You split the tracks later when editing.",
        options: SWITCH,
        access: Access::Writable,
        needs_transmitter: false,
    },
    Spec {
        id: "low-cut",
        group: Group::Receiver,
        label: "Hochpassfilter",
        label_en: "Low-cut filter",
        description: "Senkt tiefe Störgeräusche wie Wind, Trittschall und Brummen ab.",
        description_en: "Reduces low-frequency noise like wind, footsteps and hum.",
        options: SWITCH,
        access: Access::Writable,
        needs_transmitter: true,
    },
    Spec {
        id: "clip-limiter",
        group: Group::Receiver,
        label: "Clipping-Kontrolle",
        label_en: "Clipping control",
        description: "Nimmt die Lautstärke automatisch zurück, bevor das Signal übersteuert.",
        description_en: "Automatically turns the volume down before the signal clips.",
        options: SWITCH,
        access: Access::Writable,
        needs_transmitter: false,
    },
    Spec {
        id: "auto-off-15m",
        group: Group::Receiver,
        label: "Automatische Abschaltung",
        label_en: "Auto power off",
        description: "Schaltet den Empfänger aus, wenn er 15 Minuten ohne Verbindung und unbenutzt ist.",
        description_en: "Switches the receiver off after 15 minutes without a connection and unused.",
        options: SWITCH,
        access: Access::Writable,
        needs_transmitter: false,
    },
    Spec {
        id: "camera-power",
        group: Group::Receiver,
        label: "Empfänger An/Aus mit Kamera",
        label_en: "Receiver on/off with camera",
        description: "Schaltet den Empfänger zusammen mit der Kamera ein und aus.",
        description_en: "Switches the receiver on and off together with the camera.",
        options: SWITCH,
        access: Access::Writable,
        needs_transmitter: false,
    },
    Spec {
        id: "plug-free",
        group: Group::Receiver,
        label: "Externer Lautsprecher ohne Stecker",
        label_en: "External speaker without plug",
        description: "Tonausgabe über den Adapter für Mobilgeräte am Erweiterungsanschluss.",
        description_en: "Sound output through the mobile adapter on the expansion port.",
        options: SWITCH,
        access: Access::Locked(
            "Das Umschalten startet den Empfänger neu und unterbricht den Ton am PC. Bitte in der DJI-App ändern.",
            "Switching it restarts the receiver and cuts the sound on the PC. Please change it in the DJI app.",
        ),
        needs_transmitter: false,
    },
    Spec {
        id: "tx-auto-off-15m",
        group: Group::Transmitter,
        label: "Automatische Abschaltung",
        label_en: "Auto power off",
        description: "Schaltet den Sender aus, wenn er 15 Minuten nicht verbunden ist, nicht aufnimmt und nicht bedient wird.",
        description_en: "Switches the transmitter off after 15 minutes without a connection, recording or use.",
        options: SWITCH,
        access: Access::Writable,
        needs_transmitter: true,
    },
    Spec {
        id: "noise-cancel-button",
        group: Group::Transmitter,
        label: "Einschalttaste für Rauschminderung",
        label_en: "Noise reduction button",
        description: "Ein kurzer Druck auf die Sendertaste schaltet die Rauschminderung ein oder aus.",
        description_en: "A short press on the transmitter button switches noise reduction on or off.",
        options: SWITCH,
        access: Access::Writable,
        needs_transmitter: true,
    },
    Spec {
        id: "mic-leds",
        group: Group::Transmitter,
        label: "Mikrofon-LED",
        label_en: "Microphone LED",
        description: "Statusleuchte am Sender.",
        description_en: "Status light on the transmitter.",
        options: SWITCH,
        access: Access::Writable,
        needs_transmitter: true,
    },
    Spec {
        id: "voice-tone",
        group: Group::Transmitter,
        label: "Klangfarbe",
        label_en: "Voice tone",
        description: "Standard, voller oder heller Klang.",
        description_en: "Standard, rich or bright sound.",
        options: &[("standard", "Standard"), ("rich", "Voll"), ("bright", "Hell")],
        access: Access::Locked("Gibt es nur beim DJI Mic Mini 2.", "Only available on the DJI Mic Mini 2."),
        needs_transmitter: true,
    },
];

/// Setting id of a write that restarts the receiver instead of changing a
/// setting. The receiver reboots whenever its plug-free speaker setting is
/// written – even with the value it already has (checked on real hardware:
/// back with the microphone connected after about 6 s). That is the only
/// known way to restart it; the value sent is always the current one.
pub const RESTART: &str = "receiver-restart";

/// The spec for `id`, if MicDeck shows that setting.
pub fn spec(id: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.id == id)
}

/// True if MicDeck may send `value` for setting `id` at all.
pub fn writable(id: &str, value: &str) -> bool {
    spec(id).is_some_and(|s| s.access == Access::Writable && s.options.iter().any(|(v, _)| *v == value))
}

/// Label of `value` for setting `id`, falling back to the raw value.
pub fn value_label(id: &str, value: &str) -> String {
    spec(id)
        .and_then(|s| s.options.iter().find(|(v, _)| *v == value))
        .map_or_else(|| value.to_string(), |(_, label)| option_label(label).to_string())
}

/// What the device has to look like for a setting to be changeable.
pub(crate) struct DeviceFacts<'a> {
    pub status: &'a dji_protocol::DeviceStatus,
    /// Transmitters switched on and linked right now.
    pub transmitters: usize,
}

impl DeviceFacts<'_> {
    fn is(&self, id: &str, value: &str) -> bool {
        self.status.settings.get(id).is_some_and(|v| v == value)
    }

    /// Mono with fewer than two transmitters: stereo would leave one side
    /// silent (transmitter 1 left, 2 right), so mono is the only sensible value.
    fn mono_only(&self, spec: &Spec) -> bool {
        spec.id == "stereo" && self.transmitters < 2 && self.is("stereo", "mono")
    }
}

/// Why `spec` cannot be changed right now, or `None` if it can.
pub(crate) fn lock_reason(spec: &Spec, facts: &DeviceFacts) -> Option<String> {
    if let Access::Locked(de, en) = spec.access {
        return Some(tr(de, en).into());
    }
    let command = dji_protocol::model_by_id(&facts.status.model_id)
        .and_then(|m| m.settings().iter().find(|s| s.id == spec.id));
    match (command, facts.status.protocol_version) {
        (None, _) => return Some(tr("Für dieses Modell nicht bekannt.", "Not known for this model.").into()),
        (Some(c), Some(1)) if c.v1_command.is_none() => {
            return Some(tr("Braucht die Empfänger-Firmware 02 oder neuer.", "Needs receiver firmware 02 or newer.").into());
        }
        (_, None) => return Some(tr("Der Empfänger meldet sich noch.", "The receiver is still checking in.").into()),
        _ => {}
    }
    if !facts.status.settings.contains_key(spec.id) {
        return Some(if spec.needs_transmitter && facts.transmitters == 0 {
            tr(
                "Erst einen Sender einschalten, dann lässt sich das einstellen.",
                "Switch on a transmitter first, then you can change this.",
            )
            .into()
        } else {
            tr("Der Empfänger meldet diesen Wert gerade nicht.", "The receiver isn't reporting this value right now.").into()
        });
    }
    if facts.mono_only(spec) {
        return Some(
            tr(
                "Stereo braucht zwei Sender (Sender 1 links, Sender 2 rechts).",
                "Stereo needs two transmitters (transmitter 1 left, transmitter 2 right).",
            )
            .into(),
        );
    }
    match spec.id {
        "noise-cancel" if facts.is("noise-cancel-power", "off") => {
            Some(tr("Erst die Rauschminderung einschalten.", "Switch on noise reduction first.").into())
        }
        "safety-track" if facts.is("stereo", "stereo") => {
            Some(tr("Nur im Mono-Modus verfügbar.", "Only available in mono mode.").into())
        }
        "stereo" if facts.is("safety-track", "on") => {
            Some(tr("Erst die Backup-Aufnahme ausschalten.", "Switch off backup recording first.").into())
        }
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionView {
    pub value: &'static str,
    pub label: &'static str,
}

/// One setting as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingView {
    pub id: &'static str,
    pub group: Group,
    pub label: &'static str,
    pub description: &'static str,
    pub options: Vec<OptionView>,
    /// Two options `off`/`on`: show a switch.
    pub switch: bool,
    /// What the receiver reports right now.
    pub value: Option<String>,
    /// Why it cannot be changed right now.
    pub locked: Option<String>,
    /// MicDeck never sends this setting (as opposed to a temporary lock).
    pub unsupported: bool,
    /// Only the current value makes sense right now (mono with one
    /// transmitter): show it as text, not as a control.
    pub fixed: bool,
    /// The value being written right now.
    pub pending: Option<String>,
}

/// One setting change in the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteLogView {
    pub request: u64,
    pub unix_ms: u64,
    pub setting: String,
    pub label: String,
    pub from: Option<String>,
    pub to: String,
    pub phase: WritePhase,
    pub summary: String,
    /// `None` while the change is still running.
    pub ok: Option<bool>,
    pub seq: Option<u16>,
    pub packet: Option<String>,
}

/// One-liner for a phase of a change to `setting`, in the active language.
pub fn phase_summary(setting: &str, phase: &WritePhase) -> String {
    match phase {
        WritePhase::Rejected { reason } => tr(format!("Nicht gesendet: {reason}"), format!("Not sent: {reason}")),
        WritePhase::Sent => tr("Gesendet, wartet auf Bestätigung …", "Sent, waiting for confirmation …").into(),
        WritePhase::Acknowledged => tr("Bestätigt, wird zurückgelesen …", "Confirmed, reading back …").into(),
        WritePhase::Confirmed => tr("Übernommen und zurückgelesen", "Applied and read back").into(),
        WritePhase::Refused => tr("Vom Empfänger abgelehnt", "Refused by the receiver").into(),
        WritePhase::NoAnswer => tr("Keine Antwort vom Empfänger", "No answer from the receiver").into(),
        WritePhase::NotApplied { reported: Some(v) } => {
            let value = value_label(setting, v);
            tr(
                format!("Bestätigt, aber der Empfänger meldet weiter „{value}“"),
                format!("Confirmed, but the receiver still reports \"{value}\""),
            )
        }
        WritePhase::NotApplied { reported: None } => {
            tr("Bestätigt, aber nicht zurückgelesen", "Confirmed, but not read back").into()
        }
        WritePhase::Failed { message } => tr(format!("Fehler: {message}"), format!("Error: {message}")),
    }
}

impl State {
    /// Every setting MicDeck shows, with its value and whether it can be changed.
    pub(crate) fn setting_views(&self, now_ms: u64) -> Vec<SettingView> {
        let primary = self.primary();
        let status = primary.and_then(|p| p.live_status(now_ms));
        let pending = self.pending_write(now_ms);
        SPECS
            .iter()
            .map(|spec| {
                let facts = status.map(|status| DeviceFacts {
                    status,
                    transmitters: status.tx.iter().flatten().count(),
                });
                let locked = match &facts {
                    _ if self.simulated && spec.access == Access::Writable => {
                        Some(demo_mode().to_string())
                    }
                    Some(facts) => lock_reason(spec, facts),
                    None if primary.is_none() => Some(no_receiver().into()),
                    None if primary.is_some_and(|p| p.usb.control_only()) => {
                        Some(tr("Empfänger ist aus.", "Receiver is off.").into())
                    }
                    None if primary.is_some_and(|p| p.usb.link == crate::model::LinkState::NoDriver) => Some(
                        tr("Steuerung noch nicht eingerichtet.", "Control interface not set up yet.").into(),
                    ),
                    None => Some(tr("Keine Statusdaten vom Empfänger.", "No status data from the receiver.").into()),
                };
                SettingView {
                    id: spec.id,
                    group: spec.group,
                    label: spec.label(),
                    description: spec.description(),
                    options: spec
                        .options
                        .iter()
                        .map(|&(value, label)| OptionView { value, label: option_label(label) })
                        .collect(),
                    switch: spec.options.iter().map(|(v, _)| *v).eq(["off", "on"]),
                    value: status.and_then(|s| s.settings.get(spec.id).cloned()),
                    locked,
                    unsupported: matches!(spec.access, Access::Locked(..)),
                    fixed: facts.as_ref().is_some_and(|f| f.mono_only(spec)),
                    pending: pending.filter(|r| r.report.setting == spec.id).map(|r| r.report.value.clone()),
                }
            })
            .collect()
    }

    /// The setting changes, newest first.
    pub(crate) fn write_log(&self, now_ms: u64) -> Vec<WriteLogView> {
        self.writes
            .iter()
            .rev()
            .filter(|r| now_ms.saturating_sub(r.started_ms) <= WRITE_KEEP_MS)
            .map(|r| {
                let phase = r.phase(now_ms);
                let setting = r.report.setting.as_str();
                WriteLogView {
                    request: r.report.request,
                    unix_ms: r.report.unix_ms,
                    setting: setting.to_string(),
                    label: spec(setting).map_or_else(|| setting.to_string(), |s| s.label().to_string()),
                    from: r.from.as_deref().map(|v| value_label(setting, v)),
                    to: value_label(setting, &r.report.value),
                    summary: phase_summary(setting, &phase),
                    ok: phase.is_final().then_some(phase == WritePhase::Confirmed),
                    phase,
                    seq: r.report.seq,
                    packet: r.report.packet.clone(),
                }
            })
            .collect()
    }

    /// Checks a requested change. `Ok` holds the receiver to send it to,
    /// `Err` the reason it must not be sent.
    pub fn setting_target(&self, id: &str, value: &str, now_ms: u64) -> Result<String, String> {
        if self.simulated {
            return Err(demo_mode().into());
        }
        if !spec(id).is_some_and(|s| s.options.iter().any(|(v, _)| *v == value)) {
            return Err(tr("Unbekannte Einstellung.", "Unknown setting.").into());
        }
        if self.pending_write(now_ms).is_some() {
            return Err(tr("Eine andere Änderung läuft noch.", "Another change is still running.").into());
        }
        let view = self.setting_views(now_ms).into_iter().find(|v| v.id == id);
        match view {
            Some(SettingView { locked: Some(reason), .. }) => Err(reason),
            Some(SettingView { value: Some(current), .. }) if current == value => {
                Err(tr("Ist bereits so eingestellt.", "Already set like this.").into())
            }
            _ => self.primary().map(|p| p.usb.key.clone()).ok_or_else(|| no_receiver().into()),
        }
    }
}

fn demo_mode() -> &'static str {
    tr("Im Demo-Modus wird nichts an ein Gerät gesendet.", "Demo mode sends nothing to a device.")
}

fn no_receiver() -> &'static str {
    tr("Kein Empfänger angeschlossen.", "No receiver connected.")
}
