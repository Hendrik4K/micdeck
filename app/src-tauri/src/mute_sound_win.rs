//! A short sound when the DJI input gets muted or unmuted: falling for
//! muted, rising for live again. It follows what Windows reports, not the
//! button press, so hearing it means the switch really moved.

use std::sync::Mutex;

/// Made for MicDeck (calculated, no samples), 48 kHz stereo, half a second.
static MUTE: &[u8] = include_bytes!("../sounds/mute.wav");
static UNMUTE: &[u8] = include_bytes!("../sounds/unmute.wav");

/// The input (`node_name`) and its last known mute state.
static LAST: Mutex<Option<(String, bool)>> = Mutex::new(None);

/// Called with every snapshot. Returns the new state if the same input just
/// changed it. The first state after a start or a reconnect is no change.
fn changed(last: &mut Option<(String, bool)>, input: Option<(&str, bool)>) -> Option<bool> {
    let now = input.map(|(name, muted)| (name.to_owned(), muted));
    let flipped = match (&*last, &now) {
        (Some((before, was)), Some((name, muted))) if before == name && was != muted => Some(*muted),
        _ => None,
    };
    *last = now;
    flipped
}

/// `volume` gives the volume in percent, or `None` while the sound is off.
pub fn snapshot(input: Option<(&str, bool)>, volume: impl FnOnce() -> Option<u8>) {
    let flipped = changed(&mut LAST.lock().unwrap_or_else(|p| p.into_inner()), input);
    if let Some(muted) = flipped
        && let Some(volume) = volume()
    {
        play(muted, volume);
    }
}

/// The sound at `volume` percent: 50 is the file as it is, 100 four times
/// that (the files leave room for it), 0 silence. Squared, so that the
/// slider's steps sound even.
fn at_volume(wav: &[u8], volume: u8) -> Vec<u8> {
    let gain = (f32::from(volume.min(100)) / 50.0).powi(2);
    let mut out = wav.to_vec();
    for sample in out[HEADER..].chunks_exact_mut(2) {
        let value = f32::from(i16::from_le_bytes([sample[0], sample[1]])) * gain;
        // `as` stops at the ends of the range.
        sample.copy_from_slice(&(value.round() as i16).to_le_bytes());
    }
    out
}

/// Both files have the plain 44-byte header (checked in the tests).
const HEADER: usize = 44;

/// The sound Windows is reading from while it plays.
static PLAYING: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Plays through the default output and returns at once; a new sound cuts off
/// one that is still playing.
pub fn play(muted: bool, volume: u8) {
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundW(sound: *const u8, module: *mut core::ffi::c_void, flags: u32) -> i32;
    }
    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_MEMORY: u32 = 0x0004;
    // Under "system sounds" in the volume mixer. Programs that turn others
    // down while somebody talks (Kopfhoererpegel, for one) leave those alone,
    // and during a call is exactly when this sound matters.
    const SND_SYSTEM: u32 = 0x0020_0000;
    let mut playing = PLAYING.lock().unwrap_or_else(|p| p.into_inner());
    // SAFETY: a null sound stops the one playing, so Windows no longer reads
    // the buffer that is replaced next.
    unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
    if volume == 0 {
        return;
    }
    *playing = at_volume(if muted { MUTE } else { UNMUTE }, volume);
    let flags = SND_ASYNC | SND_NODEFAULT | SND_MEMORY | SND_SYSTEM;
    // SAFETY: a complete WAV file in a static buffer that is only replaced
    // after the sound was stopped, as SND_MEMORY with SND_ASYNC requires.
    let ok = unsafe { PlaySoundW(playing.as_ptr(), std::ptr::null_mut(), flags) };
    if ok == 0 {
        log::warn!("cannot play the mute sound");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_change_of_the_same_input_sounds() {
        let mut last = None;
        assert_eq!(changed(&mut last, Some(("dji", false))), None, "first state");
        assert_eq!(changed(&mut last, Some(("dji", false))), None, "unchanged");
        assert_eq!(changed(&mut last, Some(("dji", true))), Some(true));
        assert_eq!(changed(&mut last, Some(("dji", true))), None);
        assert_eq!(changed(&mut last, Some(("dji", false))), Some(false));
        assert_eq!(changed(&mut last, Some(("jack", true))), None, "another input");
        assert_eq!(changed(&mut last, None), None, "unplugged");
        assert_eq!(changed(&mut last, Some(("jack", false))), None, "plugged in again");
    }

    #[test]
    fn the_sounds_are_short_wav_files() {
        for sound in [MUTE, UNMUTE] {
            assert_eq!(&sound[..4], b"RIFF");
            assert_eq!(&sound[8..12], b"WAVE");
            let bytes_per_second = u32::from_le_bytes(sound[28..32].try_into().unwrap());
            assert!((sound.len() as u32) < bytes_per_second, "longer than a second");
        }
        assert_ne!(MUTE, UNMUTE);
    }

    fn peak(wav: &[u8]) -> i32 {
        wav[HEADER..].chunks_exact(2).map(|b| i32::from(i16::from_le_bytes([b[0], b[1]])).abs()).max().unwrap()
    }

    /// Audible, so only on request: `cargo test -p micdeck -- --ignored audible`.
    #[test]
    #[ignore = "plays sounds"]
    fn audible() {
        for (muted, volume) in [(true, 50), (false, 50), (true, 100), (true, 0)] {
            play(muted, volume);
            std::thread::sleep(std::time::Duration::from_millis(900));
        }
    }

    #[test]
    fn the_volume_scales_without_clipping() {
        for sound in [MUTE, UNMUTE] {
            assert_eq!(&sound[36..40], b"data", "plain header");
            assert_eq!(at_volume(sound, 50), sound, "50 % is the file itself");
            assert_eq!(peak(&at_volume(sound, 0)), 0);
            assert!(peak(&at_volume(sound, 25)) < peak(sound));
            let loudest = peak(&at_volume(sound, 100));
            assert!((peak(sound) * 4 - loudest).abs() <= 4, "clipped");
            assert!(loudest < i32::from(i16::MAX));
        }
    }
}
