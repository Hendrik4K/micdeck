//! Takes back the "volume up" Windows makes of a press on the transmitter's
//! side button (see `usb_link::side_button`).
//!
//! Windows raises the default output by one step and lifts its mute, a moment
//! before or after MicDeck hears of the press. This watches the output's
//! volume (Windows calls back on changes, no polling) and undoes exactly the
//! one step that belongs to a press. Any other change, from the keyboard or
//! a slider, stays as the user made it, also in the same moment.

use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use windows::core::{implement, Result as WinResult, GUID, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl};
use windows::Win32::Media::Audio::{
    eConsole, eRender, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator,
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

/// Marks our own changes, so they are not mistaken for a key press.
const OWN_CHANGE: GUID = GUID::from_u128(0x6d1c0f5e_2b61_4d0e_9b57_3a8f0c4e7d21);
/// Windows moves 0.02 per key press; anything larger is a slider.
const LARGEST_STEP: f32 = 0.035;
/// A step and its press reach us within this time of each other.
const TOGETHER: Duration = Duration::from_millis(400);

/// What has to be undone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Undo {
    lower_by: f32,
    mute: bool,
}

/// Something Windows did that a press can explain.
struct Step {
    at: Instant,
    rise: f32,
    unmuted: bool,
}

/// A press can explain one step up and one lifted mute.
struct Press {
    at: Instant,
    rise: bool,
    unmuted: bool,
}

/// Pairs presses with volume steps, in whichever order they arrive.
struct Pairing {
    volume: f32,
    muted: bool,
    steps: Vec<Step>,
    presses: Vec<Press>,
}

impl Pairing {
    fn new(volume: f32, muted: bool) -> Self {
        Self { volume, muted, steps: Vec::new(), presses: Vec::new() }
    }

    fn forget_old(&mut self, now: Instant) {
        self.steps.retain(|s| now.saturating_duration_since(s.at) <= TOGETHER);
        self.presses.retain(|p| now.saturating_duration_since(p.at) <= TOGETHER);
    }

    fn pair(&mut self) -> Option<Undo> {
        let mut undo = Undo::default();
        for press in &mut self.presses {
            for step in &mut self.steps {
                if step.rise > 0.0 && !press.rise {
                    press.rise = true;
                    undo.lower_by += std::mem::take(&mut step.rise);
                }
                if step.unmuted && !press.unmuted {
                    press.unmuted = true;
                    step.unmuted = false;
                    undo.mute = true;
                }
            }
        }
        self.steps.retain(|s| s.rise > 0.0 || s.unmuted);
        (undo != Undo::default()).then_some(undo)
    }

    fn press(&mut self, at: Instant) -> Option<Undo> {
        self.forget_old(at);
        self.presses.push(Press { at, rise: false, unmuted: false });
        self.pair()
    }

    /// The key of the latest press never reached Windows: nothing to undo.
    fn swallowed(&mut self) {
        self.presses.pop();
    }

    fn changed(&mut self, at: Instant, volume: f32, muted: bool, own: bool) -> Option<Undo> {
        self.forget_old(at);
        let rise = volume - self.volume;
        let unmuted = self.muted && !muted;
        (self.volume, self.muted) = (volume, muted);
        if own {
            return None;
        }
        let rise = if rise > 0.0005 && rise <= LARGEST_STEP { rise } else { 0.0 };
        if rise > 0.0 || unmuted {
            self.steps.push(Step { at, rise, unmuted });
        }
        self.pair()
    }
}

