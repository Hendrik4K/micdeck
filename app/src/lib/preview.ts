// Browser-only preview for UI work (`pnpm dev` opened in a normal browser).
// Never used inside the app; every value here is fake and labelled as such.
// Pick a state with the URL hash: #ready (default), #no-tx, #unplugged, #no-permission,
// #charging (transmitter 1 in its case), #test (microphone test recording), #muted,
// #off (receiver switched off on USB), #low (microphone battery at half),
// #windows (no status from the transmitters, but sound), #windows-silent (no sound either),
// #jack (receiver on its 3.5 mm output, front and back socket plugged).
// `?gain=6` sets the receiver's dial (12, 6, 0, -6, -12); arrow up and down turn it.
// `?one`: transmitter 2 is not linked.
// `?testfails` ends the microphone test with its longest message.
// `?images=<url>` loads receiver.webp and transmitter.webp from there instead
// of the built-in pictures.

import type { Backend } from "./api";
import type { AppSettings, Check, SetupStep, DeviceImages, LevelFrame, SettingView, Snapshot, TransmitterView, WriteLogEntry } from "./types";
import { i18n, t } from "./i18n.svelte";

/** Turned with the arrow keys up and down. */
let previewGain = Number(new URLSearchParams(location.search).get("gain") ?? 0);

const NODE = "preview.dji-mic-mini.input";

type Spec = Omit<SettingView, "switch" | "value" | "locked" | "unsupported" | "fixed" | "pending"> & {
  locked: string | null;
  needsTx: boolean;
};

