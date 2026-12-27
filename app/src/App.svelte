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
  /** The page picked last: its tab lights up at once, the page follows. */
  let aim = $state<Page>(storedPage());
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
  // an index card. On a page change the tab slides over and the sheet behind
  // the first panel stays and takes the new height, so the window is never
  // empty (see `go`).
  /** Space between the frame's edge and the bar. */
  const FRAME_PAD = 6;
  /** The old page fades out over the new one, which starts a little later. */
  const OUT_MS = 240;
  const IN_MS = 300;
  const IN_AFTER_MS = 90;
  /** As long as the frame's transition of its height; the window glides along. */
  const MORPH_MS = 300;
  const EASING = "cubic-bezier(0.3, 0.7, 0.2, 1)";
  let mainEl = $state<HTMLElement | null>(null);
  let header = $state<HTMLElement | null>(null);
  let frame = $state<{ top: number; height: number; bar: number } | null>(null);
  let tab = $state<{ left: number; top: number; width: number; height: number; radius: string; atRight: boolean } | null>(null);
  /** How far the tab reaches under the panel, behind its rounded corners. */
  const TAB_OVERLAP = 24;
  let observer: ResizeObserver | undefined;
  let observedPanel: HTMLElement | null = null;

  /** Position within the header. `offsetLeft` counts from the next
   *  positioned element, for the tabs that is their own row. */
  function inHeader(el: HTMLElement): { left: number; top: number } {
    let left = 0;
    let top = 0;
    for (let e: HTMLElement | null = el; e && e !== header; e = e.offsetParent as HTMLElement | null) {
      left += e.offsetLeft;
      top += e.offsetTop;
    }
    return { left, top };
  }

  async function measureFrame() {
    await tick();
    if (!header || !mainEl) return;
    const top = header.offsetTop - FRAME_PAD;
    const panel = mainEl.querySelector<HTMLElement>(".page:not(.leaving) > :first-child");
    const bottom = panel ? panel.offsetTop + panel.offsetHeight : header.offsetTop + header.offsetHeight + FRAME_PAD;
    frame = { top, height: bottom - top, bar: (panel ? panel.offsetTop : bottom) - top };
    const active = header.querySelector<HTMLElement>('nav button[aria-current="page"]');
    if (active) {
      // Square at the bottom, running into the panel. A tab at either end
      // fills the frame's corner, so there is one curve, not two.
      const at = inHeader(active);
      const atLeft = at.left <= FRAME_PAD + 2;
      const left = atLeft ? 0 : at.left;
      const atRight = at.left + active.offsetWidth >= header.clientWidth - FRAME_PAD - 2;
      const right = atRight ? header.clientWidth : at.left + active.offsetWidth;
      const tabTop = atLeft || atRight ? -FRAME_PAD : at.top;
      const tabBottom = panel ? panel.offsetTop - header.offsetTop + TAB_OVERLAP : at.top + active.offsetHeight;
      tab = {
        left,
        top: tabTop,
        width: right - left,
        height: tabBottom - tabTop,
        radius: `${atLeft ? 22 : 14}px ${atRight ? 22 : 14}px 0 0`,
        atRight,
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
    void aim;
    void i18n.lang;
    void snapshot?.simulated;
    void failure;
    measureFrame();
  });

  // The window ends below the page and grows or shrinks with it; the user only
  // chooses the width. With "dynamic windows" off it keeps the height the user
  // gave it, and longer pages scroll.
  const DYNAMIC_KEY = "micdeck.dynamicWindow";
  const HEIGHT_KEY = "micdeck.windowHeight";
  let dynamic = $state(stored(DYNAMIC_KEY) !== "off");
  function stored(key: string): string | null {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  }
  function store(key: string, value: string) {
    try {
      localStorage.setItem(key, value);
    } catch {
      // Not remembered then; it still works until the next start.
    }
  }
  function setDynamic(on: boolean) {
    dynamic = on;
    store(DYNAMIC_KEY, on ? "on" : "off");
    if (on) glideWindow();
    else keepHeight();
  }
  let keepTimer = 0;
  /** Remember the user's own height for the next start. */
  function keepHeight() {
    window.clearTimeout(keepTimer);
    if (dynamic) return;
    keepTimer = window.setTimeout(() => {
      if (!dynamic && place === "free" && !document.hidden) store(HEIGHT_KEY, String(window.innerHeight));
    }, 400);
  }
  let pageObserver: ResizeObserver | undefined;
  let fitTimer = 0;
  async function fitNow() {
    window.clearTimeout(fitTimer);
    const pageEl = mainEl?.querySelector<HTMLElement>(".page:not(.leaving)");
    if (!pageEl || !backend || !dynamic) return;
    const zoom = Number(document.documentElement.style.zoom || 1);
    const bottom = pageEl.offsetTop + pageEl.offsetHeight + (ownFrame ? 14 : 22);
    const height = Math.ceil(bottom * zoom);
    if (glide) glide.to = height;
    else await backend.fitHeight(height).catch(() => {});
  }
  /** The window on its way to a new height; a change in between only moves
   *  the goal. */
  let glide: { from: number; to: number; began: number } | null = null;
  function glideWindow() {
    if (!dynamic) return;
    // On from what is on screen, also in the middle of the last glide.
    const next = { from: window.innerHeight, to: window.innerHeight, began: performance.now() };
    const already = glide !== null;
    glide = next;
    void fitNow();
    if (already) return;
    const step = async (now: number) => {
      if (!glide) return;
      const x = Math.min(1, Math.max(0, (now - glide.began) / MORPH_MS));
      const eased = x < 0.5 ? 4 * x ** 3 : 1 - (2 - 2 * x) ** 3 / 2;
      const height = Math.round(glide.from + (glide.to - glide.from) * eased);
      const done = x === 1;
      if (done) glide = null;
      await backend?.fitHeight(height).catch(() => {});
      if (!done) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }
  function fitWindow() {
    window.clearTimeout(fitTimer);
    fitTimer = window.setTimeout(fitNow, 80);
  }
  const ready = $derived(snapshot !== null);
  $effect(() => {
    void page;
    void ready;
    void failure;
    tick().then(() => {
      pageObserver?.disconnect();
      const pageEl = mainEl?.querySelector<HTMLElement>(".page:not(.leaving)");
      if (!pageEl) return;
      pageObserver = new ResizeObserver(fitWindow);
      pageObserver.observe(pageEl);
    });
  });

  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const pageRoot = () => mainEl?.querySelector<HTMLElement>(".page:not(.leaving)") ?? null;
  const firstPanel = () => mainEl?.querySelector<HTMLElement>(".page:not(.leaving) > :first-child") ?? null;
  /** A page change is on its way: no scroll bar while the window is not yet
   *  as high as the new page. */
  let switching = $state(false);
  let settle = 0;

  /** A picture of the page as it is, laid over the next one to fade out. */
  function leaveBehind(old: HTMLElement): HTMLElement {
    const copy = old.cloneNode(true) as HTMLElement;
    const scrolled = old.querySelectorAll("*");
    copy.classList.add("leaving");
    copy.inert = true;
    copy.setAttribute("aria-hidden", "true");
    copy.style.cssText += `top:${old.offsetTop - (mainEl?.scrollTop ?? 0)}px;left:${old.offsetLeft}px;width:${old.offsetWidth}px`;
    mainEl?.append(copy);
    copy.querySelectorAll("*").forEach((el, i) => {
      if (scrolled[i].scrollTop) el.scrollTop = scrolled[i].scrollTop;
    });
    return copy;
  }

  /** The old page fades out over its sheet while the sheet and the window
   *  take their new height and the new page fades in. A click in between goes
   *  on from what is on screen, straight to the page picked last. */
  async function followAim() {
    window.clearTimeout(settle);
    switching = true;
    const quick = document.hidden || window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    while (page !== aim) {
      const old = pageRoot();
      const before = firstPanel()?.offsetHeight ?? 0;
      if (old && !quick) {
        // A page that has only just begun to show is gone sooner.
        const from = Number(getComputedStyle(old).opacity);
        const copy = leaveBehind(old);
        copy.animate([{ opacity: from }, { opacity: 0 }], { duration: OUT_MS, easing: "ease-in-out", fill: "forwards" }).finished.finally(() => copy.remove());
      }
      const here = aim;
      page = here;
      remember(here);
      await tick();
      if (mainEl) mainEl.scrollTop = 0;
      const panel = firstPanel();
      const more = (panel?.offsetHeight ?? 0) - before;
      if (!quick) {
        pageRoot()?.animate([{ opacity: 0 }, { opacity: 1 }], { duration: IN_MS, delay: IN_AFTER_MS, easing: "ease-in-out", fill: "backwards" });
        if (more > 0) panel?.animate([{ clipPath: `inset(0 0 ${more}px 0 round 0 0 18px 18px)` }, { clipPath: "inset(0 0 0 0 round 0 0 18px 18px)" }], { duration: MORPH_MS, easing: EASING });
      }
      if (here === "app") backend?.appSettings().then((s) => (appSettings = s), () => {});
      if (quick) await Promise.all([measureFrame(), fitNow()]);
      else {
        glideWindow();
        await measureFrame();
      }
      for (let ms = 0; ms < MORPH_MS && aim === here && !quick; ms += 30) await wait(30);
    }
    // The window's new size arrives a moment after the call.
    settle = window.setTimeout(() => (switching = false), 150);
    running = false;
  }
  let running = false;

  function storedPage(): Page {
    try {
      const p = localStorage.getItem("micdeck.page") as Page | null;
      return p && PAGES.includes(p) ? p : "overview";
    } catch {
      return "overview";
    }
  }

  function go(next: Page) {
    aim = next;
    if (running || next === page) return;
    running = true;
    void followAim();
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

  async function setMuteSoundVolume(volume: number) {
    try {
      if (backend) appSettings = await backend.setMuteSoundVolume(volume);
    } catch (e) {
      console.error("MicDeck:", e);
    }
  }

  async function setDuckAmount(amount: number) {
    try {
      if (backend) appSettings = await backend.setDuckAmount(amount);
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
    window.addEventListener("resize", keepHeight);

    (async () => {
      try {
        backend = await connect();
        const own = Number(stored(HEIGHT_KEY));
        if (!dynamic && own > 0) safe(backend.fitHeight(own));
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
        if (asked && PAGES.includes(asked)) page = aim = asked;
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
      window.removeEventListener("resize", keepHeight);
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
  <main bind:this={mainEl} class:switching style:--sheet={page === "overview" ? "var(--surface)" : "var(--sheet-sub)"}>
    {#if frame}
      <div class="frame" style:top="{frame.top}px" style:height="{frame.height}px">
        <div class="sheet" style:top="{frame.bar}px"></div>
      </div>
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
          class:at-right={tab.atRight}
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
      <Nav page={aim} diagnose={worst} muted={snapshot?.audio.source?.muted === true} onselect={go} end={ownFrame ? windowButtons : undefined} />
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
        <AppPage settings={appSettings} audio={snapshot.audio} hasStatus={snapshot.receiver?.link.kind === "open"} onchange={setAppSetting} onvolume={setMuteSoundVolume} onduck={setDuckAmount} onlanguage={setLanguage} oninput={setInput} {dynamic} ondynamic={setDynamic} />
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
  main.switching {
    overflow-y: hidden;
  }
  /* The page just left, see `leaveBehind`. */
  main > :global(.page.leaving) {
    position: absolute;
    z-index: 1;
    pointer-events: none;
  }
  .frame {
    position: absolute;
    overflow: hidden;
    z-index: -1;
    /* As wide as the panels: no strips beside or below them. */
    left: var(--edge);
    right: var(--edge);
    border-radius: 22px;
    background: #1c1e21;
    transition:
      height 300ms cubic-bezier(0.3, 0.7, 0.2, 1),
      top 300ms ease;
  }
  /* Lies behind the first panel in the same colour and stays when the page
     changes. */
  .sheet {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    background: var(--sheet);
    transition: background-color 220ms;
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
  .tab.at-left::before,
  .tab.at-right::after {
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
    /* Never lower than the bar: the window is fitted to the page while the
       page may still be taller than the window. */
    flex: none;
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
