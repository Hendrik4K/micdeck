<script lang="ts">
  import type { AppSettingName, AppSettings } from "../lib/types";
  import Switch from "../lib/ui/Switch.svelte";
  import LangFlags from "../lib/LangFlags.svelte";
  import { t, type Lang } from "../lib/i18n.svelte";

  let {
    settings,
    onchange,
    onlanguage,
  }: {
    settings: AppSettings | null;
    onchange: (setting: AppSettingName, on: boolean) => void;
    onlanguage: (lang: Lang) => void;
  } = $props();

  const rows = $derived<{ id: AppSettingName; label: string; description: string }[]>([
    {
      id: "dockDictation",
      label: t("Diktat über das Ladecase (Claude)", "Dictation via the charging case (Claude)"),
      description: t(
        "Sender 1 aus dem Ladecase nehmen startet das Diktat in der Claude-App. Zurücklegen beendet es und schickt die Nachricht ab.",
        "Taking transmitter 1 out of the charging case starts dictation in the Claude app. Putting it back ends it and sends the message.",
      ),
    },
    {
      id: "dockMute",
      label: t("Im Ladecase stumm", "Mute in the charging case"),
      description: t(
        "Schaltet den DJI-Eingang stumm, solange Sender 1 im Ladecase liegt. Will ein Programm aufnehmen, etwa der Browser, gibt MicDeck das Mikrofon dafür kurz frei, meldet das und schaltet danach wieder stumm.",
        "Mutes the DJI input while transmitter 1 sits in the charging case. If a program wants to record, the browser for example, MicDeck briefly releases the microphone, says so, and mutes it again afterwards.",
      ),
    },
    {
      id: "autostart",
      label: t("Beim Anmelden starten", "Start at login"),
      description: t(
        "Startet MicDeck nach dem Anmelden im Hintergrund, nur mit dem Symbol im Panel.",
        "Starts MicDeck in the background after login, with just the icon in the panel.",
      ),
    },
  ]);
</script>

<div class="page">
  <section class="card">
    <h3 class="label-caps">MicDeck</h3>
    {#if settings}
      <div class="row">
        <div class="text">
          <span class="label">{t("Sprache", "Language")}</span>
          <span class="desc">{t("Gilt für das Fenster, das Panel-Menü und die Hinweise.", "Applies to the window, the panel menu and notifications.")}</span>
        </div>
        <LangFlags {onlanguage} />
      </div>
      {#each rows as row (row.id)}
        {@const locked = row.id === "autostart" && !settings.autostartAvailable}
        <div class="row" class:locked>
          <div class="text">
            <span class="label">{row.label}</span>
            <span class="desc">{row.description}</span>
            {#if locked}<span class="why">{t("Nur in der installierten App, nicht im Entwicklungsmodus.", "Only in the installed app, not in development mode.")}</span>{/if}
          </div>
          <Switch checked={settings[row.id]} disabled={locked} label={row.label} onchange={(on) => onchange(row.id, on)} />
        </div>
      {/each}
      <p class="note">{t("Dieselben Schalter findest du im Menü des Panel-Symbols.", "You find the same switches in the panel icon's menu.")}</p>
    {:else}
      <p class="note">{t("Lade …", "Loading …")}</p>
    {/if}
  </section>

  <section class="card about">
    <h3 class="label-caps">{t("Über", "About")}</h3>
    <p><b>MicDeck {__APP_VERSION__}</b> · {t("Begleit-App für das DJI Mic Mini unter Linux", "Companion app for the DJI Mic Mini on Linux")}</p>
    <p>
      {t(
        "Läuft komplett lokal: keine Konten, keine Cloud, keine Telemetrie. Ton wird nur für die Pegelanzeige und den Mikrofontest im Arbeitsspeicher verarbeitet und nie gespeichert.",
        "Runs entirely locally: no accounts, no cloud, no telemetry. Sound is processed in memory only for the level meter and the microphone test, and never stored.",
      )}
    </p>
    <p class="small">{t("Kein offizielles DJI-Produkt. Lizenz: MIT oder Apache-2.0.", "Not an official DJI product. License: MIT or Apache-2.0.")}</p>
  </section>
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 14px 0;
    border-top: 1px solid var(--line);
  }
  .row:first-of-type {
    border-top: 0;
    padding-top: 2px;
  }
  .text {
    flex: 1;
    display: grid;
    gap: 2px;
  }
  .label {
    font-size: 15.5px;
    font-weight: 600;
  }
  .desc {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .locked .label {
    color: var(--text-2);
  }
  .why {
    font-size: 12px;
    color: var(--text-3);
  }
  .note {
    margin: 10px 0 0;
    font-size: 12.5px;
    color: var(--text-3);
  }
  .about p {
    margin: 0 0 8px;
    font-size: 14px;
    color: var(--text-2);
  }
  .about b {
    color: var(--text);
  }
  .about .small {
    font-size: 12.5px;
    color: var(--text-3);
    margin: 0;
  }
</style>
