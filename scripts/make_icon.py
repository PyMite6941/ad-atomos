"""Draw the app icon: a flat-shaded low-poly nucleus with three electron orbits.

    python scripts/make_icon.py      (needs Pillow)

Writes assets/icon/*.png, packaging/windows/ad-atomos.ico and
packaging/macos/ad-atomos.icns. Only needed when the design changes; the results
are committed.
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


def draw():
    img = Image.new("RGBA", (S * 2, S * 2))
    d = ImageDraw.Draw(img)
    up = lambda pts: [(x * 2, y * 2) for x, y in pts]
    d.rounded_rectangle([0, 0, S * 2 - 1, S * 2 - 1], radius=400, fill=(8, 30, 38, 255))
    colors = [(110, 225, 190), (165, 140, 250), (255, 190, 90)]
    angles = [pi / 2, pi / 2 + pi / 3, pi / 2 - pi / 3]

    def half(front):
        for ang, col in zip(angles, colors):
            pts = [p for t, p in orbit(ang) if (t <= pi) == front]
            d.line(up(pts), fill=(*col, 255), width=52, joint="curve")

    half(False)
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
    for ang, col, t in zip(angles, colors, (0.45, 2.1, 1.0)):
        x, y = min(orbit(ang), key=lambda p: abs(p[0] - t))[1]
        d.regular_polygon((x * 2, y * 2, 110), 8, fill=(*col, 255))
    return img.resize((S, S), Image.LANCZOS)


def main():
    img = draw()
    for folder in ("assets/icon", "packaging/windows", "packaging/macos"):
        (ROOT / folder).mkdir(parents=True, exist_ok=True)
    img.save(ROOT / "assets/icon/ad-atomos.png")
    img.resize((256, 256), Image.LANCZOS).save(ROOT / "assets/icon/ad-atomos-256.png")
    sizes = [(n, n) for n in (16, 24, 32, 48, 64, 128, 256)]
    img.save(ROOT / "packaging/windows/ad-atomos.ico", sizes=sizes)
    img.save(ROOT / "packaging/macos/ad-atomos.icns")


main()
