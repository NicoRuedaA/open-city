"""Les Cases de Sant Martí, la possessió grande al sur del pueblo.

Medido: la planta (Catastro), lo alto de cada cuerpo (láser del IGN) y, sobre la foto aérea, los tejados, los terrados y los
dos patios. A ojo: todas las fachadas, sacadas de las casas parecidas de la comarca; no hay fotos libres de cerca.

`s` va del corral de poniente (-58) a la casa de los señores (59); `t`, del campo del norte al camino.
"""
import numpy as np
from shapely.geometry import Polygon

import planta
from calle import persiana
from obra import CIMIENTO, Obra, Pared, arco, manto, paredes, rect

TOSCA = (1.03, 0.94, 0.80)
SILLAR = (1.00, 0.93, 0.80)
VERDE = (0.13, 0.22, 0.16)
PARDO = (0.27, 0.17, 0.11)
TERRADO = (0.80, 0.66, 0.54)
SENYORS = 1.6  # el suelo de la casa de los señores sobre el de la plaza


def nave(o, esquinas, alero, cumbre, color=TOSCA, material="piedra_tosca", huecos=None, pie=-3.2, vuelo=0.32, y=0.0):
    """Una casa de cuatro esquinas con su tejado; la cornisa, de sillar. `cumbre`, como en `dos_aguas_de`; `y`, lo que
    su suelo queda por encima del cero del modelo."""
    g = Polygon(esquinas)
    pie, alero, cumbre = pie + y, alero + y, tuple(c + y for c in cumbre) if isinstance(cumbre, tuple) else cumbre + y
    alto = min(cumbre) if isinstance(cumbre, tuple) else alero
    for w in paredes(o, g):
        w.muro("casas", pie, alto, huecos(w, y) if huecos else (), color, material)
        w.bloque("casas", -w.largo / 2, w.largo / 2, alto - 0.16, alto, 0.12, SILLAR)
    o.dos_aguas_de("tejado", esquinas, alto, cumbre, vuelo, material, color)
    o.choca_planta(g, alto + 0.5, pie)


def filas(alturas, paso=4.4, lados="nseo", postigo=VERDE, puertas=()):
    """Ventanas repartidas por los lados que se digan; en la planta baja, una puerta en el sitio de `puertas`."""
    def pone(w, y=0.0):
        lado = "n" if w.n[1] < -0.7 else "s" if w.n[1] > 0.7 else "e" if w.n[0] > 0.7 else "o"
        if lado not in lados or w.largo < 3.5:
            return []
        n = max(1, round((w.largo - 1.6) / paso))
        salen = []
        for k in range(n):
            u = -w.largo / 2 + 0.8 + (k + 0.5) * (w.largo - 1.6) / n
            for f, (y0, y1, a) in enumerate(alturas):
                y0, y1 = y0 + y, y1 + y
                if f == 0 and (lado, k) in puertas:
                    d = w.puerta(u, y0 - 1.05, y0 + 1.5, 1.5, "medio", 0.3, PARDO, clavos=False)
                    w.aro("casas", d["forma"], 0.32, 0.04, SILLAR, pie=y0 - 1.05)
                    salen.append(d)
                else:
                    salen.append(persiana(w, u, y0, y1, a, postigo, marco=SILLAR))
        return salen
    return pone


def terrado(o, g, y, color=TERRADO, pretil=0.7, pie=-3.2, huecos=None, suelo=0.0):
    pie, y = pie + suelo, y + suelo
    for w in paredes(o, g):
        w.muro("casas", pie, y + pretil, huecos(w, suelo) if huecos else (), TOSCA, "piedra_tosca")
        w._reves("casas", -w.largo / 2, w.largo / 2, y, y + pretil, -0.3, TOSCA, "piedra_tosca")
        w.bloque("casas", -w.largo / 2, w.largo / 2, y + pretil - 0.14, y + pretil, 0.05, SILLAR, desde=-0.32)
    o.tapa("casas", "hormigon", g, y, color)
    o.choca_planta(g, y + pretil, pie)


