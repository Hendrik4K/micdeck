<script lang="ts">
  // The gain dial of the built-in receiver picture. It turns with the one on
  // the receiver: it swings a little past the new step and clicks into place.
  // Only what turns is drawn, over the picture and out of its own pixels: the
  // light stays where it is while the pattern of the grip and the figures move.
  // The figure at the pointer turns orange once it has clicked in, the others
  // are white.
  // The outlines and the scale come from src-tauri/icons/receiver_marks.py;
  // lengths are in pixels of stage-receiver-4x.webp (1168 x 779), angles in
  // degrees from the middle of the dial upwards.
  import { onMount, untrack } from "svelte";
  import receiver2x from "../assets/devices/stage-receiver-2x.webp";
  import receiver4x from "../assets/devices/stage-receiver-4x.webp";
  import maskUrl from "../assets/devices/dial-mask.webp";
  import scaleUrl from "../assets/devices/dial-scale.webp";
  import { animate, stopAnimating } from "./pace.svelte";

  let { gain }: { /** in dB */ gain: number } = $props();

  const PICTURE = { w: 1168, h: 779 };
  const AREA = { w: 240, h: 330 };
  /** The grip: middle and radius, how far its edge bulges, one row of its pattern. */
  const GRIP = { y: 162, r: 158, bulge: 100, row: 8 };
  /** The smooth band with the scale, and the strip wrapped around it. */
  const BAND = { y: 160, r: 146, edge: 79.5, bulge: 80, top: 178 };
  /** Seven rows, so the pattern looks the same at every step. */
  const STEP = 56;
  /** Angle of the pointer on the case. */
  const POINTER = 48;
  const VALUES = [-12, -6, 0, 6, 12];
  const WHITE = [236, 237, 240];
  const SIGNAL = [246, 138, 72];
  /** The new figure takes on its colour, the old one loses it. */
  const COLOUR_MS = 260;
  const PALE_MS = 160;
  /** Swing per second (rad) and how fast it dies down. */
  const SPRING = 17;
  const DAMPING = 0.38;
  const DEG = Math.PI / 180;

  let canvas: HTMLCanvasElement;
  let ready = $state(false);
  const goal = $derived((gain / 6) * STEP);
  let angle = untrack(() => goal);
  let speed = 0;
  let last = 0;
  /** Clicked in: only little of the swing is left. */
  let caught = true;
  /** How orange each figure is, 0…1. */
  let heat = untrack(() => settled());
  let paint: (() => void) | null = null;

  function settled(): number[] {
    return VALUES.map((db) => (db === gain ? 1 : 0));
  }

  async function pixels(url: string, w: number, h: number, full = { w, h }): Promise<ImageData> {
    const img = new Image();
    img.src = url;
    await img.decode();
    const c = document.createElement("canvas");
    c.width = w;
    c.height = h;
    const ctx = c.getContext("2d", { willReadFrequently: true })!;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(img, 0, 0, full.w, full.h);
    return ctx.getImageData(0, 0, w, h);
  }

  /** Everything about a pixel that doesn't depend on the angle. */
  async function prepare(): Promise<() => void> {
    // Like the picture itself: twice its size on screen, four times from 150 %.
    const q = devicePixelRatio > 1.25 ? 1 : 0.5;
    const w = AREA.w * q;
    const h = AREA.h * q;
    const [picture, mask, scale] = await Promise.all([
      pixels(q === 1 ? receiver4x : receiver2x, w, h, { w: PICTURE.w * q, h: Math.round(PICTURE.h * q) }),
      pixels(maskUrl, w, h),
      pixels(scaleUrl, 98, 668),
    ]);
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d")!;
    const out = ctx.createImageData(w, h);

    const src = picture.data;
    const strip = scale.data;

    /** Mixes one point of the picture into `sum`, weighted by its alpha. */
    const sum = [0, 0, 0, 0];
    function sample(x: number, y: number, weight: number) {
      x = x * q - 0.5;
      y = y * q - 0.5;
      const x0 = Math.floor(x);
      const y0 = Math.floor(y);
      for (let j = 0; j < 2; j++)
        for (let i = 0; i < 2; i++) {
          const px = x0 + i;
          const py = y0 + j;
          if (px < 0 || py < 0 || px >= w || py >= h) continue;
          const at = (py * w + px) * 4;
          const k = weight * (i ? x - x0 : 1 - x + x0) * (j ? y - y0 : 1 - y + y0) * (src[at + 3] / 255);
          sum[0] += src[at] * k;
          sum[1] += src[at + 1] * k;
          sum[2] += src[at + 2] * k;
          sum[3] += k;
        }
    }

    return () => {
      const data = out.data;
      data.fill(0);
      const shift = ((angle % GRIP.row) + GRIP.row) % GRIP.row;
      for (let py = 0; py < h; py++) {
        const y = (py + 0.5) / q;
        const grip = Math.asin(Math.max(-1, Math.min(1, (GRIP.y - y) / GRIP.r)));
        const gripX = GRIP.bulge * (1 - Math.cos(grip));
        const band = Math.asin(Math.max(-1, Math.min(1, (BAND.y - y) / BAND.r)));
        const bandX = BAND.edge + BAND.bulge * (1 - Math.cos(band));
        // How far down the strip this row lies, and how much light it gets.
        const v = (BAND.top - band / DEG + angle) * BAND.r * DEG - 0.5;
        const light = Math.max(0, Math.min(1, (band / DEG + 70) / 35));
        // The figure this row belongs to.
        const warm = heat[Math.round((POINTER - band / DEG + angle) / STEP) + 2] ?? 0;
        for (let px = 0; px < w; px++) {
          const at = (py * w + px) * 4;
          const x = (px + 0.5) / q;
          if (mask.data[at] > 0 && shift > 0.01) {
            // The row that is here now, once from below and once from above.
            sum.fill(0);
            for (const [turn, weight] of [
              [-shift, 1 - shift / GRIP.row],
              [GRIP.row - shift, shift / GRIP.row],
            ]) {
              const from = Math.max(-90, Math.min(90, grip / DEG + turn)) * DEG;
              sample(x - gripX + GRIP.bulge * (1 - Math.cos(from)), GRIP.y - GRIP.r * Math.sin(from), weight);
            }
            if (sum[3] > 0) {
              for (let c = 0; c < 3; c++) data[at + c] = sum[c] / sum[3];
              data[at + 3] = Math.min(1, sum[3]) * mask.data[at];
            }
          }
          if (mask.data[at + 1] > 0 && light > 0) {
            const u = x - bandX - 0.5;
            const u0 = Math.floor(u);
            const v0 = Math.floor(v);
            if (u0 < 0 || v0 < 0 || u0 + 1 >= scale.width || v0 + 1 >= scale.height) continue;
            let a = 0;
            for (let j = 0; j < 2; j++)
              for (let i = 0; i < 2; i++) {
                const s = ((v0 + j) * scale.width + u0 + i) * 4;
                a += (i ? u - u0 : 1 - u + u0) * (j ? v - v0 : 1 - v + v0) * strip[s + 3];
              }
            if (a < 1) continue;
            for (let c = 0; c < 3; c++) data[at + c] = WHITE[c] + (SIGNAL[c] - WHITE[c]) * warm;
            data[at + 3] = (a * light * mask.data[at + 1]) / 255;
          }
        }
      }
      ctx.putImageData(out, 0, 0);
    };
  }

  function step(now: number) {
    const passed = Math.min(0.1, (now - last) / 1000);
    let left = passed;
    last = now;
    // Small steps keep the swing the same at every frame rate.
    for (; left > 0; left -= 0.004) {
      const dt = Math.min(left, 0.004);
      speed += (SPRING * SPRING * (goal - angle) - 2 * DAMPING * SPRING * speed) * dt;
      angle += speed * dt;
    }
    const rest = Math.abs(goal - angle) < 0.15 && Math.abs(speed) < 3;
    if (rest) {
      angle = goal;
      speed = 0;
    }
    caught ||= Math.abs(goal - angle) < 4 && Math.abs(speed) < 60;
    const target = settled();
    heat = heat.map((h, i) => (caught && target[i] ? Math.min(1, h + (passed * 1000) / COLOUR_MS) : Math.max(0, h - (passed * 1000) / PALE_MS)));
    paint?.();
    return !rest || heat.some((h, i) => h !== target[i]);
  }

  $effect(() => {
    void goal;
    if (!ready) return;
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      angle = goal;
      heat = settled();
      paint?.();
    } else if (angle !== goal) {
      caught = false;
      last = performance.now();
      animate(step);
    }
  });
  onMount(() => {
    let gone = false;
    void prepare().then((draw) => {
      if (gone) return;
      paint = draw;
      angle = goal;
      heat = settled();
      draw();
      ready = true;
    });
    return () => {
      gone = true;
      stopAnimating(step);
    };
  });
</script>

<canvas bind:this={canvas} class:ready aria-hidden="true" style:width="{(AREA.w / PICTURE.w) * 100}%" style:height="{(AREA.h / PICTURE.h) * 100}%"></canvas>

<style>
  canvas {
    position: absolute;
    left: 0;
    top: 0;
    opacity: 0;
    pointer-events: none;
  }
  canvas.ready {
    opacity: 1;
  }
</style>