// Mirrors SPECS in crates/micdeck-core/src/device_settings.rs (preview only).
// A function, so the texts follow the language switch.
function specs(): Spec[] {
  const offOn = [{ value: "off", label: t("Aus", "Off") }, { value: "on", label: t("An", "On") }];
  return [
    { id: "noise-cancel-power", group: "receiver", label: t("Rauschminderung", "Noise reduction"),
      description: t("Filtert Umgebungsgeräusche heraus. Ein kurzer Druck auf die Sendertaste schaltet sie ebenfalls um.",
        "Filters out background noise. A short press of the transmitter button toggles it too."),
      options: offOn, locked: null, needsTx: false },
    { id: "noise-cancel", group: "receiver", label: t("Geräuschunterdrückung", "Noise suppression"),
      description: t("Einfach bewahrt die Klangtreue in ruhigen Räumen, Stark filtert mehr Lärm, etwa draußen.",
        "Basic keeps the sound natural in quiet rooms, Strong filters more noise, e.g. outdoors."),
      options: [{ value: "basic", label: t("Einfach", "Basic") }, { value: "strong", label: t("Stark", "Strong") }], locked: null, needsTx: false },
    { id: "stereo", group: "receiver", label: t("Audio-Kanal", "Audio channel"),
      description: t("Stereo legt Sender 1 auf links und Sender 2 auf rechts.", "Stereo puts transmitter 1 on the left and transmitter 2 on the right."),
      options: [{ value: "mono", label: "Mono" }, { value: "stereo", label: "Stereo" }], locked: null, needsTx: false },
    { id: "safety-track", group: "receiver", label: t("Backup-Aufnahme", "Safety track"),
      description: t("Nimmt eine zweite, leisere Spur als Reserve auf. Die Spuren trennst du später beim Schnitt.",
        "Records a second, quieter track as a backup. You split the tracks later when editing."),
      options: offOn, locked: null, needsTx: false },
    { id: "low-cut", group: "receiver", label: t("Hochpassfilter", "Low-cut filter"),
      description: t("Senkt tiefe Störgeräusche wie Wind, Trittschall und Brummen ab.", "Reduces low rumble such as wind, footsteps and hum."),
      options: offOn, locked: null, needsTx: true },
    { id: "clip-limiter", group: "receiver", label: t("Clipping-Kontrolle", "Clipping control"),
      description: t("Nimmt die Lautstärke automatisch zurück, bevor das Signal übersteuert.", "Turns the level down automatically before the signal clips."),
      options: offOn, locked: null, needsTx: false },
    { id: "auto-off-15m", group: "receiver", label: t("Automatische Abschaltung", "Auto power-off"),
      description: t("Schaltet den Empfänger aus, wenn er 15 Minuten ohne Verbindung und unbenutzt ist.",
        "Switches the receiver off after 15 minutes without a connection or use."),
      options: offOn, locked: null, needsTx: false },
    { id: "camera-power", group: "receiver", label: t("Empfänger An/Aus mit Kamera", "Receiver on/off with camera"),
      description: t("Schaltet den Empfänger zusammen mit der Kamera ein und aus.", "Switches the receiver on and off together with the camera."),
      options: offOn, locked: null, needsTx: false },
    { id: "plug-free", group: "receiver", label: t("Externer Lautsprecher ohne Stecker", "Plug-free external speaker"),
      description: t("Tonausgabe über den Adapter für Mobilgeräte am Erweiterungsanschluss.", "Sound output through the mobile adapter on the expansion port."),
      options: offOn,
      locked: t("Das Umschalten startet den Empfänger neu und unterbricht den Ton am PC. Bitte in der DJI-App ändern.",
        "Switching restarts the receiver and cuts the sound on the PC. Please change it in the DJI app."),
      needsTx: false },
    { id: "tx-auto-off-15m", group: "transmitter", label: t("Automatische Abschaltung", "Auto power-off"),
      description: t("Schaltet den Sender aus, wenn er 15 Minuten nicht verbunden ist, nicht aufnimmt und nicht bedient wird.",
        "Switches the transmitter off after 15 minutes without a connection, recording or use."),
      options: offOn, locked: null, needsTx: true },
    { id: "noise-cancel-button", group: "transmitter", label: t("Einschalttaste für Rauschminderung", "Noise reduction button"),
      description: t("Ein kurzer Druck auf die Sendertaste schaltet die Rauschminderung ein oder aus.",
        "A short press of the transmitter button switches noise reduction on or off."),
      options: offOn, locked: null, needsTx: true },
    { id: "mic-leds", group: "transmitter", label: t("Mikrofon-LED", "Microphone LED"),
      description: t("Statusleuchte am Sender.", "Status light on the transmitter."),
      options: offOn, locked: null, needsTx: true },
    { id: "voice-tone", group: "transmitter", label: t("Klangfarbe", "Voice tone"),
      description: t("Standard, voller oder heller Klang.", "Standard, rich or bright sound."),
      options: [{ value: "standard", label: "Standard" }, { value: "rich", label: t("Voll", "Rich") }, { value: "bright", label: t("Hell", "Bright") }],
      locked: t("Gibt es nur beim DJI Mic Mini 2.", "Only available on the DJI Mic Mini 2."), needsTx: true },
  ];
}

/** What the simulated receiver reports. */
const values: Record<string, string> = {
  "noise-cancel-power": "on", "noise-cancel": "basic", stereo: "mono", "safety-track": "off",
  "low-cut": "on", "clip-limiter": "on", "auto-off-15m": "on", "camera-power": "off", "plug-free": "off",
  "tx-auto-off-15m": "on", "noise-cancel-button": "on", "mic-leds": "on", "voice-tone": "standard",
};
const log: WriteLogEntry[] = [];
let pending: { id: string; value: string } | null = null;
let muted = false;
/** Preview of the microphone test: wait, record, play, over and over. */
let micTest: Snapshot["audio"]["micTest"] = { kind: "idle" };
let micTimer = 0;
const JACKS = [
  { nodeName: "alsa_input.klinke-vorne", label: "Front" },
  { nodeName: "alsa_input.preview.HiFi__Mic__source", label: "Back" },
];
let jackAt = 0;
let images: DeviceImages = { receiver: null, transmitter: null, leds: null };
let restartUntil = 0;
let setupOpen: SetupStep[] =
  typeof location !== "undefined" && new URLSearchParams(location.search).has("setup") ? ["usbRule", "panelApplet", "startMenu"] : [];
