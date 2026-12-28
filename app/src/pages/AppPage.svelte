<script lang="ts">
  import { IS_WINDOWS, OS_NAME, type AppSettingName, type AppSettings, type AudioView } from "../lib/types";
  import type { WindowMode } from "../lib/api";
  import Segmented from "../lib/ui/Segmented.svelte";
  import Slider from "../lib/ui/Slider.svelte";
  import Switch from "../lib/ui/Switch.svelte";
  import LangFlags from "../lib/LangFlags.svelte";
  import { t, type Lang } from "../lib/i18n.svelte";

  let {
    settings,
    audio,
    hasStatus,
    onchange,
    onvolume,
    onduck,
    onlanguage,
    oninput,
    windowMode,
    onwindowmode,
    ownPictures,
    onownpictures,
  }: {
    settings: AppSettings | null;
    audio: AudioView;
    /** The receiver reports its status (on Windows only with its driver). */
    hasStatus: boolean;
    onchange: (setting: AppSettingName, on: boolean) => void;
    /** Windows: how loud the mute sound is, 0 to 100. */
    onvolume: (volume: number) => void;
    /** Windows: how far other programs are turned down, 0 to 100. */
    onduck: (amount: number) => void;
    onlanguage: (lang: Lang) => void;
    oninput: (nodeName: string) => Promise<void>;
    windowMode: WindowMode;
    onwindowmode: (mode: WindowMode) => void;
    /** Resting on a device picture offers to replace it. */
    ownPictures: boolean;
    onownpictures: (on: boolean) => void;
  } = $props();

  const windowModes = $derived([
    {
      value: "small",
      label: t("Klein", "Small"),
      description: t("Das Fenster ist überall so groß wie die Startseite. Längere Seiten scrollen.", "The window is as large as the start page everywhere. Longer pages scroll."),
    },
    {
      value: "fit",
      label: t("Anpassen", "Fit"),
      description: t("Das Fenster passt seine Höhe weich an jede Seite an.", "The window glides to the height of each page."),
    },
    {
      value: "custom",
      label: t("Eigene Größe", "Custom"),
      description: t("Zieh das Fenster, wie du es haben willst. Breite und Höhe bleiben, auch beim nächsten Start.", "Pull the window to any size you like. Width and height stay, also after the next start."),
    },
  ]);

  let inputError = $state<string | null>(null);
  async function pickInput(e: Event) {
    const select = e.currentTarget as HTMLSelectElement;
    inputError = null;
    try {
      await oninput(select.value);
    } catch (err) {
      inputError = err instanceof Error ? err.message : String(err);
      select.value = audio.defaultInput?.nodeName ?? "";
    }
  }

  // Left out on Windows on purpose: dictation presses keys in another
  // program. Muting in the case needs to know where the transmitter is, so
  // only with the receiver's status.
  const hiddenOnWindows = $derived<AppSettingName[]>(["dockDictation", ...(hasStatus ? [] : ["dockMute" as const])]);
  const allRows = $derived<{ id: AppSettingName; label: string; description: string }[]>([
    {
      id: "dockDictation",
      label: t("Diktat über das Ladecase (Claude)", "Dictation via the charging case (Claude)"),
      description: t(
        "Sender 1 aus dem Ladecase nehmen startet das Diktat in der Claude-App. Zurücklegen beendet es und schickt die Nachricht ab.",
        "Taking transmitter 1 out of the charging case starts dictation in the Claude app. Putting it back ends it and sends the message.",
      ),
    },
    {
      id: "muteSound",
      label: t("Ton beim Stummschalten", "Sound when muting"),
      description: t(
        "Ein kurzer Ton sagt dir, was gerade passiert ist: abwärts heißt stumm, aufwärts heißt wieder an. Beim Verstellen der Lautstärke hörst du ihn einmal.",
        "A short sound tells you what just happened: falling means muted, rising means live again. You hear it once whenever you change its volume.",
      ),
    },
    {
      id: "duckOthers",
      label: t("Andere Programme leiser, wenn jemand spricht", "Turn others down while somebody speaks"),
      description: t(
        "Spricht jemand in Discord, Teams, Zoom oder antwortet Claude, werden Musik, Videos und Spiele leiser. Danach geht alles auf die alte Lautstärke zurück. Läuft Kopfhörerpegel, übernimmt es das, und MicDeck lässt die Lautstärken in Ruhe.",
        "When somebody speaks in Discord, Teams or Zoom, or Claude answers, music, videos and games get quieter. Afterwards everything returns to its old volume. While Kopfhörerpegel is running, it takes care of this and MicDeck leaves the volumes alone.",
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
      label: IS_WINDOWS ? t("Mit Windows starten", "Start with Windows") : t("Beim Anmelden starten", "Start at login"),
      description: IS_WINDOWS
        ? t(
            "Startet MicDeck nach dem Anmelden im Hintergrund, nur mit dem Symbol in der Taskleiste.",
            "Starts MicDeck in the background after you sign in, with just the icon in the taskbar.",
          )
        : t(
            "Startet MicDeck nach dem Anmelden im Hintergrund, nur mit dem Symbol im Panel.",
            "Starts MicDeck in the background after login, with just the icon in the panel.",
          ),
    },
  ]);
  const rows = $derived(allRows.filter((r) => (IS_WINDOWS ? !hiddenOnWindows.includes(r.id) : r.id !== "muteSound" && r.id !== "duckOthers")));
</script>

<div class="page">
  <!-- No heading: the tab above says it already. -->
  <section class="card" aria-label="MicDeck">
    {#if settings}
      <div class="row">
        <div class="text">
          <span class="label">{t("Sprache", "Language")}</span>
          <span class="desc">{IS_WINDOWS
            ? t("Gilt für das Fenster, das Menü des Tray-Symbols und die Hinweise.", "Applies to the window, the tray icon's menu and notifications.")
            : t("Gilt für das Fenster, das Panel-Menü und die Hinweise.", "Applies to the window, the panel menu and notifications.")}</span>
        </div>
        <LangFlags {onlanguage} />
      </div>
      <div class="row">
        <div class="text">
          <span class="label">{t("Audioeingang", "Audio input")}</span>
          <span class="desc">{t(`Das Standard-Mikrofon von ${OS_NAME}: Programme nehmen von hier auf, wenn du nichts anderes wählst.`, `${OS_NAME}'s default microphone: programs record from it unless you pick another one.`)}</span>
          {#if inputError}<span class="why err">{inputError}</span>{/if}
        </div>
        <select class="input" value={audio.defaultInput?.nodeName ?? ""} disabled={audio.inputs.length === 0} onchange={pickInput} aria-label={t("Audioeingang", "Audio input")}>
          {#if !audio.defaultInput}<option value="" disabled>{t("Keins festgelegt", "None set")}</option>{/if}
          {#each audio.inputs as input (input.nodeName)}
            <option value={input.nodeName}>{input.description}{input.isDji ? " · DJI" : ""}</option>
          {/each}
        </select>
      </div>
      {#each rows as row (row.id)}
        {@const locked = row.id === "autostart" && !settings.autostartAvailable}
        <div class="row" class:locked>
          <div class="text">
            <span class="label">{row.label}</span>
            <span class="desc">{row.description}</span>
            {#if row.id === "muteSound" && settings.muteSound}
              <Slider value={settings.muteSoundVolume} label={t("Lautstärke des Tons", "Volume of the sound")} onchange={onvolume} />
            {/if}
            {#if row.id === "duckOthers" && settings.duckOthers}
              <Slider value={settings.duckAmount} label={t("Wie weit andere Programme leiser werden", "How far other programs are turned down")} onchange={onduck} />
              {#if settings.duckYields}<span class="why">{t("Gerade übernimmt das Kopfhörerpegel, mit seiner eigenen Einstellung.", "Kopfhörerpegel is doing this right now, with its own setting.")}</span>{/if}
            {/if}
            {#if locked}<span class="why">{t("Nur in der installierten App, nicht im Entwicklungsmodus.", "Only in the installed app, not in development mode.")}</span>{/if}
          </div>
          <Switch checked={settings[row.id]} disabled={locked} label={row.label} onchange={(on) => onchange(row.id, on)} />
        </div>
      {/each}
      <div class="row">
        <div class="text">
          <span class="label">{t("Fenstergröße", "Window size")}</span>
          <span class="desc">{windowModes.find((m) => m.value === windowMode)?.description}</span>
        </div>
        <Segmented options={windowModes} value={windowMode} label={t("Fenstergröße", "Window size")} onchange={(m) => onwindowmode(m as WindowMode)} />
      </div>
      <div class="row">
        <div class="text">
          <span class="label">{t("Eigene Bilder hochladen", "Upload your own pictures")}</span>
          <span class="desc">{t("Bleib etwa 5 Sekunden mit der Maus auf einem Gerätebild, dann kannst du es austauschen. Ausgeschaltet passiert dort nichts, und eingesetzte Bilder bleiben.", "Rest the pointer on a device picture for about 5 seconds to replace it. Turned off, nothing happens there, and pictures you put in stay.")}</span>
        </div>
        <Switch checked={ownPictures} label={t("Eigene Bilder hochladen", "Upload your own pictures")} onchange={onownpictures} />
      </div>
      {#if !IS_WINDOWS}
        <p class="note">{t("Dieselben Schalter findest du im Menü des Panel-Symbols.", "You find the same switches in the panel icon's menu.")}</p>
      {/if}
    {:else}
      <p class="note">{t("Lade …", "Loading …")}</p>
    {/if}
  </section>

  <section class="card about">
    <h3 class="label-caps">{t("Über", "About")}</h3>
    <p><b>MicDeck {__APP_VERSION__}</b> · {t(`Begleit-App für das DJI Mic Mini unter ${OS_NAME}`, `Companion app for the DJI Mic Mini on ${OS_NAME}`)}</p>
    <p>
      {t(
        "Läuft komplett lokal: keine Konten, keine Cloud, keine Telemetrie. Ton wird nur für die Pegelanzeige und den Mikrofontest im Arbeitsspeicher verarbeitet und nie gespeichert.",
        "Runs entirely locally: no accounts, no cloud, no telemetry. Sound is processed in memory only for the level meter and the microphone test, and never stored.",
      )}
      {#if IS_WINDOWS}
        {t("Ins Internet geht MicDeck nur, wenn du im Rechtsklick-Menü auf die Version klickst: Dann fragt es GitHub nach der neuesten.", "MicDeck only goes online when you click the version in the right-click menu: then it asks GitHub for the newest one.")}
      {/if}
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
  .err {
    color: var(--error);
  }
  .input {
    max-width: 280px;
    padding: 7px 10px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: var(--surface-3);
    color: var(--text);
    font: inherit;
    font-size: 13.5px;
  }
  .input:focus-visible {
    outline: 2px solid var(--accent, var(--ok));
    outline-offset: 1px;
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
