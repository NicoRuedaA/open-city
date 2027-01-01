"""El polideportivo de Sant Joan: el pabellón de las placas solares, la pista de tenis, las dos de pádel y la de cemento.

Medido sobre la foto aérea del IGN: las plantas, las pistas y las placas; lo alto del pabellón, con el láser. A ojo: las
paredes y las vallas. Sin letreros.
`s` baja de la carretera al pinar; `t`, de la escuela a las pistas de pádel. El centro, el de la pista de tenis.
"""
import math

import numpy as np
from shapely.geometry import Polygon

import planta
from deporte import ALZA, canasta, foco, marco, paredes_de_padel, pista, raya, valla
from obra import Obra, manto, paredes

VERDE, VERDE_FONDO = (0.16, 0.34, 0.20), (0.13, 0.27, 0.16)
CEMENTO = (0.76, 0.68, 0.60)
GRIS = (0.60, 0.59, 0.56)
CLARO = (0.90, 0.85, 0.76)
CHAPA = (0.78, 0.79, 0.78)


def en(i, j):
    """De un punto de la foto aérea (cinco por metro, desde (−440, 366)) a los ejes de la pista."""
    (x, z), q = planta.sitio("esports")[0], math.radians(planta.sitio("esports")[1])
    x, z = -440 + i / 5 - x, 366 + j / 5 - z
    return x * math.cos(q) + z * math.sin(q), -x * math.sin(q) + z * math.cos(q)


def zona(*puntos):
    return Polygon([en(*p) for p in puntos])


def pabellon(o, suelo):
    v = [np.array(en(*p)) for p in ((572, 803), (700, 985), (592, 1060), (465, 878))]
    g = Polygon(v)
    y0, y1 = min(suelo(*p) for p in v), max(suelo(*p) for p in v)
    alero, cumbre = y1 + ALTO, y1 + ALTO + 1.5
    for w in paredes(o, g):
        m = w.largo / 2
        largo = w.largo > 35
        huecos = [w.ventana(u, y1 + ALTO - 1.9, y1 + ALTO - 0.8, 3.6, 0.2) for u in np.arange(-m + 4, m - 3, 5.4)] if largo else [w.ventana(0, y1 + 0.05, y1 + 2.6, 2.8, 0.25, marco=(0.20, 0.22, 0.24))]
        perfil = [(-m, y0 - 1), (m, y0 - 1), (m, alero), (-m, alero)] if largo else [(-m, y0 - 1), (m, y0 - 1), (m, alero), (0, cumbre), (-m, alero)]
        w.muro("naves", 0, 0, huecos, CLARO, "revoco", perfil=perfil)
        w.bloque("naves", -m, m, y0 - 1, y1 + 0.9, 0.04, (0.66, 0.62, 0.55), "hormigon")
    a, b, c, d = v
    e, f = (a + d) / 2, (b + c) / 2
    for p, q, r, s in ((a, b, f, e), (c, d, e, f)):
        n = (p + q) / 2 - (r + s) / 2
        n = n / np.hypot(*n)
        o.cara("cubiertas", "pintura", [(*(p + n * 0.3), alero + 0.05), (*(q + n * 0.3), alero + 0.05), (*r, cumbre + 0.05), (*s, cumbre + 0.05)], (*n, 6), CHAPA)
        o.barra("cubiertas", "pintura", (*(p + n * 0.34), alero), (*(q + n * 0.34), alero), 0.12, (0.60, 0.61, 0.61), 0.26)
        # Dos filas de placas en cada agua, partidas en paneles.
        for i in (0.18, 0.60):
            for k in range(20):
                x0, x1 = 0.07 + k * 0.0435, 0.07 + (k + 0.93) * 0.0435
                en_ = lambda x, h: (*((p + (q - p) * x) * (1 - h) + (s + (r - s) * x) * h), alero + 0.20 + (cumbre - alero) * h)  # noqa: B023, E731
                o.cara("placas", "vidrio", [en_(x0, i), en_(x1, i), en_(x1, i + 0.27), en_(x0, i + 0.27)], (*n, 6), (0.045, 0.06, 0.11))
    o.choca_planta(g, alero + 0.6, y0 - 1, 3.0)
    # Los vestuarios, bajos y de terrado, a poniente.
    g = zona((385, 958), (470, 905), (492, 942), (408, 998))
    y0, y1 = min(suelo(*p) for p in g.exterior.coords), max(suelo(*p) for p in g.exterior.coords)
    for w in paredes(o, g):
        m = w.largo / 2
        huecos = [w.ventana(u, y1 + 1.7, y1 + 2.3, 1.1, 0.2) if k % 2 else w.puerta(u, y1 + 0.05, y1 + 2.1, 0.95, "recto", 0.2, (0.22, 0.30, 0.26), False) for k, u in enumerate(np.arange(-m + 1.8, m - 1, 2.7))] if w.largo > 12 else []
        w.muro("naves", y0 - 1, y1 + 3.3, huecos, CLARO, "revoco")
        w._reves("naves", -m, m, y1 + 2.95, y1 + 3.3, -0.2, CLARO, "revoco")
        w.bloque("naves", -m, m, y1 + 3.2, y1 + 3.3, 0.04, CHAPA, "pintura", desde=-0.24)
    o.tapa("cubiertas", "hormigon", g, y1 + 2.95, (0.72, 0.54, 0.42))
    o.choca_planta(g, y1 + 3.3, y0 - 1, 3.0)