let appSettings: AppSettings = {
  dockDictation: true, dockMute: false, sideButtonMute: true, muteSound: true, muteSoundVolume: 50, duckOthers: true, duckAmount: 60, duckYields: false, autostart: false, autostartAvailable: true, language: i18n.lang,
};

function settingViews(kind: string): SettingView[] {
  const live = kind === "ready" || kind === "no-tx" || kind === "charging" || kind === "test" || kind === "muted" || kind === "low";
  return specs().map((spec) => {
    const value = !live || (spec.needsTx && kind === "no-tx") ? null : values[spec.id];
    let locked = spec.locked;
    if (!locked && kind === "unplugged") locked = t("Kein Empfänger angeschlossen.", "No receiver connected.");
    else if (!locked && !live) locked = t("Keine Statusdaten vom Empfänger.", "No status data from the receiver.");
    else if (!locked && value === null) locked = t("Erst einen Sender einschalten, dann lässt sich das einstellen.", "Switch on a transmitter first, then you can change this.");
    else if (!locked && spec.id === "noise-cancel" && values["noise-cancel-power"] === "off") locked = t("Erst die Rauschminderung einschalten.", "Switch on noise reduction first.");
    else if (!locked && spec.id === "safety-track" && values.stereo === "stereo") locked = t("Nur im Mono-Modus verfügbar.", "Only available in mono mode.");
    else if (!locked && spec.id === "stereo" && values["safety-track"] === "on") locked = t("Erst die Backup-Aufnahme ausschalten.", "Switch off the safety track first.");
    return {
      id: spec.id, group: spec.group, label: spec.label, description: spec.description, options: spec.options,
      switch: spec.options.length === 2 && spec.options[0].value === "off" && spec.options[1].value === "on",
      value, locked, unsupported: spec.locked !== null,
      fixed: spec.id === "stereo" && kind === "no-tx" && values.stereo === "mono",
      pending: pending?.id === spec.id ? pending.value : null,
    };
  });
}

