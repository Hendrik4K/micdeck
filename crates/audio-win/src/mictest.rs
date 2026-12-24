//! Microphone session, as in `audio-pw`: listen, record what is said (up to
//! `MAX_TAKE`), play it back on the default output, and record a new take as
//! soon as the user speaks again – also in the middle of a playback, which
//! then fades and stops. Everything stays in memory; nothing is written.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use micdeck_core::level::to_dbfs;
use micdeck_core::voice::VoiceDetector;
use micdeck_core::{AudioEvent, MicTestState};

use crate::wasapi::{CaptureStream, Endpoints, RenderStream};
use crate::Sink;

/// Longest take.
pub const MAX_TAKE: Duration = Duration::from_secs(15);
const START_MS: f32 = 150.0;
const BARGE_MS: f32 = 250.0;
const END_SILENCE_MS: f32 = 1_200.0;
const PREROLL: Duration = Duration::from_millis(400);
const KEEP_TAIL_MS: f32 = 300.0;
const FIRST_LISTEN_TIMEOUT: Duration = Duration::from_secs(8);
const LISTEN_TIMEOUT: Duration = Duration::from_secs(6);
const ECHO_CALIBRATION: Duration = Duration::from_millis(500);
const ECHO_MARGIN_DB: f32 = 10.0;
const DUCK_GAIN: f32 = 0.2;
const DUCK_TIME: Duration = Duration::from_millis(250);
const PLAYBACK_TAIL: Duration = Duration::from_millis(400);

struct Capture {
    stream: CaptureStream,
    recording: bool,
    take: Vec<f32>,
    preroll: VecDeque<f32>,
    voice: VoiceDetector,
    window_max_db: f32,
    buf: Vec<f32>,
}

impl Capture {
    fn samples_for(&self, d: Duration) -> usize {
        (u128::from(self.stream.rate()) * d.as_millis() / 1000) as usize * self.stream.channels()
    }

    fn start_take(&mut self) {
        self.take = self.preroll.drain(..).collect();
        self.recording = true;
        self.voice.reset_counters();
    }

    /// Takes in what arrived since the last call.
    fn pump(&mut self) -> Result<(), String> {
        let mut buf = std::mem::take(&mut self.buf);
        buf.clear();
        self.stream.read(&mut buf)?;
        let channels = self.stream.channels().max(1);
        let frames = buf.len() / channels;
        if frames > 0 {
            let rms = (0..channels)
                .map(|ch| {
                    let sum: f32 = buf.iter().skip(ch).step_by(channels).map(|s| s * s).sum();
                    (sum / frames as f32).sqrt()
                })
                .fold(0.0, f32::max);
            let db = to_dbfs(rms);
            self.voice.feed(db, frames as f32 * 1000.0 / self.stream.rate().max(1) as f32);
            self.window_max_db = self.window_max_db.max(db);
            if self.recording {
                let room = self.samples_for(MAX_TAKE).saturating_sub(self.take.len());
                self.take.extend(buf.iter().take(room));
            } else {
                let keep = self.samples_for(PREROLL);
                self.preroll.extend(buf.iter().copied());
                let excess = self.preroll.len().saturating_sub(keep);
                self.preroll.drain(..excess);
            }
        }
        self.buf = buf;
        Ok(())
    }
}

struct Playback {
    stream: RenderStream,
    samples: Vec<f32>,
    pos: usize,
    gain: f32,
    started: Instant,
    calibrated: bool,
    ducking_since: Option<Instant>,
    done_at: Option<Instant>,
}

enum Phase {
    Listening { since: Instant, first: bool },
    Recording,
    Playing(Playback),
}

pub(crate) struct MicSession {
    capture: Capture,
    phase: Option<Phase>,
    sink: Sink,
}

impl MicSession {
    pub fn start(endpoints: &Endpoints, target: &str, sink: Sink) -> Result<Self, String> {
        let stream = endpoints.open_capture(target)?;
        let capture = Capture {
            stream,
            recording: false,
            take: Vec::new(),
            preroll: VecDeque::new(),
            voice: VoiceDetector::default(),
            window_max_db: f32::NEG_INFINITY,
            buf: Vec::new(),
        };
        sink(AudioEvent::MicTest(MicTestState::Listening { first: true }));
        Ok(Self { capture, phase: Some(Phase::Listening { since: Instant::now(), first: true }), sink })
    }

    fn emit(&self, state: MicTestState) {
        (self.sink)(AudioEvent::MicTest(state));
    }

