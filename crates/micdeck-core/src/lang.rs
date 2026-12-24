//! The language MicDeck speaks: German or English.
//!
//! One process-wide choice, read wherever user-facing text is built. Text is
//! written in place as a pair, `tr("Bereit", "Ready")`, so both versions stay
//! next to each other. German is the default, which keeps the tests stable;
//! the app sets the user's choice (or the system language) at startup.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lang {
    De,
    En,
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn get() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == 1 { Lang::En } else { Lang::De }
}

pub fn set(lang: Lang) {
    CURRENT.store(if lang == Lang::En { 1 } else { 0 }, Ordering::Relaxed);
}

/// The German or the English version, whichever is active.
pub fn tr<T>(de: T, en: T) -> T {
    match get() {
        Lang::De => de,
        Lang::En => en,
    }
}

/// German if the system speaks German (`LC_ALL`, `LC_MESSAGES`, `LANG`, in
/// that order, like gettext), English otherwise. On Windows, where these are
/// usually unset, the display language decides.
pub fn from_system() -> Lang {
    let env = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|v| !v.is_empty());
    #[cfg(windows)]
    if env.is_none() {
        return if windows_ui_is_german() { Lang::De } else { Lang::En };
    }
    from_locale(env.as_deref())
}

/// The Windows display language is German (any region).
#[cfg(windows)]
fn windows_ui_is_german() -> bool {
    unsafe extern "system" {
        safe fn GetUserDefaultUILanguage() -> u16;
    }
    const LANG_GERMAN: u16 = 0x07;
    GetUserDefaultUILanguage() & 0x3ff == LANG_GERMAN
}

fn from_locale(value: Option<&str>) -> Lang {
    match value {
        Some(v) if v.starts_with("de") => Lang::De,
        _ => Lang::En,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_locales_pick_german() {
        assert_eq!(from_locale(Some("de_DE.UTF-8")), Lang::De);
        assert_eq!(from_locale(Some("de_AT")), Lang::De);
        assert_eq!(from_locale(Some("en_US.UTF-8")), Lang::En);
        assert_eq!(from_locale(Some("C.UTF-8")), Lang::En);
        assert_eq!(from_locale(None), Lang::En);
    }
}
