//! Runs `duck` on the audio sessions of all outputs.
//!
//! Kopfhörerpegel, a sister program, turns programs down the same way. Two of
//! them would do it twice, so it always goes first: while it runs, MicDeck
//! gives every volume back and doesn't touch any. It steps in once
//! Kopfhörerpegel has been gone for a moment.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::{fs, io};

use windows::core::{implement, Interface, Ref, GUID, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, PROPERTYKEY, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eRender, AudioSessionStateExpired, EDataFlow, ERole, IAudioSessionControl,
    IAudioSessionControl2, IAudioSessionManager2, IAudioSessionNotification, IAudioSessionNotification_Impl, IMMDevice,
    IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, ISimpleAudioVolume, MMDeviceEnumerator,
    DEVICE_STATE, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

use crate::duck::{is_voice_app, Duck, Session, DEEPEST, STEP};
use crate::wasapi;

/// Marks volume changes as MicDeck's own.
const CONTEXT: GUID = GUID::from_u128(0x3d0f8c55_7a1e_4b0e_9c39_52f1a7f0c6b4);
/// Kopfhörerpegel holds this mutex as long as it runs.
const FIRST_IN_LINE: PCWSTR = windows::core::w!("Hendrik4K.Kopfhoererpegel");
/// How long Kopfhörerpegel must be gone: it may only be restarting.
const GONE_FOR: Duration = Duration::from_secs(3);
/// Ended sessions are looked for this often; Windows reports only new ones.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

enum Command {
    Amount(f64),
    Quit,
}

/// Handle to the thread. `stop` (or dropping it) gives every volume back.
pub struct Ducker {
    tx: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl Ducker {
    /// `percent`: how far down, 0 = off. `file` remembers the volumes to give
    /// back after a crash. `on_yield` hears whenever Kopfhörerpegel takes over
    /// (`true`) or is gone (`false`); it is only watched while this is on.
    pub fn spawn(percent: u8, file: PathBuf, on_yield: impl Fn(bool) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("ducker".into())
            .spawn(move || {
                match wasapi::init_thread() {
                    Ok(()) => run(&rx, decibels(percent), &file, &kopfhoererpegel_runs, &on_yield),
                    Err(e) => log::warn!("turning programs down is unavailable: {e}"),
                }
            })
            .inspect_err(|e| log::warn!("cannot start the ducker: {e}"))
            .ok();
        Self { tx, thread }
    }

    pub fn set(&self, percent: u8) {
        let _ = self.tx.send(Command::Amount(decibels(percent)));
    }

    /// Ends it and waits until every volume is back.
    pub fn stop(&mut self) {
        let _ = self.tx.send(Command::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Ducker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn decibels(percent: u8) -> f64 {
    DEEPEST * f64::from(percent.min(100)) / 100.0
}

/// Whether Kopfhörerpegel is running.
fn kopfhoererpegel_runs() -> bool {
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, FIRST_IN_LINE) } {
        Ok(handle) => {
            let _ = unsafe { CloseHandle(handle) };
            true
        }
        // It exists but may not be opened (started as administrator).
        Err(e) => e.code() != ERROR_FILE_NOT_FOUND.to_hresult(),
    }
}

/// Decides whether to stand back.
#[derive(Default)]
struct Yield {
    seen: Option<Instant>,
    reported: bool,
}

impl Yield {
    fn check(&mut self, now: Instant, runs: bool) -> bool {
        if runs {
            self.seen = Some(now);
        }
        self.seen.is_some_and(|t| now.duration_since(t) < GONE_FOR)
    }
}

struct RealSession {
    key: String,
    app: String,
    process: String,
    voice: bool,
    system: bool,
    volume: Option<ISimpleAudioVolume>,
    meter: Option<IAudioMeterInformation>,
}

impl Session for RealSession {
    fn key(&self) -> &str {
        &self.key
    }
    fn app(&self) -> &str {
        &self.app
    }
    fn process(&self) -> &str {
        &self.process
    }
    fn is_voice(&self) -> bool {
        self.voice
    }
    fn is_system(&self) -> bool {
        self.system
    }
    fn peak(&self) -> Option<f32> {
        unsafe { self.meter.as_ref()?.GetPeakValue() }.ok()
    }
    fn volume(&self) -> Option<f32> {
        unsafe { self.volume.as_ref()?.GetMasterVolume() }.ok()
    }
    fn set_volume(&self, volume: f32) {
        if let Some(v) = &self.volume
            && let Err(e) = unsafe { v.SetMasterVolume(volume, &CONTEXT) }
        {
            log::debug!("cannot set the volume of {}: {e}", self.process);
        }
    }
}

#[implement(IAudioSessionNotification)]
struct NewSession(Arc<AtomicBool>);

#[allow(non_snake_case)]
impl IAudioSessionNotification_Impl for NewSession_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> windows::core::Result<()> {
        self.0.store(true, SeqCst);
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DevicesChanged(Arc<AtomicBool>);

#[allow(non_snake_case)]
impl IMMNotificationClient_Impl for DevicesChanged_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        self.0.store(true, SeqCst);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.0.store(true, SeqCst);
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.0.store(true, SeqCst);
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> windows::core::Result<()> {
        self.0.store(true, SeqCst);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

/// An output with its sessions.
struct Output {
    id: String,
    /// Windows' output for calls, if that is another one than for the rest:
    /// whatever plays there is speech.
    calls: bool,
    manager: IAudioSessionManager2,
    notification: IAudioSessionNotification,
    new_session: Arc<AtomicBool>,
    looked: Option<Instant>,
    sessions: Vec<RealSession>,
}

impl Drop for Output {
    fn drop(&mut self) {
        let _ = unsafe { self.manager.UnregisterSessionNotification(&self.notification) };
    }
}

impl Output {
    fn open(device: &IMMDevice, id: String, calls: bool) -> Option<Self> {
        unsafe {
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
            let new_session = Arc::new(AtomicBool::new(false));
            let notification: IAudioSessionNotification = NewSession(new_session.clone()).into();
            let _ = manager.RegisterSessionNotification(&notification);
            Some(Self { id, calls, manager, notification, new_session, looked: None, sessions: Vec::new() })
        }
    }

    /// Reads the list of sessions if it may have changed; returns the keys of
    /// those that ended.
    fn look(&mut self) -> Option<Vec<String>> {
        if !self.new_session.swap(false, SeqCst) && self.looked.is_some_and(|t| t.elapsed() < LOOK_AGAIN) {
            return None;
        }
        self.looked = Some(Instant::now());
        let mut present = Vec::new();
        unsafe {
            let list = self.manager.GetSessionEnumerator().ok()?;
            for i in 0..list.GetCount().unwrap_or(0) {
                let Ok(control) = list.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                if control.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
                    continue;
                }
                let Ok(key) = control.GetSessionInstanceIdentifier().map(wasapi::take_pwstr) else { continue };
                if !self.sessions.iter().any(|s| s.key == key) {
                    self.sessions.push(session(&control, key.clone(), self.calls));
                }
                present.push(key);
            }
        }
        let (kept, ended): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.sessions).into_iter().partition(|s| present.contains(&s.key));
        self.sessions = kept;
        Some(ended.into_iter().map(|s| s.key).collect())
    }
}

fn session(control: &IAudioSessionControl2, key: String, calls: bool) -> RealSession {
    let (system, pid, app) = unsafe {
        (control.IsSystemSoundsSession() == S_OK, control.GetProcessId(), control.GetSessionIdentifier())
    };
    let process = pid.ok().and_then(wasapi::process_name).unwrap_or_default();
    // Tests only ever touch their own sound, never the user's.
    let probe = process.starts_with("probe-");
    let (system, calls) = if cfg!(test) { (system || !probe, process == "probe-voice") } else { (system, calls) };
    RealSession {
        key,
        app: app.map(wasapi::take_pwstr).unwrap_or_default(),
        voice: !system && (calls || is_voice_app(&process)),
        process,
        system,
        volume: control.cast().ok(),
        meter: control.cast().ok(),
    }
}

/// All outputs, kept up to date.
struct Outputs {
    enumerator: IMMDeviceEnumerator,
    notification: IMMNotificationClient,
    changed: Arc<AtomicBool>,
    open: Vec<Output>,
}

impl Drop for Outputs {
    fn drop(&mut self) {
        let _ = unsafe { self.enumerator.UnregisterEndpointNotificationCallback(&self.notification) };
    }
}

impl Outputs {
    fn new() -> windows::core::Result<Self> {
        let enumerator: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
        let changed = Arc::new(AtomicBool::new(true));
        let notification: IMMNotificationClient = DevicesChanged(changed.clone()).into();
        unsafe { enumerator.RegisterEndpointNotificationCallback(&notification) }?;
        Ok(Self { enumerator, notification, changed, open: Vec::new() })
    }

    fn default(&self, role: ERole) -> Option<String> {
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, role) }.ok()?;
        unsafe { device.GetId() }.ok().map(wasapi::take_pwstr)
    }

    fn follow(&mut self, duck: &mut Duck) {
        if !self.changed.swap(false, SeqCst) {
            return;
        }
        let calls = self.default(eCommunications).filter(|c| Some(c) != self.default(eConsole).as_ref());
        let devices: Vec<(String, IMMDevice)> = unsafe {
            let Ok(list) = self.enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return };
            (0..list.GetCount().unwrap_or(0))
                .filter_map(|i| list.Item(i).ok())
                .filter_map(|d| Some((d.GetId().ok().map(wasapi::take_pwstr)?, d)))
                .collect()
        };
        // An output that is gone, or has another role now, is opened anew.
        self.open.retain(|o| {
            let stays = devices.iter().any(|(id, _)| *id == o.id) && o.calls == (calls.as_ref() == Some(&o.id));
            if !stays {
                o.sessions.iter().for_each(|s| duck.ended(&s.key));
            }
            stays
        });
        for (id, device) in devices {
            if !self.open.iter().any(|o| o.id == id) {
                let is_calls = calls.as_ref() == Some(&id);
                self.open.extend(Output::open(&device, id, is_calls));
            }
        }
    }

    fn sessions(&self) -> Vec<&dyn Session> {
        self.open.iter().flat_map(|o| &o.sessions).map(|s| s as &dyn Session).collect()
    }
}

