"""The figures on the receiver, readable from where the stage shows it.

On the device they stand on their head from this side: 1 and 2 above the
lights, and the gain dial's scale. `relabel` wipes them off the original and
prints them upright. The dial's scale is kept apart, because the dial turns in
the app: `dial_files` writes it as a flat strip, plus a mask of what turns.
Used by make_device_pictures.py. Needs NumPy.

Lengths are in pixels of stage-receiver-4x.webp (1168 wide), like in
app/src/lib/Dial.svelte, which wraps the same strip around the same cylinder.
"""

from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

FONT = "C:/Windows/Fonts/GOTHICB.TTF"
WIDTH = 1168
GREY = (236, 237, 240)
ORANGE = (246, 138, 72)

# The smooth band of the dial as a cylinder seen a little from the side: middle
# and radius of its height, its left edge and how far that bulges.
MIDDLE_Y, RADIUS = 160, 146
EDGE, BULGE = 79.5, 80
# One step of the dial, and the angle of the mark at the pointer.
STEP, POINTER = 56, 48
# The strip reaches from this angle down to that one.
TOP, BOTTOM = 178, -84
STRIP_WIDTH = 98
MIDDLE_U = 50
TEXT_HEIGHT = 40
VALUES = {-12: "−12", -6: "−6", 0: "0", 6: "+6", 12: "+12"}
PER_DEGREE = RADIUS * np.pi / 180

# Old marks: left, top, right, bottom.
DIAL_MARKS = [(121, 38, 193, 63), (121, 63, 165, 70), (98, 162, 164, 212)]
DIGIT_MARKS = [(759, 22, 804, 60), (879, 20, 908, 58)]
# Middle of the new ones, their height, and how far they lean like the surface.
DIGITS = {"2": (785, 40), "1": (897, 40)}
DIGIT_HEIGHT, LEAN = 34, 0.62

# What turns: the grip and the band, as outlines.
GRIP = [(165, 0), (150, 14), (130, 23), (110, 41), (95, 54), (86, 70), (79, 88), (74, 107), (69.5, 129), (67.5, 151), (67.5, 173), (69.5, 195), (74, 216), (79.5, 237), (86, 255), (95, 272), (97, 290), (97, 330), (0, 330), (0, 0)]
BAND = [(145, 27), (165, 19), (234, 19), (217, 32), (200, 57), (187, 85), (179, 112), (176, 150), (176, 180), (182, 215), (190, 247), (187, 262), (180, 269), (112, 271), (101, 257), (86, 220), (80, 185), (79.5, 140), (86, 100), (101, 62), (120, 42)]
MASK_SIZE = (240, 330)


def wiped(im: Image.Image, marks, k: float) -> Image.Image:
    """Without these marks: each row goes on from both sides, with the grain
    of the surface."""
    out = np.asarray(im).astype(float)
    grain = np.random.default_rng(1)
    for mark in marks:
        left, top, right, bottom = (round(v * k) for v in mark)
        n = round(5 * k)
        for y in range(top, bottom):
            a, b = out[y, left - n : left, :3], out[y, right : right + n, :3]
            t = np.linspace(0, 1, right - left)[:, None]
            noise = grain.normal(0, min(a.std(axis=0).mean(), 1.5), (right - left, 1))
            out[y, left:right, :3] = a.mean(axis=0) * (1 - t) + b.mean(axis=0) * t + noise
    return Image.fromarray(out.clip(0, 255).astype(np.uint8), im.mode)


