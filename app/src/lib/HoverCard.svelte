<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { t } from "./i18n.svelte";
  import TurnText from "./TurnText.svelte";
  import { fraction, shortLoudness, unit } from "./levelUnit.svelte";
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

  let battery = $state.raw(untrack(() => read().battery ?? null));

  onMount(() => {
    const timer = window.setInterval(() => {
      const reading = read();
      look = card.step(reading);
      battery = reading.battery ?? null;
    }, 1000 / FPS);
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
  const sides = $derived<[string, string][]>([
    [minus(look.number), "dBFS"],
    [String(Math.round(fraction(look.db) * 100)), "%"],
  ]);
  const long = $derived(Math.max(...sides.map(([value, name]) => value.length + name.length)));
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
    <span class="status" style:opacity={look.textOpacity}>{look.word ? shortLoudness(look.word) : text(look.status)}</span>
    <span class="value" style:color={look.value}>
      {#each sides as [value, name], side (side)}
        {@const shown = unit.percent === (side === 1)}
        {@const start = long - value.length - name.length}
        <span class="face" class:shown aria-hidden={!shown}>
          <span class="number"><span class="figures" style:transform="scaleY({look.fold})" style:opacity={look.fold < 0.02 ? 0 : 1}><TurnText text={value} {shown} turning={unit.turning} {start} /></span><i style:opacity={shown ? look.line : 0} style:width="calc(10px + (100% - 12px) * {look.fold})"></i></span>
          <TurnText text={name} {shown} turning={unit.turning} start={start + value.length} />
        </span>
      {/each}
    </span>
  </div>
  <div class="bar">
    {#each segments as i (i)}
      <i class:mark={i === MARK_INDEX} style:background={look.segments[i]}></i>
    {/each}
  </div>
  <div class="labels">
    <span style:opacity={look.min}>{minus(SCALE_MIN)}</span>
    <!-- A short look at the battery, there from the first moment; the name
         writes itself in beside it and stays a little longer. -->
    <span class="intro">
      {#if battery}
        <span class="battery" style:opacity={look.battery} style:--pitch="{SEG + GAP}px" class:low={battery.low && !battery.charging} class:critical={battery.critical && !battery.charging} role="img" aria-label={t(`Akku ${battery.label}`, `Battery ${battery.label}`)}>
          {#each Array.from({ length: 6 }, (_, i) => i) as i (i)}<i class:on={i < battery.bars}></i>{/each}
          {#if battery.charging}<svg class="bolt" viewBox="0 0 16 16" aria-hidden="true"><path d="M9 1.5L3.5 9H8l-1 5.5L12.5 7H8z" /></svg>{/if}
        </span>
      {/if}
      <span class="title" style:opacity={look.title} style:mask-image="linear-gradient(90deg, #000 {look.titleReveal * 100}%, transparent {(look.titleReveal + 0.2) * 100}%)">{t("Mikrofonpegel", "Mic level")}</span>
    </span>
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
    display: grid;
    justify-items: end;
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }
  /* Decibels and 0 to 100 lie on top of each other. */
  .face {
    grid-area: 1 / 1;
    display: flex;
    gap: 5px;
  }
  .number {
    position: relative;
  }
  .figures {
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
  .labels > span {
    position: absolute;
    left: 0;
    top: 0;
  }
  .labels .intro {
    right: 0;
    text-align: center;
    white-space: nowrap;
  }
  .title {
    font-size: 12px;
    font-weight: 600;
  }
  /* Each of its bars is as wide as a segment above and the gap beside it, and
     starts right below it. */
  .battery {
    position: absolute;
    left: -3px;
    top: 2px;
    display: flex;
    gap: 2px;
    height: 10px;
    padding: 1.8px;
    border: 1.2px solid var(--charge);
    border-radius: 4px;
    --charge: #30d158;
  }
  .battery::after {
    content: "";
    position: absolute;
    left: calc(100% + 2px);
    top: 2.5px;
    width: 2px;
    height: 5px;
    border-radius: 0 2px 2px 0;
    background: var(--charge);
  }
  .battery.low {
    --charge: #ffd60a;
  }
  .battery.critical {
    --charge: #ff453a;
  }
  .battery i {
    width: calc(var(--pitch) - 2px);
    border-radius: 1.8px;
    background: rgba(255, 255, 255, 0.14);
  }
  .battery i.on {
    background: var(--charge);
  }
  .bolt {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 18px;
    height: 18px;
    transform: translate(-50%, -50%);
    fill: #ffd60a;
    stroke: #1c1c1e;
    stroke-width: 2.4;
    paint-order: stroke;
  }
  .labels .centre {
    transform: translateX(-50%);
  }
  .labels .end {
    left: auto;
    right: 0;
  }
</style>
