<script lang="ts">
  import { onMount, untrack, type Snippet } from "svelte";
  import { fade } from "svelte/transition";
  import { FLOOR_DBFS, type LevelFrame, type MeterState, type SignalView } from "./types";
  import { ownFrame } from "./api";
  import CubeText from "./CubeText.svelte";
  import { locale, t } from "./i18n.svelte";
  import { QUIET_AFTER_S, SOUND_FROM } from "./levelCard";
  import { animate, pace, stopAnimating } from "./pace.svelte";

  let {
    frame,
    meter,
    signal,
    labels,
    source = null,
    recording = [],
    testable = false,
    muted = false,
    side,
    onTest,
  }: {
    frame: LevelFrame | null;
    meter: MeterState;
    signal: SignalView;
    labels: string[];
    /** Name of the measured input, for the subtitle. */
    source?: string | null;
    /** Other programs recording from it right now. */
    recording?: string[];
    /** A microphone test can run (real DJI input, not demo data). */
    testable?: boolean;
    /** The input is muted: the last peak goes at once. */
    muted?: boolean;
    /** Top right, from the −24 mark to the end of the readouts (the mute button). */
    side?: Snippet;
    /** Opens the microphone test; `undefined` hides the button. */
    onTest?: () => void;
  } = $props();

  const MIN_DB = -60;
  const FALL_DB_PER_S = 24;
  /** The bar glides up to a new peak instead of jumping: most of the way in
   *  about 0.1 s, and all of it (never short of the peak) within 0.2 s. */
  const RISE_TAU_S = 0.045;
  const RISE_MIN_DB_PER_S = 60;
  /** The peak mark stays at the maximum this long, then sinks slowly. */
  const HOLD_MS = 1200;
  const HOLD_FALL_DB_PER_S = 9;
  /** Peak mark and number fade this long once there is no sound any more;
   *  afterwards the mark starts over at the bar. */
  const FADE_MS = 400;
  /** Text updates per second: slow enough to read the numbers counting down. */
  const READOUT_HZ = 20;
  const STALE_MS = 300;
  const TICKS = [-48, -36, -24, -18, -12, -6, 0];

  let shown = $state<number[]>([]);
  let held = $state<number[]>([]);
  let counted = $state<number[]>([]);
  /** Channels whose last sound is long gone: no peak mark, no number. */
  let quiet = $state<boolean[]>([]);
  let latest: LevelFrame | null = null;
  let receivedAt = 0;
  let heldAt: number[] = [];
  let soundAt: number[] = [];
  let quietAt: number[] = [];
  /** Where the bar is heading: the last peak, sinking once the bar got there. */
  let aim: number[] = [];

  $effect(() => {
    if (frame) {
      latest = frame;
      receivedAt = performance.now();
      if (frame.peakDbfs.some((db) => db > MIN_DB)) untrack(() => animate(step));
    }
  });

  const running = $derived(meter.kind === "running");
  const channels = $derived(meter.kind === "running" ? Math.max(1, meter.channels) : labels.length || 2);

  let last = 0;
  let textAt = 0;
  function step(now: number) {
    const dt = Math.min(0.1, (now - last) / 1000);
    last = now;
    const fresh = latest && now - receivedAt < STALE_MS;
    const nextShown: number[] = [];
    const nextHeld: number[] = [];
    const nextQuiet: boolean[] = [];
    let still = true;
    for (let c = 0; c < channels; c++) {
      const target = fresh ? (latest!.peakDbfs[c] ?? FLOOR_DBFS) : FLOOR_DBFS;
      const previous = shown[c] ?? FLOOR_DBFS;
      const goal = Math.max(target, previous >= (aim[c] ?? FLOOR_DBFS) ? previous - FALL_DB_PER_S * dt : aim[c]);
      aim[c] = goal;
      let value = goal;
      if (goal > previous) {
        // Below the scale there is nothing to see: start at its left end.
        const from = Math.max(previous, Math.min(goal, MIN_DB));
        const glide = (goal - from) * (1 - Math.exp(-dt / RISE_TAU_S));
        value = Math.min(goal, from + Math.max(glide, RISE_MIN_DB_PER_S * dt));
      }
      nextShown.push(value);
      // Peak hold: the bar pushes the mark along; otherwise the mark waits,
      // then sinks slowly.
      let h = held[c] ?? FLOOR_DBFS;
      if (value >= h) {
        h = value;
        heldAt[c] = now;
      } else if (now - (heldAt[c] ?? 0) > HOLD_MS) {
        h -= HOLD_FALL_DB_PER_S * dt;
        if (h < MIN_DB) h = FLOOR_DBFS;
        h = Math.max(h, value);
      }
      if (target >= SOUND_FROM) soundAt[c] = now;
      const since = now - (soundAt[c] ?? -Infinity);
      const old = !running || muted || since > QUIET_AFTER_S * 1000;
      nextQuiet.push(old);
      if (old && (quiet[c] ?? true)) {
        // Faded out: nothing of the old peak may come back with new sound.
        if (now - (quietAt[c] ?? -Infinity) > FADE_MS) h = value;
      } else if (old) quietAt[c] = now;
      nextHeld.push(h);
      // Left of the scale and faded out: there is nothing more to draw.
      still &&= value <= MIN_DB && h <= MIN_DB && old && now - (quietAt[c] ?? -Infinity) > FADE_MS;
    }
    shown = nextShown;
    held = nextHeld;
    if (nextQuiet.some((q, c) => q !== quiet[c]) || nextQuiet.length !== quiet.length) {
      quiet = nextQuiet;
      textAt = 0;
    }
    if (now - textAt >= 1000 / READOUT_HZ) {
      textAt = now;
      // The number follows the mark, up and down through every value.
      // While it fades it keeps its last value.
      counted = nextHeld.map((h, c) => (nextQuiet[c] ? (counted[c] ?? h) : h));
    }
    return !still;
  }
  onMount(() => () => stopAnimating(step));
  $effect(() => {
    void [running, muted, channels];
    untrack(() => animate(step));
  });

  // "L" and "R" on Windows; a click on either writes both out, and MicDeck
  // remembers it. The bars use the room that leaves.
  const NAMES_KEY = "micdeck.channelNames";
  const initials = $derived(labels.map((l) => l.match(/· ([LR])$/)?.[1] ?? l.charAt(0)));
  const shortable = $derived(ownFrame && labels.length === 2 && initials[0] !== initials[1]);
  let long = $state(readLong());
  const compact = $derived(shortable && !long);
  function readLong() {
    try {
      return localStorage.getItem(NAMES_KEY) === "long";
    } catch {
      return false;
    }
  }
  function switchNames() {
    long = !long;
    try {
      localStorage.setItem(NAMES_KEY, long ? "long" : "short");
    } catch {
      // Not remembered then; the click still works.
    }
  }

  const fraction = (db: number) => Math.min(1, Math.max(0, (db - MIN_DB) / -MIN_DB));
  const readout = (db: number | undefined) =>
    db === undefined || db <= MIN_DB
      ? "−∞"
      : db.toLocaleString(locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 }).replace("-", "−");
  const signed = (db: number) => (db < 0 ? `−${-db}` : `${db}`);
  /** Short enough to sit at the start of the bars, left of the −48 mark. */
  /** "Normale Sprechlautstärke" (or its English counterpart) becomes "Normal". */
  const short = (label: string) => (/^normal/i.test(label) ? "Normal" : label);
  const loudness = $derived.by(() => {
    if (signal.status === "present") return signal.loudness ? short(signal.loudness) : null;
    if (signal.status === "silent") return t("Stille", "Silence");
    return null;
  });

  const overlay = $derived.by(() => {
    if (pace.rest === "fullscreen") return t("Anzeige pausiert – ein anderes Programm läuft im Vollbild", "Display paused – another program runs in full screen");
    switch (meter.kind) {
      case "off":
        return t("Pegelmessung aus – wartet auf den DJI-Audioeingang", "Level meter off – waiting for the DJI audio input");
      case "starting":
        return t("Messung startet …", "Meter starting …");
      case "failed":
        return t(`Messung fehlgeschlagen: ${meter.message}`, `Metering failed: ${meter.message}`);
      default:
        return null;
    }
  });
