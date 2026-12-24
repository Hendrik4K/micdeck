//! PipeWire side of MicDeck: which audio inputs exist, which is the default,
//! whether the DJI input is muted, and a level meter on demand.
//!
//! Runs its own PipeWire main loop on a background thread and reconnects if
//! PipeWire restarts. MicDeck observes here; the one exception is muting the
//! DJI input when the user presses its mute button. It never changes the
//! default device, volumes or links.
#![cfg(target_os = "linux")]

mod jacks;
mod meter;
mod mictest;
mod props;
mod retry;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use micdeck_core::lang::tr;
use micdeck_core::{AudioEvent, AudioGraph, AudioService, AudioSource, MeterState, DJI_VENDOR_ID};
use pipewire as pw;
use pw::spa::param::ParamType;
use pw::types::ObjectType;

use meter::{Health, Meter};
use props::{DeviceProps, NodeProps};
use retry::{Backoff, Reasons};

/// Receives everything the monitor observes. Called from the PipeWire thread.
pub type Sink = Arc<dyn Fn(AudioEvent) + Send + Sync>;

/// Reconnect delays while PipeWire is unreachable: 2 s, doubling up to 30 s.
const RECONNECT_DELAY: Duration = Duration::from_secs(2);
const RECONNECT_MAX: Duration = Duration::from_secs(30);
const EPIPE: i32 = 32;
const ENOENT: i32 = 2;
/// Meter restart delays after a failure: 5 s, doubling up to 60 s.
const METER_RETRY_DELAY: Duration = Duration::from_secs(5);
const METER_RETRY_MAX: Duration = Duration::from_secs(60);
/// Give PipeWire a moment to describe all objects before the first report.
const FIRST_REPORT_DELAY: Duration = Duration::from_millis(300);
/// How often the jack detection of analog inputs is read.
const JACK_POLL: Duration = Duration::from_secs(10);

enum Command {
    Meter(Option<String>),
    Mute { node_name: String, mute: bool },
    MicTest { node_name: String },
    MicTestStop,
    RefreshTexts,
    Quit,
}

/// Handle to the PipeWire thread; dropping it stops the thread.
pub struct AudioMonitor {
    tx: pw::channel::Sender<Command>,
    /// Set on drop; ends the thread also while PipeWire is unreachable.
    quit: Arc<AtomicBool>,
    thread: std::thread::Thread,
}

impl AudioMonitor {
    /// Measure levels on the input with this `node.name`, or stop measuring.
    pub fn set_meter(&self, target: Option<String>) {
        let _ = self.tx.send(Command::Meter(target));
    }

    /// Mute or unmute the input with this `node.name` – the only change
    /// MicDeck ever makes to PipeWire, and only when the user asks for it.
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

    /// Report the audio graph again, so texts made here (e.g. "A program")
    /// follow a language switch.
    pub fn refresh_texts(&self) {
        let _ = self.tx.send(Command::RefreshTexts);
    }
}

impl Drop for AudioMonitor {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::Release);
        self.thread.unpark();
        let _ = self.tx.send(Command::Quit);
    }
}

/// Start the PipeWire thread. Events go to `sink`.
pub fn spawn(sink: Sink) -> AudioMonitor {
    let (tx, rx) = pw::channel::channel();
    let quit = Arc::new(AtomicBool::new(false));
    let handle = std::thread::Builder::new()
        .name("pipewire".into())
        .spawn({
            let quit = quit.clone();
            move || run(rx, sink, &quit)
        })
        .expect("failed to start PipeWire thread");
    AudioMonitor { tx, quit, thread: handle.thread().clone() }
}

enum End {
    Quit,
    Lost(String),
}