def modelo():
    o = Obra(1.15)
    suelo = planta.suelo("sant_marti")
    baja, alta, desvan = (1.2, 2.5, 1.0), (4.7, 6.2, 1.05), (8.6, 9.6, 0.8)
    # El corral de poniente: dos alas de una sola planta y el terrado rosado del norte.
    nave(o, [(-57.6, -13.3), (-58.1, 29.7), (-47.8, 28.0), (-47.5, -13.3)], 2.6, 4.4, huecos=filas([(0.8, 1.8, 0.8)], 6.5, "eo", PARDO, [("e", 1), ("e", 4)]), pie=-3, y=-1.3)
    nave(o, [(-51.5, -23.2), (-31.25, -23.3), (-31.25, -17.4), (-51.5, -17.4)], 4.6, 6.0, huecos=filas([(1.2, 2.3, 0.9)], 5, "neo", PARDO), y=-0.7)
    terrado(o, rect(-47.5, -31.25, -17.4, 0.8), 4.4, huecos=filas([(1.0, 2.2, 1.0)], 5, "s", PARDO, [("s", 1)]), suelo=-0.8)
    nave(o, [(-31.0, 1.0), (-31.6, 28.9), (-26.0, 28.8), (-23.6, 1.6)], 2.6, 3.8, huecos=filas([(0.8, 1.8, 0.8)], 7, "o", PARDO, [("o", 1)]), pie=-3, y=-1.3)
    nave(o, [(-23.3, 1.6), (-19.4, 1.9), (-15.7, 21.9), (-19.4, 22.6)], 2.7, 3.4, huecos=filas([(0.8, 1.8, 0.8)], 5, "e", PARDO, [("e", 1), ("e", 3)]), pie=-3, y=-1.1)
    # Los graneros del norte.
    nave(o, [(-28.5, -24.3), (-11.8, -24.3), (-11.8, -16.9), (-28.5, -16.9)], 3.6, 5.2, huecos=filas([(1.2, 2.2, 0.8)], 5.5, "no", PARDO), y=-0.5)
    nave(o, [(-20.8, -17.0), (1.5, -17.0), (1.5, -6.9), (-20.8, -6.9)], 4.6, 6.4, huecos=filas([(1.1, 2.2, 0.9)], 5.5, "seo", PARDO, [("s", 1), ("s", 3)]), y=-0.4)
    nave(o, [(-11.8, -19.8), (27.9, -19.8), (27.9, -14.6), (-11.8, -14.6)], 3.4, 4.6, huecos=filas([(1.2, 2.2, 0.8)], 7, "s", PARDO), y=-0.2)
    nave(o, [(26.5, -23.5), (39.3, -23.5), (39.3, -19.0), (26.5, -19.0)], 2.6, 3.4, y=-0.6)
    # El ala de la almazara y la de los amos, en dos plantas.
    dos = [baja, (4.6, 5.8, 0.95)]
    nave(o, [(8.6, -8.45), (27.2, -8.45), (27.0, 4.9), (8.6, 4.9)], 6.6, 8.8, huecos=filas(dos, 4.4, "nso"), y=1.0)
    nave(o, [(19.4, 4.4), (19.0, 24.8), (8.4, 25.5), (8.6, 4.4)], 6.4, 8.4, huecos=filas(dos, 4.4, "eso", VERDE, [("o", 1), ("e", 2)]), y=1.0)
    nave(o, [(29.0, 17.9), (29.2, 23.9), (18.9, 24.8), (19.1, 18.1)], 5.2, 6.4, huecos=filas([(1.4, 2.6, 0.95)], 4.6, "s"), y=1.0)
    # La casa de los señores: tres plantas alrededor del patio, y la torre en la esquina.
    tres = [baja, alta, desvan]
    terrado(o, rect(27.2, 36.6, -4.5, 4.0), 11.6, huecos=filas(tres, 4.4, "nso"), suelo=SENYORS)
    nave(o, [(36.6, -12.4), (58.8, -12.3), (59.0, 4.0), (36.6, 4.0)], 12.0, 14.4, huecos=filas(tres, 4.6, "nseo"), y=SENYORS)
    nave(o, [(28.9, 3.6), (48.2, 4.4), (48.2, 9.4), (28.9, 9.0)], 11.8, 13.0, huecos=filas(tres, 4.2, "s", VERDE, [("s", 1), ("s", 2)]), y=SENYORS)
    nave(o, [(59.0, 4.0), (59.1, 10.7), (48.0, 11.2), (48.0, 4.0)], 12.0, 13.6, huecos=filas(tres, 4.6, "eo"), y=SENYORS)
    nave(o, [(29.0, 16.6), (51.6, 15.6), (52.2, 22.0), (29.2, 23.9)], 9.2, 10.8, huecos=filas([baja, (5.0, 6.5, 1.05)], 4.4, "nso", VERDE, [("s", 2), ("n", 1)]), y=SENYORS)
    torre = Polygon([(51.4, 10.9), (59.1, 10.6), (59.25, 21.4), (52.2, 22.0)])
    terrado(o, torre, 14.0, pretil=0.9, huecos=filas([baja, alta, (8.6, 9.8, 0.9), (11.9, 12.9, 0.7)], 5.0, "seo"), suelo=SENYORS)
    for w in paredes(o, torre):
        w.bloque("casas", -w.largo / 2, w.largo / 2, 13.75 + SENYORS, 14.0 + SENYORS, 0.18, SILLAR)
        # Las almenas del pretil.
        for u in np.arange(-w.largo / 2 + 0.5, w.largo / 2 - 0.3, 1.5):
            w.bloque("casas", u - 0.35, u + 0.35, 14.9 + SENYORS, 15.5 + SENYORS, 0.05, SILLAR, desde=-0.32)
    # El portal cubierto que cierra la clastra por levante.
    w = Pared(o, (47.8, 9.4), (47.8, 15.8), (60, 12))
    f = arco(0, SENYORS + 0.1, SENYORS + 3.3, 2.6, "medio")
    w.muro("casas", CIMIENTO, SENYORS + 5.0, [{"forma": f, "hondo": 0.5}], TOSCA, "piedra_tosca")
    w.panel("casas", "hueco", f, -0.5, (0.07, 0.06, 0.05))
    w.aro("casas", f, 0.35, 0.05, SILLAR, pie=SENYORS + 0.1)
    terrado(o, rect(49.7, 59.0, -17.5, -12.3), 3.0, huecos=filas([(1.0, 2.0, 0.9)], 4.4, "ne"), suelo=0.7)
    # La clastra, el corral y la plaza de delante, de tierra; el aljibe del corral y el arriate con sus palmeras.
    for g, color in ((Polygon([(28.9, 9.0), (47.8, 9.4), (47.8, 15.8), (28.9, 16.6)]), (0.72, 0.65, 0.54)), (Polygon([(-19.3, -6.9), (8.6, -6.9), (8.4, 25.5), (-2, 28), (-15.4, 22)]), (0.70, 0.64, 0.54))):
        manto(o, "suelos", "hormigon", g, suelo, 0.06, color, 3.0)
    y = suelo(-39.5, 17.5)
    for r, h in ((2.5, 0.35), (1.9, 0.7), (1.0, 1.4)):
        o.prisma("aljibe", rect(-39.5 - r, -39.5 + r, 17.5 - r, 17.5 + r), y - 1, y + h, SILLAR)
    o.choca(-42, -37, 15, 20, y + 1.0, y - 1)
    arriate = rect(-9.8, -6.0, 2.2, 18.0)
    y = suelo(-8, 10)
    o.prisma("aljibe", arriate.difference(arriate.buffer(-0.3)), y - 1.2, y + 0.55, SILLAR)
    o.tapa("suelos", "hormigon", arriate.buffer(-0.3), y + 0.42, (0.42, 0.31, 0.22))
    o.choca_planta(arriate, y + 0.5, y - 1)
    y = suelo(7.3, 41.7)
    nave(o, [(5.85, 36.7), (8.85, 36.7), (8.95, 46.7), (5.95, 46.7)], 2.2, (2.3, 2.9), pie=-2, y=y)
    return o


PALMERAS = ((-8.0, 4.4, 6.5), (-7.8, 9.8, 7.2), (-8.1, 15.6, 5.8))
