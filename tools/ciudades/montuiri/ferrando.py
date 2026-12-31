"""El molino de Can Ferrando, restaurado en 2025, con la plaza de hormigón y el edificio nuevo que tiene al lado.

Medido: la planta de la torre (Catastro), su altura (la foto del pueblo desde el sur), la plaza, el edificio, los desagües y
los cristales del suelo (la foto aérea del IGN: el Catastro todavía no los trae). Visto en una foto: la capucha, la celosía,
el hormigón con la huella de las tablas y la pared de piedra seca. A ojo: la altura del edificio y todo lo de detrás.

En ejes del juego: `s` al este, `t` al sur, desde el centro de la torre. El suelo de la plaza es `y = 0`.
"""
import numpy as np
from shapely.geometry import Polygon

import planta
from calle import NEGRO
from molino import antenada, capucha, hueco, torre
from obra import Obra, Pared, manto, paredes, rect
from piedra import pared_seca, roca

CERO = 167.5
MURO = (1.02, 0.90, 0.72)
SILLAR = (0.94, 0.88, 0.80)
HORMIGON = (0.74, 0.70, 0.62)
SUELO = (0.90, 0.85, 0.76)
JUNTA = (0.30, 0.29, 0.26)
CRISTAL = (0.33, 0.47, 0.44)
MADERA = (0.36, 0.20, 0.13)
TIERRA = (0.74, 0.66, 0.54)
PIEDRA = (0.98, 0.96, 0.92)

PLAZA = Polygon([(5.8, -4.7), (28.9, -4.7), (28.9, 31.0), (10.6, 31.0), (9.8, 25.4), (3.0, 23.2), (2.0, 20.6), (6.9, 14.0), (8.3, 9.9), (6.2, 9.9), (6.2, 3.2), (6.4, 3.0)])
# La entrada desde la calle, en cuesta.
ENTRADA = Polygon([(-7.0, 5.2), (3.6, 5.2), (6.2, 3.2), (6.2, 9.9), (-7.0, 9.9)])
# Los dos arriates, con la torre en el del norte.
TORRE = Polygon([(-6.0, -4.6), (5.8, -4.6), (6.4, 3.0), (3.6, 5.2), (-5.8, 5.2)])
ARBOLES = Polygon([(-6.0, 9.9), (8.3, 9.9), (6.9, 14.0), (2.0, 20.6), (-5.4, 20.0)])
# Los árboles de copa redonda: (s, t, tamaño).
COPAS = ((-3.6, -2.2, 0.62), (-3.2, 3.4, 0.55), (3.4, 4.0, 0.58), (6.2, 5.6, 0.50), (-1.0, 13.0, 0.72), (3.6, 12.4, 0.74), (1.0, 17.0, 0.70), (5.2, 15.4, 0.55))
ALTO = 0.95


def tablas(w, que, u0, u1, y0, y1, ancho=1.22, color=HORMIGON):
    """Pared de hormigón con la huella del encofrado: paños de tono distinto y su junta."""
    n = max(1, round((u1 - u0) / ancho))
    g = np.random.default_rng(int(abs(u0 * 71 + y1 * 13 + w.a[0] * 7)) + 3)
    e = np.linspace(u0, u1, n + 1)
    for a, b in zip(e[:-1], e[1:]):
        w.panel(que, "hormigon", rect(a, b, y0, y1).exterior.coords[:-1], 0.0, np.array(color) * (0.93 + 0.13 * g.random()))
        w.bloque(f"{que}@mediano", a - 0.012, a + 0.012, y0, y1, 0.006, np.array(color) * 0.62, "hormigon")
        for k in range(1, 5):
            u = a + (b - a) * k / 5
            w.bloque(f"{que}@pequeno", u - 0.004, u + 0.004, y0, y1, 0.004, np.array(color) * 0.80, "hormigon")


