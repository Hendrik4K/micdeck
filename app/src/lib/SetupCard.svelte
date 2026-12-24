<script lang="ts">
  import type { SetupStep, Snapshot } from "./types";
  import { t } from "./i18n.svelte";

  let {
    snapshot,
    steps,
    onrun,
    ondefault,
  }: {
    snapshot: Snapshot;
    /** Steps the backend says are still open. */
    steps: SetupStep[];
    onrun: (step: SetupStep) => Promise<void>;
    /** Make the DJI input the default microphone. */
    ondefault: () => Promise<void>;
  } = $props();

  type Item = { id: SetupStep | "defaultInput"; title: string; text: string; button: string };

  const HIDE_KEY = "micdeck.setup.hidden";
  let hidden = $state(read());
  let busy = $state<string | null>(null);
  let errors = $state<Record<string, string>>({});

  function read(): boolean {
    try {
      return localStorage.getItem(HIDE_KEY) === "1";
    } catch {
      return false;
    }
  }

  function hide() {
    hidden = true;
    try {
      localStorage.setItem(HIDE_KEY, "1");
    } catch {
      /* only a convenience */
    }
  }

  // The DJI input is there but another microphone is Linux's default.
  const needsDefault = $derived(
    snapshot.audio.source !== null && snapshot.audio.defaultInput !== null && !snapshot.audio.defaultInput.isDji,
  );

  const items = $derived.by(() => {
    const list: Item[] = [];
    if (steps.includes("usbRule"))
      list.push({
        id: "usbRule",
        title: t("USB-Berechtigung", "USB permission"),
        text: t(
          "Damit MicDeck Funkverbindung, Akku und Einstellungen des Empfängers lesen darf. Fragt einmal nach deinem Passwort.",
          "Lets MicDeck read the receiver's radio link, battery and settings. Asks for your password once.",
        ),
        button: t("Einrichten", "Set up"),
      });
    // Windows loads no driver for the receiver's control interface by itself.
    if (snapshot.receiver?.link.kind === "noDriver")
      list.push({
        id: "controlDriver",
        title: t("Akku, Funk und Einstellungen", "Battery, radio link and settings"),
        text: t(
          "Dafür nutzt MicDeck einen Treiber, den Windows schon mitbringt, nur für die Steuerung des Empfängers. Der Ton bleibt, wie er ist. Windows fragt einmal nach Administratorrechten. Bitte nicht während einer Aufnahme.",
          "For these MicDeck uses a driver Windows already includes, only for the receiver's control interface. Sound stays as it is. Windows asks for administrator rights once. Please not while recording.",
        ),
        button: t("Einrichten", "Set up"),
      });
    if (needsDefault)
      list.push({
        id: "defaultInput",
        title: t("Standard-Mikrofon", "Default microphone"),
        text: t(
          "Programme wie Discord oder der Browser nehmen dann automatisch das DJI Mic Mini.",
          "Programs like Discord or the browser then use the DJI Mic Mini automatically.",
        ),
        button: t("DJI als Standard", "Make DJI default"),
      });
    if (steps.includes("panelApplet"))
      list.push({
        id: "panelApplet",
        title: t("Panel-Symbol", "Panel icon"),
        text: t(
          "Zeigt unten im Panel, ob alles bereit ist, mit Pegel und Schaltern im Menü.",
          "Shows in the panel whether everything is ready, with level and switches in its menu.",
        ),
        button: t("Hinzufügen", "Add"),
      });
    if (steps.includes("startMenu"))
      list.push({
        id: "startMenu",
        title: t("Startmenü", "Start menu"),
        text: t(
          "Nimmt MicDeck ins Startmenü auf, damit du die AppImage-Datei nicht suchen musst.",
          "Adds MicDeck to the start menu, so you don't have to look for the AppImage file.",
        ),
        button: t("Aufnehmen", "Add"),
      });
    return list;
  });

  async function go(item: Item) {
    busy = item.id;
    errors = { ...errors, [item.id]: "" };
    try {
      if (item.id === "defaultInput") await ondefault();
      else await onrun(item.id);
    } catch (e) {
      errors = { ...errors, [item.id]: String(e) };
    } finally {
      busy = null;
    }
  }
</script>

{#if !hidden && items.length > 0}
  <section class="card setup">
    <div class="top">
      <h3 class="label-caps">{t("Einrichtung", "Setup")}</h3>
      <button class="later" onclick={hide}>{t("Ausblenden", "Hide")}</button>
    </div>
    {#each items as item (item.id)}
      <div class="row">
        <div class="text">
          <span class="title">{item.title}</span>
          <span class="desc">{item.text}</span>
          {#if errors[item.id]}<span class="err">{errors[item.id]}</span>{/if}
        </div>
        <button class="go" disabled={busy !== null} onclick={() => go(item)}>
          {busy === item.id ? "…" : item.button}
        </button>
      </div>
    {/each}
  </section>
{/if}

<style>
  .setup {
    border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent);
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .later {
    font: inherit;
    font-size: 12.5px;
    color: var(--text-3);
    background: none;
    border: 0;
    cursor: pointer;
  }
  .later:hover {
    color: var(--text-2);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 12px 0;
    border-top: 1px solid var(--line);
  }
  .row:first-of-type {
    border-top: 0;
  }
  .text {
    flex: 1;
    display: grid;
    gap: 2px;
  }
  .title {
    font-size: 15px;
    font-weight: 600;
  }
  .desc {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .err {
    font-size: 12.5px;
    color: var(--error);
  }
  .go {
    flex: none;
    font: inherit;
    font-size: 13.5px;
    font-weight: 650;
    padding: 8px 14px;
    border-radius: 10px;
    border: 0;
    color: var(--accent-ink);
    background: var(--accent);
    cursor: pointer;
  }
  .go:disabled {
    opacity: 0.6;
    cursor: default;
  }
</style>
