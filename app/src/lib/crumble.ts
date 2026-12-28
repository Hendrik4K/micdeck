// A row of the start page crumbles: a front runs over it from the lower right
// to the upper left, and what it reaches drifts off that way in small pieces.

/** How long the front takes over the row, and one piece until it is gone. */
const FRONT_MS = 460;
const PIECE_MS = 520;
/** Side of a piece in px. */
const PIECE_PX = 1.6;
/** Room around the row for the pieces to drift into. */
const PAD = 64;

/** Draws the row's round mark (with an X) and its name, as they look now. */
function draw(ctx: CanvasRenderingContext2D, dot: HTMLElement, name: HTMLElement) {
  const look = getComputedStyle(dot);
  const x = dot.offsetLeft + dot.offsetWidth / 2;
  const y = dot.offsetTop + dot.offsetHeight / 2;
  // Under the pointer it is a little larger.
  const r = (dot.offsetWidth / 2) * (look.transform === "none" ? 1 : new DOMMatrix(look.transform).a);
  ctx.fillStyle = look.backgroundColor;
  ctx.beginPath();
  ctx.arc(x, y, r, 0, 2 * Math.PI);
  ctx.fill();
  const a = r * 0.255;
  ctx.strokeStyle = getComputedStyle(dot.querySelector("svg") ?? dot).stroke;
  ctx.lineWidth = r * 0.175;
  ctx.lineCap = "round";
  ctx.beginPath();
  ctx.moveTo(x - a, y - a);
  ctx.lineTo(x + a, y + a);
  ctx.moveTo(x - a, y + a);
  ctx.lineTo(x + a, y - a);
  ctx.stroke();

  const style = getComputedStyle(name);
  ctx.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
  ctx.letterSpacing = style.letterSpacing === "normal" ? "0px" : style.letterSpacing;
  ctx.fillStyle = style.color;
  const text = name.textContent ?? "";
  const { fontBoundingBoxAscent: up, fontBoundingBoxDescent: down } = ctx.measureText(text);
  ctx.fillText(text, name.offsetLeft, name.offsetTop + (name.offsetHeight + up - down) / 2);
}

/** The caller hides `dot` and `name` right away; the pieces take their place.
 *  Resolves once the last one is gone. `row` has to be positioned. */
export function crumble(row: HTMLElement, dot: HTMLElement, name: HTMLElement): Promise<void> {
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (!ctx || matchMedia("(prefers-reduced-motion: reduce)").matches) return Promise.resolve();

  const width = name.offsetLeft + name.offsetWidth;
  const height = row.offsetHeight;
  const scale = devicePixelRatio * Number(document.documentElement.style.zoom || 1);
  canvas.width = Math.ceil((width + 2 * PAD) * scale);
  canvas.height = Math.ceil((height + 2 * PAD) * scale);
  canvas.setAttribute("aria-hidden", "true");
  canvas.style.cssText = `position:absolute;left:${-PAD}px;top:${-PAD}px;width:${canvas.width / scale}px;height:${canvas.height / scale}px;pointer-events:none;z-index:3`;
  const whole = document.createElement("canvas");
  whole.width = canvas.width;
  whole.height = canvas.height;
  const source = whole.getContext("2d", { willReadFrequently: true })!;
  source.setTransform(scale, 0, 0, scale, PAD * scale, PAD * scale);
  draw(source, dot, name);

  const size = Math.max(2, Math.round(PIECE_PX * scale));
  const { data } = source.getImageData(0, 0, whole.width, whole.height);
  const filled = (x: number, y: number) => {
    for (let j = y; j < Math.min(y + size, whole.height); j++)
      for (let i = x; i < Math.min(x + size, whole.width); i++) if (data[(j * whole.width + i) * 4 + 3] > 8) return true;
    return false;
  };
  const pieces: { x: number; y: number; from: number; dx: number; dy: number; sway: number }[] = [];
  for (let y = 0; y < whole.height; y += size)
    for (let x = 0; x < whole.width; x += size) {
      if (!filled(x, y)) continue;
      const left = (x / scale - PAD) / width;
      const top = (y / scale - PAD) / height;
      pieces.push({
        x,
        y,
        from: Math.max(0, 1 - 0.82 * left - 0.18 * top) * FRONT_MS + Math.random() * 90,
        dx: -(14 + Math.random() * 44) * scale,
        dy: -(10 + Math.random() * 40) * scale,
        sway: (Math.random() - 0.5) * 12 * scale,
      });
    }
  row.append(canvas);

  return new Promise((done) => {
    const began = performance.now();
    const step = (now: number) => {
      const time = now - began;
      let left = 0;
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      for (const p of pieces) {
        const at = Math.max(0, (time - p.from) / PIECE_MS);
        if (at >= 1) continue;
        left++;
        const way = at ** 1.5;
        const side = size * (1 - 0.65 * at);
        ctx.globalAlpha = 1 - at * at;
        ctx.drawImage(whole, p.x, p.y, size, size, p.x + p.dx * way + p.sway * Math.sin(at * 4), p.y + p.dy * way + p.sway * at, side, side);
      }
      if (left && canvas.isConnected) requestAnimationFrame(step);
      else {
        canvas.remove();
        done();
      }
    };
    step(began);
  });
}
