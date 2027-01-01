"""El santuario de Cura, en lo alto del Puig de Randa.

Medido: la planta (Catastro), las alturas de los cuerpos (láser del IGN) y el relieve, que cae más de 2 m hacia la
hospedería. Visto en fotos: la fachada de la iglesia con su espadaña y su porche, las galerías de arcos, la hospedería de
piedra con postigos verdes, el portal barroco con la cruz, el pozo y los arcos del jardín.
`s` va del oeste al aparcamiento del este; `t`, del camino del norte a la hospedería del sur. La altura 0 es la del patio
de la iglesia.
"""
import math

import numpy as np
from shapely.geometry import Polygon

import planta
from obra import CIMIENTO, OSCURO, VIDRIO, Obra, Pared, arco, casa, cipres, manto, paredes, poligono, rect

PIEDRA = (1.0, 0.96, 0.84)
CLARO = (1.00, 1.00, 0.96)
REVOCO = (0.92, 0.84, 0.70)
VERDE = (0.10, 0.40, 0.24)
FILAS = [(1.1, 2.5, 1.0), (4.6, 5.9, 1.0)]


def galeria(o, a, b, fuera_de, alto, paso, suelo=0.0, hondo=2.8, ancho=0.55, color=REVOCO):
    """Arcos de medio punto sobre columnas, con su alero de teja."""
    w = Pared(o, a, b, fuera_de)
    n = max(2, round(w.largo / paso))
    luz = w.largo / n
    huecos = [{"forma": arco(-w.largo / 2 + (k + 0.5) * luz, suelo + CIMIENTO, suelo + alto - 0.75, luz - ancho, "medio", 9), "hondo": 0.42} for k in range(n)]
    w.muro("galerias", suelo + CIMIENTO, suelo + alto, huecos, color, "revoco")
    for h in huecos:
        w.aro("galerias", h["forma"], 0.14, 0.05, CLARO, pie=suelo + 2.2)
    for k in range(n + 1):
        u = min(max(-w.largo / 2 + k * luz, -w.largo / 2 + 0.2), w.largo / 2 - 0.2)
        w.bloque("galerias", u - ancho / 2, u + ancho / 2, suelo + 2.0, suelo + 2.2, 0.10, CLARO)
        w.bloque("galerias", u - ancho / 2, u + ancho / 2, suelo + CIMIENTO, suelo + 0.35, 0.08, CLARO)
        c = w.p(u, 0, -0.2)[:2]
        o.choca(c[0] - 0.28, c[0] + 0.28, c[1] - 0.28, c[1] + 0.28, suelo + alto, suelo - 1)
    p, q = w.p(-w.largo / 2 - 0.1, suelo + alto - 0.1, 0.4), w.p(w.largo / 2 + 0.1, suelo + alto - 0.1, 0.4)
    r, s = w.p(w.largo / 2 + 0.1, suelo + alto + 0.75, -hondo), w.p(-w.largo / 2 - 0.1, suelo + alto + 0.75, -hondo)
    o.faldon("galerias", [np.add(v, (0, 0, 0.16)) for v in (p, q, r, s)])
    o.alero(np.add(p, (0, 0, 0.16)), np.add(q, (0, 0, 0.16)), w.n)
    return w