    /// Advance the session; returns `false` once it is over.
    pub fn poll(&mut self, endpoints: &Endpoints) -> bool {
        if let Err(message) = self.capture.pump() {
            return self.end(Some(message));
        }
        let sink = self.sink.clone();
        let emit = |state| sink(AudioEvent::MicTest(state));
        let c = &mut self.capture;
        let next = match self.phase.take() {
            Some(Phase::Listening { since, first }) => {
                if c.voice.speaking_for(START_MS) {
                    c.start_take();
                    emit(MicTestState::Recording { max_ms: MAX_TAKE.as_millis() as u64 });
                    Phase::Recording
                } else if since.elapsed() > if first { FIRST_LISTEN_TIMEOUT } else { LISTEN_TIMEOUT } {
                    let hint = first.then(|| "Nichts gehört – ist das Mikrofon stumm oder zu leise?".to_string());
                    return self.end(hint);
                } else {
                    Phase::Listening { since, first }
                }
            }
            Some(Phase::Recording) => {
                let full = c.take.len() >= c.samples_for(MAX_TAKE);
                let quiet = c.voice.silence_ms();
                if !full && quiet < END_SILENCE_MS {
                    Phase::Recording
                } else {
                    c.recording = false;
                    let mut take = std::mem::take(&mut c.take);
                    if !full {
                        let cut = c.samples_for(Duration::from_millis((quiet - KEEP_TAIL_MS).max(0.0) as u64));
                        take.truncate(take.len().saturating_sub(cut));
                    }
                    let (rate, channels) = (c.stream.rate(), c.stream.channels());
                    c.voice.set_echo_level(Some(0.0), 0.0);
                    c.window_max_db = f32::NEG_INFINITY;
                    let duration_ms = (take.len() / channels.max(1)) as u64 * 1000 / u64::from(rate.max(1));
                    match endpoints.open_render(rate, channels) {
                        Ok(stream) => {
                            emit(MicTestState::Playing { duration_ms });
                            Phase::Playing(Playback {
                                stream,
                                samples: take,
                                pos: 0,
                                gain: 1.0,
                                started: Instant::now(),
                                calibrated: false,
                                ducking_since: None,
                                done_at: None,
                            })
                        }
                        Err(message) => return self.end(Some(message)),
                    }
                }
            }
            Some(Phase::Playing(mut p)) => {
                if !p.calibrated && p.started.elapsed() >= ECHO_CALIBRATION {
                    let echo = c.window_max_db;
                    c.voice.set_echo_level(Some(echo), ECHO_MARGIN_DB);
                    p.calibrated = true;
                }
                if p.calibrated && p.ducking_since.is_none() && c.voice.speaking_for(BARGE_MS) {
                    p.gain = DUCK_GAIN;
                    p.ducking_since = Some(Instant::now());
                    log::info!("mic test: playback interrupted by speech");
                }
                match p.stream.write(&p.samples[p.pos..], p.gain) {
                    Ok(n) => p.pos += n,
                    Err(message) => return self.end(Some(message)),
                }
                if p.ducking_since.is_some_and(|t| t.elapsed() >= DUCK_TIME) {
                    c.voice.set_echo_level(None, 0.0);
                    c.start_take();
                    emit(MicTestState::Recording { max_ms: MAX_TAKE.as_millis() as u64 });
                    Phase::Recording
                } else {
                    if p.pos + c.stream.channels() > p.samples.len() && p.done_at.is_none() && p.stream.drained() {
                        p.done_at = Some(Instant::now());
                    }
                    if p.done_at.is_some_and(|t| t.elapsed() >= PLAYBACK_TAIL) {
                        c.voice.set_echo_level(None, 0.0);
                        c.voice.reset_counters();
                        emit(MicTestState::Listening { first: false });
                        Phase::Listening { since: Instant::now(), first: false }
                    } else {
                        Phase::Playing(p)
                    }
                }
            }
            None => return false,
        };
        self.phase = Some(next);
        true
    }

    fn end(&mut self, failure: Option<String>) -> bool {
        self.phase = None;
        match failure {
            Some(message) => {
                log::info!("microphone session ended: {message}");
                self.emit(MicTestState::Failed { message });
            }
            None => self.emit(MicTestState::Idle),
        }
        false
    }
}

impl Drop for MicSession {
    fn drop(&mut self) {
        if self.phase.is_some() {
            self.end(None);
        }
    }
}
