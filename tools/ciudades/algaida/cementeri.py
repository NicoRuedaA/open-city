"""El cementerio de Algaida, con su ampliación.

Medido: el recinto (Catastro), los bloques de nichos y el edificio de la entrada (foto aérea y láser del IGN) y el relieve.
A ojo: las lápidas, las cruces y las fachadas, de las que no hay fotos a pie de calle con licencia para mirarlas.
`s` va del pinar de la entrada vieja, al oeste, a la ampliación; `t`, de la carretera al monte.
"""
import numpy as np
from shapely.geometry import Polygon

import planta
from nichos import bloque, cruz, losas
from obra import Obra, casa, cipres, cuatro_aguas, manto, rect, tapia

PIEDRA = (1.00, 0.96, 0.86)
REVOCO = (0.93, 0.87, 0.76)
CEMENTO = (0.47, 0.45, 0.41)
# Se ve porque `land_cover` pone grava debajo: el suelo de una parcela urbana va 15 cm más alto y lo taparía.
ALZA = 0.07
# Los sitios de las palmeras, que pone `monumentos.py`: (s, t, alto).
PALMERAS = [(-17, -11, 7.5), (-22.5, -3, 6.5), (-19, 1, 8), (-5, -14, 8.5), (3, -14, 7), (6.5, -6, 8), (-2, -5, 7.5), (-2, 3, 9), (7.5, 2, 7), (-8, 8, 8), (-16, 9, 7)]
MATAS = [(-10, -2), (-8, -3.4), (-11, 0.4), (-9, 1.6), (56, -10), (57.5, -4), (56.4, 2), (57.2, 8), (56, 13)]


def modelo():
    o = Obra()
    suelo = planta.suelo("cementeri")
    dentro = rect(-28, 50, -28.5, 26)
    manto(o, "suelos", "hormigon", dentro, suelo, ALZA, CEMENTO, 3.0)
    manto(o, "suelos", "hormigon", rect(50, 69, -28.5, 26), suelo, ALZA, CEMENTO, 3.0)
    manto(o, "suelos", "hormigon", Polygon([(66, 24), (93, 24), (84, 45), (62, 45)]), suelo, ALZA, CEMENTO, 3.0)
    jardin = Polygon([(-13, -5), (-10, -7), (-5, -6), (-4, 0), (-6, 5), (-12, 5), (-14, 1)])
    # La tapia vieja: por la carretera y el monte, y el portal entre las dos casas de la entrada.
    tapia(o, [(10, -28.4), (-28, -28.4), (-28, -10.5)], suelo, 2.4, PIEDRA)
    tapia(o, [(-28, 21), (-28, 25.9), (10, 25.9)], suelo, 2.4, PIEDRA)
    tapia(o, [(-28, 12.4), (-28, 15)], suelo, 2.4, PIEDRA)
    casa(o, "entrada", -30.6, -24.4, -10.5, -2.2, 3.7, 5.2, [(1.0, 2.2, 0.9)], REVOCO, paso=3.6, suelo=0.15, postigos=(0.24, 0.36, 0.28))
    casa(o, "entrada", -31.6, -25.0, 1.4, 12.4, 4.0, 5.7, [(1.2, 2.6, 0.9)], REVOCO, paso=3.8, suelo=0.3, ciegos="n", puertas=[("e", 0.0, 2.9, 1.7, "medio")])
    casa(o, "entrada", -30.2, -24.0, 15.0, 21.0, 3.6, 4.9, [(1.0, 2.2, 0.8)], REVOCO, paso=3.4, suelo=0.7)
    for t in (-1.9, 1.1):
        o.prisma("portal", rect(-28.45, -27.55, t - 0.45, t + 0.45), -1, 3.5, PIEDRA)
        o.cornisa("portal", rect(-28.45, -27.55, t - 0.45, t + 0.45), 3.5, [(0.12, 0.10), (0.10, 0.18)], (1, 1, 0.96))
        cruz(o, "portal", -28, t, 3.7, 0.9)
    for t in np.arange(-1.35, 0.7, 0.16):
        o.barra("portal@mediano", "hierro", (-29.2 if t < -0.4 else -26.8, t, 0.25), (-29.2 if t < -0.4 else -26.8, t, 2.6), 0.03, (0.13, 0.14, 0.13))
    # El muro de nichos que parte en dos el cementerio, y las hileras de los bordes.
    bloque(o, 9.8, 12.2, -28.2, -3.0, suelo, 3, "eo", teja=True)
    bloque(o, 9.8, 12.2, 1.6, 25.6, suelo, 3, "eo", teja=True)
    bloque(o, 12.2, 49.8, -28.4, -26.0, suelo, 4, "s", teja=True)
    bloque(o, 12.2, 49.8, 23.6, 25.9, suelo, 3, "n", teja=True)
    bloque(o, 47.4, 49.9, -26.0, -1.5, suelo, 4, "eo")
    bloque(o, 47.4, 49.9, 1.5, 23.6, suelo, 4, "eo")
    # El panteón grande de cubierta plana, en ele alrededor de un patio.
    bloque(o, 15.0, 43.8, -23.6, -13.5, suelo, 4)
    bloque(o, 29.5, 43.8, -13.5, -3.8, suelo, 4, "eso")
    bloque(o, 17.0, 20.6, -11.0, -4.6, suelo, 3, "s", teja=True)
    losas(o, rect(-23.5, 9.3, -27.4, 25.2), suelo, [jardin.buffer(1), rect(-24, 9, -1.8, 1.4)] + [rect(s - 0.9, s + 0.9, t - 0.9, t + 0.9) for s, t, _ in PALMERAS])
    losas(o, rect(13.8, 46.4, -2.6, 22.6), suelo, [rect(13, 47, 9.0, 11.2)])
    # La cruz grande, en el cruce de los paseos.
    y = suelo(-9, 0)
    for r, h in ((1.5, 0.25), (1.15, 0.5), (0.8, 0.75)):
        o.prisma("cruz", rect(-9 - r, -9 + r, -r, r), y - 0.4, y + h, (0.95, 0.93, 0.88))
    cruz(o, "cruz", -9, 0, y + 0.75, 3.4)
    o.choca(-10.5, -7.5, -1.5, 1.5, y + 0.8, y - 1)
    ampliacion(o, suelo)
    return o