def iglesia(o):
    """Fachada de levante: muro de mampostería, porche con su tejadillo, ojo y espadaña."""
    s0, s1, t0, t1 = -3.9, 13.5, -4.7, 7.6
    alero, cumbre = 8.6, 10.6
    w = Pared(o, (s1, t0), (s1, t1), (0, 0))
    h = w.largo / 2
    ojo = [(0.55 * math.cos(q), 7.1 + 0.55 * math.sin(q)) for q in np.linspace(0, 2 * math.pi, 18, endpoint=False)]
    perfil = [(-h, CIMIENTO), (h, CIMIENTO), (h, 9.0), (h - 0.9, 9.0), (1.15, 11.0), (-1.15, 11.0), (-h + 0.9, 9.0), (-h, 9.0)]
    w.muro("iglesia", 0, 0, [{"forma": ojo, "hondo": 0.5, "fondo": "vidrio", "color": VIDRIO}], PIEDRA, "piedra_mamposteria", perfil=perfil)
    w.aro("iglesia", ojo, 0.22, 0.08, CLARO)
    for (u0, y0), (u1, y1) in zip(perfil[2:-1], perfil[3:]):
        o.barra("iglesia", "piedra_mares", w.p(u0, y0, -0.25), w.p(u1, y1, -0.25), 0.62, CLARO, 0.16)
    for q in (-1, 1):
        a, b = sorted((q * h, q * (h - 0.9)))
        w.bloque("iglesia", a, b, 9.0, 9.9, 0.0, PIEDRA, desde=-0.7)
        w._reves("iglesia", a, b, 9.0, 9.9, -0.7, PIEDRA)
        c = w.p(q * (h - 0.45), 0, -0.35)[:2]
        o.cornisa("iglesia", rect(c[0] - 0.35, c[0] + 0.35, c[1] - 0.45, c[1] + 0.45), 9.9, [(0.12, 0.10)], CLARO)
    # La espadaña, con su campana.
    arcada = arco(0, 11.7, 13.3, 0.95, "medio", 8)
    cuerpo = Polygon(arco(0, 11.0, 14.2, 2.1, "medio", 10)).difference(Polygon(arcada))
    w.placa("iglesia", "piedra_mares", cuerpo, -0.65, 0.0, CLARO)
    Pared(o, w.a - w.n * 0.65, w.b - w.n * 0.65, w.medio + w.n).panel("iglesia", "piedra_mares", cuerpo, 0, CLARO)
    o.torno("campanas@mediano", "hierro", w.p(0, 0, -0.32)[:2], [(0.36, 12.0), (0.26, 12.3), (0.18, 12.75), (0, 12.9)], (0.34, 0.28, 0.18), 12)
    c = w.p(0, 0, -0.32)[:2]
    o.barra("iglesia", "hierro", (*c, 14.1), (*c, 15.0), 0.06, (0.2, 0.2, 0.2))
    o.barra("iglesia", "hierro", (c[0], c[1] - 0.25, 14.7), (c[0], c[1] + 0.25, 14.7), 0.06, (0.2, 0.2, 0.2))
    # El porche.
    p = Pared(o, (s1 + 2.7, t0 + h - 3.1), (s1 + 2.7, t0 + h + 3.1), (0, 1))
    p.muro("iglesia", CIMIENTO, 4.0, [p.puerta(0, 0.12, 2.9, 1.8, "recto", 0.4, (0.24, 0.17, 0.12))], (0.95, 0.90, 0.80))
    for t in (t0 + h - 3.1, t0 + h + 3.1):
        Pared(o, (s1, t), (s1 + 2.7, t), (s1, t0 + h)).muro("iglesia", CIMIENTO, 4.0, (), (0.95, 0.90, 0.80))
    o.faldon("iglesia", [(s1 + 3.05, t0 + h - 3.5, 4.05), (s1 + 3.05, t0 + h + 3.5, 4.05), (s1, t0 + h + 3.5, 5.0), (s1, t0 + h - 3.5, 5.0)])
    o.alero((s1 + 3.05, t0 + h - 3.45, 4.05), (s1 + 3.05, t0 + h + 3.45, 4.05), (1, 0))
    o.choca(s1, s1 + 2.7, t0 + h - 3.1, t0 + h + 3.1, 4.4)
    for v in paredes(o, rect(s0, s1, t0, t1)):
        if abs(v.n[1]) > 0.5:
            huecos = [{"forma": arco(u, 5.6, 7.4, 0.9, "medio"), "hondo": 0.4, "fondo": "vidrio", "color": VIDRIO} for u in (-5, 0, 5)]
            v.muro("iglesia", CIMIENTO, alero, huecos, PIEDRA, "piedra_mamposteria")
    o.dos_aguas("iglesia", s0, s1 - 0.7, t0, t1, alero, cumbre)
    o.choca(s0, s1, t0, t1, 9.6)


