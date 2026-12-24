<script lang="ts">
  import { IS_WINDOWS, type ReceiverView, type Snapshot, type WriteLogEntry } from "../lib/types";
  import CheckList from "../lib/CheckList.svelte";
  import { t, locale } from "../lib/i18n.svelte";

  let { snapshot }: { snapshot: Snapshot } = $props();

  const linkText = (r: ReceiverView): string => {
    switch (r.link.kind) {
      case "open":
        return r.telemetryLive
          ? t("Offen, Statusdaten kommen an", "Open, status data arriving")
          : t("Offen, wartet auf Statusdaten", "Open, waiting for status data");
      case "opening":
        return t("Wird geöffnet …", "Opening …");
      case "permissionDenied":
        return t("Keine Berechtigung (udev-Regel fehlt)", "No permission (udev rule missing)");
      case "busy":
        return t("Von einem anderen Programm belegt", "In use by another program");
      case "noDriver":
        return t(
          "Noch ohne Treiber (Akku, Funk und Einstellungen nicht verfügbar)",
          "No driver yet (battery, radio and settings not available)",
        );
      case "failed":
        return t(`Gestört: ${r.link.message}`, `Faulty: ${r.link.message}`);
      case "unsupported":
        return t("Modell unbekannt, nur USB und Audio prüfbar", "Unknown model, only USB and audio can be checked");
    }
  };
  const time = (ms: number) => new Date(ms).toLocaleTimeString(locale());
  const tone = (e: WriteLogEntry) => (e.ok === null ? "busy" : e.ok ? "ok" : "err");
  const receiver = $derived(snapshot.receiver);
  const audioSystem = IS_WINDOWS ? t("Windows-Audio", "Windows audio") : "PipeWire";
</script>

