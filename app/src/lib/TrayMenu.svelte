<script lang="ts">
  // The right-click menu of the taskbar icon. Layout and motion follow the
  // tray menu of Pi Relay, colours are MicDeck's. Sizes as in tray_menu_win.rs.
  import { onMount, tick } from "svelte";
  import logo from "../assets/logo.webp";
  import logoMuted from "../assets/logo-muted.webp";
  import { t } from "./i18n.svelte";
  import LetterText from "./LetterText.svelte";
  import { latestVersion, menu, newer, type MenuAction } from "./menuState.svelte";

  let {
    act,
    look = latestVersion,
  }: {
    act: (what: MenuAction, name?: string) => void;
    /** Asks for the newest version; the preview puts its own answer here. */
    look?: typeof latestVersion;
  } = $props();

  const muted = $derived(menu.state.muted === true);
  const inputs = $derived(menu.state.inputs);
  const VERSION = `MicDeck ${__APP_VERSION__}`;
  const OUT = 170;
  const IN = 230;
  const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

  let root: HTMLElement;
  let hovered = $state("");
  let list = $state(false);

  // The version line. Texts change by sliding: the old one out to the left,
  // the new one in from the right, so the menu never jumps.
  let line = $state({ text: VERSION, tone: "quiet" });
  let words: HTMLElement;
  let checking = false;
  let found = $state(false);
  let alive = true;

  async function say(text: string, tone: "quiet" | "busy" | "news") {
    const slide = (from: Keyframe, to: Keyframe, duration: number) =>
      words.animate([from, to], { duration, easing: "cubic-bezier(0.215, 0.61, 0.355, 1)", fill: "both" }).finished.catch(() => undefined);
    const here = { transform: "none", opacity: 1 };
    await slide(here, { transform: "translateX(-26px)", opacity: 0 }, OUT);
    if (!alive) return;
    line = { text, tone };
    await tick();
    await slide({ transform: "translateX(26px)", opacity: 0 }, here, IN);
  }

  function glow() {
    words.animate(
      [{}, { color: "#2fe38a", textShadow: "0 0 14px rgba(47, 227, 138, 0.75)" }, {}],
      { duration: 1100, easing: "ease-in-out" },
    );
  }

  async function check() {
    if (checking) return;
    checking = true;
    found = false;
    const answer = Promise.all([look(), wait(1300)]);
    await say(t("Suche nach Updates …", "Checking for updates …"), "busy");
    const [version] = await answer;
    if (!alive) return;
    if (version === "offline" || version === "failed") {
      await say(version === "offline" ? t("Keine Verbindung", "No connection") : t("Gerade nicht prüfbar", "Can't check right now"), "busy");
      await wait(2400);
      if (alive) await say(VERSION, "quiet");
    } else if (newer(version, __APP_VERSION__)) {
      await say(t(`Version ${version} ist da`, `Version ${version} is out`), "news");
      found = true;
    } else {
      await say(VERSION, "quiet");
      if (alive) glow();
    }
    checking = false;
  }

  onMount(() => {
    root.focus();
    return () => (alive = false);
  });

  function keys(e: KeyboardEvent) {
    if (e.key === "Escape") return act("close");
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp" && e.key !== "Home" && e.key !== "End") return;
    e.preventDefault();
    const rows = [...root.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")].filter((b) => !b.closest("[inert]"));
    const at = rows.indexOf(document.activeElement as HTMLButtonElement);
    const to = e.key === "Home" ? 0 : e.key === "End" ? rows.length - 1 : e.key === "ArrowDown" ? (at + 1) % rows.length : at < 0 ? rows.length - 1 : (at - 1 + rows.length) % rows.length;
    rows[to]?.focus({ focusVisible: true } as FocusOptions);
  }

  const over = (id: string) => ({
    onpointerenter: () => (hovered = id),
    onpointerleave: () => hovered === id && (hovered = ""),
  });
</script>

<svelte:window onkeydown={keys} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="around" onclick={(e) => e.target === e.currentTarget && act("close")}>
  <div class="menu" class:leaving={menu.leaving} role="menu" tabindex="-1" bind:this={root}>
    <div class="head">
      <button class="version {line.tone}" role="menuitem" title={found ? undefined : t("Klicken: nach Updates suchen", "Click: check for updates")} aria-label={line.text} onclick={check} {...over("version")}>
        <img src={muted ? logoMuted : logo} alt="" />
        <span class="clip"><span class="words" bind:this={words}><LetterText text={line.text} motion="wave" active={hovered === "version"} /></span></span>
      </button>
      {#if found}
        <button class="get" role="menuitem" title={t("Download-Seite öffnen", "Open the download page")} aria-label={t("Download-Seite öffnen", "Open the download page")} onclick={() => act("download")}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><g class="arrow"><path d="M8 2v7.5M4.8 6.5 8 9.7l3.2-3.2" /></g><path d="M2.8 13.3h10.4" /></svg>
        </button>
      {/if}
    </div>

    <div class="rows">
      <button class="row open" role="menuitem" onclick={() => act("open")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6.5 3H4a1.5 1.5 0 0 0-1.5 1.5V12A1.5 1.5 0 0 0 4 13.5h7.5A1.5 1.5 0 0 0 13 12V9.5" /><path class="arrow" d="M7.5 8.5 13.5 2.5M9.5 2.5h4v4" /></svg>
        <span>{t("MicDeck öffnen", "Open MicDeck")}</span>
      </button>
      <button class="row mute" class:muted role="menuitem" disabled={menu.state.muted === null} onclick={() => act("mute")}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="5.75" y="1.5" width="4.5" height="7.5" rx="2.25" /><path d="M3.3 7.3a4.7 4.7 0 0 0 9.4 0M8 12v2.5" /><path class="slash" pathLength="1" d="M2.5 2 13.5 14" /></svg>
        <span>{muted ? t("Stummschaltung aufheben", "Unmute") : t("Stummschalten", "Mute")}</span>
      </button>
      <button class="row input" role="menuitem" aria-expanded={list} disabled={!inputs.length} onclick={() => (list = !list)}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path class="b1" d="M3 6v4" /><path class="b2" d="M6.3 3.5v9" /><path class="b3" d="M9.7 5v6" /><path class="b4" d="M13 6.5v3" /></svg>
        <span>{t("Audioeingang", "Audio input")}</span>
        <svg class="chevron" class:up={list} viewBox="0 0 16 16" aria-hidden="true"><path d="m4.5 6.3 3.5 3.5 3.5-3.5" /></svg>
      </button>
      <div class="list" class:shown={list} inert={!list} style:--n={Math.min(8, inputs.length)}>
        <div>
          {#each inputs as input (input.name)}
            <button class="row choice" class:current={input.current} role="menuitemradio" aria-checked={input.current} title={input.label} onclick={() => act("input", input.name)}>
              <i></i><span>{input.label}</span>
            </button>
          {/each}
        </div>
      </div>
    </div>

    <button class="quit" role="menuitem" aria-label={t("Beenden", "Quit")} onclick={() => act("quit")} {...over("quit")}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M9 1.5H2v13h7" /><path class="arrow" d="M6 8h9M12 5l3 3-3 3" /></svg>
      <LetterText text={t("Beenden", "Quit")} motion="shake" active={hovered === "quit"} />
    </button>
  </div>
</div>

<style>
  .around {
    display: flex;
    align-items: flex-end;
    box-sizing: border-box;
    height: 100%;
    padding: 12px;
    font-family: "Segoe UI Variable Text", "Segoe UI", sans-serif;
    font-size: 13.5px;
    line-height: 18px;
    color: #eef1f4;
    user-select: none;
    cursor: default;
  }
  .menu {
    box-sizing: border-box;
    width: 264px;
    overflow: hidden;
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 12px;
    outline: none;
    background: #111418;
    box-shadow: 0 3px 10px rgba(0, 0, 0, 0.5);
    animation: arrive 170ms cubic-bezier(0.215, 0.61, 0.355, 1);
  }
  .menu.leaving {
    opacity: 0;
    transition: opacity 120ms ease-out;
  }
  @keyframes arrive {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }

  button {
    box-sizing: border-box;
    margin: 0;
    border: 0;
    background: none;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: default;
    outline: none;
  }
  svg {
    flex: none;
    width: 16px;
    height: 16px;
    overflow: visible;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .head {
    position: relative;
    height: 46px;
  }
  .head::after,
  .quit::before {
    content: "";
    position: absolute;
    left: 12px;
    right: 12px;
    height: 1px;
    background: rgba(255, 255, 255, 0.09);
  }
  .head::after {
    bottom: 0;
  }
  .version {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 45px;
    padding: 0 14px 0 12px;
  }
  .version img {
    width: 24px;
    height: 24px;
  }
  /* Room for letters that jump, sides cut off where texts slide. */
  .clip {
    flex: 1;
    overflow: hidden;
    padding: 6px 2px;
  }
  .words {
    display: inline-block;
    color: #a6aeb9;
    transition: color 200ms;
  }
  .version:hover .words,
  .busy .words {
    color: #eef1f4;
  }
  .news .words,
  .news:hover .words {
    color: #fbbf24;
  }
  .get {
    position: absolute;
    right: 10px;
    top: 9px;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
    color: #fbbf24;
    background: rgba(251, 191, 36, 0.2);
    animation: pop 260ms cubic-bezier(0.34, 1.56, 0.64, 1);
    transition: background 120ms;
  }
  .get:hover {
    background: rgba(251, 191, 36, 0.34);
  }
  .get:hover .arrow {
    animation: drop 520ms ease-in-out;
  }
  @keyframes pop {
    from {
      transform: scale(0.4);
      opacity: 0;
    }
  }
  @keyframes drop {
    40% {
      transform: translateY(2px);
    }
  }

  .rows {
    padding: 6px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 13px;
    width: 100%;
    height: 32px;
    padding: 0 10px 0 11px;
    border-radius: 7px;
    transition: background 110ms;
  }
  .row > span {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: transform 200ms cubic-bezier(0.215, 0.61, 0.355, 1);
  }
  .row > svg:first-child {
    color: #69727e;
    transition: color 150ms;
  }
  .row:hover:enabled,
  .row:focus-visible {
    background: #1e2329;
  }
  .row:hover:enabled > span {
    transform: translateX(3px);
  }
  .row:hover:enabled > svg:first-child {
    color: #2fe38a;
  }
  .row:disabled {
    color: #69727e;
  }
  .version:focus-visible,
  .get:focus-visible,
  .quit:focus-visible {
    background: #1e2329;
  }

  .open .arrow {
    transition: transform 220ms cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .open:hover .arrow {
    transform: translate(1.5px, -1.5px);
  }
  .slash {
    stroke-dasharray: 1;
    stroke-dashoffset: 1;
    opacity: 0;
    transition:
      stroke-dashoffset 260ms ease-out,
      opacity 60ms;
  }
  /* The symbol shows what a click makes of it. */
  .mute:hover:enabled:not(.muted) > svg:first-child,
  .mute.muted > svg:first-child {
    color: #f87171;
  }
  .mute.muted:hover:enabled > svg:first-child {
    color: #2fe38a;
  }
  .mute:hover:enabled:not(.muted) .slash,
  .mute.muted:not(:hover) .slash {
    stroke-dashoffset: 0;
    opacity: 1;
  }
  .input:hover path {
    transform-origin: 50% 50%;
    transform-box: fill-box;
  }
  .input:hover .b1 {
    animation: bar 620ms ease-in-out infinite alternate;
  }
  .input:hover .b2 {
    animation: bar 480ms -200ms ease-in-out infinite alternate;
  }
  .input:hover .b3 {
    animation: bar 560ms -350ms ease-in-out infinite alternate;
  }
  .input:hover .b4 {
    animation: bar 430ms -100ms ease-in-out infinite alternate;
  }
  @keyframes bar {
    from {
      transform: scaleY(0.45);
    }
    to {
      transform: scaleY(1.3);
    }
  }
  .chevron {
    width: 14px;
    height: 14px;
    color: #69727e;
    transform: rotate(180deg);
    transition: transform 220ms cubic-bezier(0.215, 0.61, 0.355, 1);
  }
  .chevron.up {
    transform: none;
  }

  .list {
    height: 0;
    opacity: 0;
    overflow: hidden;
    transition:
      height 220ms cubic-bezier(0.215, 0.61, 0.355, 1),
      opacity 160ms;
  }
  .list.shown {
    height: calc(var(--n) * 30px);
    opacity: 1;
  }
  .list > div {
    height: calc(var(--n) * 30px);
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: #3a424c transparent;
  }
  .choice {
    height: 30px;
    font-size: 12.5px;
    color: #a6aeb9;
  }
  .choice i {
    flex: none;
    width: 6px;
    height: 6px;
    margin: 0 5px;
    border-radius: 50%;
    background: #3a424c;
    transition:
      background 150ms,
      transform 200ms cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .choice:hover i {
    background: #2fe38a;
    transform: scale(1.35);
  }
  .choice.current {
    color: #eef1f4;
  }
  .choice.current i {
    background: #2fe38a;
    box-shadow: 0 0 6px rgba(47, 227, 138, 0.6);
  }

  .quit {
    position: relative;
    display: flex;
    align-items: center;
    gap: 13px;
    width: 100%;
    height: 42px;
    padding: 0 16px 0 17px;
    color: #f87171;
  }
  .quit::before {
    top: 0;
  }
  .quit .arrow {
    transition: transform 240ms cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .quit:hover .arrow {
    transform: translateX(2px);
  }

  @media (prefers-reduced-motion: reduce) {
    *,
    .menu {
      animation: none !important;
      transition: none !important;
    }
  }
</style>
