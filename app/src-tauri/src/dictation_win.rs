//! Charging-case dictation on Windows: not available. It needs the
//! receiver's status (transmitter in its case), which Windows does not
//! deliver without a WinUSB driver, and MicDeck does not inject keystrokes
//! into other programs there.

#[derive(Debug, Clone, Copy)]
pub enum Action {
    Start,
    StopAndSend,
}

pub fn run(_action: Action) -> Result<(), String> {
    Err("Unter Windows nicht verfügbar.".into())
}
