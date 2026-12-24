// An own picture of the microphone usually shows its light lit in green. For
// the muted state this makes a transparent layer with just that light and its
// glow in red, to lie over the picture. The picture itself is never changed.

/** Longest side of the layer; the stage shows the picture at about 260 px. */
const MAX_SIDE = 1040;
/** Green by this much more than the other colours starts to count, and counts fully. */
const FROM = 0;
const FULL = 5;
/** More bright green than this share of the picture is no light (a green cover). */
const MAX_SHARE = 0.1;

export interface Lights {
  /** PNG data URL of the light in red. */
  red: string;
  /** The light is a ring: its middle and the free space inside. */
  ring: Ring | null;
}
/** In % of the picture; the radius in % of its width. */
export interface Ring {
  x: number;
  y: number;
  r: number;
}

/** `null` if there is no green light (or the picture can't be read). */
export function redLights(src: string): Promise<Lights | null> {
  // Both pages show the same picture; only the last one is kept.
  if (last?.src !== src) last = { src, red: paint(src) };
  return last.red;
}
let last: { src: string; red: Promise<Lights | null> } | null = null;

async function paint(src: string): Promise<Lights | null> {
  try {
    const img = new Image();
    img.src = src;
    await img.decode();
    const scale = Math.min(1, MAX_SIDE / Math.max(img.naturalWidth, img.naturalHeight));
    const canvas = document.createElement("canvas");
    canvas.width = Math.round(img.naturalWidth * scale);
    canvas.height = Math.round(img.naturalHeight * scale);
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return null;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const data = ctx.getImageData(0, 0, canvas.width, canvas.height);
    const px = data.data;
    let solid = 0;
    let bright = 0;
    const lit: number[] = [];
    for (let i = 0; i < px.length; i += 4) {
      const [r, g, b, a] = [px[i], px[i + 1], px[i + 2], px[i + 3]];
      if (a > 8) solid++;
      const extra = g - Math.max(r, b);
      if (a > 8 && extra > 90) {
        bright++;
        lit.push(i / 4);
      }
      const k = Math.max(0, Math.min(1, (extra - FROM) / (FULL - FROM)));
      // Green and red trade places; the rest stays, so it is as light as before
      // and matches the red MicDeck uses for "muted".
      px[i] = g * 1.05;
      px[i + 1] = px[i + 2] = ((r + b) / 2) * 1.12;
      px[i + 3] = a * k * k * (3 - 2 * k);
    }
    if (!bright || bright > solid * MAX_SHARE) return null;
    ctx.putImageData(data, 0, 0);
    return { red: canvas.toDataURL("image/png"), ring: findRing(lit, canvas.width, canvas.height) };
  } catch {
    return null;
  }
}

/** Middle and inner edge of a ring made of these pixels, if they are one. */
function findRing(lit: number[], width: number, height: number): Ring | null {
  const xs = lit.map((i) => i % width);
  const ys = lit.map((i) => Math.floor(i / width));
  const mid = (v: number[]) => v.reduce((a, b) => a + b, 0) / v.length;
  // The ring may be partly covered: its middle is the middle of its extent.
  const extent = (v: number[]) => {
    const s = [...v].sort((a, b) => a - b);
    const cut = Math.floor(s.length * 0.002);
    return [s[cut], s[s.length - 1 - cut]];
  };
  const [left, right] = extent(xs);
  const [top, bottom] = extent(ys);
  const x = (left + right) / 2;
  const y = (top + bottom) / 2;
  const far = xs.map((px, i) => Math.hypot(px - x, ys[i] - y)).sort((a, b) => a - b);
  const inner = far[Math.floor(far.length * 0.02)];
  const outer = far[Math.floor(far.length * 0.98)];
  const round = Math.abs(right - left - (bottom - top)) < (right - left) * 0.12;
  const centred = Math.hypot(mid(xs) - x, mid(ys) - y) < outer * 0.15;
  if (!round || !centred || inner < outer * 0.55) return null;
  return { x: (x / width) * 100, y: (y / height) * 100, r: (inner / width) * 100 };
}
