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
  // settings, and shrinks back into it.
  //
  // Recording: the voice runs through the circle from right to left and into
  // the ring, which fills up from there. Playback is the same backwards and in
  // green: the ring empties and feeds the voice, which runs left to right.
  import { onMount, tick } from "svelte";
  import { animate, stopAnimating } from "./pace.svelte";
  import { FLOOR_DBFS, type LevelFrame, type MicTestState } from "./types";
  import { t } from "./i18n.svelte";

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
  /** One text slides out, then the other one in. */
  const SWAP_MS = 220;
  const EASING = "cubic-bezier(0.3, 0.75, 0.2, 1)";

  let box = $state<HTMLElement | null>(null);
  /** Fully grown: the test itself shows. */
  let open = $state(false);
  let label = $state<"start" | "stop">("start");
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

  onMount(() => {
    grown = (async () => {
      const grow = box!.animate([small(), full()], { duration: GROW_MS, easing: EASING });
      await grow.finished.catch(() => {});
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
    await wait(140);
    if (!box) return;
    const shrinking = box.animate([full(), small()], { duration: SHRINK_MS, easing: EASING, fill: "forwards" });
    await shrinking.finished.catch(() => {});
    label = "start";
    await tick();
    await wait(SWAP_MS * 2 + 30);
    if (alive) onclosed();
  }

  const slideOut = (_: Element) => ({ duration: SWAP_MS, css: (k: number) => `transform: translateX(${(k - 1) * 110}%); opacity: ${k}` });
  const slideIn = (_: Element) => ({
    duration: SWAP_MS,
    delay: SWAP_MS,
    css: (k: number) => {
      const e = 1 - (1 - k) ** 3;
      return `transform: translateX(${(e - 1) * 110}%); opacity: ${e}`;
    },
  });

  // ---- the circle, in a 100 × 100 picture ----
  const R = 45;
  const C = 2 * Math.PI * R;
  /** The free space inside the ring. */
  const ROOM = 37;
  const GAP = 5.6;
  const DOTS = 9;
  const DOT_X = Array.from({ length: DOTS }, (_, i) => 50 + (i - (DOTS - 1) / 2) * GAP);
  const RIGHT = 50 + ROOM - 5;
  const LEFT = 50 - ROOM + 5;
  /** Picture units per second. */
  const SPEED = 34;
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
  /** Loudest peak in the time one stroke stands for, as 0…1. */
  function loud(until: number) {
    const since = until - (GAP / SPEED) * 1000;
    let db = FLOOR_DBFS;
    for (let i = heard.length - 1; i >= 0 && heard[i].at > since; i--) if (heard[i].at <= until) db = Math.max(db, heard[i].db);
    return Math.min(1, 10 ** ((CONTRAST * (db - ref)) / 20));
  }

  const playing = $derived(kind === "playing");
  const live = $derived(kind === "listening" || kind === "recording" || kind === "playing");

  onMount(() => {
    let last = performance.now();
    let was = "";
    let since = last;
    let takeFrom = 0;
    let recorded = 0;
    let travel: { x: number; v: number }[] = [];
    let room = 0;
    const step = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      if (test.kind !== was) {
        if (test.kind === "recording") {
          takeFrom = now - PREROLL_MS;
          // The waiting dots start to move.
          travel = DOT_X.map((x) => ({ x, v: 0 }));
          room = 0;
        } else if (test.kind === "playing") {
          recorded = fill;
          travel = [];
          room = 0;
        }
        was = test.kind;
        since = now;
      }
      const elapsed = now - since;
      seconds = Math.floor(elapsed / 1000);

      if (test.kind === "recording" || test.kind === "playing") {
        const back = test.kind === "playing";
        const way = SPEED * dt;
        room += way;
        for (const s of travel) s.x += back ? way : -way;
        while (room >= GAP) {
          room -= GAP;
          // Playback starts where the ring ends, on the left.
          travel.push({ x: back ? 50 - R + room : RIGHT + 3 - room, v: loud(back ? takeFrom + elapsed : now) });
        }
        travel = travel.filter((s) => s.x > 50 - R - 1 && s.x < RIGHT + 4);
        strokes = travel.map(({ x, v }) => {
          const d = Math.min(1, Math.abs(x - 50) / ROOM);
          const space = 2 * ROOM * Math.sqrt(1 - d * d) * 0.82;
          // Near the ring a stroke becomes a dot again and goes into it.
          const near = Math.min(1, Math.max(0, (x - LEFT + 2) / 10)) * Math.min(1, Math.max(0, (RIGHT + 3 - x) / 8));
          return { x, y: 50, h: Math.max(DOT, space * v * near), o: x < LEFT ? Math.max(0.25, 1 - (LEFT - x) / 16) : Math.min(1, (RIGHT + 4 - x) / 6) };
        });
        fill = back
          ? recorded * (1 - Math.min(1, elapsed / Math.max(1, (test as { durationMs: number }).durationMs)))
          : Math.min(1, elapsed / (test as { maxMs: number }).maxMs);
      } else {
        fill = Math.max(0, fill - dt * 2);
        // Waiting: one dot after the other hops, left to right.
        strokes = DOT_X.map((x, i) => {
          const beat = ((elapsed / 1000) % 1.7) - i * 0.09;
          const hop = test.kind === "failed" ? 0 : beat > 0 && beat < 0.42 ? Math.sin((beat / 0.42) * Math.PI) : 0;
          return { x, y: 50 - hop * 11, h: DOT, o: test.kind === "failed" ? 0.4 : 0.55 + hop * 0.45 };
        });
      }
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
    <p class="msg" class:wait={kind === "listening" || kind === "idle"} class:failed={kind === "failed"} aria-live="polite">
      {#if test.kind === "recording"}{t("Aufnahme", "Recording")} · <span class="num">{seconds} s</span>
      {:else if test.kind === "playing"}{t("So versteht dich dein PC", "This is how your PC hears you")}
      {:else if test.kind === "failed"}{test.message}
      {:else}{t("Sprich jetzt", "Speak now")}{/if}
    </p>
  </div>
  {#if open}
    <!-- The outer box cuts the sliding text off at its own edge. -->
    <span class="title"><span in:slideIn|global out:slideOut|global>
      {t("Mikrofon-Test", "Mic test")}
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <rect x="8.5" y="2.5" width="7" height="12.5" rx="3.5" />
        <path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3.5" />
      </svg>
    </span></span>
  {/if}
</div>

<!-- Stays where the start button is; only its text changes. -->
<button
  class="end"
  class:framed={open}
  class:short={label === "stop"}
  disabled={!open || !live && kind !== "failed" && kind !== "idle"}
  style:left="{from.left}px"
  style:top="{from.top}px"
  style:height="{from.height}px"
  style:--w="{from.width}px"
  onclick={onstop}
>
  {#key label}
    <span class="text" in:slideIn out:slideOut>
      {#if label === "stop"}
        <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3.5" y="3.5" width="9" height="9" rx="2" /></svg>{t("Beenden", "Close")}
      {:else}
        <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6" /><circle class="dot" cx="8" cy="8" r="2.6" /></svg>{t("Mikrofon testen", "Test microphone")}
      {/if}
    </span>
  {/key}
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
    inset: 14px 16px 56px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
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
    flex: none;
    margin: 0;
    min-height: 24px;
    font-size: 16px;
    font-weight: 700;
    text-align: center;
    color: var(--text);
  }
  .msg.wait {
    animation: blink 1.5s ease-in-out infinite;
  }
  .msg.failed {
    font-size: 13.5px;
    font-weight: 600;
    line-height: 1.35;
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
  .title {
    position: absolute;
    right: 22px;
    bottom: 20px;
    height: 30px;
    overflow: hidden;
    font-size: 14.5px;
    font-weight: 700;
    white-space: nowrap;
  }
  .title > span {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 100%;
  }
  .title svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: var(--state);
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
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
    width: 102px;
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
  .text {
    grid-area: 1 / 1;
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 0 12px 0 9px;
    white-space: nowrap;
  }
  .text svg {
    flex: none;
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
  }
  .text .dot,
  .text rect {
    fill: var(--error);
    stroke: none;
  }
</style>