enum Msg {
    Press(Instant),
    Swallowed,
    Volume { at: Instant, volume: f32, muted: bool, own: bool },
    OutputChanged,
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeEvents(Sender<Msg>);

impl IAudioEndpointVolumeCallback_Impl for VolumeEvents_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> WinResult<()> {
        // SAFETY: Windows passes a valid pointer for the time of the call.
        if let Some(d) = unsafe { data.as_ref() } {
            let _ = self.0.send(Msg::Volume {
                at: Instant::now(),
                volume: d.fMasterVolume,
                muted: d.bMuted.as_bool(),
                own: d.guidEventContext == OWN_CHANGE,
            });
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct OutputEvents(Sender<Msg>);

impl IMMNotificationClient_Impl for OutputEvents_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> WinResult<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> WinResult<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> WinResult<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> WinResult<()> {
        if flow == eRender && role == eConsole {
            let _ = self.0.send(Msg::OutputChanged);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> WinResult<()> {
        Ok(())
    }
}

/// The default output while it is being watched.
struct Output {
    volume: IAudioEndpointVolume,
    events: IAudioEndpointVolumeCallback,
    pairing: Pairing,
}

impl Output {
    fn open(enumerator: &IMMDeviceEnumerator, tx: &Sender<Msg>) -> WinResult<Self> {
        // SAFETY: plain COM calls on live objects.
        unsafe {
            let volume: IAudioEndpointVolume = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let events: IAudioEndpointVolumeCallback = VolumeEvents(tx.clone()).into();
            volume.RegisterControlChangeNotify(&events)?;
            let pairing = Pairing::new(volume.GetMasterVolumeLevelScalar()?, volume.GetMute()?.as_bool());
            Ok(Self { volume, events, pairing })
        }
    }

    fn undo(&self, undo: Undo) {
        // SAFETY: plain COM calls; the context GUID outlives them.
        let result = unsafe {
            (|| -> WinResult<()> {
                if undo.lower_by > 0.0 {
                    // From what it is now, so a change in between stays.
                    let now = self.volume.GetMasterVolumeLevelScalar()?;
                    self.volume.SetMasterVolumeLevelScalar((now - undo.lower_by).clamp(0.0, 1.0), &OWN_CHANGE)?;
                }
                if undo.mute {
                    self.volume.SetMute(true, &OWN_CHANGE)?;
                }
                Ok(())
            })()
        };
        match result {
            Ok(()) => log::debug!("side button: took back {undo:?}"),
            Err(e) => log::warn!("side button: cannot take the volume step back: {e}"),
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // SAFETY: registered in `open`, taken off once.
        let _ = unsafe { self.volume.UnregisterControlChangeNotify(&self.events) };
    }
}

/// Tells the watcher about presses of the side button.
#[derive(Clone)]
pub struct VolumeGuard(Sender<Msg>);

impl VolumeGuard {
    /// The button was pressed: the volume step that comes with it is undone.
    pub fn pressed(&self, at: Instant) {
        let _ = self.0.send(Msg::Press(at));
    }

    /// The key of the press just announced was kept from Windows.
    pub(crate) fn swallowed(&self) {
        let _ = self.0.send(Msg::Swallowed);
    }
}

/// Starts watching the default output. Sleeps until something changes.
pub fn spawn() -> VolumeGuard {
    let (tx, rx) = mpsc::channel();
    let guard = VolumeGuard(tx.clone());
    let run = move || {
        if let Err(e) = crate::wasapi::init_thread() {
            log::warn!("volume guard: {e}");
            return;
        }
        // SAFETY: COM is set up on this thread; the client is kept alive
        // (and registered) as long as the thread runs, which is for good.
        let enumerator: IMMDeviceEnumerator = match unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } {
            Ok(e) => e,
            Err(e) => return log::warn!("volume guard: {e}"),
        };
        let client: IMMNotificationClient = OutputEvents(tx.clone()).into();
        if let Err(e) = unsafe { enumerator.RegisterEndpointNotificationCallback(&client) } {
            log::warn!("volume guard: changes of the output go unnoticed: {e}");
        }
        let open = || Output::open(&enumerator, &tx).map_err(|e| log::info!("volume guard: no output: {e}")).ok();
        let mut output = open();
        for msg in &rx {
            let undo = match (msg, &mut output) {
                (Msg::OutputChanged, _) => {
                    drop(output.take());
                    output = open();
                    None
                }
                (Msg::Press(at), Some(o)) => o.pairing.press(at),
                (Msg::Swallowed, Some(o)) => {
                    o.pairing.swallowed();
                    None
                }
                (Msg::Volume { at, volume, muted, own }, Some(o)) => o.pairing.changed(at, volume, muted, own),
                (_, None) => None,
            };
            if let (Some(undo), Some(o)) = (undo, &output) {
                o.undo(undo);
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("volume-guard".into()).spawn(run) {
        log::warn!("volume guard not available: {e}");
    }
    guard
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    fn lowers(undo: Option<Undo>, by: f32) -> bool {
        undo.is_some_and(|u| (u.lower_by - by).abs() < 0.001)
    }

    #[test]
    fn takes_the_step_back_in_either_order() {
        let t = Instant::now();
        let mut p = Pairing::new(0.40, false);
        assert_eq!(p.press(t), None);
        assert!(lowers(p.changed(t + ms(30), 0.42, false, false), 0.02));
        let mut p = Pairing::new(0.40, false);
        assert_eq!(p.changed(t, 0.42, false, false), None);
        assert!(lowers(p.press(t + ms(30)), 0.02));
    }

    #[test]
    fn the_users_own_changes_stay() {
        let t = Instant::now();
        let mut p = Pairing::new(0.40, false);
        // Volume key without a press, long before one, and lower.
        assert_eq!(p.changed(t, 0.42, false, false), None);
        assert_eq!(p.press(t + ms(900)), None);
        assert_eq!(p.changed(t + ms(920), 0.38, false, false), None);
        // A slider jump is not a key press.
        assert_eq!(p.changed(t + ms(940), 0.70, false, false), None);
        // The step that does belong to the press is still found.
        assert!(lowers(p.changed(t + ms(960), 0.72, false, false), 0.02));
        // A key press right after it stays.
        assert_eq!(p.changed(t + ms(980), 0.74, false, false), None);
    }

    #[test]
    fn two_presses_take_back_two_steps() {
        let t = Instant::now();
        let mut p = Pairing::new(0.40, false);
        p.press(t);
        p.press(t + ms(150));
        assert!(lowers(p.changed(t + ms(160), 0.42, false, false), 0.02));
        assert_eq!(p.changed(t + ms(165), 0.40, false, true), None);
        assert!(lowers(p.changed(t + ms(170), 0.42, false, false), 0.02));
    }

    #[test]
    fn a_swallowed_key_leaves_nothing_to_undo() {
        let t = Instant::now();
        let mut p = Pairing::new(0.40, false);
        p.press(t);
        p.swallowed();
        // The user's own volume key right after the press stays.
        assert_eq!(p.changed(t + ms(50), 0.42, false, false), None);
    }

    #[test]
    fn a_muted_output_is_muted_again() {
        let t = Instant::now();
        let mut p = Pairing::new(0.40, true);
        p.press(t);
        // Windows may report both at once or one after the other.
        assert_eq!(p.changed(t + ms(10), 0.40, false, false), Some(Undo { lower_by: 0.0, mute: true }));
        assert!(lowers(p.changed(t + ms(12), 0.42, false, false), 0.02));
    }

    #[test]
    fn at_full_volume_there_is_nothing_to_undo() {
        let t = Instant::now();
        let mut p = Pairing::new(1.0, false);
        assert_eq!(p.press(t), None);
        assert_eq!(p.changed(t + ms(10), 1.0, false, false), None);
        // The press is over by the time the user turns it up elsewhere.
        assert_eq!(p.changed(t + ms(700), 0.5, false, false), None);
        assert_eq!(p.changed(t + ms(800), 0.52, false, false), None);
    }
}
