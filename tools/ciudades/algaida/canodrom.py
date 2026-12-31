"""El óvalo abandonado de las afueras de Algaida: la pista de hormigón, la nave larga y las perreras.

Medido: el óvalo y las naves (Catastro y foto aérea) y sus alturas (láser del IGN). A ojo: el peralte de las curvas y las
fachadas de la nave. `s` va a lo largo del óvalo, de norte a sur; `t`, hacia la nave, al oeste.
"""
import math

import numpy as np
import shapely

import planta
from obra import CIMIENTO, OSCURO, Obra, Pared, paredes, rect

# El óvalo está girado 7,65° respecto al eje de su ficha del Catastro.
RUMBO = 70.15
EJE, RADIO, ANCHO = ((-33.7, -4.5), (33.9, -4.5)), 24.3, 6.2
HORMIGON = (0.60, 0.58, 0.54)
CHAPA = (0.62, 0.60, 0.57)


def pista(o, suelo):
    fuera = np.array(shapely.segmentize(shapely.LineString(EJE).buffer(RADIO, quad_segs=14).exterior, 3.0).coords)
    linea = shapely.LineString(EJE)
    for a, b in zip(fuera[:-1], fuera[1:]):
        cachos = []
        for p in (a, b):
            c = np.array(linea.interpolate(linea.project(shapely.Point(p))).coords[0])
            d = (c - p) / np.hypot(*(c - p))
            # En las curvas la pista se levanta por fuera; en las rectas, casi nada.
            curva = np.clip((abs(p[0] - 0.1) - 24) / 16, 0, 1)
            alto = 0.35 + 1.5 * (3 * curva**2 - 2 * curva**3)
            e = [(*(p + d * f * ANCHO), suelo(*(p + d * f * ANCHO)) + 0.08 + alto * (1 - f) ** 1.5) for f in (0, 0.33, 0.66, 1.0)]
            q = p - d * 0.3
            cachos.append((e, (*q, suelo(*q) - 0.6), (*q, e[0][2])))
        (e0, pie0, borde0), (e1, pie1, borde1) = cachos
        n = (a + b) / 2 - np.array(linea.interpolate(linea.project(shapely.Point((a + b) / 2))).coords[0])
        for i in range(3):
            o.cara("pista", "hormigon", [e0[i], e1[i], e1[i + 1], e0[i + 1]], (0, 0, 1), HORMIGON)
        o.cara("pista", "hormigon", [borde0, borde1, e1[0], e0[0]], (0, 0, 1), HORMIGON)
        o.cara("pista", "hormigon", [pie0, pie1, borde1, borde0], (*n, 0), HORMIGON)
        o.cara("pista", "hormigon", [e0[3], e1[3], np.subtract(e1[3], (0, 0, 0.4)), np.subtract(e0[3], (0, 0, 0.4))], (*-n, 0), HORMIGON)
        # La valla de tubo del borde.
        for h in (0.55, 1.05):
            o.barra("valla@grande", "hierro", np.add(borde0, (0, 0, h)), np.add(borde1, (0, 0, h)), 0.05, (0.46, 0.36, 0.30))
        o.barra("valla@grande", "hierro", borde0, np.add(borde0, (0, 0, 1.08)), 0.06, (0.46, 0.36, 0.30))
        m, d = (a + b) / 2, b - a
        l = np.hypot(*d) / 2
        r = m + n / np.hypot(*n) * -0.1
        o.choca(r[0] - l, r[0] + l, r[1] - 0.35, r[1] + 0.35, borde0[2], pie0[2], -math.degrees(math.atan2(d[1], d[0])))


def modelo():
    o = Obra(1.6)
    suelo = planta.suelo("canodrom", RUMBO)
    pista(o, suelo)
    # La nave: bloque visto, ventanas sin cristales y tejado de chapa.
    s0, s1, t0, t1 = -30.0, 38.0, 22.6, 34.4
    for w in paredes(o, rect(s0, s1, t0, t1)):
        huecos = []
        if abs(w.n[1]) > 0.5:
            n = 15
            for k in range(n):
                u = -w.largo / 2 + (k + 0.5) * w.largo / n
                for y0, y1, a in ((0.9, 2.3, 2.6), (3.6, 4.9, 2.6)) if k % 5 != 2 else ((0.1, 2.7, 2.4), (3.6, 4.9, 2.6)):
                    huecos.append({"forma": [(u - a / 2, y0), (u + a / 2, y0), (u + a / 2, y1), (u - a / 2, y1)], "hondo": 0.25, "fondo": "hueco", "color": OSCURO})
        w.muro("nave", CIMIENTO, 5.6, huecos, (0.80, 0.77, 0.71), "hormigon")
        for k in range(16):
            u = -w.largo / 2 + k * w.largo / 15
            if abs(w.n[1]) > 0.5:
                w.bloque("nave", max(u - 0.2, -w.largo / 2), min(u + 0.2, w.largo / 2), CIMIENTO, 5.6, 0.10, HORMIGON, "hormigon")
        w.bloque("nave", -w.largo / 2, w.largo / 2, 2.95, 3.2, 0.12, HORMIGON, "hormigon")
    o.dos_aguas("nave", s0, s1, t0, t1, 5.6, 7.0, testero="hormigon", color_testero=(0.80, 0.77, 0.71), color=(0.62, 0.66, 0.72), tejas=False, vuelo=0.4)
    o.choca(s0, s1, t0, t1, 6.4, -1)
    # Las perreras, al otro lado: tabiques bajos y medio tejado caído.
    for w in paredes(o, rect(-20.0, 14.0, -38.4, -30.6)):
        w.muro("perreras", CIMIENTO, 1.9, (), (0.82, 0.78, 0.72), "revoco")
        Pared(o, w.a - w.n * 0.2, w.b - w.n * 0.2, w.medio + w.n).muro("perreras", -0.4, 1.9, (), (0.82, 0.78, 0.72), "revoco")
    for s in np.arange(-17.2, 13, 2.8):
        o.prisma("perreras", rect(s - 0.08, s + 0.08, -38.2, -33.6), -0.6, 1.6, (0.84, 0.80, 0.74), "revoco")
    o.faldon("perreras", [(-20.3, -38.8, 1.95), (-2.0, -38.8, 1.95), (-2.0, -34.6, 2.35), (-20.3, -34.6, 2.35)], CHAPA)
    o.choca(-20.0, 14.0, -38.4, -30.6, 1.9, -1)
    return o