function checks(kind: string): Check[] {
  const c = (id: Check["id"], level: Check["level"], label: string, value: string, hint: string | null = null): Check =>
    ({ id, level, label, value, hint });
  if (kind === "jack") {
    return [
      c("usb", "ok", t("Empfänger (USB)", "Receiver (USB)"), t(`Über Klinke · ${JACKS[jackAt].label}`, `Via jack · ${JACKS[jackAt].label}`), t("Akku, Statuslämpchen und Geräteeinstellungen gibt es nur über USB-C.", "Battery, status lights and device settings are only available over USB-C.")),
      c("radio", "inactive", t("Funkverbindung", "Radio link"), t("Nur über USB-C", "Only over USB-C")),
      c("audioInput", "ok", t("Audioeingang", "Audio input"), t(`„Klinke ${JACKS[jackAt].label}“`, `"Jack ${JACKS[jackAt].label}"`)),
      c("mute", "ok", t("Lautstärke", "Volume"), t("100\u00a0% · nicht stumm", "100\u00a0% · not muted")),
      c("defaultInput", "ok", t("Standard-Mikrofon", "Default microphone"), t("Ist Standard-Mikrofon", "Is the default microphone")),
      c("signal", "ok", t("Ton kommt an", "Sound arrives"), t("Normale Sprechlautstärke · Ø\u00a0−30\u00a0dB", "Normal speaking level · avg\u00a0−30\u00a0dB")),
    ];
  }
  if (kind === "off") {
    return [
      c("usb", "warn", t("Empfänger (USB)", "Receiver (USB)"), t("Ausgeschaltet", "Switched off"), t("Taste am Empfänger kurz gedrückt halten, bis er sucht.", "Hold the receiver button briefly until it starts searching.")),
      c("radio", "inactive", t("Funkverbindung", "Radio link"), t("Empfänger aus", "Receiver off")),
      c("audioInput", "error", t("Audioeingang", "Audio input"), t("Empfänger ist aus", "Receiver is off")),
      c("mute", "inactive", t("Lautstärke", "Volume"), "–"),
      c("defaultInput", "inactive", t("Standard-Mikrofon", "Default microphone"), "–"),
      c("signal", "inactive", t("Ton kommt an", "Sound arrives"), "–"),
    ];
  }
  if (kind === "unplugged") {
    return [
      c("usb", "error", t("Empfänger (USB)", "Receiver (USB)"), t("Nicht angeschlossen", "Not connected"), t("Empfänger mit einem USB-C-Datenkabel an den PC anschließen.", "Connect the receiver to the PC with a USB-C data cable.")),
      c("radio", "inactive", t("Funkverbindung", "Radio link"), "–"),
      c("audioInput", "inactive", t("Audioeingang", "Audio input"), "–"),
      c("mute", "inactive", t("Lautstärke", "Volume"), "–"),
      c("defaultInput", "inactive", t("Standard-Mikrofon", "Default microphone"), "–"),
      c("signal", "inactive", t("Ton kommt an", "Sound arrives"), "–"),
    ];
  }
  return [
    c("usb", "ok", t("Empfänger (USB)", "Receiver (USB)"), t("DJI Mic Mini angeschlossen", "DJI Mic Mini connected")),
    kind === "no-tx"
      ? c("radio", "warn", t("Funkverbindung", "Radio link"), t("Kein Sender verbunden", "No transmitter connected"), t("Sender einschalten und Kopplung prüfen.", "Switch on a transmitter and check the pairing."))
      : kind === "no-permission"
        ? c("radio", "warn", t("Funkverbindung", "Radio link"), t("Keine Berechtigung für Statusdaten", "No permission for status data"), t("Einmalig eine udev-Regel einrichten.", "Set up a udev rule once."))
        : c("radio", "ok", t("Funkverbindung", "Radio link"), t("Beide Sender verbunden", "Both transmitters connected")),
    c("audioInput", "ok", t("Audioeingang", "Audio input"), t("„DJI Mic Mini (Vorschau)“", '"DJI Mic Mini (preview)"')),
    c("mute", "ok", t("Lautstärke", "Volume"), t("100\u00a0% · nicht stumm", "100\u00a0% · not muted")),
    c("defaultInput", "ok", t("Standard-Mikrofon", "Default microphone"), t("Ist Standard-Mikrofon", "Is the default microphone")),
    kind === "no-tx"
      ? c("signal", "warn", t("Ton kommt an", "Sound arrives"), t("Nur Stille", "Only silence"), t("Es ist kein Sender verbunden.", "No transmitter is connected."))
      : c("signal", "ok", t("Ton kommt an", "Sound arrives"), t("Normale Sprechlautstärke · Ø\u00a0−30\u00a0dB", "Normal speaking level · avg\u00a0−30\u00a0dB")),
  ];
}

function jackSnapshot(): Snapshot {
  const base = snapshot("unplugged");
  const j = JACKS[jackAt];
  const source = {
    id: 7, nodeName: j.nodeName, description: t(`Klinke ${j.label}`, `Jack ${j.label}`), usbVendorId: null, usbProductId: null,
    alsaCard: 4, state: "running" as const, muted, volume: 1, channels: 2, captureApps: [], jackPlugged: true,
  };
  const ref = { nodeName: j.nodeName, description: source.description, isDji: true };
  return {
    ...base,
    connection: "jack",
    jack: { nodeName: j.nodeName, label: j.label, options: JACKS },
    verdict: { level: "ok", title: t("Einsatzbereit", "Ready"), detail: t(`Über Klinke (${j.label}) · Ton ohne Gerätedaten`, `Via jack (${j.label}) · sound without device data`) },
    checks: checks("jack"),
    audio: {
      ...base.audio,
      source,
      defaultInput: ref,
      inputs: [ref],
      signal: { status: "present", peakDbfs: -14, loudnessDbfs: -30, loudness: t("Normale Sprechlautstärke", "Normal speaking level"), silentForMs: null, clippedRecently: false },
    },
    meter: { kind: "running", nodeName: j.nodeName, channels: 2, rate: 48000 },
  };
}