def portal(o):
    """La tapia del aparcamiento, con el portal barroco y su cruz."""
    a, b, medio = np.array([46.2, -5.9]), np.array([44.3, 36.0]), 16.0
    c = a + (b - a) * (medio - a[1]) / (b[1] - a[1])
    d = (b - a) / np.hypot(*(b - a))
    for p, q, suelo in ((a, c - d * 2.4, -0.7), (c + d * 2.4, b, -1.2)):
        w = Pared(o, p, q, (0, 10))
        alto = 3.1 + suelo
        for sale, cara in ((0.0, w), (0.0, Pared(o, np.array(p) - w.n * 0.5, np.array(q) - w.n * 0.5, w.medio + w.n))):
            cara.muro("tapia", suelo + CIMIENTO, alto, (), PIEDRA, "piedra_mamposteria", sale=sale)
        o.tapa("tapia", "piedra_mares", Polygon([p, q, q - w.n * 0.5, p - w.n * 0.5]), alto, CLARO)
        n = 6
        for k in range(n):
            u, v = np.array(p) + (np.array(q) - p) * k / n, np.array(p) + (np.array(q) - p) * (k + 1) / n
            m = (u + v) / 2 - w.n * 0.25
            o.choca(m[0] - 0.3, m[0] + 0.3, min(u[1], v[1]), max(u[1], v[1]), alto, suelo - 1)
    suelo = -0.8
    for lado in (1, -1):
        w = Pared(o, c - d * 2.5 + (0.45 * lado, 0), c + d * 2.5 + (0.45 * lado, 0), c)
        f = arco(0, suelo + CIMIENTO, suelo + 3.15, 2.5, "recto")
        w.muro("portal", suelo + CIMIENTO, suelo + 4.0, [{"forma": f, "hondo": 0.45}], (0.86, 0.84, 0.80))
        for q in (-1, 1):
            u = q * 1.85
            w.bloque("portal", u - 0.36, u + 0.36, suelo + CIMIENTO, suelo + 0.7, 0.42, (0.80, 0.78, 0.74))
            p = w.p(u, 0, 0.2)[:2]
            o.torno("portal", "piedra_mares", p, [(0.24, suelo + 0.7), (0.26, suelo + 1.5), (0.20, suelo + 3.1), (0.30, suelo + 3.25), (0.30, suelo + 3.4)], (0.84, 0.82, 0.78), 12)
            o.torno("portal", "piedra_mares", p, [(0.16, suelo + 4.2), (0.36, suelo + 4.5), (0.30, suelo + 4.8), (0.10, suelo + 5.1), (0.0, suelo + 5.3)], (0.80, 0.78, 0.74), 10)
        w.bloque("portal", -2.5, 2.5, suelo + 3.4, suelo + 3.62, 0.20, (0.84, 0.82, 0.78))
        w.bloque("portal", -2.6, 2.6, suelo + 4.0, suelo + 4.22, 0.42, (0.84, 0.82, 0.78))
        curva = [(1.55 * (1 - v ** 1.6) + 0.38, suelo + 4.2 + 1.5 * v) for v in np.linspace(0, 1, 8)]
        remate = Polygon([(-1.93, suelo + 4.2), *curva, (0.38, suelo + 5.9), (-0.38, suelo + 5.9), *[(-u, y) for u, y in curva[::-1]]]).buffer(0)
        w.placa("portal", "piedra_mares", remate, -0.45, 0.0, (0.84, 0.82, 0.78))
        w.placa("portal", "piedra_mares", remate.difference(remate.buffer(-0.16)), 0, 0.12, (0.80, 0.78, 0.74))
        w.placa("portal", "piedra_mares", poligono(0, suelo + 4.85, 0.36, 10), 0, 0.10, (0.80, 0.78, 0.74))
    o.barra("portal", "piedra_mares", (*c, suelo + 5.8), (*c, suelo + 7.7), 0.24, (0.86, 0.84, 0.80))
    o.barra("portal", "piedra_mares", (*(c - d * 0.55), suelo + 7.05), (*(c + d * 0.55), suelo + 7.05), 0.24, (0.86, 0.84, 0.80))
    for q in (-1, 1):
        p = c + d * q * 1.9
        o.choca(p[0] - 0.5, p[0] + 0.5, p[1] - 0.65, p[1] + 0.65, 4.5, suelo - 1)


def pozo(o, s, t, suelo):
    """El pozo del patio, con sus tres arcos de hierro y la garrucha."""
    gris = (0.86, 0.84, 0.78)
    o.prisma("pozo", poligono(s, t, 1.55), suelo - 0.6, suelo + 0.16, gris)
    o.prisma("pozo", Polygon(poligono(s, t, 0.85)).difference(Polygon(poligono(s, t, 0.58))), suelo, suelo + 0.95, gris)
    o.tapa("pozo", "hueco", Polygon(poligono(s, t, 0.6)), suelo + 0.45, OSCURO)
    o.cornisa("pozo", Polygon(poligono(s, t, 0.85)).difference(Polygon(poligono(s, t, 0.58))), suelo + 0.88, [(0.12, 0.05)], gris)
    hierro = (0.16, 0.16, 0.17)
    for k in range(3):
        q = math.radians(30 + 120 * k)
        pie = np.array([s + 1.15 * math.cos(q), t + 1.15 * math.sin(q)])
        puntos = [(*pie, suelo + 0.1), (*pie, suelo + 2.7)]
        for a in np.linspace(0.3, math.pi / 2, 5):
            r = 1.15 * math.cos(a)
            puntos.append((s + r * math.cos(q), t + r * math.sin(q), suelo + 2.7 + 0.75 * math.sin(a)))
        for a, b in zip(puntos[:-1], puntos[1:]):
            o.barra("pozo", "hierro", a, b, 0.06, hierro)
    o.barra("pozo", "hierro", (s, t, suelo + 3.4), (s, t, suelo + 4.2), 0.05, hierro)
    o.barra("pozo", "hierro", (s - 0.2, t, suelo + 3.95), (s + 0.2, t, suelo + 3.95), 0.05, hierro)
    o.barra("pozo@mediano", "hierro", (s, t, suelo + 3.4), (s, t, suelo + 2.6), 0.03, hierro)
    o.torno("pozo@mediano", "hierro", (s, t), [(0.10, suelo + 2.35), (0.17, suelo + 2.4), (0.17, suelo + 2.62), (0.0, suelo + 2.64)], hierro, 10)
    o.choca(s - 1.1, s + 1.1, t - 1.1, t + 1.1, suelo + 1.0, suelo - 1)


