<script lang="ts">
  import { onMount, tick } from "svelte";
  import { connect, ownFrame, type Backend, type DeviceName, type WindowMode, type WindowPlace } from "./lib/api";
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
  /** Window, frame and first panel take their new height together. */
  const MORPH_MS = 380;
  const EASING = "cubic-bezier(0.4, 0, 0.1, 1)";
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
    if (!header || !mainEl || holding) return;
    const top = header.offsetTop - FRAME_PAD;
    const panel = mainEl.querySelector<HTMLElement>(".page:not(.leaving) > :first-child");
    const bottom = panel ? panel.offsetTop + panel.offsetHeight : header.offsetTop + header.offsetHeight + FRAME_PAD;
    frame = { top, height: bottom - top, bar: (panel ? panel.offsetTop : bottom) - top };
    const active = header.querySelector<HTMLElement>('nav button[aria-current="page"]');
    if (active) {
      // Square at the bottom, running into the panel. The first tab fills the
      // frame's corner, so there is one curve, not two. The last one keeps the
      // bar's margin above and beside it, like the tabs in the middle.
      const at = inHeader(active);
      const atLeft = at.left <= FRAME_PAD + 2;
      const left = atLeft ? 0 : at.left;
      const atRight = at.left + active.offsetWidth >= header.clientWidth - FRAME_PAD - 2;
      const right = at.left + active.offsetWidth;
      const tabTop = atLeft ? -FRAME_PAD : at.top;
      const tabBottom = panel ? panel.offsetTop - header.offsetTop + TAB_OVERLAP : at.top + active.offsetHeight;
      tab = {
        left,
        top: tabTop,
        width: right - left,
        height: tabBottom - tabTop,
        radius: `${atLeft ? 22 : 14}px ${atRight ? 22 - FRAME_PAD : 14}px 0 0`,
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

  // How large the window is. "fit": it ends below the page and takes the height
  // of each one. "small": as large as the start page, on every page. "custom":
  // as the user pulled it, also after the next start. Pages that are longer
  // than the window scroll.
  const MODE_KEY = "micdeck.windowMode";
  const SIZE_KEY = "micdeck.windowSize";
  // Up to 26.12.28.4 there was only a switch, and only the height was kept.
  const OLD_MODE_KEY = "micdeck.dynamicWindow";
  const OLD_HEIGHT_KEY = "micdeck.windowHeight";
  let mode = $state<WindowMode>(storedMode());
  function storedMode(): WindowMode {
    const m = stored(MODE_KEY);
    if (m === "small" || m === "fit" || m === "custom") return m;
    return stored(OLD_MODE_KEY) === "off" ? "custom" : "fit";
  }
  /** The user's own window size in logical px. */
  function storedSize(): { width: number; height: number } | null {
    const [width, height] = (stored(SIZE_KEY) ?? `${window.innerWidth}x${stored(OLD_HEIGHT_KEY) ?? ""}`).split("x").map(Number);
    return width > 0 && height > 0 ? { width, height } : null;
  }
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
  async function setMode(next: WindowMode) {
    if (next === mode) return;
    const size = storedSize();
    mode = next;
    store(MODE_KEY, next);
    if (next === "custom") {
      window.clearTimeout(fitTimer);
      if (size) await backend?.setWindowSize(size.width, size.height).catch(() => {});
      else keepSize();
      return;
    }
    if (next === "small" && window.innerWidth > DESIGN_WIDTH) {
      await backend?.setWindowSize(DESIGN_WIDTH, window.innerHeight).catch(() => {});
      await wait(60);
    }
    await glideTo(goal());
  }
  /** Whether resting on a device picture offers to replace it. Pictures
   *  already put in stay either way. */
  const OWN_PICTURES_KEY = "micdeck.ownPictures";
  let ownPictures = $state(stored(OWN_PICTURES_KEY) === "on");
  function setOwnPictures(on: boolean) {
    ownPictures = on;
    store(OWN_PICTURES_KEY, on ? "on" : "off");
  }
  let keepTimer = 0;
  /** Remember the user's own size for the next start. */
  /** The window has its own size back. Until then it is as large as every new
   *  window, and keeping that would overwrite the size to restore. */
  let sizeRestored = false;
  function keepSize() {
    window.clearTimeout(keepTimer);
    if (mode !== "custom" || !sizeRestored) return;
    keepTimer = window.setTimeout(() => {
      if (mode === "custom" && place === "free" && !document.hidden) store(SIZE_KEY, `${window.innerWidth}x${window.innerHeight}`);
    }, 400);
  }

  // While the window glides, the page keeps the room for the larger of both
  // heights and Windows moves the window's edge over it (`glide` in
  // window_frame_win.rs). Resizing both had the page laid out anew with every
  // picture, always a little behind the window.
  /** The page has changed, but its frame waits until there is room. */
  let holding = false;
  /** Counts glides; set while one is on its way. */
  let gliding = 0;
  let glides = 0;
  /** Something on the page opens or closes; the window follows. */
  let following = false;
  let pageObserver: ResizeObserver | undefined;
  let fitTimer = 0;
  /** How tall the start page is, for "small". */
  let startHeight = 0;
  /** Room for a page that is still growing. */
  const HEADROOM_PX = 400;

  /** Height the window should have, in the page's own px. */
  function goal(): number {
    const pageEl = pageRoot();
    if (!pageEl) return 0;
    const bottom = pageEl.offsetTop + pageEl.offsetHeight + (ownFrame ? 14 : 22);
    if (page === "overview") startHeight = bottom;
    return mode === "small" && startHeight > 0 ? startHeight : bottom;
  }
  const windowHeight = (height: number) => Math.ceil(height * Number(document.documentElement.style.zoom || 1));
  const nextPicture = () => new Promise((r) => requestAnimationFrame(r));

  /** The window takes exactly the height of the page. */
  async function settleWindow() {
    window.clearTimeout(fitTimer);
    if (!backend || mode === "custom" || gliding || holding) return;
    const height = goal();
    if (!height) return;
    following = false;
    await backend.fitHeight(windowHeight(height)).catch(() => {});
    await nextPicture();
    if (!gliding && !holding && !following) switching = running;
  }
  /** The window moves to a new height, from wherever it is now. */
  async function glideTo(height: number) {
    holding = false;
    if (!backend || !height || mode === "custom" || place !== "free") return;
    const mine = (gliding = ++glides);
    const to = windowHeight(height);
    holding = true;
    await backend.holdPage(to).catch(() => {});
    // The first picture of a new page in its new room takes longest.
    for (let i = 0; i < 8 && window.innerHeight < to - 1; i++) await nextPicture();
    await nextPicture();
    await nextPicture();
    holding = false;
    void backend
      .glideHeight(to, MORPH_MS)
      .catch(() => {})
      .then(() => wait(MORPH_MS + 30))
      .then(() => {
        if (gliding !== mine) return;
        gliding = 0;
        void settleWindow();
      });
  }
  /** The page changed its height without a page change. */
  function followPage() {
    // Also in "custom": whoever picks "small" later is on another page then.
    const height = windowHeight(goal());
    if (!backend || mode === "custom" || gliding || holding || place !== "free") return;
    if (!following && Math.abs(height - window.innerHeight) > 1) {
      following = switching = true;
      safe(backend.holdPage(Math.max(height, window.innerHeight) + HEADROOM_PX));
    }
    if (following) safe(backend.followHeight(height));
    fitWindow();
  }
  function fitWindow() {
    window.clearTimeout(fitTimer);
    fitTimer = window.setTimeout(settleWindow, 120);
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
      pageObserver = new ResizeObserver(followPage);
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
  /** From one page to the next, until everything has arrived. */
  let between = $state(false);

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
    switching = between = true;
    const quick = document.hidden || window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    while (page !== aim) {
      const old = pageRoot();
      const before = firstPanel()?.offsetHeight ?? 0;
      if (old && !quick) {
        // A page that has only just begun to show is gone sooner.
        const shown = Number(getComputedStyle(old).opacity);
        const copy = leaveBehind(old);
        copy.animate([{ opacity: shown }, { opacity: 0 }], { duration: OUT_MS, easing: "ease-in-out", fill: "forwards" }).finished.finally(() => copy.remove());
      }
      const here = aim;
      holding = !quick && mode !== "custom" && place === "free";
      page = here;
      remember(here);
      await tick();
      if (mainEl) mainEl.scrollTop = 0;
      const panel = firstPanel();
      const more = (panel?.offsetHeight ?? 0) - before;
      if (!quick) pageRoot()?.animate([{ opacity: 0 }, { opacity: 1 }], { duration: IN_MS, delay: IN_AFTER_MS, easing: "ease-in-out", fill: "backwards" });
      if (here === "app") backend?.appSettings().then((s) => (appSettings = s), () => {});
      if (quick) await Promise.all([measureFrame(), settleWindow()]);
      else {
        await glideTo(goal());
        if (more > 0) panel?.animate([{ clipPath: `inset(0 0 ${more}px 0 round 0 0 18px 18px)` }, { clipPath: "inset(0 0 0 0 round 0 0 18px 18px)" }], { duration: MORPH_MS, easing: EASING });
        await measureFrame();
      }
      for (let ms = 0; ms < MORPH_MS && aim === here && !quick; ms += 30) await wait(30);
    }
    running = false;
    // The window's new size arrives a moment after the call.
    settle = window.setTimeout(() => (switching = between = false), 150);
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
    const followResize = () => {
      if (!gliding && !holding && !following) fitWindow();
    };
    const checkFocus = () => (focused = document.hasFocus());
    unlisten.push(paceCssLoops());
    checkFocus();
    window.addEventListener("focus", checkFocus);
    window.addEventListener("blur", checkFocus);
    window.addEventListener("resize", fit);
    window.addEventListener("resize", measureFrame);
    window.addEventListener("resize", followResize);
    window.addEventListener("resize", keepSize);

    (async () => {
      try {
        backend = await connect();
        const own = storedSize();
        if (mode === "custom" && own) await backend.setWindowSize(own.width, own.height).catch(() => {});
        sizeRestored = true;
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
      window.removeEventListener("resize", followResize);
      window.removeEventListener("resize", keepSize);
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
  <main bind:this={mainEl} class:switching class:gliding={between} style:--sheet={page === "overview" ? "var(--surface)" : "var(--sheet-sub)"}>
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
        <Overview {snapshot} {level} {images} labels={channelLabels} setup={setupSteps} {now} {actions} {ownPictures} {go} />
      {:else if page === "device"}
        <Device {snapshot} {images} {now} onchange={actions.setSetting} onrestart={actions.restart} onlanguage={setLanguage} sideButtonMute={appSettings?.sideButtonMute ?? null} onsidebutton={(on) => setAppSetting("sideButtonMute", on)} />
      {:else if page === "diagnose"}
        <Diagnose {snapshot} />
      {:else}
        <AppPage settings={appSettings} audio={snapshot.audio} hasStatus={snapshot.receiver?.link.kind === "open"} onchange={setAppSetting} onvolume={setMuteSoundVolume} onduck={setDuckAmount} onlanguage={setLanguage} oninput={setInput} windowMode={mode} onwindowmode={setMode} {ownPictures} onownpictures={setOwnPictures} />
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
  }
  /* Same time and curve as the window (`MORPH_MS`, `EASING`). When something
     opens on the page, the frame follows it directly. */
  main.gliding .frame {
    transition:
      height 380ms cubic-bezier(0.4, 0, 0.1, 1),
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
  .tab.at-left::before {
    display: none;
  }
  /* Beside the last tab there is only the margin: as wide as that. */
  .tab.at-right::after {
    right: -6px;
    width: 6px;
    background: radial-gradient(6px 12px at 100% 0, transparent 96%, var(--sheet) 100%);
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