def edificio(o):
    """De hormigón visto, detrás de la torre: el cuerpo ciego y, a la derecha, la vidriera bajo un dintel corrido."""
    alto, frente = 4.6, -4.75
    cuerpo = rect(-7.3, 14.0, -13.4, frente)
    for w in paredes(o, cuerpo):
        if w.n[1] < 0.5:
            tablas(w, "nuevo", -w.largo / 2, w.largo / 2, -1.6, alto)
    w = Pared(o, (-7.3, frente), (23.9, frente), (5, -10))
    vidrio = w.de(9.6, frente), w.de(23.6, frente)
    a, b = sorted(vidrio)
    lados = sorted((w.de(-7.3, frente), w.de(23.9, frente)))
    for u0, u1 in ((lados[0], a), (b, lados[1])):
        tablas(w, "nuevo", u0, u1, -1.6, alto)
    tablas(w, "nuevo", a, b, 2.75, alto)
    # El dintel sobresale; la vidriera queda metida y con los montantes negros.
    w.bloque("nuevo", a - 0.2, b + 0.2, 2.62, 2.92, 0.42, np.array(HORMIGON) * 1.04, "hormigon")
    fondo = -0.45
    w.panel("nuevo", "vidrio", rect(a, b, 0.0, 2.75).exterior.coords[:-1], fondo, (0.10, 0.13, 0.13))
    for u in np.linspace(a, b, 9):
        w.bloque("nuevo", u - 0.035, u + 0.035, 0.0, 2.75, fondo + 0.05, NEGRO, "pintura", desde=fondo - 0.05)
    for y in (0.0, 2.15, 2.66):
        w.bloque("nuevo", a, b, y, y + 0.07, fondo + 0.05, NEGRO, "pintura", desde=fondo - 0.05)
    for u, d in ((a, 1), (b, -1)):
        w.o.cara("nuevo", "hormigon", [w.p(u, 0, 0), w.p(u, 0, fondo), w.p(u, 2.75, fondo), w.p(u, 2.75, 0)], (*(w.d * d), 0), np.array(HORMIGON) * 0.8)
    # El ala de la derecha solo tiene de fondo lo que la vidriera.
    for u in paredes(o, rect(14.0, 23.9, -7.4, frente)):
        if u.n[0] > 0.5 or u.n[1] < -0.5:
            tablas(u, "nuevo", -u.largo / 2, u.largo / 2, -4.0, alto)
    for planta_ in (cuerpo, rect(14.0, 23.9, -7.4, frente)):
        o.tapa("nuevo", "hormigon", planta_, alto - 0.45, (0.62, 0.60, 0.54))
        for v in paredes(o, planta_):
            v._reves("nuevo", -v.largo / 2, v.largo / 2, alto - 0.45, alto, -0.22, np.array(HORMIGON) * 0.8, "hormigon")
        o.tapa("nuevo", "hormigon", planta_.difference(planta_.buffer(-0.22, join_style="mitre")), alto, np.array(HORMIGON) * 0.95)
        o.choca_planta(planta_, alto, -2.0)
    # En la cubierta: los lucernarios, la caja de la maquinaria y la salida de humos.
    for s0, s1, t0, t1 in ((-3.6, -2.3, -11.0, -7.0), (-0.4, 1.0, -12.6, -11.2), (0.4, 1.9, -10.0, -8.8), (4.4, 5.6, -10.0, -8.8), (5.6, 8.6, -12.2, -11.0)):
        o.prisma("nuevo@grande", rect(s0, s1, t0, t1), alto - 0.5, alto + 0.12, (0.72, 0.72, 0.70), "hormigon", tapa=False)
        o.tapa("nuevo@grande", "vidrio", rect(s0 + 0.08, s1 - 0.08, t0 + 0.08, t1 - 0.08), alto + 0.10, CRISTAL)
    for zona, h in ((rect(10.6, 13.4, -12.4, -9.8), 1.05), (rect(21.3, 23.9, -7.4, -5.0), 0.55)):
        o.prisma("nuevo", zona, alto - 0.5, alto + h, HORMIGON, "hormigon")
    o.barra("nuevo@grande", "hierro", (17.6, -6.4, alto - 0.4), (17.6, -6.4, alto + 0.85), 0.30, (0.55, 0.56, 0.57))
    o.barra("nuevo@grande", "hierro", (17.6, -6.4, alto + 0.95), (17.6, -6.4, alto + 1.10), 0.52, (0.50, 0.51, 0.52))