/// Keeps `file` in step; it only exists while a volume has to be given back.
fn remember(duck: &mut Duck, file: &Path) {
    if !duck.take_changed() {
        return;
    }
    let result = if duck.at_rest() {
        fs::remove_file(file).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
    } else {
        file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(file, duck.to_text()))
    };
    if let Err(e) = result {
        log::warn!("cannot write {}: {e}", file.display());
    }
}

/// One look at everything that plays; returns how long until the next one.
fn step(outputs: Option<&mut Outputs>, duck: &mut Duck, start: Instant, amount: f64, file: &Path) -> Option<Duration> {
    // Windows' audio service is away: try again later.
    let Some(o) = outputs else { return Some(Duration::from_secs(2)) };
    o.follow(duck);
    let mut looked = false;
    for output in &mut o.open {
        if let Some(ended) = output.look() {
            ended.iter().for_each(|key| duck.ended(key));
            looked = true;
        }
    }
    let sessions = o.sessions();
    if looked {
        duck.settle(&sessions);
    }
    // The old volume has to be on disk before anything changes.
    let now = start.elapsed().as_secs_f64();
    duck.prepare(now, amount, &sessions);
    remember(duck, file);
    duck.step(now, amount, &sessions);
    remember(duck, file);
    Some(if duck.is_lowering() {
        Duration::from_secs_f64(STEP)
    } else if sessions.iter().any(|s| s.is_voice()) {
        Duration::from_millis(100)
    } else {
        Duration::from_millis(400)
    })
}