function snapshot(kind: string): Snapshot {
  if (kind === "jack") return jackSnapshot();
  if (Date.now() < restartUntil) {
    const s = snapshotOf(kind);
    return { ...s, restarting: true, verdict: { level: "pending", title: t("Startet neu …", "Restarting …"), detail: t("Der Empfänger startet neu – das Mikrofon verbindet sich gleich wieder.", "The receiver is restarting – the microphone will reconnect shortly.") } };
  }
  return snapshotOf(kind);
}

function snapshotOf(kind: string): Snapshot {
  const tx = (unit: number, gauge: number): TransmitterView => ({
    unit,
    connected: kind.startsWith("windows") || kind === "no-permission" || kind === "unplugged" || kind === "off" ? null : kind !== "no-tx" && !(unit === 2 && new URLSearchParams(location.search).has("one")),
    name: kind === "no-tx" || kind === "no-permission" ? null : "DJI Mic Mini",
    serial: null,
    firmware: kind === "no-tx" ? null : "02.03.17.00",
    battery: kind === "no-tx" || kind === "no-permission" || kind === "off"
      ? null
      : { gauge, bars: 7 - gauge, label: gauge <= 2 ? t("hoch", "high") : t("mittel", "medium"), charging: kind === "charging" && unit === 1, low: false, critical: false },
    charging: kind === "charging" && unit === 1 ? true : null,
    radioLevel: kind === "no-tx" ? null : 0x30,
  });
  const verdict =
    kind === "unplugged"
      ? { level: "error" as const, title: t("Nicht verbunden", "Not connected"), detail: t("Kein DJI-Empfänger am USB gefunden.", "No DJI receiver found on USB.") }
      : kind === "off"
        ? { level: "error" as const, title: t("Empfänger ist aus", "Receiver is off"), detail: t("Taste am Empfänger kurz gedrückt halten, bis er sucht.", "Hold the receiver button briefly until it starts searching.") }
      : kind === "no-tx"
        ? { level: "warn" as const, title: t("Verbunden – kein Sender aktiv", "Connected – no transmitter active"), detail: t("Der Empfänger ist bereit, aber kein Sender ist eingeschaltet.", "The receiver is ready, but no transmitter is switched on.") }
        : { level: "ok" as const, title: t("Einsatzbereit", "Ready"), detail: t("DJI Mic Mini · Beide Sender verbunden · Ton kommt an", "DJI Mic Mini · Both transmitters connected · Sound arrives") };
  const present = kind !== "unplugged" && kind !== "off";
  return {
    simulated: true,
    demoLabel: t("Browser-Vorschau", "Browser preview"),
    connection: kind === "unplugged" ? "none" : "usb",
    restarting: false,
    jack: null,
    verdict,
    checks: checks(kind),
    receiver: kind !== "unplugged"
      ? {
          key: "preview",
          name: "DJI Mic Mini",
          usbId: "2ca3:4011",
          serial: null,
          firmware: kind === "no-permission" ? null : "02.03.17.00",
          protocolVersion: kind === "no-permission" ? null : 2,
          link: kind.startsWith("windows") ? { kind: "noDriver" } : kind === "no-permission" ? { kind: "permissionDenied" } : { kind: "open" },
          telemetryLive: kind !== "no-permission",
          gainDialDb: kind === "no-permission" ? null : previewGain,
          settings: {},
          alsaCards: [5],
          switchedOff: kind === "off",
        }
      : null,
    otherReceivers: 0,
    transmitters: [tx(1, kind === "low" ? 4 : 2), tx(2, 4)],
    audio: {
      service: { kind: "available" },
      source: present
        ? {
            id: 1, nodeName: NODE, description: t("DJI Mic Mini (Vorschau)", "DJI Mic Mini (preview)"), usbVendorId: 0x2ca3, usbProductId: 0x4011,
            alsaCard: 5, state: "running", muted: muted || kind === "muted", volume: 1, channels: 2, captureApps: kind === "windows-silent" ? [] : ["Firefox"],
            jackPlugged: null,
          }
        : null,
      defaultInput: present ? { nodeName: NODE, description: t("DJI Mic Mini (Vorschau)", "DJI Mic Mini (preview)"), isDji: true } : null,
      defaultConfigured: true,
      inputs: present ? [{ nodeName: NODE, description: t("DJI Mic Mini (Vorschau)", "DJI Mic Mini (preview)"), isDji: true }] : [],
      signal: {
        status: !present ? "unknown" : kind === "no-tx" || kind === "windows-silent" || kind === "muted" || muted ? "silent" : "present",
        peakDbfs: present ? -14 : null,
        loudnessDbfs: present ? -30 : null,
        loudness: present ? t("Normale Sprechlautstärke", "Normal speaking level") : null,
        loudnessClass: present ? "speech" : null,
        silentForMs: null,
        clippedRecently: false,
      },
      micTest: kind === "test" ? { kind: "recording", maxMs: 15000 } : micTest,
    },
    meter: present ? { kind: "running", nodeName: NODE, channels: 2, rate: 48000 } : { kind: "off" },
    usbWatchError: null,
    deviceSettings: settingViews(kind),
    deviceLog: [...log],
  };
}

