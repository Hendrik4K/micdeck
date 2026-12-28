<script lang="ts">
  import { onMount, untrack, type Snippet } from "svelte";
  import { fade } from "svelte/transition";
  import { FLOOR_DBFS, type LevelFrame, type MeterState, type SignalView } from "./types";
  import { ownFrame } from "./api";
  import CubeText from "./CubeText.svelte";
  import TurnText from "./TurnText.svelte";
  import { locale, t } from "./i18n.svelte";
  import { QUIET_AFTER_S, SOUND_FROM } from "./levelCard";
  import { fraction, MIN_DB, shortLoudness, switchUnit, unit } from "./levelUnit.svelte";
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
    gain = 0,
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
    /** What the receiver's dial adds, in dB. */
    gain?: number;
    /** Top right, left of the average, ending with the bars (the mute button). */
    side?: Snippet;
    /** Opens the microphone test; `undefined` hides the button. */
    onTest?: () => void;
  } = $props();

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

  /** The full name around its initial: "" L "inks", or "Sender 1 · " L "". */
  const parts = $derived(
    labels.map((label, c) => {
      const at = label.endsWith(`· ${initials[c]}`) ? label.length - 1 : 0;
      return { before: [...label.slice(0, at)], after: [...label.slice(at + 1)] };
    }),
  );

  // Written out, the names get just the room they need, in every language: the
  // widest one ends as far from the bars as the wider of the two letters does.
  let rowsEl = $state<HTMLElement | null>(null);
  let longNames = $state<number | null>(null);
  const SHORT_NAMES = 14;
  function measureNames() {
    let letter = 0;
    let full = 0;
    for (const el of rowsEl?.querySelectorAll<HTMLElement>(".letters") ?? []) {
      const width = (part: string) => el.querySelector<HTMLElement>(part)!.offsetWidth;
      letter = Math.max(letter, width(".initial"));
      // What stands in front is folded away while only the letter shows.
      full = Math.max(full, el.offsetWidth - width(".before") + el.querySelector(".before > span")!.scrollWidth);
    }
    longNames = letter ? full + Math.max(0, SHORT_NAMES - letter) : null;
  }
  $effect(() => {
    void [parts, shortable, rowsEl];
    measureNames();
    void document.fonts.ready.then(measureNames);
  });
  const nameRoom = $derived(compact ? SHORT_NAMES : shortable ? longNames : null);

  // A click on a level swaps dBFS for 0 to 100, for all channels at once:
  // the letters turn over like cards (levelUnit.svelte.ts).
  const percent = $derived(unit.percent);
  const unitHint = $derived(percent ? t("Klicken: in Dezibel (dBFS) zeigen", "Click: show decibels (dBFS)") : t("Klicken: als Zahl von 0 bis 100 zeigen", "Click: show a number from 0 to 100"));

  const readout = (db: number | undefined) =>
    db === undefined || db <= MIN_DB
      ? "−∞"
      : db.toLocaleString(locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 }).replace("-", "−");
  const share = (db: number | undefined) => String(Math.round(fraction(db ?? FLOOR_DBFS) * 100));
  /** The part of a bar the dial adds; below 0 dB it adds nothing. */
  const boost = $derived(fraction(MIN_DB + Math.max(0, gain)));
  /** Stays in the capsule while that closes. */
  let boostShown = $state(0);
  $effect.pre(() => {
    if (gain > 0) boostShown = gain;
  });
  const trackHint = $derived(
    t("Spitzenpegel, gemessen am PC", "Peak level, measured on the PC") +
      (gain > 0 ? t(`. Orange: +${gain} dB vom Drehrad am Empfänger`, `. Orange: +${gain} dB from the dial on the receiver`) : ""),
  );
  const signed = (db: number) => (db < 0 ? `−${-db}` : `${db}`);
  /** Short enough to sit at the start of the bars, left of the −48 mark. */
  const loudness = $derived.by(() => {
    if (signal.status === "present") return signal.loudness ? shortLoudness(signal.loudness) : null;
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

{#snippet faces(sides: [string, string][])}
  {@const long = Math.max(...sides.map(([value, name]) => value.length + name.length))}
  {#each sides as [value, name], side (side)}
    {@const shown = percent === (side === 1)}
    {@const start = long - value.length - name.length}
    <span class="face" class:shown aria-hidden={!shown}
      ><span class="value"><span class="peak"><TurnText text={value} {shown} turning={unit.turning} {start} /></span><span class="none">–</span></span
      ><small><TurnText text={name} {shown} turning={unit.turning} start={start + value.length} /></small></span
    >
  {/each}
{/snippet}

<section class="card meter" style:--name={nameRoom === null ? undefined : `${nameRoom}px`}>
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
    <!-- The average counts for more than the two levels below it. -->
    <button
      class="db avg num"
      title="{t('Gleitender Mittelwert der letzten Sekunden', 'Moving average of the last few seconds')}. {unitHint}"
      onclick={switchUnit}
    >
      {#if signal.status === "present" && signal.loudnessDbfs !== null}
        <span class="both" transition:fade={{ duration: 260 }}>
          {@render faces([[`Ø ${signed(signal.loudnessDbfs)}`, "dB"], [`Ø ${share(signal.loudnessDbfs)}`, "%"]])}
        </span>
      {/if}
    </button>
  </header>

  <div class="body">
    <div class="rows" class:idle={overlay !== null} bind:this={rowsEl}>
      {#each Array.from({ length: channels }, (_, i) => i) as c (c)}
        <div class="row">
          {#if shortable}
            <button
              class="name"
              aria-label={labels[c]}
              title={long ? t("Klicken: nur L und R zeigen", "Click: show just L and R") : t("Klicken: ausgeschrieben zeigen", "Click: show the full names")}
              onclick={switchNames}
            >
              <span class="letters" class:shown={!compact} aria-hidden="true"
                ><span class="before"><span>{#each parts[c].before as letter, i (i)}<i style:--i={i}>{letter}</i>{/each}</span></span
                ><span class="initial">{initials[c]}</span>{#each parts[c].after as letter, i (i)}<i style:--i={i}>{letter}</i>{/each}</span
              >
            </button>
          {:else}
            <span class="name">{labels[c] ?? `${t("Kanal", "Channel")} ${c + 1}`}</span>
          {/if}
          <div class="track" title={trackHint} style:--level={fraction(shown[c] ?? FLOOR_DBFS)} style:--boost={boost}>
            <div class="fill"></div>
            <!-- What the dial adds: the last piece of the bar, set apart from it. -->
            <div class="slot"><span class="boost num"><span class="gain">+{boostShown}</span></span></div>
            <div class="hold" class:quiet={quiet[c] ?? true} style:left="{fraction(held[c] ?? FLOOR_DBFS) * 100}%"></div>
          </div>
          <button
            class="db num"
            class:quiet={quiet[c] ?? true}
            title={unitHint}
            onclick={switchUnit}
          >
            {@render faces([[readout(counted[c]), "dBFS"], [share(counted[c]), "%"]])}
          </button>
        </div>
      {/each}
      {#if overlay}
        <div class="overlay">{overlay}</div>
      {/if}
    </div>
    <!-- Below the bars: how loud on the left, then the scale. -->
    <div class="row scale-row">
      <span></span>
      <div class="scale" aria-hidden="true">
        {#if loudness}
          <span class="loud" class:warn={signal.status === "silent"}><CubeText text={loudness} value={signal.status === "silent" ? -Infinity : (signal.loudnessDbfs ?? 0)} /></span>
        {/if}
        {#each TICKS as tk (tk)}
          <span class="tick" class:end={tk === 0} style:left="{fraction(tk) * 100}%">{tk === 0 ? "0" : String(tk).replace("-", "−")}</span>
        {/each}
      </div>
      <span></span>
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
    /* Names and bars move together. */
    --glide: 420ms cubic-bezier(0.3, 0.7, 0.2, 1);
    /* Letters hop a little too high and settle. */
    --hop: 340ms cubic-bezier(0.34, 1.56, 0.64, 1);
    display: flex;
    flex-direction: column;
  }
  .card-head {
    margin-bottom: 0;
    gap: var(--gap);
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
  /* Ends where the bars end; always the same width, whatever the names. */
  .side {
    flex: none;
    width: calc((100% - 14px - 2 * var(--gap) - var(--db)) * 0.4 + var(--gap) + var(--db));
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
    transition: grid-template-columns var(--glide);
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
  /* The initial stays; the other letters hop up from below, one after the
     other from the left, and fade out again. */
  .letters {
    display: flex;
    /* Not stretched to the column: its width is measured. */
    width: max-content;
    white-space: pre;
  }
  i {
    display: inline-block;
    font-style: normal;
  }
  .letters i {
    opacity: 0;
    transform: translateY(0.75em);
    transition:
      opacity 140ms ease,
      transform 200ms ease-in;
  }
  .letters.shown i {
    opacity: 1;
    transform: none;
    transition:
      opacity 160ms ease calc(60ms + var(--i) * 38ms),
      transform var(--hop) calc(60ms + var(--i) * 38ms);
  }
  /* Letters in front of the initial push it to the right. */
  .before {
    display: grid;
    grid-template-columns: 0fr;
    transition: grid-template-columns var(--glide);
  }
  .shown .before {
    grid-template-columns: 1fr;
  }
  .before > span {
    min-width: 0;
  }
  @property --boost {
    syntax: "<number>";
    inherits: true;
    initial-value: 0;
  }
  .track {
    position: relative;
    /* Glides when the dial turns. */
    transition: --boost 420ms cubic-bezier(0.3, 0.7, 0.2, 1);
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
    /* Ends where the capsule starts, with a small gap. */
    clip-path: inset(0 calc((1 - var(--level) + var(--boost)) * 100% + min(3px, var(--boost) * 60px)) 0 0 round 999px);
    will-change: clip-path;
  }
  /* Quiet sound: the capsule slides out on the left. */
  .slot {
    position: absolute;
    inset: 0;
    overflow: hidden;
    border-radius: 999px;
  }
  /* As wide as the gain on the scale, its right end is the level. */
  .boost {
    position: absolute;
    top: 0;
    bottom: 0;
    left: calc((var(--level) - var(--boost)) * 100%);
    width: calc(var(--boost) * 100%);
    display: grid;
    place-content: center;
    overflow: hidden;
    border-radius: 999px;
    background: #f68a48;
    font-size: 13px;
    font-weight: 800;
    line-height: 1;
    color: #2a1204;
  }
  /* Gone before the edge would cut it off. */
  .gain {
    opacity: clamp(0, 1 + (var(--level) - var(--boost)) * 40, 1);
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
  .db.quiet .shown .none {
    opacity: 1;
    transition: opacity 260ms 200ms ease;
  }
  /* Decibels and 0 to 100 lie on top of each other. */
  .face {
    grid-area: 1 / 1;
  }
  .db {
    display: grid;
    justify-items: end;
    padding: 0;
    border: 0;
    border-radius: 4px;
    background: none;
    font-family: inherit;
    cursor: pointer;
    transition: color 140ms;
    text-align: right;
    font-size: 18px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
  }
  .db:hover {
    color: var(--state);
  }
  .db.avg {
    flex: none;
    width: var(--db);
    min-height: 32px;
    align-items: center;
    font-size: 20px;
    font-weight: 800;
    color: var(--state);
  }
  .both {
    display: grid;
    justify-items: end;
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
  /* The 0 ends exactly where the bars end. */
  .tick.end {
    transform: translateX(-100%);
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
