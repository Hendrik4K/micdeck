import type { AppSettingName, AppSettings, DeviceImages, LevelFrame, SetupStep, Snapshot } from "./types";
import { t } from "./i18n.svelte";
import type { Rest } from "./pace.svelte";

export interface Backend {
  initial(): Promise<Snapshot>;
  onSnapshot(callback: (s: Snapshot) => void): Promise<() => void>;
  onLevel(callback: (frame: LevelFrame) => void): Promise<() => void>;
  /** Tell the backend whether a level meter is visible; it only measures then. */
  setMeterWanted(wanted: boolean): Promise<void>;
  /** Whether anybody can see the window (Windows): right now, then on every
   *  change. */
  onRest(callback: (rest: Rest) => void): Promise<() => void>;
  /** Makes the window as tall as the page (logical px), width unchanged. */
  fitHeight(height: number): Promise<void>;
  /** Gives the page room for this height; the window stays as it is. */
  holdPage(height: number): Promise<void>;
  /** The window glides to this page height; `fitHeight` ends it. */
  glideHeight(height: number, ms: number): Promise<void>;
  /** The window follows a page that has room (`holdPage`) and is changing. */
  followHeight(height: number): Promise<void>;
  /** The user's own window size (logical px). */
  setWindowSize(width: number, height: number): Promise<void>;
  /** How the window sits on the screen; round corners only while it is free. */
  windowPlace(): Promise<WindowPlace>;
  /** Moves the window with the pointer, from a pressed mouse button on. */
  dragWindow(): Promise<void>;
  minimizeWindow(): Promise<void>;
  toggleMaximizeWindow(): Promise<void>;
  /** Hides to the panel, like the system's close button did. */
  closeWindow(): Promise<void>;
  /** Mute or unmute the DJI input (in PipeWire and on the receiver itself). */
  setMuted(muted: boolean): Promise<void>;
  /** Record 5 s into memory, play them back once, drop them. */
  startMicTest(): Promise<void>;
  stopMicTest(): Promise<void>;
  /** Change a receiver or transmitter setting; progress shows up in snapshots. */
  setDeviceSetting(id: string, value: string): Promise<void>;
  /** Restart the receiver (about 6 s without sound); snapshots show it. */
  restartReceiver(): Promise<void>;
  /** Use this jack input (receiver on its 3.5 mm output); remembered. */
  setJackInput(nodeName: string): Promise<void>;
  appSettings(): Promise<AppSettings>;
  setAppSetting(setting: AppSettingName, on: boolean): Promise<AppSettings>;
  /** Switch the language of the whole app (window, panel menu, applet). */
  /** Saves how loud the mute sound is (0 to 100) and plays it once. */
  setMuteSoundVolume(volume: number): Promise<AppSettings>;
  /** Saves how far other programs are turned down (0 to 100). */
  setDuckAmount(amount: number): Promise<AppSettings>;
  setLanguage(language: "de" | "en"): Promise<AppSettings>;
  /** First-run steps that are still open. */
  setupSteps(): Promise<SetupStep[]>;
  /** Runs one (may ask for a password); the steps still open afterwards. */
  runSetup(step: SetupStep): Promise<SetupStep[]>;
  /** Makes the DJI input Linux's default microphone. */
  setDefaultInput(): Promise<void>;
  /** Makes any listed input (PipeWire node name) the default microphone. */
  setInput(nodeName: string): Promise<void>;
  /** Changes made elsewhere, e.g. in the panel menu. */
  onAppSettings(callback: (s: AppSettings) => void): Promise<() => void>;
  /** Page asked for on the command line (`--page=device`). */
  startPage(): Promise<string | null>;
  /** The user's own device pictures, if any. */
  deviceImages(): Promise<DeviceImages>;
  /** Copies a picked picture into MicDeck's own folder; the new set. */
  setDeviceImage(device: DeviceName, file: File): Promise<DeviceImages>;
  /** Back to the built-in picture; the new set. */
  resetDeviceImage(device: DeviceName): Promise<DeviceImages>;
}