fn run(mut rx: pw::channel::Receiver<Command>, sink: Sink, quit: &AtomicBool) {
    pw::init();
    let mut meter_wanted = None;
    let mut backoff = Backoff::new(RECONNECT_DELAY, RECONNECT_MAX);
    let mut reasons = Reasons::default();
    while !quit.load(Ordering::Acquire) {
        let (back, end, connected) = session(rx, &sink, &mut meter_wanted);
        rx = back;
        if connected {
            backoff.reset();
            reasons.reset();
        }
        match end {
            End::Quit => return,
            End::Lost(reason) => {
                let delay = backoff.next_delay();
                // Warn and tell the app once per reason; repeats only go to debug.
                if reasons.is_new(&reason) {
                    log::warn!("PipeWire unavailable: {reason} (retrying, at most every {}s)", RECONNECT_MAX.as_secs());
                    sink(AudioEvent::Service(AudioService::Unavailable { reason }));
                } else {
                    log::debug!("PipeWire still unavailable: {reason}; next try in {}s", delay.as_secs());
                }
                if !wait_unless_quit(quit, delay) {
                    return;
                }
            }
        }
    }
}

/// Sleep for `delay`; returns `false` early if MicDeck quits meanwhile.
fn wait_unless_quit(quit: &AtomicBool, delay: Duration) -> bool {
    let deadline = Instant::now() + delay;
    loop {
        if quit.load(Ordering::Acquire) {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        // Woken early by `AudioMonitor::drop`.
        std::thread::park_timeout(deadline - now);
    }
}

/// One connection to PipeWire, until it is lost or MicDeck quits. The flag
/// tells whether the connection was established at all.
fn session(
    rx: pw::channel::Receiver<Command>,
    sink: &Sink,
    meter_wanted: &mut Option<String>,
) -> (pw::channel::Receiver<Command>, End, bool) {
    let mainloop = match pw::main_loop::MainLoopRc::new(None) {
        Ok(m) => m,
        Err(e) => return (rx, End::Lost(tr(format!("PipeWire-Schleife nicht verfügbar ({e})"), format!("PipeWire loop not available ({e})"))), false),
    };
    let context = match pw::context::ContextRc::new(&mainloop, None) {
        Ok(c) => c,
        Err(e) => return (rx, End::Lost(tr(format!("PipeWire-Kontext nicht verfügbar ({e})"), format!("PipeWire context not available ({e})"))), false),
    };
    let core = match context.connect_rc(None) {
        Ok(c) => c,
        Err(_) => return (rx, End::Lost(tr("Keine Verbindung zum PipeWire-Dienst", "No connection to the PipeWire service").into()), false),
    };
    let registry = match core.get_registry_rc() {
        Ok(r) => r,
        Err(e) => return (rx, End::Lost(tr(format!("PipeWire-Registry nicht verfügbar ({e})"), format!("PipeWire registry not available ({e})"))), false),
    };
    log::info!("connected to PipeWire");

    let shared = Rc::new(RefCell::new(Shared::new(sink.clone(), meter_wanted.clone())));
    let end: Rc<RefCell<Option<End>>> = Rc::new(RefCell::new(None));

    let _core_listener = core
        .add_listener_local()
        .error({
            let mainloop = mainloop.downgrade();
            let end = end.clone();
            move |id, _seq, res, message| {
                // A lost connection is reported on the core (object 0) as
                // -EPIPE. Other core errors, such as "unknown resource" for an
                // object that was just removed on unplug, are harmless.
                let lost = id == 0 && res == -EPIPE;
                if lost || res != -ENOENT {
                    log::warn!("PipeWire error on object {id} ({res}): {message}");
                } else {
                    log::debug!("PipeWire error on object {id} ({res}): {message}");
                }
                if lost {
                    end.borrow_mut()
                        .get_or_insert(End::Lost(tr(
                            format!("Verbindung zu PipeWire unterbrochen ({message})"),
                            format!("Connection to PipeWire interrupted ({message})"),
                        )));
                    if let Some(mainloop) = mainloop.upgrade() {
                        mainloop.quit();
                    }
                }
            }
        })
        .register();

    let _registry_listener = registry
        .add_listener_local()
        .global({
            let shared = shared.clone();
            let registry = registry.downgrade();
            move |object| {
                if let Some(registry) = registry.upgrade() {
                    Shared::on_global(&shared, &registry, object);
                }
            }
        })
        .global_remove({
            let shared = shared.clone();
            move |id| shared.borrow_mut().on_remove(id)
        })
        .register();

    let attached = rx.attach(mainloop.loop_(), {
        let shared = shared.clone();
        let mainloop = mainloop.downgrade();
        let end = end.clone();
        move |command| match command {
            Command::Meter(target) => shared.borrow_mut().meter_wanted = target,
            Command::Mute { node_name, mute } => shared.borrow().set_mute(&node_name, mute),
            Command::MicTest { node_name } => shared.borrow_mut().mic_test_wanted = Some(node_name),
            Command::MicTestStop => {
                let mut s = shared.borrow_mut();
                s.mic_test_wanted = None;
                s.mic_test = None;
            }
            Command::RefreshTexts => {
                let mut s = shared.borrow_mut();
                s.reported = None;
                s.dirty = true;
            }
            Command::Quit => {
                end.borrow_mut().replace(End::Quit);
                if let Some(mainloop) = mainloop.upgrade() {
                    mainloop.quit();
                }
            }
        }
    });

    let timer = mainloop.loop_().add_timer({
        let shared = shared.clone();
        let core = core.clone();
        move |_| Shared::tick(&shared, &core)
    });
    let _ = timer.update_timer(Some(Duration::from_millis(50)), Some(Duration::from_millis(100)));

    mainloop.run();

    *meter_wanted = shared.borrow().meter_wanted.clone();
    // Tear down streams and proxies while the connection still exists.
    shared.borrow_mut().shutdown();
    drop(timer);
    let rx = attached.deattach();
    let end = end.borrow_mut().take().unwrap_or_else(|| End::Lost(tr("PipeWire-Verbindung beendet", "PipeWire connection ended").into()));
    (rx, end, true)
}

struct DeviceEntry {
    _proxy: pw::device::Device,
    _listener: pw::device::DeviceListener,
    props: DeviceProps,
}

struct NodeEntry {
    _proxy: pw::node::Node,
    _listener: pw::node::NodeListener,
    props: NodeProps,
}

struct MetadataEntry {
    id: u32,
    _proxy: pw::metadata::Metadata,
    _listener: pw::metadata::MetadataListener,
}

struct Shared {
    sink: Sink,
    started: Instant,
    devices: HashMap<u32, DeviceEntry>,
    nodes: HashMap<u32, NodeEntry>,
    /// Other programs' recording streams: node id → program name, if known.
    capture_streams: HashMap<u32, Option<String>>,
    /// Links: link id → (output node, input node).
    links: HashMap<u32, (u32, u32)>,
    metadata: Option<MetadataEntry>,
    default_source: Option<String>,
    configured_default_source: Option<String>,
    dirty: bool,
    reported: Option<AudioGraph>,
    meter_wanted: Option<String>,
    meter: Option<Meter>,
    meter_retry: MeterRetry,
    mic_test_wanted: Option<String>,
    mic_test: Option<mictest::MicSession>,
    /// Jack detection per card (see `jacks`).
    jacks: HashMap<String, jacks::CardJacks>,
    jack_poll: JackPoll,
}

/// Restart state of the level meter after failures.
struct MeterRetry {
    /// The input this state belongs to; another input starts fresh.
    target: Option<String>,
    backoff: Backoff,
    reasons: Reasons,
    at: Option<Instant>,
    /// The app was last told `MeterState::Failed`.
    showing_failure: bool,
}

impl MeterRetry {
    fn new() -> Self {
        Self {
            target: None,
            backoff: Backoff::new(METER_RETRY_DELAY, METER_RETRY_MAX),
            reasons: Reasons::default(),
            at: None,
            showing_failure: false,
        }
    }
}

/// Reading jack detection off the PipeWire thread.
#[derive(Default)]
struct JackPoll {
    /// A read running on a helper thread.
    pending: Option<mpsc::Receiver<HashMap<String, jacks::CardJacks>>>,
    last: Option<Instant>,
    /// What the last read was for: (cards, DJI input present).
    key: Option<(Vec<String>, bool)>,
}

impl Shared {
    fn new(sink: Sink, meter_wanted: Option<String>) -> Self {
        Self {
            sink,
            started: Instant::now(),
            devices: HashMap::new(),
            nodes: HashMap::new(),
            capture_streams: HashMap::new(),
            links: HashMap::new(),
            metadata: None,
            default_source: None,
            configured_default_source: None,
            dirty: true,
            reported: None,
            meter_wanted,
            meter: None,
            meter_retry: MeterRetry::new(),
            mic_test_wanted: None,
            mic_test: None,
            jacks: HashMap::new(),
            jack_poll: JackPoll::default(),
        }
    }

    fn on_global(
        this: &Rc<RefCell<Self>>,
        registry: &pw::registry::RegistryRc,
        object: &pw::registry::GlobalObject<&pw::spa::utils::dict::DictRef>,
    ) {
        let props = object.props;
        let class = props.and_then(|p| p.get("media.class"));
        let id = object.id;
        match object.type_ {
            ObjectType::Device if class == Some("Audio/Device") => {
                let Ok(device) = registry.bind::<pw::device::Device, _>(object) else { return };
                let weak = Rc::downgrade(this);
                let listener = device
                    .add_listener_local()
                    .info(move |info| {
                        let Some(shared) = weak.upgrade() else { return };
                        let mut s = shared.borrow_mut();
                        // Later updates that only change params carry incomplete
                        // props; reading them would wipe the USB IDs.
                        let props_changed = info.change_mask().contains(pw::device::DeviceChangeMask::PROPS);
                        if let (true, Some(entry), Some(p)) = (props_changed, s.devices.get_mut(&id), info.props()) {
                            entry.props = props::device_props(|k| p.get(k));
                        }
                        log::debug!(
                            "device {id} info: change mask {:?}, {:?}",
                            info.change_mask(),
                            s.devices.get(&id).map(|e| &e.props),
                        );
                        s.dirty = true;
                    })
                    .register();
                this.borrow_mut().devices.insert(
                    id,
                    DeviceEntry { _proxy: device, _listener: listener, props: DeviceProps::default() },
                );
            }
            ObjectType::Node if class.is_some_and(|c| c.starts_with("Audio/Source")) => {
                let Ok(node) = registry.bind::<pw::node::Node, _>(object) else { return };
                let info_weak = Rc::downgrade(this);
                let param_weak = Rc::downgrade(this);
                let listener = node
                    .add_listener_local()
                    .info(move |info| {
                        let Some(shared) = info_weak.upgrade() else { return };
                        let mut s = shared.borrow_mut();
                        if let Some(entry) = s.nodes.get_mut(&id) {
                            if let Some(p) = info.props() {
                                props::apply_node_props(&mut entry.props, |k| p.get(k));
                            }
                            entry.props.state = Some(props::node_state(&info.state()));
                        }
                        s.dirty = true;
                    })
                    .param(move |_seq, param_type, _index, _next, param| {
                        if param_type != ParamType::Props {
                            return;
                        }
                        let Some(pod) = param else { return };
                        let (muted, volume) = props::mute_and_volume(pod.as_bytes());
                        let Some(shared) = param_weak.upgrade() else { return };
                        let mut s = shared.borrow_mut();
                        if let Some(entry) = s.nodes.get_mut(&id) {
                            // A node can report several Props objects; keep known values.
                            entry.props.muted = muted.or(entry.props.muted);
                            entry.props.volume = volume.or(entry.props.volume);
                        }
                        s.dirty = true;
                    })
                    .register();
                node.subscribe_params(&[ParamType::Props]);
                let mut initial = NodeProps::default();
                if let Some(p) = props {
                    props::apply_node_props(&mut initial, |k| p.get(k));
                }
                this.borrow_mut()
                    .nodes
                    .insert(id, NodeEntry { _proxy: node, _listener: listener, props: initial });
            }
            ObjectType::Node if class == Some("Stream/Input/Audio") => {
                let get = |k: &str| props.and_then(|p| p.get(k));
                // MicDeck's own meter and test, and level monitors of mixers, don't count.
                let own = get("node.name").is_some_and(|n| n.starts_with("micdeck"));
                if own || get("stream.monitor") == Some("true") {
                    return;
                }
                let name = get("application.name").or(get("node.name")).map(str::to_string);
                let mut s = this.borrow_mut();
                s.capture_streams.insert(id, name);
                s.dirty = true;
            }
            ObjectType::Link => {
                let node = |k: &str| props.and_then(|p| p.get(k)).and_then(|v| v.parse::<u32>().ok());
                if let (Some(out), Some(input)) = (node("link.output.node"), node("link.input.node")) {
                    let mut s = this.borrow_mut();
                    s.links.insert(id, (out, input));
                    s.dirty = true;
                }
            }
            ObjectType::Metadata if props.and_then(|p| p.get("metadata.name")) == Some("default") => {
                let Ok(metadata) = registry.bind::<pw::metadata::Metadata, _>(object) else { return };
                let weak = Rc::downgrade(this);
                let listener = metadata
                    .add_listener_local()
                    .property(move |subject, key, _type, value| {
                        if subject != 0 {
                            return 0;
                        }
                        let Some(shared) = weak.upgrade() else { return 0 };
                        let mut s = shared.borrow_mut();
                        let parsed = value.and_then(props::default_node_name);
                        match key {
                            Some("default.audio.source") => s.default_source = parsed,
                            Some("default.configured.audio.source") => s.configured_default_source = parsed,
                            // No key: everything was cleared.
                            None => {
                                s.default_source = None;
                                s.configured_default_source = None;
                            }
                            Some(_) => return 0,
                        }
                        s.dirty = true;
                        0
                    })
                    .register();
                this.borrow_mut().metadata = Some(MetadataEntry { id, _proxy: metadata, _listener: listener });
            }
            _ => {}
        }
    }

    /// Mute through WirePlumber, like the desktop's sound settings do: that
    /// path sets the device route, which on the DJI receiver flips its own
    /// USB mute switch. Setting the node's `Props` directly would only mute
    /// in software (checked on real hardware).
    fn set_mute(&self, node_name: &str, mute: bool) {
        let Some(&id) = self.nodes.iter().find(|(_, n)| n.props.node_name.as_deref() == Some(node_name)).map(|(id, _)| id)
        else {
            log::warn!("cannot mute {node_name}: input not found");
            return;
        };
        log::info!("{} {node_name}", if mute { "muting" } else { "unmuting" });
        std::thread::spawn(move || {
            let result = std::process::Command::new("wpctl")
                .args(["set-mute", &id.to_string(), if mute { "1" } else { "0" }])
                .status();
            match result {
                Ok(status) if status.success() => {}
                Ok(status) => log::warn!("wpctl set-mute failed: {status}"),
                Err(e) => log::warn!("wpctl not available: {e}"),
            }
        });
    }

    fn on_remove(&mut self, id: u32) {
        let removed = self.devices.remove(&id).is_some()
            || self.nodes.remove(&id).is_some()
            || self.capture_streams.remove(&id).is_some()
            || self.links.remove(&id).is_some();
        if self.metadata.as_ref().is_some_and(|m| m.id == id) {
            self.metadata = None;
            self.default_source = None;
            self.configured_default_source = None;
            self.dirty = true;
        }
        if removed {
            self.dirty = true;
        }
    }

    fn graph(&self) -> AudioGraph {
        let mut sources: Vec<AudioSource> = self
            .nodes
            .iter()
            .filter_map(|(&id, n)| {
                let p = &n.props;
                let device = p.device_id.and_then(|d| self.devices.get(&d)).map(|d| &d.props);
                Some(AudioSource {
                    id,
                    node_name: p.node_name.clone()?,
                    description: p.description.clone().or_else(|| p.node_name.clone())?,
                    usb_vendor_id: device.and_then(|d| d.usb_vendor_id),
                    usb_product_id: device.and_then(|d| d.usb_product_id),
                    alsa_card: p.alsa_card.or_else(|| device.and_then(|d| d.alsa_card)),
                    state: p.state,
                    muted: p.muted,
                    volume: p.volume,
                    channels: p.channels,
                    capture_apps: self.capture_apps(id),
                    jack_plugged: self.jack_plugged(p),
                })
            })
            // MicDeck's own meter is a stream, not a source, but be safe.
            .filter(|s| s.node_name != "micdeck-meter")
            .collect();
        sources.sort_by_key(|s| s.id);
        AudioGraph {
            sources,
            default_source: self.default_source.clone(),
            configured_default_source: self.configured_default_source.clone(),
        }
    }

    /// Whether a plug sits in the socket of this analog input, if known.
    fn jack_plugged(&self, p: &NodeProps) -> Option<bool> {
        let control = jacks::control_for(p.node_name.as_deref()?)?;
        let card = jacks::card_of(p.alsa_card, p.alsa_path.as_deref())?;
        self.jacks.get(&card)?.get(control).copied()
    }

    /// Keep the jack detection of every card with an analog input current.
    /// `amixer` runs on a helper thread; this only starts it and collects
    /// the result.
    fn read_jacks(&mut self) {
        if let Some(pending) = &self.jack_poll.pending {
            match pending.try_recv() {
                Ok(fresh) => {
                    self.jack_poll.pending = None;
                    self.set_jacks(fresh);
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => self.jack_poll.pending = None,
            }
        }
        if jacks::amixer_missing() {
            return;
        }
        let mut cards: Vec<String> = self
            .nodes
            .values()
            .filter(|n| n.props.node_name.as_deref().and_then(jacks::control_for).is_some())
            .filter_map(|n| jacks::card_of(n.props.alsa_card, n.props.alsa_path.as_deref()))
            .collect();
        cards.sort();
        cards.dedup();
        let key = (cards, self.dji_present());
        let changed = self.jack_poll.key.as_ref() != Some(&key);
        let since = self.jack_poll.last.map(|t| t.elapsed());
        match jacks::next_action(key.0.is_empty(), key.1, changed, since, JACK_POLL) {
            jacks::Action::Clear => self.set_jacks(HashMap::new()),
            jacks::Action::Wait => {}
            jacks::Action::Read => {
                self.jack_poll.pending = Some(jacks::read_in_background(key.0.clone()));
                self.jack_poll.last = Some(Instant::now());
            }
        }
        self.jack_poll.key = Some(key);
    }

    fn set_jacks(&mut self, fresh: HashMap<String, jacks::CardJacks>) {
        if fresh != self.jacks {
            self.jacks = fresh;
            self.dirty = true;
        }
    }

    /// An input of a DJI receiver on USB exists. The app only uses jack
    /// detection without one (jack mode), so it need not be read then.
    fn dji_present(&self) -> bool {
        self.nodes.values().any(|n| {
            n.props
                .device_id
                .and_then(|d| self.devices.get(&d))
                .is_some_and(|d| d.props.usb_vendor_id == Some(DJI_VENDOR_ID))
        })
    }

    /// Names of the other programs recording from source `id`.
    fn capture_apps(&self, id: u32) -> Vec<String> {
        let mut apps: Vec<String> = self
            .links
            .values()
            .filter(|(out, _)| *out == id)
            .filter_map(|(_, input)| self.capture_streams.get(input))
            .map(|name| name.clone().unwrap_or_else(|| tr("Ein Programm", "A program").into()))
            .collect();
        apps.sort();
        apps.dedup();
        apps
    }

    fn tick(this: &Rc<RefCell<Self>>, core: &pw::core::CoreRc) {
        let mut s = this.borrow_mut();
        s.read_jacks();
        if s.dirty && s.started.elapsed() >= FIRST_REPORT_DELAY {
            s.dirty = false;
            let graph = s.graph();
            if s.reported.as_ref() != Some(&graph) {
                log::debug!(
                    "audio inputs {:?}, default {:?}, devices {:?}",
                    graph
                        .sources
                        .iter()
                        .map(|s| (s.node_name.as_str(), s.usb_vendor_id, s.alsa_card))
                        .collect::<Vec<_>>(),
                    graph.default_source,
                    s.devices.iter().map(|(id, d)| (*id, &d.props)).collect::<Vec<_>>(),
                );
                (s.sink)(AudioEvent::Graph(graph.clone()));
                s.reported = Some(graph);
            }
        }
        s.reconcile_meter(core);
        s.run_mic_test(core);
    }

    fn run_mic_test(&mut self, core: &pw::core::CoreRc) {
        if let Some(target) = self.mic_test_wanted.take() {
            if self.mic_test.is_some() {
                log::info!("microphone test already running");
            } else {
                match mictest::MicSession::start(core, &target, self.sink.clone()) {
                    Ok(test) => {
                        log::info!("microphone test started on {target}");
                        self.mic_test = Some(test);
                    }
                    Err(message) => {
                        log::warn!("microphone test failed: {message}");
                        (self.sink)(AudioEvent::MicTest(micdeck_core::MicTestState::Failed { message }));
                    }
                }
            }
        }
        if let Some(test) = &mut self.mic_test
            && !test.poll(core)
        {
            self.mic_test = None;
        }
    }

    /// Start, stop or restart the meter so it matches what is wanted.
    fn reconcile_meter(&mut self, core: &pw::core::CoreRc) {
        let wanted = self.meter_wanted.clone();
        if self.meter_retry.target != wanted {
            // Another input (or none): its failures start fresh.
            self.meter_retry = MeterRetry::new();
            self.meter_retry.target = wanted.clone();
        }
        let available = wanted.as_ref().is_some_and(|name| {
            self.nodes.values().any(|n| n.props.node_name.as_deref() == Some(name.as_str()))
        });

        if let Some(meter) = &mut self.meter {
            if !available || wanted.as_deref() != Some(meter.target()) {
                self.meter = None;
                self.meter_report(MeterState::Off);
            } else {
                match meter.health() {
                    Health::Starting | Health::Running => {}
                    Health::Started { channels, rate } => {
                        let node_name = meter.target().to_string();
                        self.meter_retry.backoff.reset();
                        self.meter_retry.reasons.reset();
                        self.meter_report(MeterState::Running { node_name, channels, rate });
                    }
                    Health::Failed(message) => {
                        self.meter = None;
                        self.meter_failed(message);
                    }
                    Health::Gone => {
                        // Try again later, in case the input comes back.
                        self.meter = None;
                        self.meter_retry.at = Some(Instant::now() + self.meter_retry.backoff.next_delay());
                        self.meter_report(MeterState::Off);
                    }
                }
            }
        }

        if self.meter.is_some() || !available {
            return;
        }
        if self.meter_retry.at.is_some_and(|t| Instant::now() < t) {
            return;
        }
        let Some(target) = wanted else { return };
        match Meter::start(core, &target, self.sink.clone()) {
            Ok(meter) => {
                log::debug!("level meter starting on {target}");
                self.meter = Some(meter);
                self.meter_retry.at = None;
                // While retrying, the app keeps showing the failure until audio arrives.
                if !self.meter_retry.showing_failure {
                    self.meter_report(MeterState::Starting { node_name: target });
                }
            }
            Err(message) => self.meter_failed(message),
        }
    }

    /// Schedule a meter restart; warn and tell the app once per reason.
    fn meter_failed(&mut self, message: String) {
        let delay = self.meter_retry.backoff.next_delay();
        self.meter_retry.at = Some(Instant::now() + delay);
        let new = self.meter_retry.reasons.is_new(&message);
        if new {
            log::warn!("level meter failed: {message}");
        } else {
            log::debug!("level meter failed again: {message}; next try in {}s", delay.as_secs());
        }
        if new || !self.meter_retry.showing_failure {
            self.meter_report(MeterState::Failed { message });
        }
    }

    fn meter_report(&mut self, state: MeterState) {
        if let MeterState::Running { node_name, .. } = &state {
            log::info!("level meter running on {node_name}");
        }
        self.meter_retry.showing_failure = matches!(state, MeterState::Failed { .. });
        (self.sink)(AudioEvent::Meter(state));
    }

    fn shutdown(&mut self) {
        self.mic_test = None;
        self.meter = None;
        self.nodes.clear();
        self.devices.clear();
        self.metadata = None;
    }
}
