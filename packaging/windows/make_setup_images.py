"""Pictures for the Windows setup (packaging/windows/installer.nsi).

The setup draws its pages itself in the shared Windows 11 wizard look
(Hendrik4K installer template, reference: IcueAuraBridge setup/Ui.cs).
NSIS cannot paint shapes with smooth edges, so everything round comes from
these bitmaps: the picture column, the logo in the header band, the check
marks, check boxes, radio buttons, the flags and the "report a problem"
button. One set per theme (dark, light) and display scale.

Run from the repository root:  python packaging/windows/make_setup_images.py
"""
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
ICON = ROOT / "app/src-tauri/icons/source/app-icon.png"
OUT = Path(__file__).resolve().parent / "setup"
SCALES = [100, 125, 150, 175, 200]
K = 4  # drawn this much larger, then scaled down for smooth edges

# Same palette as IcueAuraBridge setup/Ui.cs (Theme.Init).
THEMES = {
    "dark": dict(bg=0x272727, header=0x2B2B2B, footer=0x202020, line=0x3A3A3A, card=0x373737,
                 cardhi=0x3F3F3F, cardline=0x454545, fore=0xFFFFFF, muted=0xA6A6A6,
                 accent=0x4CC2FF, onaccent=0x000000, ok=0x6CCB5F, warn=0xFCE100, bad=0xFF99A4,
                 mark=0x1C1C1C, box=0xA0A0A0, todo=0x5C5C5C, sidetop=0x1D1A10, sidebottom=0x0E0E0E),
    "light": dict(bg=0xFBFBFB, header=0xFFFFFF, footer=0xF3F3F3, line=0xE5E5E5, card=0xFDFDFD,
                  cardhi=0xF3F3F3, cardline=0xD0D0D0, fore=0x1B1B1B, muted=0x5F5F5F,
                  accent=0x005FB8, onaccent=0xFFFFFF, ok=0x0F7B0F, warn=0x9D5D00, bad=0xC42B1C,
                  mark=0xFFFFFF, box=0x8A8A8A, todo=0xC8C8C8, sidetop=0xFFF6D6, sidebottom=0xF0F0F0),
}

W, H, FOOT, SIDE = 600, 484, 54, 164


def rgb(v):
    return ((v >> 16) & 255, (v >> 8) & 255, v & 255)


def canvas(w, h, colour):
    return Image.new("RGB", (w * K, h * K), rgb(colour))


def finish(img, w, h, scale, name, folder):
    size = (round(w * scale / 100), round(h * scale / 100))
    img.resize(size, Image.LANCZOS).save(folder / f"{name}.bmp")


def check_mark(d, box, colour, width):
    x0, y0, x1, y1 = box
    w, h = x1 - x0, y1 - y0
    pts = [(x0 + w * 0.27, y0 + h * 0.52), (x0 + w * 0.44, y0 + h * 0.68), (x0 + w * 0.74, y0 + h * 0.36)]
    d.line(pts, fill=colour, width=width, joint="curve")
    for p in (pts[0], pts[2]):
        r = width / 2
        d.ellipse((p[0] - r, p[1] - r, p[0] + r, p[1] + r), fill=colour)


def status(t, kind, size):
    img = canvas(size, size, t["bg"])
    d = ImageDraw.Draw(img)
    s = size * K
    pad = s * 0.04
    if kind in ("ok", "warn", "bad"):
        d.ellipse((pad, pad, s - pad, s - pad), fill=rgb(t[kind]))
        mark = rgb(t["mark"])
        lw = round(s * 0.11)
        if kind == "ok":
            check_mark(d, (0, 0, s, s), mark, lw)
        elif kind == "warn":
            cx = s / 2
            d.rounded_rectangle((cx - lw / 2, s * 0.24, cx + lw / 2, s * 0.58), radius=lw / 2, fill=mark)
            d.ellipse((cx - lw * 0.62, s * 0.66, cx + lw * 0.62, s * 0.66 + lw * 1.24), fill=mark)
        else:
            a, b = s * 0.34, s * 0.66
            d.line((a, a, b, b), fill=mark, width=lw)
            d.line((a, b, b, a), fill=mark, width=lw)
    elif kind == "todo":
        lw = round(s * 0.08)
        d.ellipse((pad + lw, pad + lw, s - pad - lw, s - pad - lw), outline=rgb(t["todo"]), width=lw)
    elif kind == "busy":
        lw = round(s * 0.1)
        d.arc((pad + lw, pad + lw, s - pad - lw, s - pad - lw), start=-90, end=180, fill=rgb(t["accent"]), width=lw)
    return img


def box(t, on, size=20):
    img = canvas(size, size, t["bg"])
    d = ImageDraw.Draw(img)
    s = size * K
    r = s * 0.2
    if on:
        d.rounded_rectangle((0, 0, s - 1, s - 1), radius=r, fill=rgb(t["accent"]))
        check_mark(d, (0, 0, s, s), rgb(t["onaccent"]), round(s * 0.09))
    else:
        d.rounded_rectangle((K / 2, K / 2, s - 1 - K / 2, s - 1 - K / 2), radius=r, outline=rgb(t["box"]), width=K)
    return img


def radio(t, on, size=20):
    img = canvas(size, size, t["bg"])
    d = ImageDraw.Draw(img)
    s = size * K
    if on:
        d.ellipse((0, 0, s - 1, s - 1), fill=rgb(t["accent"]))
        q = s * 0.3
        d.ellipse((q, q, s - q, s - q), fill=rgb(t["onaccent"]))
    else:
        d.ellipse((K / 2, K / 2, s - 1 - K / 2, s - 1 - K / 2), outline=rgb(t["box"]), width=K)
    return img


