"""Draw the logo: a flat-shaded low-poly nucleus with three electron orbits, and the
"AD ATOMOS" wordmark in blocky pixel letters (drawn here, so no font is involved).

    python scripts/make_icon.py      (needs Pillow)

Writes:
  assets/icon/        app icon PNGs (1024, 256), transparent mark, wordmark, banner
  assets/logo/        the same logo kit for posts and store listings
  packaging/windows/  ad-atomos.ico and the Microsoft Store (MSIX) tile images
  packaging/macos/    ad-atomos.icns
  webpage/public/     icon.png (the site's favicon)
Only needed when the design changes; the results are committed.
"""

from math import cos, pi, sin
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
S = 1024
C = S / 2


def orbit(angle, n=160, a=410, b=150):
    for i in range(n + 1):
        t = 2 * pi * i / n
        x, y = a * cos(t), b * sin(t)
        yield t, (C + x * cos(angle) - y * sin(angle), C + x * sin(angle) + y * cos(angle))


BACKGROUND = (8, 30, 38, 255)


def draw(plate=True, small=False):
    """plate: the dark rounded square behind the mark. small: thicker orbits and no
    electrons, so the mark still reads at 16–32 pixels."""
    img = Image.new("RGBA", (S * 2, S * 2))
    d = ImageDraw.Draw(img)
    up = lambda pts: [(x * 2, y * 2) for x, y in pts]
    width = 90 if small else 52
    if plate:
        d.rounded_rectangle([0, 0, S * 2 - 1, S * 2 - 1], radius=400, fill=BACKGROUND)
    colors = [(110, 225, 190), (165, 140, 250), (255, 190, 90)]
    angles = [pi / 2, pi / 2 + pi / 3, pi / 2 - pi / 3]

    def half(front):
        for ang, col in zip(angles, colors):
            # Whole ring behind the nucleus first, so the halves join without a seam.
            pts = [p for t, p in orbit(ang) if front is None or (t <= pi) == front]
            d.line(up(pts), fill=(*col, 255), width=width, joint="curve")
            # Round the ends, so the front half meets the back half smoothly.
            for x, y in (pts[0], pts[-1]):
                r = width / 2
                d.ellipse([x * 2 - r, y * 2 - r, x * 2 + r, y * 2 + r], fill=(*col, 255))

    half(None)
    # Nucleus: an icosahedron-like fan of flat triangles, lit from the top left.
    r_out, r_in = 190, 95
    outer = [(C + r_out * cos(pi / 3 * k - pi / 2), C + r_out * sin(pi / 3 * k - pi / 2)) for k in range(6)]
    inner = [(C + r_in * cos(2 * pi / 3 * k - pi / 2), C + r_in * sin(2 * pi / 3 * k - pi / 2)) for k in range(3)]
    tris = [inner]
    for k in range(3):
        a, b = inner[k], inner[(k + 1) % 3]
        o0, o1, o2 = outer[2 * k], outer[2 * k + 1], outer[(2 * k + 2) % 6]
        tris += [[a, o0, o1], [a, o1, b], [b, o1, o2]]
    for t in tris:
        mx, my = sum(p[0] for p in t) / 3 - C, sum(p[1] for p in t) / 3 - C
        shade = max(0.35, min(1.0, 0.72 - (mx + my) / 520))
        d.polygon(up(t), fill=tuple(int(c * shade) for c in (255, 110, 90)) + (255,))
    half(True)
    if small:
        return img.resize((S, S), Image.LANCZOS)
    for ang, col, t in zip(angles, colors, (0.45, 2.1, 1.0)):
        x, y = min(orbit(ang), key=lambda p: abs(p[0] - t))[1]
        d.regular_polygon((x * 2, y * 2, 110), 8, fill=(*col, 255))
    return img.resize((S, S), Image.LANCZOS)


# 5×7 pixel letters for the wordmark.
GLYPHS = {
    "A": ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
    "D": ["11110", "10001", "10001", "10001", "10001", "10001", "11110"],
    "T": ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
    "O": ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
    "M": ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
    "S": ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
    " ": ["000", "000", "000", "000", "000", "000", "000"],
}
ACCENT = (110, 225, 190, 255)