</script>

<section class="card meter" class:compact>
  <header class="card-head">
    <div class="grow">
      <h2>{t("Audio-Monitor", "Audio monitor")}</h2>
      <!-- While a program records, its name takes the place of the source. -->
      <p class="sub">
        {#if recording.length}
          <span class="rec" in:fade={{ duration: 200 }} title={t("Diese Programme nehmen gerade vom DJI-Mikrofon auf", "These programs are recording from the DJI mic right now")}>
            <i></i>{recording.join(", ")} {recording.length > 1 ? t("nehmen auf", "are recording") : t("nimmt auf", "is recording")}
          </span>
        {:else}
          <span in:fade={{ duration: 200 }}>{source ? `${source} – ${t("Live-Pegel", "live level")}` : t("Live-Pegel des DJI-Eingangs", "Live level of the DJI input")}</span>
        {/if}
      </p>
    </div>
    {#if frame?.simulated}<span class="sim">{t("Simuliert", "Simulated")}</span>{/if}
    {#if side}<div class="side">{@render side()}</div>{/if}
  </header>

  <div class="body">
    <div class="rows" class:idle={overlay !== null}>
      {#each Array.from({ length: channels }, (_, i) => i) as c (c)}
        <div class="row">
          {#if shortable}
            <button
              class="name"
              aria-label={labels[c]}
              title={long ? t("Klicken: nur L und R zeigen", "Click: show just L and R") : t("Klicken: ausgeschrieben zeigen", "Click: show the full names")}
              onclick={switchNames}
            >
              <span class:shown={compact} aria-hidden="true">{initials[c]}</span>
              <span class:shown={!compact} aria-hidden="true">{labels[c]}</span>
            </button>
          {:else}
            <span class="name">{labels[c] ?? `${t("Kanal", "Channel")} ${c + 1}`}</span>
          {/if}
          <div class="track" title={t("Spitzenpegel, gemessen am PC", "Peak level, measured on the PC")}>
            <div
              class="fill"
              style:clip-path="inset(0 {(1 - fraction(shown[c] ?? FLOOR_DBFS)) * 100}% 0 0 round 999px)"
            ></div>
            <div class="hold" class:quiet={quiet[c] ?? true} style:left="{fraction(held[c] ?? FLOOR_DBFS) * 100}%"></div>
          </div>
          <span class="db num" class:quiet={quiet[c] ?? true}>
            <span class="value"><span class="peak">{readout(counted[c])}</span><span class="none">–</span></span><small>dBFS</small>
          </span>
        </div>
      {/each}
      {#if overlay}
        <div class="overlay">{overlay}</div>
      {/if}
    </div>
    <!-- Below the bars: how loud on the left, the scale, the average on the right. -->
    <div class="row scale-row" title={t("Gleitender Mittelwert der letzten Sekunden", "Moving average of the last few seconds")}>
      <span></span>
      <div class="scale" aria-hidden="true">
        {#if loudness}
          <span class="loud" class:warn={signal.status === "silent"}><CubeText text={loudness} value={signal.status === "silent" ? -Infinity : (signal.loudnessDbfs ?? 0)} /></span>
        {/if}
        {#each TICKS as tk (tk)}
          <span class="tick" style:left="{fraction(tk) * 100}%">{tk === 0 ? "0" : String(tk).replace("-", "−")}</span>
        {/each}
      </div>
      <span class="avg num">
        {#if signal.status === "present" && signal.loudnessDbfs !== null}Ø {signed(signal.loudnessDbfs)} dB{/if}
      </span>
    </div>
  </div>

  {#if onTest}
    <footer>
      <button class="btn test" disabled={!testable} onclick={onTest} title={t("Sprechen, anhören, nachjustieren", "Speak, listen, fine-tune")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6" /><circle class="dot" cx="8" cy="8" r="2.6" /></svg>
        {t("Mikrofon testen", "Test microphone")}
      </button>
    </footer>
  {/if}
</section>

<style>
  .meter {
    /* Bars, scale and mute button share these columns. */
    --name: 82px;
    --db: 100px;
    --gap: 14px;
    display: flex;
    flex-direction: column;
  }
  .meter.compact {
    --name: 14px;
  }
  .card-head {
    margin-bottom: 0;
  }
  .sim {
    font-size: 11px;
    font-weight: 600;
    color: var(--warn);
    border: 1px solid color-mix(in srgb, var(--warn) 50%, transparent);
    border-radius: 6px;
    padding: 1px 6px;
  }
  .rec {
    font-weight: 600;
    color: var(--error);
  }
  .rec i {
    display: inline-block;
    margin-right: 6px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--error);
    animation: blink 1.4s ease-in-out infinite;
  }
  @keyframes blink {
    50% {
      opacity: 0.3;
    }
  }

  .body {
    margin: auto 0;
    padding-top: 14px;
    display: grid;
    gap: 9px;
  }
  /* From the −24 mark (60 % of the scale) to the right edge of the readouts. */
  .side {
    flex: none;
    width: calc((100% - var(--name) - 2 * var(--gap) - var(--db)) * 0.4 + var(--gap) + var(--db));
    transition: width 260ms cubic-bezier(0.3, 0.7, 0.2, 1);
  }
  .rows {
    position: relative;
    display: grid;
    gap: 16px;
  }
  .row {
    display: grid;
    grid-template-columns: var(--name) 1fr var(--db);
    gap: var(--gap);
    align-items: center;
    transition: grid-template-columns 260ms cubic-bezier(0.3, 0.7, 0.2, 1);
  }
  .name {
    color: var(--text);
    font-size: 15px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  button.name {
    position: relative;
    display: grid;
    padding: 0;
    border: 0;
    border-radius: 4px;
    background: none;
    font-family: inherit;
    text-align: left;
    overflow: visible;
    cursor: pointer;
    transition: color 140ms;
  }
  /* A larger target than the single letter. */
  button.name::before {
    content: "";
    position: absolute;
    inset: -8px -10px;
  }
  button.name:hover {
    color: var(--state);
  }
  button.name:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 4px;
  }
  button.name span {
    grid-area: 1 / 1;
    width: 0;
    opacity: 0;
    transition: opacity 120ms;
  }
  button.name span.shown {
    opacity: 1;
    transition: opacity 180ms 100ms;
  }
  .track {
    position: relative;
    height: 24px;
    border-radius: 999px;
    background: var(--surface-3);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .fill {
    position: absolute;
    inset: 0;
    border-radius: 999px;
    /* Fixed to the dB scale (−60…0 dBFS) and revealed by clip-path, so the
       colours stay put: green up to −18, yellow to −6, red above. */
    background: linear-gradient(
      90deg,
      var(--accent-deep) 0%,
      var(--accent) 66%,
      var(--warn) 72%,
      var(--warn) 88%,
      var(--error) 92%
    );
    will-change: clip-path;
  }
  .hold {
    position: absolute;
    top: 3px;
    bottom: 3px;
    width: 3px;
    margin-left: -1.5px;
    border-radius: 2px;
    background: #e9fff2;
    box-shadow: 0 0 6px rgba(47, 227, 138, 0.8);
  }
  /* Slow out, at once back in. */
  .hold.quiet,
  .db.quiet .peak {
    opacity: 0;
    transition: opacity 400ms ease;
  }
  .db .value {
    display: inline-grid;
    justify-items: end;
  }
  .db .value > span {
    grid-area: 1 / 1;
  }
  .db .none {
    opacity: 0;
  }
  .db.quiet .none {
    opacity: 1;
    transition: opacity 260ms 200ms ease;
  }
  .db {
    text-align: right;
    font-size: 18px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
  }
  .db small {
    margin-left: 5px;
    font-size: 13px;
    font-weight: 500;
    color: var(--text-2);
  }
  .scale {
    position: relative;
    height: 16px;
    font-size: 12px;
    color: var(--text-3);
  }
  .tick {
    position: absolute;
    transform: translateX(-50%);
  }
  .loud {
    position: absolute;
    left: 0;
    font-weight: 650;
    color: var(--state);
    transition: color 300ms;
    white-space: nowrap;
  }
  .loud.warn {
    color: var(--warn);
  }
  .avg {
    text-align: center;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--state);
    white-space: nowrap;
  }
  .idle .track {
    opacity: 0.35;
  }
  .overlay {
    position: absolute;
    inset: -4px 0;
    display: grid;
    place-items: center;
    color: var(--text-2);
    font-size: 13px;
    text-align: center;
    background: color-mix(in srgb, var(--surface) 60%, transparent);
    border-radius: var(--radius-sm);
  }
  /* Bottom right, centred under the dB readouts and the mute button
     (100 px column + 22 px gap + 86 px button). */
  footer {
    margin-top: auto;
    padding-top: 18px;
    display: flex;
    justify-content: flex-end;
  }
  .test {
    width: 208px;
    justify-content: center;
  }
  .test svg .dot {
    fill: var(--error);
    stroke: none;
  }
</style>
