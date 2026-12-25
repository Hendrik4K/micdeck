//! MicDeck's own settings (`~/.config/micdeck/settings.json`) and its
//! autostart entry (`~/.config/autostart/micdeck.desktop`). Both live in the
//! user's config folder; nothing else on the system is touched, and the
//! autostart entry only exists while the user has switched it on. On Windows
//! it is a value in the registry (`autostart_win.rs`).

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use micdeck_core::lang::{self, Lang};
use serde::{Deserialize, Serialize};

/// Kopfhörerpegel turns programs down itself, so MicDeck doesn't.
pub static DUCK_YIELDS: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Taking transmitter 1 out of its charging case starts dictation in the
    /// Claude app; putting it back stops it and sends the message. Off unless
    /// the user switches it on.
    pub dock_dictation: bool,
    /// Mute the DJI input while transmitter 1 sits in its charging case,
    /// unmute when it is taken out. Off unless the user switches it on.
    pub dock_mute: bool,
    /// Windows: a short press of the transmitter's side button mutes and
    /// unmutes. On until the user switches it off.
    pub side_button_mute: bool,
    /// Windows: a short sound when the DJI input gets muted or unmuted. On
    /// until the user switches it off.
    pub mute_sound: bool,
    /// How loud that sound is, in percent.
    #[serde(deserialize_with = "lenient_percent")]
    pub mute_sound_volume: u8,
    /// Windows: turn other programs down while somebody speaks in a call or
    /// voice app. Off unless the user switches it on.
    pub duck_others: bool,
    /// How far down, in percent of what `audio_win::ducker` can do.
    #[serde(deserialize_with = "lenient_duck_amount")]
    pub duck_amount: u8,
    /// The jack input (`node.name`) last picked with a click on „Klinke“.
    pub jack_input: Option<String>,
    /// The language picked with the flags; `None` follows the system.
    /// A value this version doesn't know (from a newer one) counts as `None`
    /// instead of throwing the whole file away.
    #[serde(deserialize_with = "lenient_language")]
    pub language: Option<Lang>,
}

/// The mute sound as it was picked, with room to go louder.
pub const MUTE_SOUND_VOLUME: u8 = 50;
/// 24 dB: clearly in the background, but still there.
pub const DUCK_AMOUNT: u8 = 60;

impl Default for Settings {
    fn default() -> Self {
        Self {
            dock_dictation: false,
            dock_mute: false,
            side_button_mute: true,
            mute_sound: true,
            mute_sound_volume: MUTE_SOUND_VOLUME,
            duck_others: false,
            duck_amount: DUCK_AMOUNT,
            jack_input: None,
            language: None,
        }
    }
}

fn lenient_language<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Lang>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(value).ok())
}

/// Anything but a number from 0 to 100 counts as the default.
fn lenient_percent<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    percent_or(d, MUTE_SOUND_VOLUME)
}

fn lenient_duck_amount<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    percent_or(d, DUCK_AMOUNT)
}

fn percent_or<'de, D: serde::Deserializer<'de>>(d: D, default: u8) -> Result<u8, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(value.as_u64().filter(|v| *v <= 100).map_or(default, |v| v as u8))
}

/// One of MicDeck's own settings, as the window and the panel menu name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppSetting {
    DockDictation,
    DockMute,
    SideButtonMute,
    MuteSound,
    DuckOthers,
    Autostart,
}

/// MicDeck's own settings as the window shows them.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsView {
    pub dock_dictation: bool,
    pub dock_mute: bool,
    pub side_button_mute: bool,
    pub mute_sound: bool,
    pub mute_sound_volume: u8,
    pub duck_others: bool,
    pub duck_amount: u8,
    /// Kopfhörerpegel is running and does it instead.
    pub duck_yields: bool,
    pub autostart: bool,
    pub autostart_available: bool,
    pub language: Lang,
}

impl Settings {
    pub fn view(&self) -> AppSettingsView {
        AppSettingsView {
            dock_dictation: self.dock_dictation,
            dock_mute: self.dock_mute,
            side_button_mute: self.side_button_mute,
            mute_sound: self.mute_sound,
            mute_sound_volume: self.mute_sound_volume,
            duck_others: self.duck_others,
            duck_amount: self.duck_amount,
            duck_yields: DUCK_YIELDS.load(Ordering::SeqCst),
            autostart: autostart_enabled(),
            autostart_available: AUTOSTART_AVAILABLE,
            language: self.effective_language(),
        }
    }

