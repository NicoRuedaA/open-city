"""Lo que se repite en los cementerios: bloques de nichos, losas de tumba y cruces."""
import numpy as np
import shapely
from shapely.geometry import Polygon

from obra import paredes, rect

CLARO = (1.00, 0.99, 0.95)
CAL = (0.95, 0.93, 0.89)
LAPIDAS = [(0.90, 0.89, 0.86), (0.82, 0.81, 0.79), (0.93, 0.91, 0.87), (0.44, 0.43, 0.43), (0.20, 0.20, 0.21), (0.74, 0.68, 0.60)]
FLORES = [(0.78, 0.16, 0.18), (0.86, 0.62, 0.16), (0.80, 0.42, 0.58), (0.92, 0.90, 0.86), (0.52, 0.28, 0.58)]


def dado(*v):
    """Un número fijo de 0 a 1 para cada sitio."""
    n = 2166136261
    for q in v:
        n = (n ^ int(round(q * 100)) & 0xFFFFFFFF) * 16777619 & 0xFFFFFFFF
        n ^= n >> 15
    return (n * 2654435761 & 0xFFFFFFFF) / 2**32


def ramo(o, s, t, y, r, q):
    """Un ramo en su jarrón: hojas y media docena de flores."""
    o.torno("flores@pequeno", "revoco", (s, t), [(r * 0.35, y), (r * 0.5, y + r * 0.9), (r * 0.42, y + r * 1.2)], (0.62, 0.58, 0.52), 6)
    o.torno("flores@pequeno", "follaje", (s, t), [(r * 0.3, y + r * 1.1), (r * 0.95, y + r * 1.9), (r * 0.6, y + r * 2.4), (0, y + r * 2.6)], (0.20, 0.28, 0.14), 6)
    for k in range(6):
        a, e = k * 2.4 + q * 9, (0.35 + 0.5 * dado(k, q)) * r
        c = y + r * (2.0 + 0.7 * dado(q, k + 3))
        m = r * 0.34
        o.torno("flores@pequeno", "follaje", (s + e * np.cos(a), t + e * np.sin(a)), [(0, c - m), (m, c), (m * 0.6, c + m * 0.6), (0, c + m * 0.7)], FLORES[int(q * 71 + k // 4) % 5], 5)


def frente(w, y0, filas, alto=0.72, ancho=0.86):
    """Un paño de nichos cerrados con su lápida; en algunos, flores."""
    n = int((w.largo - 0.3) / ancho)
    if n < 1:
        return
    borde = (w.largo - n * ancho) / 2
    for k in range(n):
        u = -w.largo / 2 + borde + (k + 0.5) * ancho
        for f in range(filas):
            y = y0 + 0.16 + f * alto
            q = dado(*w.p(u, y))
            color = LAPIDAS[int(q * 7.9) % 6]
            w.bloque("lapidas@grande", u - ancho / 2 + 0.07, u + ancho / 2 - 0.07, y + 0.06, y + alto - 0.05, 0.035, color, "revoco")
            if q * 97 % 1 < 0.42:
                m = w.p(u + 0.18, y + 0.10, 0.09)
                ramo(w.o, *m, 0.11, q)


def bloque(o, s0, s1, t0, t1, suelo, filas=4, caras="nseo", teja=False, alto=0.72, choque=True):
    """Un bloque de nichos: paredes encaladas, lápidas en las `caras` que se digan y cubierta plana o de teja."""
    y = min(suelo(a, b) for a in (s0, s1) for b in (t0, t1))
    base = max(suelo(a, b) for a in (s0, s1) for b in (t0, t1))
    arriba = base + 0.16 + filas * alto + 0.18
    for w in paredes(o, rect(s0, s1, t0, t1)):
        lado = "n" if w.n[1] < -0.5 else "s" if w.n[1] > 0.5 else "e" if w.n[0] > 0.5 else "o"
        w.muro("nichos", y - 0.8, arriba, (), CAL, "revoco")
        w.bloque("nichos", -w.largo / 2, w.largo / 2, y - 0.8, base + 0.14, 0.05, (0.84, 0.80, 0.73))
        if lado in caras:
            frente(w, base, filas, alto)
    if teja:
        a, b = arriba + 0.05, arriba + 0.05 + min(s1 - s0, t1 - t0) * 0.16
        o.dos_aguas("nichos", s0, s1, t0, t1, a, b, a_lo_largo="s" if s1 - s0 > t1 - t0 else "t", vuelo=0.25, testero="revoco", color_testero=CAL)
    else:
        o.cornisa("nichos", rect(s0, s1, t0, t1), arriba, [(0.10, 0.16), (0.08, 0.08)], CLARO)
    if choque:
        o.choca(s0, s1, t0, t1, arriba + 0.2, y - 0.5)


class _Girada:
    """Una obra con los ejes `s` y `t` cambiados: lo que se le pide a lo largo de uno sale a lo largo del otro."""

    def __init__(self, o):
        self.o = o

    def prisma(self, que, planta, *a, **k):
        self.o.prisma(que, shapely.transform(planta, lambda v: v[:, ::-1]), *a, **k)

    def barra(self, que, material, a, b, *r):
        self.o.barra(que, material, (a[1], a[0], a[2]), (b[1], b[0], b[2]), *r)

    def torno(self, que, material, centro, *r):
        self.o.torno(que, material, (centro[1], centro[0]), *r)

    def choca(self, s0, s1, t0, t1, *r):
        self.o.choca(t0, t1, s0, s1, *r)


def cruz(o, que, s, t, y, alto, color=CLARO, a_lo_largo=False):
    o.barra(que, "piedra_mares", (s, t, y), (s, t, y + alto), 0.10, color)
    m = alto * 0.24
    d = (m, 0) if a_lo_largo else (0, m)
    o.barra(que, "piedra_mares", (s - d[0], t - d[1], y + alto * 0.70), (s + d[0], t + d[1], y + alto * 0.70), 0.10, color)


def losas(o, zona, suelo, quita=(), paso=(2.75, 1.55), largo=2.2, ancho=1.05, a_lo_largo="s", pasillo=4):
    """Tumbas en filas dentro de `zona`, con la cabecera hacia donde empieza su eje; `quita`, lo que hay que dejar libre."""
    if a_lo_largo == "t":
        # Las mismas filas, giradas: se trabaja con los ejes cambiados y se cambian otra vez al dibujar.
        vuelve = lambda g: shapely.transform(g if hasattr(g, "geom_type") else Polygon(g), lambda v: v[:, ::-1])  # noqa: E731
        return losas(_Girada(o), vuelve(zona), lambda s, t: suelo(t, s), [vuelve(g) for g in quita], paso, largo, ancho, pasillo=pasillo)
    fuera = shapely.union_all([g if hasattr(g, "geom_type") else Polygon(g) for g in quita]) if quita else shapely.Polygon()
    s0, t0, s1, t1 = zona.bounds
    for i, s in enumerate(np.arange(s0 + largo / 2, s1 - largo / 2 + 0.01, paso[0])):
        for t in np.arange(t0 + ancho / 2, t1 - ancho / 2 + 0.01, paso[1]):
            g = rect(s - largo / 2, s + largo / 2, t - ancho / 2, t + ancho / 2)
            q = dado(s, t)
            # Cada cuatro filas, un pasillo.
            if q < 0.07 or i % pasillo == pasillo - 1 or not zona.contains(g) or fuera.intersects(g):
                continue
            y = suelo(s, t)
            h = 0.22 + 0.30 * dado(t, s)
            color = LAPIDAS[int(q * 37) % 6]
            o.prisma("tumbas", g, y - 0.3, y + h, (0.88, 0.85, 0.79))
            o.prisma("tumbas", g.buffer(-0.07, join_style="mitre"), y + h, y + h + 0.07, color, "revoco")
            o.choca(s - largo / 2, s + largo / 2, t - ancho / 2, t + ancho / 2, y + h, y - 0.5)
            if q * 91 % 1 < 0.55:
                e = s - largo / 2 + 0.10
                o.prisma("tumbas@grande", rect(e - 0.06, e + 0.08, t - 0.38, t + 0.38), y + h, y + h + 0.62, color, "revoco")
                cruz(o, "tumbas@grande", e, t, y + h + 0.6, 0.62)
            if q * 53 % 1 < 0.35:
                ramo(o, s - 0.5, t + 0.12, y + h + 0.07, 0.17, q)


def capilla(o, s, t, suelo, mira):
    """Un panteón pequeño: cuatro paredes, frontón, puerta de hierro y cruz."""
    y = suelo(s, t)
    g = rect(s - 1.15, s + 1.15, t - 1.25, t + 1.25)
    alto = 2.5 + 0.5 * dado(s, t)
    color = (CAL, (0.86, 0.80, 0.70), (0.80, 0.78, 0.74))[int(dado(t, s) * 2.99)]
    for w in paredes(o, g):
        huecos = [w.puerta(0.0, y + 0.18, y + 1.95, 0.85, "medio", 0.18, (0.16, 0.18, 0.17), False)] if w.n[0] * mira > 0.5 else []
        w.muro("capillas", y - 0.6, y + alto, huecos, color, "revoco")
        w.bloque("capillas", -w.largo / 2, w.largo / 2, y - 0.6, y + 0.16, 0.08, CLARO)
    o.cornisa("capillas", g, y + alto, [(0.08, 0.10), (0.14, 0.08)], CLARO)
    o.dos_aguas("capillas", s - 1.25, s + 1.25, t - 1.35, t + 1.35, y + alto + 0.15, y + alto + 0.75, vuelo=0.05, testero="revoco", color_testero=color, color=(0.72, 0.70, 0.66), tejas=False)
    cruz(o, "capillas@grande", s + mira * 1.2, t, y + alto + 0.85, 0.8)
    o.choca(s - 1.15, s + 1.15, t - 1.25, t + 1.25, y + alto + 0.4, y - 0.5)