def ampliacion(o, suelo):
    """La parte de 1989: el edificio de la entrada, dos filas de nichos con jardín en medio y el patio del fondo."""
    casa(o, "nueva", 50.2, 61.5, -27.2, -20.4, 3.3, 4.6, [(1.1, 2.2, 0.9)], REVOCO, paso=3.4, suelo=-0.6, puertas=[("s", -0.3, 2.4, 1.3, "recto")])
    # El porche de la entrada: pilares y tejado a cuatro aguas.
    for s in (62.6, 67.4):
        for t in (-26.4, -21.4):
            y = suelo(s, t)
            o.prisma("nueva", rect(s - 0.35, s + 0.35, t - 0.35, t + 0.35), y - 0.8, 3.4, PIEDRA, "piedra_mamposteria")
            o.choca(s - 0.35, s + 0.35, t - 0.35, t + 0.35, 3.4, y - 1)
    cuatro_aguas(o, "nueva", 62.0, 68.0, -27.0, -20.8, 3.4, 4.9)
    bloque(o, 50.0, 52.4, -19.2, 17.0, suelo, 4, "e")
    bloque(o, 61.0, 64.6, -19.6, 19.6, suelo, 4, "eo")
    casa(o, "nueva", 62.0, 67.6, 20.4, 26.0, 3.6, 4.7, [(1.2, 2.2, 0.8)], REVOCO, paso=3.0, suelo=0.0, puertas=[("n", 0.0, 2.5, 1.3, "medio")])
    bloque(o, 69.2, 92.0, 20.2, 23.4, suelo, 4, "s")
    bloque(o, 63.4, 83.4, 39.6, 45.0, suelo, 4, "n")
    losas(o, rect(69.0, 86.0, 27.0, 37.6), suelo)
    tapia(o, [(92.6, 20.2), (92.6, 24.5), (84.2, 45.2)], suelo, 2.2, REVOCO, "revoco")
    tapia(o, [(50, 25.9), (62, 25.9)], suelo, 2.2, REVOCO, "revoco")
    # La entrada de coches y el aparcamiento.
    manto(o, "suelos", "hormigon", Polygon([(66, -28), (72, -30), (100, -20), (97, -14), (74, 18), (66.2, 19.5)]), suelo, ALZA, (0.40, 0.40, 0.41), 3.0)
    manto(o, "suelos", "hormigon", Polygon([(70.5, -6), (74, -8.5), (77, -5), (74.5, 12), (71, 16), (69.6, 14)]), suelo, ALZA + 0.05, (0.92, 0.84, 0.70), 2.5)
    for k in range(9):
        s, t = 70.5 + k * 1.95, 25.3
        cipres(o, s, t, 4.2 + (k * 7 % 5) * 0.25, suelo(s, t))
    for t in np.arange(-15, 18, 6.5):
        cipres(o, 59.4, float(t), 5.5 + (t * 3 % 2), suelo(59.4, t))
    for s, t in ((-23.2, -25.5), (-23.2, 23.5), (8.2, -25.8), (8.2, 23.8)):
        cipres(o, s, t, 10.0, suelo(s, t))