def wordmark(text="AD ATOMOS", pixel=24, color=ACCENT):
    cols = sum(len(GLYPHS[c][0]) + 1 for c in text) - 1
    img = Image.new("RGBA", (cols * pixel, 7 * pixel))
    d = ImageDraw.Draw(img)
    x = 0
    for c in text:
        rows = GLYPHS[c]
        for r, row in enumerate(rows):
            for k, bit in enumerate(row):
                if bit == "1":
                    d.rectangle([(x + k) * pixel, r * pixel, (x + k + 1) * pixel - 1, (r + 1) * pixel - 1], fill=color)
        x += len(rows[0]) + 1
    return img


def lockup(mark, height, background=None, pad=None):
    """The mark beside the wordmark, on a background colour or transparent."""
    pad = pad if pad is not None else height // 6
    m = mark.resize((height - 2 * pad, height - 2 * pad), Image.LANCZOS)
    word = wordmark(pixel=max(2, (height - 2 * pad) // 14))
    width = pad + m.width + pad + word.width + pad
    img = Image.new("RGBA", (width, height), background or (0, 0, 0, 0))
    img.alpha_composite(m, (pad, pad))
    img.alpha_composite(word, (2 * pad + m.width, (height - word.height) // 2))
    return img


def on_canvas(mark, size, share):
    """`mark` centred on a transparent canvas of `size`, filling `share` of its height."""
    w, h = size
    side = int(min(w, h) * share)
    canvas = Image.new("RGBA", size)
    canvas.alpha_composite(mark.resize((side, side), Image.LANCZOS), ((w - side) // 2, (h - side) // 2))
    return canvas


def main():
    img = draw()
    bare = draw(plate=False)
    tiny = draw(small=True)
    for folder in ("assets/icon", "assets/logo", "packaging/windows/msix/Assets", "packaging/macos"):
        (ROOT / folder).mkdir(parents=True, exist_ok=True)
    img.save(ROOT / "assets/icon/ad-atomos.png")
    img.resize((256, 256), Image.LANCZOS).save(ROOT / "assets/icon/ad-atomos-256.png")
    img.resize((256, 256), Image.LANCZOS).save(ROOT / "webpage/public/icon.png")
    # Windows .ico: the simplified mark at 16–32 px, the full one above.
    frames = [tiny.resize((n, n), Image.LANCZOS) for n in (16, 24, 32)]
    frames += [img.resize((n, n), Image.LANCZOS) for n in (48, 64, 128, 256)]
    frames[-1].save(ROOT / "packaging/windows/ad-atomos.ico", format="ICO", append_images=frames[:-1],
                    sizes=[f.size for f in frames])
    img.save(ROOT / "packaging/macos/ad-atomos.icns")

    # Logo kit.
    logo = ROOT / "assets/logo"
    img.save(logo / "ad-atomos-icon-1024.png")
    bare.save(logo / "ad-atomos-mark-transparent.png")
    wordmark().save(logo / "ad-atomos-wordmark.png")
    lockup(img, 256).save(logo / "ad-atomos-logo-transparent.png")
    lockup(img, 256, BACKGROUND).save(logo / "ad-atomos-logo-dark.png")
    banner = Image.new("RGBA", (1280, 640), BACKGROUND)
    row = lockup(bare, 300, pad=30)
    banner.alpha_composite(row, ((1280 - row.width) // 2, (640 - row.height) // 2 - 30))
    banner.save(logo / "ad-atomos-banner-1280x640.png")

    # Microsoft Store (MSIX) tiles: transparent mark on the tile colour set in the
    # manifest; the small "unplated" sizes are the taskbar and Start list icons.
    assets = ROOT / "packaging/windows/msix/Assets"
    tiles = {
        "StoreLogo.png": ((50, 50), 0.9),
        "Square44x44Logo.png": ((44, 44), 0.9),
        "Square71x71Logo.png": ((71, 71), 0.7),
        "Square150x150Logo.png": ((150, 150), 0.62),
        "Square310x310Logo.png": ((310, 310), 0.6),
        "Wide310x150Logo.png": ((310, 150), 0.7),
        "SplashScreen.png": ((620, 300), 0.6),
    }
    for name, (size, share) in tiles.items():
        mark = tiny if min(size) < 64 else bare
        on_canvas(mark, size, share).save(assets / name)
    for n in (16, 24, 32, 48, 256):
        mark = tiny if n <= 32 else bare
        for suffix in ("", "_altform-unplated"):
            mark.resize((n, n), Image.LANCZOS).save(assets / f"Square44x44Logo.targetsize-{n}{suffix}.png")


main()
