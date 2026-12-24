//! Windows has no Cinnamon panel applet: the same surface as `panel_bus.rs`,
//! doing nothing, so the shared code in `main.rs` needs no `cfg` of its own.

use tauri::AppHandle;

/// What the applet would show (kept so `main.rs` builds the same way).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelState {
    pub level: String,
    pub title: String,
    pub detail: String,
    pub muted: Option<bool>,
    pub receiver: bool,
    pub receiver_off: bool,
    pub restarting: bool,
    pub capturing: bool,
    pub input: Option<String>,
    pub input_name: Option<String>,
    pub inputs: Vec<PanelInput>,
    pub battery: Option<PanelBattery>,
    pub dictation: String,
    pub dock_dictation: bool,
    pub dock_mute: bool,
    pub autostart: bool,
    pub simulated: bool,
    pub lang: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelInput {
    pub name: String,
    pub label: String,
    pub dji: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelBattery {
    pub bars: u8,
    pub charging: bool,
    pub low: bool,
}

pub fn applet_present() -> bool {
    false
}

pub fn start(_app: AppHandle, _on_applet: impl Fn(bool) + Send + 'static) {}

pub fn update(change: impl FnOnce(&mut PanelState)) {
    change(&mut PanelState::default());
}

pub fn level(_peak_dbfs: f32) {}
