"""El molí des Fraret, que es el museo de la arqueología del pueblo, y la torre del des Velar, en ruinas, en el campo de al lado.

Medido: las plantas y las paredes (foto aérea del IGN; el Catastro no los da por edificios) y lo alto de la torre, por su
grueso en la foto. Visto en fotos: la torre enlucida de ocre, la capucha de carrizo por capas, la celosía, las dos fachadas
que dan a la explanada, el porche forrado de tablas, la escalera de piedra y la pared de delante. A ojo: las de detrás.

En ejes del juego: `s` al este, `t` al sur, desde (605, −331) el Fraret y desde el centro de la torre el Velar.
"""
import math

import numpy as np
from shapely.geometry import Polygon

import planta
from molino import antenada, capucha, hueco, torre
from obra import CIMIENTO, Obra, Pared, arco, paredes, rect
from piedra import pared_seca, pena, roca

CERO = 163.5
OCRE = (0.80, 0.60, 0.36)
MURO = (1.00, 0.90, 0.80)
VIEJO = (0.86, 0.80, 0.70)
SILLAR = (0.95, 0.90, 0.82)
CARRIZO = (0.31, 0.28, 0.24)
PARDO = (0.36, 0.20, 0.12)
TABLA = (0.82, 0.70, 0.52)
OSCURA = (0.20, 0.15, 0.13)
PIEDRA = (0.98, 0.97, 0.94)

TORRE = (-1.1, -0.1)
BASE = Polygon([(-7.6, 0.7), (-1.6, 5.8), (5.2, 0.4), (1.0, -3.4)])
ALTO_BASE = 3.35
# La nave: el arranque de su cumbrera, hacia dónde va y su largo y ancho a cada lado.
NAVE, RUMBO = (-13.8, -13.4), 49.0
PATIO = Polygon([(-19.0, 0.2), (-10.8, 12.0), (0.5, 8.0), (-1.6, 5.8), (-7.6, 0.7), (-9.0, 0.6), (-17.6, -9.4)])


def nave_(u, v):
    q = math.radians(RUMBO)
    return (NAVE[0] + u * math.cos(q) - v * math.sin(q), NAVE[1] + u * math.sin(q) + v * math.cos(q))


def nave(o):
    """La nave larga de mampostería: ciega a la explanada, con una saetera y el portal de arco del costado."""
    largo, frente, detras, alero, cumbre = 13.2, 5.8, -5.4, 4.25, 6.1
    e = [nave_(0, frente), nave_(largo, frente), nave_(largo, detras), nave_(0, detras)]
    for w in paredes(o, Polygon(e)):
        huecos = []
        if w.n[0] < -0.5 and w.n[1] > 0.3:
            u = lambda f: w.de(*nave_(f * largo, frente))  # noqa: E731, B023
            f = arco(u(0.40), 0.75, 1.95, 0.20, "recto")
            huecos.append({"forma": f, "hondo": 0.35, "fondo": "hueco"})
            w.aro("nave", f, 0.24, 0.025, SILLAR)
            puerta = w.puerta(u(0.10), 0.0, 2.35, 1.9, "medio", 0.35, PARDO)
            huecos.append(puerta)
            w.aro("nave", puerta["forma"], 0.30, 0.03, SILLAR, pie=0.0)
            # Las esquinas de sillar.
            for k in range(11):
                for f_, d in ((0.0, 1), (1.0, -1)):
                    a = u(f_)
                    sentido = d if u(1.0) > u(0.0) else -d
                    b = a + sentido * (0.62 if k % 2 else 0.38)
                    w.bloque("nave@grande", *sorted((a, b)), k * 0.385, k * 0.385 + 0.372, 0.015, np.array(SILLAR) * (0.96 + 0.05 * (k % 3)))
            for k, sale in enumerate((0.05, 0.11, 0.17)):
                w.bloque("nave", -w.largo / 2, w.largo / 2, alero - 0.36 + 0.12 * k, alero - 0.24 + 0.12 * k, sale, SILLAR)
        elif abs(w.n[0]) > 0.3 and w.largo < 12 and w.n[1] < 0:
            huecos.append(w.ventana(0, 1.1, 2.4, 1.1, 0.25, PARDO, "recto", SILLAR))
        w.muro("nave", CIMIENTO - 0.6, alero, huecos, MURO, "piedra_tosca")
    o.dos_aguas_de("tejado", e, alero, cumbre, 0.30, "piedra_tosca", MURO)
    o.choca_planta(Polygon(e), cumbre - 0.8, CIMIENTO)


