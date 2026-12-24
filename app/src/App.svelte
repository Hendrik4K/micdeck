<script lang="ts">
  import { onMount, tick } from "svelte";
  import { connect, ownFrame, type Backend, type DeviceName, type WindowPlace } from "./lib/api";
  import { pace, paceCssLoops } from "./lib/pace.svelte";
  import type { AppSettingName, AppSettings, CheckLevel, DeviceImages, LevelFrame, SetupStep, Snapshot } from "./lib/types";
  import Nav, { type Page } from "./lib/Nav.svelte";
  import WindowButtons from "./lib/WindowButtons.svelte";
  import Overview from "./pages/Overview.svelte";
  import Device from "./pages/Device.svelte";
  import Diagnose from "./pages/Diagnose.svelte";
  import AppPage from "./pages/AppPage.svelte";
  import { i18n, t, type Lang } from "./lib/i18n.svelte";

  let snapshot = $state<Snapshot | null>(null);
  let level = $state<LevelFrame | null>(null);
  let appSettings = $state<AppSettings | null>(null);
  let setupSteps = $state<SetupStep[]>([]);
  let images = $state<DeviceImages>({ receiver: null, transmitter: null, leds: null });
  let failure = $state<string | null>(null);
  let page = $state<Page>(storedPage());
  /** Wall clock for fading out setting feedback. */
  let now = $state(Date.now());
  let backend: Backend | undefined;
  let place = $state<WindowPlace>("free");
  /** The window in front has the stronger shadow. */
  let focused = $state(true);

  const PAGES: Page[] = ["overview", "device", "diagnose", "app"];
  /** Window width the layout is drawn for (default window size). */
  const DESIGN_WIDTH = 1240;
  // One dark frame holds the bar and, below it, the page's first panel, as
  // wide as that panel. The active page's tab runs down into that panel like
  // an index card. Switching pages folds it all up and open again (see `go`).
  /** Space between the frame's edge and the bar. */
  const FRAME_PAD = 6;
  const FOLD_MS = 240;
  const MOVE_MS = 220;
  const FADE_MS = 170;
  const FOLD_EASING = "cubic-bezier(0.3, 0.7, 0.2, 1)";
  let mainEl = $state<HTMLElement | null>(null);
  let header = $state<HTMLElement | null>(null);
  let frame = $state<{ top: number; height: number } | null>(null);
  let tab = $state<{ left: number; top: number; width: number; height: number; radius: string } | null>(null);
  /** How far the tab reaches under the panel, behind its rounded corners. */
  const TAB_OVERLAP = 24;
  /** Folded up during a page change: frame and tab end at the bar. */
  let folded = $state(false);
  let observer: ResizeObserver | undefined;
  let observedPanel: HTMLElement | null = null;

  async function measureFrame() {
    await tick();
    if (!header || !mainEl) return;
    const top = header.offsetTop - FRAME_PAD;
    const panel = folded ? null : mainEl.querySelector<HTMLElement>(".page > :first-child");
    const bottom = panel ? panel.offsetTop + panel.offsetHeight : header.offsetTop + header.offsetHeight + FRAME_PAD;
    frame = { top, height: bottom - top };
    const active = header.querySelector<HTMLElement>('nav button[aria-current="page"]');
    if (active && folded) {
      // Folded up: a round bubble around the label, which then moves.
      const height = active.offsetHeight - 12;
      tab = {
        left: active.offsetLeft + 4,
        top: active.offsetTop + 6,
        width: active.offsetWidth - 8,
        height,
        radius: `${height / 2}px`,
      };
    } else if (active) {
      // Open: square at the bottom, running into the panel. MicDeck at the
      // left end fills the frame's corner, so there is one curve, not two.
      const atLeft = active.offsetLeft <= FRAME_PAD + 2;
      const left = atLeft ? 0 : active.offsetLeft;
      const tabTop = atLeft ? -FRAME_PAD : active.offsetTop;
      const tabBottom = panel ? panel.offsetTop - header.offsetTop + TAB_OVERLAP : active.offsetTop + active.offsetHeight;
      tab = {
        left,
        top: tabTop,
        width: active.offsetLeft + active.offsetWidth - left,
        height: tabBottom - tabTop,
        radius: atLeft ? "22px 14px 0 0" : "14px 14px 0 0",
      };
    } else {
      tab = null;
    }
    // One observer for good: a new one reports at once, which would
    // measure again, create the next one, and so on every frame.
    if (!observer) {
      observer = new ResizeObserver(() => measureFrame());
      observer.observe(header);
    }
    if (panel !== observedPanel) {
      if (observedPanel) observer.unobserve(observedPanel);
      if (panel) observer.observe(panel);
      observedPanel = panel;
    }
  }
  $effect(() => {
    void page;
    void snapshot?.simulated;
    void failure;
    measureFrame();
  });

  // The window ends below the page and grows or shrinks with it (only the
  // settings page is taller); the user only chooses the width.
  let pageObserver: ResizeObserver | undefined;
  let fitTimer = 0;
  function fitWindow() {
    window.clearTimeout(fitTimer);
    fitTimer = window.setTimeout(() => {
      const pageEl = mainEl?.querySelector<HTMLElement>(".page");
      if (!pageEl || !backend) return;
      const zoom = Number(document.documentElement.style.zoom || 1);
      const bottom = pageEl.offsetTop + pageEl.offsetHeight + (ownFrame ? 14 : 22);
      backend.fitHeight(Math.ceil(bottom * zoom)).catch(() => {});
    }, 80);
  }
  const ready = $derived(snapshot !== null);
  $effect(() => {
    void page;
    void ready;
    void failure;
    tick().then(() => {
      pageObserver?.disconnect();
      const pageEl = mainEl?.querySelector<HTMLElement>(".page");
      if (!pageEl) return;
      pageObserver = new ResizeObserver(fitWindow);
      pageObserver.observe(pageEl);
    });
  });

  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const parts = () => ({
    panel: mainEl?.querySelector<HTMLElement>(".page > :first-child") ?? null,
    rest: [...(mainEl?.querySelectorAll<HTMLElement>(".page > :not(:first-child)") ?? [])],
  });
  let switching = false;
  let queued: Page | null = null;

  /** Page change: the lower panels fade out while the first one folds up
   *  with the frame; the tab moves over; the new panel folds open, then
   *  its lower panels fade in. */
  async function switchTo(next: Page) {
    switching = true;
    const old = parts();
    for (const el of old.rest) el.animate([{ opacity: 1 }, { opacity: 0 }], { duration: FADE_MS, fill: "forwards" });
    old.panel?.animate([{ clipPath: "inset(0 0 0 0)" }, { clipPath: "inset(0 0 100% 0)" }], {
      duration: FOLD_MS,
      delay: 60,
      easing: FOLD_EASING,
      fill: "forwards",
    });
    await wait(60);
    folded = true;
    await measureFrame();
    await wait(FOLD_MS);

    page = next;
    remember(next);
    await tick();
    const fresh = parts();
    if (fresh.panel) fresh.panel.style.clipPath = "inset(0 0 100% 0)";
    for (const el of fresh.rest) el.style.opacity = "0";
    await measureFrame();
    await wait(MOVE_MS);

    folded = false;
    await measureFrame();
    if (fresh.panel) {
      const panel = fresh.panel;
      panel.style.clipPath = "";
      panel.animate([{ clipPath: "inset(0 0 100% 0)" }, { clipPath: "inset(0 0 0 0)" }], { duration: FOLD_MS, easing: FOLD_EASING });
    }
    await wait(FOLD_MS - 60);
    for (const el of fresh.rest) {
      el.style.opacity = "";
      el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: FADE_MS + 40 });
    }
    switching = false;
    if (queued && queued !== page) {
      const again = queued;
      queued = null;
      void switchTo(again);
    }
    queued = null;
  }

  function storedPage(): Page {
    try {
      const p = localStorage.getItem("micdeck.page") as Page | null;
      return p && PAGES.includes(p) ? p : "overview";
    } catch {
      return "overview";
    }
  }

  function go(next: Page) {
    if (switching) {
      queued = next;
    } else if (next !== page) {
      void switchTo(next);
    }
  }

  function remember(next: Page) {
    try {
      localStorage.setItem("micdeck.page", next);
    } catch {
      // Remembering the page is a convenience only.
    }
  }

  // In stereo mode the receiver puts transmitter 1 left and 2 right.
  const channelLabels = $derived.by(() => {
    const stereo = snapshot?.receiver?.settings["stereo"] === "stereo";
    return stereo
      ? [t("Sender 1 · L", "Transmitter 1 · L"), t("Sender 2 · R", "Transmitter 2 · R")]
      : [t("Links", "Left"), t("Rechts", "Right")];
  });

  const worst = $derived.by((): CheckLevel => {
    const levels = snapshot?.checks.map((c) => c.level) ?? [];
    return levels.includes("error") ? "error" : levels.includes("warn") ? "warn" : "ok";
  });

  /** Fire and forget, but a failed call shows up in the log, not as an
   *  unhandled rejection. */
  const safe = (call: Promise<unknown> | undefined) => {
    call?.catch((e) => console.error("MicDeck:", e));
  };

  // Without a title bar the tab bar moves the window: a press that travels a
  // little drags, a click still opens the page.
  const DRAG_FROM_PX = 5;
  function dragFrom(e: PointerEvent) {
    if (!ownFrame || e.button !== 0 || (e.target as Element).closest(".window-buttons")) return;
    const { clientX, clientY } = e;
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    };
    const move = (m: PointerEvent) => {
      if (!(m.buttons & 1)) return stop();
      if (Math.hypot(m.clientX - clientX, m.clientY - clientY) < DRAG_FROM_PX) return;
      stop();
      safe(backend?.dragWindow());
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  }

  const actions = {
    toggleMute: () => safe(backend?.setMuted(!snapshot?.audio.source?.muted)),
    startMicTest: () => safe(backend?.startMicTest()),
    stopMicTest: () => safe(backend?.stopMicTest()),
    setSetting: (id: string, value: string) => safe(backend?.setDeviceSetting(id, value)),
    setJack: (nodeName: string) => safe(backend?.setJackInput(nodeName)),
    restart: () => safe(backend?.restartReceiver()),
    setImage: async (device: DeviceName, file: File) => {
      if (backend) images = await backend.setDeviceImage(device, file);
    },
    resetImage: async (device: DeviceName) => {
      if (backend) images = await backend.resetDeviceImage(device);
    },
    runSetup: async (step: SetupStep) => {
      if (backend) setupSteps = await backend.runSetup(step);
    },
    setDefaultInput: async () => {
      await backend?.setDefaultInput();
    },
  };

  /** The new default shows up with the next snapshot. */
  async function setInput(nodeName: string) {
    await backend?.setInput(nodeName);
  }

  async function setAppSetting(setting: AppSettingName, on: boolean) {
    try {
      if (backend) appSettings = await backend.setAppSetting(setting, on);
    } catch (e) {
      console.error("MicDeck:", e);
    }
  }

  async function setLanguage(language: Lang) {
    const before = i18n.lang;
    i18n.lang = language;
    try {
      if (backend) appSettings = await backend.setLanguage(language);
    } catch (e) {
      i18n.lang = before;
      console.error("MicDeck:", e);
    }
  }

  // The backend's choice (saved pick or system language) wins.
  $effect(() => {
    if (appSettings) i18n.lang = appSettings.language;
  });

  // The window title and the page language follow too.
  $effect(() => {
    document.documentElement.lang = i18n.lang;
  });

  onMount(() => {
    let closed = false;
    const unlisten: Array<() => void> = [];
    const reportVisibility = () => {
      safe(backend?.setMeterWanted(document.visibilityState === "visible"));
    };
    const clock = window.setInterval(() => (now = Date.now()), 1000);
    // Below the designed width everything shrinks together instead of
    // cutting text off.
    const fit = () => {
      const zoom = String(Math.min(1, Math.max(0.6, window.innerWidth / DESIGN_WIDTH)));
      document.documentElement.style.setProperty("zoom", zoom);
      document.documentElement.style.setProperty("--zoom", zoom);
    };
    fit();
    const checkPlace = () => {
      if (ownFrame) backend?.windowPlace().then((p) => (place = p), () => {});
    };
    window.addEventListener("resize", checkPlace);
    const checkFocus = () => (focused = document.hasFocus());
    unlisten.push(paceCssLoops());
    checkFocus();
    window.addEventListener("focus", checkFocus);
    window.addEventListener("blur", checkFocus);
    window.addEventListener("resize", fit);
    window.addEventListener("resize", measureFrame);
    window.addEventListener("resize", fitWindow);

    (async () => {
      try {
        backend = await connect();
        checkPlace();
        // Listeners registered after the page went away are removed at once.
        const listen = (u: () => void) => (closed ? u() : unlisten.push(u));
        listen(
          await backend.onSnapshot((s) => {
            snapshot = s;
            // The backend answers again: an earlier start error is over.
            failure = null;
          }),
        );
        // Unseen, only a running microphone test still needs the level.
        listen(await backend.onLevel((f) => {
          if (!pace.rest || snapshot?.audio.micTest.kind !== "idle") level = f;
        }));
        listen(await backend.onRest((rest) => (pace.rest = rest)));
        listen(await backend.onAppSettings((s) => (appSettings = s)));
        snapshot = await backend.initial();
        appSettings = await backend.appSettings();
        // Pictures and setup steps are extras: the page works without them.
        images = await backend.deviceImages().catch(() => images);
        setupSteps = await backend.setupSteps().catch(() => []);
        const asked = (await backend.startPage()) as Page | null;
        if (asked && PAGES.includes(asked)) page = asked;
        if (closed) return;
        reportVisibility();
        document.addEventListener("visibilitychange", reportVisibility);
      } catch (e) {
        failure = e instanceof Error ? e.message : String(e);
      }
    })();

    return () => {
      closed = true;
      window.clearInterval(clock);
      window.removeEventListener("resize", fit);
      window.removeEventListener("resize", checkPlace);
      window.removeEventListener("focus", checkFocus);
      window.removeEventListener("blur", checkFocus);
      window.removeEventListener("resize", measureFrame);
      window.removeEventListener("resize", fitWindow);
      pageObserver?.disconnect();
      observer?.disconnect();
      unlisten.forEach((u) => u());
      document.removeEventListener("visibilitychange", reportVisibility);
      void backend?.setMeterWanted(false);
    };
  });
