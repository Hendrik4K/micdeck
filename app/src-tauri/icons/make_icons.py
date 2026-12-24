"""Makes every MicDeck icon from the status pictures in source/status/.

    python app/src-tauri/icons/make_icons.py

Needs Pillow. Writes:
- the app icon (32 … 512 px PNG, icon.ico, icon.icns) from "ok",
- the panel / tray icons in tray/ as raw RGBA, 16 … 48 px, and the loading
  animation (pending-anim-<size>.rgba: FRAMES frames one after another),
- the Cinnamon applet icons (PNG, plus the loading frames),
- the symbol in the first tab of the window (app/src/assets/logo*.webp).

The pictures of the Windows setup come from
packaging/windows/make_setup_images.py.

The dictation states (recording, sending, sent) and "off" are derived from
the five pictures: lime instead of green, a tick for "sent", grey for "off".
"""

import colorsys
import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "source" / "status"
TRAY = HERE / "tray"
APPLET = HERE.parents[2] / "packaging" / "cinnamon" / "micdeck@hendrik4k" / "icons"

ASSETS = HERE.parents[1] / "src" / "assets"

TRAY_SIZES = [16, 22, 24, 32, 48]
APPLET_SIZE = 96
FRAMES = 12
# Loading ring in pending.webp (1024 px): centre and the radius up to which
# the inside (the spinner) turns.
SPIN_CENTRE = (620, 809)
SPIN_RADIUS = 112
# Lime of the dictation phases (as in tray.rs).
LIME_HUE = 72 / 360
LIME = (209, 254, 23)
# Status ring in ok.webp (1024 px): centre and radius.
RING = (623, 812, 131)
# Up to this size the light is drawn larger and the tips of the fur are cut,
# so the state can be told apart in a taskbar.
SMALL = 32
SMALL_LIGHT = 1.5
SMALL_ZOOM = 1.08


def load(name: str) -> Image.Image:
    return Image.open(SOURCE / f"{name}.webp").convert("RGBA")


def recolour(im: Image.Image, keep, hue: float | None, sat: float = 1.0, val: float = 1.0) -> Image.Image:
    """Recolours the pixels `keep(h, s, v, x, y)` picks: new hue (or none: grey)."""
    out = im.copy()
    px = out.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            h, s, v = colorsys.rgb_to_hsv(r / 255, g / 255, b / 255)
            if not keep(h, s, v, x, y):
                continue
            if hue is None:
                s = 0.0
            else:
                h, s = hue, min(1.0, s * sat)
            r2, g2, b2 = colorsys.hsv_to_rgb(h, s, min(1.0, v * val))
            px[x, y] = (round(r2 * 255), round(g2 * 255), round(b2 * 255), a)
    return out


def green(h, s, v, x, y):
    return 0.2 < h < 0.5 and s > 0.15


def red_ring(im: Image.Image) -> Image.Image:
    """The green ring and its glow in the red MicDeck uses for "muted"
    (as in app/src/lib/redLights.ts: green and red trade places)."""
    out = im.copy()
    px = out.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            k = max(0.0, min(1.0, (g - max(r, b)) / 5))
            if a == 0 or k == 0:
                continue
            rest = (r + b) / 2 * 1.12
            to = (min(255, g * 1.05), rest, rest)
            px[x, y] = tuple(round(c + (t - c) * k) for c, t in zip((r, g, b), to)) + (a,)
    return out


def lime_spinner(im: Image.Image) -> Image.Image:
    """The white loading ring and spinner in lime (fur stays grey)."""
    out = im.copy()
    px = out.load()
    cx, cy = SPIN_CENTRE
    for y in range(cy - 170, cy + 170):
        for x in range(cx - 170, cx + 170):
            r, g, b, a = px[x, y]
            if a == 0 or math.hypot(x - cx, y - cy) > 170:
                continue
            v = max(r, g, b) / 255
            if v > 0.3 and max(r, g, b) - min(r, g, b) < 40:
                px[x, y] = tuple(round(c * v) for c in LIME) + (a,)
    return out


def spin(im: Image.Image, angle: float) -> Image.Image:
    """The inside of the loading ring turned by `angle` degrees (clockwise)."""
    cx, cy = SPIN_CENTRE
    r = SPIN_RADIUS
    box = (cx - r, cy - r, cx + r, cy + r)
    disc = im.crop(box).rotate(-angle, resample=Image.BICUBIC, center=(r, r))
    mask = Image.new("L", disc.size, 0)
    ImageDraw.Draw(mask).ellipse((6, 6, 2 * r - 6, 2 * r - 6), fill=255)
    mask = mask.filter(ImageFilter.GaussianBlur(4))
    out = im.copy()
    out.paste(disc, box[:2], ImageChops.multiply(mask, disc.getchannel("A")))
    return out


