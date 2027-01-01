"""Dos rincones del pueblo: las escaleras del carrer de la Penya y la creu de la plaça des Pou des Dau.

Las escaleras. Medido: el hueco entre las dos casas (Catastro) y el desnivel (relieve del IGN). Visto en una foto: los cuatro
tramos en zigzag, los descansillos, los muros revocados, la albardilla de arenisca y las barandillas. A ojo: los peldaños.
La creu. Medido: la placeta y sus muros (foto aérea). Visto en una foto: el fuste, el capitel, los brazos y el banco.
"""
import math

import numpy as np
from shapely.geometry import Polygon

import planta
from calle import NEGRO, farol_de_pared
from obra import Obra, Pared, cipres, poligono, rect
from piedra import pena

OCRE = (0.70, 0.52, 0.38)
ARENISCA = (0.90, 0.76, 0.62)
PELDANO = (0.88, 0.82, 0.74)
ROCA = (0.93, 0.82, 0.68)
MEDIO = 2.37
CERO = 156.7


def baranda(o, a, b, alto=0.62, paso=0.24, que="barandas"):
    """Pasamanos de hierro sobre la albardilla, de `a` a `b` (s, t, y)."""
    a, b = np.array(a, float), np.array(b, float)
    z = np.array([0, 0, alto])
    o.barra(f"{que}@grande", "hierro", a + z, b + z, 0.045, NEGRO)
    o.barra(f"{que}@grande", "hierro", a + (0, 0, 0.07), b + (0, 0, 0.07), 0.025, NEGRO)
    n = max(1, round(np.hypot(*(b - a)[:2]) / paso))
    for k in range(n + 1):
        p = a + (b - a) * k / n
        o.barra(f"{que}@grande", "hierro", p, p + z, 0.035 if k in (0, n) else 0.018, NEGRO)


def penya():
    """`s`, cuesta arriba; `t`, a la derecha del que sube. Cuatro tramos de lado a lado, cada uno detrás y encima del otro."""
    o = Obra(2.2, alza=CERO - planta.relieve().alto(*planta.sitio("penya")[0]))
    fondo, sube, n = 1.75, 1.8, 10
    s0 = -3.5
    # Por dónde empieza y acaba cada tramo, de lado a lado.
    tramos = [(-1.15, 1.35), (1.05, -1.05), (-0.95, 1.15), (0.95, -1.05)]
    for k, (t0, t1) in enumerate(tramos):
        a, y0 = s0 + fondo * k, sube * k
        d = 1 if t1 > t0 else -1
        paso = abs(t1 - t0) / n
        dentro = a + 0.26
        pie = -0.8 if k == 0 else y0 - 2.0
        for i in range(n):
            u0, u1 = sorted((t0 + d * paso * i, t0 + d * paso * (i + 1)))
            y = y0 + sube * (i + 1) / n
            # Cada peldaño, un macizo hasta abajo: se ven su huella y su contrahuella.
            o.tapa("escalera", "losa_clara", rect(dentro, a + fondo, u0, u1), y, PELDANO)
            q = t0 + d * paso * i
            o.cara("escalera", "piedra_mares", [(dentro, q, y - sube / n), (a + fondo, q, y - sube / n), (a + fondo, q, y), (dentro, q, y)], (0, -d, 0), np.array(PELDANO) * 0.85)
            o.choca(dentro, a + fondo, u0, u1, y, pie)
        # El descansillo del final y el del principio, hasta la pared.
        fin = rect(dentro, a + fondo * (2 if k < 3 else 1), *sorted((t1, d * MEDIO)))
        if k < 3:
            o.tapa("escalera", "losa_clara", fin, y0 + sube, PELDANO)
            o.choca(fin.bounds[0], fin.bounds[2], fin.bounds[1], fin.bounds[3], y0 + sube, pie)
        else:
            o.tapa("escalera", "losa_clara", rect(dentro, a + fondo + 0.3, *sorted((t1, d * MEDIO))), y0 + sube, PELDANO)
            o.choca(dentro, a + fondo + 0.3, *sorted((t1, d * MEDIO)), y0 + sube, pie)
        if k == 0:
            arranque = rect(a - 0.55, a + fondo, -MEDIO, t0)
            o.prisma("escalera", arranque, -0.5, 0.17, PELDANO, "losa_clara")
            o.choca(a - 0.55, a + fondo, -MEDIO, t0, 0.17, -0.5)
        # El muro de delante, que sube con el tramo, con su albardilla de arenisca y su barandilla.
        lineas = [(t0, y0 + 0.42), (t1, y0 + sube + 0.42), (d * MEDIO, y0 + sube + 0.42)]
        w = Pared(o, (a, -MEDIO), (a, MEDIO), (10, 0))
        perfil = [(w.de(a, t0), pie), *[(w.de(a, t), y) for t, y in lineas], (w.de(a, d * MEDIO), pie)]
        w.muro("muros", 0, 0, (), OCRE, "revoco", perfil=perfil)
        # Por el lado abierto se ve su canto.
        o.cara("muros", "piedra_mares", [(a, t0, pie), (a + 0.26, t0, pie), (a + 0.26, t0, y0 + 0.42), (a, t0, y0 + 0.42)], (0, -d, 0), np.array(ARENISCA) * 0.8)
        for (p, y), (q, z) in zip(lineas[:-1], lineas[1:]):
            u, v = w.de(a, p), w.de(a, q)
            w.placa("muros", "piedra_mares", [(u, y - 0.30), (v, z - 0.30), (v, z + 0.02), (u, y + 0.02)], 0.0, 0.035, ARENISCA)
            o.cara("muros", "piedra_mares", [(a - 0.035, p, y + 0.02), (a - 0.035, q, z + 0.02), (a + 0.27, q, z + 0.02), (a + 0.27, p, y + 0.02)], (0, 0, 1), np.array(ARENISCA) * 0.82)
            o.cara("muros", "revoco", [(a + 0.26, p, y - 0.6), (a + 0.26, q, z - 0.6), (a + 0.26, q, z), (a + 0.26, p, y)], (1, 0, 0), OCRE)
            baranda(o, (a + 0.10, p, y + 0.02), (a + 0.10, q, z + 0.02))
            m = max(1, round(abs(q - p) / 0.8))
            for i in range(m):
                e0, e1 = sorted((p + (q - p) * i / m, p + (q - p) * (i + 1) / m))
                h = max(y + (z - y) * i / m, y + (z - y) * (i + 1) / m)
                o.choca(a, a + 0.22, e0, e1, h + 0.62, h - 2.2)
        for t, y in lineas[1:2]:
            u = w.de(a, t)
            w.bloque("muros", u - 0.18, u + 0.18, y - 0.75, y + 0.03, 0.06, ARENISCA)
    # Arriba, donde acaba la calle: el muro que la sujeta, un paño de losas y la barandilla.
    llega = tramos[-1][1]
    alto = sube * 4
    o.tapa("escalera", "losa_clara", rect(3.5, 6.0, -MEDIO, MEDIO), alto, PELDANO)
    o.choca(3.5, 6.0, -MEDIO, MEDIO, alto, 3.0)
    Pared(o, (3.5, -MEDIO), (3.5, MEDIO), (9, 0)).muro("muros", 3.0, alto, (), OCRE, "revoco")
    baranda(o, (3.62, llega, alto), (3.62, MEDIO, alto), 0.95)
    o.choca(3.55, 3.70, llega, MEDIO, alto + 0.95, alto)
    # A los lados, la roca en la que se apoyan las dos casas.
    for lado in (-1, 1):
        linea = [(-5.0, lado * (MEDIO + 0.05)), (3.6, lado * (MEDIO + 0.05))]
        sube_ = lambda s, t: float(np.interp(s, [-5.0, -3.5, 3.6], [1.6, 2.4, 7.7]))  # noqa: E731
        pena(o, "roca", linea if lado < 0 else linea[::-1], lambda s, t: -0.4, sube_, ROCA, 0.16, semilla=4 + lado)
    w = Pared(o, (-0.6, MEDIO), (2.6, MEDIO), (1, 9))
    farol_de_pared(w, 0.0, 7.6)
    return o