def arcos_del_jardin(o):
    """Cuatro arcos sueltos sobre columnas altas, entre cipreses."""
    s, t0, t1, suelo = 13.0, 15.2, 27.0, -0.3
    n, luz = 4, (t1 - t0) / 4
    for lado in (1, -1):
        w = Pared(o, (s + 0.2 * lado, t0), (s + 0.2 * lado, t1), (s, 20))
        huecos = [{"forma": arco(-w.largo / 2 + (k + 0.5) * luz, suelo + 0.9, suelo + 4.4, luz - 0.4, "medio", 9), "hondo": 0.2} for k in range(n)]
        w.muro("jardin", suelo + CIMIENTO, suelo + 5.0, huecos, REVOCO, "revoco")
        for k in range(n + 1):
            u = -w.largo / 2 + k * luz
            w.bloque("jardin", max(u - 0.3, -w.largo / 2), min(u + 0.3, w.largo / 2), suelo + 2.9, suelo + 3.06, 0.08, CLARO)
    o.faldon("jardin", [(s - 0.5, t0 - 0.1, suelo + 5.05), (s - 0.5, t1 + 0.1, suelo + 5.05), (s, t1 + 0.1, suelo + 5.3), (s, t0 - 0.1, suelo + 5.3)], debajo=False)
    o.faldon("jardin", [(s + 0.5, t0 - 0.1, suelo + 5.05), (s + 0.5, t1 + 0.1, suelo + 5.05), (s, t1 + 0.1, suelo + 5.3), (s, t0 - 0.1, suelo + 5.3)], debajo=False)
    o.choca(s - 0.25, s + 0.25, t0, t1, suelo + 0.9, suelo - 1)
    for k in range(n + 1):
        t = t0 + k * luz
        o.choca(s - 0.25, s + 0.25, t - 0.22, t + 0.22, suelo + 5, suelo - 1)


