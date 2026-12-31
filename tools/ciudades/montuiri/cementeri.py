"""El cementerio de Montuïri: el recinto viejo, el anejo de poniente, de tierra, y la parte nueva del sur.

Medido sobre la foto aérea del IGN: las tapias, las casas de la entrada, los paseos y las hileras. Visto en una foto: las
tumbas de losa con su cruz y las capillas pequeñas. A ojo: cada lápida, sin nombres.
`s` va del anejo de poniente a la tapia de levante; `t`, de la entrada al fondo.
"""
import numpy as np
from shapely.geometry import Polygon

import planta
from nichos import CAL, CLARO, cruz, dado, losas
from obra import Obra, casa, cipres, manto, paredes, rect, tapia

PASEO = (0.62, 0.61, 0.58)
CUADRO = (0.50, 0.47, 0.42)
TIERRA = (0.50, 0.41, 0.33)
PIEDRA = (0.96, 0.91, 0.82)
REVOCO = (0.93, 0.88, 0.78)
ALZA = 0.07
# Dónde caen los ejes de los paseos: a lo largo y de través.
LARGOS, CORTOS = (-4.0, 6.7, 17.0, 26.6), (-34.0, -9.0, 17.5, 43.0)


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


def modelo():
    o = Obra()
    suelo = planta.suelo("cementeri")
    viejo = Polygon([(-10.4, -36.4), (31.0, -35.6), (31.6, 45.6), (-9.4, 46.4)])
    manto(o, "suelos", "hormigon", viejo, suelo, ALZA, PASEO, 3.0)
    manto(o, "suelos", "hormigon", Polygon([(-41.6, -31.6), (-10.8, -36.4), (-9.8, 8.0), (-40.0, 8.4)]), suelo, ALZA, TIERRA, 3.0)
    manto(o, "suelos", "hormigon", Polygon([(-3.4, 46.9), (31.4, 46.0), (30.4, 77.0), (-2.8, 77.2)]), suelo, ALZA, TIERRA, 3.0)
    # Los cuadros de tumbas, entre paseo y paseo. Contra las tapias, una hilera sola.
    bordes = [-10.0, *LARGOS, 30.9]
    capillas = []
    for k, (a, b) in enumerate(zip(bordes[:-1], bordes[1:])):
        s0, s1 = a + (0.1 if k == 0 else 1.0), b - (0.2 if k == len(bordes) - 2 else 1.0)
        for t0, t1 in zip(CORTOS[:-1], CORTOS[1:]):
            cuadro = rect(s0, s1, t0 + 1.5, t1 - 1.5)
            manto(o, "suelos", "hormigon", cuadro, suelo, ALZA + 0.05, CUADRO, 3.0, 0.08)
            aqui = []
            for t in np.arange(t0 + 3.2, t1 - 3.2, 3.4):
                q = dado(t, s0)
                if q < (0.30 if k == len(bordes) - 2 else 0.12):
                    mira = 1 if q * 50 % 1 < 0.5 and k < len(bordes) - 2 else -1
                    aqui.append((s1 - 1.3 if mira > 0 else s0 + 1.3, float(t), mira))
            capillas += aqui
            ancho = s1 - s0
            filas = max(1, int((ancho + 0.55) // 2.85))
            losas(o, cuadro.buffer(0.02), suelo, [rect(s - 1.6, s + 1.6, t - 1.7, t + 1.7) for s, t, _ in aqui], paso=(ancho / filas, 1.5), largo=min(2.3, ancho / filas - 0.3), pasillo=9)
    for c in capillas:
        capilla(o, c[0], c[1], suelo, c[2])
    # El anejo: hileras sobre la tierra. La parte nueva: hileras con pasillos de losas entre ellas.
    losas(o, Polygon([(-38.5, -23.5), (-13.0, -26.5), (-12.0, 7.0), (-37.4, 7.4)]), suelo, paso=(4.9, 1.95), largo=2.1, ancho=0.95, a_lo_largo="t", pasillo=99)
    for t in np.arange(51.4, 76, 4.9):
        manto(o, "suelos", "hormigon", rect(-2.6, 30.0, t - 0.75, t + 0.75), suelo, ALZA + 0.04, PASEO, 3.0, 0.06)
    losas(o, rect(-2.0, 29.6, 47.4, 76.6), suelo, [rect(12.8, 14.6, 46, 78)], paso=(4.9, 1.75), largo=2.2, ancho=0.95, a_lo_largo="t", pasillo=99)
    manto(o, "suelos", "hormigon", rect(12.9, 14.5, 46.5, 77.0), suelo, ALZA + 0.05, PASEO, 3.0, 0.06)
    # Las tapias.
    for linea, alto, color in (
        ([(31.2, -43.6), (31.4, 0), (31.7, 46.0)], 2.5, PIEDRA), ([(24.4, -43.2), (31.2, -43.6)], 2.3, PIEDRA),
        ([(-10.5, -37.4), (-9.9, 8), (-9.4, 46.8)], 2.3, PIEDRA), ([(-9.4, 46.8), (-3.6, 46.8)], 2.3, PIEDRA), ([(-3.6, 46.8), (-3.0, 77.5), (30.8, 77.3), (31.7, 46.0)], 1.7, PIEDRA),
        ([(-10.7, -36.8), (-42.2, -32.0), (-40.3, 8.8), (-18.0, 8.6)], 1.9, REVOCO), ([(-13.6, 8.5), (-9.9, 8.4)], 1.9, REVOCO),
        ([(-1.6, 46.4), (12.2, 46.2)], 0.9, REVOCO), ([(15.2, 46.2), (30.8, 46.0)], 0.9, REVOCO),
    ):
        tapia(o, linea, suelo, alto, color, "piedra_mamposteria" if color is PIEDRA else "revoco")
    # Las dos casas de la entrada y el portal, con su verja.
    casa(o, "entrada", -1.5, 14.5, -42.4, -36.8, 3.5, 4.8, [(1.0, 2.2, 0.8)], REVOCO, paso=4.0, suelo=0.0, puertas=[("n", -0.4, 2.5, 1.3, "medio"), ("s", 0.3, 2.4, 1.2, "recto")])
    casa(o, "entrada", 14.7, 24.4, -42.2, -35.8, 4.1, 5.6, [(1.2, 2.4, 0.8)], REVOCO, paso=4.0, suelo=0.0, puertas=[("s", 0.0, 2.6, 1.4, "medio")], ciegos="o")
    cruz(o, "entrada", 14.7, -39.0, 5.5, 0.9, a_lo_largo=True)
    for s in (-8.4, -3.6):
        g = rect(s - 0.35, s + 0.35, -37.75, -37.05)
        y = suelo(s, -37.4)
        o.prisma("portal", g, y - 0.8, y + 3.1, PIEDRA)
        o.cornisa("portal", g, y + 3.1, [(0.10, 0.10), (0.08, 0.14)], CLARO)
        cruz(o, "portal", s, -37.4, y + 3.3, 0.8, a_lo_largo=True)
        o.choca(s - 0.35, s + 0.35, -37.75, -37.05, y + 3.2, y - 0.5)
    for a, b in (((-10.4, -37.4), (-8.6, -37.4)), ((-3.4, -37.4), (-1.6, -37.4))):
        tapia(o, [a, b], suelo, 2.3, PIEDRA)
    y = suelo(-6, -37.4)
    for s, lado in ((-8.0, 1), (-4.0, -1)):
        # Las dos hojas, abiertas hacia dentro.
        for k in range(12):
            a = (s, -37.1 + k * 0.165)
            o.barra("portal@grande", "hierro", (*a, y + 0.12), (*a, y + 2.2 + 0.25 * np.sin(k / 11 * np.pi)), 0.028, (0.10, 0.11, 0.10))
        for h in (0.2, 1.2, 2.1):
            o.barra("portal@grande", "hierro", (s, -37.1, y + h), (s, -35.25, y + h), 0.04, (0.10, 0.11, 0.10))
    # Una cruz grande donde se cortan los paseos del medio.
    s, t = 6.7, -9.0
    y = suelo(s, t) + ALZA
    for r, h in ((0.95, 0.22), (0.68, 0.44), (0.42, 0.95)):
        o.prisma("cruz", rect(s - r, s + r, t - r, t + r), y - 0.3, y + h, (0.95, 0.93, 0.88))
    cruz(o, "cruz", s, t, y + 0.95, 2.7, a_lo_largo=True)
    o.choca(s - 0.95, s + 0.95, t - 0.95, t + 0.95, y + 1, y - 0.5)
    for s, t, h in ((-9.0, -34.6, 8.5), (29.6, 44.4, 7.5), (-1.6, 76.0, 6.5), (-1.7, 66.0, 5.5), (-1.7, 57.0, 6.0), (5.9, 60.5, 3.4), (12.0, 66.5, 3.0)):
        cipres(o, s, t, h, suelo(s, t))
    return o
