//! MicDeck's level meter: a capture stream on one input that turns samples
//! into peak/RMS levels in memory. Nothing is stored or sent anywhere.
//!
//! The stream is not exclusive (other programs keep recording), never moves
//! to another input (`node.dont-reconnect`), and does not touch the default
//! device or any volume.

use std::cell::{Cell, RefCell};
use std::io::Cursor;
use std::rc::Rc;
use std::time::{Duration, Instant};

use micdeck_core::lang::tr;
use micdeck_core::level::LevelAccumulator;
use micdeck_core::AudioEvent;
use pipewire as pw;
use pw::properties::properties;
use pw::spa::param::audio::{AudioFormat, AudioInfoRaw};
use pw::spa::param::ParamType;
use pw::spa::pod::serialize::PodSerializer;
use pw::spa::pod::{Object, Pod, Value};
use pw::spa::utils::{Direction, SpaTypes};
use pw::stream::{StreamFlags, StreamListener, StreamRc, StreamState};

use crate::Sink;

/// Level frames per second sent to the UI.
const FRAMES_PER_SECOND: u32 = 30;
/// The stream must deliver audio within this time.
const START_TIMEOUT: Duration = Duration::from_secs(5);

/// What the stream reports to the PipeWire thread.
#[derive(Default)]
struct Status {
    /// Format negotiated and a buffer with audio arrived.
    audio: Cell<bool>,
    channels: Cell<u32>,
    rate: Cell<u32>,
    /// The stream ended (its input disappeared).
    gone: Cell<bool>,
    error: RefCell<Option<String>>,
}

struct MeterData {
    target: String,
    sink: Sink,
    acc: LevelAccumulator,
    window: u32,
    status: Rc<Status>,
}

/// The meter's state, as seen from the PipeWire thread.
#[derive(Debug, PartialEq)]
pub(crate) enum Health {
    /// Not delivering audio yet.
    Starting,
    /// Audio arrived for the first time (reported once).
    Started { channels: u32, rate: u32 },
    Running,
    /// Error, or no audio within `START_TIMEOUT`.
    Failed(String),
    /// The input went away.
    Gone,
}

pub(crate) struct Meter {
    target: String,
    stream: StreamRc,
    _listener: StreamListener<MeterData>,
    status: Rc<Status>,
    started: Instant,
    running: bool,
}

impl Meter {
    pub fn start(core: &pw::core::CoreRc, target: &str, sink: Sink) -> Result<Self, String> {
        let props = properties! {
            "media.type" => "Audio",
            "media.category" => "Capture",
            "media.role" => "Production",
            "media.name" => tr("Pegelanzeige", "Level meter"),
            "application.name" => "MicDeck",
            "node.name" => "micdeck-meter",
            "node.description" => tr("MicDeck Pegelanzeige", "MicDeck level meter"),
            "target.object" => target,
            "node.dont-reconnect" => "true",
            "stream.dont-remix" => "true",
            "node.latency" => "1024/48000",
        };
        let stream = StreamRc::new(core.clone(), "micdeck-meter", props)
            .map_err(|e| tr(format!("Mess-Stream konnte nicht erstellt werden ({e})"), format!("Could not create the meter stream ({e})")))?;
        let status = Rc::new(Status::default());
        let data = MeterData {
            target: target.to_string(),
            sink,
            acc: LevelAccumulator::new(1),
            window: 48_000 / FRAMES_PER_SECOND,
            status: status.clone(),
        };

        let listener = stream
            .add_local_listener_with_user_data(data)
            .state_changed(|_, data, _old, new| match new {
                StreamState::Error(message) => {
                    data.status.error.borrow_mut().get_or_insert(message);
                }
                StreamState::Unconnected => data.status.gone.set(true),
                _ => {}
            })
            .param_changed(|_, data, id, param| {
                let Some(param) = param else { return };
                if id != ParamType::Format.as_raw() {
                    return;
                }
                let mut info = AudioInfoRaw::new();
                if info.parse(param).is_ok() && info.channels() > 0 && info.rate() > 0 {
                    data.status.channels.set(info.channels());
                    data.status.rate.set(info.rate());
                    data.window = (info.rate() / FRAMES_PER_SECOND).max(1);
                    data.acc = LevelAccumulator::new(info.channels() as usize);
                }
            })
            .process(|stream, data| {
                let Some(mut buffer) = stream.dequeue_buffer() else { return };
                let Some(d) = buffer.datas_mut().first_mut() else { return };
                let (offset, size) = {
                    let chunk = d.chunk();
                    (chunk.offset() as usize, chunk.size() as usize)
                };
                if data.status.channels.get() == 0 {
                    return;
                }
                data.status.audio.set(true);
                if let Some(bytes) = d.data() {
                    let end = offset.saturating_add(size).min(bytes.len());
                    data.acc.push_f32le_bytes(&bytes[offset.min(end)..end]);
                }
                if data.acc.frames() >= data.window {
                    let frame = data.acc.finish(&data.target, false);
                    (data.sink)(AudioEvent::Level(frame));
                }
            })
            .register()
            .map_err(|e| tr(format!("Mess-Stream konnte nicht eingerichtet werden ({e})"), format!("Could not set up the meter stream ({e})")))?;

        // 32-bit float; rate and channel count follow the input.
        let mut format = AudioInfoRaw::new();
        format.set_format(AudioFormat::F32LE);
        let object = Object {
            type_: SpaTypes::ObjectParamFormat.as_raw(),
            id: ParamType::EnumFormat.as_raw(),
            properties: format.into(),
        };
        let bytes = PodSerializer::serialize(Cursor::new(Vec::new()), &Value::Object(object))
            .map_err(|e| tr(format!("Format konnte nicht beschrieben werden ({e:?})"), format!("Could not describe the format ({e:?})")))?
            .0
            .into_inner();
        let pod = Pod::from_bytes(&bytes).ok_or_else(|| tr("Ungültige Formatbeschreibung", "Invalid format description"))?;
        stream
            .connect(
                Direction::Input,
                None,
                StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS,
                &mut [pod],
            )
            .map_err(|e| tr(format!("Mess-Stream konnte nicht verbunden werden ({e})"), format!("Could not connect the meter stream ({e})")))?;

        Ok(Self { target: target.to_string(), stream, _listener: listener, status, started: Instant::now(), running: false })
    }

    pub fn target(&self) -> &str {
        &self.target
    }

    /// Current state; `Started` is returned once, when audio first arrives.
    pub fn health(&mut self) -> Health {
        if let Some(message) = self.status.error.borrow_mut().take() {
            return Health::Failed(message);
        }
        if self.status.gone.get() {
            return Health::Gone;
        }
        if self.status.audio.get() {
            if self.running {
                return Health::Running;
            }
            self.running = true;
            return Health::Started { channels: self.status.channels.get(), rate: self.status.rate.get() };
        }
        if self.started.elapsed() > START_TIMEOUT {
            return Health::Failed(tr("Vom Eingang kam kein Ton an", "No sound came from the input").into());
        }
        Health::Starting
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        let _ = self.stream.disconnect();
    }
}
