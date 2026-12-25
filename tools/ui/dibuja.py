"""Cifras e iconos del marcador, con trazo propio (sin fuentes de nadie):
uv run --with numpy --with pillow --with scipy python tools/ui/dibuja.py <fotos de armas.py> assets/ui

Todo es blanco con borde negro: el juego lo tiñe y el borde sigue negro.
Escribe también `cifras.txt` (carácter, x, ancho), que lee `hud.rs`."""
import math
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as nd

fotos, out = sys.argv[1:]
EDGE = 7  # borde negro
W = 20  # grueso del trazo
H = 84 + 2 * EDGE

L, R, T, M, B = 10, 42, 10, 42, 74
X = 26  # alto de las minúsculas
# Ancho y trazos de cada carácter; un trazo que acaba donde empieza se cierra.
GLYPHS = {
    "0": (52, [[(L, T), (R, T), (R, B), (L, B), (L, T)]]),
    "1": (34, [[(8, 18), (24, 10), (24, B)]]),
    "2": (52, [[(L, T), (R, T), (R, M), (L, M), (L, B), (R, B)]]),
    "3": (52, [[(L, T), (R, T), (R, B), (L, B)], [(18, M), (R, M)]]),
    "4": (52, [[(L, T), (L, M + 6), (R, M + 6)], [(R, T), (R, B)]]),
    "5": (52, [[(R, T), (L, T), (L, M), (R, M), (R, B), (L, B)]]),
    "6": (52, [[(R, T), (L, T), (L, B), (R, B), (R, M), (L, M)]]),
    "7": (52, [[(L, T), (R, T), (R, 28), (24, B)]]),
    "8": (52, [[(L, T), (R, T), (R, B), (L, B), (L, T)], [(L, M), (R, M)]]),
    "9": (52, [[(L, B), (R, B), (R, T), (L, T), (L, M), (R, M)]]),
    "$": (52, [[(R, 16), (L, 16), (L, M), (R, M), (R, 68), (L, 68)], [(26, 0), (26, 10)], [(26, 74), (26, 84)]]),
    ":": (22, [[(11, 30), (11, 31)], [(11, 66), (11, 67)]]),
    "/": (44, [[(34, 10), (10, B)]]),
    "∞": (78, [[(10, 32), (68, 32), (68, 60), (10, 60), (10, 32)], [(39, 32), (39, 60)]]),
    "a": (52, [[(L, X), (R, X), (R, B), (L, B), (L, 50), (R, 50)]]),
    "p": (52, [[(L, 84), (L, X), (R, X), (R, 60), (L, 60)]]),
    "m": (80, [[(L, B), (L, X), (70, X), (70, B)], [(40, X), (40, B)]]),
    "k": (50, [[(L, T), (L, B)], [(R - 2, X), (20, 54), (R - 2, B)]]),
    "h": (52, [[(L, T), (L, B)], [(L, X), (R, X), (R, B)]]),
    " ": (18, []),
    "+": (72, [[(6, M), (66, M)], [(36, 12), (36, 72)]]),
}


def path(pts, r=8):
    """Trazo con las esquinas redondeadas."""
    closed = pts[0] == pts[-1] and len(pts) > 2
    if closed:
        pts = pts[:-1]
    n = len(pts)
    d = []
    for i in range(n):
        p = np.array(pts[i], float)
        if not closed and i in (0, n - 1):
            d.append(f"{'M' if i == 0 else 'L'}{p[0]:.1f} {p[1]:.1f}")
            continue
        ends = []
        for q in (pts[i - 1], pts[(i + 1) % n]):
            v = np.array(q, float) - p
            l = np.hypot(*v)
            ends.append(p + v / l * min(r, l / 2))
        (a, b) = ends
        d.append(f"{'M' if not d else 'L'}{a[0]:.1f} {a[1]:.1f} Q{p[0]:.1f} {p[1]:.1f} {b[0]:.1f} {b[1]:.1f}")
    return " ".join(d) + (" Z" if closed else "")


def svg(name, w, h, body, scale=1.0):
    head = f'<svg xmlns="http://www.w3.org/2000/svg" width="{w * scale}" height="{h * scale}" viewBox="0 0 {w} {h}">'
    subprocess.run(["rsvg-convert", "-o", f"{out}/{name}.png"], input=(head + body + "</svg>").encode(), check=True)


