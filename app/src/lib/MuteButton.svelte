<script lang="ts">
  import { t } from "./i18n.svelte";
  // The button names what a click does, not the current state: red while the
  // microphone is live, green while it is muted.
  let { muted, onclick }: { muted: boolean; onclick: () => void } = $props();
</script>

<button
  class="mute"
  class:unmute={muted}
  {onclick}
  title={muted ? t("Stummschaltung aufheben", "Unmute") : t("Stummschalten – auch am Empfänger selbst", "Mute – on the receiver itself too")}
>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <rect x="8.5" y="3" width="7" height="11.5" rx="3.5" />
    <path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" />
    <path class="slash" pathLength="1" d="M3.5 3.5l17 17" />
  </svg>
  <span>{muted ? t("Einschalten", "Unmute") : t("Stummschalten", "Mute")}</span>
</button>

<style>
  .mute {
    --c: var(--error);
    width: 100%;
    height: 54px;
    border-radius: 999px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 11px;
    font: inherit;
    font-size: 16px;
    font-weight: 650;
    white-space: nowrap;
    color: var(--c);
    background: color-mix(in srgb, var(--c) 8%, transparent);
    border: 2px solid var(--c);
    box-shadow: 0 0 18px color-mix(in srgb, var(--c) 20%, transparent);
    cursor: pointer;
    transition: background 140ms, color 300ms, border-color 300ms, box-shadow 300ms;
  }
  .mute.unmute {
    --c: var(--accent);
  }
  .mute:hover {
    background: color-mix(in srgb, var(--c) 16%, transparent);
  }
  svg {
    flex: none;
    width: 26px;
    height: 26px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
  }
  .slash {
    stroke-dasharray: 1;
    transition: stroke-dashoffset 260ms ease, opacity 260ms;
  }
  .unmute .slash {
    stroke-dashoffset: 1;
    opacity: 0;
  }
</style>
