<script lang="ts" module>
  /** Where the start button is, in the card's own pixels. */
  export interface ButtonPlace {
    left: number;
    top: number;
    width: number;
    height: number;
  }
</script>

<script lang="ts">
  // The microphone test grows out of its own button until it covers the
  // settings, and shrinks back into it. The button stays where it is: its red
  // dot becomes the stop square, and its text is swapped letter by letter.
  //
  // Nine dots wait. With the first word more of them come out on both sides,
  // up to the ring, and stay until the playback is over. Then no dot leaves its
  // place, like the strokes in Wave.svelte. Recording: the right dot grows with the voice and hands its height on to
  // the left, place by place, while the ring fills up. Playback is the same
  // backwards and in green: from the left to the right, the ring empties.
  import { onMount } from "svelte";
  import { animate, stopAnimating } from "./pace.svelte";
  import { FLOOR_DBFS, type LevelFrame, type MicTestState } from "./types";
  import { t } from "./i18n.svelte";
  import { STEP_MS as WAVE_STEP_MS } from "./Wave.svelte";

  let {
    test,
    frame,
    from,
    closing,
    onstop,
    onagain,
    onclosed,
  }: {
    test: MicTestState;
    frame: LevelFrame | null;
    from: ButtonPlace;
    /** Shrink back into the button now. */
    closing: boolean;
    onstop: () => void;
    /** Ends the playback and listens again. */
    onagain: () => void;
    onclosed: () => void;
  } = $props();

  const GROW_MS = 480;
  const SHRINK_MS = 420;
  /** The ring around the dot fades, the dot swells and becomes a square. */
  const MORPH_MS = 480;
  /** The old text goes letter by letter from its end, then the new one comes
   *  from its start. */
  const LETTER_OUT_MS = 22;
  const LETTER_IN_MS = 28;
  const LETTER_FADE_MS = 90;
  /** The button's width with the short text. */
  const SHORT = 102;
  const EASING = "cubic-bezier(0.3, 0.75, 0.2, 1)";

  let box = $state<HTMLElement | null>(null);
  /** Fully grown: the test itself shows. */
  let open = $state(false);
  let label = $state<"start" | "stop">("start");
  let halo = $state<SVGElement | null>(null);
  let mark = $state<SVGElement | null>(null);
  let grown: Promise<unknown> = Promise.resolve();
  let alive = true;

  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const small = () => ({
    left: `${from.left}px`,
    top: `${from.top}px`,
    width: `${from.width}px`,
    height: `${from.height}px`,
    borderRadius: "9px",
  });
  function full() {
    const card = box!.parentElement!;
    return { left: "-1px", top: "-1px", width: `${card.offsetWidth}px`, height: `${card.offsetHeight}px`, borderRadius: "18px" };
  }

  /** The way there and, for closing, the same way back. */
  function morph(direction: "normal" | "reverse") {
    const how: KeyframeAnimationOptions = { duration: MORPH_MS, direction, fill: "both" };
    halo!.animate([{ opacity: 1 }, { opacity: 0, offset: 0.3 }, { opacity: 0 }], how);
    const at = (half: number, rx: number) => ({ x: `${8 - half}px`, y: `${8 - half}px`, width: `${2 * half}px`, height: `${2 * half}px`, rx: `${rx}px` });
    const small = at(2.6, 2.6);
    return mark!.animate([small, { ...small, offset: 0.25, easing: "ease-out" }, { ...at(4.3, 4.3), offset: 0.62, easing: "ease-in-out" }, at(4.5, 2)], how).finished.catch(() => {});
  }
  const word = (which: "start" | "stop") => (which === "stop" ? t("Beenden", "Close") : t("Mikrofon testen", "Test microphone"));
  const leaveMs = (text: string) => text.length * LETTER_OUT_MS + LETTER_FADE_MS;
  const swapMs = (from: string, to: string) => leaveMs(from) + to.length * LETTER_IN_MS + LETTER_FADE_MS;
  onMount(() => {
    const morphed = morph("normal");
    grown = (async () => {
      const grow = box!.animate([small(), full()], { duration: GROW_MS, easing: EASING });
      await Promise.all([grow.finished.catch(() => {}), morphed]);
      open = true;
      label = "stop";
    })();
    return () => (alive = false);
  });

  $effect(() => {
    if (closing) void shrink();
  });
  async function shrink() {
    await grown;
    open = false;
    label = "start";
    const swapped = wait(swapMs(word("stop"), word("start")));
    await wait(140);
    if (!box) return;
    const shrinking = box.animate([full(), small()], { duration: SHRINK_MS, easing: EASING, fill: "forwards" });
    await shrinking.finished.catch(() => {});
    await swapped;
    if (!mark) return;
    await morph("reverse");
    if (alive) onclosed();
  }

  // ---- the circle, in a 100 × 100 picture ----
  const R = 45;
  const C = 2 * Math.PI * R;
  /** The strokes end on a flattened circle well inside the ring, this wide and
   *  this high to each side, so a wave runs through without coming near it. */
  const ROOM = 38;
  const RISE = 24.5;
  const GAP = 5.9;
  const DOTS = 13;
  /** The outer ones on each side, hidden while waiting, and how long all of
   *  them take to come out. */
  const EXTRA = 2;
  const SPREAD_MS = 380;
  const DOT_X = Array.from({ length: DOTS }, (_, i) => 50 + (i - (DOTS - 1) / 2) * GAP);
  /** The tallest stroke of each place. */
  const TALLEST = DOT_X.map((x) => 2 * RISE * Math.sqrt(1 - ((x - 50) / ROOM) ** 2));
  /** How long a height stays at one place: here are twice as many as in the ring
   *  of the microphone above, so a sound crosses both in the same time. */
  const STEP_MS = WAVE_STEP_MS / 2;
  const EASE_S = 0.04;
  /** A dot is a stroke without height; the round ends make it one. */
  const DOT = 0.01;
  const PREROLL_MS = 400;
  const KEEP_MS = 20_000;

  interface Stroke {
    x: number;
    y: number;
    h: number;
    o: number;
  }
  let strokes = $state.raw<Stroke[]>([]);
  let fill = $state(0);
  let seconds = $state(0);

  /** Strokes are drawn relative to the loudest recent peak, which sinks
   *  slowly, but never so far that a quiet room looks like speech. */
  const REF_MIN_DB = -38;
  const REF_FALL_DB = 0.06;
  const CONTRAST = 1.5;
  let ref = REF_MIN_DB;
  const kind = $derived(test.kind);
  /** Peaks of the last seconds: recording draws them live, playback again. */
  let heard: { at: number; db: number }[] = [];
  $effect(() => {
    if (!frame) return;
    const at = performance.now();
    const db = Math.max(FLOOR_DBFS, ...frame.peakDbfs);
    heard.push({ at, db });
    // Playback repeats what was recorded, at the same scale.
    if (kind !== "playing") ref = Math.max(db, ref - REF_FALL_DB, REF_MIN_DB);
    if (heard[0].at < at - KEEP_MS * 1.5) heard = heard.filter((p) => p.at > at - KEEP_MS);
  });
  /** Loudest peak in the time one step takes, as 0…1. Steps wait for the next
   *  picture (every 33 ms), so none of them misses a peak. */
  function loud(until: number) {
    const since = until - STEP_MS - 33;
    let db = FLOOR_DBFS;
    for (let i = heard.length - 1; i >= 0 && heard[i].at > since; i--) if (heard[i].at <= until) db = Math.max(db, heard[i].db);
    return Math.min(1, 10 ** ((CONTRAST * (db - ref)) / 20));
  }

  const playing = $derived(kind === "playing");
  const live = $derived(kind === "listening" || kind === "recording" || kind === "playing");

  /** Where a dot is and how visible, with the line `wide` spread out (0…1):
   *  each outer dot comes out of the one before it. */
  function place(i: number, wide: number): { x: number; o: number } {
    const inner = (DOTS - 1) / 2 - EXTRA;
    const side = Math.sign(i - inner - EXTRA);
    const rank = Math.abs(i - inner - EXTRA) - inner;
    if (rank <= 0) return { x: DOT_X[i], o: 1 };
    let way = inner;
    let out = 0;
    for (let k = 0; k < rank; k++) {
      const p = Math.max(0, Math.min(1, wide * (1 + (EXTRA - 1) * 0.6) - k * 0.6));
      out = p * p * (3 - 2 * p);
      way += out;
    }
    return { x: 50 + side * way * GAP, o: out };
  }

  onMount(() => {
    let last = performance.now();
    let wide = 0;
    let was = "";
    let since = last;
    let takeFrom = 0;
    let recorded = 0;
    let stepAt = 0;
    const still = DOT_X.map(() => 0);
    /** Where the heights (0…1) are going, and where they are. */
    let aim = still;
    let shown = still;
    let up = still;
    let bright = DOT_X.map(() => 0.55);
    const step = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      if (test.kind !== was) {
        if (test.kind === "recording") {
          takeFrom = now - PREROLL_MS;
        } else if (test.kind === "playing") {
          recorded = fill;
        }
        // Every part starts from dots again. The voice comes in once they
        // reach the ring.
        aim = still;
        stepAt = test.kind === "recording" ? now + (1 - wide) * SPREAD_MS - STEP_MS : 0;
        was = test.kind;
        since = now;
      }
      const elapsed = now - since;
      const ease = 1 - Math.exp(-dt / EASE_S);
      seconds = Math.floor(elapsed / 1000);
      const spread = test.kind === "recording" || test.kind === "playing" ? 1 : 0;
      wide += Math.sign(spread - wide) * Math.min(Math.abs(spread - wide), (dt * 1000) / SPREAD_MS);

      if (test.kind === "recording" || test.kind === "playing") {
        const back = test.kind === "playing";
        if (now - stepAt >= STEP_MS) {
          stepAt = now;
          aim = back ? [loud(takeFrom + elapsed), ...aim.slice(0, -1)] : [...aim.slice(1), loud(now)];
        }
        // A dot caught in the middle of its hop comes down.
        up = up.map((y) => y * (1 - ease));
        bright = bright.map((o) => o + (1 - o) * ease);
        fill = back
          ? recorded * (1 - Math.min(1, elapsed / Math.max(1, (test as { durationMs: number }).durationMs)))
          : Math.min(1, elapsed / (test as { maxMs: number }).maxMs);
      } else {
        fill = Math.max(0, fill - dt * 2);
        // Waiting: one dot after the other hops, left to right.
        up = DOT_X.map((_, i) => {
          const beat = ((elapsed / 1000) % 1.7) - (i - EXTRA) * 0.09;
          return test.kind !== "failed" && beat > 0 && beat < 0.42 ? Math.sin((beat / 0.42) * Math.PI) : 0;
        });
        bright = bright.map((o, i) => o + ((test.kind === "failed" ? 0.4 : 0.55 + up[i] * 0.45) - o) * ease);
      }
      shown = shown.map((v, i) => v + (aim[i] - v) * ease);
      strokes = DOT_X.map((_, i) => {
        const { x, o } = place(i, wide);
        return { x, y: 50 - up[i] * 11, h: Math.max(DOT, TALLEST[i] * shown[i]), o: bright[i] * o };
      });
      return true;
    };
    animate(step);
    return () => stopAnimating(step);
  });