def tick(im: Image.Image, colour) -> Image.Image:
    """A glowing tick inside the status ring of the "ok" picture."""
    cx, cy, ring = RING
    r = ring * 0.55
    pts = [(cx - r * 0.55, cy + r * 0.02), (cx - r * 0.12, cy + r * 0.45), (cx + r * 0.6, cy - r * 0.42)]
    layer = Image.new("RGBA", im.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    d.line(pts, fill=colour + (255,), width=26, joint="curve")
    for p in (pts[0], pts[-1]):
        d.ellipse((p[0] - 13, p[1] - 13, p[0] + 13, p[1] + 13), fill=colour + (255,))
    glow = layer.filter(ImageFilter.GaussianBlur(14))
    return Image.alpha_composite(Image.alpha_composite(im, glow), layer)


def small(im: Image.Image) -> Image.Image:
    """The picture for small sizes: larger light, less margin."""
    cx, cy, ring = RING
    reach = round((ring + 19) * SMALL_LIGHT)
    half = ring + 59
    light = im.crop((cx - half, cy - half, cx + half, cy + half))
    side = round(2 * half * SMALL_LIGHT)
    patch = Image.new("RGBA", (side, side), (24, 27, 28, 255))
    patch.alpha_composite(light.resize((side, side), Image.LANCZOS))
    mask = Image.new("L", (side, side), 0)
    ImageDraw.Draw(mask).ellipse((side / 2 - reach, side / 2 - reach, side / 2 + reach, side / 2 + reach), fill=255)
    # Kept inside the microphone's lower edge.
    at = (cx - 20 - side // 2, im.height - 26 - reach - side // 2)
    out = im.copy()
    out.paste(patch, at, mask.filter(ImageFilter.GaussianBlur(8)))
    keep = im.width / SMALL_ZOOM
    left = (im.width - keep) / 2
    return out.resize(im.size, Image.LANCZOS, box=(left, im.height - keep, left + keep, im.height))


def shrink(im: Image.Image, size: int) -> Image.Image:
    if size <= SMALL:
        im = small(im)
    # Two steps keep fine fur from turning to noise at panel sizes.
    step = im.resize((size * 4, size * 4), Image.LANCZOS)
    return step.resize((size, size), Image.LANCZOS)


def app_icon(im: Image.Image, size: int) -> Image.Image:
    return shrink(im, size) if size <= SMALL else im.resize((size, size), Image.LANCZOS)


def window_logos(pics: dict[str, Image.Image]) -> None:
    """Shown at 34 px; 136 px stay sharp at 400 % display scaling."""
    for name, file in [("ok", "logo"), ("muted-ring", "logo-muted")]:
        shrink(pics[name], 136).save(ASSETS / f"{file}.webp", quality=92, method=6)


def main() -> None:
    pics = {n: load(n) for n in ["ok", "warn", "error", "muted", "pending"]}
    ok = pics["ok"]
    pics["recording"] = recolour(ok, green, LIME_HUE, sat=1.1)
    pics["sent"] = tick(pics["recording"], LIME)
    pics["sending"] = lime_spinner(pics["pending"])
    pics["off"] = recolour(ok, green, None, val=0.55)
    frames = [spin(pics["pending"], i * 360 / FRAMES) for i in range(FRAMES)]

    # Panel / tray
    TRAY.mkdir(exist_ok=True)
    for name, im in pics.items():
        for size in TRAY_SIZES:
            (TRAY / f"{name}-{size}.rgba").write_bytes(shrink(im, size).tobytes())
    # Muted on Windows: the same symbol with a red ring, as in the window.
    ring = red_ring(ok)
    for size in TRAY_SIZES:
        (TRAY / f"muted-ring-{size}.rgba").write_bytes(shrink(ring, size).tobytes())
    for size in TRAY_SIZES:
        (TRAY / f"pending-anim-{size}.rgba").write_bytes(b"".join(shrink(f, size).tobytes() for f in frames))

    # Cinnamon applet
    APPLET.mkdir(exist_ok=True)
    for old in APPLET.glob("micdeck-*"):
        old.unlink()
    for name, im in pics.items():
        shrink(im, APPLET_SIZE).save(APPLET / f"micdeck-{name}.png", optimize=True)
    for i, f in enumerate(frames):
        shrink(f, APPLET_SIZE).save(APPLET / f"micdeck-pending-{i}.png", optimize=True)

    window_logos({"ok": ok, "muted-ring": ring})

    # App icon
    for size, name in [(32, "32x32"), (64, "64x64"), (128, "128x128"), (256, "128x128@2x"), (256, "256x256"), (512, "icon")]:
        app_icon(ok, size).save(HERE / f"{name}.png", optimize=True)
    ok.resize((1024, 1024), Image.LANCZOS).save(HERE / "source" / "app-icon.png", optimize=True)
    ico = [app_icon(ok, size) for size in [256, 128, 64, 48, 40, 32, 24, 20, 16]]
    ico[0].save(HERE / "icon.ico", sizes=[i.size for i in ico], append_images=ico[1:])
    ok.resize((1024, 1024), Image.LANCZOS).save(HERE / "icon.icns")


if __name__ == "__main__":
    main()
