<script lang="ts">
  import { tick } from "svelte";
  import { slide } from "svelte/transition";
  import type { Check, DeviceImages, LedLayout, LedSpot, LevelFrame, Snapshot } from "./types";
  // Built-in pictures of the devices (AI-generated, see THIRD_PARTY.md), with
  // every light unlit: the lights are laid over them. The user's own pictures
  // replace them. Twice and four times the size they are shown at, for 100 %
  // display scaling and above.
  import receiver2x from "../assets/devices/stage-receiver-2x.webp";
  import receiver4x from "../assets/devices/stage-receiver-4x.webp";
  import transmitter2x from "../assets/devices/stage-transmitter-2x.webp";
  import transmitter4x from "../assets/devices/stage-transmitter-4x.webp";
  import ringGreen from "../assets/devices/ring-green.webp";
  import ringRed from "../assets/devices/ring-red.webp";
  import ringYellow from "../assets/devices/ring-yellow.webp";
  import lampGreen from "../assets/devices/lamp-green.webp";
  import lampYellow from "../assets/devices/lamp-yellow.webp";
  import Dial from "./Dial.svelte";
  import UsbLock from "./UsbLock.svelte";
  import Wave from "./Wave.svelte";
  import { redLights, type Ring } from "./redLights";
  import { anyPending, byId, errorFor, signed } from "./settings";
  import { crumble } from "./crumble";
  import { t } from "./i18n.svelte";
  import type { DeviceName } from "./api";
  // Handwriting for the "press the button" note (OFL, see THIRD_PARTY.md).
  import "@fontsource/caveat/latin-600.css";

  let {
    snapshot,
    images,
    level = null,
    now,
    onsetting,
    onmute,
    onjack,
    onimage,
    onresetimage,
  }: {
    snapshot: Snapshot;
    images: DeviceImages;
    /** Drawn as a waveform inside the microphone's light ring. */
    level?: LevelFrame | null;
    now: number;
    onsetting: (id: string, value: string) => void;
    /** A click on the microphone mutes or unmutes. */
    onmute?: () => void;
    onjack?: (nodeName: string) => void;
    /** Without these the pictures can't be changed (no ring on hover). */
    onimage?: (device: DeviceName, file: File) => Promise<void>;
    onresetimage?: (device: DeviceName) => Promise<void>;
  } = $props();

  // Own picture: rest the pointer on a device. After 1 s a ring fades in and
  // fills its first quarter by 2 s, closes by 5 s, then offers the upload.
  type EditPhase = "idle" | "arming" | "shown";
  const ARM_MS = 5000;
  let edit = $state<Record<DeviceName, EditPhase>>({ receiver: "idle", transmitter: "idle" });
  const armTimer: Partial<Record<DeviceName, number>> = {};
  const leaveTimer: Partial<Record<DeviceName, number>> = {};
  let picker = $state<HTMLInputElement | null>(null);
  let picking: DeviceName | null = null;
  let imageError = $state<{ device: DeviceName; text: string } | null>(null);

  function editEnter(device: DeviceName) {
    clearTimeout(leaveTimer[device]);
    if (!onimage || edit[device] !== "idle") return;
    edit[device] = "arming";
    armTimer[device] = window.setTimeout(() => (edit[device] = "shown"), ARM_MS);
  }
  function editLeave(device: DeviceName) {
    clearTimeout(armTimer[device]);
    // A short grace period, so brushing the edge doesn't restart the ring.
    leaveTimer[device] = window.setTimeout(() => {
      edit[device] = "idle";
      if (imageError?.device === device) imageError = null;
    }, 250);
  }
  /** A click before the picture can be changed mutes. Changing it is then off
   *  until the pointer comes back, so nothing covers the light. */
  function muteClick() {
    if (edit.transmitter === "shown") return;
    onmute?.();
    clearTimeout(armTimer.transmitter);
    edit.transmitter = "idle";
  }
  function pick(device: DeviceName) {
    picking = device;
    imageError = null;
    picker?.click();
  }
  async function picked() {
    const file = picker?.files?.[0];
    const device = picking;
    if (picker) picker.value = "";
    if (!file || !device || !onimage) return;
    try {
      await onimage(device, file);
      edit[device] = "idle";
    } catch (e) {
      imageError = { device, text: e instanceof Error ? e.message : String(e) };
    }
  }
  async function resetImage(device: DeviceName) {
    try {
      await onresetimage?.(device);
      edit[device] = "idle";
    } catch (e) {
      imageError = { device, text: e instanceof Error ? e.message : String(e) };
    }
  }

  /** Receiver on its 3.5 mm output: sound, but no status data. */
  const jackMode = $derived(snapshot.connection === "jack" && snapshot.jack !== null);
  /** The socket a click on „Klinke“ switches to, if there is another one. */
  const nextJack = $derived.by(() => {
    const j = snapshot.jack;
    if (!j || j.options.length < 2) return null;
    const i = j.options.findIndex((o) => o.nodeName === j.nodeName);
    return j.options[(i + 1) % j.options.length];
  });

  const usb = $derived(snapshot.checks.find((c) => c.id === "usb"));
  const tx1 = $derived(snapshot.transmitters.find((x) => x.unit === 1));
  const tx2 = $derived(snapshot.transmitters.find((x) => x.unit === 2));
  /** Receiver on USB and switched on. */
  const on = $derived(snapshot.receiver !== null && !snapshot.receiver.switchedOff);
  const linked = $derived(on && tx1?.connected === true);
  /** Receiver plugged in but switched off: it has power and blinks, yet still
   *  has to be switched on with its button. */
  const off = $derived(snapshot.receiver?.switchedOff === true);
  /** Windows: no driver on the control interface, so no status from the transmitters. */
  const noDriver = $derived(snapshot.receiver?.link.kind === "noDriver");

  // Status lights drawn over the pictures, like the ones on the devices:
  // its status on the back edge, one per microphone below "1"/"2", and the
  // light on the microphone, which blinks yellow while it is not connected.
  // Muted, the ring on the microphone turns red. The receiver's lights show
  // what the real ones do, and those don't know about muting: green while the
  // microphone is linked, yellow with noise reduction, and both blink green
  // while the receiver looks for one.
  type Light = "green" | "red" | "yellow" | "cyan" | "search" | "dark" | null;
  const muted = $derived(snapshot.audio.source?.muted === true);
  /** Nobody reports the microphone (Windows), but its sound arrives. Without a
   *  linked microphone the receiver only delivers digital silence. Muted, the
   *  sound proves nothing, so the last answer stays. */
  let heardLast = $state(false);
  $effect(() => {
    if (!on) heardLast = false;
    else if (!muted && snapshot.audio.signal.status !== "unknown") heardLast = snapshot.audio.signal.status === "present";
  });
  const heard = $derived(on && tx1?.connected == null && heardLast);
  /** The receiver also records the second, quieter track. */
  const safety = $derived(byId(snapshot.deviceSettings, "safety-track"));
  const backup = $derived(on && !jackMode && safety?.value === "on");
  const backupError = $derived(errorFor(snapshot.deviceLog, "safety-track", now));
  /** A click on its mark switches it off, and the row crumbles: "flying" while
   *  the pieces are on their way, "gone" until the empty row has closed. */
  let crumbled = $state<"flying" | "gone" | null>(null);
  let backupRow = $state<HTMLElement | null>(null);
  async function endBackup(e: MouseEvent) {
    const name = backupRow?.querySelector<HTMLElement>(".name");
    if (crumbled || !backupRow || !name || anyPending(snapshot.deviceSettings)) return;
    onsetting("safety-track", "off");
    const pieces = crumble(backupRow, e.currentTarget as HTMLElement, name);
    crumbled = "flying";
    await pieces;
    crumbled = "gone";
  }
  // The receiver didn't take it: the row comes back.
  const backupPending = $derived(safety?.pending != null);
  $effect(() => {
    if (crumbled !== "gone" || !backup || backupPending) return;
    const timer = window.setTimeout(() => (crumbled = null), 500);
    return () => window.clearTimeout(timer);
  });
  /** The microphone is in use: shown in full brightness. */
  const inUse = $derived(linked || heard || jackMode);
  /** Green in mono (also with the safety track), cyan in stereo, dark when off. */
  const statusLight = $derived<Light>(!on ? "dark" : byId(snapshot.deviceSettings, "stereo")?.value === "stereo" ? "cyan" : "green");
  const linkLight = $derived<Light>(byId(snapshot.deviceSettings, "noise-cancel-power")?.value === "on" ? "yellow" : "green");
  const searching = $derived(on && tx1?.connected === false && tx2?.connected !== true);
  /** Once one microphone is linked, the other lamp blinks five more times. */
  const BLINK_MS = 600;
  let lingering = $state(false);
  let searched = false;
  $effect(() => {
    const found = searched && !searching && on;
    searched = searching;
    if (!found) return;
    lingering = true;
    const timer = window.setTimeout(() => (lingering = false), 5 * BLINK_MS);
    return () => {
      window.clearTimeout(timer);
      lingering = false;
    };
  });
  const lampLight = (mine: boolean): Light => (!on ? null : mine ? linkLight : searching || lingering ? "search" : null);
  const unit1Light = $derived(lampLight(linked || heard));
  const unit2Light = $derived(lampLight(tx2?.connected === true));
  const txLight = $derived<Light>(!on ? "dark" : linked || heard ? (muted ? "red" : "green") : tx1?.connected === false ? "yellow" : "dark");

  /** Where the lights sit on the built-in pictures, in % of the picture. */
  const BUILTIN_LEDS: LedLayout = {
    // Printed by src-tauri/icons/make_device_pictures.py.
    // The button to switch it on is on the side below the dial, the status
    // light on the back edge. Neither can be seen from here.
    receiver: { button: [8.9, 46], power: [52.2, 0.5] },
  };
  /** Its lamps, exactly the pixels of the lit one: [left, top, width, height]
   *  in % of the picture. */
  const LAMPS = [[72.46, 7.09, 4.48, 10.46], [62.8, 7.32, 4.48, 10.46]];
  /** Its light ring, cut from the same original: [left, top, width, height]
   *  in % of the picture. One of the colours shows. */
  const RING = [33.29, 50, 66.08, 50];
  const RINGS: [Light, string][] = [["green", ringGreen], ["red", ringRed], ["yellow", ringYellow]];
  const gain = $derived(on ? (snapshot.receiver?.gainDialDb ?? 0) : 0);
  /** Where the dial stands: it stays there while the receiver is off. */
  let dial = $state<number | null>(null);
  $effect.pre(() => {
    const db = snapshot.receiver?.gainDialDb;
    if (db != null) dial = db;
  });
  /** Stays while the label fades out. */
  let gainShown = $state(0);
  $effect(() => {
    if (gain !== 0) gainShown = gain;
  });
  /** The ring found in an own picture. */
  let ownRing = $state<Ring | null>(null);
  /** Middle and inner edge of the built-in one, measured like an own picture's (`findRing`). */
  const BUILTIN_RING: Ring = { x: 61.06, y: 79.52, r: 11 };
  const ring = $derived(images.transmitter ? ownRing : BUILTIN_RING);
  // Own pictures only get lights where leds.json places them.
  const rxLeds = $derived(images.receiver ? images.leds?.receiver : BUILTIN_LEDS.receiver);
  /** Own picture without a place for the button: at its left edge, where it is
   *  on the usual view of the receiver. */
  const OWN_BUTTON = [13, 50];
  const txLeds = $derived(images.transmitter ? images.leds?.transmitter : null);

  // The microphone's own picture shows its light lit: muted, a layer with just
  // that light in red lies over it. The receiver's lights stay as they are.
  let txRed = $state<string | null>(null);
  $effect(() => {
    const src = images.transmitter;
    txRed = null;
    ownRing = null;
    if (!src || txLeds?.status) return;
    let current = true;
    void redLights(src).then((found) => {
      if (!current || !found) return;
      txRed = found.red;
      ownRing = found.ring;
    });
    return () => (current = false);
  });

  // The lights are placed on the picture itself, so its frame must match the
  // picture's shape inside the fixed box.
  let rxRatio = $state(0);
  let txRatio = $state(0);
  function fit(boxW: number, boxH: number, ratio: number) {
    const w = ratio ? Math.min(boxW, boxH * ratio) : boxW;
    return { w, h: ratio ? w / ratio : boxH };
  }
  // The built-in pictures are cut close to the device, own ones often have a
  // margin. Widths as in src-tauri/icons/make_device_pictures.py.
  const rxBox = $derived(images.receiver ? fit(400, 233, rxRatio) : fit(292, 233, rxRatio));
  const txBox = $derived(images.transmitter ? fit(260, 300, txRatio) : fit(180, 300, txRatio));
  const ratioOf = (el: Element) => {
    const img = el as HTMLImageElement;
    return img.naturalHeight ? img.naturalWidth / img.naturalHeight : 0;
  };
  const mark = (c: Check | undefined) => c?.level ?? "pending";
  // Muted with nothing else wrong: "Stummgeschaltet" in red, like the
  // lights. Details live on the Diagnose page.
  const muteOnly = $derived(
    muted && snapshot.checks.every((c) => c.id === "mute" || c.id === "signal" || c.level === "ok" || c.level === "inactive"),
  );
  const verdict = $derived(muteOnly ? { level: "error" as const, title: t("Stummgeschaltet", "Muted") } : snapshot.verdict);
  /** Charging: bar, blinking cell and bolt share one beat (see `sync`). */
  let unitsEl = $state<HTMLElement | null>(null);
  const chargeKey = $derived(snapshot.transmitters.map((x) => `${x.charging}:${x.battery?.bars}`).join(","));
  $effect(() => {
    void chargeKey;
    void sync();
  });
  async function sync() {
    await tick();
    // Align every charging animation to the same clock, whenever one starts.
    for (const el of unitsEl?.querySelectorAll<HTMLElement>(".beat") ?? []) {
      for (const a of el.getAnimations()) a.startTime = 0;
    }
  }
