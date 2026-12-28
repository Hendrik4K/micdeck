<script lang="ts">
  import { IS_WINDOWS, type DeviceImages, type SettingView, type Snapshot } from "../lib/types";
  import SettingRow from "../lib/SettingRow.svelte";
  import { onMount, type Snippet } from "svelte";
  import { anyPending, byId, errorFor, signed } from "../lib/settings";
  import receiverImg from "../assets/devices/small-receiver.webp";
  import transmitterImg from "../assets/devices/small-transmitter.webp";
  import UsbLock from "../lib/UsbLock.svelte";
  import { redLights } from "../lib/redLights";
  import LangFlags from "../lib/LangFlags.svelte";
  import DeviceNameText from "../lib/DeviceNameText.svelte";
  import { names, switchDeviceNames } from "../lib/deviceNames.svelte";
  import { t, type Lang } from "../lib/i18n.svelte";

  let {
    snapshot,
    images,
    now,
    onchange,
    onrestart,
    onlanguage,
    sideButtonMute,
    onsidebutton,
  }: {
    snapshot: Snapshot;
    images: DeviceImages;
    now: number;
    onchange: (id: string, value: string) => void;
    /** The flags next to the device name switch the app's language. */
    onlanguage: (lang: Lang) => void;
    /** Restart the receiver (about 6 s without sound). */
    onrestart?: () => void;
    /** Windows: the button on the side of the microphone mutes; `null` while loading. */
    sideButtonMute: boolean | null;
    onsidebutton: (on: boolean) => void;
  } = $props();
  /** Restarting needs the receiver on USB-C with live status data. */
  const canRestart = $derived(
    snapshot.connection === "usb" && snapshot.receiver?.telemetryLive === true && !snapshot.restarting && !snapshot.simulated,
  );

  /** The microphone's ring in red, laid over the picture while muted. */
  const muted = $derived(snapshot.audio.source?.muted === true);
  const txSrc = $derived(images.transmitter ?? transmitterImg);
  let txRed = $state<string | null>(null);
  $effect(() => {
    let current = true;
    txRed = null;
    void redLights(txSrc).then((found) => {
      if (current) txRed = found?.red ?? null;
    });
    return () => (current = false);
  });

  const settings = $derived(snapshot.deviceSettings);
  // Only what MicDeck can change; the plug-free speaker is shown under "Nur
  // Anzeige", voice tone (Mic Mini 2 only) not at all.
  const rx = $derived(settings.filter((s) => s.group === "receiver" && !s.unsupported));
  /** A switch of MicDeck itself, so it works whatever the receiver reports. */
  const sideButton = $derived<SettingView | null>(
    !IS_WINDOWS || sideButtonMute === null
      ? null
      : {
          id: "side-button-mute",
          group: "transmitter",
          label: t("Mit der Seitentaste stummschalten", "Mute with the side button"),
          description: t(
            "Ein kurzer Tipp auf die Taste seitlich am Mikrofon schaltet stumm, noch einer hebt es auf. Nur einmal tippen: Dreimal schnell oder langes Halten startet das Koppeln.",
            "A short press of the button on the side of the microphone mutes, another one unmutes. Press only once: three quick presses or a long one start pairing.",
          ),
          options: [],
          switch: true,
          value: sideButtonMute ? "on" : "off",
          locked: null,
          unsupported: false,
          fixed: false,
          pending: null,
        },
  );
  // On Windows it takes the place of the noise reduction button: nobody
  // switches that while recording.
  const tx = $derived.by(() => {
    const own = settings.filter((s) => s.group === "transmitter" && !s.unsupported);
    if (!IS_WINDOWS) return own;
    const found = own.findIndex((s) => s.id === "noise-cancel-button");
    const at = found < 0 ? own.length : found;
    return [...own.slice(0, at), ...(sideButton ? [sideButton] : []), ...own.slice(at + 1)];
  });
  const plugFree = $derived(byId(settings, "plug-free"));
  /** The right column shares one height: exactly one section is open, the
   *  others are just their title. So the window never changes size here. */
  type Section = "tx" | "readonly" | "info";
  let open = $state<Section>("tx");
  /** A click on an open section goes back to the microphone settings. */
  const toggle = (section: Section) => (open = open === section ? "tx" : section);
  const namesHint = $derived(names.long ? t("Klicken: kurz als RX und TX zeigen", "Click: show them as RX and TX") : t("Klicken: verständlich ausschreiben", "Click: write it out in plain words"));
  /** The title of the open microphone settings has nothing to open: a click on
   *  its text switches the names instead. */
  function headClick(e: MouseEvent, section: Section) {
    if (section === "tx" && open === "tx" && (e.target as Element).closest(".swap")) switchDeviceNames();
    else toggle(section);
  }
  let stack = $state<HTMLElement | null>(null);
  /** As high as the highest section, so what opens and what closes add up. */
  let room = $state(0);
  /** No animation for the very first height. */
  let settled = $state(false);
  onMount(() => {
    const inners = [...(stack?.querySelectorAll<HTMLElement>(".inner") ?? [])];
    const measure = () => (room = Math.max(...inners.map((el) => el.offsetHeight)));
    measure();
    const observer = new ResizeObserver(measure);
    inners.forEach((el) => observer.observe(el));
    const frame = requestAnimationFrame(() => (settled = true));
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  });
  /** The rows of the receiver scroll; where they are shows a slider in the
   *  card's margin on the left, only while the pointer is in the card. */
  let rows = $state<HTMLElement | null>(null);
  let rail = $state<{ size: number; at: number } | null>(null);
  function placeRail() {
    if (!rows) return;
    const { scrollTop, scrollHeight, clientHeight } = rows;
    const size = Math.max(0.12, clientHeight / scrollHeight);
    rail = scrollHeight > clientHeight + 1 ? { size, at: (scrollTop / (scrollHeight - clientHeight)) * (1 - size) } : null;
  }
  $effect(() => {
    if (!rows) return;
    const observer = new ResizeObserver(placeRail);
    observer.observe(rows);
    for (const row of rows.children) observer.observe(row);
    return () => observer.disconnect();
  });
  let dragFrom: { y: number; top: number } | null = null;
  function grab(e: PointerEvent) {
    if (!rows) return;
    dragFrom = { y: e.clientY, top: rows.scrollTop };
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    e.preventDefault();
  }
  function drag(e: PointerEvent) {
    if (!dragFrom || !rows || !rail) return;
    const way = rows.clientHeight * (1 - rail.size);
    rows.scrollTop = dragFrom.top + ((e.clientY - dragFrom.y) / way) * (rows.scrollHeight - rows.clientHeight);
  }
  const busy = $derived(anyPending(settings));
  /** One reason that locks every setting MicDeck could otherwise send. */
  const banner = $derived.by(() => {
    const reasons = new Set(settings.filter((s) => !s.unsupported).map((s) => s.locked));
    const [only] = reasons;
    return reasons.size === 1 && only ? only : null;
  });
  const receiver = $derived(snapshot.receiver);
  /** Receiver on the 3.5 mm jack: settings need USB-C, frosted glass over them. */
  const usbOnly = $derived(snapshot.connection === "jack");
