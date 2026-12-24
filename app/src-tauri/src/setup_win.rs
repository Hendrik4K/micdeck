//! First-run setup on Windows. The installer already adds the Start menu
//! entry and desktop icon, and Windows needs no USB rule or panel applet.
//! What remains is the default microphone, which goes through Core Audio
//! (see `audio_win::set_default_input`), and the driver for the receiver's
//! control interface (see `usb_link::winusb`). The window offers that one by
//! itself while the receiver reports "no driver", so it is not listed here.

use std::path::PathBuf;

use micdeck_core::lang::tr;
use serde::Serialize;
use usb_link::winusb::{self, Action};

/// Same steps as on Linux, so the window's types stay the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    UsbRule,
    PanelApplet,
    StartMenu,
    /// Bind Windows' WinUSB driver to the control interface.
    ControlDriver,
}

pub fn open_steps() -> Vec<Step> {
    Vec::new()
}

pub fn run(step: Step) -> Result<(), String> {
    match step {
        Step::ControlDriver => match Action::Install.run_elevated() {
            Ok(false) => Ok(()),
            Ok(true) => Err(tr("Fertig. Windows muss dafür noch neu starten.", "Done. Windows still has to restart for it.").into()),
            Err(e) => Err(driver_error(&e)),
        },
        _ => Err(tr("Unter Windows nicht nötig.", "Not needed on Windows.").into()),
    }
}

fn driver_error(e: &winusb::Error) -> String {
    use winusb::Error;
    log::warn!("control driver: {e:?}");
    match e {
        Error::NotFound => tr("Kein Empfänger angeschlossen.", "No receiver connected.").into(),
        Error::Ambiguous => tr("Bitte nur einen Empfänger anschließen.", "Please connect only one receiver.").into(),
        Error::ForeignDriver(_) => tr(
            "Die Steuerung hat schon einen anderen Treiber. MicDeck ändert ihn nicht.",
            "The control interface already has another driver. MicDeck leaves it alone.",
        )
        .into(),
        Error::NoInboxDriver => tr("Windows bringt den Treiber hier nicht mit.", "This Windows doesn't include the driver.").into(),
        Error::NotBound => tr("Windows hat den Treiber nicht übernommen.", "Windows did not take the driver.").into(),
        Error::OthersChanged => tr(
            "Der Ton war danach nicht wie vorher. MicDeck hat die Änderung zurückgenommen.",
            "Sound was not as before afterwards. MicDeck has taken the change back.",
        )
        .into(),
        Error::NotUndone => tr(
            "Das hat nicht geklappt und ließ sich nicht ganz zurücknehmen. Bitte den Empfänger neu einstecken.",
            "That didn't work and could not be fully taken back. Please replug the receiver.",
        )
        .into(),
        Error::Windows(winusb::CANCELLED) => tr("Abgebrochen.", "Cancelled.").into(),
        Error::Windows(code) => tr(format!("Windows meldet Fehler {code:#x}."), format!("Windows reports error {code:#x}.")),
    }
}

/// Makes the capture endpoint `endpoint_id` Windows' default microphone
/// (for every role: console, multimedia, communications).
pub fn set_default_input_by_name(endpoint_id: &str) -> Result<(), String> {
    audio_win::set_default_input(endpoint_id)
}

pub fn refresh() {}

pub fn launcher() -> std::io::Result<PathBuf> {
    std::env::current_exe()
}