def modelo():
    o = Obra(0.9)
    # El ala norte, la de poniente y la hospedería, con dos y tres pisos de ventanas verdes.
    casa(o, "norte", -50.4, -4.7, -13.4, 3.1, 8.9, 11.0, [(1.2, 2.6, 1.0), (4.9, 6.2, 1.0)], PIEDRA, "piedra_mamposteria", postigos=VERDE, paso=3.8, ciegos="e", cuatro=True, suelo=-0.3)
    galeria(o, (-50.0, 6.1), (-17.2, 6.1), (-30, 0), 4.0, 3.0, -0.4)
    casa(o, "poniente", -14.3, -2.5, 3.1, 28.2, 8.4, 10.2, FILAS, PIEDRA, "piedra_mamposteria", postigos=VERDE, paso=3.5, ciegos="n", suelo=-0.1, puertas=[("e", 0.55, 2.5, 1.4, "medio")])
    galeria(o, (-17.2, 6.1), (-17.2, 28.6), (0, 15), 4.0, 3.0, -0.2)
    casa(o, "hospederia", -14.2, 1.0, 34.0, 72.5, 6.2, 8.2, [(1.0, 2.3, 1.0), (3.9, 5.1, 1.0), (6.5, 7.6, 0.95)], PIEDRA, "piedra_mamposteria", postigos=VERDE, paso=3.3, suelo=-2.7, cuatro=True, puertas=[("e", -0.55, 2.5, 1.5, "medio"), ("n", 0.3, 2.4, 1.2, "recto")])
    # Arco de paso entre la hospedería y el ala de poniente.
    for t in (30.0, 31.0):
        w = Pared(o, (-13.5, t), (-3.0, t), (-8, 30.5))
        w.muro("paso", -2.2, 4.0, [{"forma": arco(0, -2.2, 3.1, 4.2, "rebajado", 10), "hondo": 0.5}], PIEDRA, "piedra_mamposteria")
    o.faldon("paso", [(-13.6, 29.6, 4.0), (-2.9, 29.6, 4.0), (-2.9, 30.5, 4.4), (-13.6, 30.5, 4.4)])
    o.faldon("paso", [(-13.6, 31.4, 4.0), (-2.9, 31.4, 4.0), (-2.9, 30.5, 4.4), (-13.6, 30.5, 4.4)])
    for a, b in ((-13.5, -10.4), (-6.1, -3.0)):
        o.choca(a, b, 30.0, 31.0, 4.2, -3)
    iglesia(o)
    # La casa de los frailes, al sur de la iglesia, y el aula vieja, al norte, con su porche de arcos.
    casa(o, "frailes", -2.5, 13.0, 7.7, 14.2, 7.0, 8.4, [(1.0, 2.4, 1.0), (4.2, 5.6, 1.0)], (0.94, 0.88, 0.72), postigos=VERDE, paso=3.4, ciegos="on", puertas=[("s", 0.35, 2.7, 1.5, "recto")])
    casa(o, "aula", 9.6, 45.9, -17.6, -11.0, 6.2, 8.0, [(1.1, 2.4, 0.95), (3.8, 5.0, 0.95)], (0.92, 0.86, 0.74), postigos=VERDE, paso=4.0, suelo=-0.6)
    casa(o, "aula", 4.2, 20.0, -11.0, -5.5, 5.4, 6.8, [(1.1, 2.4, 0.95)], (0.92, 0.86, 0.74), postigos=VERDE, paso=4.0, ciegos="ns", suelo=-0.2)
    galeria(o, (20.2, -5.6), (45.9, -6.0), (30, -11), 3.7, 3.1, -0.3, hondo=5.0)
    # Las casas bajas del patio de entrada, de puertas verdes.
    puertas = [("n", u, 2.3, 1.0, "recto") for u in (-0.8, -0.35, 0.1, 0.55)]
    casa(o, "tiendas", 4.3, 43.6, 57.6, 64.2, 1.4, 3.3, [(1.0, 2.1, 0.8)], REVOCO, postigos=VERDE, paso=4.8, suelo=-2.6, puertas=puertas)
    galeria(o, (5.5, 54.8), (35.9, 55.6), (20, 60), 3.6, 3.3, -2.5, hondo=2.7)
    casa(o, "tiendas", 36.0, 44.3, 36.0, 57.6, 1.6, 3.2, [(1.0, 2.1, 0.8)], REVOCO, postigos=VERDE, paso=4.2, suelo=-1.9, puertas=[("o", 0.5, 2.3, 1.0, "recto"), ("o", -0.4, 2.3, 1.0, "recto")])
    portal(o)
    # Los suelos: el patio de la entrada, el paso a la iglesia, la terraza de poniente y los soportales.
    suelo = planta.suelo("cura")
    tierra, losa = (0.72, 0.66, 0.55), (0.86, 0.80, 0.70)
    manto(o, "suelos", "hormigon", Polygon([(1.0, 29.5), (17, 31), (30, 12.5), (46, 12), (45, 19.5), (36, 24), (36, 57), (4, 57.5), (1.0, 57)]), suelo, 0.06, tierra, 3.0)
    manto(o, "suelos", "piedra_mamposteria", Polygon([(16.2, -3.5), (20, -3.5), (22, 3), (30, 12.5), (26, 17), (17.5, 7)]), suelo, 0.09, losa)
    manto(o, "suelos", "hormigon", Polygon([(-50, 6.1), (-17.2, 6.1), (-17.2, 34), (-14.2, 34), (-14.2, 58), (-24, 56), (-34, 34), (-50, 31)]), suelo, 0.06, tierra, 3.0)
    manto(o, "suelos", "piedra_mares", rect(-50.0, -14.3, 3.1, 6.1), suelo, 0.12, losa)
    manto(o, "suelos", "piedra_mares", rect(-17.2, -14.3, 6.1, 28.4), suelo, 0.12, losa)
    pozo(o, 5.8, 42.0, -2.05)
    arcos_del_jardin(o)
    for s, t, alto in ((16.2, 13.0, 8.5), (18.0, 10.8, 7.8), (15.8, 24.6, 9.0), (10.6, 18.5, 8.0), (10.2, 23.8, 8.6), (22.8, 4.6, 7.4)):
        cipres(o, s, t, alto, -0.3)
        o.choca(s - 0.25, s + 0.25, t - 0.25, t + 0.25, 2.0, -1)
    return o
