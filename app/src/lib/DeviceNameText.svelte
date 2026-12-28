<script lang="ts">
  // "RX" and "Empfänger" in the same place: the letters turn over like cards,
  // and what follows glides along (deviceNames.svelte.ts).
  import { names } from "./deviceNames.svelte";
  import { LETTER_MS, TURN_MS } from "./levelUnit.svelte";
  import TurnText from "./TurnText.svelte";

  let { short, long }: { short: string; long: string } = $props();
  let shortWidth = $state(0);
  let longWidth = $state(0);
  const width = $derived(names.long ? longWidth : shortWidth);
  const letters = $derived(Math.max(short.length, long.length));
</script>

<span class="names" class:turning={names.turning} style:width={width ? `${width}px` : undefined} style:--turn="{TURN_MS + (letters - 1) * LETTER_MS}ms"
  ><span class="read">{names.long ? long : short}</span
  ><span class="side" aria-hidden="true" bind:offsetWidth={shortWidth}><TurnText text={short} shown={!names.long} turning={names.turning} start={0} /></span
  ><span class="side" aria-hidden="true" bind:offsetWidth={longWidth}><TurnText text={long} shown={names.long} turning={names.turning} start={0} /></span
></span>

<style>
  .names {
    position: relative;
    display: inline-grid;
    justify-items: start;
    white-space: nowrap;
  }
  .names.turning {
    transition: width var(--turn) cubic-bezier(0.3, 0.7, 0.2, 1);
  }
  .side {
    grid-area: 1 / 1;
  }
  /* For screen readers only. */
  .read {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