def suelo_plaza(o):
    """Hormigón claro en paños largos, con los desagües oscuros entre uno y otro y los cristales de la sala de abajo."""
    o.prisma("plaza", PLAZA, -0.55, 0.0, np.array(SUELO) * 0.9, "hormigon", tapa=False)
    rayas = [rect(12.7, 23.7, t - 0.09, t + 0.09) for t in (-1.5, 10.6)] + [rect(8.0, 23.7, 4.0, 4.18), rect(8.3, 22.0, 15.9, 16.1), rect(6.7, 23.6, 20.2, 20.42)]
    rayas += [rect(25.6, 25.8, -4.7, 1.0)] + [rect(25.3, 25.55, a, b) for a, b in ((0.6, 3.4), (4.0, 9.6), (10.8, 15.8), (16.2, 22.0))]
    vidrios = [rect(11.7, 17.2, 3.3, 4.2), rect(12.1, 14.7, 9.4, 10.7), rect(9.7, 12.0, 15.3, 16.6), rect(15.8, 21.3, 21.3, 21.8)]
    resto = PLAZA
    for r in rayas:
        o.tapa("plaza", "hueco", r, -0.02, JUNTA)
        resto = resto.difference(r)
    for v in vidrios:
        o.tapa("plaza", "vidrio", v.buffer(-0.04), 0.012, CRISTAL)
        o.tapa("plaza", "hierro", v, 0.004, (0.40, 0.41, 0.40))
        resto = resto.difference(v)
    r = planta.relieve()
    at = planta.sitio("can_ferrando")[0]
    manto(o, "plaza", "hormigon", ENTRADA, lambda s, t: r.alto(at[0] + s, at[1] + t) - CERO, 0.05, SUELO)
    g = np.random.default_rng(5)
    cortes_t, cortes_s = (-4.7, -1.5, 4.0, 10.6, 16.0, 20.3, 25.6, 31.0), (-6.2, -1.0, 4.5, 10.0, 15.6, 21.0, 25.4, 28.9)
    for t0, t1 in zip(cortes_t[:-1], cortes_t[1:]):
        for s0, s1 in zip(cortes_s[:-1], cortes_s[1:]):
            trozo = resto.intersection(rect(s0 + 0.008, s1 - 0.008, t0 + 0.008, t1 - 0.008))
            for h in getattr(trozo, "geoms", [trozo]):
                if h.geom_type == "Polygon" and h.area > 0.05:
                    o.tapa("plaza", "hormigon", h, 0.0, np.array(SUELO) * (0.95 + 0.09 * g.random()))
    o.tapa("plaza", "hueco", PLAZA.buffer(-0.05), -0.03, JUNTA)
    # La losa se pisa: sus cajas, por franjas; la rampa de entrada la pone el relieve.
    for s0, s1, t0, t1 in ((8.6, 28.9, -4.7, 23.3), (10.4, 28.9, 23.3, 31.0)):
        o.choca(s0, s1, t0, t1, 0.0, -0.5)
    # A levante, la plaza cae sobre el callejón: el muro que la sujeta y su barandilla.
    w = Pared(o, (28.9, -4.7), (28.9, 31.0), (10, 10))
    tablas(w, "plaza", -w.largo / 2, w.largo / 2, -7.0, 0.35, 2.44)
    w.bloque("plaza", -w.largo / 2, w.largo / 2, 0.0, 0.35, 0.0, HORMIGON, "hormigon", desde=-0.30)
    w._reves("plaza", -w.largo / 2, w.largo / 2, 0.0, 0.35, -0.30, HORMIGON, "hormigon")
    for u in np.arange(-w.largo / 2 + 0.1, w.largo / 2, 1.6):
        o.barra("hierros@grande", "hierro", w.p(u, 0.3, -0.15), w.p(u, 1.12, -0.15), 0.045, (0.30, 0.31, 0.32))
    for y in (0.62, 0.87, 1.12):
        o.barra("hierros@grande", "hierro", w.p(-w.largo / 2, y, -0.15), w.p(w.largo / 2, y, -0.15), 0.045 if y > 1 else 0.02, (0.30, 0.31, 0.32))
    o.choca(28.55, 28.95, -4.7, 31.0, 1.15, -7.0)
    # Los bancos, dos dados de hormigón.
    for s, t in ((9.8, 2.2), (15.2, 13.0), (13.4, 24.6)):
        o.prisma("plaza", rect(s, s + 2.2, t, t + 0.5), 0.0, 0.45, HORMIGON, "hormigon")
        o.choca(s, s + 2.2, t, t + 0.5, 0.45)