def porche(o):
    """Entre la nave y la base del molino: un cajón forrado de tablas claras, con la puerta de cristal."""
    a, b = nave_(13.2, 4.9), (-7.35, 0.55)
    w = Pared(o, (a[0] + 0.4, a[1] - 0.3), b, (0, -6))
    alto = 3.95
    w.placa("porche", "tablas", rect(-w.largo / 2, w.largo / 2, 2.35, alto).exterior.coords[:-1], -0.2, 0.10, TABLA)
    for k in range(int(w.largo / 0.16)):
        x = -w.largo / 2 + 0.16 * (k + 1)
        w.bloque("porche@mediano", x - 0.006, x + 0.006, 2.36, alto - 0.02, 0.104, np.array(TABLA) * 0.5, "tablas")
    w.panel("porche", "vidrio", rect(-w.largo / 2, 0.15, 0.0, 2.35).exterior.coords[:-1], -0.35, (0.16, 0.20, 0.22))
    w.panel("porche", "tablas", rect(0.15, w.largo / 2, 0.0, 2.35).exterior.coords[:-1], -0.30, PARDO)
    for x in (-w.largo / 2 + 0.05, 0.10, w.largo / 2 - 0.05):
        w.bloque("porche", x - 0.05, x + 0.05, 0.0, 2.35, -0.22, PARDO, "tablas", desde=-0.35)
    techo = Polygon([tuple(w.a), tuple(w.b), (2.0, -4.6), nave_(12.4, -3.0)])
    if techo.is_valid:
        o.prisma("porche", techo, 3.3, alto, np.array(TABLA) * 0.85, "tablas", base=True)
        o.choca_planta(techo.buffer(-0.2), alto, 0.0)


def base(o):
    """La casa baja del molinero, de piedra vieja, con el terrado, la puerta y la escalera de piedra por fuera."""
    for w in paredes(o, BASE):
        huecos = []
        if w.n[1] > 0.3 and w.n[0] < 0:
            u = lambda f: w.de(-7.6 + 6.0 * f, 0.7 + 5.1 * f)  # noqa: E731, B023
            puerta = w.puerta(u(0.42), 0.0, 2.05, 1.15, "recto", 0.22, PARDO)
            huecos.append(puerta)
            w.aro("base", puerta["forma"], 0.24, 0.03, SILLAR, pie=0.0)
            # Escalera volada: nueve losas que suben hacia la derecha.
            for k in range(9):
                x = sorted((u(0.62 + 0.034 * k), u(0.62 + 0.034 * k + 0.055)))
                w.bloque("base", *x, 0.0 if k < 2 else 0.33 * k - 0.10, 0.33 * (k + 1), 0.62, np.array(VIEJO) * (0.9 + 0.04 * (k % 3)), "piedra_tosca")
        # El pretil ondula: más alto en las esquinas.
        n = max(2, round(w.largo / 1.0))
        x = np.linspace(-w.largo / 2, w.largo / 2, n + 1)
        y = ALTO_BASE + 0.10 * np.cos(x / w.largo * 4 * np.pi) + 0.05 * np.sin(x * 2.1)
        perfil = [(-w.largo / 2, CIMIENTO - 0.6), (w.largo / 2, CIMIENTO - 0.6), *zip(x[::-1], y[::-1])]
        w.muro("base", 0, 0, huecos, VIEJO, "piedra_tosca", perfil=perfil)
        for i in range(n):
            w.o.cara("base", "piedra_tosca", [w.p(x[i], y[i], 0), w.p(x[i + 1], y[i + 1], 0), w.p(x[i + 1], y[i + 1], -0.4), w.p(x[i], y[i], -0.4)], (0, 0, 1), np.array(VIEJO) * 0.7)
            w._reves("base", x[i], x[i + 1], ALTO_BASE - 0.4, min(y[i], y[i + 1]), -0.4, np.array(VIEJO) * 0.8, "piedra_tosca")
    o.tapa("base", "hormigon", BASE.buffer(-0.2, join_style="mitre"), ALTO_BASE - 0.28, (0.80, 0.68, 0.56))
    o.choca_planta(BASE, ALTO_BASE, CIMIENTO)


def molino(o):
    y0, alto = ALTO_BASE - 0.4, 9.85
    torre(o, TORRE, 2.02, 1.86, alto, OCRE, "revoco", pie=y0, borde=OCRE)
    hueco(o, TORRE, 1.88, 118, alto - 1.0, alto - 0.55, 0.36, (0.66, 0.52, 0.36))
    hueco(o, TORRE, 1.97, 40, y0 + 0.2, y0 + 2.05, 0.75, SILLAR, puerta=PARDO)
    # Carrizo por capas: cada una vuela sobre la de abajo.
    capucha(o, TORRE, 1.46, alto + 0.10, 2.45, CARRIZO, "tablas", 9)
    antenada(o, TORRE, alto + 0.35, -66, 6.5, 3.05, (0.80, 0.95), 24.0, OSCURA, None, (0.80, 0.80, 0.78), 0.36, 1.5)
    o.choca(TORRE[0] - 1.6, TORRE[0] + 1.6, TORRE[1] - 1.6, TORRE[1] + 1.6, alto, y0)