</script>

{#if ownFrame}<div class="corners" class:focused></div>{/if}
<div class="shell" class:own={ownFrame} class:docked={place !== "free"} style:--state={snapshot?.audio.source?.muted === true ? "var(--error)" : "var(--accent)"} style:--symbol={snapshot?.audio.source?.muted === true ? "var(--text-2)" : "var(--accent)"}>
  <!-- The strip above the tabs. Tauri moves the window here and maximizes it
       on a double click. -->
  {#if ownFrame}<div class="grip" data-tauri-drag-region></div>{/if}
  <main bind:this={mainEl} style:--sheet={page === "overview" ? "var(--surface)" : "var(--sheet-sub)"}>
    {#if frame}
      <div class="frame" style:top="{frame.top}px" style:height="{frame.height}px"></div>
    {/if}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header class="top" bind:this={header} onpointerdown={dragFrom}>
      {#if tab}
        <div
          class="tab"
          style:left="{tab.left}px"
          style:top="{tab.top}px"
          style:width="{tab.width}px"
          style:height="{tab.height}px"
          style:--neck="{tab.height - TAB_OVERLAP}px"
          style:border-radius={tab.radius}
          class:at-left={tab.left === 0}
          class:open={!folded}
        ></div>
      {/if}
      {#snippet windowButtons()}
        <WindowButtons
          maximized={place === "maximized"}
          onminimize={() => safe(backend?.minimizeWindow())}
          onmaximize={() => safe(backend?.toggleMaximizeWindow())}
          onclose={() => safe(backend?.closeWindow())}
        />
      {/snippet}
      <Nav {page} diagnose={worst} muted={snapshot?.audio.source?.muted === true} onselect={go} end={ownFrame ? windowButtons : undefined} />
      {#if snapshot?.simulated}
        <div class="demo" role="status" title="{snapshot.demoLabel ?? t('Simulierte Daten', 'Simulated data')} – {t('keine echten Messwerte', 'no real measurements')}">
          <strong>Demo</strong>
          <span>{snapshot.demoLabel ?? t("Simulierte Daten", "Simulated data")}</span>
        </div>
      {/if}
    </header>

    {#if failure}
      <section class="card">
        <h3 class="label-caps">{t("Fehler", "Error")}</h3>
        <p class="muted">{failure}</p>
      </section>
    {:else if snapshot}
      {#if page === "overview"}
        <Overview {snapshot} {level} {images} labels={channelLabels} setup={setupSteps} {now} {actions} {go} />
      {:else if page === "device"}
        <Device {snapshot} {images} {now} onchange={actions.setSetting} onrestart={actions.restart} onlanguage={setLanguage} />
      {:else if page === "diagnose"}
        <Diagnose {snapshot} />
      {:else}
        <AppPage settings={appSettings} audio={snapshot.audio} hasStatus={snapshot.receiver?.link.kind === "open"} onchange={setAppSetting} onlanguage={setLanguage} oninput={setInput} />
      {/if}
    {:else}
      <p class="muted">{t("Starte …", "Starting …")}</p>
    {/if}
  </main>
</div>

<style>
  .shell {
    height: 100%;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }
  /* Windows draws the shadow around its own, smaller corners. Behind ours it
     would leave bright wedges: filled with the same shade, measured. The
     first row has it already. */
  .corners {
    position: fixed;
    inset: calc(1px / var(--zoom, 1)) 0 0;
    /* Matches the soft edge of Windows' own 8 px corner. */
    border-radius: calc(7px / var(--zoom, 1));
    --top: rgba(0, 0, 0, 0.17);
    --side: rgba(0, 0, 0, 0.29);
    --bottom: rgba(0, 0, 0, 0.36);
    background: linear-gradient(to top, var(--bottom), var(--side) 24px, var(--side) 50%, var(--top) 50%);
  }
  .corners.focused {
    --top: rgba(0, 0, 0, 0.21);
    --side: rgba(0, 0, 0, 0.39);
    --bottom: rgba(0, 0, 0, 0.48);
  }
  /* Own frame: the corner follows the 22 px corner of the frame inside. */
  .shell.own {
    position: relative;
    overflow: hidden;
    border-radius: calc(24px / var(--zoom, 1));
    background: var(--bg);
  }
  .shell.own::after {
    content: "";
    position: absolute;
    z-index: 4;
    inset: 0;
    border: 1px solid var(--line-2);
    border-radius: inherit;
    pointer-events: none;
  }
  .shell.own.docked {
    border-radius: 0;
  }
  .shell.own.docked::after {
    display: none;
  }
  /* No title bar: the tabs start at the top, with the same narrow margin all
     around (the bar sits 6 px inside its frame). */
  .shell.own main {
    --edge: 14px;
    padding: 20px var(--edge) var(--edge);
  }
  .grip {
    position: absolute;
    z-index: 3;
    inset: 0 0 auto 0;
    height: 14px;
  }
  main {
    --edge: 26px;
    position: relative;
    z-index: 0;
    min-width: 0;
    overflow-y: auto;
    padding: 16px var(--edge) 22px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .frame {
    position: absolute;
    z-index: -1;
    /* As wide as the panels: no strips beside or below them. */
    left: var(--edge);
    right: var(--edge);
    border-radius: 22px;
    background: #1c1e21;
    transition:
      height 240ms cubic-bezier(0.3, 0.7, 0.2, 1),
      top 240ms ease;
  }
  /* Index-card tab: exactly the panel colour and drawn behind the panel, so
     tab and panel read as one sheet. Small curves join it to the panel top. */
  .tab {
    position: absolute;
    z-index: -1;
    background: var(--sheet);
    pointer-events: none;
    transition:
      left 220ms cubic-bezier(0.3, 0.7, 0.2, 1),
      width 220ms cubic-bezier(0.3, 0.7, 0.2, 1),
      top 220ms cubic-bezier(0.3, 0.7, 0.2, 1),
      height 240ms cubic-bezier(0.3, 0.7, 0.2, 1),
      border-radius 220ms,
      background-color 220ms;
  }
  .tab:not(.open)::before,
  .tab:not(.open)::after {
    display: none;
  }
  .tab::before,
  .tab::after {
    content: "";
    position: absolute;
    top: calc(var(--neck) - 12px);
    width: 12px;
    height: 12px;
  }
  .tab::before {
    left: -12px;
    background: radial-gradient(circle at 0 0, transparent 11.5px, var(--sheet) 12px);
  }
  .tab::after {
    right: -12px;
    background: radial-gradient(circle at 100% 0, transparent 11.5px, var(--sheet) 12px);
  }
  .tab.at-left::before {
    display: none;
  }
  /* The first panel continues the tab: flat panel colour, no top edge. */
  main :global(.page > :first-child) {
    background: var(--sheet);
    border-top-color: transparent;
    /* The frame gives the outer shape; the panel's own top corners would
       show as extra curves. */
    border-top-left-radius: 0;
    border-top-right-radius: 0;
  }
  .top {
    position: relative;
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 44px;
    padding: 0 6px;
    /* Closer to the panel below than the page's usual spacing. */
    margin-bottom: -10px;
  }
  .demo {
    margin-left: auto;
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
    color: var(--text-2);
    border: 1px solid color-mix(in srgb, var(--warn) 45%, transparent);
    background: color-mix(in srgb, var(--warn) 8%, transparent);
    border-radius: 999px;
    padding: 4px 12px 4px 6px;
    min-width: 0;
  }
  .demo strong {
    color: #1d1600;
    background: var(--warn);
    border-radius: 999px;
    padding: 1px 8px;
    font-size: 12px;
  }
  .demo span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .muted {
    color: var(--text-2);
    margin: 0;
  }
  @media (max-width: 820px) {
    main {
      --edge: 18px;
    }
  }
</style>
