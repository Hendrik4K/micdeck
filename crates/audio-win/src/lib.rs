//! Windows side of MicDeck (Core Audio / WASAPI): which audio inputs exist,
//! which is the default, whether the DJI input is muted, a level meter on
//! demand and the microphone test.
//!
//! Same interface as `audio-pw` on Linux. Runs one background thread that
//! polls the endpoint list once a second. MicDeck observes here; the one
//! exception is muting the DJI input when the user presses its mute button.
//! It turns other programs down while somebody speaks only if the user has
//! switched that on (`ducker`), changes the default microphone
//! only when the user picks one (`set_default_input`), and the volume only to
//! undo the step Windows makes of the side button (`volume_guard`), should
//! its key get past `volume_key`.
#![cfg(windows)]

mod duck;
pub mod ducker;
mod mictest;
pub mod volume_guard;
pub mod volume_key;
mod wasapi;

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use micdeck_core::level::LevelAccumulator;
use micdeck_core::{AudioEvent, AudioGraph, AudioService, MeterState};

use mictest::MicSession;
use wasapi::{CaptureStream, Endpoints};

/// Receives everything the monitor observes. Called from the audio thread.
pub type Sink = Arc<dyn Fn(AudioEvent) + Send + Sync>;

const RECONNECT_DELAY: Duration = Duration::from_secs(2);
const GRAPH_INTERVAL: Duration = Duration::from_secs(1);
const METER_RETRY_DELAY: Duration = Duration::from_secs(5);
/// Level frames per second sent to the UI.
const FRAMES_PER_SECOND: u32 = 30;

enum Command {
    Meter(Option<String>),
    Mute { node_name: String, mute: bool },
    MicTest { node_name: String },
    MicTestStop,
    RefreshTexts,
    Quit,
}

/// Handle to the audio thread; dropping it stops the thread.
pub struct AudioMonitor {
    tx: Sender<Command>,
}

impl AudioMonitor {
    /// Measure levels on the input with this endpoint id, or stop measuring.
    pub fn set_meter(&self, target: Option<String>) {
        let _ = self.tx.send(Command::Meter(target));
    }

    /// Mute or unmute the input with this endpoint id – the only change
    /// MicDeck ever makes to the audio system, and only when the user asks.
    pub fn set_mute(&self, node_name: String, mute: bool) {
        let _ = self.tx.send(Command::Mute { node_name, mute });
    }

    /// Record a few seconds from this input into memory, play them back once
    /// and drop them. Only on the user's explicit request.
    pub fn start_mic_test(&self, node_name: String) {
        let _ = self.tx.send(Command::MicTest { node_name });
    }

    /// End a running microphone session at once.
    pub fn stop_mic_test(&self) {
        let _ = self.tx.send(Command::MicTestStop);
    }

    /// Report the audio graph again (after a language switch).
    pub fn refresh_texts(&self) {
        let _ = self.tx.send(Command::RefreshTexts);
    }
}

/// Makes the capture endpoint `endpoint_id` Windows' default microphone for
/// every role. Runs on a thread of its own, which sets up COM for itself.
pub fn set_default_input(endpoint_id: &str) -> Result<(), String> {
    let id = endpoint_id.to_string();
    std::thread::spawn(move || {
        wasapi::init_thread()?;
        wasapi::set_default_capture(&id)
    })
    .join()
    .map_err(|_| "default input thread panicked".to_string())?
}

impl Drop for AudioMonitor {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Quit);
    }
}

/// Start the audio thread. Events go to `sink`.
pub fn spawn(sink: Sink) -> AudioMonitor {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("wasapi".into())
        .spawn(move || run(&rx, &sink))
        .expect("failed to start audio thread");
    AudioMonitor { tx }
}

/// The level meter on one input.
struct Meter {
    target: String,
    stream: CaptureStream,
    acc: LevelAccumulator,
    window: u32,
    buf: Vec<f32>,
}

impl Meter {
    fn start(endpoints: &Endpoints, target: &str, sink: &Sink) -> Result<Self, String> {
        sink(AudioEvent::Meter(MeterState::Starting { node_name: target.to_string() }));
        let stream = endpoints.open_capture(target)?;
        let (channels, rate) = (stream.channels(), stream.rate());
        sink(AudioEvent::Meter(MeterState::Running { node_name: target.to_string(), channels: channels as u32, rate }));
        Ok(Self {
            target: target.to_string(),
            acc: LevelAccumulator::new(channels),
            window: (rate / FRAMES_PER_SECOND).max(1),
            stream,
            buf: Vec::new(),
        })
    }