def flag(t, which, active, w=26, h=17):
    img = Image.new("RGB", (w * K, h * K))
    d = ImageDraw.Draw(img)
    W2, H2 = img.size
    if which == "de":
        for i, c in enumerate([(0, 0, 0), (221, 0, 0), (255, 206, 0)]):
            d.rectangle((0, round(i * H2 / 3), W2, round((i + 1) * H2 / 3)), fill=c)
    else:
        white, red = (255, 255, 255), (200, 16, 46)
        d.rectangle((0, 0, W2, H2), fill=(1, 33, 105))
        d.line((0, 0, W2, H2), fill=white, width=round(H2 * 0.2))
        d.line((0, H2, W2, 0), fill=white, width=round(H2 * 0.2))
        d.line((0, 0, W2, H2), fill=red, width=round(H2 * 0.07))
        d.line((0, H2, W2, 0), fill=red, width=round(H2 * 0.07))
        d.rectangle((W2 / 2 - H2 * 0.17, 0, W2 / 2 + H2 * 0.17, H2), fill=white)
        d.rectangle((0, H2 / 2 - H2 * 0.17, W2, H2 / 2 + H2 * 0.17), fill=white)
        d.rectangle((W2 / 2 - H2 * 0.1, 0, W2 / 2 + H2 * 0.1, H2), fill=red)
        d.rectangle((0, H2 / 2 - H2 * 0.1, W2, H2 / 2 + H2 * 0.1), fill=red)
    if not active:
        img = Image.blend(img, Image.new("RGB", img.size, rgb(t["footer"])), 0.6)
    # Thin frame so the white parts don't melt into a light footer.
    ImageDraw.Draw(img).rectangle((0, 0, W2 - 1, H2 - 1), outline=rgb(t["cardline"]), width=K // 2)
    return img


def report(t, hot, w=28, h=24):
    img = canvas(w, h, t["footer"])
    d = ImageDraw.Draw(img)
    W2, H2 = img.size
    d.rounded_rectangle((0, 0, W2 - 1, H2 - 1), radius=4 * K, fill=rgb(t["cardhi" if hot else "card"]),
                        outline=rgb(t["cardline"]), width=K)
    cx, top, bot, half = W2 / 2, H2 * 0.24, H2 * 0.76, H2 * 0.3
    d.polygon([(cx, top), (cx + half, bot), (cx - half, bot)], fill=rgb(t["muted"]))
    lw = round(H2 * 0.07)
    d.rounded_rectangle((cx - lw / 2, top + H2 * 0.16, cx + lw / 2, top + H2 * 0.35), radius=lw / 2,
                        fill=rgb(t["cardhi" if hot else "card"]))
    d.ellipse((cx - lw * 0.6, bot - H2 * 0.13, cx + lw * 0.6, bot - H2 * 0.13 + lw * 1.2),
              fill=rgb(t["cardhi" if hot else "card"]))
    return img


def side(t, icon):
    w, h = SIDE, H - FOOT
    img = Image.new("RGB", (w * K, h * K))
    px = img.load()
    top, bottom = rgb(t["sidetop"]), rgb(t["sidebottom"])
    gw, gh = img.size
    # Same direction as the Aura setup's 70 degree gradient.
    for y in range(gh):
        for x in range(gw):
            v = min(1, max(0, (y * 0.94 + x * 0.34) / (gh * 0.94 + gw * 0.34)))
            px[x, y] = tuple(round(a + (b - a) * v) for a, b in zip(top, bottom))
    s = 112
    logo = icon.resize((s * K, s * K), Image.LANCZOS)
    img.paste(logo, (round((w - s) / 2 * K), round(((h - s) / 2 - 10) * K)), logo)
    ImageDraw.Draw(img).rectangle((gw - K, 0, gw, gh), fill=rgb(t["line"]))
    return img


def head(t, icon, s=40):
    img = canvas(s, s, t["header"])
    logo = icon.resize((s * K, s * K), Image.LANCZOS)
    img.paste(logo, (0, 0), logo)
    return img


def main():
    icon = Image.open(ICON).convert("RGBA")
    for name, t in THEMES.items():
        pictures = {
            "side": (side(t, icon), SIDE, H - FOOT),
            "head": (head(t, icon), 40, 40),
            "boxon": (box(t, True), 20, 20),
            "boxoff": (box(t, False), 20, 20),
            "radioon": (radio(t, True), 20, 20),
            "radiooff": (radio(t, False), 20, 20),
            "flagde": (flag(t, "de", True), 26, 17),
            "flagdeoff": (flag(t, "de", False), 26, 17),
            "flaggb": (flag(t, "gb", True), 26, 17),
            "flaggboff": (flag(t, "gb", False), 26, 17),
            "report": (report(t, False), 28, 24),
            "reporthot": (report(t, True), 28, 24),
        }
        for kind in ("ok", "warn", "bad", "todo", "busy"):
            pictures[kind] = (status(t, kind, 20), 20, 20)
        for kind in ("ok", "warn", "bad"):
            pictures["big" + kind] = (status(t, kind, 28), 28, 28)
        for scale in SCALES:
            folder = OUT / f"{name}-{scale}"
            folder.mkdir(parents=True, exist_ok=True)
            for file, (img, w, h) in pictures.items():
                finish(img, w, h, scale, file, folder)
    print("wrote", OUT)


if __name__ == "__main__":
    main()
