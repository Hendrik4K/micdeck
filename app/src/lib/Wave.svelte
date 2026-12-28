<script lang="ts" module>
  /** How long a height stays at one stroke; the microphone test keeps time with it. */
  export const STEP_MS = 110;
</script>

<script lang="ts">
  // The last peaks as a small waveform: strokes that stay where they are, the
  // newest on the right, moving on one stroke per step. Sits inside the light
  // ring of the microphone, which is its edge.
  import { onMount, untrack } from "svelte";
  import { animate, stopAnimating } from "./pace.svelte";
  import { FLOOR_DBFS, type LevelFrame } from "./types";

  let { frame }: { frame: LevelFrame | null } = $props();

  const X = [3.5, 6.9, 10.3, 13.7, 17.1, 20.5];
  const EASE_S = 0.04;
  const STALE_MS = 300;
  /** Stroke heights in the 24-unit picture: silence, and the loudest peak.
   *  The outer ones stay lower, so they follow the ring. */
  const MIN = 0.6;
  const MAX = [9, 15, 18.5, 18.5, 15, 9];
  /** Drawn by amplitude, relative to the loudest recent peak. That reference
   *  sinks slowly, but never so low that the noise of a quiet room looks like
   *  speech. */
  const REF_FALL_DB = 0.15;
  const REF_MIN_DB = -36;
  /** Above 1, small differences between peaks show more clearly. */
  const CONTRAST = 1.4;
  /** Too small to see: about a tenth of a pixel. */
  const NOTHING = 0.004;

  let shown = $state<number[]>(X.map(() => 0));
  let latest: LevelFrame | null = null;
  let receivedAt = -Infinity;
  let peak = FLOOR_DBFS;
  let ref = REF_MIN_DB;

  $effect(() => {
    if (!frame) return;
    latest = frame;
    receivedAt = performance.now();
    peak = Math.max(peak, ...frame.peakDbfs);
    if (stroke(peak) > NOTHING) untrack(() => animate(tick));
  });
  const stroke = (db: number) => Math.min(1, 10 ** ((CONTRAST * (db - ref)) / 20));

  let last = 0;
  let stepAt = 0;
  let aim = X.map(() => 0);
  function tick(now: number) {
    const dt = Math.min(0.1, (now - last) / 1000);
    last = now;
    if (now - stepAt >= STEP_MS) {
      stepAt = now;
      const db = latest && now - receivedAt < STALE_MS ? peak : FLOOR_DBFS;
      ref = Math.max(db, ref - REF_FALL_DB, REF_MIN_DB);
      aim = [...aim.slice(1), stroke(db)];
      peak = FLOOR_DBFS;
    }
    const ease = 1 - Math.exp(-dt / EASE_S);
    shown = aim.map((to, i) => shown[i] + (to - shown[i]) * ease);
    return shown.some((v, i) => v > NOTHING || aim[i] > NOTHING);
  }
  onMount(() => () => stopAnimating(tick));

  const path = $derived(
    shown
      .map((v, i) => {
        const h = MIN + (MAX[i] - MIN) * v;
        return `M${X[i]} ${(12 - h / 2).toFixed(2)}v${h.toFixed(2)}`;
      })
      .join(""),
  );
</script>

<svg viewBox="0 0 24 24" aria-hidden="true"><path d={path} /></svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: 100%;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
  }
</style>