    fn pump(&mut self, sink: &Sink) -> Result<(), String> {
        self.buf.clear();
        self.stream.read(&mut self.buf)?;
        let channels = self.acc.channels().max(1);
        let mut rest = self.buf.as_slice();
        while !rest.is_empty() {
            let room = (self.window.saturating_sub(self.acc.frames()) as usize).max(1) * channels;
            let (now, later) = rest.split_at(room.min(rest.len()));
            self.acc.push_interleaved(now);
            rest = later;
            if self.acc.frames() >= self.window {
                sink(AudioEvent::Level(self.acc.finish(&self.target, false)));
            }
        }
        Ok(())
    }
}

fn run(rx: &Receiver<Command>, sink: &Sink) {
    if let Err(e) = wasapi::init_thread() {
        let reason = format!("COM konnte nicht gestartet werden ({e})");
        log::warn!("{reason}");
        sink(AudioEvent::Service(AudioService::Unavailable { reason }));
        return;
    }
    sink(AudioEvent::Service(AudioService::Connecting));
    let endpoints = loop {
        match Endpoints::new() {
            Ok(e) => break e,
            Err(reason) => {
                log::warn!("Windows audio unavailable: {reason}");
                sink(AudioEvent::Service(AudioService::Unavailable { reason }));
                match rx.recv_timeout(RECONNECT_DELAY) {
                    Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => return,
                    _ => {}
                }
            }
        }
    };
    sink(AudioEvent::Service(AudioService::Available));

    let mut channels_cache: HashMap<String, u32> = HashMap::new();
    let mut last_graph: Option<AudioGraph> = None;
    let mut next_graph = Instant::now();
    let mut meter_wanted: Option<String> = None;
    let mut meter: Option<Meter> = None;
    let mut meter_retry_at: Option<Instant> = None;
    let mut session: Option<MicSession> = None;
    let mut service_ok = true;

    loop {
        let busy = meter.is_some() || session.is_some();
        let wait = if busy { Duration::from_millis(10) } else { Duration::from_millis(200) };
        let command = match rx.recv_timeout(wait) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        match command {
            Some(Command::Quit) => return,
            Some(Command::Meter(target)) => {
                if target != meter_wanted {
                    meter_wanted = target;
                    meter_retry_at = None;
                }
            }
            Some(Command::Mute { node_name, mute }) => {
                if let Err(e) = endpoints.set_mute(&node_name, mute) {
                    log::warn!("cannot change mute of {node_name}: {e}");
                }
                next_graph = Instant::now();
            }
            Some(Command::MicTest { node_name }) => {
                session = None;
                match MicSession::start(&endpoints, &node_name, sink.clone()) {
                    Ok(s) => session = Some(s),
                    Err(message) => sink(AudioEvent::MicTest(micdeck_core::MicTestState::Failed { message })),
                }
            }
            Some(Command::MicTestStop) => session = None,
            Some(Command::RefreshTexts) => {
                last_graph = None;
                next_graph = Instant::now();
            }
            None => {}
        }

        let now = Instant::now();
        if now >= next_graph {
            next_graph = now + GRAPH_INTERVAL;
            match endpoints.graph(&mut channels_cache) {
                Ok(graph) => {
                    if !service_ok {
                        service_ok = true;
                        sink(AudioEvent::Service(AudioService::Available));
                    }
                    if last_graph.as_ref() != Some(&graph) {
                        sink(AudioEvent::Graph(graph.clone()));
                        last_graph = Some(graph);
                    }
                }
                Err(reason) => {
                    if service_ok {
                        log::warn!("listing audio inputs failed: {reason}");
                        service_ok = false;
                        sink(AudioEvent::Service(AudioService::Unavailable { reason }));
                    }
                }
            }
        }

        // Level meter: follow the wanted input.
        if meter.as_ref().map(|m| &m.target) != meter_wanted.as_ref() {
            if meter.take().is_some() && meter_wanted.is_none() {
                sink(AudioEvent::Meter(MeterState::Off));
            }
            if let Some(target) = &meter_wanted
                && meter_retry_at.is_none_or(|at| now >= at)
            {
                match Meter::start(&endpoints, target, sink) {
                    Ok(m) => meter = Some(m),
                    Err(message) => {
                        log::warn!("level meter on {target} failed: {message}");
                        sink(AudioEvent::Meter(MeterState::Failed { message }));
                        meter_retry_at = Some(now + METER_RETRY_DELAY);
                    }
                }
            }
        }
        if let Some(m) = meter.as_mut()
            && let Err(message) = m.pump(sink)
        {
            log::warn!("level meter stopped: {message}");
            meter = None;
            sink(AudioEvent::Meter(MeterState::Failed { message }));
            meter_retry_at = Some(now + METER_RETRY_DELAY);
        }

        if let Some(s) = session.as_mut()
            && !s.poll(&endpoints)
        {
            session = None;
        }
    }
}
