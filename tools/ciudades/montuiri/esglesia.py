"""L'església de Sant Bartomeu, con su terraza y sus tres escalinatas (es Graons), en la plaça Major.

Medido: la planta (Catastro); las alturas, los huecos, los pilares y los peldaños, cuadrando a la vez cuatro fotos de la
fachada con esa planta (`docs/aprendizaje/montuiri.md`).
Visto en fotos: los materiales, las portadas, el reloj, los relojes de sol, el busto y la torre.
A ojo: el costado del norte y los tejados de detrás, que en las fotos no se ven.

`s` va de la fachada de poniente (-18,8) a la cabecera (19,5); `t`, del norte a la plaza. La altura 0 es el pie del muro
de la plaza; la terraza cae de ahí hacia fuera.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Point, Polygon

from obra import CIMIENTO, OSCURO, VIDRIO, Obra, Pared, arco, cuatro_aguas, manto, paredes, poligono, rect
from planta import relieve, sitio, suelo

# Metros sobre el mar de la altura 0, que es la de `levels` en datos.toml más el grueso de las losas.
CERO = 165.5
TOSCA = (1.04, 0.98, 0.90)
SILLAR = (0.96, 0.93, 0.93)
VIEJO = (0.74, 0.74, 0.77)
LABRADO = (1.00, 0.97, 0.97)
CLARA = (0.98, 0.98, 1.00)
HIERRO = (0.10, 0.10, 0.11)
DENTRO = (0.0, -9.0)
OESTE, SUR, ESTE, NORTE = -18.78, 0.20, 12.60, -19.05
ALERO, CUMBRE, CUMBRE_T, PARAPETO, GRUESO = 11.50, 15.20, -9.4, 13.15, 0.88
TORRE = (-18.72, -12.20, -22.23, -15.50)
MURO = 7.30  # la cara de la terraza que da a la plaza
BORDE = -25.90  # donde la terraza acaba y empieza la explanada de poniente

en_tejado = lambda t: CUMBRE - abs(t - CUMBRE_T) * (CUMBRE - ALERO) / (SUR + 0.45 - CUMBRE_T)  # noqa: E731


def suelo_terraza(s, t):
    """La terraza cae hacia la plaza y la explanada de poniente, hacia la escalinata de la rectoría."""
    if s >= BORDE:
        k = min(max((-19.0 - s) / (-19.0 - BORDE), 0.0), 1.0)
        return (1 - k) * -0.065 * max(t, 0.0) + k * (-0.45 - 0.003 * max(t, 0.0))
    y = -0.45 + 0.052 * (s - BORDE)
    return y + (-1.10 - y) * min(max(t / 4.55, 0.0), 1.0)


def sillares(w, que, u0, u1, y0, y1, izq=0.0, dcha=0.0, quita=(), color=SILLAR, sale=0.025, hilada=0.40):
    """Un paño de sillar entre la mampostería: por los lados que se digan, una hilada entra y otra no."""
    n = max(1, round((y1 - y0) / hilada))
    h = (y1 - y0) / n
    g = shapely.union_all([shapely.box(u0 - izq * (k % 2), y0 + k * h, u1 + dcha * (k % 2), y0 + (k + 1) * h) for k in range(n)])
    if quita:
        g = g.difference(shapely.union_all([Polygon(q) if not hasattr(q, "geom_type") else q for q in quita]))
    w.placa(que, "piedra_mares", g, 0.0, sale, color)


def ventanuco(w, u, y0, y1, ancho, hondo=0.45, marco=0.22, reja=False):
    """Hueco cuadrado con su cerco de sillar. Devuelve el hueco, para `muro`."""
    f = arco(u, y0, y1, ancho, "recto")
    w.panel("ventanas", "vidrio", f, -hondo + 0.02, (0.09, 0.09, 0.10))
    w.aro("cuerpo", f, marco, 0.04, SILLAR)
    if reja:
        for k in (-1, 0, 1):
            w.bloque("rejas@mediano", u + k * ancho * 0.25 - 0.015, u + k * ancho * 0.25 + 0.015, y0, y1, -0.10, HIERRO, "hierro", desde=-0.13)
    return {"forma": f, "hondo": hondo, "jamba": "piedra_mares", "color_jamba": SILLAR}


def reloj_de_sol(w, u0, u1, y0, y1):
    """Una losa lisa con su cerco, las horas en abanico y la varilla."""
    w.bloque("cuerpo", u0, u1, y0, y1, 0.05, LABRADO)
    w.placa("molduras@mediano", "piedra_mares", shapely.box(u0, y0, u1, y1).difference(shapely.box(u0 + 0.07, y0 + 0.07, u1 - 0.07, y1 - 0.07)), 0.05, 0.08, SILLAR)
    c, y = (u0 + u1) / 2, y1 - 0.32
    for q in np.linspace(math.radians(195), math.radians(345), 11):
        a = np.array([math.cos(q), math.sin(q)])
        n = np.array([-a[1], a[0]]) * 0.006
        l0, l1 = 0.16, min((u1 - u0) / 2 - 0.12, (y1 - y0) - 0.5) / max(abs(a[0]), 0.35)
        l1 = min(l1, (y - y0 - 0.12) / max(abs(a[1]), 0.05))
        p, r = np.array([c, y]) + a * l0, np.array([c, y]) + a * l1
        w.panel("molduras@pequeno", "pintura", [p - n, p + n, r + n, r - n], 0.054, (0.32, 0.28, 0.24))
    w.o.barra("molduras@mediano", "hierro", w.p(c, y, 0.05), w.p(c, y - 0.16, 0.34), 0.018, HIERRO)


# ---------------------------------------------------------------- la nave


def lobulado(u, y, r):
    """El óculo de cuatro lóbulos con sus picos."""
    g = shapely.union_all([Point(u + dx * r * 0.52, y + dy * r * 0.52).buffer(r * 0.52, quad_segs=5) for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))])
    return list(g.union(shapely.affinity.rotate(shapely.box(u - r * 0.5, y - r * 0.5, u + r * 0.5, y + r * 0.5), 45)).exterior.coords)[:-1]


def costado(o):
    """El muro de la plaza: mampostería entre paños de sillar, la portada, el reloj y sus huecos desiguales."""
    o.fino = 0.95
    o.manchas = [((3.9, SUR, 3.9), (1.7, 1, 2.2), 0.40), ((3.4, SUR, 1.8), (1.5, 1, 1.3), 0.24), ((-10.8, SUR, 7.2), (0.6, 1, 1.2), 0.26),
                 ((-8.4, SUR, 2.8), (0.8, 1, 2.6), 0.20), ((-0.8, SUR, 6.8), (0.7, 1, 1.6), 0.18), ((11.5, 0.7, 6.0), (0.9, 1, 2.4), 0.30), ((-14.5, SUR, 0.4), (3.6, 1, 0.7), 0.25)]
    w = Pared(o, (OESTE + GRUESO, SUR), (6.4, SUR), DENTRO)
    v = Pared(o, (6.4, 0.7), (ESTE, 0.7), DENTRO)
    u = lambda s: w.de(s, SUR)  # noqa: E731
    k = lambda s: v.de(s, 0.7)  # noqa: E731
    puerta = arco(u(-5.90), 0.16, 3.68, 1.98, "recto")
    ojo = list(Point(u(4.33), 6.60).buffer(0.44, quad_segs=6).exterior.coords)[:-1]
    lob = lobulado(u(-15.45), 7.66, 0.52)
    huecos = [{"forma": puerta, "hondo": 0.42, "jamba": "piedra_mares", "color_jamba": LABRADO}, {"forma": ojo, "hondo": 0.5, "jamba": "piedra_mares", "color_jamba": SILLAR, "fondo": "vidrio", "color": (0.10, 0.10, 0.11)},
              {"forma": lob, "hondo": 0.5, "jamba": "piedra_mares", "color_jamba": SILLAR, "fondo": "vidrio", "color": (0.09, 0.09, 0.10)},
              ventanuco(w, u(-10.80), 8.12, 9.12, 0.86), ventanuco(w, u(-0.77), 8.33, 9.25, 0.88), ventanuco(w, u(4.20), 9.14, 10.28, 0.94)]
    w.muro("cuerpo", CIMIENTO, ALERO, huecos, TOSCA, "piedra_tosca")
    hoyo = list(Point(k(8.17), 5.50).buffer(0.20, quad_segs=5).exterior.coords)[:-1]
    otros = [ventanuco(v, k(9.45), 9.25, 10.45, 0.96), ventanuco(v, k(9.38), 2.55, 3.22, 0.62, reja=True), {"forma": hoyo, "hondo": 0.5, "jamba": "piedra_mares", "color_jamba": SILLAR, "fondo": "vidrio", "color": (0.08, 0.08, 0.09)}]
    v.muro("cuerpo", CIMIENTO, ALERO, otros, TOSCA, "piedra_tosca")
    v.placa("cuerpo", "piedra_mares", Point(k(8.17), 5.50).buffer(0.34, quad_segs=5).difference(Polygon(hoyo)), 0, 0.03, SILLAR)
    Pared(o, (6.4, SUR), (6.4, 0.7), (8, 0.4)).muro("cuerpo", CIMIENTO, ALERO, (), SILLAR)
    # Los paños de sillar: la esquina, el de la portada, dos fajas y la hilada de debajo del alero.
    reloj = shapely.box(u(-6.86), 8.27, u(-4.72), 10.42)
    sillares(w, "cuerpo", u(OESTE + GRUESO), u(-17.35), CIMIENTO, ALERO, dcha=0.42)
    sillares(w, "cuerpo", u(-8.70), u(-3.55), CIMIENTO, 11.0, izq=0.30, dcha=0.55, quita=(puerta, reloj))
    sillares(w, "cuerpo", u(1.18), u(2.07), CIMIENTO, 11.0, izq=0.10, color=VIEJO)
    sillares(v, "cuerpo", k(6.42), k(7.55), CIMIENTO, 11.0, dcha=0.34)
    sillares(v, "cuerpo", k(12.05), k(ESTE), CIMIENTO, 11.0, izq=0.36)
    for p in (w, v):
        p.bloque("cuerpo", -p.largo / 2, p.largo / 2, 10.95, 11.20, 0.05, SILLAR)
        p.bloque("cuerpo", -p.largo / 2, p.largo / 2, 11.20, 11.36, 0.16, SILLAR)
        p.bloque("cuerpo", -p.largo / 2, p.largo / 2, 11.36, ALERO, 0.27, SILLAR)
    # El óculo redondo y el cuadro del lobulado.
    for r0, r1, sale in ((0.44, 0.72, 0.05), (0.56, 0.68, 0.09)):
        w.placa("cuerpo", "piedra_mares", Point(u(4.33), 6.60).buffer(r1, quad_segs=6).difference(Point(u(4.33), 6.60).buffer(r0, quad_segs=6)), 0, sale, SILLAR)
    c = u(-15.45)
    w.placa("cuerpo", "piedra_mares", shapely.box(c - 0.78, 6.72, c + 0.78, 8.60).difference(Polygon(lob)), 0, 0.03, SILLAR)
    w.placa("molduras@grande", "piedra_mares", shapely.box(c - 0.78, 6.72, c + 0.78, 8.60).difference(shapely.box(c - 0.66, 6.84, c + 0.66, 8.48)), 0.03, 0.08, LABRADO)
    reloj_de_sol(w, u(-17.85), u(-16.70), 5.22, 6.90)
    # La bajante, en el rincón.
    o.barra("bajantes@mediano", "hierro", (6.31, 0.55, 0.3), (6.31, 0.55, 11.3), 0.11, (0.30, 0.24, 0.19))
    o.fino, o.manchas = 2.6, []
    portada(w, u(-5.90), puerta)
    reloj_de_torre(w, u(-5.79), 9.34)


def portada(w, c, puerta):
    """La portada de la plaza: dos pilastras, friso con ménsula y frontón curvo partido por un escudo."""
    o = w.o
    # Las dos hojas, forradas de chapa gris con clavos.
    w.panel("puertas", "hierro", puerta, -0.42, (0.17, 0.185, 0.19))
    for a, b in ((-0.99, -0.02), (0.02, 0.99)):
        w.bloque("puertas@mediano", c + a + 0.03, c + b - 0.03, 0.22, 1.84, -0.385, (0.19, 0.205, 0.21), "hierro", desde=-0.42)
        w.bloque("puertas@mediano", c + a + 0.03, c + b - 0.03, 1.90, 3.62, -0.385, (0.19, 0.205, 0.21), "hierro", desde=-0.42)
        for y in np.arange(0.34, 3.6, 0.36):
            for x in np.linspace(a + 0.12, b - 0.12, 4):
                w.bloque("clavos@menudo", c + x - 0.02, c + x + 0.02, y - 0.02, y + 0.02, -0.365, (0.09, 0.09, 0.09), "hierro", desde=-0.385)
        o.torno("puertas@pequeno", "hierro", w.p(c + (a + b) / 2, 0, -0.36)[:2], [(0.0, 1.30), (0.05, 1.34), (0.05, 1.42), (0.0, 1.46)], (0.08, 0.08, 0.08), 6)
    w.aro("molduras", puerta, 0.17, 0.10, LABRADO, pie=0.16)
    w.aro("molduras@mediano", puerta, 0.09, 0.14, LABRADO, pie=0.16)
    for k in (-1, 1):
        m = c + k * 1.50
        w.bloque("molduras", m - 0.36, m + 0.36, -0.2, 0.52, 0.36, CLARA)
        w.bloque("molduras", m - 0.39, m + 0.39, 0.52, 0.62, 0.40, CLARA)
        w.bloque("molduras", m - 0.31, m + 0.31, 0.62, 3.18, 0.20, LABRADO)
        w.bloque("molduras", m - 0.34, m + 0.34, 0.62, 0.78, 0.25, LABRADO)
        for x in (-0.20, 0.0, 0.20):
            w.bloque("molduras@mediano", m + x - 0.065, m + x + 0.065, 0.90, 3.05, 0.245, LABRADO, desde=0.20)
        # Capitel: collarino, hojas y dos volutas.
        w.bloque("molduras", m - 0.34, m + 0.34, 3.18, 3.26, 0.25, LABRADO)
        w.placa("molduras", "piedra_mares", [(m - 0.27, 3.26), (m + 0.27, 3.26), (m + 0.36, 3.62), (m - 0.36, 3.62)], 0, 0.27, LABRADO)
        for x in (-0.30, 0.30):
            w.placa("molduras@mediano", "piedra_mares", Point(m + x, 3.50).buffer(0.125, quad_segs=3), 0.0, 0.34, LABRADO)
        for x in (-0.13, 0.0, 0.13):
            w.placa("molduras@pequeno", "piedra_mares", [(m + x - 0.05, 3.28), (m + x + 0.05, 3.28), (m + x, 3.50)], 0.27, 0.31, LABRADO)
        w.bloque("molduras", m - 0.38, m + 0.38, 3.62, 3.70, 0.32, LABRADO)
        w.bloque("molduras", m - 0.34, m + 0.34, 3.70, 4.02, 0.24, LABRADO)
    w.bloque("molduras", c - 1.20, c + 1.20, 3.68, 4.02, 0.12, LABRADO)
    w.placa("molduras@grande", "piedra_mares", [(c - 0.13, 3.70), (c + 0.13, 3.70), (c + 0.20, 4.02), (c - 0.20, 4.02)], 0.12, 0.30, LABRADO)
    for y0, y1, sale in ((4.02, 4.12, 0.30), (4.12, 4.26, 0.42), (4.26, 4.40, 0.56), (4.40, 4.47, 0.50)):
        for k in (-1, 1):
            w.bloque("molduras", c + min(k * 1.98, k * 0.95), c + max(k * 1.98, k * 0.95), y0, y1, sale, VIEJO if y0 > 4.3 else LABRADO)
        w.bloque("molduras", c - 0.95, c + 0.95, y0, y1, sale - 0.14, VIEJO if y0 > 4.3 else LABRADO)
    # El frontón: dos cuartos de aro que acaban en rollo.
    y = 3.02
    for k in (-1, 1):
        q0, q1 = (math.radians(144), math.radians(109)) if k < 0 else (math.radians(36), math.radians(71))
        for r0, r1, sale in ((2.10, 2.30, 0.34), (2.30, 2.46, 0.48), (2.46, 2.53, 0.42)):
            f = np.linspace(q0, q1, 9)
            aro = [(c + r1 * math.cos(q), y + r1 * math.sin(q)) for q in f] + [(c + r0 * math.cos(q), y + r0 * math.sin(q)) for q in f[::-1]]
            w.placa("molduras", "piedra_mares", aro, 0, sale, VIEJO if r0 > 2.4 else LABRADO)
        w.placa("molduras@grande", "piedra_mares", Point(c + 2.28 * math.cos(q1), y + 2.28 * math.sin(q1)).buffer(0.20, quad_segs=4), 0, 0.50, LABRADO)
        w.placa("molduras", "piedra_mares", [(c + k * 1.90, 4.47), (c + k * 0.62, 4.47), (c + k * 0.75, 5.05), (c + k * 1.35, 4.92)], 0, 0.10, LABRADO)
    escudo(w, c, 5.05)


def escudo(w, c, y):
    """El escudo de la villa sobre su cartela, con la corona hecha bola."""
    borde = [(c + (0.60 + 0.075 * math.cos(8 * q)) * math.cos(q), y + (0.62 + 0.075 * math.cos(8 * q)) * math.sin(q)) for q in np.linspace(0, 2 * math.pi, 41)[:-1]]
    w.placa("molduras", "piedra_mares", borde, 0, 0.20, CLARA)
    w.placa("molduras@grande", "piedra_mares", shapely.affinity.scale(Point(c, y).buffer(1.0, quad_segs=5), 0.47, 0.50), 0.20, 0.27, LABRADO)
    w.placa("molduras@mediano", "piedra_mares", shapely.affinity.scale(Point(c, y).buffer(1.0, quad_segs=5), 0.38, 0.41), 0.27, 0.30, CLARA)
    for x, h in ((-0.20, 0.10), (0.0, 0.16), (0.20, 0.10)):
        w.placa("molduras@mediano", "piedra_mares", [(c + x - 0.10, y - 0.20), (c + x + 0.10, y - 0.20), (c + x, y - 0.02 + h)], 0.30, 0.34, LABRADO)
    for k in (-1, 1):
        w.placa("molduras@grande", "piedra_mares", Point(c + k * 0.56, y + 0.28).buffer(0.13, quad_segs=3), 0, 0.28, LABRADO)
        w.placa("molduras@grande", "piedra_mares", Point(c + k * 0.50, y - 0.34).buffer(0.12, quad_segs=3), 0, 0.26, LABRADO)
    p = w.p(c, 0, 0.17)[:2]
    w.o.torno("molduras", "piedra_mares", p, [(0.13, y + 0.62), (0.09, y + 0.72), (0.17, y + 0.80), (0.20, y + 0.92), (0.16, y + 1.04), (0.0, y + 1.09)], VIEJO, 10)


def reloj_de_torre(w, c, y):
    """El reloj, con su cerco de moldura y el marco de madera."""
    w.placa("molduras", "piedra_mares", shapely.box(c - 1.07, y - 1.07, c + 1.07, y + 1.07).difference(shapely.box(c - 0.86, y - 0.84, c + 0.86, y + 0.84)), 0, 0.10, LABRADO)
    w.placa("molduras@grande", "piedra_mares", shapely.box(c - 1.07, y - 1.07, c + 1.07, y + 1.07).difference(shapely.box(c - 0.98, y - 0.98, c + 0.98, y + 0.98)), 0.10, 0.15, LABRADO)
    w.placa("reloj", "tablas", shapely.box(c - 0.86, y - 0.84, c + 0.86, y + 0.84).difference(Point(c, y).buffer(0.66, quad_segs=8)), 0, 0.06, (0.42, 0.20, 0.10))
    w.placa("reloj", "tablas", Point(c, y).buffer(0.72, quad_segs=8).difference(Point(c, y).buffer(0.64, quad_segs=8)), 0.06, 0.10, (0.36, 0.15, 0.08))
    w.panel("reloj", "pintura", Point(c, y).buffer(0.66, quad_segs=8), 0.03, (0.40, 0.50, 0.53))
    w.placa("reloj@mediano", "pintura", Point(c, y).buffer(0.635, quad_segs=8).difference(Point(c, y).buffer(0.62, quad_segs=8)), 0.03, 0.036, (0.07, 0.08, 0.09))
    # Visto de frente, `u` crece hacia la derecha si el paño mira a la plaza.
    lado = 1.0 if np.cross([*w.d, 0], [*w.n, 0])[2] < 0 else -1.0

    def aguja(q, l0, l1, ancho, que, z):
        a = np.array([math.sin(q) * lado, math.cos(q)])
        n = np.array([a[1], -a[0]]) * ancho / 2
        w.panel(que, "pintura", [np.array([c, y]) + a * l0 - n, np.array([c, y]) + a * l0 + n, np.array([c, y]) + a * l1 + n, np.array([c, y]) + a * l1 - n], z, (0.07, 0.08, 0.09))

    for h in range(12):
        aguja(math.radians(30 * h), 0.47, 0.60, 0.05 if h % 3 else 0.08, "reloj@mediano", 0.034)
    aguja(math.radians(328), -0.10, 0.36, 0.06, "reloj@mediano", 0.045)
    aguja(math.radians(66), -0.12, 0.52, 0.045, "reloj@mediano", 0.055)


def poniente(o):
    """La fachada de poniente: un muro que sube por encima del tejado, con la portada bajo su tejaroz redondo."""
    o.fino = 1.3
    o.manchas = [((OESTE, -13.6, 2.0), (1, 1.6, 3.2), 0.35), ((OESTE, -4.5, 0.8), (1, 2.6, 1.0), 0.35)]
    w = Pared(o, (OESTE, TORRE[3]), (OESTE, SUR), DENTRO)
    u = lambda t: w.de(OESTE, t)  # noqa: E731
    c, y = u(-8.65), 4.45
    puerta = arco(c, 0.08, 3.42, 1.58, "recto")
    ojo = Point(u(-8.77), 8.55)
    redondo = list(ojo.buffer(0.62, quad_segs=6).exterior.coords)[:-1]
    w.muro("cuerpo", CIMIENTO, PARAPETO, [{"forma": puerta, "hondo": 0.45, "jamba": "piedra_mares", "color_jamba": LABRADO}, {"forma": redondo, "hondo": 0.7, "jamba": "piedra_mares", "color_jamba": SILLAR, "fondo": "vidrio", "color": (0.09, 0.09, 0.10)}], TOSCA, "piedra_tosca")
    for a, b, sale in ((0.62, 0.98, 0.06), (0.74, 0.92, 0.12)):
        w.placa("cuerpo", "piedra_mares", ojo.buffer(b, quad_segs=6).difference(ojo.buffer(a, quad_segs=6)), 0, sale, SILLAR)
    sillares(w, "cuerpo", u(-1.05), u(SUR), CIMIENTO, PARAPETO, izq=0.42)
    sillares(w, "cuerpo", u(-13.3), u(-5.4), CIMIENTO, 4.0, izq=0.5, dcha=0.5, quita=(puerta,))
    sillares(w, "cuerpo", u(TORRE[3]), u(-14.4), CIMIENTO, PARAPETO, dcha=0.4, color=VIEJO)
    o.fino, o.manchas = 2.6, []
    reloj_de_sol(w, u(-1.62), u(-0.30), 5.20, 6.98)
    # El remate de teja y el canto que mira a la plaza.
    canto = Pared(o, (OESTE, SUR), (OESTE + GRUESO, SUR), DENTRO)
    canto.muro("cuerpo", CIMIENTO, PARAPETO, (), SILLAR)
    dentro = Pared(o, (OESTE + GRUESO, TORRE[3]), (OESTE + GRUESO, SUR), (OESTE, -9))
    k = lambda t: dentro.de(OESTE + GRUESO, t)  # noqa: E731
    corte = CUMBRE_T + (CUMBRE - PARAPETO) * (SUR + 0.45 - CUMBRE_T) / (CUMBRE - ALERO)
    dentro.panel("cuerpo", "piedra_tosca", [(k(SUR), ALERO - 0.3), (k(SUR), PARAPETO), (k(corte), PARAPETO)], 0, TOSCA)
    hastial = Pared(o, (OESTE + GRUESO + 0.02, TORRE[3]), (OESTE + GRUESO + 0.02, SUR), DENTRO)
    hastial.panel("cuerpo", "piedra_tosca", [(k(-15.5), PARAPETO - 0.2), (k(corte), PARAPETO - 0.2), (k(corte), PARAPETO), (k(CUMBRE_T), CUMBRE), (k(-15.5), en_tejado(-15.5))], 0, TOSCA)
    m, f, b = OESTE + GRUESO / 2, OESTE - 0.22, OESTE + GRUESO + 0.20
    for a, lado in ((f, -1), (b, 1)):
        q = [(a, TORRE[3], PARAPETO + 0.08), (a, SUR + 0.16, PARAPETO + 0.08), (m, SUR + 0.16, PARAPETO + 0.40), (m, TORRE[3], PARAPETO + 0.40)]
        o.faldon("tejado", q, grueso=0.10)
        o.alero(q[0], q[1], (lado, 0))
    o.barra("tejado", "tejado", (m, TORRE[3], PARAPETO + 0.44), (m, SUR + 0.18, PARAPETO + 0.44), 0.26, (0.86, 0.95, 0.95), 0.16)
    # La portada: puerta, dintel con cornisa, nicho y el tejaroz.
    w.panel("puertas", "tablas", puerta, -0.45, (0.17, 0.12, 0.09))
    for a in (-0.40, 0.40):
        for y0, y1 in ((0.25, 1.15), (1.28, 2.25), (2.38, 3.30)):
            w.bloque("puertas@mediano", c + a - 0.29, c + a + 0.29, y0, y1, -0.41, (0.20, 0.14, 0.10), "tablas", desde=-0.45)
    for k in (-1, 1):
        w.bloque("molduras", c + k * 1.10 - 0.24, c + k * 1.10 + 0.24, -0.2, 3.55, 0.16, LABRADO)
        w.bloque("molduras@grande", c + k * 1.10 - 0.29, c + k * 1.10 + 0.29, -0.2, 0.45, 0.22, LABRADO)
        w.bloque("molduras@grande", c + k * 1.10 - 0.29, c + k * 1.10 + 0.29, 3.40, 3.62, 0.24, LABRADO)
    for y0, y1, sale in ((3.55, 3.95, 0.14), (3.95, 4.07, 0.26), (4.07, 4.22, 0.42), (4.22, 4.32, 0.36)):
        w.bloque("molduras", c - 1.62, c + 1.62, y0, y1, sale, LABRADO)
    media = lambda r: shapely.box(c - 4, y, c + 4, y + 4).intersection(Point(c, y).buffer(r, quad_segs=8))  # noqa: E731
    w.placa("cuerpo", "piedra_mares", media(1.42).difference(media(0.98)), 0, 0.14, LABRADO)
    w.panel("cuerpo", "piedra_mares", media(1.0), 0.02, VIEJO)
    for q in np.linspace(math.radians(18), math.radians(162), 7):
        w.placa("molduras@mediano", "piedra_mares", shapely.LineString([(c + 0.18 * math.cos(q), y + 0.1 + 0.18 * math.sin(q)), (c + 0.80 * math.cos(q), y + 0.80 * math.sin(q))]).buffer(0.07, cap_style="round", quad_segs=2), 0.02, 0.09, LABRADO)
    w.placa("molduras@grande", "piedra_mares", shapely.affinity.scale(Point(c, y + 0.40).buffer(0.30, quad_segs=4), 0.8, 1.2), 0.02, 0.16, LABRADO)
    w.placa("cuerpo", "piedra_mares", media(1.86).difference(media(1.52)), 0, 0.95, SILLAR)
    w.placa("tejado", "tejado", media(1.95).difference(media(1.86)), 0, 1.02, (0.86, 0.95, 0.95))
    for q in np.linspace(math.radians(4), math.radians(176), 21):
        p = np.array([c + 1.97 * math.cos(q), y + 1.97 * math.sin(q)])
        teja = [p + 0.115 * np.array([math.cos(q + g), math.sin(q + g)]) for g in np.linspace(-math.pi / 2, math.pi / 2, 6)]
        w.placa("tejas@pequeno", "pintura", teja, 0, 1.10, np.array((0.60, 0.45, 0.32)) * (0.84 + 0.3 * ((int(q * 100) * 7) % 11) / 11))
    for k in (-1, 1):
        w.bloque("molduras", c + k * 1.69 - 0.17, c + k * 1.69 + 0.17, y - 0.42, y, 0.62, SILLAR)
        w.bloque("molduras", c + k * 1.69 - 0.13, c + k * 1.69 + 0.13, y - 0.70, y - 0.42, 0.32, SILLAR)
    w.bloque("terraza", c - 1.35, c + 1.35, -0.30, 0.04, 0.75, CLARA)


def tejados(o):
    v, x = 0.45, OESTE + GRUESO
    a, b = SUR + v, NORTE - v
    # El de la nave: hacia la plaza y hacia el norte, que muere contra la torre.
    o.faldon("tejado", [(x, a, ALERO + 0.10), (ESTE + 0.15, a, ALERO + 0.10), (ESTE + 0.15, CUMBRE_T, CUMBRE + 0.10), (x, CUMBRE_T, CUMBRE + 0.10)])
    o.alero((x, a, ALERO + 0.10), (ESTE + 0.15, a, ALERO + 0.10), (0, 1))
    o.faldon("tejado", [(TORRE[1], b, en_tejado(b) + 0.10), (ESTE + 0.15, b, en_tejado(b) + 0.10), (ESTE + 0.15, CUMBRE_T, CUMBRE + 0.10), (TORRE[1], CUMBRE_T, CUMBRE + 0.10)])
    o.faldon("tejado", [(x, TORRE[3], en_tejado(TORRE[3]) + 0.10), (TORRE[1], TORRE[3], en_tejado(TORRE[3]) + 0.10), (TORRE[1], CUMBRE_T, CUMBRE + 0.10), (x, CUMBRE_T, CUMBRE + 0.10)])
    o.alero((TORRE[1], b, en_tejado(b) + 0.10), (ESTE + 0.15, b, en_tejado(b) + 0.10), (0, -1))
    o.barra("tejado", "tejado", (x, CUMBRE_T, CUMBRE + 0.17), (ESTE + 0.18, CUMBRE_T, CUMBRE + 0.17), 0.30, (0.86, 0.95, 0.95), 0.18)
    # Las dos chimeneas del extremo.
    o.prisma("chimeneas", rect(11.85, 12.75, -1.95, -1.10), 11.6, 13.75, SILLAR)
    o.cornisa("chimeneas", rect(11.85, 12.75, -1.95, -1.10), 13.75, [(0.10, 0.08)], SILLAR)
    cuatro_aguas(o, "chimeneas", 11.85, 12.75, -1.95, -1.10, 13.86, 14.25, 0.08, tejas=False)
    o.prisma("chimeneas", rect(11.10, 11.55, -3.2, -2.8), 12.0, 14.25, (0.16, 0.15, 0.15), "hierro")


def detras(o):
    """El muro del norte, la cabecera, la capilla alta y las dependencias."""
    norte = Pared(o, (TORRE[1], NORTE), (ESTE, NORTE), DENTRO)
    norte.muro("cuerpo", CIMIENTO, en_tejado(NORTE), [ventanuco(norte, norte.de(s, NORTE), 7.6, 8.8, 0.9) for s in (2.6, 6.4, 10.2)], TOSCA, "piedra_tosca")
    for s in (4.4, 8.3, 12.2):
        o.prisma("cuerpo", rect(s - 0.45, s + 0.45, NORTE - 0.75, NORTE), CIMIENTO, 8.6, SILLAR)
        o.cara("cuerpo", "piedra_mares", [(s - 0.45, NORTE - 0.75, 8.6), (s + 0.45, NORTE - 0.75, 8.6), (s + 0.45, NORTE, 9.7), (s - 0.45, NORTE, 9.7)], (0, -1, 1), SILLAR)
    Pared(o, (ESTE, NORTE), (ESTE, 0.7), DENTRO).muro("cuerpo", 0, 0, (), TOSCA, "piedra_tosca", perfil=[(-9.87, CIMIENTO), (9.87, CIMIENTO), (9.87, ALERO), (CUMBRE_T + 9.18, CUMBRE), (-9.87, en_tejado(NORTE))])
    # La cabecera, más baja que la nave, y el cuerpo que se le arrima.
    alta = Polygon([(ESTE, -14.84), (17.67, -12.54), (19.45, -11.71), (19.45, -4.5), (ESTE, -4.5)])
    for w in paredes(o, alta):
        if w.medio[0] > ESTE + 0.1:
            w.muro("cuerpo", CIMIENTO, 13.30, [ventanuco(w, 0.0, 9.0, 10.1, 0.8)] if w.n[0] > 0.8 else (), TOSCA, "piedra_tosca")
            w.bloque("cuerpo", -w.largo / 2, w.largo / 2, 13.08, 13.30, 0.16, SILLAR)
    m, alto = (ESTE, -9.4, 14.75), 13.42
    e = [(ESTE, -15.2, alto), (17.80, -12.95, alto), (19.85, -11.95, alto), (19.85, -4.1, alto), (ESTE, -4.1, alto)]
    p = (16.4, -8.6, 14.75)
    for a, b, c in ((e[0], e[1], None), (e[1], e[2], None), (e[2], e[3], None), (e[3], e[4], None)):
        n = ((a[0] + b[0]) / 2 - 15.5, (a[1] + b[1]) / 2 + 8.8, 6)
        o.cara("tejado", "tejado", [a, b, p] if c is None else [a, b, c, p], n, (0.90, 1.0, 1.0))
        o.alero(a, b, n[:2])
    o.cara("tejado", "tejado", [e[0], p, m], (0, -1, 4), (0.90, 1.0, 1.0))
    o.cara("tejado", "tejado", [e[4], p, m], (0, 1, 4), (0.90, 1.0, 1.0))
    baja = lambda t: 11.50 - (t + 4.5) * 0.41  # noqa: E731
    for a, b in (((ESTE, 0.31), (19.5, 0.31)), ((19.48, -4.5), (19.5, 0.31))):
        w = Pared(o, a, b, (16, -2))
        w.muro("cuerpo", 0, 0, (), (0.80, 0.78, 0.74), "revoco", perfil=[(-w.largo / 2, CIMIENTO - 1.5), (w.largo / 2, CIMIENTO - 1.5), (w.largo / 2, baja(w.b[1])), (-w.largo / 2, baja(w.a[1]))])
    q = [(ESTE, 0.75, baja(0.75) + 0.12), (19.8, 0.75, baja(0.75) + 0.12), (19.8, -4.5, baja(-4.5) + 0.12), (ESTE, -4.5, baja(-4.5) + 0.12)]
    o.faldon("tejado", q)
    o.alero(q[0], q[1], (0, 1))
    o.prisma("cuerpo", rect(ESTE, 19.6, -4.5, -4.30), 11.55, 11.72, (0.84, 0.84, 0.84), base=True)
    casa_del_balcon(o)
    # La capilla alta: un cajón de sillar que asoma por encima de todo.
    alto = (-9.40, -0.95, -30.40, -19.05)
    for w in paredes(o, rect(*alto)):
        lado = "o" if w.n[0] < -0.5 else "e" if w.n[0] > 0.5 else "n" if w.n[1] < -0.5 else "s"
        huecos = [ventanuco(w, w.de(-9.4, -26.4), 13.6, 15.4, 1.2, reja=True)] if lado == "o" else ()
        w.muro("cuerpo", 9.0 if lado == "s" else CIMIENTO, 18.45, huecos, SILLAR)
        w.bloque("cuerpo", -w.largo / 2, w.largo / 2, 14.55, 14.72, 0.06, SILLAR)
    o.cornisa("cuerpo", rect(*alto), 18.35, [(0.12, 0.10), (0.14, 0.24)], SILLAR)
    cuatro_aguas(o, "tejado", *alto, 18.66, 20.45, 0.42)
    o.torno("cuerpo", "piedra_mares", (-5.17, -24.7), [(0.10, 20.4), (0.10, 20.85), (0.20, 21.0), (0.12, 21.2), (0.0, 21.3)], SILLAR, 8)
    # Las dependencias, entre la capilla y la calle de detrás.
    cuerpo = Polygon([(-9.2, -37.39), (-0.95, -37.35), (-0.95, -34.9), (1.45, -32.1), (1.57, -22.3), (-0.95, -22.3), (-0.95, -30.4), (-9.3, -30.4)])
    for w in paredes(o, cuerpo):
        n = max(1, round(w.largo / 3.4))
        huecos = [ventanuco(w, (k + 0.5) * w.largo / n - w.largo / 2, h, h + 1.2, 0.8, 0.3) for k in range(n) for h in (1.6, 6.4)] if w.largo > 5 and (w.n[1] < -0.5 or w.n[0] > 0.5) else ()
        w.muro("cuerpo", CIMIENTO - 2.0, 10.60, huecos, TOSCA, "piedra_tosca")
    for q, n in (([(-9.7, -37.8, 10.62), (0.0, -37.8, 10.62), (0.0, -30.4, 12.5), (-9.7, -30.4, 12.5)], (0, -1)), ([(1.95, -37.8, 10.62), (1.95, -22.0, 10.62), (-0.95, -22.0, 11.6), (-0.95, -37.8, 11.6)], (1, 0))):
        o.faldon("tejado", q)
        o.alero(q[0], q[1], n)


def casa_del_balcon(o):
    """La casa ocre que cierra la terraza por levante: alero de teja sobre canes, un balcón y nada más."""
    ocre, x0, x1, t0, t1, alero, m = (0.80, 0.68, 0.50), 12.50, 22.20, 0.31, 5.60, 8.15, 17.35
    y = lambda s: alero + (1 - abs(s - m) / (m - x0)) * 2.0  # noqa: E731
    for a, b in (((x0, t0), (x0, t1)), ((x0, t1), (x1, t1)), ((x1, t1), (x1, t0))):
        w = Pared(o, a, b, (m, 3))
        if a[0] != b[0]:
            w.muro("cuerpo", 0, 0, (), (0.74, 0.70, 0.62), "revoco", perfil=[(-w.largo / 2, CIMIENTO - 1.6), (w.largo / 2, CIMIENTO - 1.6), (w.largo / 2, y(b[0])), (0, y(m)), (-w.largo / 2, y(a[0]))])
            continue
        huecos = []
        if a[0] == x0:
            u = w.de(x0, 2.55)
            huecos = [w.ventana(u, 5.12, 7.26, 1.02, 0.30), w.puerta(w.de(x0, 3.9), -0.42, 1.75, 0.95, "recto", 0.22, (0.20, 0.27, 0.22), False)]
            w.bloque("cuerpo", u - 0.85, u + 0.85, 4.98, 5.12, 0.55, SILLAR)
            for h in (5.20, 6.18):
                w.bloque("rejas@mediano", u - 0.82, u + 0.82, h, h + 0.035, 0.52, HIERRO, "hierro", desde=0.49)
            for d in np.linspace(-0.80, 0.80, 15):
                o.barra("rejas@pequeno", "hierro", w.p(u + d, 5.12, 0.505), w.p(u + d, 6.19, 0.505), 0.018, HIERRO)
            for d in (-0.81, 0.81):
                for h in (5.21, 6.19):
                    o.barra("rejas@mediano", "hierro", w.p(u + d, h, 0.0), w.p(u + d, h, 0.51), 0.03, HIERRO)
            for t in (0.7, 2.2, 3.7, 5.2):
                o.barra("canes@mediano", "tablas", (x0, t, alero - 0.12), (x0 - 0.62, t, alero - 0.02), 0.13, (0.42, 0.34, 0.26), 0.20)
        w.muro("cuerpo", CIMIENTO - 1.6, alero, huecos, ocre, "revoco")
    for a, k in ((x0 - 0.72, -1), (x1 + 0.35, 1)):
        q = [(a, t0, y(a) + 0.12), (a, t1 + 0.12, y(a) + 0.12), (m, t1 + 0.12, y(m) + 0.12), (m, t0, y(m) + 0.12)]
        o.faldon("tejado", q)
        o.alero(q[0], q[1], (k, 0))
    o.barra("tejado", "tejado", (m, t0, y(m) + 0.19), (m, t1 + 0.14, y(m) + 0.19), 0.28, (0.86, 0.95, 0.95), 0.16)


# ---------------------------------------------------------------- la torre


def torre(o):
    s0, s1, t0, t1 = TORRE
    c = lambda m=0.0: rect(s0 - m, s1 + m, t0 - m, t1 + m)  # noqa: E731
    cs, ct = (s0 + s1) / 2, (t0 + t1) / 2
    for w in paredes(o, c()):
        pide = CIMIENTO if w.n[0] < -0.5 or w.n[1] < -0.5 else 8.0
        w.muro("torre", pide, 15.45, (), TOSCA, "piedra_tosca")
        # De sillar, las esquinas y los paños de abajo; de mampostería, el centro de los dos de arriba.
        h = w.largo / 2
        sillares(w, "torre", -h, h, pide, 7.0)
        for y0, y1 in ((7.2, 11.0), (11.25, 15.45)):
            sillares(w, "torre", -h, -h + 1.15, y0, y1, dcha=0.45)
            sillares(w, "torre", h - 1.15, h, y0, y1, izq=0.45)
            w.bloque("torre", -h, h, y0, y0 + 0.4, 0.025, SILLAR)
            w.bloque("torre", -h, h, y1 - 0.4, y1, 0.025, SILLAR)
        # El cuerpo de campanas.
        huecos = []
        for u in (-0.90, 0.90):
            f = arco(u, 16.05, 18.52, 1.05, "medio")
            huecos.append({"forma": f, "hondo": 0.85})
            w.panel("campanas", "hueco", f, -0.86, OSCURO)
            w.aro("torre", f, 0.16, 0.05, SILLAR, pie=17.9)
            w.bloque("molduras@grande", u - 0.68, u + 0.68, 17.86, 17.98, 0.07, SILLAR)
            o.torno("campanas@mediano", "hierro", w.p(u, 0, -0.52)[:2], [(0.31, 16.75), (0.24, 16.95), (0.17, 17.35), (0.10, 17.45), (0.0, 17.48)], (0.22, 0.19, 0.13), 10)
        w.muro("torre", 15.45, 19.42, huecos, SILLAR)
        # Canes bajo el balcón corrido.
        for u in np.linspace(-h + 0.15, h - 0.15, 9):
            w.placa("canes@grande", "piedra_mares", shapely.box(u - 0.13, 19.42, u + 0.13, 19.74), 0, 0.56, SILLAR)
            w.placa("canes@mediano", "piedra_mares", shapely.box(u - 0.13, 19.20, u + 0.13, 19.42), 0, 0.28, SILLAR)
    for y in (6.98, 11.03, 15.40):
        o.cornisa("torre", c(), y, [(0.10, 0.07), (0.10, 0.13)], SILLAR)
    o.cornisa("torre", c(), 19.74, [(0.10, 0.62), (0.12, 0.74)], SILLAR)
    o.tapa("torre", "piedra_mares", c(0.70), 19.965, (0.84, 0.82, 0.80))
    for w in paredes(o, c(0.64)):
        w.balaustrada(19.96, 0.74, 0.26, 0.0, 0.22, SILLAR, pilares=2.4)
    # La torrecilla de la escalera, en la esquina de poniente.
    p = (-18.05, -16.25)
    o.torno("torre", "piedra_mares", p, [(0.76, 19.9), (0.76, 22.0), (0.90, 22.05), (0.90, 22.17), (0.74, 22.19), (0.68, 22.45), (0.48, 22.70), (0.0, 22.84)], SILLAR, 12)
    cruz(o, *p, 22.80, 0.62)
    # El tambor de ocho lados.
    r, base = 3.12, 19.96
    for k, w in enumerate(paredes(o, poligono(cs, ct, r))):
        f = arco(0.0, 21.0, 23.10, 1.05, "medio")
        w.panel("campanas", "hueco", f, -0.72, OSCURO)
        w.muro("torre", base, 23.62, [{"forma": f, "hondo": 0.7}], SILLAR)
        w.aro("torre", f, 0.16, 0.05, SILLAR)
        if k == 0:
            o.torno("campanas@mediano", "hierro", w.p(0, 0, -0.45)[:2], [(0.36, 21.55), (0.27, 21.8), (0.19, 22.2), (0.0, 22.32)], (0.22, 0.19, 0.13), 10)
    y = o.cornisa("torre", Polygon(poligono(cs, ct, r)), 23.58, [(0.08, 0.08), (0.12, 0.22), (0.06, 0.10)], SILLAR)
    # La cúpula, de ocho paños de sillar, con el perfil que se recorta en el cielo de la foto.
    perfil = [(2.93, y), (2.90, 24.40), (2.86, 24.90), (2.76, 25.20), (2.63, 25.50), (2.46, 25.80), (2.27, 26.10), (2.04, 26.40), (1.72, 26.72)]
    for (r0, y0), (r1, y1) in zip(perfil[:-1], perfil[1:]):
        o.tronco("cupula", poligono(cs, ct, r0), poligono(cs, ct, r1), y0, y1, VIEJO)
    # El balconcillo, la linterna y la jarra del remate.
    y = o.cornisa("cupula", Polygon(poligono(cs, ct, 1.60)), 26.70, [(0.08, 0.08), (0.10, 0.16)], SILLAR)
    for w in paredes(o, poligono(cs, ct, 1.66)):
        w.balaustrada(y, 0.74, 0.22, 0.0, 0.14, SILLAR, pilares=9)
    for k, w in enumerate(paredes(o, poligono(cs, ct, 0.98))):
        # Un arco abierto y otro ciego.
        f = arco(0.0, y + 0.45, 28.85, 0.44, "medio", 5)
        w.panel("cupula", "piedra_mares" if k % 2 else "hueco", f, -0.10 if k % 2 else -0.22, VIEJO if k % 2 else OSCURO)
        w.muro("cupula", y, 29.22, [{"forma": f, "hondo": 0.1 if k % 2 else 0.2}], SILLAR)
        w.aro("cupula", f, 0.06, 0.03, SILLAR, pie=28.62)
    y = o.cornisa("cupula", Polygon(poligono(cs, ct, 0.98)), 29.18, [(0.08, 0.07), (0.10, 0.17)], SILLAR)
    o.tronco("cupula", poligono(cs, ct, 1.02), poligono(cs, ct, 0.97), y, 29.62, VIEJO)
    for (r0, y0), (r1, y1) in zip([(0.97, 29.62), (0.82, 29.90), (0.59, 30.18), (0.22, 30.44)][:-1], [(0.82, 29.90), (0.59, 30.18), (0.22, 30.44)]):
        o.tronco("cupula", poligono(cs, ct, r0), poligono(cs, ct, r1), y0, y1, VIEJO)
    o.torno("cupula", "piedra_mares", (cs, ct), [(0.22, 30.42), (0.17, 30.58), (0.165, 30.76), (0.22, 30.92), (0.30, 31.04), (0.31, 31.12), (0.24, 31.18), (0.0, 31.20)], VIEJO, 12)
    o.barra("veleta", "hierro", (cs, ct, 31.1), (cs, ct, 34.95), 0.05, (0.62, 0.62, 0.62))
    for q in (0.0, math.pi / 2):
        d = np.array([math.cos(q), math.sin(q)]) * 0.36
        o.barra("veleta@grande", "hierro", (cs - d[0], ct - d[1], 32.15), (cs + d[0], ct + d[1], 32.15), 0.025, HIERRO)
    o.barra("veleta@grande", "hierro", (cs - 0.42, ct, 32.75), (cs + 0.42, ct, 32.75), 0.03, HIERRO, 0.10)
    # El cuerpo bajo de sillar que se arrima a la torre por la explanada.
    bajo = rect(-20.75, s0, -21.9, -15.75)
    o.prisma("cuerpo", bajo, CIMIENTO, 2.55, SILLAR, tapa=False)
    o.cara("cuerpo", "piedra_mares", [(-20.9, -22.0, 2.55), (-20.9, -15.6, 2.55), (s0, -15.6, 2.95), (s0, -22.0, 2.95)], (-0.2, 0, 1), SILLAR)
    o.cara("cuerpo", "piedra_mares", [(-20.75, -15.75, 2.55), (s0, -15.75, 2.55), (s0, -15.75, 2.95)], (0, 1, 0), SILLAR)


def cruz(o, s, t, y, alto):
    o.barra("veleta@grande", "hierro", (s, t, y), (s, t, y + alto), 0.04, HIERRO)
    o.barra("veleta@grande", "hierro", (s - alto * 0.26, t, y + alto * 0.68), (s + alto * 0.26, t, y + alto * 0.68), 0.04, HIERRO)


# ---------------------------------------------------------------- la terraza


def grada(o, forma, encima, y, alto, borde=0.27):
    """Un peldaño: el canto de piedra labrada y la huella de cantos. `encima`, lo que tapan los de arriba."""
    o.prisma("escaleras", forma, y - alto - 0.45, y, (0.86, 0.87, 0.91), tapa=False)
    ve = forma.difference(encima) if encima is not None else forma
    canto = ve.intersection(forma.difference(forma.buffer(-borde, join_style="mitre")))
    o.tapa("escaleras", "piedra_mares", canto, y, (0.88, 0.90, 0.95))
    o.tapa("escaleras", "losa_cantos", ve.difference(canto), y, (0.94, 0.95, 0.96))


def umbral(o, a, b, y):
    """El canto de piedra en que acaba la terraza, donde empieza la escalera."""
    o.prisma("escaleras", rect(a, b, MURO - 0.32, MURO + 0.01), y - 0.4, y + 0.012, (0.88, 0.90, 0.95))


def graons(o):
    """Es Graons: trece peldaños que bajan de la puerta a la plaza y se abren por los dos lados."""
    n, alto, huella, y0 = 13, 0.129, 0.52, -0.47
    a, b = -9.42, -3.98
    encima = None
    umbral(o, a, b, y0)
    for k in range(1, n + 1):
        t, y = MURO + huella * k, y0 - alto * k
        if k <= 4:
            g = rect(a, b, MURO - 0.05, t)
        else:
            m = k - 4
            g = Polygon([(a - 0.55 - 0.62 * m, MURO - 0.02), (a - 0.02 * m, t), (b - 0.03 * m, t), (b + 0.55 + 0.60 * m, MURO - 0.02)])
        grada(o, g, encima, y, alto)
        o.choca(a, b, MURO - 0.05, t, y, y - 0.5)
        if k > 4:
            v = np.array(g.exterior.coords)
            for (s0, t0), (s1, t1) in ((v[0], v[1]), (v[3], v[2])):
                for f in (0.25, 0.75) if k < 9 else (0.17, 0.5, 0.83):
                    p = 0.25 if k < 9 else 0.17
                    s = s0 + (s1 - s0) * f
                    o.choca(s - abs(s1 - s0) * p, s + abs(s1 - s0) * p, MURO - 0.02, MURO + (t1 - t0) * f, y, y - 0.4)
        encima = g if encima is None else encima.union(g)


def rectoria(o):
    """La escalinata de poniente: ocho peldaños desde la explanada y el último alto, hasta la calle; con su pasamanos."""
    n, alto, huella, y0, t0, a, b = 8, 0.151, 0.46, -1.10, 4.60, -37.55, -26.18
    encima = rect(a, b, t0 - 3, t0)
    # El canto de arriba, que recoge los cantos de la explanada.
    o.prisma("escaleras", rect(a, b, t0 - 0.30, t0 + 0.02), y0 - 0.5, y0 + 0.02, (0.95, 0.94, 0.94))
    for k in range(1, n + 1):
        t, y = t0 + huella * k, y0 - alto * k
        g = rect(a, b if k < n - 1 else b + 1.35, t0, t) if k < n - 1 else Polygon([(a, t0), (b, t0), (b, MURO + 0.02), (b + 1.35, MURO + 0.02), (b + 1.35, t), (a, t)])
        grada(o, g, encima, y, alto)
        o.choca(a, b, t0, t, y, y - 0.5)
        encima = encima.union(g)
    o.choca(a, b, t0 - 1.0, t0, y0, y0 - 0.8)
    s = -30.6
    alto_en = lambda t: y0 - alto * max(0.0, (t - t0) / huella)  # noqa: E731
    for d in (-0.20, 0.20):
        p = [(s + d, t, alto_en(t) + 0.92) for t in (t0 - 0.25, t0 + 1.75, t0 + 3.70)]
        for q, r in zip(p[:-1], p[1:]):
            o.barra("barandas@mediano", "hierro", q, r, 0.04, (0.20, 0.13, 0.10))
    for t in (t0 - 0.25, t0 + 1.75, t0 + 3.70):
        y = alto_en(t)
        o.barra("barandas@mediano", "hierro", (s, t, y - 0.1), (s, t, y + 0.70), 0.045, (0.20, 0.13, 0.10))
        for d in (-1, 1):
            o.barra("barandas@pequeno", "hierro", (s, t, y + 0.70), (s + d * 0.20, t, y + 0.92), 0.035, (0.20, 0.13, 0.10))


def levante(o):
    """La escalera de levante y la rampa, contra la casa ocre."""
    n, alto, huella, y0, a = 8, 0.154, 0.42, -0.47, 6.28
    encima = None
    umbral(o, a, 10.55, y0)
    for k in range(1, n + 1):
        t, y = MURO + huella * k, y0 - alto * k
        g = rect(a - (0.35 if k >= n - 1 else 0), 10.55, MURO - 0.05, t)
        grada(o, g, encima, y, alto)
        o.choca(a, 10.55, MURO - 0.05, t, y, y - 0.5)
        encima = g if encima is None else encima.union(g)
    s0, s1, t0, t1, h0, h1 = 10.95, 12.20, 5.4, 14.5, -0.34, -1.78
    y = lambda t: h0 + (h1 - h0) * (t - t0) / (t1 - t0)  # noqa: E731
    o.cara("rampa", "hierro", [(s0, t0, y(t0)), (s1, t0, y(t0)), (s1, t1, y(t1)), (s0, t1, y(t1))], (0, 0, 1), (0.23, 0.23, 0.24))
    for s in (s0, s1):
        for t in np.linspace(t0, t1, 7):
            o.barra("barandas@mediano", "hierro", (s, t, y(t) - 0.35), (s, t, y(t) + 0.95), 0.045, (0.13, 0.13, 0.14))
        for h in (0.02, 0.50, 0.95):
            o.barra("barandas@mediano", "hierro", (s, t0, y(t0) + h), (s, t1, y(t1) + h), 0.045 if h else 0.09, (0.13, 0.13, 0.14))
    for q in np.linspace(t0, t1, 9)[:-1]:
        o.choca(s0, s1, q, q + (t1 - t0) / 8, y(q + 0.5), y(q) - 0.8)


def pilar(o, s, t, abajo, fuste, remate, lado=0.44):
    """Un pilar de la terraza, con lo que queda de su jarrón."""
    m = lado / 2
    o.prisma("terraza", rect(s - m - 0.05, s + m + 0.05, t - m - 0.05, t + m + 0.05), abajo, abajo + 0.45, VIEJO)
    o.prisma("terraza", rect(s - m, s + m, t - m, t + m), abajo, fuste - 0.12, SILLAR)
    o.cornisa("terraza", rect(s - m, s + m, t - m, t + m), fuste - 0.12, [(0.06, 0.03), (0.06, 0.06)], SILLAR)
    k = (remate - fuste) / 0.5
    o.torno("terraza", "piedra_mares", (s, t), [(0.13, fuste), (0.09, fuste + 0.07 * k), (0.12, fuste + 0.12 * k), (0.21, fuste + 0.24 * k), (0.19, fuste + 0.38 * k), (0.08, fuste + 0.48 * k), (0.0, remate)], (0.62, 0.62, 0.64), 9)
    o.choca(s - m, s + m, t - m, t + m, remate, abajo)


def suelo_de_cantos(o, ss, tt):
    for a, b in zip(ss[:-1], ss[1:]):
        for c, d in zip(tt[:-1], tt[1:]):
            e = 1e-6 if b <= BORDE + 0.01 else 0.0
            q = [(x, y, suelo_terraza(x - e, y)) for x, y in ((a, c), (b, c), (b, d), (a, d))]
            for i in ((0, 1, 2), (0, 2, 3)):
                o.cara("terraza", "losa_cantos", [q[k] for k in i], (0, 0, 1), (0.97, 0.96, 0.94))
            o.choca(a, b, c, d, suelo_terraza((a + b) / 2 - e, (c + d) / 2), -3.0)


def terraza(o):
    # El suelo de cantos, con sus cajas: la franja de la plaza y lo que la explanada baja hasta su escalinata.
    suelo_de_cantos(o, np.linspace(BORDE, OESTE - 0.02, 5), np.linspace(-3.5, MURO - 0.05, 12))
    suelo_de_cantos(o, np.linspace(OESTE - 0.02, 12.5, 15), np.linspace(SUR - 0.1, MURO - 0.05, 8))
    suelo_de_cantos(o, np.linspace(-37.55, BORDE, 7), np.linspace(-3.5, 4.57, 9))
    # El muro, a los dos lados de es Graons, con sus losas por remate.
    for a, b in ((-25.7, -9.62), (-3.78, 6.02)):
        w = Pared(o, (a, MURO), (b, MURO), (0, 0))
        w.muro("terraza", -3.3, -0.50, (), (1.0, 0.97, 0.97), "piedra_tosca")
        o.prisma("terraza", rect(a, b, MURO - 0.52, MURO + 0.05), -0.50, -0.40, (0.90, 0.90, 0.92), base=True)
        o.cara("terraza", "piedra_tosca", [(a, MURO - 0.46, -1.2), (b, MURO - 0.46, -1.2), (b, MURO - 0.46, -0.5), (a, MURO - 0.46, -0.5)], (0, -1, 0), TOSCA)
        o.choca(a, b, MURO - 0.46, MURO, -0.40, -3.3)
    # Lo que sujeta la franja por poniente, junto a la escalinata de la rectoría.
    w = Pared(o, (BORDE - 0.02, 0.0), (BORDE - 0.02, MURO), (0, 4))
    w.muro("terraza", -3.3, -0.44, (), TOSCA, "piedra_tosca")
    o.prisma("terraza", rect(BORDE - 0.05, BORDE + 0.40, 0.0, MURO), -0.60, -0.435, (0.90, 0.90, 0.92))
    # Los tres peldaños sueltos por los que se sube de una a otra.
    for k in range(3):
        g = rect(BORDE - 1.20 + 0.36 * k, BORDE, 2.7, 4.45)
        o.prisma("terraza", g, -1.6, -0.94 + 0.16 * k, (0.90, 0.89, 0.88))
        o.choca(BORDE - 1.20 + 0.36 * k, BORDE, 2.7, 4.45, -0.94 + 0.16 * k, -1.8)
    pilar(o, -25.90, MURO - 0.22, -3.2, 0.02, 0.58, 0.54)
    pilar(o, -9.65, MURO - 0.20, -2.6, -0.14, 0.32)
    pilar(o, -3.76, MURO - 0.20, -2.4, -0.16, 0.30)
    # El de levante lleva encima un trozo de columna.
    o.prisma("terraza", rect(5.78, 6.28, MURO - 0.46, MURO + 0.04), -2.4, -0.05, SILLAR)
    o.torno("terraza", "piedra_mares", (6.03, MURO - 0.21), [(0.30, -0.05), (0.27, 0.05), (0.22, 0.12), (0.21, 0.34), (0.29, 0.44), (0.31, 0.56), (0.0, 0.58)], (0.55, 0.53, 0.52), 10)
    o.choca(5.78, 6.28, MURO - 0.46, MURO + 0.04, 0.5, -2.4)
    # La grada de la portada, el contrafuerte de tejadillo en punta y el busto del compositor.
    o.prisma("terraza", rect(-8.30, -3.55, SUR, 1.78), -0.5, 0.02, CLARA)
    o.prisma("terraza", rect(-7.0, -4.8, SUR, 0.62), 0.0, 0.16, CLARA)
    o.choca(-8.30, -3.55, SUR, 1.78, 0.02, -0.5)
    c = rect(9.15, 11.65, 0.7, 3.45)
    o.prisma("terraza", c, -0.6, 1.36, (0.97, 0.92, 0.88), tapa=False)
    o.tronco("terraza", list(c.buffer(0.04, join_style="mitre").exterior.coords)[:-1], [(10.4, 2.07)] * 4, 1.36, 2.72, (1.0, 0.92, 0.88))
    o.choca(9.15, 11.65, 0.7, 3.45, 2.0, -0.6)
    busto(o, 8.55, 4.35, suelo_terraza(8.55, 4.35))
    for s in (-9.70, -2.05):
        maceta(o, s, 1.25, suelo_terraza(s, 1.25))


def busto(o, s, t, y):
    """El busto de bronce del compositor, sobre su peana blanca."""
    o.prisma("busto", rect(s - 0.34, s + 0.34, t - 0.26, t + 0.26), y - 0.2, y + 1.02, (0.96, 0.95, 0.93), "revoco")
    w = Pared(o, (s - 0.34, t + 0.26), (s + 0.34, t + 0.26), (s, t))
    w.bloque("busto@mediano", -0.20, 0.20, y + 0.58, y + 0.80, 0.012, (0.30, 0.10, 0.08), "pintura")
    bronce, b = (0.13, 0.15, 0.12), y + 1.02
    o.torno("busto", "hierro", (s, t), [(0.24, b), (0.30, b + 0.16), (0.33, b + 0.36), (0.27, b + 0.50), (0.12, b + 0.58), (0.085, b + 0.66)], bronce, 12)
    for d in (-1, 1):
        o.torno("busto", "hierro", (s + d * 0.24, t), [(0.0, b + 0.05), (0.12, b + 0.12), (0.13, b + 0.36), (0.07, b + 0.50), (0.0, b + 0.52)], bronce, 8)
        o.barra("busto@mediano", "hierro", (s + d * 0.27, t + 0.05, b + 0.16), (s + d * 0.12, t + 0.30, b + 0.12), 0.09, bronce)
    o.torno("busto", "hierro", (s, t + 0.02), [(0.085, b + 0.62), (0.125, b + 0.72), (0.135, b + 0.84), (0.10, b + 0.95), (0.0, b + 0.99)], bronce, 10)
    o.choca(s - 0.34, s + 0.34, t - 0.26, t + 0.26, y + 1.9, y - 0.2)


def maceta(o, s, t, y):
    """Una jardinera de piedra con su cica."""
    o.prisma("macetas@grande", rect(s - 0.42, s + 0.42, t - 0.24, t + 0.24), y + 0.06, y + 0.42, CLARA)
    o.prisma("macetas@grande", rect(s - 0.34, s + 0.34, t - 0.18, t + 0.18), y, y + 0.06, VIEJO)
    for k in range(22):
        q, sube = k * 2.399, 0.30 + 0.34 * ((k * 37) % 22) / 22
        d = np.array([math.cos(q), math.sin(q)])
        p = [np.array([s, t, y + 0.42]), np.array([*(np.array([s, t]) + d * 0.32), y + 0.46 + sube]), np.array([*(np.array([s, t]) + d * 0.62), y + 0.34 + sube * 0.8])]
        n = np.array([-d[1], d[0], 0]) * 0.055
        for a, b in zip(p[:-1], p[1:]):
            for lado in (1, -1):
                o.cara("macetas@mediano", "follaje", [a - n, a + n, b + n * 0.7, b - n * 0.7], (0, 0, lado), (0.13, 0.22, 0.08))
    o.choca(s - 0.42, s + 0.42, t - 0.24, t + 0.24, y + 0.45, y)


def explanada(o):
    """El suelo de cantos de poniente, delante de la puerta: el terreno ya está a su altura."""
    f = suelo("esglesia")
    g = Polygon([(-37.55, -3.5), (OESTE - 0.02, -3.5), (OESTE - 0.02, -15.75), (-20.75, -15.75), (-20.75, -17.0), (-31.6, -17.0), (-32.3, -6.6), (-37.55, -6.3)])
    manto(o, "terraza", "losa_cantos", g, lambda a, b: f(a, b) - o.alza, 0.175, (0.97, 0.96, 0.94))


def modelo():
    at, _ = sitio("esglesia")
    o = Obra(alza=CERO - relieve().alto(*at))
    costado(o)
    poniente(o)
    tejados(o)
    detras(o)
    torre(o)
    terraza(o)
    graons(o)
    rectoria(o)
    levante(o)
    explanada(o)
    o.choca(OESTE, ESTE, NORTE, SUR, 13.0, -2)
    o.choca(6.4, ESTE, SUR, 0.7, 11.4, -2)
    o.choca(TORRE[0], TORRE[1], TORRE[2], TORRE[3], 23.6, -2)
    o.choca(-20.75, TORRE[0], -21.9, -15.75, 2.7, -1)
    o.choca(-9.4, -0.95, -30.4, NORTE, 19.5, -2)
    o.choca(-9.25, 1.5, -37.3, -30.4, 11.0, -3)
    o.choca(-0.95, 1.5, -30.4, -22.3, 11.0, -3)
    o.choca(ESTE, 19.45, -12.5, 0.31, 11.5, -2)
    o.choca(ESTE, 22.2, 0.31, 5.6, 9.0, -3)
    # De noche, tres focos bajos en la terraza alumbran la fachada. A ojo.
    o.luces += [(s, SUR + 1.7, 0.5, 190000) for s in (-13.0, -2.5, 8.0)]
    return o
