<script lang="ts">
  import type { DeviceImages, LevelFrame, SetupStep, Snapshot } from "../lib/types";
  import type { DeviceName } from "../lib/api";
  import type { Page } from "../lib/Nav.svelte";
  import Stage from "../lib/Stage.svelte";
  import LevelMeter from "../lib/LevelMeter.svelte";
  import MuteButton from "../lib/MuteButton.svelte";
  import MicTest, { type ButtonPlace } from "../lib/MicTest.svelte";
  import QuickSettings from "../lib/QuickSettings.svelte";
  import SetupCard from "../lib/SetupCard.svelte";
  import { t } from "../lib/i18n.svelte";

  let {
    snapshot,
    level,
    images,
    labels,
    setup,
    now,
    ownPictures,
    actions,
    go,
  }: {
    snapshot: Snapshot;
    level: LevelFrame | null;
    images: DeviceImages;
    labels: string[];
    /** First-run steps still open. */
    setup: SetupStep[];
    now: number;
    /** The device pictures can be replaced. */
    ownPictures: boolean;
    actions: {
      toggleMute: () => void;
      startMicTest: () => void;
      stopMicTest: () => void;
      setSetting: (id: string, value: string) => void;
      setJack: (nodeName: string) => void;
      setImage: (device: DeviceName, file: File) => Promise<void>;
      resetImage: (device: DeviceName) => Promise<void>;
      runSetup: (step: SetupStep) => Promise<void>;
      setDefaultInput: () => Promise<void>;
    };
    go: (page: Page) => void;
  } = $props();

  const test = $derived(snapshot.audio.micTest);
  const muted = $derived(snapshot.audio.source?.muted ?? null);
  // The test takes the settings' place from the click until the session ends.
  let from = $state<ButtonPlace | null>(null);
  let closing = $state(false);
  let wasRunning = false;
  const kind = $derived(test.kind);
  const running = $derived(kind === "listening" || kind === "recording" || kind === "playing");
  /** Stopping a playback starts a new session: for a moment there is none. */
  const RESTART_MS = 400;
  $effect(() => {
    const ended = wasRunning && !running && kind === "idle";
    wasRunning = running;
    if (!ended) return;
    const timer = window.setTimeout(() => {
      if (from) closing = true;
    }, RESTART_MS);
    return () => window.clearTimeout(timer);
  });

  function startTest(place: ButtonPlace) {
    closing = false;
    from = place;
    actions.startMicTest();
  }
  function stopTest() {
    closing = true;
    actions.stopMicTest();
  }
  function closed() {
    from = null;
    closing = false;
  }
</script>

<div class="page">
  <SetupCard {snapshot} steps={setup} onrun={actions.runSetup} ondefault={actions.setDefaultInput} />
  <Stage {snapshot} {images} {level} {now} onsetting={actions.setSetting} onmute={actions.toggleMute} onjack={actions.setJack} onimage={ownPictures ? actions.setImage : undefined} onresetimage={actions.resetImage} />
  <div class="columns">
    <LevelMeter
      frame={level}
      meter={snapshot.meter}
      signal={snapshot.audio.signal}
      muted={muted === true}
      gain={snapshot.receiver?.gainDialDb ?? 0}
      {labels}
      source={snapshot.audio.source?.description ?? null}
      recording={snapshot.audio.source?.captureApps ?? []}
    >
      {#snippet side()}
        {#if muted !== null}
          <MuteButton {muted} onclick={actions.toggleMute} />
        {/if}
      {/snippet}
    </LevelMeter>
    <section class="card side" aria-label={t("Einstellungen", "Settings")}>
      <!-- The settings stay in place (hidden during the test), so the panel
           keeps its size; the test is laid over them. -->
      <div class="swap" class:away={from !== null && !closing} inert={from !== null}>
        <QuickSettings
          settings={snapshot.deviceSettings}
          log={snapshot.deviceLog}
          {now}
          onchange={actions.setSetting}
          onmore={() => go("device")}
          testable={snapshot.audio.source !== null && (!snapshot.simulated || import.meta.env.DEV)}
          ontest={startTest}
          usbOnly={snapshot.connection === "jack"}
        />
      </div>
      {#if from}
        <MicTest {test} frame={level} {from} {closing} onstop={stopTest} onagain={actions.startMicTest} onclosed={closed} />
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
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: 16px;
    align-items: stretch;
    /* Room for the circle of the microphone test. */
    min-height: 236px;
  }
  .side {
    position: relative;
    display: flex;
    flex-direction: column;
  }
  .swap {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    transition: opacity 360ms, visibility 360ms;
  }
  /* What the growing test runs over fades while it does, and comes back when
     the test shrinks. */
  .swap.away {
    opacity: 0;
    visibility: hidden;
  }
  @media (max-width: 820px) {
    .columns {
      grid-template-columns: 1fr;
    }
  }
</style>
