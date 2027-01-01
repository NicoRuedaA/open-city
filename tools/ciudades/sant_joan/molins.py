"""Los cuatro molinos de Sant Joan que conservan la torre.

Medido: las plantas y el radio de cada torre (Catastro) y lo alto de las casas (láser del IGN). Visto en fotos: el d'en Martí
Gran, con sus aspas y su reloj de sol, y el blanco de la cima. A ojo: lo alto de las torres, calculado por su ancho en las
fotos, y las puertas y ventanas de las casas.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

from calle import persiana
from molino import SILLAR, antenada, capucha, cuerpo, hacia, hueco, torre
from obra import CIMIENTO, OSCURO, TEJA, Obra, Pared, paredes, rect
from planta import cuerpos

TOSCA = (1.00, 0.93, 0.84)
CAL = (0.93, 0.92, 0.88)
CREMA = (0.95, 0.88, 0.76)
CREMA_REVOCO = (0.88, 0.78, 0.64)
PARDO = (0.25, 0.15, 0.10)
NEGRO = (0.09, 0.08, 0.08)
VERDE = (0.06, 0.24, 0.16)
MADERA_VIEJA = (0.62, 0.57, 0.50)


def con_teja(o, esquinas, alero, cumbre, color, material="piedra_tosca", pie=CIMIENTO, huecos=None):
    """Una casa de cuatro esquinas con su tejado. `cumbre`, una altura, o las de los dos aleros si es de una sola agua."""
    planta = Polygon(esquinas)
    alto = min(cumbre) if isinstance(cumbre, tuple) else alero
    for w in paredes(o, planta):
        w.muro("casas", pie, alto, huecos(w) if huecos else (), color, material)
    o.dos_aguas_de("tejado", esquinas, alto, cumbre, 0.3, material, color)
    o.choca_planta(planta, alto + 0.6, pie)


def dos_huecos(w, y=1.0, color=VERDE):
    """Una puerta y dos ventanas en los paños largos; nada en los demás."""
    if w.largo < 6 or w.n[1] < 0.2:
        return []
    puerta = w.puerta(0, 0.05, 2.25, 1.1, "recto", 0.25, PARDO, clavos=False)
    return [puerta] + [persiana(w, q * w.largo * 0.3, y, y + 1.25, 0.9, color, marco=SILLAR) for q in (-1, 1)]


def amistat():
    """El d'en Martí Gran: seis aspas con su celosía, capucha clara de pico y un reloj de sol en la torre."""
    o = Obra(1.3)
    pie = -3.4
    p = cuerpos("amistat")
    base = p[5][1].union(p[6][1])
    alto = 3.4
    cuerpo(o, base, alto, TOSCA, "piedra_tosca", 0.0, azotea=(0.86, 0.80, 0.70), pie=pie)
    for w in paredes(o, base.simplify(0.4)):
        if w.largo > 1.2:
            w.balaustrada(alto, 0.95, 0.33, 0, 0.24, SILLAR, 3.2)
    torre(o, (0, 0), 2.62, 2.36, 9.7, TOSCA, pie=1.0, borde=SILLAR)
    capucha(o, (0, 0), 2.52, 9.8, 1.9, (0.80, 0.76, 0.66), "hormigon")
    antenada(o, (0, 0), 9.35, 105, 6.3, 3.5, (0.70, 0.85), 20.0, MADERA_VIEJA, paso=0.42)
    hueco(o, (0, 0), 2.42, 100, 8.1, 8.75, 0.5, TOSCA)
    hueco(o, (0, 0), 2.60, 100, 3.45, 5.2, 0.8, SILLAR, puerta=NEGRO)
    hueco(o, (0, 0), 2.45, -60, 6.5, 7.1, 0.5, TOSCA)
    reloj_de_sol(o, 2.52, 112, 5.55, 7.35, 1.55)

    # La casa del número 24, al pie: mampostería con los marcos encalados y un tejadillo de teja.
    def frente(w):
        if w.n[1] < 0.8 or w.largo < 5:
            return []
        u = lambda s: w.de(s, 9.2)  # noqa: E731
        puerta = w.puerta(u(-2.2), 0.05, 2.2, 1.25, "recto", 0.2, NEGRO, clavos=False)
        ventana = persiana(w, u(0.35), 0.75, 2.0, 1.7, NEGRO, marco=CAL)
        for a, b, c, d in ((-3.15, -2.83, 0, 2.52), (-1.57, -1.25, 0, 2.52), (-3.15, -1.25, 2.2, 2.52)):
            w.bloque("casas", *sorted((u(a), u(b))), c, d, 0.03, CAL, "revoco")
        w.bloque("numero@mediano", *sorted((u(-1.50), u(-1.32))), 1.3, 1.5, 0.05, (0.16, 0.16, 0.16), "pintura")
        return [puerta, ventana]

    casa = Polygon([(-5.5, 9.23), (1.85, 9.13), (1.84, 5.0), (-1.08, 4.4), (-5.8, 4.4)])
    for w in paredes(o, casa):
        w.muro("casas", pie, alto + 0.1, frente(w), TOSCA, "piedra_tosca")
    o.tapa("casas", "hormigon", casa, alto + 0.05, (0.86, 0.80, 0.70))
    o.choca_planta(casa, alto + 1.0, pie)
    Pared(o, (-5.5, 9.23), (1.85, 9.13), (0, 0)).balaustrada(alto + 0.05, 0.98, 0.33, 0, 0.24, SILLAR, 3.6)
    o.faldon("tejado", [(-5.3, 9.95, 2.72), (1.7, 9.85, 2.72), (1.7, 9.15, 3.05), (-5.3, 9.25, 3.05)])
    o.alero((-5.3, 9.95, 2.72), (1.7, 9.85, 2.72), (0, 1))
    for s in (-5.1, -3.35, -1.1, 1.5):
        o.barra("jabalcones@grande", "tablas", (s, 9.2, 2.0), (s, 9.85, 2.62), 0.10, PARDO)
    # Lo de poniente y las casas de abajo, que siguen la cuesta.
    cuerpo(o, p[7][1], 2.7, TOSCA, "piedra_tosca", 0.3, pie=pie)
    cuerpo(o, p[8][1], 2.6, CREMA_REVOCO, "revoco", 0.2, pie=pie)
    cuerpo(o, p[3][1], 1.8, CREMA_REVOCO, "revoco", 0.0, azotea=(0.90, 0.86, 0.78), pie=pie)
    for w in paredes(o, p[3][1]):
        w.balaustrada(1.8, 0.9, 0.33, 0, 0.24, SILLAR, 3.4)
    con_teja(o, [(-0.27, 21.96), (7.64, 21.44), (9.54, 27.19), (1.6, 27.61)], 0.0, (0.9, 1.7), TOSCA, pie=-5)
    con_teja(o, [(-6.2, 25.03), (-4.3, 19.4), (-0.3, 21.9), (1.6, 27.61)], 0.0, (0.9, 1.7), TOSCA, pie=-5)
    con_teja(o, [(-14.49, 21.83), (-6.15, 24.7), (-9.5, 28.0), (-17.64, 31.35)], 1.2, 2.2, CREMA_REVOCO, "revoco", pie=-5)
    con_teja(o, [(-17.64, 31.35), (-15.9, 26.6), (-9.6, 27.8), (-11.76, 34.37)], 1.4, 2.4, CREMA_REVOCO, "revoco", pie=-5)
    o.choca(-1.9, 1.9, -1.9, 1.9, 11.0, 3.0)
    return o


