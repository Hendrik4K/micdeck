<script lang="ts">
  // A line of text on the long side of a four-sided bar. A new text turns the
  // bar by a quarter: upwards when the value rose, downwards when it fell.
  let { text, value }: { text: string; value: number } = $props();

  const TURN_MS = 420;
  let up = true;
  let before = { text: "", value: -Infinity };
  $effect.pre(() => {
    if (text !== before.text) up = value >= before.value;
    before = { text, value };
  });

  const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2);
  /** `from`: the side this face comes from or leaves to; 1 = below. */
  const face = (angle: number) => `transform: translateZ(-0.7em) rotateX(${angle}deg) translateZ(0.7em); filter: brightness(${1 - Math.abs(angle) / 130})`;
  function arrive(_: Element) {
    const from = up ? -90 : 90;
    return { duration: TURN_MS, easing: ease, css: (k: number) => face(from * (1 - k)) };
  }
  function leave(_: Element) {
    const to = up ? 90 : -90;
    return { duration: TURN_MS, easing: ease, css: (k: number) => face(to * (1 - k)) };
  }
</script>

<span class="bar">
  {#key text}<span class="face" in:arrive out:leave>{text}</span>{/key}
</span>

<style>
  .bar {
    display: inline-grid;
    line-height: 1.4;
    perspective: 12em;
    perspective-origin: 0 50%;
  }
  .face {
    grid-area: 1 / 1;
    white-space: nowrap;
    backface-visibility: hidden;
  }
</style>
