//! Jack detection of analog inputs: is a plug in the socket? The sound card
//! reports it as read-only ALSA controls such as `Mic - Input Jack`; PipeWire
//! does not pass it on for every input (not at all for inputs set up by
//! hand), so MicDeck reads the controls itself with `amixer`.
//!
//! Used for the jack mode: a DJI receiver connected by its 3.5 mm output
//! instead of USB-C delivers sound, but no data.

use std::collections::HashMap;
use std::io::{ErrorKind, Read};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Plugged state of every jack control of one card: control name → plugged.
pub type CardJacks = HashMap<String, bool>;

/// `amixer` is killed if it takes longer than this.
const READ_TIMEOUT: Duration = Duration::from_secs(2);

/// Set once `amixer` turned out to be missing; then it is not tried again.
static AMIXER_MISSING: AtomicBool = AtomicBool::new(false);

pub fn amixer_missing() -> bool {
    AMIXER_MISSING.load(Ordering::Relaxed)
}

/// What the PipeWire thread should do about jack detection now.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Not needed (no analog input, or a DJI input on USB): drop old values.
    Clear,
    /// Start a read.
    Read,
    /// Keep the current values.
    Wait,
}

/// Decide about the next read. `changed`: the analog cards or the DJI
/// presence differ from the last decision; `since`: time since the last read.
pub fn next_action(no_cards: bool, dji_present: bool, changed: bool, since: Option<Duration>, interval: Duration) -> Action {
    if no_cards || dji_present {
        Action::Clear
    } else if changed || since.is_none_or(|s| s >= interval) {
        Action::Read
    } else {
        Action::Wait
    }
}

/// Read `cards` on a helper thread; the result arrives on the receiver.
/// Cards that could not be read are left out.
pub fn read_in_background(cards: Vec<String>) -> mpsc::Receiver<HashMap<String, CardJacks>> {
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new().name("micdeck-jacks".into()).spawn(move || {
        let mut fresh = HashMap::new();
        for card in cards {
            match read_card(&card) {
                Ok(jacks) => {
                    fresh.insert(card, jacks);
                }
                Err(ReadError::Missing) => {
                    if !AMIXER_MISSING.swap(true, Ordering::Relaxed) {
                        log::warn!("amixer not found; jack detection of analog inputs is off");
                    }
                    break;
                }
                Err(ReadError::Failed(why)) => log::debug!("jack detection of card {card} failed: {why}"),
            }
        }
        let _ = tx.send(fresh);
    });
    if let Err(e) = spawned {
        log::debug!("jack detection thread not started: {e}");
    }
    rx
}

enum ReadError {
    Missing,
    Failed(String),
}

/// Reads the jack controls of `card` (number or ALSA id like `Audio`).
/// Blocks for at most about `READ_TIMEOUT`.
fn read_card(card: &str) -> Result<CardJacks, ReadError> {
    let mut child = Command::new("amixer")
        .args(["-c", card, "contents"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| if e.kind() == ErrorKind::NotFound { ReadError::Missing } else { ReadError::Failed(e.to_string()) })?;
    // Drain stdout on its own thread, so a full pipe cannot stall amixer.
    let mut stdout = child.stdout.take().ok_or_else(|| ReadError::Failed("no stdout".into()))?;
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = stdout.read_to_end(&mut text);
        text
    });
    let deadline = Instant::now() + READ_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(ReadError::Failed("timed out".into()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(ReadError::Failed(e.to_string()));
            }
        }
    };
    let text = reader.join().unwrap_or_default();
    let status = status?;
    if !status.success() {
        return Err(ReadError::Failed(status.to_string()));
    }
    Ok(parse_contents(&String::from_utf8_lossy(&text)))
}

/// Parses `amixer contents` output into jack name → plugged.
pub fn parse_contents(text: &str) -> CardJacks {
    let mut jacks = CardJacks::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("numid=") {
            current = rest
                .split("name='")
                .nth(1)
                .and_then(|n| n.split('\'').next())
                .filter(|n| n.ends_with(" Jack"))
                .map(str::to_string);
        } else if let (Some(name), Some(value)) = (&current, line.strip_prefix(": values=")) {
            jacks.insert(name.clone(), value.trim() == "on");
            current = None;
        }
    }
    jacks
}

/// The card an input belongs to, as `amixer -c` takes it.
pub fn card_of(alsa_card: Option<u32>, alsa_path: Option<&str>) -> Option<String> {
    if let Some(card) = alsa_card {
        return Some(card.to_string());
    }
    // "hw:Audio,0" → "Audio"
    let rest = alsa_path?.strip_prefix("hw:")?;
    Some(rest.split(',').next()?.to_string()).filter(|c| !c.is_empty())
}

/// The jack control that belongs to the input `node_name`, if it is an
/// analog socket MicDeck knows how to read.
pub fn control_for(node_name: &str) -> Option<&'static str> {
    let name = node_name.to_ascii_lowercase();
    if !name.starts_with("alsa_input.") {
        return None;
    }
    // „Analog In - Input Jack“ is left out on purpose: on an MSI board (0db0:422d)
    // it reports "on" with nothing plugged in (checked on real hardware).
    if name.contains("__line__") || name.ends_with("line") {
        Some("Line - Input Jack")
    } else if name.contains("__mic__") || name.ends_with("mic") {
        Some("Mic - Input Jack")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "numid=8,iface=CARD,name='Analog In - Input Jack'
  ; type=BOOLEAN,access=r-------,values=1
  : values=on
numid=13,iface=MIXER,name='Line Capture Switch'
  ; type=BOOLEAN,access=rw------,values=1
  : values=off
numid=12,iface=CARD,name='Line - Input Jack'
  ; type=BOOLEAN,access=r-------,values=1
  : values=off
";

    #[test]
    fn reads_jack_controls_only() {
        let jacks = parse_contents(SAMPLE);
        assert_eq!(jacks.get("Analog In - Input Jack"), Some(&true));
        assert_eq!(jacks.get("Line - Input Jack"), Some(&false));
        assert!(!jacks.contains_key("Line Capture Switch"));
    }

    #[test]
    fn finds_card_and_control() {
        assert_eq!(card_of(Some(4), Some("hw:Audio,1")).as_deref(), Some("4"));
        assert_eq!(card_of(None, Some("hw:Audio,0")).as_deref(), Some("Audio"));
        assert_eq!(control_for("alsa_input.usb-Generic_USB_Audio-00.HiFi__Mic__source"), Some("Mic - Input Jack"));
        assert_eq!(control_for("alsa_input.usb-Generic_USB_Audio-00.HiFi__Line__source"), Some("Line - Input Jack"));
        assert_eq!(control_for("alsa_input.usb-DJI_Wireless_Mic_Rx"), None);
    }

    #[test]
    fn reads_only_when_needed() {
        let every = Duration::from_secs(10);
        let s = |secs| Some(Duration::from_secs(secs));
        // Not needed at all.
        assert_eq!(next_action(true, false, true, None, every), Action::Clear);
        assert_eq!(next_action(false, true, true, None, every), Action::Clear);
        // First read, a change, and the interval.
        assert_eq!(next_action(false, false, false, None, every), Action::Read);
        assert_eq!(next_action(false, false, true, s(1), every), Action::Read);
        assert_eq!(next_action(false, false, false, s(10), every), Action::Read);
        assert_eq!(next_action(false, false, false, s(3), every), Action::Wait);
    }
}
