"""El cementerio de Vilafranca: el recinto viejo, lleno de tumbas de losa, y las hileras de nichos de levante.

Medido sobre la foto aérea del IGN y con el láser: las tapias, la capilla, los paseos, el cuadro de ladrillo y los nichos. A
ojo: cada tumba, sin nombres, y las fachadas de la capilla.
`s` va del aparcamiento (-25) a los nichos nuevos (50); `t`, de la entrada (-42) al camino del sur (22).
"""
import numpy as np
from shapely.geometry import Polygon

import planta
from nichos import CLARO, bloque, capilla, cruz, dado, losas
from obra import Obra, casa, cipres, manto, rect, tapia

GRAVA = (0.66, 0.63, 0.57)
CUADRO = (0.55, 0.51, 0.45)
PIEDRA = (0.96, 0.91, 0.82)
REVOCO = (0.92, 0.86, 0.75)
LADRILLO = (0.52, 0.30, 0.20)
ALZA = 0.07
S, T = (-25.2, -13.2, 0.4, 12.8, 25.0), (-22.8, 2.4, 22.4)


def modelo():
    o = Obra(1.1)
    suelo = planta.suelo("cementeri")
    dentro = Polygon([(-24.8, -22.7), (3.5, -42.5), (49.5, -8.0), (49.5, 19.5), (24.6, 22.4), (-25.2, 22.4)])
    manto(o, "suelos", "hormigon", dentro, suelo, ALZA, GRAVA, 3.0)
    obra_ = rect(4.6, 11.4, 3.4, 17.6)
    capillas = []
    for i, (a, b) in enumerate(zip(S[:-1], S[1:])):
        for j, (c, d) in enumerate(zip(T[:-1], T[1:])):
            g = rect(a + (0.6 if i == 0 else 0.9), b - (0.6 if i == 3 else 0.9), c + 0.9, d - 0.9)
            quita = [obra_.buffer(0.9)]
            if j == 0 and i >= 2:
                quita.append(rect(-1.5, 25.0, -23.0, -14.6))
            if j == 0 and i == 1:
                quita.append(rect(-10.8, -4.4, -23.0, -18.6))
            manto(o, "suelos", "hormigon", g, suelo, ALZA + 0.04, CUADRO, 3.0, 0.06)
            for t in np.arange(c + 2.8, d - 2.4, 3.3):
                q = dado(t, a)
                p = (b - 2.2, float(t), -1)
                if q < 0.28 and not any(z.intersects(rect(p[0] - 1.3, p[0] + 1.3, t - 1.4, t + 1.4)) for z in quita):
                    capillas.append(p)
                    quita.append(rect(p[0] - 1.6, p[0] + 1.6, t - 1.7, t + 1.7))
            losas(o, g, suelo, quita, paso=(2.72, 1.5), largo=2.2, ancho=1.05, pasillo=99)
    for c in capillas:
        capilla(o, c[0], c[1], suelo, c[2])
    losas(o, Polygon([(-18, -29.5), (-3, -36.5), (-3, -25), (-18, -25)]), suelo, [rect(-19, -12.5, -38, -29.0), rect(-12.6, -8.5, -38, -32.5)], paso=(2.8, 1.6), pasillo=99)
    # El cuadro de ladrillo, con sus cipreses recortados y la cruz.
    y = max(suelo(s, t) for s in (4.6, 11.4) for t in (3.4, 17.6)) + 0.12
    o.prisma("cuadro", obra_.difference(obra_.buffer(-0.35, join_style="mitre")), y - 0.8, y + 0.30, PIEDRA)
    o.tapa("suelos", "hormigon", obra_.buffer(-0.33, join_style="mitre"), y, LADRILLO)
    for r, h in ((0.8, 0.3), (0.5, 0.7)):
        o.prisma("cuadro", rect(8 - r, 8 + r, 10.5 - r, 10.5 + r), y - 0.2, y + h, PIEDRA)
    cruz(o, "cuadro", 8.0, 10.5, y + 0.7, 3.2, a_lo_largo=True)
    o.choca(7.2, 8.8, 9.7, 11.3, y + 1.4, y - 0.3)
    for s in (5.5, 8.0, 10.5):
        for t in (4.4, 16.6):
            cipres(o, s, t, 2.6, y)
    # La capilla y la casa del guarda, a la entrada, y el portal.
    y = suelo(5, -19.5)
    casa(o, "capilla", -0.7, 10.6, -22.6, -16.4, y + 4.6, y + 5.9, [(2.2, 3.4, 0.8)], REVOCO, paso=3.6, suelo=y, puertas=[("s", 0.0, 2.9, 1.7, "medio"), ("n", 0.0, 2.9, 1.7, "medio")])
    cruz(o, "capilla", 5.0, -16.4, y + 5.9, 1.1, a_lo_largo=True)
    y = suelo(19, -19.5)
    casa(o, "capilla", 14.0, 24.6, -22.6, -16.6, y + 2.8, y + 4.0, [(1.0, 2.1, 0.9)], REVOCO, paso=3.4, suelo=y, puertas=[("s", 0.0, 2.3, 1.1, "recto")])
    y = suelo(69, 18)
    casa(o, "capilla", 57.5, 81.5, 15.6, 21.0, y + 2.9, y + 3.9, [(1.0, 2.1, 0.9)], REVOCO, paso=4.6, suelo=y, puertas=[("s", 0.4, 2.3, 2.2, "recto")])
    casa(o, "capilla", -10.2, -5.0, -22.8, -19.2, suelo(-7, -21) + 2.5, suelo(-7, -21) + 3.3, [], REVOCO, suelo=suelo(-7, -21), puertas=[("s", 0.0, 2.1, 1.0, "recto")])
    # Los nichos: cuatro hileras dobles, dos de ellas bajas, y las del fondo, con teja.
    for s0, s1, t0, t1, f, caras, teja in ((25.7, 28.3, -12.0, 17.4, 3, "e", False), (31.0, 33.7, -8.0, 17.4, 3, "eo", False), (34.8, 37.5, -8.0, 17.4, 3, "eo", False), (40.4, 43.0, -6.0, 17.4, 4, "o", False), (43.2, 46.4, -6.0, 5.2, 4, "e", True), (43.2, 46.4, 6.6, 17.4, 4, "e", True)):
        # A trozos, para que cada uno siga su cuesta.
        n = max(1, round((t1 - t0) / 5.9))
        for k in range(n):
            a, b = t0 + (t1 - t0) * k / n, t0 + (t1 - t0) * (k + 1) / n
            bloque(o, s0, s1, a, b, suelo, f, caras + ("n" if k == 0 else "") + ("s" if k == n - 1 else ""), teja)
    for k in range(4):
        bloque(o, 25.5 + 5.7 * k, 31.2 + 5.7 * k, 19.8, 22.0, suelo, 4, "n", False)
    # Las tapias.
    for linea, alto in (([(-25.3, -22.9), (-25.5, 22.7), (24.6, 22.7)], 2.3), ([(25.0, 22.7), (49.8, 20.6), (50.2, -5.4)], 2.4), ([(50.2, -5.4), (24.0, -25.4), (8.2, -38.6)], 2.3), ([(-25.3, -22.9), (-1.0, -40.4)], 1.0)):
        tapia(o, linea, suelo, alto, PIEDRA)
    for s, t in ((0.4, -41.3), (6.6, -40.0)):
        y = suelo(s, t)
        g = rect(s - 0.4, s + 0.4, t - 0.4, t + 0.4)
        o.prisma("portal", g, y - 0.9, y + 3.0, PIEDRA)
        o.cornisa("portal", g, y + 3.0, [(0.10, 0.10), (0.08, 0.14)], CLARO)
        cruz(o, "portal", s, t, y + 3.2, 0.9, a_lo_largo=True)
        o.choca(s - 0.4, s + 0.4, t - 0.4, t + 0.4, y + 3.2, y - 0.5)
    for s, t, h in ((-4.6, -29.0, 6.5), (5.8, -29.0, 7.0), (2.6, -34.4, 7.5), (33.6, -10.6, 7.0)):
        cipres(o, s, t, h, suelo(s, t))
    return o


# El seto rojizo de la entrada y el triangular de dentro, en los ejes del cementerio.
SETOS = (((-22.5, -25.8), (-1.6, -41.0), 1.6, 1.9, "green"), ((-5.6, -28.6), (2.4, -35.0), 0.7, 0.9, "dark"), ((2.4, -35.0), (6.0, -28.6), 0.7, 0.9, "dark"), ((6.0, -28.6), (-5.6, -28.6), 0.7, 0.9, "dark"))
