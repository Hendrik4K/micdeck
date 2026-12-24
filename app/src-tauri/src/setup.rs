//! First-run setup: what MicDeck still needs to work fully on this computer,
//! and a button for each step. Used by every package (AppImage, RPM, DEB);
//! the RPM already brings the USB rule and the applet, so the card stays
//! empty there.
//!
//! - USB permission: the udev rule that lets the logged-in user read the
//!   receiver's status. Needs root once, asked for through polkit (pkexec).
//! - Default microphone: makes the DJI input Linux's default (wpctl).
//! - Panel icon (Cinnamon only): copies the applet into the user's own
//!   applet folder and adds it to the panel next to the system tray.
//! - Start menu (AppImage only): a menu entry that points at the AppImage.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use micdeck_core::lang::tr;
use serde::Serialize;

const RULE: &str = include_str!("../../../packaging/70-micdeck.rules");
const RULE_NAME: &str = "70-micdeck.rules";
const APPLET_UUID: &str = "micdeck@hendrik4k";
const APPLET_FILES: &[(&str, &[u8])] = &[
    ("applet.js", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/applet.js")),
    ("metadata.json", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/metadata.json")),
    ("icons/micdeck-ok.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-ok.png")),
    ("icons/micdeck-warn.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-warn.png")),
    ("icons/micdeck-error.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-error.png")),
    ("icons/micdeck-pending.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending.png")),
    ("icons/micdeck-off.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-off.png")),
    ("icons/micdeck-muted.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-muted.png")),
    ("icons/micdeck-recording.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-recording.png")),
    ("icons/micdeck-sending.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-sending.png")),
    ("icons/micdeck-sent.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-sent.png")),
    ("icons/micdeck-pending-0.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-0.png")),
    ("icons/micdeck-pending-1.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-1.png")),
    ("icons/micdeck-pending-2.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-2.png")),
    ("icons/micdeck-pending-3.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-3.png")),
    ("icons/micdeck-pending-4.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-4.png")),
    ("icons/micdeck-pending-5.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-5.png")),
    ("icons/micdeck-pending-6.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-6.png")),
    ("icons/micdeck-pending-7.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-7.png")),
    ("icons/micdeck-pending-8.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-8.png")),
    ("icons/micdeck-pending-9.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-9.png")),
    ("icons/micdeck-pending-10.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-10.png")),
    ("icons/micdeck-pending-11.png", include_bytes!("../../../packaging/cinnamon/micdeck@hendrik4k/icons/micdeck-pending-11.png")),
];
const MENU_ICON: &[u8] = include_bytes!("../icons/128x128.png");

/// One setup step that is still open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    UsbRule,
    PanelApplet,
    StartMenu,
}

/// The steps MicDeck can do something about right now. The default
/// microphone is not listed here: the window knows from the snapshot whether
/// the DJI input is the default.
pub fn open_steps() -> Vec<Step> {
    let mut steps = Vec::new();
    if !rule_installed() {
        steps.push(Step::UsbRule);
    }
    if is_cinnamon() && !applet_enabled() {
        steps.push(Step::PanelApplet);
    }
    if appimage().is_some() && !menu_entry_path().is_some_and(|p| p.exists()) {
        steps.push(Step::StartMenu);
    }
    steps
}

pub fn run(step: Step) -> Result<(), String> {
    match step {
        Step::UsbRule => install_rule(),
        Step::PanelApplet => add_applet(),
        Step::StartMenu => add_menu_entry(),
    }
}

