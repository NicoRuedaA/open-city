"""Dibujo de las tiendas que se ven tras los escaparates (CC0, sin fotos).

Una tienda por rótulo de `SIGNS` (city_procgen, imported/palma.rs), en su
orden. `fondo` es la pared del fondo, 6 × 3 m; `muestra`, lo expuesto junto al
cristal, 3 × 1,5 m con transparencia. Lo llama generate_realista.py.
"""
import numpy as np

WOOD, DARK, WHITE = (0.50, 0.34, 0.20), (0.24, 0.15, 0.09), (0.88, 0.87, 0.84)


class Lienzo:
    """Dibujo en metros, con (0, 0) arriba a la izquierda y doble de fino."""

    def __init__(self, w, h, px, back=None):
        self.k, self.shape = px * 2, (int(h * px * 2), int(w * px * 2))
        self.c = np.ones((*self.shape, 3), np.float32) * (back or (0.5, 0.45, 0.4))
        self.a = np.full(self.shape, 1.0 if back else 0.0, np.float32)

    def window(self, x0, y0, x1, y1):
        h, w = self.shape
        i0, i1 = max(int(y0 * self.k), 0), min(int(np.ceil(y1 * self.k)), h)
        j0, j1 = max(int(x0 * self.k), 0), min(int(np.ceil(x1 * self.k)), w)
        if i1 <= i0 or j1 <= j0:
            return None
        y, x = np.mgrid[i0:i1, j0:j1].astype(np.float32)
        return (slice(i0, i1), slice(j0, j1)), (x + 0.5) / self.k, (y + 0.5) / self.k

    def put(self, at, mask, color, alpha=1.0):
        m = (mask * alpha).astype(np.float32)
        color = np.asarray(color, np.float32)
        self.c[at] = self.c[at] * (1 - m[..., None]) + np.clip(color, 0, 1) * m[..., None]
        self.a[at] = np.maximum(self.a[at], m)

    def rect(self, x0, y0, x1, y1, color, round_=0.0, alpha=1.0):
        """`round_`: cuánto se oscurece hacia los lados (botes y botellas)."""
        if (w := self.window(x0, y0, x1, y1)) is None:
            return
        at, x, _ = w
        s = np.clip((x - x0) / max(x1 - x0, 1e-4), 0, 1) * 2 - 1
        light = 1 - round_ * s * s + round_ * 0.5 * np.exp(-((s + 0.35) / 0.18) ** 2)
        self.put(at, np.ones_like(x), np.asarray(color, np.float32) * light[..., None], alpha)

    def oval(self, cx, cy, rx, ry, color, turn=0.0, shade=0.35, ring=0.0, alpha=1.0):
        r = max(rx, ry)
        if (w := self.window(cx - r, cy - r, cx + r, cy + r)) is None:
            return
        at, x, y = w
        c, s = np.cos(turn), np.sin(turn)
        u, v = ((x - cx) * c + (y - cy) * s) / rx, (-(x - cx) * s + (y - cy) * c) / ry
        d = np.hypot(u, v)
        light = 1.08 - shade * np.clip(d, 0, 1) ** 2 - shade * 0.6 * np.clip(v, -1, 1)
        self.put(at, (d < 1) & (d > ring), np.asarray(color, np.float32) * light[..., None], alpha)

    def fade(self, x0, y0, x1, y1, top, bottom):
        """Sombra que va de `top` a `bottom` (0 nada, 1 negro)."""
        if (w := self.window(x0, y0, x1, y1)) is None:
            return
        at, _, y = w
        t = np.clip((y - y0) / (y1 - y0), 0, 1)
        self.c[at] *= (1 - (top + (bottom - top) * t))[..., None]

    def done(self):
        def half(a):
            return (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4
        a = half(self.a)
        return np.clip(half(self.c), 0, 1), a


def tone(r, palette, spread=0.12):
    return np.array(palette[r.integers(len(palette))]) * r.uniform(1 - spread, 1 + spread)


# ---------------------------------------------------------------- género
def bottle(l, r, x, y, s=1.0):
    h, w = r.uniform(0.24, 0.32) * s, r.uniform(0.065, 0.08) * s
    c = tone(r, [(0.10, 0.20, 0.10), (0.30, 0.14, 0.05), (0.62, 0.66, 0.60), (0.55, 0.32, 0.08), (0.15, 0.10, 0.10)])
    l.rect(x, y - h * 0.68, x + w, y, c, 0.5)
    l.rect(x + w * 0.33, y - h, x + w * 0.67, y - h * 0.66, c, 0.5)
    l.rect(x + w * 0.05, y - h * 0.48, x + w * 0.95, y - h * 0.18, tone(r, [WHITE, (0.80, 0.70, 0.45), (0.6, 0.12, 0.10)]), 0.25)
    return w + 0.015


def box(l, r, x, y, s=1.0):
    w, h = r.uniform(0.06, 0.15) * s, r.uniform(0.07, 0.17) * s
    c = tone(r, [WHITE, WHITE, (0.35, 0.62, 0.50), (0.32, 0.50, 0.74), (0.85, 0.55, 0.35), (0.80, 0.80, 0.55)])
    l.rect(x, y - h, x + w, y, c, 0.05)
    l.rect(x + w * 0.12, y - h * 0.72, x + w * 0.88, y - h * 0.50, tone(r, [(0.15, 0.40, 0.30), (0.15, 0.25, 0.50), (0.75, 0.20, 0.18)]))
    return w + 0.008


def book(l, r, x, y, s=1.0):
    w, h = r.uniform(0.018, 0.045) * s, r.uniform(0.19, 0.28) * s
    c = tone(r, [(0.48, 0.13, 0.11), (0.13, 0.22, 0.36), (0.16, 0.30, 0.20), (0.78, 0.70, 0.54), (0.72, 0.45, 0.14), (0.18, 0.17, 0.17), (0.66, 0.66, 0.64)])
    l.rect(x, y - h, x + w, y, c, 0.35)
    l.rect(x, y - h * 0.80, x + w, y - h * 0.74, c * 1.6 + 0.12)
    return w + 0.002


def loaf(l, r, x, y, s=1.0):
    w, h = r.uniform(0.20, 0.32) * s, r.uniform(0.08, 0.12) * s
    c = tone(r, [(0.70, 0.43, 0.18), (0.60, 0.34, 0.13), (0.80, 0.56, 0.28)])
    l.oval(x + w / 2, y - h * 0.5, w / 2, h * 0.62, c, 0, 0.55)
    for i in range(3):
        l.oval(x + w * (0.28 + 0.22 * i), y - h * 0.72, w * 0.07, h * 0.24, c * 1.35, 0.5, 0.1)
    return w * 0.86


def shoe(l, r, x, y, s=1.0):
    w = 0.26 * s
    c = tone(r, [(0.30, 0.16, 0.09), (0.10, 0.09, 0.09), (0.55, 0.35, 0.20), (0.62, 0.12, 0.12), (0.80, 0.76, 0.68), (0.16, 0.22, 0.36)])
    l.oval(x + w * 0.66, y - 0.045 * s, w * 0.36, 0.045 * s, c, 0.08, 0.5)
    l.rect(x + w * 0.02, y - 0.115 * s, x + w * 0.42, y - 0.02 * s, c, 0.25)
    l.oval(x + w * 0.22, y - 0.115 * s, w * 0.20, 0.018 * s, c * 0.35)
    l.rect(x, y - 0.018 * s, x + w, y, (0.12, 0.09, 0.07))
    return w + 0.06 * s


def tin(l, r, x, y, s=1.0):
    if r.random() < 0.3:
        return bottle(l, r, x, y, s)
    w, h = r.uniform(0.075, 0.11) * s, r.uniform(0.09, 0.16) * s
    c = tone(r, [(0.72, 0.16, 0.12), (0.82, 0.62, 0.18), (0.18, 0.40, 0.26), (0.20, 0.34, 0.56), (0.86, 0.82, 0.72)])
    l.rect(x, y - h, x + w, y, c, 0.5)
    l.rect(x, y - h, x + w, y - h * 0.88, (0.66, 0.66, 0.64), 0.5)
    l.rect(x, y - h * 0.62, x + w, y - h * 0.32, WHITE, 0.4)
    return w + 0.01


def glasses(l, r, x, y, s=1.0):
    c = tone(r, [(0.10, 0.08, 0.07), (0.42, 0.24, 0.10), (0.55, 0.12, 0.14), (0.16, 0.26, 0.42), (0.62, 0.54, 0.36)])
    for k in (0.032, 0.105):
        l.oval(x + k * s, y - 0.045 * s, 0.030 * s, 0.025 * s, (0.62, 0.72, 0.74), alpha=0.6)
        l.oval(x + k * s, y - 0.045 * s, 0.034 * s, 0.029 * s, c, 0, 0.2, 0.74)
    l.rect(x + 0.062 * s, y - 0.055 * s, x + 0.075 * s, y - 0.047 * s, c)
    return 0.19 * s


def bunch(l, r, x, y, s=1.0):
    """Cubo de cinc con un ramo."""
    w, h = 0.17 * s, 0.20 * s
    for _ in range(60):
        l.oval(x + w / 2 + r.normal(0, 0.075) * s, y - h - abs(r.normal(0.08, 0.07)) * s, 0.034 * s, 0.012 * s, tone(r, [(0.16, 0.34, 0.13), (0.26, 0.45, 0.18), (0.10, 0.24, 0.10)], 0.25), r.uniform(0, 3.1), 0.3)
    c = [(0.82, 0.20, 0.28), (0.92, 0.72, 0.20), (0.90, 0.88, 0.86), (0.72, 0.36, 0.66), (0.92, 0.50, 0.30)][r.integers(5)]
    for _ in range(26):
        fx, fy, fr = x + w / 2 + r.normal(0, 0.075) * s, y - h - 0.05 * s - abs(r.normal(0.07, 0.06)) * s, r.uniform(0.014, 0.026) * s
        l.oval(fx, fy, fr, fr * 0.85, np.array(c) * r.uniform(0.8, 1.15), 0, 0.5)
        l.oval(fx, fy, fr * 0.35, fr * 0.3, np.array(c) * 0.55)
    l.rect(x, y - h, x + w, y, (0.56, 0.58, 0.58), 0.5)
    l.rect(x - 0.006, y - h, x + w + 0.006, y - h * 0.92, (0.70, 0.71, 0.71), 0.4)
    return w + 0.10 * s


GOODS = [bottle, box, loaf, book, glasses, bunch, shoe, tin]
# pared, madera de los estantes, zócalo
LOOKS = [((0.42, 0.24, 0.16), DARK, DARK), ((0.86, 0.90, 0.87), WHITE, (0.30, 0.56, 0.42)), ((0.88, 0.80, 0.64), WOOD, WOOD), ((0.62, 0.56, 0.44), (0.36, 0.22, 0.13), DARK),
         ((0.90, 0.90, 0.90), (0.94, 0.94, 0.93), (0.60, 0.63, 0.66)), ((0.62, 0.70, 0.58), (0.44, 0.46, 0.42), (0.30, 0.36, 0.28)), ((0.80, 0.74, 0.66), (0.62, 0.46, 0.30), DARK),
         ((0.84, 0.76, 0.58), (0.40, 0.26, 0.15), (0.45, 0.16, 0.12))]
SHELF_M = [0.42, 0.34, 0.40, 0.36, 0.26, 0.62, 0.34, 0.36]


def fondo(kind):
    r = np.random.default_rng(300 + kind)
    wall, wood, base = (np.array(c) for c in LOOKS[kind])
    l = Lienzo(6.0, 3.0, 1024 / 6, tuple(wall))
    l.rect(0, 2.55, 6, 3, base)
    for b in range(4):
        x0, x1 = b * 1.5 + 0.06, b * 1.5 + 1.44
        if b == 2 and kind != 5:
            back_door(l, r, kind, x0, x1, wood)
            continue
        top = 0.55
        l.rect(x0, top, x1, 2.72, wood * 0.55)
        y = top + SHELF_M[kind] + 0.04
        while y < 2.70:
            x = x0 + 0.06
            while x < x1 - 0.12:
                if r.random() < 0.07:
                    x += r.uniform(0.05, 0.16)
                    continue
                x += GOODS[kind](l, r, x, y)
            l.fade(x0, y - SHELF_M[kind], x1, y - SHELF_M[kind] * 0.35, 0.50, 0.0)
            l.rect(x0, y, x1, y + 0.03, wood)
            y += SHELF_M[kind] + 0.03
        for x in (x0, x1 - 0.045):
            l.rect(x, top - 0.05, x + 0.045, 2.75, wood * 1.05)
        l.rect(x0 - 0.02, top - 0.09, x1 + 0.02, top, wood * 1.1)
    l.fade(0, 0, 6, 0.5, 0.0, 0.12)
    l.fade(0, 2.2, 6, 3.0, 0.0, 0.30)
    return l.done()[0]


def back_door(l, r, kind, x0, x1, wood):
    """Hueco a la trastienda y, encima, un cuadro o la pizarra."""
    mid = (x0 + x1) / 2
    l.rect(mid - 0.46, 0.85, mid + 0.46, 3.0, wood * 0.9)
    l.rect(mid - 0.40, 0.92, mid + 0.40, 3.0, (0.10, 0.085, 0.07))
    l.rect(mid - 0.40, 0.92, mid + 0.02, 3.0, wood * 0.62)
    l.rect(mid - 0.36, 1.05, mid - 0.02, 1.80, wood * 0.75)
    if kind == 0:
        l.rect(mid - 0.62, 0.25, mid + 0.62, 0.74, (0.09, 0.11, 0.10))
        for i in range(5):
            l.rect(mid - 0.52, 0.32 + i * 0.08, mid - 0.52 + r.uniform(0.4, 0.7), 0.335 + i * 0.08, (0.72, 0.72, 0.68))
            l.rect(mid + 0.38, 0.32 + i * 0.08, mid + 0.50, 0.335 + i * 0.08, (0.72, 0.72, 0.68))
    elif kind == 1:
        for w, h in [(0.22, 0.07), (0.07, 0.22)]:
            l.rect(mid - w, 0.50 - h, mid + w, 0.50 + h, (0.16, 0.66, 0.36))
    else:
        l.rect(mid - 0.5, 0.28, mid + 0.5, 0.72, wood)
        l.rect(mid - 0.45, 0.33, mid + 0.45, 0.67, tone(r, [(0.55, 0.62, 0.60), (0.70, 0.58, 0.40), (0.36, 0.44, 0.52)]))


def plinth(l, x, w, h, c):
    l.rect(x, 1.5 - h, x + w, 1.5, c, 0.12)
    l.rect(x, 1.5 - h, x + w, 1.5 - h + 0.02, np.array(c) * 1.2)


def muestra(kind):
    """Lo expuesto junto al cristal: peanas con género, más grande y suelto."""
    r = np.random.default_rng(400 + kind)
    wood = np.array(LOOKS[kind][1])
    l = Lienzo(3.0, 1.5, 1024 / 3)
    x = 0.08
    while x < 2.7:
        w, h = r.uniform(0.46, 0.84), r.choice([0.04, 0.18, 0.34])
        if x + w > 2.94:
            break
        if kind == 5:
            h *= 0.6
        c = wood * r.uniform(0.85, 1.1)
        plinth(l, x, w, h, c)
        s = {0: 1.0, 1: 1.7, 2: 1.15, 3: 1.25, 4: 1.7, 5: 1.6, 6: 1.15, 7: 1.4}[kind]
        g = x + 0.03
        while g < x + w - 0.15 * s:
            if kind == 3:
                # Libros de cara, en atril.
                c, bh = tone(r, [(0.55, 0.14, 0.12), (0.14, 0.26, 0.42), (0.86, 0.80, 0.66), (0.20, 0.36, 0.26), (0.84, 0.58, 0.18)]), r.uniform(0.23, 0.29)
                l.rect(g, 1.5 - h - bh, g + bh * 0.68, 1.5 - h, c, 0.06)
                l.rect(g + 0.02, 1.5 - h - bh * 0.85, g + bh * 0.68 - 0.02, 1.5 - h - bh * 0.68, c * 0.4 + 0.5)
                l.oval(g + bh * 0.34, 1.5 - h - bh * 0.34, 0.05, 0.05, c * 0.5 + 0.3)
                g += bh * 0.68 + 0.03
            elif kind == 0 and r.random() < 0.6:
                # Tarta en su pie, con campana.
                l.rect(g + 0.11, 1.5 - h - 0.10, g + 0.13, 1.5 - h, (0.8, 0.8, 0.8))
                l.rect(g, 1.5 - h - 0.115, g + 0.24, 1.5 - h - 0.10, (0.85, 0.85, 0.84))
                l.rect(g + 0.03, 1.5 - h - 0.20, g + 0.21, 1.5 - h - 0.115, tone(r, [(0.42, 0.22, 0.12), (0.86, 0.72, 0.48), (0.78, 0.34, 0.34)]), 0.3)
                l.oval(g + 0.12, 1.5 - h - 0.13, 0.115, 0.14, (0.8, 0.85, 0.86), 0, 0.1, 0.94, 0.7)
                g += 0.28
            else:
                g += GOODS[kind](l, r, g, 1.5 - h, s)
        x += w + r.uniform(0.02, 0.12)
    # Lo que cuelga: jamones y ristras, carteles o lámparas pequeñas.
    if kind in (2, 7):
        for hx in np.arange(0.4, 2.8, 0.48) + r.uniform(-0.08, 0.08, 5):
            l.rect(hx - 0.004, 0, hx + 0.004, 0.18, (0.3, 0.25, 0.2))
            if kind == 7:
                l.oval(hx, 0.36, 0.085, 0.19, (0.46, 0.20, 0.11), 0.1, 0.6)
                l.oval(hx + 0.02, 0.52, 0.03, 0.12, (0.70, 0.55, 0.38), -0.1, 0.4)
            else:
                l.oval(hx, 0.24, 0.10, 0.075, (0.72, 0.48, 0.24), 0, 0.5, 0.45)
    if kind in (1, 4):
        for px, c in [(0.45, (0.30, 0.60, 0.48)), (2.1, (0.36, 0.52, 0.70))]:
            l.rect(px, 0.12, px + 0.42, 0.72, WHITE)
            l.rect(px + 0.03, 0.15, px + 0.39, 0.50, c)
            if kind == 1:
                l.rect(px + 0.18, 0.23, px + 0.24, 0.43, WHITE)
                l.rect(px + 0.11, 0.30, px + 0.31, 0.36, WHITE)
            else:
                glasses(l, r, px + 0.05, 0.42, 2.2)
            for i in range(3):
                l.rect(px + 0.05, 0.55 + i * 0.045, px + 0.36 - 0.07 * i, 0.568 + i * 0.045, (0.35, 0.37, 0.40))
    c, a = l.done()
    # Bajo lo transparente queda el tono medio: sin cercos al alejarse.
    mean = (c * a[..., None]).sum((0, 1)) / a.sum()
    return np.concatenate([np.where((a > 0.02)[..., None], c, mean), a[..., None]], -1).astype(np.float32)