def arriates(o):
    """La torre y los árboles están un metro por encima de la plaza, en tierra sujeta con piedra seca."""
    plano = lambda s, t: 0.0  # noqa: E731
    calle = lambda s, t: 0.95  # noqa: E731
    for zona in (TORRE, ARBOLES):
        o.tapa("arriates", "hormigon", zona.buffer(-0.1), ALTO, TIERRA)
        o.choca_planta(zona.buffer(-0.3), ALTO, -0.5)
    pared_seca(o, [(5.7, -4.5), (6.2, 2.9), (3.5, 5.0), (-2.6, 5.0)], plano, ALTO + 0.12, 0.6, PIEDRA)
    pared_seca(o, [(-2.6, 9.9), (8.2, 9.9), (6.8, 13.9), (2.0, 20.4), (-2.8, 20.1)], plano, ALTO - 0.05, 0.6, PIEDRA)
    pared_seca(o, [(-5.8, -4.4), (-5.8, 4.6)], calle, 0.55, 0.5, PIEDRA)
    pared_seca(o, [(-5.8, 10.4), (-5.3, 19.6)], calle, 0.45, 0.5, PIEDRA)
    # Piedras grandes de la roca del cerro, y los escalones que suben a la puerta.
    g = np.random.default_rng(11)
    for s, t, r in ((-4.6, 8.9, 0.9), (-3.0, 9.4, 0.7), (6.9, 9.0, 0.6), (4.2, 1.6, 0.5), (-1.4, 20.8, 0.8), (0.6, 21.2, 0.6), (4.6, -2.6, 0.45), (-4.4, 0.4, 0.4)):
        base = 0.0 if t > 8 else ALTO
        roca(o, "arriates", (s, t, base - 0.1), (r, r * 0.75, r * 0.8), PIEDRA, int(g.integers(1000)), float(g.random() * 180), redonda=0.35)
    for k in range(5):
        o.prisma("arriates", rect(1.2, 2.9, 5.35 - 0.30 * (k + 1), 5.35 + 0.35), 0.0 if k == 0 else ALTO * k / 5, ALTO * (k + 1) / 5, SILLAR)
        o.choca(1.2, 2.9, 5.35 - 0.30 * (k + 1), 5.7, ALTO * (k + 1) / 5, -0.3)


def molino(o):
    pie = ALTO
    radio, cima = 2.02, 9.25
    # La torre arranca de la tierra del arriate.
    torre(o, (0, 0), radio, 1.80, pie + cima, MURO, pie=-0.5, borde=SILLAR)
    hueco(o, (0, 0), 2.00, 100, pie + 0.05, pie + 2.05, 0.92, SILLAR, puerta=MADERA)
    hueco(o, (0, 0), 1.90, 62, pie + 5.6, pie + 6.15, 0.46, SILLAR)
    hueco(o, (0, 0), 1.83, 5, pie + 8.0, pie + 8.55, 0.44, SILLAR)
    hueco(o, (0, 0), 1.90, 200, pie + 5.2, pie + 5.8, 0.46, SILLAR)
    o.torno("capucha", "piedra_mares", (0, 0), [(1.84, pie + cima - 0.02), (1.88, pie + cima + 0.05), (1.80, pie + cima + 0.10)], (0.96, 0.90, 0.78), 32)
    capucha(o, (0, 0), 1.80, pie + cima + 0.08, 2.05, (0.66, 0.52, 0.36), "tablas")
    antenada(o, (0, 0), pie + cima + 0.45, 45, 6.5, 3.0, (0.75, 0.95), -11.0, (0.40, 0.23, 0.15), (0.24, 0.19, 0.16), (0.86, 0.85, 0.82), 0.40, 1.5)
    o.choca(-1.6, 1.6, -1.6, 1.6, pie + cima, 0.0)


def modelo():
    o = Obra(1.0, alza=CERO - planta.relieve().alto(*planta.sitio("can_ferrando")[0]))
    suelo_plaza(o)
    arriates(o)
    molino(o)
    edificio(o)
    # La pared que cierra la plaza por el sur, sobre el patio de la casa de abajo.
    pared_seca(o, [(-5.4, 22.6), (3.0, 23.6), (9.8, 25.7)], lambda s, t: 0.0, 1.0, 0.5, PIEDRA)
    return o