/// Makes the DJI input (PipeWire node `id`) the default microphone.
pub fn set_default_input(id: u32) -> Result<(), String> {
    let status = Command::new("wpctl")
        .args(["set-default", &id.to_string()])
        .status()
        .map_err(|e| tr(format!("wpctl lässt sich nicht starten: {e}"), format!("cannot run wpctl: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(tr("Linux hat das Standard-Mikrofon nicht umgestellt.", "Linux did not change the default microphone.").into())
    }
}

/// Makes the PipeWire input `node_name` the desktop's default microphone.
/// pactl comes with nearly every desktop; pw-metadata (PipeWire's own tool)
/// is the fallback.
pub fn set_default_input_by_name(node_name: &str) -> Result<(), String> {
    let quiet = |cmd: &mut Command| cmd.stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if quiet(Command::new("pactl").args(["set-default-source", node_name])) {
        return Ok(());
    }
    let value = serde_json::json!({ "name": node_name }).to_string();
    if quiet(Command::new("pw-metadata").args(["0", "default.configured.audio.source", &value, "Spa:String:JSON"])) {
        return Ok(());
    }
    Err(tr("Linux hat das Standard-Mikrofon nicht umgestellt.", "Linux did not change the default microphone.").into())
}

// ---- USB rule ----

fn rule_installed() -> bool {
    ["/etc/udev/rules.d", "/usr/lib/udev/rules.d", "/lib/udev/rules.d"]
        .iter()
        .any(|dir| Path::new(dir).join(RULE_NAME).exists())
}

/// Writes the rule to /etc/udev/rules.d through polkit and applies it to
/// DJI devices right away. The rule text goes in on stdin, so nothing the
/// user can change in between is copied as root.
fn install_rule() -> Result<(), String> {
    let script = format!(
        "cat > /etc/udev/rules.d/{RULE_NAME} && chmod 644 /etc/udev/rules.d/{RULE_NAME} \
         && udevadm control --reload-rules && udevadm trigger --subsystem-match=usb --attr-match=idVendor=2ca3"
    );
    let mut child = Command::new("pkexec")
        .args(["/bin/sh", "-c", &script])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| tr(format!("pkexec lässt sich nicht starten: {e}"), format!("cannot run pkexec: {e}")))?;
    // Always wait for pkexec, even if it closed its input early.
    let written = child.stdin.take().map(|mut stdin| stdin.write_all(RULE.as_bytes()));
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stderr.trim().is_empty() {
        log::info!("pkexec: {}", stderr.trim());
    }
    match out.status.code() {
        Some(0) if !matches!(written, Some(Err(_))) => Ok(()),
        // 126: the password dialog was closed; 127: not authorized, or no
        // polkit agent runs that could ask.
        Some(127) if stderr.contains("authentication agent") => Err(tr(
            "Kein Passwort-Dialog verfügbar (polkit-Agent fehlt). Die Regel lässt sich per Terminal einrichten, siehe README.",
            "No password dialog available (polkit agent missing). The rule can be installed in a terminal, see the README.",
        )
        .into()),
        Some(126 | 127) => Err(tr("Abgebrochen.", "Cancelled.").into()),
        _ => Err(tr("Die USB-Regel ließ sich nicht einrichten.", "Could not set up the USB rule.").into()),
    }
}

// ---- Cinnamon applet ----

fn is_cinnamon() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_lowercase().contains("cinnamon"))
}

fn applet_installed() -> bool {
    system_applet_dir().exists() || user_applet_dir().is_some_and(|d| d.exists())
}

fn user_applet_dir() -> Option<PathBuf> {
    data_home().map(|d| d.join("cinnamon").join("applets").join(APPLET_UUID))
}

fn data_home() -> Option<PathBuf> {
    match std::env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => Some(dir),
        _ => std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share")),
    }
}

fn enabled_applets() -> Option<Vec<String>> {
    let out = Command::new("gsettings").args(["get", "org.cinnamon", "enabled-applets"]).output().ok()?;
    out.status.success().then(|| parse_list(&String::from_utf8_lossy(&out.stdout)))
}

fn system_applet_dir() -> PathBuf {
    Path::new("/usr/share/cinnamon/applets").join(APPLET_UUID)
}

/// Keeps the user's copy of the applet in step with this MicDeck: rewritten
/// when it differs (MicDeck was updated), removed once a package brings the
/// applet to /usr/share (the old copy would hide the packaged one).
fn refresh_user_applet() {
    let Some(dir) = user_applet_dir().filter(|d| d.exists()) else { return };
    if system_applet_dir().exists() {
        log::info!("removing the old applet copy in {}, the package brings one", dir.display());
        if let Err(e) = fs::remove_dir_all(&dir) {
            log::warn!("cannot remove {}: {e}", dir.display());
        }
        return;
    }
    let stale = APPLET_FILES.iter().any(|(name, bytes)| fs::read(dir.join(name)).ok().as_deref() != Some(*bytes));
    if stale {
        log::info!("updating the applet in {}", dir.display());
        if let Err(e) = write_applet(&dir) {
            log::warn!("cannot update the applet: {e}");
        }
    }
}