</script>

<div class="box" class:open bind:this={box}>
  <div class="content" class:playing>
    <button class="circle" class:pulse={kind === "listening" || kind === "idle"} disabled={!playing} onclick={onagain} aria-label={t("Wiedergabe stoppen", "Stop playback")} title={playing ? t("Klicken: Wiedergabe stoppen", "Click: stop playback") : undefined}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <circle class="track" cx="50" cy="50" r={R} />
        <!-- Starts on the left, where the voice goes in. -->
        {#if fill > 0.002}
          <circle class="ring" cx="50" cy="50" r={R} stroke-dasharray="{C * fill} {C}" transform="rotate(180 50 50)" />
        {/if}
        <g class="voice">
          {#each strokes as s, i (i)}
            <path d="M{s.x.toFixed(2)} {(s.y - s.h / 2).toFixed(2)}v{s.h.toFixed(2)}" opacity={s.o} />
          {/each}
        </g>
        <rect class="halt" x="39" y="39" width="22" height="22" rx="4.5" />
      </svg>
    </button>
  </div>
</div>

<!-- In the row of the button, in the middle of what it leaves free. -->
<p
  class="msg"
  class:open
  class:wait={kind === "listening" || kind === "idle"}
  class:failed={kind === "failed"}
  aria-live="polite"
  style:left="{from.left + SHORT}px"
  style:top="{from.top}px"
  style:height="{from.height}px"
>
  <span>
    {#if test.kind === "recording"}{t("Aufnahme", "Recording")} <span class="num">{seconds} s</span>
    {:else if test.kind === "playing"}{t("So versteht dich dein PC", "How your PC hears you")}
    {:else if test.kind === "failed"}{test.message}
    {:else}{t("Sprich jetzt", "Speak now")}{/if}
  </span>
</p>

<!-- Stays where the start button is; only its symbol and text change. -->
<button
  class="end"
  class:framed={open}
  class:short={label === "stop"}
  disabled={!open || !live && kind !== "failed" && kind !== "idle"}
  style:left="{from.left}px"
  style:top="{from.top}px"
  style:height="{from.height}px"
  style:--w="{from.width}px"
  style:--short="{SHORT}px"
  aria-label={word(label)}
  onclick={onstop}
>
  <span class="face" aria-hidden="true">
    <svg viewBox="0 0 16 16">
      <circle cx="8" cy="8" r="6" bind:this={halo} />
      <rect class="mark" x="5.4" y="5.4" width="5.2" height="5.2" rx="2.6" bind:this={mark} />
    </svg>
    <span class="words">
      {#each ["start", "stop"] as const as which (which)}
        {@const letters = [...word(which)]}
        <span class="word" class:shown={label === which} style:--wait="{leaveMs(word(which === "stop" ? "start" : "stop"))}ms">
          {#each letters as letter, i (i)}<span style:--out="{(letters.length - 1 - i) * LETTER_OUT_MS}ms" style:--in="{i * LETTER_IN_MS}ms" style:--fade="{LETTER_FADE_MS}ms">{letter}</span>{/each}
        </span>
      {/each}
    </span>
  </span>
</button>

<style>
  .box {
    position: absolute;
    z-index: 1;
    inset: -1px;
    border: 1.5px solid var(--line-2);
    border-radius: 18px;
    background: var(--surface);
    overflow: hidden;
  }
  .content {
    --c: var(--error);
    position: absolute;
    /* In the middle of the space above the button. */
    inset: 22px 16px 77px;
    display: flex;
    flex-direction: column;
    align-items: center;
    color: var(--c);
    opacity: 0;
    transition: opacity 140ms, color 500ms;
  }
  .open .content {
    opacity: 1;
    transition: opacity 320ms, color 500ms;
  }
  .content.playing {
    --c: var(--accent);
  }
  .circle {
    flex: 1;
    min-height: 0;
    aspect-ratio: 1;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    color: inherit;
  }
  .playing .circle {
    cursor: pointer;
  }
  .circle svg {
    display: block;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .circle.pulse svg {
    animation: pulse 1.9s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      transform: scale(0.955);
    }
  }
  .track,
  .ring {
    fill: none;
    stroke-width: 5;
  }
  .track {
    stroke: var(--surface-3);
    transition: stroke 500ms;
  }
  .pulse .track {
    animation: glow 1.9s ease-in-out infinite;
  }
  @keyframes glow {
    0%,
    100% {
      stroke: #1e2329;
    }
    50% {
      stroke: #70393c;
    }
  }
  .ring {
    stroke: currentColor;
    stroke-linecap: round;
    filter: drop-shadow(0 0 3px color-mix(in srgb, currentColor 55%, transparent));
  }
  .voice {
    fill: none;
    stroke: currentColor;
    stroke-width: 3;
    stroke-linecap: round;
    transition: opacity 180ms;
  }
  /* Playback: resting on the circle offers to stop it. */
  .halt {
    fill: var(--error);
    opacity: 0;
    transform: scale(0.7);
    transform-origin: 50px 50px;
    transition: opacity 180ms, transform 180ms;
  }
  .playing .circle:hover .halt,
  .playing .circle:focus-visible .halt {
    opacity: 1;
    transform: none;
  }
  .playing .circle:hover .voice,
  .playing .circle:focus-visible .voice {
    opacity: 0.12;
  }
  .msg {
    position: absolute;
    z-index: 2;
    right: 0;
    display: grid;
    place-content: center;
    margin: 0;
    padding: 0 10px;
    opacity: 0;
    transition: opacity 140ms;
    pointer-events: none;
    font-size: 16px;
    font-weight: 700;
    text-align: center;
    color: var(--text);
  }
  .msg.open {
    opacity: 1;
    transition: opacity 320ms;
  }
  .msg.wait {
    animation: blink 1.5s ease-in-out infinite;
  }
  .msg.failed {
    font-size: 12.5px;
    font-weight: 600;
    line-height: 1.25;
    color: var(--text-2);
  }
  @keyframes blink {
    0%,
    100% {
      color: var(--text-3);
    }
    50% {
      color: #fff;
    }
  }
  .end {
    position: absolute;
    z-index: 2;
    width: var(--w);
    display: grid;
    align-items: center;
    padding: 0;
    overflow: hidden;
    border: 1.5px solid transparent;
    border-radius: 9px;
    background: transparent;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
    cursor: pointer;
    transition: border-color 200ms, width 240ms ease;
  }
  .end.short.framed {
    width: var(--short);
    /* The letters at the end are gone first. */
    transition: border-color 200ms, width 240ms ease 180ms;
  }
  .end.framed {
    border-color: var(--line-2);
  }
  .end.framed:hover {
    border-color: var(--text-2);
  }
  .end:disabled {
    cursor: default;
  }
  .face {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 0 12px 0 9px;
    white-space: nowrap;
  }
  .words {
    display: grid;
  }
  .word {
    grid-area: 1 / 1;
    justify-self: start;
    display: flex;
    white-space: pre;
  }
  .word span {
    opacity: 0;
    transition: opacity var(--fade) var(--out);
  }
  .word.shown span {
    opacity: 1;
    transition-delay: calc(var(--wait) + var(--in));
  }
  .face svg {
    flex: none;
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
  }
  .mark {
    fill: var(--error);
    stroke: none;
  }
</style>
