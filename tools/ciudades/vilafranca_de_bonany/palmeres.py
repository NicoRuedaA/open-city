"""La plaza de las palmeras y el edificio naranja de la esquina.

Medido: la planta (Catastro), lo alto del alero y de la torre (láser del IGN) y, sobre la foto aérea, la fuente en redondo, la
pérgola, el arriate y las palmeras. Visto en una foto: todo el dibujo de la fachada del norte. A ojo: la fachada de la calle
de levante y las traseras. Sin letreros.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

import planta
from calle import banco, farol, hojas, persiana
from obra import CIMIENTO, OSCURO, VIDRIO, Obra, Pared, arco, manto, paredes, rect

NARANJA = (0.86, 0.56, 0.33)
PIEDRA = (0.95, 0.87, 0.74)
PARDO = (0.13, 0.085, 0.07)
CORTEN = (0.27, 0.13, 0.09)
LOSA = (0.90, 0.84, 0.74)
A, B, C, D = (-11.27, -6.26), (2.63, -8.6), (5.8, -6.9), (11.68, 5.75)
FONDO = [(7.45, 7.52), (1.57, 9.96), (-1.23, 4.93), (-8.2, 6.04)]
ALERO, CUMBRE, AZOTEA = 12.75, 14.1, 11.9
FUENTE = np.array([-13.9, -41.2])


def edificio():
    o = Obra(0.7)
    g = Polygon([A, B, C, D, *FONDO])
    centro = np.array(g.centroid.coords[0])
    calle = []
    for a, b in ((A, B), (B, C), (C, D)):
        calle.append(fachada(o, Pared(o, a, b, centro)))
    v = [D, *FONDO, A]
    for a, b in zip(v[:-1], v[1:]):
        w = Pared(o, a, b, centro)
        n = int(w.largo // 3.4)
        huecos = [persiana(w, (k - (n - 1) / 2) * 3.2, y, y + 1.2, 0.95, PARDO, marco=PIEDRA) for k in range(n) for y in (1.1, 4.6, 7.9)] if w.n[1] > 0.5 and w.largo > 5 else []
        w.muro("muros", CIMIENTO, AZOTEA + 0.9, huecos, NARANJA, "revoco")
        w._reves("muros", -w.largo / 2, w.largo / 2, AZOTEA, AZOTEA + 0.9, -0.2, NARANJA, "revoco")
        w.bloque("muros", -w.largo / 2, w.largo / 2, AZOTEA + 0.82, AZOTEA + 0.9, 0.03, PIEDRA, desde=-0.23)
    o.tapa("muros", "hormigon", g, AZOTEA, (0.66, 0.35, 0.27))
    o.choca_planta(g, 13.0, -1.5)
    # El tejado, de un solo faldón hacia cada calle, con sus canes de madera.
    fuera = [_sale(p, q, r, 0.95) for p, q, r in ((None, A, B), (A, B, C), (B, C, D), (C, D, None))]
    dentro = [(-10.2, -1.95), (0.9, -3.9), (2.6, -2.9), (7.45, 7.52)]
    for k in range(3):
        p, q, r, s = fuera[k], fuera[k + 1], dentro[k + 1], dentro[k]
        n = np.array([(q - p)[1], -(q - p)[0]]) / np.hypot(*(q - p))
        o.faldon("tejado", [(*p, ALERO), (*q, ALERO), (*r, CUMBRE), (*s, CUMBRE)])
        o.alero((*p, ALERO), (*q, ALERO), tuple(n))
        o.cara("canes", "tablas", [(*p, ALERO - 0.18), (*q, ALERO - 0.18), (*(q - n * 0.98), ALERO - 0.10), (*(p - n * 0.98), ALERO - 0.10)], (0, 0, -1), (0.42, 0.26, 0.16))
        largo = np.hypot(*(q - p))
        for f in np.arange(0.5, largo - 0.2, 1.05):
            c = p + (q - p) * f / largo
            o.barra("canes@grande", "tablas", (*(c + n * -0.12), ALERO - 0.30), (*(c - n * 1.0), ALERO - 0.24), 0.17, (0.33, 0.19, 0.12), 0.22)
        w = Pared(o, s, r, (s[0] - n[0] * -9, s[1] - n[1] * -9))
        w.muro("muros", AZOTEA, CUMBRE + 0.02, (), NARANJA, "revoco")
    # La torre de la esquina, con su óculo de cuatro lóbulos.
    t = Polygon([(0.97, -4.2), (5.0, -6.35), (7.0, -2.6), (2.7, -0.7)])
    alto = 16.1
    for w in paredes(o, t):
        h = shapely.union_all([shapely.Point(0.26 * math.cos(q), 14.85 + 0.26 * math.sin(q)).buffer(0.27, quad_segs=5) for q in np.arange(4) * math.pi / 2])
        w.muro("muros", AZOTEA, alto, (), NARANJA, "revoco")
        if w.n[1] < 0 or w.n[0] > 0.5:
            w.placa("muros@grande", "piedra_mares", h.buffer(0.22, quad_segs=3).difference(h), 0, 0.05, PIEDRA)
            w.panel("ventanas@grande", "vidrio", h, 0.012, (0.42, 0.28, 0.08))
    e = np.array(t.buffer(0.85, join_style="mitre").exterior.coords)[:4]
    c = np.append(e.mean(0), alto + 1.25)
    for i in range(4):
        p, q = e[i], e[(i + 1) % 4]
        n = (p + q) / 2 - c[:2]
        o.cara("tejado", "tejado", [(*p, alto + 0.12), (*q, alto + 0.12), tuple(c)], (*n, 4), (0.9, 1, 1))
        o.alero((*p, alto + 0.12), (*q, alto + 0.12), tuple(n / np.hypot(*n)))
        for f in np.arange(0.1, 0.95, 0.16):
            m = p + (q - p) * f
            o.barra("canes@grande", "tablas", (*m, alto - 0.05), (*(m - n / np.hypot(*n) * 0.85), alto - 0.02), 0.13, (0.33, 0.19, 0.12), 0.18)
    o.cara("canes", "tablas", [(*p, alto + 0.02) for p in e], (0, 0, -1), (0.42, 0.26, 0.16))
    o.choca_planta(t, 16.5, 12)
    return o


def _sale(p, q, r, d):
    """La esquina `q`, corrida `d` metros hacia fuera de los dos lados que se juntan en ella."""
    n = [np.array([(b[1] - a[1]), -(b[0] - a[0])]) / math.dist(a, b) for a, b in ((p, q), (q, r)) if a is not None and b is not None]
    q = np.array(q, float)
    if len(n) == 1:
        return q + n[0] * d
    return q + (n[0] + n[1]) * d / (1 + n[0] @ n[1])


def fachada(o, w):
    m = w.largo / 2
    huecos = []
    n = max(1, round(w.largo / 2.75))
    for k in range(n):
        u = -m + (k + 0.5) * w.largo / n
        balcon = k % 2 == 1
        for y in (4.75, 7.95):
            if balcon:
                huecos.append(persiana(w, u, y - 0.72, y + 1.45, 1.1, PARDO, marco=PIEDRA))
                _balcon(o, w, u, y - 0.74)
            else:
                huecos.append(persiana(w, u, y, y + 1.3, 1.35 if n > 1 else 1.0, PARDO, marco=PIEDRA))
        # El bajo: escaparates en arco rebajado, y un portal en el medio.
        portal = n > 2 and k == n // 2
        f = arco(u, 0.12 if portal else 0.75, 2.95, 1.35 if portal else min(2.1, w.largo / n - 0.6), "medio" if portal else "carpanel")
        w.panel("ventanas", "vidrio", f, -0.30, VIDRIO)
        huecos.append({"forma": f, "hondo": 0.32})
        w.aro("bajo", f, 0.30, 0.04, PIEDRA, pie=0.12)
    w.muro("muros", 3.45, ALERO - 0.05, [h for h in huecos if min(p[1] for p in h["forma"]) > 3.4], NARANJA, "revoco")
    w.muro("bajo", CIMIENTO, 3.45, [h for h in huecos if min(p[1] for p in h["forma"]) < 3.4], (0.97, 0.86, 0.72), "piedra_mares", sale=0.03)
    for y, alto, sale in ((3.38, 0.16, 0.14), (10.15, 0.16, 0.14), (12.15, 0.12, 0.08)):
        w.bloque("bajo", -m, m, y, y + alto, sale, PIEDRA)
    # La galería alta: ventanas chicas entre pilastras, de tres en tres.
    q = max(2, round(w.largo / 0.78))
    for k in range(q):
        u = -m + (k + 0.5) * w.largo / q
        w.bloque("bajo@grande", u - w.largo / q / 2 - 0.09, u - w.largo / q / 2 + 0.09, 10.31, 12.15, 0.06, PIEDRA)
        if k % 4 != 3:
            w.bloque("ventanas@grande", u - 0.25, u + 0.25, 10.55, 11.95, 0.02, (0.13, 0.09, 0.07), "pintura")
            w.panel("ventanas@grande", "vidrio", shapely.box(u - 0.19, 10.61, u + 0.19, 11.89), 0.025, VIDRIO)
    return w


def _balcon(o, w, u, y):
    w.bloque("balcones", u - 1.2, u + 1.2, y - 0.16, y, 0.75, PIEDRA)
    v = [w.p(u + a, 0, s)[:2] for a, s in ((-1.15, 0), (-1.15, 0.7), (1.15, 0.7), (1.15, 0))]
    for p, q in zip(v[:-1], v[1:]):
        p, q = np.array(p), np.array(q)
        for h in (0.08, 0.98):
            o.barra("balcones@grande", "hierro", (*p, y + h), (*q, y + h), 0.04, OSCURO)
        k = max(2, round(np.hypot(*(q - p)) / 0.13))
        for f in np.linspace(0, 1, k + 1):
            o.barra("balcones@mediano", "hierro", (*(p + (q - p) * f), y), (*(p + (q - p) * f), y + 0.98), 0.018, OSCURO)


def placa():
    """Lo que hay en la plaza: la fuente seca, en redondo; el arriate de la buganvilla, la pérgola y los faroles."""
    o = Obra(1.0)
    suelo = planta.suelo("palmeres")
    manto(o, "suelos", "losa_clara", Polygon([(-25.5, -46.0), (-21.5, -49.6), (-4.2, -50.0), (-3.0, -45.0), (-3.4, -39.6), (-6.8, -36.6), (-7.4, -29.6), (-14.6, -29.2), (-20.0, -36.0), (-22.2, -40.6)]), suelo, 0.10, LOSA, 1.5, 0.35)
    y = max(suelo(*(FUENTE + 4.2 * np.array([math.cos(q), math.sin(q)]))) for q in np.linspace(0, 6, 12)) + 0.10
    for a, b, r in ((128, 214, 3.9), (48, 122, 4.25), (-62, 12, 3.9)):
        g = shapely.LineString([FUENTE + r * np.array([math.cos(q), math.sin(q)]) for q in np.radians(np.linspace(a, b, 13))])
        for ancho, y0, y1, color in ((0.62, -0.5, 0.16, PIEDRA), (0.42, 0.16, 0.98, PIEDRA), (0.58, 0.98, 1.10, (0.90, 0.82, 0.70))):
            o.prisma("fuente", g.buffer(ancho / 2, cap_style="flat"), y + y0, y + y1, color)
        for c in (g.coords[0], g.coords[-1]):
            o.prisma("fuente", shapely.Point(c).buffer(0.36, quad_segs=2), y - 0.5, y + 1.18, PIEDRA)
            o.torno("fuente", "piedra_mares", c, [(0.40, y + 1.18), (0.40, y + 1.28), (0.16, y + 1.42), (0, y + 1.42)], PIEDRA, 8)
        o.choca_planta(g.buffer(0.3, cap_style="flat"), y + 1.1, y - 0.4, 0.8)
    # El arriate, con romero y la buganvilla que trepa a la pérgola.
    arriate = Polygon([(-16.9, -36.6), (-14.6, -36.6), (-12.4, -29.7), (-15.2, -29.7)])
    z = suelo(-15, -33) + 0.1
    o.prisma("fuente", arriate.difference(arriate.buffer(-0.22, join_style="mitre")), z - 0.6, z + 0.62, (1.0, 0.84, 0.62))
    o.tapa("suelos", "hormigon", arriate.buffer(-0.2), z + 0.5, (0.30, 0.22, 0.15))
    o.choca_planta(arriate, z + 0.6, z - 0.4, 1.0)
    r = np.random.default_rng(4)
    dentro = [p for p in ((-17 + 5 * r.random(), -36.6 + 7 * r.random()) for _ in range(260)) if arriate.buffer(-0.1).contains(shapely.Point(p))]
    hojas(o, "plantas@grande", [(*p, z + 0.65 + 0.45 * r.random()) for p in dentro], 3200, (0.16, 0.16, 0.14), 0.15, (0.13, 0.20, 0.08))
    mata = [(-13.7 + r.normal() * 1.0, -29.9 + r.normal() * 1.1, z + 2.35 + 0.35 * r.normal()) for _ in range(70)]
    hojas(o, "plantas@grande", mata, 2400, (0.30, 0.30, 0.22), 0.15, (0.16, 0.25, 0.08))
    hojas(o, "plantas@grande", mata, 2300, (0.36, 0.36, 0.26), 0.12, (0.62, 0.05, 0.22))
    for d in ((0.0, 0.0), (0.4, 0.7), (-0.5, 0.5)):
        o.barra("plantas@grande", "tablas", (-14.0, -30.6, z + 0.4), (-13.7 + d[0], -30.1 + d[1], z + 2.3), 0.07, (0.40, 0.32, 0.24))
    # La pérgola, de hierro oxidado sobre pies en uve.
    s0, s1, t0, t1 = -14.7, -7.9, -28.4, -23.9
    y = suelo(-11.3, -26) + 2.65
    for t in (t0 + 0.5, t1 - 0.5):
        o.barra("pergola", "pintura", (s0, t, y), (s1, t, y), 0.12, CORTEN, 0.18)
        for s in (s0 + 1.2, s1 - 1.2):
            for q in (-0.55, 0.55):
                o.barra("pergola", "pintura", (s, t, suelo(s, t) - 0.2), (s + q, t, y - 0.05), 0.13, CORTEN)
            o.choca(s - 0.15, s + 0.15, t - 0.15, t + 0.15, y, y - 3)
    for s in np.arange(s0, s1 + 0.01, 0.17):
        o.barra("pergola@grande", "pintura", (s, t0, y + 0.14), (s, t1, y + 0.14), 0.04, CORTEN, 0.10)
    banco(o, -11.4, -26.2, suelo(-11.4, -26.2), 0.0, 2.6)
    for s, t in ((-20.4, -38.4), (-5.0, -47.6), (-6.4, -31.0)):
        farol(o, s, t, suelo(s, t) + 0.1, 3.8)
    return o


# Alto y copa: las tres datileras y las dos washingtonias que se ven en la foto y en su sombra.
PALMERAS = ((-18.6, -47.0, 9.5, 1.5), (-12.3, -48.3, 8.2, 1.5), (-8.8, -38.6, 9.0, 1.5))
