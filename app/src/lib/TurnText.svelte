<script lang="ts">
  // One side of a line of letters that turn over like cards, one after the
  // other from the left. Two of these lie on top of each other, both ending at
  // the right: while a letter of one turns away, the one in its place on the
  // other comes round.
  import { LETTER_MS, TURN_MS } from "./levelUnit.svelte";

  let { text, shown, turning, start }: {
    text: string;
    /** This side faces the front (or is about to). */
    shown: boolean;
    turning: boolean;
    /** Place of the first letter, counted from the longer side's first. */
    start: number;
  } = $props();
  const letters = $derived([...text]);
</script>

<!-- Counted from the right, so a longer number doesn't move the others. -->
<span class="line" class:shown class:turning style:--turn="{TURN_MS}ms"
  >{#each letters as letter, i (letters.length - i)}<span style:--late="{(start + i) * LETTER_MS}ms">{letter}</span>{/each}</span
>

<style>
  .line {
    white-space: pre;
  }
  .line span {
    display: inline-block;
    white-space: pre;
    opacity: 0;
  }
  .line.shown span {
    opacity: 1;
  }
  .turning span {
    animation: away var(--turn) var(--late) ease-in-out backwards;
  }
  .turning.shown span {
    animation-name: round;
  }
  /* Edge-on at half time, that is where the sides change places. */
  @keyframes away {
    0% {
      opacity: 1;
      transform: perspective(5em) rotateY(0deg);
    }
    49.9% {
      opacity: 1;
    }
    50% {
      opacity: 0;
    }
    100% {
      opacity: 0;
      transform: perspective(5em) rotateY(180deg);
    }
  }
  @keyframes round {
    0% {
      opacity: 0;
      transform: perspective(5em) rotateY(-180deg);
    }
    49.9% {
      opacity: 0;
    }
    50% {
      opacity: 1;
    }
    100% {
      opacity: 1;
      transform: perspective(5em) rotateY(0deg);
    }
  }
</style>
