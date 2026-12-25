<script lang="ts">
  let {
    value,
    label,
    onchange,
  }: {
    /** 0 to 100. */
    value: number;
    label: string;
    /** Called once the slider is let go, not on the way. */
    onchange: (value: number) => void;
  } = $props();

  // Follows the hand while it moves, and `value` otherwise.
  let shown = $derived(value);
</script>

<div class="slider">
  <input
    type="range"
    min="0"
    max="100"
    step="5"
    bind:value={shown}
    onchange={() => onchange(shown)}
    aria-label={label}
    aria-valuetext="{shown} %"
    style:--fill="{shown}%"
  />
  <span class="value" aria-hidden="true">{shown}&nbsp;%</span>
</div>

<style>
  .slider {
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: 320px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 28px;
    margin: 0;
    background: none;
    appearance: none;
    cursor: pointer;
  }
  input::-webkit-slider-runnable-track {
    height: 6px;
    border-radius: 999px;
    background: linear-gradient(to right, var(--accent) var(--fill), var(--surface-3) var(--fill));
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 20px;
    height: 20px;
    margin-top: -7px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.5);
  }
  input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
    border-radius: 8px;
  }
  .value {
    flex: none;
    min-width: 46px;
    text-align: right;
    font-size: 13px;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
</style>