<div class="page">
  <CheckList checks={snapshot.checks} />
  <div class="columns">
    <div class="left">
      <section class="card">
        <h3 class="label-caps">{t("Technik", "Technical")}</h3>
        <dl>
          <dt>{t("Empfänger", "Receiver")}</dt>
          <dd>{receiver ? `${receiver.name} · USB ${receiver.usbId} · Port ${receiver.key}` : t("Nicht angeschlossen", "Not connected")}</dd>
          {#if receiver}
            <dt>{t("Steuerschnittstelle", "Control interface")}</dt>
            <dd>{linkText(receiver)}</dd>
            {#if !IS_WINDOWS}
              <dt>{t("Soundkarte", "Sound card")}</dt>
              <dd class="num">{receiver.alsaCards.length ? receiver.alsaCards.map((c) => t(`ALSA-Karte ${c}`, `ALSA card ${c}`)).join(", ") : t("Noch keine", "None yet")}</dd>
            {/if}
          {/if}
          <dt>{t("Audiosystem", "Audio system")}</dt>
          <dd>
            {snapshot.audio.service.kind === "available"
              ? t(`${audioSystem} verbunden`, `${audioSystem} connected`)
              : snapshot.audio.service.kind === "connecting"
                ? t(`Verbinde mit ${audioSystem} …`, `Connecting to ${audioSystem} …`)
                : t(`${audioSystem} nicht erreichbar: ${snapshot.audio.service.reason}`, `${audioSystem} not reachable: ${snapshot.audio.service.reason}`)}
          </dd>
          <dt>{t("Standard-Mikrofon", "Default microphone")}</dt>
          <dd>{snapshot.audio.defaultInput ? `${snapshot.audio.defaultInput.description}${snapshot.audio.defaultInput.isDji ? "" : t(" (anderes Gerät)", " (other device)")}` : t("Keins festgelegt", "None set")}</dd>
          <dt>{t("Nimmt gerade auf", "Recording now")}</dt>
          <dd>{snapshot.audio.source?.captureApps.length ? snapshot.audio.source.captureApps.join(", ") : t("Kein anderes Programm", "No other program")}</dd>
          <dt>{t("DJI-Eingang", "DJI input")}</dt>
          <dd class="mono">{snapshot.audio.source?.nodeName ?? "–"}</dd>
          <dt>{t("Pegelmessung", "Level metering")}</dt>
          <dd>
            {snapshot.meter.kind === "running"
              ? t(
                  `Läuft · ${snapshot.meter.channels} Kanäle · ${snapshot.meter.rate / 1000} kHz`,
                  `Running · ${snapshot.meter.channels} channels · ${snapshot.meter.rate / 1000} kHz`,
                )
              : snapshot.meter.kind === "failed"
                ? t(`Fehlgeschlagen: ${snapshot.meter.message}`, `Failed: ${snapshot.meter.message}`)
                : snapshot.meter.kind === "starting"
                  ? t("Startet …", "Starting …")
                  : t("Aus (nur während das Fenster sichtbar ist)", "Off (only while the window is visible)")}
          </dd>
          {#if snapshot.usbWatchError}
            <dt>{t("USB-Überwachung", "USB monitoring")}</dt>
            <dd>{snapshot.usbWatchError}</dd>
          {/if}
          {#if snapshot.otherReceivers > 0}
            <dt>{t("Weitere Empfänger", "More receivers")}</dt>
            <dd>
              {t(
                `${snapshot.otherReceivers} weitere angeschlossen, angezeigt wird der erste`,
                `${snapshot.otherReceivers} more connected, showing the first one`,
              )}
            </dd>
          {/if}
        </dl>
      </section>
    </div>

    <section class="card protocol">
      <h3 class="label-caps">{t("Geräte-Protokoll", "Device log")}</h3>
      {#if snapshot.deviceLog.length}
        <ol class="log">
          {#each snapshot.deviceLog as entry (entry.request)}
            <li class={tone(entry)}>
              <span class="dot" aria-hidden="true"></span>
              <div class="what">
                <div class="line">
                  <b>{entry.label}</b>
                  <span class="change">{entry.from ?? "?"} → {entry.to}</span>
                  <span class="time num">{time(entry.unixMs)}</span>
                </div>
                <span class="summary">{entry.summary}</span>
                {#if entry.packet}
                  <code title={t("Befehl wie gesendet", "Command as sent")}>#{entry.seq} · {entry.packet}</code>
                {/if}
              </div>
            </li>
          {/each}
        </ol>
      {:else}
        <p class="empty">
          {t(
            "Noch keine Änderung am Gerät. MicDeck sendet nur, wenn du eine Einstellung umschaltest.",
            "No changes to the device yet. MicDeck only sends something when you switch a setting.",
          )}
        </p>
      {/if}
      {#if IS_WINDOWS}
        <p class="file">{t("Zeigt die letzten 30 Minuten.", "Shows the last 30 minutes.")}</p>
      {:else}
        <p class="file">{t("Die letzten 30 Minuten, auch in", "The last 30 minutes, also in")} <code>~/.local/state/micdeck/device-writes.log</code></p>
      {/if}
    </section>
  </div>

</div>

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 16px;
    align-items: stretch;
  }
  .left {
    display: grid;
    gap: 16px;
    align-content: start;
  }
  /* As tall as the left column: the list scrolls instead of growing the row. */
  .protocol {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .protocol .log {
    flex: 1 1 0;
    height: 0;
    min-height: 120px;
  }
  .log {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow: auto;
  }
  .log li {
    display: flex;
    gap: 12px;
    padding: 10px 0;
    border-top: 1px solid var(--line);
    --tone: var(--text-3);
  }
  .log li:first-child {
    border-top: 0;
    padding-top: 0;
  }
  .log li.ok {
    --tone: var(--ok);
  }
  .log li.err {
    --tone: var(--error);
  }
  .log li.busy {
    --tone: var(--warn);
  }
  .dot {
    flex: none;
    margin-top: 6px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--tone);
  }
  .what {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
    font-size: 14px;
  }
  .line {
    display: flex;
    gap: 10px;
    align-items: baseline;
  }
  .change {
    color: var(--text-2);
  }
  .time {
    margin-left: auto;
    font-size: 12px;
    color: var(--text-3);
  }
  .summary {
    font-size: 13px;
    color: var(--tone);
  }
  code {
    font-family: "JetBrains Mono", "DejaVu Sans Mono", monospace;
    font-size: 11.5px;
    color: var(--text-3);
    overflow-wrap: anywhere;
    user-select: text;
  }
  .empty,
  .file {
    margin: 0;
    font-size: 13px;
    color: var(--text-3);
  }
  .file {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  dl {
    margin: 0;
    display: grid;
    grid-template-columns: 150px 1fr;
    gap: 8px 18px;
    font-size: 14px;
  }
  dt {
    color: var(--text-3);
  }
  dd {
    margin: 0;
    color: var(--text-2);
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .mono {
    font-family: "JetBrains Mono", "DejaVu Sans Mono", monospace;
    font-size: 12.5px;
    user-select: text;
  }
  @media (max-width: 820px) {
    .columns {
      grid-template-columns: 1fr;
    }
  }
</style>
