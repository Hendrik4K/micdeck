<script lang="ts">
  import { i18n, type Lang } from "./i18n.svelte";

  let { onlanguage }: { onlanguage: (lang: Lang) => void } = $props();

  // clipPath ids must be unique per page; the flags can show twice.
  const uid = Math.random().toString(36).slice(2, 8);
</script>

<div class="flags" role="group" aria-label="Sprache / Language">
  <button
    class:active={i18n.lang === "de"}
    aria-pressed={i18n.lang === "de"}
    title="Deutsch"
    aria-label="Deutsch"
    onclick={() => onlanguage("de")}
  >
    <svg viewBox="0 0 5 3" aria-hidden="true">
      <rect width="5" height="1" fill="#000" /><rect y="1" width="5" height="1" fill="#D00" /><rect
        y="2"
        width="5"
        height="1"
        fill="#FFCE00"
      />
    </svg>
  </button>
  <button
    class:active={i18n.lang === "en"}
    aria-pressed={i18n.lang === "en"}
    title="English"
    aria-label="English"
    onclick={() => onlanguage("en")}
  >
    <svg viewBox="0 0 60 30" aria-hidden="true">
      <clipPath id="s-{uid}"><path d="M0,0 v30 h60 v-30 z" /></clipPath>
      <clipPath id="t-{uid}"><path d="M30,15 h30 v15 z v15 h-30 z h-30 v-15 z v-15 h30 z" /></clipPath>
      <g clip-path="url(#s-{uid})">
        <path d="M0,0 v30 h60 v-30 z" fill="#012169" />
        <path d="M0,0 L60,30 M60,0 L0,30" stroke="#fff" stroke-width="6" />
        <path d="M0,0 L60,30 M60,0 L0,30" clip-path="url(#t-{uid})" stroke="#C8102E" stroke-width="4" />
        <path d="M30,0 v30 M0,15 h60" stroke="#fff" stroke-width="10" />
        <path d="M30,0 v30 M0,15 h60" stroke="#C8102E" stroke-width="6" />
      </g>
    </svg>
  </button>
</div>

<style>
  .flags {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  button {
    display: grid;
    place-items: center;
    padding: 4px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: none;
    cursor: pointer;
    opacity: 0.45;
    transition:
      opacity 0.15s,
      border-color 0.15s,
      background 0.15s;
  }
  button:hover {
    opacity: 0.85;
  }
  button.active {
    opacity: 1;
    border-color: var(--line);
    background: rgba(255, 255, 255, 0.06);
  }
  svg {
    display: block;
    width: 27px;
    height: 18px;
    border-radius: 3px;
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.12);
  }
</style>
