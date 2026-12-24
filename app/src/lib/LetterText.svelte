<script lang="ts">
  // Hover feedback through the letters themselves, as in Pi Relay: "wave" lets
  // them bob one after another, "shake" makes them tremble. It comes up quickly
  // and dies down softly. At rest no timer runs.
  import { onMount } from "svelte";

  let { text, motion, active }: { text: string; motion: "wave" | "shake"; active: boolean } = $props();

  const RISE = 0.18;
  const FALL = 0.6;
  let line: HTMLElement;
  let level = 0;
  let last = 0;
  let timer = 0;
  const still = matchMedia("(prefers-reduced-motion: reduce)");

  /** A fixed number from 0 to 1 per letter, so no two move in step. */
  const seed = (i: number, salt: number) => Math.abs(Math.sin(i * 12.9898 + salt * 78.233) * 43758.5453) % 1;

  function offset(i: number, t: number, a: number): [number, number] {
    if (motion === "wave") return [0.5 * Math.sin(t * 5.1 + i * 0.9) * a, -2.1 * Math.sin(t * 8.2 + i * 0.62) * a];
    const strength = (0.55 + 0.9 * seed(i, 1)) * 0.5 * a;
    const u = (t + seed(i, 3) * 0.4) * (0.75 + 0.5 * seed(i, 2));
    return [
      (Math.sin(u * 53 + i * 3.1) * 0.8 + Math.sin(u * 79 + i * 1.7) * 0.45) * strength,
      (Math.sin(u * 61 + i * 2.3) * 0.7 + Math.sin(u * 97 + i * 4.1) * 0.35) * strength,
    ];
  }

  function step() {
    const now = performance.now() / 1000;
    const dt = Math.min(0.05, now - last);
    last = now;
    level = active ? Math.min(1, level + dt / RISE) : Math.max(0, level - dt / FALL);
    const a = level * level * (3 - 2 * level);
    [...line.children].forEach((letter, i) => {
      const style = (letter as HTMLElement).style;
      if (level === 0) {
        style.transform = "";
        style.webkitTextStrokeWidth = "";
        return;
      }
      const [x, y] = offset(i, now, a);
      const swell = a * (0.75 + 0.5 * seed(i, 5));
      style.transform = `translate(${x.toFixed(2)}px, ${y.toFixed(2)}px) scale(${(1 + 0.07 * swell).toFixed(3)})`;
      style.webkitTextStrokeWidth = `${(0.45 * swell).toFixed(2)}px`;
    });
    if (level > 0 || active) return;
    clearInterval(timer);
    timer = 0;
  }

  $effect(() => {
    if (!active || timer || still.matches) return;
    last = performance.now() / 1000;
    timer = window.setInterval(step, 16);
  });
  onMount(() => () => clearInterval(timer));
</script>

<span class="line" bind:this={line} aria-hidden="true">{#each [...text] as letter, i (i)}<span>{letter}</span>{/each}</span>

<style>
  .line {
    white-space: pre;
  }
  span span {
    display: inline-block;
    white-space: pre;
    -webkit-text-stroke-color: currentColor;
  }
</style>