body, table, x = "", [], 2
for ch, (w, strokes) in GLYPHS.items():
    d = " ".join(path(s) for s in strokes)
    for color, width in (("#000", W + 2 * EDGE), ("#fff", W)):
        body += f'<path transform="translate({x + EDGE} {EDGE})" d="{d}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="{"round" if ch == ":" else "butt"}"/>'
    # El borde negro de los extremos rectos.
    for s in strokes:
        if ch != ":" and s[0] != s[-1]:
            for p, q in ((s[0], s[1]), (s[-1], s[-2])):
                v = np.array(p, float) - np.array(q, float)
                v /= np.hypot(*v)
                e = np.array(p) + v * EDGE
                tip = f'M{p[0]} {p[1]} L{e[0]:.1f} {e[1]:.1f}'
                body = f'<path transform="translate({x + EDGE} {EDGE})" d="{tip}" stroke="#000" stroke-width="{W + 2 * EDGE}"/>' + body
    table.append(f"{'_' if ch == ' ' else ch} {x} {w + 2 * EDGE}")
    x += w + 2 * EDGE + 4
svg("cifras", x, H, body)
open(f"{out}/cifras.txt", "w").write("\n".join(table) + "\n")

star = " ".join(f"{50 + r * math.sin(a):.1f},{53 - r * math.cos(a):.1f}" for i in range(10) for r, a in [((44, 18)[i % 2], i * math.pi / 5)])
line = 'fill="#fff" stroke="#000" stroke-linejoin="round" paint-order="stroke"'
svg("estrella", 100, 100, f'<polygon points="{star}" {line} stroke-width="12"/>')
shield = "M50 8 C44 17 36 19 29 13 L23 9 C21 17 16 22 9 24 C15 42 9 50 11 62 C14 78 32 86 50 96 C68 86 86 78 89 62 C91 50 85 42 91 24 C84 22 79 17 77 9 L71 13 C64 19 56 17 50 8 Z"
svg("escudo", 100, 104, f'<path d="{shield}" {line} stroke-width="14"/>')
heart = "M50 94 C28 76 9 58 9 35 C9 19 20 9 32 9 C41 9 47 14 50 22 C53 14 59 9 68 9 C80 9 91 19 91 35 C91 58 72 76 50 94 Z"
svg("corazon", 100, 104, f'<path d="{heart}" {line} stroke-width="14"/>')
drop = "M50 8 C60 28 82 42 82 62 A32 32 0 0 1 18 62 C18 42 40 28 50 8 Z"
svg("flecha", 100, 100, f'<path d="{drop}" {line} stroke-width="13"/>')
# Chapas del borde del mapa: letra blanca sobre negro.
badges = {
    "norte": "M33 72 V28 L67 72 V28",
    "estacion": "M66 30 H36 V70 H66 M36 50 H61",
    "monumento": "M30 72 V30 L50 56 L70 30 V72",
}
for name, d in badges.items():
    svg(name, 100, 100, f'<circle cx="50" cy="50" r="46" fill="#000"/><path d="{d}" fill="none" stroke="#fff" stroke-width="12" stroke-linejoin="round"/>')

# Armas: la foto en cuatro grises, contorno negro y marco redondeado.
N, BIG = 256, 768
for name in ("pistol", "rifle", "launcher"):
    im = Image.open(f"{fotos}/{name}.png").convert("RGBA")
    im = im.crop(im.getchannel("A").getbbox())
    side = int(BIG * (0.80 if name == "pistol" else 0.90))
    k = side / max(im.size)
    im = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
    full = Image.new("RGBA", (BIG, BIG))
    full.paste(im, ((BIG - im.width) // 2, (BIG - im.height) // 2))
    a = np.asarray(full).astype(float)
    solid = a[..., 3] > 128
    gray = a[..., :3] @ [0.3, 0.6, 0.1]
    lo, hi = np.percentile(gray[solid], [4, 97])
    t = np.clip((gray - lo) / (hi - lo), 0, 1)
    flat = np.select([t < 0.12, t < 0.42, t < 0.75], [40, 130, 190], 232).astype(float)
    # Líneas negras donde cambia el tono, como en un dibujo.
    flat = nd.median_filter(flat, 9)
    jump = nd.maximum_filter(flat, 7) - nd.minimum_filter(flat, 7) > 85
    flat[jump] = 20
    frame = Image.new("RGBA", (BIG, BIG))
    ImageDraw.Draw(frame).rounded_rectangle((12, 12, BIG - 13, BIG - 13), 130, fill="white", outline="black", width=46)
    px = np.asarray(frame).copy()
    ink = nd.distance_transform_edt(~solid) < 17
    px[ink] = (0, 0, 0, 255)
    px[solid] = np.stack([flat, flat, flat, np.full_like(flat, 255)], -1)[solid].astype("u1")
    Image.fromarray(px).resize((N, N), Image.LANCZOS).save(f"{out}/{name}.png", optimize=True)