/** "small": like the start page; "fit": as tall as each page; "custom": as
 *  the user pulled it. */
export type WindowMode = "small" | "fit" | "custom";

export type WindowPlace = "free" | "snapped" | "maximized";

export type DeviceName = "receiver" | "transmitter";

const insideTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** On Windows the page draws title bar and round corners itself; Linux keeps
 *  the desktop's own. `?frame` shows it in the browser preview. */
export const ownFrame =
  (insideTauri && navigator.userAgent.includes("Windows")) || (import.meta.env.DEV && new URLSearchParams(location.search).has("frame"));

async function tauriBackend(): Promise<Backend> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const win = getCurrentWindow();
  return {
    initial: () => invoke<Snapshot>("get_snapshot"),
    onSnapshot: (cb) => listen<Snapshot>("micdeck:snapshot", (e) => cb(e.payload)),
    onLevel: (cb) => listen<LevelFrame>("micdeck:level", (e) => cb(e.payload)),
    setMeterWanted: (wanted) => invoke("set_meter_wanted", { wanted }),
    onRest: async (cb) => {
      const stop = await listen<Rest>("micdeck:rest", (e) => cb(e.payload));
      cb(await invoke<Rest>("window_rest"));
      return stop;
    },
    fitHeight: (height) => invoke("fit_height", { height }),
    holdPage: (height) => invoke("hold_page", { height }),
    glideHeight: (height, ms) => invoke("glide_height", { height, ms }),
    followHeight: (height) => invoke("follow_height", { height }),
    setWindowSize: (width, height) => invoke("set_window_size", { width, height }),
    windowPlace: () => invoke<WindowPlace>("window_place"),
    dragWindow: () => win.startDragging(),
    minimizeWindow: () => win.minimize(),
    toggleMaximizeWindow: () => win.toggleMaximize(),
    closeWindow: () => win.close(),
    setMuted: (muted) => invoke("set_muted", { muted }),
    startMicTest: () => invoke("start_mic_test"),
    stopMicTest: () => invoke("stop_mic_test"),
    setDeviceSetting: (id, value) => invoke("set_device_setting", { id, value }),
    setJackInput: (nodeName) => invoke("set_jack_input", { nodeName }),
    restartReceiver: () => invoke("restart_receiver"),
    appSettings: () => invoke<AppSettings>("get_app_settings"),
    setAppSetting: (setting, on) => invoke<AppSettings>("set_app_setting", { setting, on }),
    setMuteSoundVolume: (volume) => invoke<AppSettings>("set_mute_sound_volume", { volume }),
    setDuckAmount: (amount) => invoke<AppSettings>("set_duck_amount", { amount }),
    setLanguage: (language) => invoke<AppSettings>("set_language", { language }),
    setupSteps: () => invoke<SetupStep[]>("setup_steps"),
    runSetup: (step) => invoke<SetupStep[]>("run_setup", { step }),
    setDefaultInput: () => invoke("set_default_input"),
    setInput: (nodeName) => invoke("set_input", { nodeName }),
    onAppSettings: (cb) => listen<AppSettings>("micdeck:app-settings", (e) => cb(e.payload)),
    startPage: () => invoke<string | null>("start_page"),
    deviceImages: () => invoke<DeviceImages>("device_images"),
    setDeviceImage: async (device, file) =>
      invoke<DeviceImages>("set_device_image", new Uint8Array(await file.arrayBuffer()), { headers: { device } }),
    resetDeviceImage: (device) => invoke<DeviceImages>("reset_device_image", { device }),
  };
}

export async function connect(): Promise<Backend> {
  if (insideTauri) return tauriBackend();
  // Opening the dev server in a normal browser shows a clearly labelled preview.
  if (import.meta.env.DEV) {
    const { previewBackend } = await import("./preview");
    return previewBackend();
  }
  throw new Error(t("MicDeck läuft nur als Desktop-App.", "MicDeck only runs as a desktop app."));
}