def strip(k: float) -> Image.Image:
    """The dial's scale, flat and clear in between."""
    im = Image.new("RGBA", (round(STRIP_WIDTH * k), round((TOP - BOTTOM) * PER_DEGREE * k)), (*GREY, 0))
    draw = ImageDraw.Draw(im)
    font = ImageFont.truetype(FONT, round(TEXT_HEIGHT * 1.38 * k))
    for db, text in VALUES.items():
        y = (TOP - (POINTER - STEP * db / 6)) * PER_DEGREE * k
        x = MIDDLE_U * k
        if db == 0:
            # The dot, the 0, and then the pointer on the case.
            dot = 8 * k
            draw.ellipse((x - 20 * k - dot, y - dot, x - 20 * k + dot, y + dot), fill=(*ORANGE, 255))
            draw.text((x + 16 * k, y), text, font=font, fill=(*ORANGE, 255), anchor="mm")
        else:
            draw.text((x, y), text, font=font, fill=(*GREY, 255), anchor="mm")
    return im


def mask(points, size, k: float) -> Image.Image:
    im = Image.new("L", (round(size[0] * k * 4), round(size[1] * k * 4)))
    ImageDraw.Draw(im).polygon([(x * k * 4, y * k * 4) for x, y in points], fill=255)
    return im.resize((round(size[0] * k), round(size[1] * k)), Image.BOX).filter(ImageFilter.GaussianBlur(0.8 * k))


def with_scale(im: Image.Image, k: float, turn: float = 0) -> Image.Image:
    """The scale wrapped around the band, turned by `turn` degrees."""
    flat = strip(k)
    w, h = round(MASK_SIZE[0] * k), round(MASK_SIZE[1] * k)
    xs, ys = np.meshgrid((np.arange(w) + 0.5) / k, (np.arange(h) + 0.5) / k)
    s = (MIDDLE_Y - ys) / RADIUS
    phi = np.arcsin(np.clip(s, -1, 1))
    u = xs - (EDGE + BULGE - BULGE * np.cos(phi))
    v = (TOP - np.degrees(phi) + turn) * PER_DEGREE
    col, row = np.floor(u * k).astype(int), np.floor(v * k).astype(int)
    inside = (np.abs(s) < 1) & (col >= 0) & (row >= 0) & (col < flat.width) & (row < flat.height)
    layer = np.zeros((h, w, 4), np.uint8)
    layer[inside] = np.asarray(flat)[row[inside], col[inside]]
    fade = np.clip((np.degrees(phi) + 70) / 35, 0, 1) * np.asarray(mask(BAND, MASK_SIZE, k)) / 255
    layer[..., 3] = (layer[..., 3] * fade).astype(np.uint8)
    out = im.copy()
    out.alpha_composite(Image.fromarray(layer, "RGBA"))
    return out


def with_digits(im: Image.Image, k: float) -> Image.Image:
    big = 4
    out = im.copy()
    font = ImageFont.truetype(FONT, round(DIGIT_HEIGHT * 1.38 * k * big))
    for text, (x, y) in DIGITS.items():
        n = round(80 * k * big)
        flat = Image.new("L", (n, n))
        ImageDraw.Draw(flat).text((n / 2, n / 2), text, font=font, fill=255, anchor="mm")
        flat = flat.transform((n, n), Image.AFFINE, (1, LEAN, -LEAN * n / 2, 0, 1, 0), Image.BICUBIC).resize((n // big, n // big), Image.BOX)
        layer = Image.new("RGBA", flat.size, (*GREY, 0))
        layer.putalpha(flat)
        out.alpha_composite(layer, (round(x * k - flat.width / 2), round(y * k - flat.height / 2)))
    return out


def relabel(device: Image.Image) -> Image.Image:
    """Upright 1 and 2, and a dial without its scale."""
    k = device.width / WIDTH
    return with_digits(wiped(device, DIGIT_MARKS + DIAL_MARKS, k), k)


def dial_files(out: Path) -> None:
    strip(1).save(out / "dial-scale.webp", quality=92, alpha_quality=100, method=6)
    # Red: the grip. Green: the band.
    grip, band = mask(GRIP, MASK_SIZE, 1), mask(BAND, MASK_SIZE, 1)
    Image.merge("RGB", (grip, band, Image.new("L", grip.size))).save(out / "dial-mask.webp", lossless=True)
    for name in ("dial-scale.webp", "dial-mask.webp"):
        print(name, (out / name).stat().st_size, "bytes")