def reloj_de_sol(o, radio, rumbo, y0, y1, ancho):
    c, d = np.zeros(2), hacia(rumbo)
    l = np.array([-d[1], d[0]]) * ancho / 2
    w = Pared(o, c + d * radio - l, c + d * radio + l, c)
    m, y = 0.0, y1 - 0.32
    w.bloque("reloj@grande", -ancho / 2, ancho / 2, y0, y1, 0.14, (0.93, 0.91, 0.84), "pintura", desde=-0.3)
    marco = shapely.box(-ancho / 2, y0, ancho / 2, y1)
    w.placa("reloj@grande", "pintura", marco.difference(marco.buffer(-0.05, join_style="mitre")), 0.14, 0.16, (0.48, 0.42, 0.34))
    for k in range(9):
        q = math.radians(-90 + (k - 4) * 14)
        a, b = 0.26, 1.10
        raya = shapely.LineString([(m + math.cos(q) * a, y + math.sin(q) * a), (m + math.cos(q) * b, y + math.sin(q) * b)]).buffer(0.012, cap_style="flat").intersection(marco.buffer(-0.12))
        w.panel("reloj@mediano", "pintura", raya, 0.145, (0.12, 0.12, 0.12))
        x = -ancho / 2 + 0.17 + k * (ancho - 0.34) / 8
        w.panel("reloj@mediano", "pintura", shapely.box(x - 0.022, y0 + 0.12, x + 0.022, y0 + 0.24), 0.145, OSCURO)
    o.torno("reloj@grande", "pintura", w.p(m, 0, 0.14)[:2], [(0.0, y - 0.17), (0.12, y - 0.10), (0.17, y), (0.12, y + 0.12), (0.0, y + 0.17)], (0.55, 0.26, 0.14), 10)
    o.barra("reloj@mediano", "hierro", w.p(m, y, 0.15), w.p(m, y - 0.45, 0.62), 0.02, OSCURO)