def modelo():
    o = Obra(1.1, alza=CERO - planta.relieve().alto(*planta.sitio("fraret")[0]))
    nave(o)
    porche(o)
    base(o)
    molino(o)
    llano = lambda s, t: -0.25  # noqa: E731
    # La pared de la explanada, sobre la roca cortada.
    pared_seca(o, [(-19.0, -0.6), (-15.0, 5.6), (-11.0, 11.6)], llano, 1.0, 0.6, PIEDRA)
    pena(o, "roca", [(-20.8, -2.0), (-15.6, 5.9), (-11.0, 12.5)], lambda s, t: -2.1, lambda s, t: -0.12, (0.97, 0.94, 0.88), 1.1)
    o.tapa("roca", "piedra_mares", Polygon([(-11.0, 12.5), (-15.6, 5.9), (-20.8, -2.0), (-19.4, -1.0), (-15.2, 5.6), (-10.8, 11.8)]), -0.13, (0.70, 0.64, 0.52))
    for s, t, r, h in ((-20.4, -2.2, 1.5, 1.9), (-19.2, -3.6, 1.0, 1.5)):
        roca(o, "roca", (s, t, -1.4), (r, r * 0.7, h), (0.80, 0.80, 0.78), int(r * 10), 40, "piedra_mares", 0.5, 0.12, 4)
    # La cancela de ramas, a la derecha.
    for k in range(9):
        o.barra("cancela@mediano", "tablas", (-10.4 + 0.33 * k, 12.4 - 0.08 * k, -0.4), (-10.4 + 0.33 * k, 12.4 - 0.08 * k, 0.95 + 0.06 * (k % 3)), 0.05, (0.34, 0.27, 0.20))
    for y in (0.15, 0.7):
        o.barra("cancela@mediano", "tablas", (-10.6, 12.45, y), (-7.6, 11.7, y), 0.055, (0.34, 0.27, 0.20))
    return o


def velar():
    """Una torre de piedra sin techo, sobre un montículo que sujeta una pared redonda medio caída."""
    suelo = planta.suelo("velar")
    o = Obra(1.7)
    torre(o, (0.1, 0.1), 2.42, 2.30, 7.6, (0.98, 0.90, 0.80), hueca=0.6, pie=-1.2)
    hueco(o, (0.1, 0.1), 2.40, 78, 0.0, 1.95, 0.95, SILLAR)
    hueco(o, (0.1, 0.1), 2.36, 120, 5.2, 5.75, 0.45, SILLAR)
    o.choca(-2.0, 2.2, -2.0, 2.2, 7.6, -1.0)
    anillo = [(-14.6, 3.6), (-15.4, -1.0), (-14.6, -5.0), (-11.6, -8.2), (-6.0, -9.9), (1.4, -10.6), (5.0, -9.0), (8.4, -4.4), (9.0, -0.6), (7.6, 2.6), (4.4, 5.0), (-1.0, 6.2), (-7.0, 7.0), (-12.0, 6.4), (-14.6, 3.6)]
    g = np.random.default_rng(9)
    for a, b in zip(anillo[:-1], anillo[1:]):
        pared_seca(o, [a, b], suelo, 0.75 + 0.55 * g.random(), 0.65, (0.92, 0.87, 0.78))
    # Los cuartos caídos, al sur y a poniente de la torre.
    for zona, h in ((rect(-6.0, -2.2, 1.7, 5.0), 1.5), (rect(-1.6, 2.6, 2.6, 5.4), 1.1), (rect(-7.4, -2.9, -3.0, 0.6), 1.9), (rect(3.0, 7.0, -4.6, 0.4), 0.9)):
        v = np.array(zona.exterior.coords)
        for k, (a, b) in enumerate(zip(v[:-1], v[1:])):
            pared_seca(o, [a, b], suelo, h * (0.55 + 0.45 * ((k * 7) % 4) / 3), 0.5, (0.96, 0.88, 0.78), "ruinas")
    for k in range(26):
        q, r = g.random() * 6.28, 3.2 + 6.0 * g.random()
        s, t = r * math.cos(q) - 2.0, r * math.sin(q) * 0.75 - 1.0
        e = 0.18 + 0.28 * g.random()
        roca(o, "ruinas", (s, t, suelo(s, t) - 0.08), (e, e * 0.8, e * 1.1), (0.94, 0.88, 0.78), k, g.random() * 180, redonda=0.3, n=2)
    return o