</script>

<div class="page">
  <section class="card head">
    <div class="who">
      <div class="title-row">
        <h2>{receiver?.name ?? "DJI Mic Mini"}</h2>
        <LangFlags {onlanguage} />
      </div>
      <div class="chips">
        <button class="chip" class:on={receiver !== null} title={namesHint} onclick={switchDeviceNames}><DeviceNameText short="RX" long={t("Empfänger", "Receiver")} /></button>
        {#each snapshot.transmitters as mic (mic.unit)}
          <button class="chip" class:on={mic.connected === true} title={(mic.battery ? `${t("Akku", "Battery")} ${mic.battery.label} · ` : "") + namesHint} onclick={switchDeviceNames}>
            <DeviceNameText short="TX{mic.unit}" long="{t("Mikrofon", "Microphone")} {mic.unit}" />
            {#if mic.battery}
              <span class="mini-battery" class:low={mic.battery.low}>
                <span style:width="{(mic.battery.bars / 6) * 100}%"></span>
              </span>
            {/if}
          </button>
        {/each}
      </div>
      <p class="sub">
        {#if snapshot.restarting}{t("Startet neu …", "Restarting …")}{:else if receiver?.firmware}Firmware {receiver.firmware}{receiver.protocolVersion ? t(` · Protokoll v${receiver.protocolVersion}`, ` · protocol v${receiver.protocolVersion}`) : ""}{:else}{t("Keine Gerätedaten", "No device data")}{/if}
      </p>
    </div>
    {#if onrestart && snapshot.connection !== "jack"}
      <button
        class="restart"
        class:busy={snapshot.restarting}
        disabled={!canRestart}
        onclick={onrestart}
        title={canRestart
          ? t(
              "Startet den Empfänger neu (ca. 6 Sekunden ohne Ton). Hilft, wenn sich das Mikrofon nicht wieder verbindet.",
              "Restarts the receiver (about 6 seconds without sound). Helps when the microphone doesn't reconnect.",
            )
          : snapshot.restarting
            ? t("Der Empfänger startet gerade neu.", "The receiver is restarting right now.")
            : t(
                "Geht nur, wenn der Empfänger per USB-C verbunden ist und Statusdaten sendet.",
                "Only works when the receiver is connected over USB-C and sends status data.",
              )}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M13 8a5 5 0 1 1-1.5-3.6" /><path d="M13 2.5v3h-3" /></svg>
        {snapshot.restarting ? t("Startet neu …", "Restarting …") : t("Empfänger neu starten", "Restart receiver")}
      </button>
    {/if}
    <div class="pics" aria-hidden="true">
      <span class="mic">
        <img src={txSrc} alt="" />
        {#if txRed}<img class="red" class:shown={muted} src={txRed} alt="" />{/if}
      </span>
      <img src={images.receiver ?? receiverImg} alt="" />
    </div>
  </section>

  {#if banner && !usbOnly}
    <p class="banner">{banner}</p>
  {/if}

  <div class="columns">
    <section class="card rx" class:locked={usbOnly}>
      {#if usbOnly}<UsbLock />{/if}
      <h3 class="label-caps"><button class="swap" title={namesHint} onclick={switchDeviceNames}><DeviceNameText short="RX" long={t("Empfänger", "Receiver")} />{t("-Einstellungen", " settings")}</button></h3>
      <!-- Scrolls inside the card; rows fade out at the edges. -->
      <div class="view">
        {#if rail}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="rail" aria-hidden="true">
            <span
              style:top="{rail.at * 100}%"
              style:height="{rail.size * 100}%"
              onpointerdown={grab}
              onpointermove={drag}
              onpointerup={() => (dragFrom = null)}
              onpointercancel={() => (dragFrom = null)}
            ></span>
          </div>
        {/if}
        <div class="scroll" bind:this={rows} onscroll={placeRail}>
          {#each rx as setting (setting.id)}
            <SettingRow
              {setting}
              {busy}
              hideReason={banner !== null && setting.locked === banner}
              error={errorFor(snapshot.deviceLog, setting.id, now)}
              onchange={(v) => onchange(setting.id, v)}
            />
          {/each}
        </div>
      </div>
    </section>

    <div class="stack" class:settled bind:this={stack}>
      {#snippet txTitle()}
        <span class="swap" title={open === "tx" ? namesHint : undefined}><DeviceNameText short="TX" long={t("Mikrofon", "Microphone")} />{t("-Einstellungen", " settings")}</span>
      {/snippet}
      {#snippet section(id: Section, title: string | Snippet, content: Snippet)}
        <section class="card fold">
          <button class="fold-head" aria-expanded={open === id} onclick={(e) => headClick(e, id)}>
            <span class="label-caps">{#if typeof title === "string"}{title}{:else}{@render title()}{/if}</span>
            <svg class="chevron" class:up={open === id} viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 6.2 8 9.8l3.5-3.6" /></svg>
          </button>
          <div class="body" class:open={open === id} inert={open !== id} style:height="{open === id ? room : 0}px">
            <div class="inner">{@render content()}</div>
            {#if id === "tx" && usbOnly}<UsbLock />{/if}
          </div>
        </section>
      {/snippet}

      {#snippet txRows()}
        {#each tx as setting (setting.id)}
          <SettingRow
            {setting}
            busy={busy && setting !== sideButton}
            hideReason={banner !== null && setting.locked === banner}
            error={errorFor(snapshot.deviceLog, setting.id, now)}
            onchange={(v) => (setting === sideButton ? onsidebutton(v === "on") : onchange(setting.id, v))}
          />
        {/each}
      {/snippet}
      {@render section("tx", txTitle, txRows)}

      {#snippet readonlyRows()}
        <div class="ro">
          <div>
            <span class="label">{t("Verstärkung (Gain)", "Gain")}</span>
            <span class="why">{t("Wird am Drehrad des Empfängers eingestellt, nicht per USB.", "Set with the dial on the receiver, not over USB.")}</span>
          </div>
          <span class="value num">{receiver?.gainDialDb != null ? `${signed(receiver.gainDialDb)} dB` : "–"}</span>
        </div>
        {#if plugFree}
          <div class="ro">
            <div>
              <span class="label">{plugFree.label}</span>
              <span class="why">{plugFree.locked}</span>
            </div>
            <span class="value">{plugFree.value === "on" ? t("An", "On") : plugFree.value === "off" ? t("Aus", "Off") : "–"}</span>
          </div>
        {/if}
        <div class="ro">
          <div>
            <span class="label">{t("Firmware-Update", "Firmware update")}</span>
            <span class="why">{t("Nur über die DJI-App. MicDeck verändert keine Firmware.", "Only through the DJI app. MicDeck never changes firmware.")}</span>
          </div>
          <span class="tag">{t("nicht steuerbar", "not controllable")}</span>
        </div>
      {/snippet}
      {@render section("readonly", t("Nur Anzeige", "Display only"), readonlyRows)}

      {#snippet infoRows()}
        <dl>
          <dt>{t("Empfänger", "Receiver")}</dt>
          <dd>{receiver ? receiver.name : "–"}</dd>
          <dt>{t("Seriennummer", "Serial number")}</dt>
          <dd class="num">{receiver?.serial ?? "–"}</dd>
          <dt>Firmware</dt>
          <dd class="num">{receiver?.firmware ?? "–"}</dd>
          {#each snapshot.transmitters.filter((m) => m.connected === true) as mic (mic.unit)}
            <dt class="gap">{mic.unit === 1 ? t("Mikrofon", "Microphone") : t(`Mikrofon ${mic.unit}`, `Microphone ${mic.unit}`)}</dt>
            <dd class="gap">{mic.name ?? t("Verbunden", "Connected")}</dd>
            <dt>{t("Seriennummer", "Serial number")}</dt>
            <dd class="num">{mic.serial ?? "–"}</dd>
            <dt>Firmware</dt>
            <dd class="num">{mic.firmware ?? "–"}</dd>
          {/each}
        </dl>
      {/snippet}
      {@render section("info", t("Geräte-Info", "Device info"), infoRows)}
    </div>
  </div>
</div>

<style>
  .locked {
    position: relative;
  }
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 18px 22px;
  }
  .who {
    flex: 1;
    min-width: 0;
  }
  .restart {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    padding: 7px 13px 7px 10px;
    border-radius: 10px;
    border: 1.5px solid var(--line-2);
    background: transparent;
    color: var(--text);
    cursor: pointer;
    white-space: nowrap;
    transition: border-color 120ms, background 120ms;
  }
  .restart:hover:not(:disabled) {
    border-color: var(--text-2);
    background: rgba(255, 255, 255, 0.03);
  }
  .restart:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .restart.busy {
    opacity: 1;
    color: var(--text-2);
  }
  .restart svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .restart.busy svg {
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .title-row {
    display: flex;
    align-items: center;
    gap: 14px;
    margin: 0 0 8px;
  }
  h2 {
    margin: 0;
    font-size: 24px;
    font-weight: 750;
    letter-spacing: -0.01em;
  }
  .chips {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    font-weight: 700;
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--surface-3);
    color: var(--text-3);
  }
  button.chip {
    border: 0;
    font-family: inherit;
    cursor: pointer;
    transition: color 140ms, background 140ms;
  }
  button.chip:hover {
    background: var(--line-2);
  }
  .chip.on {
    color: var(--text);
  }
  /* The part after the name keeps its leading space while it glides. */
  .swap {
    display: inline-flex;
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    letter-spacing: inherit;
    text-transform: inherit;
    white-space: pre;
    color: inherit;
    cursor: pointer;
    transition: color 140ms;
  }
  button.swap:hover {
    color: var(--text-2);
  }
  .mini-battery {
    width: 20px;
    height: 9px;
    border-radius: 2px;
    border: 1.2px solid var(--text-2);
    padding: 1px;
    display: inline-flex;
  }
  .mini-battery span {
    border-radius: 1px;
    background: var(--ok);
  }
  .mini-battery.low span {
    background: var(--warn);
  }
  .sub {
    margin: 8px 0 0;
    font-size: 13px;
    color: var(--text-3);
  }
  .pics {
    display: flex;
    align-items: center;
    height: 92px;
  }
  .mic {
    position: relative;
    height: 100%;
    display: flex;
    align-items: center;
  }
  .mic .red {
    position: absolute;
    left: 0;
    opacity: 0;
    transition: opacity 300ms;
  }
  .mic .red.shown {
    opacity: 1;
  }
  .pics img {
    height: 80%;
    margin: 0 6px;
  }
  .banner {
    margin: 0;
    padding: 12px 16px;
    border-radius: 12px;
    font-size: 14px;
    color: var(--warn);
    background: color-mix(in srgb, var(--warn) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--warn) 30%, transparent);
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 16px;
    align-items: stretch;
  }
  /* As tall as the right column; the rows scroll under the fixed title. */
  .rx {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .view {
    position: relative;
    flex: 1 1 0;
    height: 0;
    min-height: 260px;
    margin-top: -8px;
    --edges: linear-gradient(to bottom, transparent, #000 18px, #000 calc(100% - 26px), transparent);
  }
  .scroll {
    height: 100%;
    overflow-y: auto;
    padding: 10px 0 18px;
    mask-image: var(--edges);
    scrollbar-width: none;
  }
  .scroll::-webkit-scrollbar {
    display: none;
  }
  /* In the card's own margin, so it takes no room from the rows. */
  .rail {
    position: absolute;
    left: -16px;
    top: 0;
    bottom: 0;
    width: 10px;
    mask-image: var(--edges);
    opacity: 0;
    transition: opacity 260ms;
    touch-action: none;
  }
  .rx:hover .rail,
  .rx:focus-within .rail,
  .rail:active {
    opacity: 1;
  }
  .rail span {
    position: absolute;
    left: 0;
    width: 100%;
  }
  .rail span::before {
    content: "";
    position: absolute;
    inset: 0 2px;
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.14);
    transition: background 160ms;
  }
  .rail span:hover::before,
  .rail span:active::before {
    background: rgba(255, 255, 255, 0.24);
  }
  .stack {
    align-content: start;
  }
  .fold {
    padding-top: 6px;
    padding-bottom: 6px;
  }
  .fold-head {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 0;
    font: inherit;
    background: none;
    border: 0;
    color: inherit;
    cursor: pointer;
  }
  .fold-head .label-caps {
    margin: 0;
  }
  .fold-head:hover .label-caps {
    color: var(--text-2);
  }
  .chevron {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: var(--text-3);
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
    transition: transform 320ms cubic-bezier(0.3, 0.7, 0.2, 1);
  }
  .chevron.up {
    transform: rotate(180deg);
  }
  /* Closing and opening run at the same pace, together they keep the height. */
  .body {
    position: relative;
    /* A little wider than the rows, so the frosted glass has a rim. */
    margin: 0 -12px;
    overflow: hidden;
    border-radius: 12px;
    opacity: 0;
  }
  .body.open {
    opacity: 1;
  }
  .settled .body {
    transition:
      height 320ms cubic-bezier(0.3, 0.7, 0.2, 1),
      opacity 220ms ease;
  }
  .inner {
    padding: 4px 12px 10px;
  }
  .stack {
    display: grid;
    gap: 16px;
  }
  .ro {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 0;
    border-top: 1px solid var(--line);
  }
  .ro:first-of-type {
    border-top: 0;
    padding-top: 2px;
  }
  .ro > div {
    flex: 1;
    display: grid;
    gap: 2px;
  }
  .label {
    font-size: 15.5px;
    font-weight: 600;
    color: var(--text-2);
  }
  .why {
    font-size: 12px;
    color: var(--text-3);
  }
  .value {
    font-size: 16px;
    font-weight: 650;
  }
  dl {
    margin: 0;
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 7px 18px;
    font-size: 14px;
  }
  dt {
    color: var(--text-3);
  }
  dd {
    margin: 0;
    color: var(--text-2);
    text-align: right;
  }
  .gap {
    margin-top: 8px;
    padding-top: 10px;
    border-top: 1px solid var(--line);
    color: var(--text);
    font-weight: 600;
  }
  @media (max-width: 820px) {
    .columns {
      grid-template-columns: 1fr;
    }
  }
</style>