def creu():
    """En ejes del juego, desde el pie de la creu. El muro bajo de delante hace de banco; detrás, las tapias rosadas."""
    o = Obra(1.6)
    suelo = planta.suelo("creu")
    alto = 0.55
    terraza = Polygon([(-0.4, -4.75), (11.0, -3.45), (6.6, -1.2), (1.0, 4.9), (-3.3, 0.7), (-1.6, -1.6)])
    base = suelo(0, 0)
    o.tapa("placeta", "hormigon", terraza, base + alto, (0.62, 0.55, 0.45))
    o.choca_planta(terraza, base + alto, base - 0.8)
    a, b = np.array([-0.4, -4.75]), np.array([11.0, -3.45])
    w = Pared(o, a, b, (2, 0))
    bajo = min(suelo(*a), suelo(*b))
    # Abajo, piedra encalada que sale y hace de asiento; encima, el pretil con su losa.
    w.bloque("placeta", -w.largo / 2, w.largo / 2, bajo - 0.6, base + 0.42, 0.42, (0.95, 0.93, 0.90), "piedra_tosca")
    w.o.prisma("placeta", Polygon([w.p(-w.largo / 2, 0, 0)[:2], w.p(w.largo / 2, 0, 0)[:2], w.p(w.largo / 2, 0, -0.32)[:2], w.p(-w.largo / 2, 0, -0.32)[:2]]), base - 0.5, base + 0.98, (0.74, 0.66, 0.60), "revoco", color_tapa=(0.62, 0.60, 0.57))
    q = -math.degrees(math.atan2(*(b - a)[::-1]))
    m = (a + b) / 2
    o.choca(m[0] - w.largo / 2, m[0] + w.largo / 2, m[1] - 0.45, m[1] + 0.3, base + 0.98, bajo - 0.6, q)
    # El costado de la entrada, con sus dos peldaños.
    lado = Pared(o, (-0.4, -4.75), (-1.6, -1.6), (4, -1))
    lado.muro("placeta", base - 0.8, base + alto, (), (0.74, 0.66, 0.60), "revoco")
    o.prisma("placeta", Polygon([(-1.9, -1.9), (-2.9, -0.2), (-3.5, -0.6), (-2.4, -2.3)]), base - 0.5, base + 0.28, PELDANO)
    o.choca(-3.3, -1.9, -2.1, -0.4, base + 0.28, base - 0.5)
    # Las tapias de detrás, a escalones.
    rosa = (0.86, 0.68, 0.58)
    for p, r, h, color, material in (((-3.4, 0.8), (1.0, 5.1), 2.1, (0.88, 0.78, 0.64), "piedra_tosca"), ((1.0, 5.1), (4.0, 1.8), 2.45, rosa, "revoco"), ((4.0, 1.8), (6.7, -1.1), 2.15, rosa, "revoco"), ((6.7, -1.1), (11.1, -3.2), 1.85, rosa, "revoco")):
        p, r = np.array(p), np.array(r)
        d = (r - p) / np.hypot(*(r - p))
        e = np.array([-d[1], d[0]]) * 0.18
        o.prisma("tapias", Polygon([p - e, r - e, r + e, p + e]), base - 0.8, base + alto + h, color, material, color_tapa=(0.60, 0.52, 0.46))
        c, l = (p + r) / 2, np.hypot(*(r - p)) / 2
        o.choca(c[0] - l, c[0] + l, c[1] - 0.2, c[1] + 0.2, base + alto + h, base - 0.8, -math.degrees(math.atan2(d[1], d[0])))
    # La creu: peana cuadrada, fuste de ocho lados, capitel labrado y los brazos acabados en bola.
    gris, musgo, y0 = (0.90, 0.87, 0.82), (0.84, 0.76, 0.56), base + alto
    o.prisma("creu", rect(-0.52, 0.52, -0.52, 0.52), y0 - 0.2, y0 + 0.16, musgo)
    o.prisma("creu", rect(-0.24, 0.24, -0.24, 0.24), y0 + 0.16, y0 + 0.30, gris)
    o.tronco("creu", poligono(0, 0, 0.15, 8), poligono(0, 0, 0.12, 8), y0 + 0.30, y0 + 2.62, gris)
    o.torno("creu", "piedra_mares", (0, 0), [(0.12, y0 + 2.60), (0.17, y0 + 2.66), (0.13, y0 + 2.72), (0.15, y0 + 2.80), (0.24, y0 + 3.02), (0.25, y0 + 3.10), (0.14, y0 + 3.12), (0.10, y0 + 3.18)], musgo, 8)
    for a_, b_, g_ in (((0, 0, 3.10), (0, 0, 4.18), 0.11), ((-0.40, 0.09, 3.84), (0.40, -0.09, 3.84), 0.10)):
        o.barra("creu", "piedra_mares", (a_[0], a_[1], y0 + a_[2]), (b_[0], b_[1], y0 + b_[2]), g_, musgo)
    for s, t, h in ((-0.42, 0.095, 3.84), (0.42, -0.095, 3.84), (0, 0, 4.20)):
        o.torno("creu", "piedra_mares", (s, t), [(0.0, y0 + h - 0.12), (0.10, y0 + h - 0.06), (0.12, y0 + h), (0.10, y0 + h + 0.06), (0.0, y0 + h + 0.12)], musgo, 10)
    # El crucificado, apenas un bulto gastado.
    o.barra("creu@grande", "piedra_mares", (0.02, -0.10, y0 + 3.36), (0.02, -0.10, y0 + 3.86), 0.10, gris)
    o.barra("creu@mediano", "piedra_mares", (-0.28, 0.0, y0 + 3.90), (0.28, -0.16, y0 + 3.90), 0.05, gris)
    o.choca(-0.4, 0.4, -0.4, 0.4, y0 + 3, y0 - 0.2)
    for s, t, h in ((-1.9, 1.3, 4.6), (2.3, 1.7, 4.2)):
        cipres(o, s, t, h, y0)
    # La jardinera, un cuenco grande sobre tres bolas.
    s, t = 3.4, -7.0
    y1 = suelo(s, t)
    o.torno("jardinera", "pintura", (s, t), [(0.30, y1 + 0.14), (0.62, y1 + 0.30), (0.92, y1 + 0.60), (1.00, y1 + 0.66), (0.90, y1 + 0.66), (0.0, y1 + 0.60)], (0.06, 0.06, 0.065), 24)
    for k in range(3):
        c = (s + 0.36 * math.cos(k * 2.1), t + 0.36 * math.sin(k * 2.1))
        o.torno("jardinera@mediano", "pintura", c, [(0.0, y1), (0.10, y1 + 0.06), (0.10, y1 + 0.14), (0.0, y1 + 0.20)], (0.06, 0.06, 0.065), 8)
    o.choca(s - 0.8, s + 0.8, t - 0.8, t + 0.8, y1 + 0.7, y1)
    return o