    /// How far to turn others down right now, 0 = not at all.
    #[cfg(windows)]
    pub fn duck_percent(&self) -> u8 {
        if self.duck_others { self.duck_amount } else { 0 }
    }

    /// The language MicDeck speaks: the user's pick, else the system's.
    pub fn effective_language(&self) -> Lang {
        self.language.unwrap_or_else(lang::from_system)
    }

    /// Sets `setting` (not autostart, which is a file of its own).
    pub fn set(&mut self, setting: AppSetting, on: bool) {
        match setting {
            AppSetting::DockDictation => self.dock_dictation = on,
            AppSetting::DockMute => self.dock_mute = on,
            AppSetting::SideButtonMute => self.side_button_mute = on,
            AppSetting::MuteSound => self.mute_sound = on,
            AppSetting::DuckOthers => self.duck_others = on,
            AppSetting::Autostart => {}
        }
    }
}

/// `%APPDATA%` (Roaming) on Windows.
#[cfg(windows)]
pub(crate) fn config_home() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from).filter(|p| p.is_absolute())
}

#[cfg(not(windows))]
pub(crate) fn config_home() -> Option<PathBuf> {
    match std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => Some(dir),
        _ => std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")),
    }
}

/// Volumes to give back after a crash (see `audio_win::ducker`).
#[cfg(windows)]
pub fn duck_file() -> Option<PathBuf> {
    config_home().map(|c| c.join("micdeck").join("ducked.txt"))
}

fn settings_path() -> Option<PathBuf> {
    config_home().map(|c| c.join("micdeck").join("settings.json"))
}

#[cfg(not(windows))]
fn autostart_path() -> Option<PathBuf> {
    config_home().map(|c| c.join("autostart").join("micdeck.desktop"))
}

pub fn load() -> Settings {
    let Some(path) = settings_path() else { return Settings::default() };
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            log::warn!("ignoring unreadable {}: {e}", path.display());
            Settings::default()
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::default(),
        Err(e) => {
            log::warn!("cannot read {}: {e}", path.display());
            Settings::default()
        }
    }
}

pub fn save(settings: &Settings) -> io::Result<()> {
    let path = settings_path().ok_or_else(|| io::Error::other("no config folder"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    write_atomic(&path, serde_json::to_string_pretty(settings).map_err(io::Error::other)?.as_bytes())
}

/// Writes `path` through a temporary file, so a crash never leaves half a
/// file behind.
pub(crate) fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}

/// Autostart only makes sense for an installed build: a development build
/// loads its interface from the dev server, which isn't running at login.
/// (`tauri build` enables `tauri/custom-protocol`, not this crate's feature
/// of that name, so ask Tauri.)
pub const AUTOSTART_AVAILABLE: bool = !tauri::is_dev();

#[cfg(windows)]
pub use crate::autostart_win::{enabled as autostart_enabled, set as set_autostart};

#[cfg(not(windows))]
pub fn autostart_enabled() -> bool {
    autostart_path().is_some_and(|p| p.exists())
}

/// Quote a path for the `Exec` key of a desktop entry.
// Used on Linux only.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn desktop_quote(path: &str) -> String {
    let mut out = String::from("\"");
    for c in path.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    // The whole value is unescaped once more for `\\` when read, and `%`
    // starts a field code (`%f`, `%u`) unless doubled.
    out.replace('\\', "\\\\").replace('%', "%%")
}

#[cfg(not(windows))]
pub fn set_autostart(on: bool) -> io::Result<()> {
    let path = autostart_path().ok_or_else(|| io::Error::other("no config folder"))?;
    if !on {
        return match fs::remove_file(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
    }
    let entry = autostart_entry()?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    write_atomic(&path, entry.as_bytes())
}

/// Points an existing autostart entry at the program running now, but only
/// if the program it names is gone (AppImage renamed or deleted, MicDeck
/// moved to a package). Trying another MicDeck once must not take over a
/// working autostart.
#[cfg(not(windows))]
pub fn refresh_autostart() {
    let Some(path) = autostart_path() else { return };
    let Ok(current) = fs::read_to_string(&path) else { return };
    let Ok(entry) = autostart_entry() else { return };
    if exec_line(&current) != exec_line(&entry) && !exec_target(&current).is_some_and(|t| t.exists()) {
        log::info!("autostart now starts {}", exec_line(&entry).unwrap_or_default());
        if let Err(e) = write_atomic(&path, entry.as_bytes()) {
            log::warn!("cannot update autostart: {e}");
        }
    }
}

/// The `Exec=` line of a desktop entry.
// Called from the Linux setup only.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn exec_line(entry: &str) -> Option<&str> {
    entry.lines().find(|l| l.starts_with("Exec="))
}

