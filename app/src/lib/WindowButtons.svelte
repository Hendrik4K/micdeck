<script lang="ts">
  import { t } from "./i18n.svelte";

  let {
    maximized,
    onminimize,
    onmaximize,
    onclose,
  }: {
    maximized: boolean;
    onminimize: () => void;
    onmaximize: () => void;
    onclose: () => void;
  } = $props();
</script>

<!-- Minimize, maximize, close: at the right end of the last tab (Nav.svelte). -->
<div class="buttons">
  <button aria-label={t("Minimieren", "Minimize")} title={t("Minimieren", "Minimize")} onclick={onminimize}>
    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2 6h8" /></svg>
  </button>
  <button
    aria-label={maximized ? t("Verkleinern", "Restore") : t("Maximieren", "Maximize")}
    title={maximized ? t("Verkleinern", "Restore") : t("Maximieren", "Maximize")}
    onclick={onmaximize}
  >
    <svg viewBox="0 0 12 12" aria-hidden="true">
      {#if maximized}
        <rect x="1.8" y="3.8" width="6.4" height="6.4" rx="1.6" />
        <path d="M4.2 1.8h4a2 2 0 0 1 2 2v4" />
      {:else}
        <rect x="2" y="2" width="8" height="8" rx="2" />
      {/if}
    </svg>
  </button>
  <button class="close" aria-label={t("Schließen", "Close")} title={t("Schließen", "Close")} onclick={onclose}>
    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.4 2.4l7.2 7.2M9.6 2.4L2.4 9.6" /></svg>
  </button>
</div>

<style>
  .buttons {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  button {
    width: 34px;
    height: 30px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--text-2);
    transition: background 120ms, color 120ms;
  }
  button:hover {
    background: rgba(255, 255, 255, 0.09);
    color: var(--text);
  }
  button.close:hover {
    background: #d13438;
    color: #fff;
  }
  svg {
    width: 13px;
    height: 13px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