fn write_applet(dir: &Path) -> Result<(), String> {
    for (name, bytes) in APPLET_FILES {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&path, bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn applet_enabled() -> bool {
    applet_installed() && enabled_applets().is_some_and(|list| list.iter().any(|e| e.contains(APPLET_UUID)))
}

/// Copies the applet into ~/.local/share/cinnamon/applets (unless the
/// package already put it into /usr/share) and adds it to the panel, next
/// to the system tray.
fn add_applet() -> Result<(), String> {
    if !applet_installed() {
        write_applet(&user_applet_dir().ok_or("no home folder")?)?;
    }
    let list = enabled_applets()
        .ok_or_else(|| tr("Die Panel-Einstellungen lassen sich nicht lesen.", "Cannot read the panel settings."))?;
    if list.iter().any(|e| e.contains(APPLET_UUID)) {
        return Ok(());
    }
    let list = with_applet(list);
    let value = format!("[{}]", list.iter().map(|e| format!("'{e}'")).collect::<Vec<_>>().join(", "));
    let status = Command::new("gsettings")
        .args(["set", "org.cinnamon", "enabled-applets", &value])
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(tr("Das Panel-Symbol ließ sich nicht hinzufügen.", "Could not add the panel icon.").into())
    }
}

/// `list` plus MicDeck, placed where the system tray sits (or at the right
/// end of the first panel), with an instance id nobody uses yet.
fn with_applet(mut list: Vec<String>) -> Vec<String> {
    let id = list.iter().filter_map(|e| e.rsplit(':').next()?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
    let place = list
        .iter()
        .find(|e| e.contains("systray@cinnamon.org"))
        .and_then(|e| {
            let parts: Vec<&str> = e.split(':').collect();
            (parts.len() >= 3).then(|| format!("{}:{}:{}", parts[0], parts[1], parts[2]))
        })
        .unwrap_or_else(|| "panel1:right:0".into());
    list.push(format!("{place}:{APPLET_UUID}:{id}"));
    list
}

/// `['a', 'b']` or `@as []` as gsettings prints a string list.
fn parse_list(text: &str) -> Vec<String> {
    text.split('\'').skip(1).step_by(2).map(str::to_string).collect()
}

// ---- Start menu (AppImage) ----

/// The AppImage file MicDeck runs from. `APPIMAGE` alone isn't proof: a
/// program started from inside another AppImage inherits it, so MicDeck must
/// also run from that AppImage's mount point (`APPDIR`).
fn appimage() -> Option<PathBuf> {
    let image = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_absolute())?;
    let appdir = std::env::var_os("APPDIR").map(PathBuf::from)?;
    let exe = std::env::current_exe().ok()?;
    exe.starts_with(&appdir).then_some(image)
}

fn menu_entry_path() -> Option<PathBuf> {
    data_home().map(|d| d.join("applications").join("micdeck.desktop"))
}

fn add_menu_entry() -> Result<(), String> {
    let image = appimage().ok_or("not an AppImage")?;
    let data = data_home().ok_or("no home folder")?;
    let icon = data.join("icons/hicolor/128x128/apps/micdeck.png");
    fs::create_dir_all(icon.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&icon, MENU_ICON).map_err(|e| e.to_string())?;
    let entry = desktop_entry(&image);
    let path = menu_entry_path().ok_or("no home folder")?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    crate::settings::write_atomic(&path, entry.as_bytes()).map_err(|e| e.to_string())
}

/// The AppImage's own menu entry follows the file when it was renamed or
/// moved; once MicDeck runs from a package, an entry pointing at an AppImage
/// that no longer exists goes away (the package brings its own).
fn refresh_menu_entry() {
    let Some(path) = menu_entry_path() else { return };
    let Ok(current) = fs::read_to_string(&path) else { return };
    // Only an entry whose AppImage is gone is touched: trying another
    // MicDeck once leaves a working entry alone.
    let gone = crate::settings::exec_target(&current)
        .is_some_and(|t| t.to_string_lossy().ends_with(".AppImage") && !t.exists());
    if !gone {
        return;
    }
    match appimage() {
        Some(image) => {
            log::info!("menu entry now starts {}", image.display());
            if let Err(e) = crate::settings::write_atomic(&path, desktop_entry(&image).as_bytes()) {
                log::warn!("cannot update the menu entry: {e}");
            }
        }
        None => {
            log::info!("removing the menu entry of an AppImage that is gone");
            let _ = fs::remove_file(&path);
        }
    }
}

/// Runs at every start of the live app: keeps what setup created earlier
/// pointing at this MicDeck (applet copy, menu entry, autostart).
pub fn refresh() {
    refresh_user_applet();
    refresh_menu_entry();
    if crate::settings::AUTOSTART_AVAILABLE {
        crate::settings::refresh_autostart();
    }
}

fn desktop_entry(image: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=MicDeck\n\
         Comment={}\n\
         Exec={}\n\
         Icon=micdeck\n\
         Terminal=false\n\
         Categories=AudioVideo;Audio;Utility;\n",
        tr("Zeigt, ob dein DJI Mic Mini verbunden ist und Ton ankommt", "Shows whether your DJI Mic Mini is connected and sound comes through"),
        crate::settings::desktop_quote(&image.to_string_lossy()),
    )
}

/// The program autostart and menu entries should start: the AppImage file
/// itself when running from one (its mount point changes every start).
pub fn launcher() -> std::io::Result<PathBuf> {
    match appimage() {
        Some(image) => Ok(image),
        None => std::env::current_exe(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_gsettings_lists() {
        assert_eq!(parse_list("['panel1:right:5:systray@cinnamon.org:4', 'panel1:left:0:menu@cinnamon.org:1']\n").len(), 2);
        assert!(parse_list("@as []\n").is_empty());
    }

    #[test]
    fn applet_goes_next_to_the_tray_with_a_new_id() {
        let list = with_applet(vec![
            "panel1:left:0:menu@cinnamon.org:1".into(),
            "panel1:right:5:systray@cinnamon.org:4".into(),
            "panel2:right:1:clock@cinnamon.org:21".into(),
        ]);
        assert_eq!(list.last().unwrap(), "panel1:right:5:micdeck@hendrik4k:22");
    }

    #[test]
    fn applet_falls_back_to_the_first_panel() {
        let list = with_applet(vec![]);
        assert_eq!(list, vec!["panel1:right:0:micdeck@hendrik4k:1".to_string()]);
    }
}