/// The program a desktop entry written by `desktop_quote` starts. Undoes the
/// quoting well enough for a plain path.
// Called from the Linux setup only.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn exec_target(entry: &str) -> Option<std::path::PathBuf> {
    let quoted = exec_line(entry)?.strip_prefix("Exec=\"")?;
    let path = quoted.split('"').next()?.replace('\\', "").replace("%%", "%");
    Some(path.into())
}

#[cfg(not(windows))]
fn autostart_entry() -> io::Result<String> {
    // The AppImage file itself, not its temporary mount point.
    let exe = crate::setup::launcher()?;
    let comment = lang::tr(
        "Zeigt, ob das DJI Mic Mini verbunden ist und Ton liefert",
        "Shows whether the DJI Mic Mini is connected and delivering sound",
    );
    let entry = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=MicDeck\n\
         Comment={comment}\n\
         Exec={} --hidden\n\
         Icon=micdeck\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n",
        desktop_quote(&exe.to_string_lossy()),
    );
    Ok(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_paths_with_spaces_and_specials_are_quoted() {
        assert_eq!(desktop_quote("/usr/bin/micdeck"), "\"/usr/bin/micdeck\"");
        assert_eq!(desktop_quote("/opt/My Apps/micdeck"), "\"/opt/My Apps/micdeck\"");
        // `$` gets a backslash, which itself is doubled for the file format.
        assert_eq!(desktop_quote("/a$b"), "\"/a\\\\$b\"");
        assert_eq!(desktop_quote("/apps/100%/micdeck"), "\"/apps/100%%/micdeck\"");
    }

    #[test]
    fn exec_target_reads_back_a_quoted_path() {
        let entry = format!("[Desktop Entry]\nExec={} --hidden\n", desktop_quote("/home/a b/100%/Mic$Deck.AppImage"));
        assert_eq!(exec_target(&entry), Some("/home/a b/100%/Mic$Deck.AppImage".into()));
        assert_eq!(exec_target("Exec=micdeck\n"), None);
    }

    #[test]
    fn an_unknown_language_keeps_the_other_settings() {
        let s: Settings = serde_json::from_str(r#"{"dockMute":true,"language":"fr"}"#).unwrap();
        assert!(s.dock_mute);
        assert_eq!(s.language, None);
        let s: Settings = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
        assert_eq!(s.language, Some(Lang::En));
    }

    #[test]
    fn unknown_or_missing_fields_fall_back_to_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(!s.dock_mute);
        // Files from before 0.1.49 don't know the side button: on.
        assert!(s.side_button_mute);
        let s: Settings = serde_json::from_str(r#"{"sideButtonMute":false}"#).unwrap();
        assert!(!s.side_button_mute);
        // Files from before 0.1.54 don't know the mute sound: on.
        assert!(s.mute_sound);
        let s: Settings = serde_json::from_str(r#"{"muteSound":false}"#).unwrap();
        assert!(!s.mute_sound);
        assert_eq!(s.mute_sound_volume, MUTE_SOUND_VOLUME);
        for (written, read) in [("0", 0), ("100", 100), ("101", 50), ("-3", 50), ("\"x\"", 50)] {
            let s: Settings = serde_json::from_str(&format!(r#"{{"muteSoundVolume":{written},"dockMute":true}}"#)).unwrap();
            assert_eq!(s.mute_sound_volume, read);
            assert!(s.dock_mute);
        }
        // Files from before 0.1.58 don't turn others down: off.
        assert!(!s.duck_others);
        assert_eq!(s.duck_amount, DUCK_AMOUNT);
        let s: Settings = serde_json::from_str(r#"{"duckOthers":true,"duckAmount":25}"#).unwrap();
        assert_eq!((s.duck_others, s.duck_amount), (true, 25));
        let s: Settings = serde_json::from_str(r#"{"duckAmount":101,"dockMute":true}"#).unwrap();
        assert_eq!((s.dock_mute, s.duck_amount), (true, DUCK_AMOUNT));
        // "notifications" is from older versions and is ignored now.
        let s: Settings = serde_json::from_str(r#"{"notifications":true,"dockMute":true,"future":1}"#).unwrap();
        assert!(s.dock_mute);
    }
}