def blanc():
    """El de la cima: una casa encalada de terrazas rosas, con la torre en medio. Se ve desde todo el pueblo."""
    o = Obra(0.7)
    p = cuerpos("blanc")
    rosa = (0.80, 0.46, 0.33)
    pie = -4.0
    for k, (_, g) in enumerate(p):
        if k in (3, 4, 5) and g.area < 40:
            continue
        alto = 2.7 if k == 0 else 3.0 if k == 2 else 3.4

        def huecos(w):
            if w.largo > 3.5 and w.n[1] > 0.3:
                return [persiana(w, u, 0.95, 2.2, 1.0, (0.24, 0.17, 0.12), marco=CAL) for u in ((-w.largo / 4, w.largo / 4) if w.largo > 5 else (0,))]
            return []

        cuerpo(o, g.simplify(0.05), alto, CAL, "revoco", 0.55, huecos, rosa, pie, CAL)
    # El porche del sur, con su tejadillo.
    o.faldon("tejado", [(-6.2, 8.6, 2.45), (3.6, 6.8, 2.45), (3.0, 5.6, 3.0), (-6.6, 7.0, 3.0)])
    o.alero((-6.2, 8.6, 2.45), (3.6, 6.8, 2.45), (0.18, 0.98))
    for s, t in ((-6.0, 8.4), (-2.9, 7.85), (0.3, 7.25), (3.4, 6.7)):
        o.prisma("casas", rect(s - 0.17, s + 0.17, t - 0.17, t + 0.17), pie, 2.4, CAL, "revoco")
        o.choca(s - 0.2, s + 0.2, t - 0.2, t + 0.2, 2.4, pie)
    r = 3.05
    o.torno("torre", "revoco", (0, 0), [(r + 0.12, pie), (r, 4), (r - 0.15, 10.0)], CAL, 36)
    o.torno("torre", "revoco", (0, 0), [(r - 0.15, 10.0), (r - 0.50, 10.0)], CAL, 36)
    o.torno("torre", "revoco", (0, 0), [(r - 0.50, 9.0), (r - 0.50, 10.0)], CAL, 36, dentro=True)
    o.torno("torre", "hormigon", (0, 0), [(r - 0.50, 9.0), (0, 9.0)], rosa, 36)
    for rumbo, y in ((75, 6.1), (128, 4.9), (20, 7.2), (-90, 6.4)):
        hueco(o, (0, 0), r - 0.02, rumbo, y, y + 0.95, 0.72, CAL)
    o.choca(-2.6, 2.6, -2.6, 2.6, 10.0, pie)
    # La antena de comunicaciones de al lado, que asoma por encima de los pinos.
    c, alto = np.array([-9.5, -9.0]), 24.0
    esquinas = [c + 0.42 * hacia(90 + 120 * k) for k in range(3)]
    acero = (0.55, 0.56, 0.57)
    for k, e in enumerate(esquinas):
        o.barra("antena", "hierro", (*e, -2), (*e, alto), 0.07, acero)
        f = esquinas[(k + 1) % 3]
        for i, y in enumerate(np.arange(0.5, alto - 1, 1.1)):
            a, b = (e, f) if i % 2 else (f, e)
            o.barra("antena@grande", "hierro", (*a, y), (*b, y + 1.1), 0.035, acero)
    o.barra("antena", "hierro", (*c, alto - 0.5), (*c, alto + 3), 0.05, acero)
    o.choca(c[0] - 0.4, c[0] + 0.4, c[1] - 0.4, c[1] + 0.4, alto, -2)
    return o


