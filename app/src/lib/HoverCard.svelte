<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { t } from "./i18n.svelte";
  import { FPS, LevelCard, LOUD_FROM, MARK_INDEX, SCALE_MIN, SEGMENTS, type CardLook, type CardReading, type CardStatus } from "./levelCard";

  let {
    read,
    backdrop = null,
  }: {
    /** The state right now; asked 30 times a second. */
    read: () => CardReading;
    /** Picture of what lies behind the card, for the frosted glass. */
    backdrop?: { url: string; left: number; top: number; width: number; height: number } | null;
  } = $props();

  const card = new LevelCard();
  let look = $state.raw<CardLook>(card.open(untrack(() => read())));

  onMount(() => {
    const timer = window.setInterval(() => (look = card.step(read())), 1000 / FPS);
    return () => window.clearInterval(timer);
  });

  const minus = (n: number) => String(n).replace("-", "−");
  const text = (s: CardStatus) =>
    ({
      off: t("Nicht verbunden", "Not connected"),
      muted: t("Stumm", "Muted"),
      silent: t("Kein Ton", "No sound"),
      calm: t("Ruhig", "Calm"),
      quiet: t("Zu leise", "Too quiet"),
      good: t("Gut", "Good"),
      loud: t("Laut", "Loud"),
      clipped: t("Übersteuert", "Clipping"),
    })[s];
  const SEG = 10;
  const GAP = 8;
  const markCentre = MARK_INDEX * (SEG + GAP) + SEG / 2;
  const segments = Array.from({ length: SEGMENTS }, (_, i) => i);
</script>

<div class="card">
  {#if backdrop}
    <img class="behind" src={backdrop.url} alt="" style:left="{backdrop.left}px" style:top="{backdrop.top}px" style:width="{backdrop.width}px" style:height="{backdrop.height}px" />
  {/if}
  <div class="tint"></div>
  <div class="row">
    <svg class="icon" viewBox="0 0 22 22" aria-hidden="true">
      <circle cx="11" cy="11" r="11" fill={look.dot} />
      <path d={look.mark} />
      <circle cx="11" cy="16.1" r="1.4" class="bang" opacity={look.bang} />
    </svg>
    <span class="status" style:opacity={look.textOpacity}>{text(look.status)}</span>
    <span class="value" style:color={look.value}>
      <span class="number"><span style:transform="scaleY({look.fold})" style:opacity={look.fold < 0.02 ? 0 : 1}>{minus(look.number)}</span><i style:opacity={look.line} style:width="calc(10px + (100% - 12px) * {look.fold})"></i></span>
      <span class="unit">dBFS</span>
    </span>
  </div>
  <div class="bar">
    {#each segments as i (i)}
      <i class:mark={i === MARK_INDEX} style:background={look.segments[i]}></i>
    {/each}
  </div>
  <div class="labels">
    <span style:opacity={look.min}>{minus(SCALE_MIN)}</span>
    <span
      class="title"
      style:opacity={look.title}
      style:mask-image="linear-gradient(90deg, #000 {look.titleReveal * 100}%, transparent {(look.titleReveal + 0.2) * 100}%)"
      >{t("Mikrofonpegel", "Microphone level")}</span
    >
    <span class="centre" style:left="{markCentre}px">{minus(LOUD_FROM)}</span>
    <span class="end">0</span>
  </div>
</div>

<style>
  /* Sizes in px as in Kopfhörerpegel (there: device independent units). */
  .card {
    position: relative;
    isolation: isolate;
    box-sizing: border-box;
    width: 372px;
    padding: 18px 28px 16px;
    overflow: hidden;
    border-radius: 49px;
    font-family: "Segoe UI Variable Display", "Segoe UI", sans-serif;
    line-height: normal;
    color: #fff;
    user-select: none;
    cursor: default;
  }
  .behind {
    position: absolute;
    z-index: -2;
    max-width: none;
    filter: blur(12px);
  }
  .tint {
    position: absolute;
    z-index: -1;
    inset: 0;
    border: 1px solid rgba(255, 255, 255, 0.22);
    border-radius: inherit;
    background: rgba(28, 28, 30, 0.706);
  }
  .row {
    display: flex;
    align-items: center;
    height: 28px;
    margin-bottom: 12px;
    font-size: 21px;
    font-weight: 600;
    white-space: nowrap;
  }
  .icon {
    flex: none;
    width: 22px;
    height: 22px;
    margin: 1px 9px 0 0;
    overflow: visible;
  }
  .icon path {
    fill: none;
    stroke: #1c1c1c;
    stroke-width: 2.2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .bang {
    fill: #1c1c1c;
  }
  .value {
    display: flex;
    gap: 5px;
    margin-left: auto;
  }
  .number {
    position: relative;
  }
  .number span {
    display: inline-block;
    transform-origin: 50% 56%;
  }
  .number i {
    position: absolute;
    right: 1px;
    top: calc(50% + 0.2px);
    height: 2.6px;
    border-radius: 1.3px;
    background: currentColor;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 34px;
  }
  .bar i {
    width: 10px;
    height: 26px;
    border-radius: 2px;
  }
  .bar i.mark {
    height: 34px;
  }
  .labels {
    position: relative;
    height: 18px;
    margin-top: 6px;
    font-size: 13px;
    color: #9e9e9e;
  }
  .labels span {
    position: absolute;
    left: 0;
    top: 0;
  }
  .labels .title {
    font-weight: 600;
  }
  .labels .centre {
    transform: translateX(-50%);
  }
  .labels .end {
    left: auto;
    right: 0;
  }
</style>