</script>

<!-- The device works: a green tick, or a red pause sign while muted. A device
     that is off or not connected says so in words instead, muted or not. -->
{#snippet working(title: string | undefined)}
  {#if muted}
    <span class="ok-dot paused" role="img" aria-label={t("Stummgeschaltet", "Muted")} title={title ? `${title} · ${t("stummgeschaltet", "muted")}` : t("Stummgeschaltet", "Muted")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5.8 4.6v6.8M10.2 4.6v6.8" /></svg>
    </span>
  {:else}
    <span class="ok-dot" {title}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 8.5l2.6 2.6L12 5.5" /></svg>
    </span>
  {/if}
{/snippet}

<!-- What takes the tick's place while there is nothing to tick off. -->
{#snippet waiting(level: string)}
  <span class="ok-dot waiting {level}" aria-hidden="true"></span>
{/snippet}

<section class="stage level-{verdict.level}">
  <!-- Receiver off: only the note counts, the rest makes room for it. -->
  <div class="status" class:blank={off}>
    <p class="kicker">{t("Dein", "Your")} {snapshot.receiver?.name ?? "DJI Mic Mini"}</p>
    <h1 class:long={verdict.title.length > 15} aria-live="polite">{verdict.title}</h1>

    <ul class="units" bind:this={unitsEl}>
      <li>
        {#if !jackMode && mark(usb) === "ok"}{@render working(usb?.value)}{:else}{@render waiting(jackMode ? "ok" : mark(usb))}{/if}
        <span class="name">{t("Empfänger", "Receiver")}</span>
        {#if jackMode && snapshot.jack}
          <!-- Hover names the socket, a click moves to the next plugged one. -->
          <button
            class="jack"
            class:switchable={nextJack !== null}
            disabled={nextJack === null}
            onclick={() => nextJack && onjack?.(nextJack.nodeName)}
            title={nextJack
              ? t(`Klicken: zu Klinke ${nextJack.label} wechseln`, `Click: switch to jack ${nextJack.label}`)
              : t(`Über Klinke ${snapshot.jack.label} verbunden`, `Connected via jack ${snapshot.jack.label}`)}
          >
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.5v5M6 6.5h4v3.2a2 2 0 0 1-4 0zM8 11.7v2.8" /></svg>
            <span>{t("Klinke", "Jack")}</span><span class="where">&nbsp;{snapshot.jack.label}</span>
          </button>
        {:else if mark(usb) !== "ok"}
          <span class="pill {mark(usb)}">{usb?.value ?? t("Prüfe …", "Checking …")}</span>
        {/if}
      </li>
      <!-- Only transmitter 1 for now: most people use one microphone. -->
      {#each snapshot.transmitters.filter((x) => x.unit === 1) as tx (tx.unit)}
        {@const about = jackMode
          ? undefined
          : tx.connected === true
            ? tx.battery ? t(`Verbunden · Akku ${tx.battery.label}`, `Connected · battery ${tx.battery.label}`) : t("Verbunden", "Connected")
            : heard && !muted
              ? t("Ton kommt an. Akku und Funkstatus sind hier nicht sichtbar.", "Sound arrives. Battery and radio status are not visible here.")
              : undefined}
        <li class:dim={!inUse}>
          {#if !jackMode && (tx.connected === true || heard)}
            {@render working(about)}
          {:else}
            {@render waiting(jackMode ? "ok" : "pending")}
          {/if}
          <span class="name">{tx.unit === 1 ? t("Mikrofon", "Microphone") : `${t("Mikrofon", "Microphone")} ${tx.unit}`}</span>
          {#if jackMode}
            <!-- Battery and radio state only come over USB-C. -->
            <UsbLock chip />
          {:else if tx.connected === true}
            <!-- The battery only shows once it matters (half or less) or while
                 charging. -->
            {#if tx.battery && (tx.charging === true || tx.battery.gauge >= 4)}
              {@const at = Math.min(tx.battery.bars, 5)}
              <span
                class="battery"
                class:loading={tx.charging === true}
                class:low={tx.battery.low && !tx.charging}
                class:critical={tx.battery.critical && !tx.charging}
                title={t(
                  `Akku ${tx.battery.label} · Gerätewert: Stufe ${tx.battery.gauge} von 7 (1 = voll)`,
                  `Battery ${tx.battery.label} · device value: level ${tx.battery.gauge} of 7 (1 = full)`,
                )}
              >
                {#each Array.from({ length: 6 }, (_, i) => i) as i (i)}
                  <span
                    class="cell"
                    class:on={i < tx.battery.bars}
                    class:beat={tx.charging === true && i <= at}
                    class:next={tx.charging === true && i === at}
                    style:--i={i}
                  ></span>
                {/each}
              </span>
            {/if}
            {#if tx.charging}
              <svg class="bolt beat" viewBox="0 0 16 16" aria-label={t("lädt", "charging")}>
                <title>{tx.battery ? t(`Lädt · ${tx.battery.label}`, `Charging · ${tx.battery.label}`) : t("Lädt im Ladecase", "Charging in the charging case")}</title>
                <path d="M9 1.5L3.5 9H8l-1 5.5L12.5 7H8z" />
              </svg>
            {/if}
          {:else if heard}
            <!-- The tick says it all. -->
          {:else if tx.connected === false}
            <span class="pill">{t("Nicht verbunden", "Not connected")}</span>
          {:else}
            <span class="pill" title={t("Ohne Statusdaten vom Empfänger nicht prüfbar", "Can't be checked without status data from the receiver")}>{noDriver ? t("Noch nicht eingerichtet", "Not set up yet") : t("Status unbekannt", "Status unknown")}</span>
          {/if}
        </li>
      {/each}
      <!-- Only while it is switched on in the settings. -->
      {#if backup || crumbled === "flying"}
        <li class="backup" class:crumbled={crumbled !== null} inert={crumbled !== null} bind:this={backupRow} transition:slide={{ duration: 300 }} onoutroend={() => (crumbled = null)}>
          <!-- The two strokes of the tick (or the pause sign) move into an X. -->
          <button
            class="ok-dot off-switch"
            class:paused={muted}
            aria-label={t("Klicken: Backup-Aufnahme ausschalten", "Click: switch off backup recording")}
            title={t("Klicken: Backup-Aufnahme ausschalten", "Click: switch off backup recording")}
            onclick={endBackup}
          >
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <path class="down" pathLength="100" d="M4.8 4.8L11.2 11.2" />
              <path class="up" pathLength="100" d="M4.8 11.2L11.2 4.8" />
            </svg>
          </button>
          <span class="name" title={t("Backup-Aufnahme ist an: zweite, leisere Spur zur Sicherheit", "Backup recording is on: a second, quieter track to be safe")}>Backup</span>
          {#if backupError && crumbled === null}<span class="pill error" title={backupError}>{t("Nicht übernommen", "Not applied")}</span>{/if}
        </li>
      {/if}
    </ul>
  </div>

  {#snippet led(spot: LedSpot | undefined, light: Light, kind: string)}
    {#if spot && light}
      <span
        class="led {kind} {light}"
        style:left="{spot[0]}%"
        style:top="{spot[1]}%"
        style:width={spot[2] != null ? `${spot[2]}%` : null}
        style:height={spot[3] != null ? `${spot[3]}%` : null}
      ></span>
    {/if}
  {/snippet}

  {#snippet editor(device: DeviceName)}
    {#if onimage}
      <svg class="ring" viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="50" r="47" pathLength="100" /></svg>
      <span class="edit" inert={edit[device] !== "shown"}>
        <button onclick={() => pick(device)}>{t("PNG hochladen", "Upload PNG")}</button>
        {#if images[device]}<button class="reset" onclick={() => resetImage(device)}>{t("Standard", "Default")}</button>{/if}
        {#if imageError?.device === device}<span class="err">{imageError.text}</span>{/if}
      </span>
    {/if}
  {/snippet}

  {#if onimage}
    <input class="picker" type="file" accept="image/png,image/webp,image/jpeg" bind:this={picker} onchange={picked} tabindex="-1" aria-hidden="true" />
  {/if}

  <div class="devices" class:absent={!snapshot.receiver && !jackMode} class:booting={off}>
    <div class="txwrap" class:builtin={!images.transmitter}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="pic edit-{edit.transmitter}"
        style:width="{txBox.w}px"
        style:height="{txBox.h}px"
        onpointerenter={() => editEnter("transmitter")}
        onpointerleave={() => editLeave("transmitter")}
        class:muted
        class:live={txLight === "green" || txLight === "red"}
        style:--ring-x="{ring?.x ?? 50}%"
        style:--ring-y="{ring?.y ?? 50}%"
      >
        <img
          class="tx"
          class:off={!inUse}
          src={images.transmitter ?? transmitter2x}
          srcset={images.transmitter ? undefined : `${transmitter2x} 1x, ${transmitter4x} 2x`}
          alt=""
          onload={(e) => (txRatio = ratioOf(e.currentTarget))}
        />
        {#if txRed}<img class="tx redlight" class:off={!inUse} src={txRed} alt="" />{/if}
        {#if images.transmitter}
          {#if txRatio}{@render led(txLeds?.status, txLight, "status")}{/if}
        {:else}
          {#each RINGS as [light, src] (light)}
            <img class="glow {light}" class:shown={txLight === light} {src} alt="" style:left="{RING[0]}%" style:top="{RING[1]}%" style:width="{RING[2]}%" style:height="{RING[3]}%" />
          {/each}
        {/if}
        {#if ring && (txLight === "green" || txLight === "red")}
          <!-- The ring is its edge; it tilts with the picture. -->
          <div class="wave" class:red={muted} style:left="{ring.x}%" style:top="{ring.y}%" style:width="{ring.r * 2}%">
            <Wave frame={level} />
          </div>
        {/if}
        {#if onmute && snapshot.audio.source?.muted != null}
          <button
            class="hit"
            inert={edit.transmitter === "shown"}
            aria-label={muted ? t("Stummschaltung aufheben", "Unmute") : t("Stummschalten", "Mute")}
            title={muted ? t("Klicken: Mikrofon wieder an", "Click: microphone on again") : t("Klicken: stummschalten", "Click: mute")}
            onclick={muteClick}
          ></button>
        {/if}
        {@render editor("transmitter")}
      </div>
    </div>
    <div class="rx" class:builtin={!images.receiver}>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="pic edit-{edit.receiver}"
        style:width="{rxBox.w}px"
        style:height="{rxBox.h}px"
        onpointerenter={() => editEnter("receiver")}
        onpointerleave={() => editLeave("receiver")}
      >
        <img
          src={images.receiver ?? receiver2x}
          srcset={images.receiver ? undefined : `${receiver2x} 1x, ${receiver4x} 2x`}
          alt=""
          onload={(e) => (rxRatio = ratioOf(e.currentTarget))}
        />
        {#if !images.receiver}
          <Dial gain={dial ?? 0} />
          {#each [unit1Light, unit2Light] as light, i (i)}
            {#each [["yellow", lampYellow], ["green", lampGreen]] as [colour, src] (colour)}
              <img
                class="lamp {colour}"
                class:shown={light === colour || (light === "search" && colour === "green")}
                class:search={light === "search"}
                {src}
                alt=""
                style:left="{LAMPS[i][0]}%"
                style:top="{LAMPS[i][1]}%"
                style:width="{LAMPS[i][2]}%"
                style:height="{LAMPS[i][3]}%"
              />
            {/each}
          {/each}
          <!-- The status light itself is out of sight; its light rises behind the edge. -->
          <span class="aura {statusLight}" style:left="{BUILTIN_LEDS.receiver!.power![0]}%" style:top="{BUILTIN_LEDS.receiver!.power![1]}%"></span>
        {/if}
        <!-- An own picture can't turn its dial. -->
        {#if images.receiver}
          <span class="gain num" class:shown={gain !== 0} aria-hidden={gain === 0} title={t("Verstärkung, am Drehrad des Empfängers eingestellt", "Gain, set with the dial on the receiver")}>{signed(gainShown)} dB</span>
        {/if}
        {#if rxRatio}
          {#if images.receiver}{@render led(rxLeds?.power, snapshot.receiver ? statusLight : null, "power")}{/if}
          {@render led(rxLeds?.unit1, unit1Light, "unit")}
          {@render led(rxLeds?.unit2, unit2Light, "unit")}
          {#if off}
            {@const [bx, by] = rxLeds?.button ?? OWN_BUTTON}
            <!-- Scribbled note where the status was, its arrow onto the button. -->
            <span class="press" style:left="{bx}%" style:top="{by}%"></span>
            <div class="note" style:left="{bx}%" style:top="{by}%">
              <svg class="arrow" viewBox="0 0 120 70" aria-hidden="true">
                <path class="line" d="M6 40 C 34 66, 74 62, 112 22" />
                <path class="head" d="M92 23 L 113 20 L 112 42" />
              </svg>
              <span class="scribble"
                >{t("Drück den Knopf,", "Press the button")}<br />{t("um den Empfänger", "to start")}<br />{t("zu starten", "the receiver")}<small>{t("2 Sekunden halten", "hold for 2 seconds")}</small></span
              >
            </div>
          {/if}
        {/if}
        {@render editor("receiver")}
      </div>
    </div>
  </div>
</section>

<style>
  .stage {
    --tone: var(--pending);
    position: relative;
    display: grid;
    grid-template-columns: minmax(300px, 0.9fr) minmax(0, 1.2fr);
    align-items: center;
    gap: 12px;
    min-height: 336px;
    padding: 26px 34px;
    border-radius: 22px;
    border: 1px solid var(--line);
    /* The device pictures have a pure black backdrop; the right side matches it. */
    background: linear-gradient(90deg, var(--surface) 0%, var(--surface) 14%, #08090b 38%, #000 56%) !important;
    overflow: hidden;
  }
  /* The title stays where it is; the rows below it come and go. With two of
     them the block sits in the middle. */
  .status {
    position: relative;
    z-index: 2;
    align-self: start;
    padding-top: 44px;
  }
  .level-ok { --tone: var(--ok); }
  .level-warn { --tone: var(--warn); }
  .level-error { --tone: var(--error); }

  .kicker {
    margin: 0;
    font-size: 21px;
    font-weight: 600;
    color: var(--text-2);
  }
  h1 {
    /* Long titles wrap before they reach the pictures. */
    max-width: 440px;
    margin: 2px 0 4px;
    font-size: clamp(34px, 4.4vw, 54px);
    line-height: 1.05;
    font-weight: 800;
    letter-spacing: -0.02em;
    color: var(--tone);
    text-shadow: 0 0 28px color-mix(in srgb, var(--tone) 30%, transparent);
  }
  h1.long {
    font-size: clamp(28px, 3.2vw, 40px);
  }
  .level-pending h1 {
    color: var(--text);
    text-shadow: none;
  }
  .units {
    list-style: none;
    margin: 14px 0 0;
    padding: 0;
    max-width: 430px;
  }
  .units li {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 0;
    font-size: 16px;
  }
  /* Divider that fades out to the right instead of ending hard. */
  .units li + li::before {
    content: "";
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 1px;
    background: linear-gradient(90deg, var(--line-2) 0%, var(--line) 45%, transparent 100%);
  }
  .units li.dim .name {
    color: var(--text-2);
  }
  .name {
    font-weight: 600;
  }
  .value {
    color: var(--text-2);
    font-size: 15px;
  }
  /* "Klinke": green like the tick for USB-C; the socket name slides in on hover. */
  .jack {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 12px 3px 9px;
    border-radius: 999px;
    border: 1.5px solid color-mix(in srgb, var(--ok) 55%, transparent);
    background: color-mix(in srgb, var(--ok) 12%, transparent);
    color: var(--ok);
    font: inherit;
    font-size: 13.5px;
    font-weight: 700;
    cursor: default;
    transition: background 150ms, border-color 150ms;
  }
  .jack.switchable {
    cursor: pointer;
  }
  .jack.switchable:hover {
    background: color-mix(in srgb, var(--ok) 22%, transparent);
    border-color: var(--ok);
  }
  .jack:disabled {
    opacity: 1;
  }
  .jack svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .jack .where {
    display: inline-block;
    max-width: 0;
    overflow: hidden;
    white-space: nowrap;
    opacity: 0;
    transition: max-width 220ms ease, opacity 220ms ease;
  }
  .jack:hover .where {
    max-width: 60px;
    opacity: 1;
  }
  .ok-dot {
    flex: none;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--ok);
  }
  /* A device that is off or not connected: the words say why. */
  .ok-dot.waiting {
    background: none;
    box-shadow: inset 0 0 0 2px var(--line-2);
  }
  .waiting.ok {
    box-shadow: inset 0 0 0 2px var(--ok);
  }
  .waiting.warn {
    box-shadow: inset 0 0 0 2px var(--warn);
  }
  .waiting.error {
    box-shadow: inset 0 0 0 2px var(--error);
  }
  .ok-dot svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: var(--accent-ink);
    stroke-width: 2.2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .ok-dot.paused {
    background: var(--error);
  }
  .paused svg {
    stroke-width: 2.6;
  }
  .off-switch {
    position: relative;
    padding: 0;
    border: 0;
    cursor: pointer;
    transition: background 180ms, box-shadow 180ms, transform 180ms;
  }
  /* Easier to hit than it looks. */
  .off-switch::after {
    content: "";
    position: absolute;
    inset: -9px;
  }
  .off-switch path {
    transform-origin: 8px 8px;
    transition: transform 240ms cubic-bezier(0.3, 1.3, 0.5, 1), stroke-dasharray 240ms, stroke-dashoffset 240ms;
  }
  .off-switch .down {
    transform: translate(-4.6px, -0.1px) rotate(0deg);
    stroke-dasharray: 40.6 200;
    stroke-dashoffset: -59.4;
  }
  .off-switch .up {
    transform: translate(1.8px, -0.1px) rotate(0deg);
    stroke-dasharray: 86 200;
    stroke-dashoffset: 0;
  }
  .off-switch.paused .down {
    transform: translate(-2.2px, 0) rotate(45deg);
    stroke-dasharray: 75 200;
    stroke-dashoffset: -12.5;
  }
  .off-switch.paused .up {
    transform: translate(2.2px, 0) rotate(-45deg);
    stroke-dasharray: 75 200;
    stroke-dashoffset: -12.5;
  }
  /* On the row: something can be done here. On the mark: what. */
  .backup:hover .off-switch {
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--ok) 22%, transparent);
  }
  .backup:hover .off-switch.paused,
  .backup .off-switch:is(:hover, :focus-visible) {
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--error) 26%, transparent);
  }
  .backup .off-switch:is(:hover, :focus-visible) {
    background: var(--error);
    transform: scale(1.12);
  }
  .backup .off-switch:is(:hover, :focus-visible) path {
    transform: translate(0, 0) rotate(0deg);
    stroke-dasharray: 100 200;
    stroke-dashoffset: 0;
  }
  .backup .name {
    transition: opacity 250ms;
  }
  .backup.crumbled .off-switch,
  .backup.crumbled .name {
    opacity: 0;
    transition: none;
  }
  .pill {
    font-size: 13px;
    color: var(--text-2);
    padding: 3px 11px;
    border-radius: 999px;
    border: 1px solid var(--line-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pill.warn {
    color: var(--warn);
    border-color: color-mix(in srgb, var(--warn) 45%, transparent);
  }
  .pill.error {
    color: var(--error);
    border-color: color-mix(in srgb, var(--error) 45%, transparent);
  }
  .battery {
    display: inline-flex;
    gap: 2px;
    padding: 3px;
    border-radius: 5px;
    border: 1.5px solid var(--ok);
    position: relative;
    margin-right: 3px;
  }
  .battery::after {
    content: "";
    position: absolute;
    right: -5px;
    top: 5px;
    width: 3px;
    height: 7px;
    border-radius: 0 2px 2px 0;
    background: var(--ok);
  }
  .cell {
    width: 6px;
    height: 11px;
    border-radius: 1.5px;
    background: var(--surface-3);
  }
  .cell.on {
    background: var(--ok);
  }
  .battery.low {
    border-color: var(--warn);
  }
  .battery.low::after,
  .battery.low .cell.on {
    background: var(--warn);
  }
  .battery.critical {
    border-color: var(--error);
  }
  .battery.critical::after,
  .battery.critical .cell.on {
    background: var(--error);
  }

  /* Charging: a light runs through the filled cells, the cell being charged
     blinks, and the bolt beside it pulses on the same beat. */
  .battery.loading .cell.on {
    animation: sweep 1.4s ease-in-out infinite;
    animation-delay: calc(var(--i) * 90ms);
  }
  .battery.loading .cell.next {
    background: var(--ok);
    animation: charge 1.4s ease-in-out infinite;
    animation-delay: 0s;
  }
  @keyframes sweep {
    0%,
    60%,
    100% {
      filter: none;
    }
    25% {
      filter: brightness(1.55) saturate(0.8);
    }
  }
  @keyframes charge {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.12;
    }
  }
  .bolt {
    width: 20px;
    height: 20px;
    fill: var(--warn);
    filter: drop-shadow(0 0 6px rgba(251, 191, 36, 0.55));
    transform-origin: center;
    animation: bolt 1.4s ease-in-out infinite;
  }
  @keyframes bolt {
    0%,
    100% {
      opacity: 1;
      transform: scale(1);
    }
    50% {
      opacity: 0.3;
      transform: scale(0.82);
    }
  }

  /* The pictures fill the right part of the stage up to its edges, so the
     receiver can rise from the bottom edge, partly cut off. */
  .status {
    grid-column: 1;
  }
  .kicker,
  .status h1,
  .units {
    transition: opacity 300ms, visibility 300ms;
  }
  .blank .kicker,
  .blank h1,
  .blank .units {
    opacity: 0;
    visibility: hidden;
  }
  .devices {
    position: absolute;
    inset: 0 0 0 36%;
    --tx-h: 300px;
  }
  .devices > * {
    position: absolute;
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
    /* The pictures are cut out; a soft rim lifts them off the black.
       No coloured halo: the status lights on the devices say it all. */
    filter: drop-shadow(0 0 1px rgba(255, 255, 255, 0.35));
    transition: opacity 400ms, filter 400ms;
  }
  /* Receiver off: the note must reach over the status column. */
  .booting .rx {
    z-index: 3;
  }
  /* A ring pulses out of the button, as if someone were pressing it. */
  .press {
    position: absolute;
    z-index: 2;
    width: 30px;
    height: 30px;
    margin: -15px 0 0 -15px;
    border-radius: 50%;
    border: 2px solid var(--warn);
    animation: press 1.8s ease-out infinite;
    pointer-events: none;
  }
  @keyframes press {
    0% {
      transform: scale(0.55);
      opacity: 0.95;
    }
    100% {
      transform: scale(1.7);
      opacity: 0;
    }
  }
  /* The note's corner sits on the button; arrow and text lie left of it. */
  .note {
    position: absolute;
    z-index: 3;
    width: 0;
    height: 0;
    pointer-events: none;
    /* Undo most of the receiver's tilt so the writing stays easy to read. */
    transform: rotate(7deg);
    transform-origin: 0 0;
  }
  .arrow {
    position: absolute;
    right: 14px;
    top: -18px;
    width: 104px;
    height: 61px;
    fill: none;
    stroke: var(--warn);
    stroke-width: 3.2;
    stroke-linecap: round;
    stroke-linejoin: round;
    filter: drop-shadow(0 0 5px rgba(0, 0, 0, 0.9));
  }
  .arrow .line {
    stroke-dasharray: 160;
    stroke-dashoffset: 160;
    animation: draw 700ms 450ms ease-out forwards;
  }
  .arrow .head {
    opacity: 0;
    animation: show 200ms 1120ms ease-out forwards;
  }
  .scribble {
    position: absolute;
    right: 128px;
    top: 0;
    translate: 0 -58%;
    text-align: left;
    font-family: "Caveat", "Segoe Print", "Comic Sans MS", cursive;
    font-size: 40px;
    font-weight: 600;
    line-height: 0.92;
    white-space: nowrap;
    color: var(--warn);
    text-shadow: 0 0 8px #000, 0 0 2px #000;
    transform: rotate(-3deg);
    opacity: 0;
    animation: show 300ms 150ms ease-out forwards;
  }
  .scribble small {
    display: block;
    margin-top: 10px;
    font-size: 25px;
    opacity: 0.75;
  }
  @keyframes draw {
    to {
      stroke-dashoffset: 0;
    }
  }
  @keyframes show {
    to {
      opacity: 1;
    }
  }

  .tx.off {
    opacity: 0.45;
    filter: grayscale(1);
  }
  /* Muting runs around the ring: red replaces green clockwise from the top of
     the microphone, which is tilted, and green comes back the same way. */
  @property --sweep {
    syntax: "<angle>";
    inherits: true;
    initial-value: 0deg;
  }
  .txwrap .pic {
    /* The waveform leans a touch more than the microphone, which looks
       straighter; muting starts a little further round. */
    --lean: 2deg;
    --start: 4deg;
    --sweep: 0deg;
    transition: --sweep 620ms cubic-bezier(0.45, 0.05, 0.25, 1);
  }
  .txwrap .pic.muted {
    --sweep: 360deg;
  }
  .tx.redlight {
    position: absolute;
    inset: 0;
    filter: none;
    mask-image: conic-gradient(from var(--start) at var(--ring-x) var(--ring-y), #000 var(--sweep), transparent var(--sweep));
  }
  .tx.redlight.off {
    opacity: 0.45;
  }
  /* The waveform in the ring, in the light's own colour. */
  .wave {
    position: absolute;
    z-index: 1;
    aspect-ratio: 1;
    padding: 1.6%;
    transform: translate(-50%, -50%) rotate(var(--lean));
    border-radius: 50%;
    overflow: hidden;
    color: #45ee62;
    filter: drop-shadow(0 0 3px color-mix(in srgb, currentColor 65%, transparent));
    pointer-events: none;
    transition: color 300ms 320ms;
  }
  .wave.red {
    color: var(--error);
  }
  .hit {
    position: absolute;
    z-index: 2;
    /* The device, not the empty corners of its picture. */
    inset: 10% 14%;
    padding: 0;
    border: 0;
    border-radius: 38%;
    background: none;
    cursor: pointer;
  }
  .builtin .hit {
    inset: 0;
  }
  .pic {
    position: relative;
  }
  /* Status lights on the pictures. */
  .led {
    position: absolute;
    z-index: 1;
    transform: translate(-50%, -50%);
    border-radius: 999px;
    --c: var(--ok);
    background: var(--c);
    box-shadow:
      0 0 4px 1px color-mix(in srgb, var(--c) 80%, transparent),
      0 0 14px 3px color-mix(in srgb, var(--c) 45%, transparent);
    transition: background 300ms, box-shadow 300ms;
  }
  .led.power {
    width: 2%;
    height: 7.4%;
  }
  .led.unit {
    width: 2.2%;
    height: 3%;
  }
  .led.status {
    width: 2.6%;
    height: 7.6%;
  }
  /* The ring on the built-in microphone picture. */
  img.glow {
    position: absolute;
    opacity: 0;
    filter: none;
    transition: opacity 300ms;
  }
  img.glow.shown {
    opacity: 1;
  }
  /* Above the dial, turned back against the receiver's tilt. */
  .gain {
    position: absolute;
    z-index: 2;
    left: 9%;
    top: -11%;
    padding: 2px 10px;
    border-radius: 999px;
    border: 1px solid var(--line-2);
    background: var(--surface);
    font-size: 15px;
    font-weight: 700;
    white-space: nowrap;
    color: var(--text);
    transform: translate(-50%, -50%) rotate(9deg);
    opacity: 0;
    visibility: hidden;
    transition: opacity 300ms, visibility 300ms;
  }
  .gain.shown {
    opacity: 1;
    visibility: visible;
  }
  /* Green and red share the ring while the change runs around it. Both stay
     visible; the sweep decides which part belongs to whom. The ring picture
     is a cut-out of the device picture, so its middle is counted inside it. */
  img.glow.green,
  img.glow.red {
    --at: 42% 59%;
  }
  .live img.glow.green {
    opacity: 1;
    mask-image: conic-gradient(from var(--start) at var(--at), transparent var(--sweep), #000 var(--sweep));
  }
  .live img.glow.red {
    opacity: 1;
    mask-image: conic-gradient(from var(--start) at var(--at), #000 var(--sweep), transparent var(--sweep));
  }
  img.glow.yellow.shown {
    animation: led-blink 1.1s ease-in-out infinite;
  }
  /* The receiver's own lamps, lit. */
  img.lamp {
    position: absolute;
    object-fit: fill;
    opacity: 0;
    filter: drop-shadow(0 0 3px color-mix(in srgb, var(--c) 70%, transparent)) drop-shadow(0 0 9px color-mix(in srgb, var(--c) 45%, transparent));
    transition: opacity 300ms;
    --c: #22f02c;
  }
  img.lamp.yellow {
    --c: #ffb700;
  }
  img.lamp.shown {
    opacity: 1;
  }
  img.lamp.shown.search,
  .led.search {
    animation: led-blink 0.6s ease-in-out infinite;
  }
  .led.cyan {
    --c: #2fe3e3;
  }
  /* Light from a lamp on the back edge: a glow behind the receiver, which is
     brightest where it meets the edge. */
  .aura {
    position: absolute;
    z-index: -1;
    width: 112px;
    height: 30px;
    transform: translate(-50%, -50%) rotate(-1deg);
    background:
      radial-gradient(closest-side, color-mix(in srgb, var(--c) 75%, transparent) 0%, transparent 100%) 50% 50% / 40px 9px no-repeat,
      radial-gradient(closest-side, color-mix(in srgb, var(--c) 42%, transparent) 0%, color-mix(in srgb, var(--c) 13%, transparent) 50%, transparent 100%);
    transition: opacity 400ms;
    pointer-events: none;
    --c: #22f02c;
  }
  .aura.cyan {
    --c: #2fe3e3;
  }
  .aura.dark {
    opacity: 0;
  }
  .led.red {
    --c: var(--error);
  }
  .led.yellow {
    --c: var(--warn);
    animation: led-blink 1.1s ease-in-out infinite;
  }
  /* Covers a light that is lit in the photo. */
  .led.dark {
    background: #17191b;
    box-shadow: 0 0 3px 2px #17191b;
  }
  @keyframes led-blink {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.12;
    }
  }
  .absent img:not(.glow, .lamp),
  .absent :global(canvas.ready) {
    opacity: 0.25;
    filter: grayscale(1);
  }
  /* The receiver in the middle, tilted to the left; the transmitter comes
     up from the bottom right corner, tilted the other way and half hidden. */
  .rx,
  .txwrap {
    display: grid;
    place-items: center;
  }
  .rx {
    z-index: 1;
    left: 6%;
    top: 50%;
    width: 400px;
    height: 233px;
    transform: translateY(-50%) rotate(-9deg);
  }
  .txwrap {
    z-index: 2;
    right: 2%;
    bottom: -64px;
    width: 260px;
    height: var(--tx-h);
    transform: rotate(11deg);
  }
  /* The devices sit a little off the middle of the originals; keep that. */
  .txwrap.builtin .pic {
    transform: translate(0, -10.4px);
  }
  .rx.builtin .pic {
    transform: translate(-9.9px, 7.4px);
  }

  /* Own picture: the ring is the same size on both devices and turned back
     against the device's tilt, so it starts at the top. */
  .picker {
    display: none;
  }
  .ring {
    position: absolute;
    z-index: 3;
    left: 50%;
    top: 50%;
    width: 250px;
    height: 250px;
    overflow: visible;
    pointer-events: none;
  }
  .rx .ring {
    transform: translate(-50%, -50%) rotate(-81deg);
  }
  .txwrap .ring {
    transform: translate(-50%, -50%) rotate(-101deg);
  }
  .ring circle {
    fill: #5d5763;
    fill-opacity: 0;
    stroke: #a59dac;
    stroke-width: 3.2;
    stroke-linecap: round;
    stroke-dasharray: 100;
    stroke-dashoffset: 100;
    opacity: 0;
    transition:
      stroke-dashoffset 0.35s ease,
      opacity 0.35s ease,
      fill-opacity 0.35s ease;
  }
  /* 0–1 s nothing, 1–2 s fade in and the first quarter, 2–5 s the rest. */
  .edit-arming .ring circle {
    animation:
      ring-draw 5s linear both,
      ring-fade 5s ease-in both;
  }
  @keyframes ring-draw {
    0%,
    20% {
      stroke-dashoffset: 100;
    }
    40% {
      stroke-dashoffset: 75;
    }
    100% {
      stroke-dashoffset: 0;
    }
  }
  @keyframes ring-fade {
    0%,
    20% {
      opacity: 0;
    }
    40%,
    100% {
      opacity: 0.9;
    }
  }
  .edit-shown .ring circle {
    stroke-dashoffset: 0;
    opacity: 0.95;
    fill-opacity: 0.88;
  }
  .edit {
    position: absolute;
    z-index: 4;
    left: 50%;
    top: 50%;
    width: 200px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    opacity: 0;
    pointer-events: none;
    transition:
      opacity 0.3s,
      transform 0.3s;
  }
  .rx .edit {
    transform: translate(-50%, -50%) rotate(9deg) scale(0.9);
  }
  .txwrap .edit {
    transform: translate(-50%, -50%) rotate(-11deg) scale(0.9);
  }
  .edit-shown .edit {
    opacity: 1;
    pointer-events: auto;
  }
  .rx .edit-shown .edit {
    transform: translate(-50%, -50%) rotate(9deg);
  }
  .txwrap .edit-shown .edit {
    transform: translate(-50%, -50%) rotate(-11deg);
  }
  .edit button {
    font: 600 13px/1.3 inherit;
    font-family: inherit;
    color: #fff;
    background: none;
    border: 0;
    padding: 3px 6px;
    text-shadow: 0 1px 3px #0008;
    cursor: pointer;
  }
  .edit button:hover,
  .edit button:focus-visible {
    text-decoration: underline;
  }
  .edit .reset {
    font-weight: 500;
    font-size: 12px;
    color: #e4dce8;
  }
  .edit .err {
    max-width: 180px;
    font-size: 11.5px;
    line-height: 1.3;
    text-align: center;
    color: #ffd2cf;
    text-shadow: 0 1px 3px #000a;
  }

  @media (max-width: 820px) {
    .stage {
      grid-template-columns: 1fr;
    }
  }
</style>