function level(t: number, silent: boolean): LevelFrame {
  const ch = [0, 1].map((c) => {
    const syllable = Math.floor(t / 180) + c * 7;
    const speaking = (syllable * 2654435761) % 5 !== 0;
    const env = Math.sin(((t % 180) / 180) * Math.PI);
    const amp = 0.0015 + (speaking ? (0.1 + ((syllable * 40503) % 100) / 400) * env : 0);
    return 20 * Math.log10(amp);
  });
  return {
    nodeName: NODE,
    peakDbfs: silent ? [-120, -120] : ch,
    rmsDbfs: silent ? [-120, -120] : ch.map((p) => p - 9),
    clipped: false,
    digitalSilence: silent,
    frames: 1600,
    simulated: true,
  };
}

export function previewBackend(): Backend {
  const kind = () => location.hash.slice(1) || "ready";
  const listeners = new Set<() => void>();
  const changed = () => listeners.forEach((l) => l());
  window.addEventListener("keydown", (e) => {
    const turn = { ArrowUp: 6, ArrowDown: -6 }[e.key];
    if (!turn) return;
    previewGain = Math.max(-12, Math.min(12, previewGain + turn));
    changed();
  });
  const label = (id: string, v: string | undefined) =>
    specs().find((s) => s.id === id)?.options.find((o) => o.value === v)?.label ?? v ?? null;
  return {
    initial: async () => snapshot(kind()),
    onSnapshot: async (cb) => {
      const handler = () => cb(snapshot(kind()));
      listeners.add(handler);
      window.addEventListener("hashchange", handler);
      return () => {
        listeners.delete(handler);
        window.removeEventListener("hashchange", handler);
      };
    },
    onLevel: async (cb) => {
      const start = performance.now();
      const timer = window.setInterval(() => {
        if (kind() !== "unplugged") cb(level(performance.now() - start, kind() === "no-tx" || kind() === "windows-silent" || kind() === "muted" || muted));
      }, 33);
      return () => window.clearInterval(timer);
    },
    setMeterWanted: async () => {},
    onRest: async () => () => {},
    fitHeight: async () => {},
    holdPage: async () => {},
    glideHeight: async () => {},
    followHeight: async () => {},
    setWindowSize: async () => {},
    setMuted: async (m) => {
      muted = m;
      changed();
    },
    restartReceiver: async () => {
      restartUntil = Date.now() + 6000;
      changed();
      window.setTimeout(changed, 6100);
    },
    setJackInput: async (nodeName) => {
      jackAt = Math.max(0, JACKS.findIndex((j) => j.nodeName === nodeName));
      changed();
    },
    startMicTest: async () => {
      const go = (next: typeof micTest, ms: number, then: () => void) => {
        micTest = next;
        changed();
        window.clearTimeout(micTimer);
        micTimer = window.setTimeout(then, ms);
      };
      const listen = (first: boolean) => go({ kind: "listening", first }, 2600, record);
      const record = () => go({ kind: "recording", maxMs: 15000 }, 6000, play);
      const play = () => go({ kind: "playing", durationMs: 6000 }, 6400, () => listen(false));
      if (new URLSearchParams(location.search).has("testfails")) {
        micTest = { kind: "failed", message: t("Nichts gehört – ist das Mikrofon stumm oder zu leise?", "Heard nothing – is the microphone muted or too quiet?") };
        changed();
      } else listen(true);
    },
    stopMicTest: async () => {
      window.clearTimeout(micTimer);
      micTest = { kind: "idle" };
      changed();
    },
    // Simulates a receiver that acknowledges and applies every change.
    setDeviceSetting: async (id, value) => {
      if (pending) return;
      const entry: WriteLogEntry = {
        request: log.length + 1, unixMs: Date.now(), setting: id,
        label: specs().find((s) => s.id === id)?.label ?? id, from: label(id, values[id]), to: label(id, value) ?? value,
        phase: { kind: "sent" }, summary: t("Gesendet, wartet auf Bestätigung …", "Sent, waiting for confirmation …"), ok: null, seq: log.length + 1,
        packet: t("55 16 04 fc 02 5a … (Vorschau)", "55 16 04 fc 02 5a … (preview)"),
      };
      pending = { id, value };
      log.unshift(entry);
      changed();
      window.setTimeout(() => {
        pending = null;
        if (value === "off" && new URLSearchParams(location.search).has("settingfails")) {
          log[log.indexOf(entry)] = { ...entry, phase: { kind: "failed", message: "timeout" }, summary: t("Der Empfänger hat nicht geantwortet.", "The receiver did not answer."), ok: false };
          return changed();
        }
        values[id] = value;
        log[log.indexOf(entry)] = { ...entry, phase: { kind: "confirmed" }, summary: t("Übernommen und zurückgelesen", "Applied and read back"), ok: true };
        changed();
      }, 700);
    },
    appSettings: async () => appSettings,
    setAppSetting: async (setting, on) => {
      appSettings = { ...appSettings, [setting]: on };
      return appSettings;
    },
    setMuteSoundVolume: async (volume) => {
      appSettings = { ...appSettings, muteSoundVolume: volume };
      return appSettings;
    },
    setDuckAmount: async (amount) => {
      appSettings = { ...appSettings, duckAmount: amount };
      return appSettings;
    },
    // `?setup` shows the first-run card with every step open.
    setupSteps: async () => setupOpen,
    runSetup: async (step) => {
      await new Promise((r) => setTimeout(r, 600));
      setupOpen = setupOpen.filter((s) => s !== step);
      return setupOpen;
    },
    setDefaultInput: async () => {},
    setInput: async () => {},
    setLanguage: async (language) => {
      i18n.lang = language;
      appSettings = { ...appSettings, language };
      changed();
      return appSettings;
    },
    onAppSettings: async () => () => {},
    startPage: async () => null,
    deviceImages: async () => {
      const base = new URLSearchParams(location.search).get("images");
      if (base) {
        const leds = await fetch(`${base}/leds.json`).then((r) => (r.ok ? r.json() : null)).catch(() => null);
        images = { receiver: `${base}/receiver.webp`, transmitter: `${base}/transmitter.webp`, leds };
      }
      return images;
    },
    // Preview only: the picture stays in this tab.
    setDeviceImage: async (device, file) => {
      images = { ...images, [device]: URL.createObjectURL(file), leds: images.leds ? { ...images.leds, [device]: undefined } : null };
      return images;
    },
    // `?frame` shows the Windows frame; its buttons do nothing here.
    windowPlace: async () => "free",
    dragWindow: async () => {},
    minimizeWindow: async () => {},
    toggleMaximizeWindow: async () => {},
    closeWindow: async () => {},
    resetDeviceImage: async (device) => {
      images = { ...images, [device]: null };
      return images;
    },
  };
}