fn run(
    rx: &Receiver<Command>,
    mut amount: f64,
    file: &Path,
    other_runs: &dyn Fn() -> bool,
    on_yield: &dyn Fn(bool),
) {
    let mut duck = fs::read_to_string(file).map(|t| Duck::from_text(&t)).unwrap_or_default();
    let mut outputs: Option<Outputs> = None;
    let mut first = Yield::default();
    let start = Instant::now();
    loop {
        // Off and nothing to give back: sleep until something is asked for.
        let idle = amount >= 0.0 && !duck.is_lowering() && (duck.at_rest() || start.elapsed() > LOOK_AGAIN);
        let yields = !idle && first.check(Instant::now(), other_runs());
        let reported = yields && amount < 0.0;
        if reported != first.reported {
            first.reported = reported;
            on_yield(reported);
        }
        let wait = if idle {
            outputs = None;
            None
        } else if yields {
            if let Some(o) = outputs.take() {
                duck.restore(&o.sessions());
                remember(&mut duck, file);
            }
            Some(Duration::from_secs(1))
        } else {
            if outputs.is_none() {
                outputs = Outputs::new().inspect_err(|e| log::debug!("no outputs to turn down: {e}")).ok();
            }
            step(outputs.as_mut(), &mut duck, start, amount, file)
        };
        let command = match wait {
            Some(wait) => rx.recv_timeout(wait),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match command {
            Ok(Command::Amount(a)) => amount = a,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => {
                if let Some(o) = &outputs {
                    duck.restore(&o.sessions());
                    remember(&mut duck, file);
                }
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slider_covers_the_whole_range() {
        assert_eq!([0, 50, 100, 200].map(decibels), [0.0, -20.0, -40.0, -40.0]);
    }

    #[test]
    fn steps_back_at_once_and_in_again_after_a_moment() {
        let mut y = Yield::default();
        let t = Instant::now();
        assert!(!y.check(t, false));
        assert!(y.check(t, true));
        assert!(y.check(t + Duration::from_secs(1), false), "it may only be restarting");
        assert!(y.check(t + Duration::from_secs(2), true));
        assert!(y.check(t + Duration::from_secs(4), false));
        assert!(!y.check(t + Duration::from_secs(5), false));
    }

    /// Not a test of its own: the programs `on_real_sessions` starts. Plays a
    /// tone too low and too quiet to hear, for 30 seconds or until killed.
    #[test]
    #[ignore = "helper of on_real_sessions"]
    fn plays_a_tone() {
        wasapi::init_thread().unwrap();
        let mut out = wasapi::Endpoints::new().unwrap().open_render(48_000, 2).unwrap();
        let (start, mut n) = (Instant::now(), 0u32);
        while start.elapsed() < Duration::from_secs(30) {
            let tone: Vec<f32> = (0..4800)
                .flat_map(|i| [(f64::from(n + i) * 20.0 * std::f64::consts::TAU / 48_000.0).sin() as f32 * 0.03; 2])
                .collect();
            n += out.write(&tone, 1.0).unwrap() as u32 / 2;
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    /// The whole thing on real audio sessions, those of two copies of this
    /// test program. Needs a sound output, so it is not part of a normal run.
    #[test]
    #[ignore = "needs a sound output"]
    fn on_real_sessions() {
        let dir = std::env::temp_dir().join(format!("micdeck-duck-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let play = |name: &str| {
            let exe = dir.join(name).with_extension("exe");
            fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
            std::process::Command::new(exe)
                .args(["--ignored", "--exact", "ducker::tests::plays_a_tone"])
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap()
        };
        let file = dir.join("ducked.txt");
        let (tx, rx) = mpsc::channel();
        let other = Arc::new(AtomicBool::new(false));
        let yielded = Arc::new(AtomicBool::new(false));
        let thread = std::thread::spawn({
            let (file, other, yielded) = (file.clone(), other.clone(), yielded.clone());
            move || {
                wasapi::init_thread().unwrap();
                run(&rx, -24.0, &file, &|| other.load(SeqCst), &|y| yielded.store(y, SeqCst));
            }
        });
        wasapi::init_thread().unwrap();
        let mut view = Outputs::new().unwrap();
        view.follow(&mut Duck::default());
        let mut music_volume = || {
            view.open.iter_mut().for_each(|o| {
                o.looked = None;
                o.look();
            });
            view.sessions().iter().find(|s| s.process() == "probe-music").and_then(|s| s.volume())
        };
        let mut wait_for = |what: &str, ok: &dyn Fn(f32) -> bool| {
            let start = Instant::now();
            loop {
                let volume = music_volume();
                if volume.is_some_and(ok) {
                    println!("{what}: {:.3} after {} ms", volume.unwrap(), start.elapsed().as_millis());
                    return;
                }
                assert!(start.elapsed() < Duration::from_secs(9), "{what}: {volume:?}");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        let low = |v: f32| (v - 0.063).abs() < 0.002;
        let normal = |v: f32| v > 0.999;

        let mut music = play("probe-music");
        wait_for("music plays", &normal);
        std::thread::sleep(Duration::from_secs(1));
        wait_for("nobody speaks", &normal);
        let mut voice = play("probe-voice");
        wait_for("somebody speaks", &low);
        assert!(file.exists(), "the old volume is remembered");
        other.store(true, SeqCst);
        wait_for("Kopfhörerpegel starts", &normal);
        assert!(yielded.load(SeqCst) && !file.exists());
        std::thread::sleep(Duration::from_secs(2));
        wait_for("and keeps it", &normal);
        other.store(false, SeqCst);
        wait_for("Kopfhörerpegel ends", &low);
        assert!(!yielded.load(SeqCst));
        voice.kill().unwrap();
        voice.wait().unwrap();
        wait_for("nobody speaks any more", &normal);
        let mut voice = play("probe-voice");
        wait_for("somebody speaks again", &low);
        tx.send(Command::Quit).unwrap();
        thread.join().unwrap();
        wait_for("MicDeck quits", &normal);
        assert!(!file.exists());

        for p in [&mut music, &mut voice] {
            p.kill().unwrap();
            p.wait().unwrap();
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[ignore = "tells whether Kopfhörerpegel is running right now"]
    fn sees_kopfhoererpegel() {
        println!("Kopfhörerpegel runs: {}", kopfhoererpegel_runs());
    }
}