ALTO = 7.2


def modelo():
    o = Obra(1.2)
    suelo = planta.suelo("esports")
    manto(o, "suelos", "hormigon", zona((612, 797), (690, 748), (792, 885), (722, 942)), suelo, ALZA, VERDE_FONDO, 3.0, 0.1)
    pista(o, suelo, [(-12.4, -5.9), (12.4, -5.9), (12.4, 5.9), (-12.4, 5.9)], VERDE, None)
    c = zona((680, 690), (762, 645), (866, 800), (790, 856))
    manto(o, "suelos", "hormigon", c, suelo, ALZA, CEMENTO, 3.0, 0.1)
    m = np.array(c.centroid.coords[0])
    raya(o, suelo, [tuple(m + p) for p in marco(-14.0, 14.0, -7.5, 7.5)], 0.08)
    raya(o, suelo, [tuple(m + p) for p in ((0, -7.5), (0, 7.5))], 0.08)
    raya(o, suelo, [tuple(m + (1.8 * math.cos(q), 1.8 * math.sin(q))) for q in np.linspace(0, 2 * math.pi, 21)], 0.08)
    for q in (-1, 1):
        canasta(o, suelo, m[0] + q * 14.6, m[1], tuple(m))
    manto(o, "suelos", "hormigon", zona((392, 1026), (498, 972), (562, 1060), (462, 1126)), suelo, ALZA, GRIS, 3.0, 0.1)
    for v, color in (((505, 1032), VERDE), ((447, 1064), (0.30, 0.42, 0.28))):
        s, t = en(*v)
        s0, s1, t0, t1 = pista(o, suelo, [(s - 9.8, t - 4.7), (s + 9.8, t - 4.7), (s + 9.8, t + 4.7), (s - 9.8, t + 4.7)], color, None, False)
        paredes_de_padel(o, suelo, s0, s1, t0, t1)
    # La explanada de delante del pabellón, hasta la carretera.
    manto(o, "suelos", "hormigon", zona((560, 770), (668, 700), (690, 746), (612, 795), (572, 800), (462, 876), (380, 950), (358, 970), (345, 945), (440, 868)), suelo, ALZA - 0.01, GRIS, 3.0, 0.1)
    for v in (((612, 797), (690, 748), (792, 885), (722, 942), (612, 797)), ((680, 690), (762, 645), (866, 800), (790, 856), (680, 690))):
        p = [en(*q) for q in v]
        valla(o, p, suelo, 3.0, 3.0, (0.18, 0.25, 0.19))
    for i, j, q in ((690, 748, 1), (722, 942, -1), (762, 645, 1), (790, 856, -1)):
        foco(o, suelo, *en(i, j), q, 9.0)
    pabellon(o, suelo)
    return o
