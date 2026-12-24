<script lang="ts">
  import type { DeviceImages, Snapshot } from "../lib/types";
  import SettingRow from "../lib/SettingRow.svelte";
  import { slide } from "svelte/transition";
  import { anyPending, byId, errorFor } from "../lib/settings";
  import receiverImg from "../assets/devices/small-receiver.webp";
  import transmitterImg from "../assets/devices/small-transmitter.webp";
  import UsbLock from "../lib/UsbLock.svelte";
  import { redLights } from "../lib/redLights";
  import LangFlags from "../lib/LangFlags.svelte";
  import { t, type Lang } from "../lib/i18n.svelte";

  let {
    snapshot,
    images,
    now,
    onchange,
    onrestart,
    onlanguage,
  }: {
    snapshot: Snapshot;
    images: DeviceImages;
    now: number;
    onchange: (id: string, value: string) => void;
    /** The flags next to the device name switch the app's language. */
    onlanguage: (lang: Lang) => void;
    /** Restart the receiver (about 6 s without sound). */
    onrestart?: () => void;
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
  const tx = $derived(settings.filter((s) => s.group === "transmitter" && !s.unsupported));
  const plugFree = $derived(byId(settings, "plug-free"));
  let open = $state<{ readonly: boolean; info: boolean }>({ readonly: false, info: false });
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
  const signed = (db: number) => (db > 0 ? `+${db}` : db < 0 ? `−${-db}` : "0");
</script>

<div class="page">
  <section class="card head">
    <div class="who">
      <div class="title-row">
        <h2>{receiver?.name ?? "DJI Mic Mini"}</h2>
        <LangFlags {onlanguage} />
      </div>
      <div class="chips">
        <span class="chip" class:on={receiver !== null}>RX</span>
        {#each snapshot.transmitters as mic (mic.unit)}
          <span class="chip" class:on={mic.connected === true} title={mic.battery ? t(`Akku ${mic.battery.label}`, `Battery ${mic.battery.label}`) : undefined}>
            TX{mic.unit}
            {#if mic.battery}
              <span class="mini-battery" class:low={mic.battery.low}>
                <span style:width="{(mic.battery.bars / 6) * 100}%"></span>
              </span>
            {/if}
          </span>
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
      <h3 class="label-caps">{t("RX-Einstellungen", "RX settings")}</h3>
      <!-- Scrolls inside the card; rows fade out at the edges. -->
      <div class="scroll">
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
    </section>

    <div class="stack">
      <section class="card" class:locked={usbOnly}>
        {#if usbOnly}<UsbLock />{/if}
        <h3 class="label-caps">{t("TX-Einstellungen", "TX settings")}</h3>
        {#each tx as setting (setting.id)}
          <SettingRow
            {setting}
            {busy}
            hideReason={banner !== null && setting.locked === banner}
            error={errorFor(snapshot.deviceLog, setting.id, now)}
            onchange={(v) => onchange(setting.id, v)}
          />
        {/each}
      </section>

      <section class="card fold">
        <button class="fold-head" aria-expanded={open.readonly} onclick={() => (open.readonly = !open.readonly)}>
          <span class="label-caps">{t("Nur Anzeige", "Display only")}</span>
          <span class="chevron" class:up={open.readonly}>›</span>
        </button>
        {#if open.readonly}
          <div transition:slide={{ duration: 200 }}>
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
          </div>
        {/if}
      </section>

      <section class="card fold">
        <button class="fold-head" aria-expanded={open.info} onclick={() => (open.info = !open.info)}>
          <span class="label-caps">{t("Geräte-Info", "Device info")}</span>
          <span class="chevron" class:up={open.info}>›</span>
        </button>
        {#if open.info}
          <dl transition:slide={{ duration: 200 }}>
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
        {/if}
      </section>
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
  .chip.on {
    color: var(--text);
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
  .scroll {
    flex: 1 1 0;
    height: 0;
    min-height: 260px;
    overflow-y: auto;
    padding: 10px 6px 18px 0;
    margin-top: -8px;
    mask-image: linear-gradient(to bottom, transparent, #000 18px, #000 calc(100% - 26px), transparent);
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
    font-size: 20px;
    line-height: 1;
    color: var(--text-3);
    transform: rotate(90deg);
    transition: transform 200ms;
  }
  .chevron.up {
    transform: rotate(-90deg);
  }
  .fold dl {
    padding: 4px 0 12px;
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