def prudenci():
    """El des Mirador: la torre, sin capucha y con terrado, entre dos casas."""
    o = Obra(1.2)
    p = cuerpos("prudenci")
    torre(o, (0, 0), 2.08, 1.92, 6.4, TOSCA, pie=-2.5, borde=SILLAR, hueca=5.6)
    hueco(o, (0, 0), 2.10, 100, 0.55, 2.4, 0.85, SILLAR, puerta=PARDO)
    for rumbo, y in ((60, 3.9), (170, 3.2), (-70, 4.3)):
        hueco(o, (0, 0), 1.99, rumbo, y, y + 0.6, 0.45, SILLAR)
    o.choca(-1.6, 1.6, -1.6, 1.6, 6.4, -2)
    con_teja(o, list(p[0][1].exterior.coords)[:4], 2.7, 3.7, CREMA_REVOCO, "revoco", -2.5, dos_huecos)
    con_teja(o, [(4.52, -4.61), (11.7, -9.11), (17.2, -5.6), (9.56, 3.72)], 4.0, 5.2, CREMA_REVOCO, "revoco", -3.0, dos_huecos)
    con_teja(o, [(13.23, 1.4), (18.27, -4.63), (22.79, 1.37), (15.6, 5.4)], 5.6, 6.8, CREMA, "revoco", -4.0, lambda w: [persiana(w, 0, 3.3, 4.6, 0.95, VERDE, marco=SILLAR), persiana(w, 0, 0.6, 1.9, 0.95, VERDE, marco=SILLAR)] if w.largo > 5 else [])
    return o


def tronca():
    """El del sur, camino de Consolació: la torre alta sin tejado y la casa en media luna que la rodea."""
    o = Obra(1.3)
    p = cuerpos("tronca")
    torre(o, (0, 0), 2.0, 1.78, 10.4, TOSCA, pie=-1.6, borde=SILLAR, hueca=9.4)
    for rumbo, y in ((95, 8.2), (30, 6.2), (-80, 7.4), (150, 4.6)):
        hueco(o, (0, 0), 1.88, rumbo, y, y + 0.65, 0.5, SILLAR)
    hueco(o, (0, 0), 2.02, 80, 0.1, 2.1, 0.85, SILLAR, puerta=PARDO)
    o.choca(-1.5, 1.5, -1.5, 1.5, 10.4, -1.5)
    luna = p[1][1].difference(shapely.Point(0, 0).buffer(1.9))
    alto = 5.6
    for g in shapely.get_parts(luna):
        if g.area > 3:
            o.prisma("casas", g, -1.6, alto, CREMA_REVOCO, "revoco", tapa=False)
            o.cornisa("casas", g, alto, [(0.14, 0.12)], SILLAR)
            o.tapa("tejado", "tejado", g.buffer(0.3), alto + 0.2, TEJA)
            o.choca_planta(g, alto, -1.5)
    # Las ventanas de la media luna, mirando a la torre y al camino.
    for w in paredes(o, luna.simplify(0.6)):
        if 2.4 < w.largo and w.medio[1] > -8:
            for y in (1.0, 3.6):
                f = shapely.box(-0.42, y, 0.42, y + 1.2)
                w.panel("casas", "hueco", f, 0.10, OSCURO)
                for q in (-1, 1):
                    w.bloque("postigos@grande", *sorted((q * 0.43, q * 0.86)), y, y + 1.2, 0.15, VERDE, "pintura")
    con_teja(o, [(-21.83, 8.62), (-16.86, 6.0), (-12.73, 13.84), (-17.76, 16.34)], 3.6, 4.6, CREMA_REVOCO, "revoco", -1.6, dos_huecos)
    cuerpo(o, p[0][1].intersection(shapely.box(-19, 15.8, -13, 21)).buffer(0), 2.5, CREMA_REVOCO, "revoco", 0.2)
    cuerpo(o, p[3][1], 3.0, CREMA_REVOCO, "revoco", 0.3)
    con_teja(o, [(9.83, 6.17), (17.02, 3.37), (20.76, 12.87), (13.58, 15.7)], 4.0, 5.2, TOSCA, "piedra_tosca", -1.6, dos_huecos)
    return o

