"""Makes the built-in device pictures from the project owner's originals.

    python app/src-tauri/icons/make_device_pictures.py <receiver.png> <microphone.png>

Needs Pillow and NumPy. Both are cut-out pictures of about 2000 px; they are kept out of
the repository because of their size.

- app/src/assets/devices/stage-*.webp: for the stage, with every light unlit.
  Each comes twice: "-2x" has twice the size it is shown at (for 100 %
  display scaling), "-4x" four times (above that). Whole steps keep fine fur
  and engravings sharp when the picture is turned and scaled down.
- app/src/assets/devices/ring-*.webp: only the light ring of the microphone
  with its glow, cut from the original (so the fur hangs over it), in green,
  red (muted) and yellow (not connected). The app lays one over the picture.
- app/src/assets/devices/lamp-*.webp: the lit lamp of the receiver, exactly its
  own pixels, in green and yellow (noise reduction). Fits lamp 1 and lamp 2.
- app/src/assets/devices/dial-*.webp: the scale of the receiver's gain dial and
  what turns with it (see receiver_marks.py).
- app/src/assets/devices/small-*.webp: lit, for the settings page.
Prints where the lights sit, in % of the picture (BUILTIN_LEDS, LAMPS and
RING in Stage.svelte).
"""

import sys
from pathlib import Path

from PIL import Image, ImageChops

from make_icons import green, recolour, red_ring
from receiver_marks import WIDTH, dial_files, relabel, with_scale

OUT = Path(__file__).resolve().parents[2] / "src" / "assets" / "devices"
# Width on the stage in CSS px.
RECEIVER_WIDTH = 292
MICROPHONE_WIDTH = 180
# Lights on the receiver original (2428 px wide): centre x, y, width, height.
RECEIVER_SPOTS = {
    # On the back edge, out of sight from here: only its light shows.
    "status": (1190, 188, 0, 0),
    # On the side below the dial, out of sight from here.
    "button": (321, 797, 0, 0),
}
# The lamps on the cut-out device: lamp 1 is lit on the original, lamp 2 looks
# the same and sits this much beside it (matched along the dark rims).
LAMP = (1455, 95, 1545, 235)
LAMP_2 = (-194, 3)
# Yellow of "not connected" (--warn).
YELLOW_HUE = 43 / 360


def any_green(h, s, v, x, y):
    return 0.2 < h < 0.5


def without_green(im: Image.Image) -> Image.Image:
    """Takes the green light and its glow out, with no visible edge."""
    r, g, b, a = im.split()
    return Image.merge("RGBA", (r, ImageChops.darker(g, ImageChops.lighter(r, b)), b, a))


def light_only(im: Image.Image, coloured: Image.Image, dark: int = 0) -> Image.Image:
    """The pixels of `coloured` where `im` shines green (by more than `dark`),
    the rest clear."""
    r, g, b, a = im.split()
    extra = ImageChops.subtract(g, ImageChops.lighter(r, b))
    mask = extra.point(lambda v: max(0, min(255, round((v - dark) * 255 / 5))))
    out = coloured.copy()
    out.putalpha(ImageChops.multiply(mask, a))
    return out


def crop(im: Image.Image) -> tuple[Image.Image, tuple[int, int, int, int]]:
    """Cuts to the device; nearly transparent specks around it don't count."""
    alpha = im.getchannel("A").point(lambda a: 0 if a < 10 else a)
    im = im.copy()
    im.putalpha(alpha)
    box = alpha.point(lambda a: 255 if a > 40 else 0).getbbox()
    return im.crop(box), box


def save(im: Image.Image, name: str, width: int) -> None:
    # Premultiplied, so clear pixels don't bleed their colour into the edge.
    out = im.convert("RGBa").resize((width, round(im.height * width / im.width)), Image.LANCZOS).convert("RGBA")
    out.save(OUT / name, quality=92, alpha_quality=100, method=6)
    print(name, out.size, (OUT / name).stat().st_size // 1024, "KB")


def spots(box, places) -> None:
    w, h = box[2] - box[0], box[3] - box[1]
    for name, (x, y, sw, sh) in places.items():
        print(f"  {name}: [{(x - box[0]) / w * 100:.1f}, {(y - box[1]) / h * 100:.1f}, {sw / w * 100:.1f}, {sh / h * 100:.1f}]")


def stage(im: Image.Image, name: str, width: int) -> None:
    for step in (2, 4):
        save(im, f"stage-{name}-{step}x.webp", width * step)


def offset(im: Image.Image, box, shown: float) -> None:
    """How far the device sits from the middle of the original, shown `shown` px wide."""
    k = shown / im.width
    print(f"  off centre: {((box[0] + box[2]) / 2 - im.width / 2) * k:.1f}, {((box[1] + box[3]) / 2 - im.height / 2) * k:.1f} px, {(box[2] - box[0]) * k:.1f} px wide")


def main() -> None:
    lit = Image.open(sys.argv[1]).convert("RGBA")
    device, box = crop(lit)
    device = relabel(device)
    save(with_scale(device, device.width / WIDTH), "small-receiver.webp", 444)
    stage(recolour(device, green, None, val=0.8), "receiver", RECEIVER_WIDTH)
    lamp = device.crop(LAMP)
    for name, coloured in {"green": lamp, "yellow": recolour(lamp, any_green, YELLOW_HUE)}.items():
        save(light_only(lamp, coloured, 3), f"lamp-{name}.webp", round(RECEIVER_WIDTH * 4 * lamp.width / device.width))
    for name, (x, y) in {"lamp 1": (0, 0), "lamp 2": LAMP_2}.items():
        place = ((LAMP[0] + x) / device.width, (LAMP[1] + y) / device.height, lamp.width / device.width, lamp.height / device.height)
        print(f"  {name}:", [round(v * 100, 2) for v in place])
    dial_files(OUT)
    spots(box, RECEIVER_SPOTS)
    offset(lit, box, 233 * lit.width / lit.height)

    lit = Image.open(sys.argv[2]).convert("RGBA")
    device, box = crop(lit)
    save(device, "small-transmitter.webp", 292)
    stage(without_green(device), "transmitter", MICROPHONE_WIDTH)
    offset(lit, box, 260)
    glow = light_only(device, device)
    area = glow.getchannel("A").point(lambda a: 255 if a > 100 else 0).crop((device.width // 3, device.height // 2, device.width, device.height)).getbbox()
    area = (area[0] + device.width // 3, area[1] + device.height // 2, area[2] + device.width // 3, area[3] + device.height // 2)
    print("  ring:", [round(v * 100, 2) for v in (area[0] / device.width, area[1] / device.height, (area[2] - area[0]) / device.width, (area[3] - area[1]) / device.height)])
    for name, coloured in {"green": device, "red": red_ring(device), "yellow": recolour(device, any_green, YELLOW_HUE)}.items():
        part = light_only(device, coloured).crop(area)
        save(part, f"ring-{name}.webp", round(MICROPHONE_WIDTH * 4 * part.width / device.width))


if __name__ == "__main__":
    main()
