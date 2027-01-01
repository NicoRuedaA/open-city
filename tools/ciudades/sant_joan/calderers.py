"""Els Calderers, la casa señorial entre Sant Joan y Vilafranca.

Medido: la planta (Catastro) y lo alto de cada ala (láser del IGN); sobre la foto aérea, los tejados, el patio y el estanque.
Visto en fotos: la fachada del sur con sus tres plantas, el portal de arco, el balcón, las contraventanas pardas, la hiedra y
el muro de los arcos con el estanque. A ojo: las fachadas del patio y las del norte.

`s` va de poniente (-26) a levante (37); `t`, del granero del norte (-40) al estanque del sur (54).
"""
import numpy as np

import planta
from calle import hojas, persiana
from obra import CIMIENTO, Obra, Pared, arco, paredes, rect
from piedra import roca

TOSCA = (1.04, 0.93, 0.78)
SILLAR = (1.00, 0.93, 0.80)
PARDO = (0.22, 0.09, 0.065)
PORTON = (0.24, 0.14, 0.09)
BLANCO = (0.93, 0.92, 0.88)
HIEDRA = (0.11, 0.19, 0.05)
COLUMNAS = (-23.1, -18.4, -13.7, -9.0, -4.3, 0.4, 5.1)
TERRAZA, FONDO = -0.9, -3.9  # el jardín de delante y el del estanque, respecto al suelo de la casa
CERO = 141.86  # la altura sobre el mar del suelo de la casa


def modelo():
    o = Obra(1.15)
    sur(o)
    alas(o)
    granero(o)
    estanque(o)
    return o


def ventana(w, u, y0, y1, ancho, abiertos=True):
    h = w.ventana(u, y0, y1, ancho, 0.3, PARDO if abiertos else None, marco=(0.20, 0.10, 0.07))
    w.aro("casa", h["forma"], 0.18, 0.03, SILLAR)
    if not abiertos:
        w.bloque("postigos@grande", u - ancho / 2, u + ancho / 2, y0, y1, -0.05, PARDO, "pintura", desde=-0.2)
    return h


def sur(o):
    s0, s1, t0, t1, alto = -26.1, 8.4, 9.2, 17.3, 11.9
    for w in paredes(o, rect(s0, s1, t0, t1)):
        h = w.largo / 2
        huecos = []
        if w.n[1] > 0.7:
            for k, s in enumerate(COLUMNAS):
                u = w.de(s, t1)
                if k == 3:
                    f = arco(u, 0.75, 4.05, 2.3, "medio")
                    w.panel("puertas", "hueco", f, -1.2, (0.07, 0.06, 0.05))
                    huecos.append({"forma": f, "hondo": 1.2, "color_jamba": SILLAR, "jamba": "piedra_mares"})
                    w.aro("casa", f, 0.62, 0.05, SILLAR, pie=0.75)
                    for q in (-1, 1):
                        # Las dos hojas del portón, abiertas hacia dentro.
                        a = w.p(u + q * 1.13, 0, -0.35)[:2]
                        o.cara("puertas", "tablas", [(*a, 0.8), (*w.p(u + q * 1.02, 0, -1.15)[:2], 0.8), (*w.p(u + q * 1.02, 0, -1.15)[:2], 3.0), (*a, 3.0)], (*(-w.d * q), 0), PORTON)
                    huecos.append(ventana(w, u, 5.05, 7.45, 1.1))
                    balcon(o, w, u, 5.0)
                else:
                    huecos.append(ventana(w, u, 1.55, 2.95, 1.15))
                    huecos.append(ventana(w, u, 5.35, 7.05, 1.2))
                huecos.append(ventana(w, u, 9.45, 10.65, 0.85))
        elif w.n[0] > 0.7 or w.n[0] < -0.7:
            for u in (-1.9, 1.9):
                huecos += [ventana(w, u, 5.35, 6.95, 1.1), ventana(w, u, 9.45, 10.6, 0.85)]
        w.muro("casa", CIMIENTO - 1.4, alto, huecos, TOSCA, "piedra_tosca")
        w.bloque("casa", -h, h, alto - 0.18, alto, 0.20, SILLAR)
        esquinas(w, alto - 0.2)
        if w.n[1] > 0.7:
            # Las enredaderas entre los huecos de la planta baja.
            r = np.random.default_rng(5)
            for s, ancho, y1 in ((-20.7, 0.5, 4.6), (-16.0, 0.5, 4.4), (-11.3, 0.6, 4.9), (-6.7, 0.6, 5.2), (-2.0, 1.3, 2.4), (2.7, 1.6, 4.0), (7.2, 1.0, 5.4)):
                p = [(s + ancho * (r.random() - 0.5) * (1.1 - v), t1 + 0.12 + 0.14 * r.random(), 0.1 + (y1 - 0.1) * v) for v in np.linspace(0, 1, int(8 * y1))]
                hojas(o, "hiedra@grande", p, int(330 * y1 * ancho), (0.24, 0.10, 0.20), 0.17, HIEDRA)
    o.dos_aguas("tejado", s0, s1, t0, t1, alto, 13.4, testero="piedra_tosca", color_testero=TOSCA, vuelo=0.4)
    o.choca(s0, s1, t0, t1, 12.6, -2)
    # Los peldaños del portal, en tres lados.
    for k in range(9):
        r = 0.36 * k
        o.prisma("grada", rect(-9.0 - 1.7 - r, -9.0 + 1.7 + r, t1, t1 + 0.7 + r), -2.2, 0.75 - 0.18 * k, SILLAR)
        if k % 2 == 0:
            o.choca(-9.0 - 1.7 - r, -9.0 + 1.7 + r, t1, t1 + 0.7 + r, 0.75 - 0.18 * k, -2.2)
    # Los braseros de hierro que hay a los lados.
    for s in (-13.6, -4.4, 6.2):
        o.barra("braseros@grande", "hierro", (s, t1 + 3.6, TERRAZA - 0.1), (s, t1 + 3.6, TERRAZA + 1.5), 0.06, (0.10, 0.10, 0.10))
        o.torno("braseros@grande", "hierro", (s, t1 + 3.6), [(0.08, TERRAZA + 1.45), (0.30, TERRAZA + 1.6), (0.34, TERRAZA + 1.85)], (0.10, 0.10, 0.10), 12)


def balcon(o, w, u, y):
    w.bloque("balcon", u - 1.25, u + 1.25, y - 0.16, y, 0.85, SILLAR)
    w.bloque("balcon", u - 1.1, u + 1.1, y - 0.34, y - 0.16, 0.45, SILLAR)
    a, b, c, d = (w.p(u + q, 0, e)[:2] for q, e in ((-1.2, 0), (-1.2, 0.8), (1.2, 0.8), (1.2, 0)))
    for p, q in ((a, b), (b, c), (c, d)):
        for h in (0.08, 1.0):
            o.barra("balcon@grande", "hierro", (*p, y + h), (*q, y + h), 0.04, (0.12, 0.12, 0.12))
        n = max(2, round(np.hypot(*np.subtract(p, q)) / 0.12))
        for f in np.linspace(0, 1, n + 1):
            m = np.array(p) + np.subtract(q, p) * f
            o.barra("balcon@mediano", "hierro", (*m, y), (*m, y + 1.0), 0.018, (0.12, 0.12, 0.12))


def esquinas(w, alto):
    h = w.largo / 2
    for q in (-1, 1):
        for i, y in enumerate(np.arange(CIMIENTO, alto - 0.3, 0.45)):
            d = 0.85 if i % 2 else 0.5
            w.bloque("sillares@grande", *sorted((q * h, q * (h - d))), y, y + 0.445, 0.03, SILLAR)


def ala(o, planta_, alto, cumbre, eje, filas, ciegas=(), material="piedra_tosca"):
    for w in paredes(o, planta_):
        lado = "n" if w.n[1] < -0.7 else "s" if w.n[1] > 0.7 else "e" if w.n[0] > 0.7 else "o"
        huecos = []
        if lado not in ciegas and w.largo > 4:
            n = max(1, round((w.largo - 2) / 4.4))
            for k in range(n):
                u = -w.largo / 2 + 1 + (k + 0.5) * (w.largo - 2) / n
                huecos += [persiana(w, u, y0, y1, a, PARDO, marco=SILLAR) for y0, y1, a in filas]
        w.muro("alas", CIMIENTO - 1, alto, huecos, TOSCA, material)
        w.bloque("alas", -w.largo / 2, w.largo / 2, alto - 0.18, alto, 0.16, SILLAR)
    s0, t0, s1, t1 = planta_.bounds
    o.dos_aguas("tejado", s0, s1, t0, t1, alto, cumbre, a_lo_largo=eje, testero=material, color_testero=TOSCA, vuelo=0.35)
    o.choca(s0, s1, t0, t1, (alto + cumbre) / 2, -2)


def alas(o):
    ala(o, rect(-26.1, -16.1, -8.2, 9.2), 11.4, 13.1, "t", [(5.35, 6.95, 1.1), (1.5, 2.9, 1.1), (9.2, 10.3, 0.85)], "s")
    ala(o, rect(-26.1, 10.6, -17.7, -8.2), 6.8, 8.4, "s", [(4.2, 5.6, 1.0), (1.2, 2.5, 1.0)], "")
    ala(o, rect(2.8, 14.8, -8.2, 9.2), 7.4, 9.2, "t", [(4.4, 5.8, 1.0), (1.2, 2.5, 1.0)], "ns")
    ala(o, rect(14.8, 26.8, -17.7, -1.8), 3.6, 5.2, "t", [(1.1, 2.3, 0.95)], "o")
    # La terraza del rincón de levante, con su baranda, por encima de la galería cubierta de hiedra.
    g = rect(8.4, 14.8, 9.2, 17.3)
    for w in paredes(o, g):
        if w.n[0] > 0.7 or w.n[1] > 0.7:
            huecos = [persiana(w, u, 1.55, 2.95, 1.1, PARDO, marco=SILLAR) for u in (-1.6, 1.6)]
            w.muro("alas", CIMIENTO - 1.4, 4.3, huecos, TOSCA, "piedra_tosca")
            w.balaustrada(4.3, 1.0, 0.34, 0, 0.26, SILLAR, 3.0)
            r = np.random.default_rng(9)
            p = [w.p(u, 0.2 + 3.9 * r.random(), 0.14) for u in np.linspace(-w.largo / 2, w.largo / 2, 90) if abs(abs(u) - 1.6) > 0.9]
            hojas(o, "hiedra@grande", p, 2600, (0.16, 0.16, 0.30), 0.18, HIEDRA)
    o.tapa("alas", "hormigon", g, 4.3, (0.80, 0.66, 0.52))
    o.choca(8.4, 14.8, 9.2, 17.3, 5.2, -2)
    # El patio, con su pozo y sus macizos de verde.
    o.prisma("patio", rect(-16.1, 2.8, -8.2, 9.2), -1, 0.05, (0.72, 0.64, 0.50), "hormigon")
    o.torno("patio", "piedra_mares", (-6.5, 0.5), [(0.95, 0), (0.95, 0.85), (1.02, 0.9), (1.02, 1.0), (0.7, 1.0), (0.7, 0.3)], SILLAR, 8)


def granero(o):
    s0, s1, t0, t1 = -24.0, 37.5, -40.0, -29.0
    y = -2.7  # el patio de labor, más bajo que la casa
    for w in paredes(o, rect(s0, s1, t0, t1)):
        huecos = []
        if w.n[1] > 0.7:
            for k, s in enumerate(np.arange(-20, 36, 6.8)):
                u = w.de(s, t1)
                if k % 3 == 1:
                    d = w.puerta(u, y, y + 3.0, 2.4, "medio", 0.35, PORTON, clavos=False)
                    w.aro("granero", d["forma"], 0.35, 0.04, SILLAR, pie=y)
                    huecos.append(d)
                else:
                    huecos.append(persiana(w, u, y + 1.1, y + 2.2, 0.9, PARDO, marco=SILLAR))
                huecos.append(persiana(w, u, y + 4.0, y + 5.0, 0.8, PARDO, marco=SILLAR))
        elif w.n[1] < -0.7:
            for s in np.arange(-18, 36, 9):
                f = arco(w.de(s, t0), y + 3.8, y + 4.7, 0.7, "recto")
                w.aro("granero", f, 0.15, 0.03, SILLAR)
                huecos.append({"forma": f, "hondo": 0.3, "fondo": "hueco"})
        w.muro("granero", y - 2, y + 5.6, huecos, TOSCA, "piedra_tosca")
        esquinas(w, y + 5.6)
    o.dos_aguas("tejado", s0, s1, t0, t1, y + 5.6, y + 7.7, testero="piedra_tosca", color_testero=TOSCA, vuelo=0.35)
    o.choca(s0, s1, t0, t1, y + 6.6, y - 2)
    # Dos casetas a poniente y los establos del sudeste.
    for g, y in ((rect(-42.4, -38.4, -38.9, -32.9), -1.6), (rect(-42.7, -38.7, -29.1, -25.1), -0.8)):
        a, b, c, d = g.bounds[0], g.bounds[2], g.bounds[1], g.bounds[3]
        for w in paredes(o, g):
            w.muro("casetas", y - 2, y + 3.0, [], TOSCA, "piedra_tosca")
        o.dos_aguas("tejado", a, b, c, d, y + 3.0, y + 3.8, a_lo_largo="t", testero="piedra_tosca", color_testero=TOSCA, vuelo=0.25)
        o.choca(a, b, c, d, y + 3.3, y - 1.5)
    suelo = planta.suelo("calderers")
    for (s0, s1, t0, t1), eje in (((39.9, 44.9, 27.6, 47.6), "t"), ((44.9, 76.4, 52.6, 57.4), "s")):
        y = suelo((s0 + s1) / 2, (t0 + t1) / 2)
        for w in paredes(o, rect(s0, s1, t0, t1)):
            huecos = []
            if w.largo > 8 and (w.n[0] > 0.7 or w.n[1] < -0.7):
                for u in np.arange(-w.largo / 2 + 2.4, w.largo / 2 - 1.5, 3.9):
                    huecos.append(w.puerta(u, y - 0.3, y + 2.0, 1.3, "recto", 0.25, PORTON, clavos=False))
            w.muro("casetas", y - 3, y + 2.7, huecos, TOSCA, "piedra_tosca")
        o.dos_aguas("tejado", s0, s1, t0, t1, y + 2.7, y + 3.8, a_lo_largo=eje, testero="piedra_tosca", color_testero=TOSCA, vuelo=0.3)
        o.choca(s0, s1, t0, t1, y + 3.2, y - 2)


def vaso():
    """El borde del agua, para la pieza que la pone el juego."""
    return rect(9.6, 20.4, 37.6, 55.4), FONDO + 0.32


def estanque(o):
    """El muro del jardín, con tres bóvedas de piedra, los caños y el estanque verde."""
    t, y1 = 35.6, TERRAZA + 0.45
    w = Pared(o, (3.4, t), (24.0, t), (10, 20))
    arcos = [arco(w.de(s, t), FONDO, FONDO + 2.45, a, "rebajado") for s, a in ((10.9, 3.4), (15.3, 4.3), (20.2, 4.2))]
    w.muro("muro", FONDO - 0.8, FONDO + 2.7, [{"forma": f, "hondo": 2.6} for f in arcos], TOSCA, "piedra_tosca")
    w.muro("muro", FONDO + 2.7, y1, (), (1.02, 0.98, 0.92), "piedra_mamposteria")
    for f in arcos:
        w.aro("muro", f, 0.32, 0.04, SILLAR, pie=FONDO)
        w.panel("muro", "piedra_tosca", f, -2.6, (0.55, 0.50, 0.43))
    w._reves("muro", -w.largo / 2, w.largo / 2, TERRAZA - 1, y1, -0.45, TOSCA, "piedra_mamposteria")
    w.bloque("muro", -w.largo / 2 - 0.04, w.largo / 2 + 0.04, y1, y1 + 0.10, 0.04, SILLAR, desde=-0.5)
    # La tierra del jardín, encima de las bóvedas.
    o.prisma("muro", rect(3.4, 24.0, t - 3.4, t - 0.45), TERRAZA - 0.6, TERRAZA + 0.04, (0.45, 0.40, 0.28), "revoco")
    for s in (3.4, 23.5):
        o.prisma("muro", rect(s, s + 0.5, t - 3.4, t - 0.45), FONDO - 0.8, TERRAZA - 0.6, TOSCA, "piedra_mamposteria")
    for lado in ((3.4, 1), (24.0, -1)):
        o.barra("muro", "piedra_mamposteria", (lado[0], t - 0.25, FONDO - 1), (lado[0], t - 0.25, y1), 0.5, TOSCA, 0.5)
    for s in (12.0, 16.2, 20.6):
        # Los caños: un sillar hueco con su chorro.
        u = w.de(s, t)
        w.bloque("canos", u - 0.42, u + 0.42, FONDO + 2.75, FONDO + 3.05, 0.55, SILLAR)
        c = w.p(u, 0, 0.55)[:2]
        for k in range(7):
            a, b = k / 7, (k + 1) / 7
            h = FONDO + 2.8
            o.barra("canos@grande", "vidrio", (c[0], c[1] + 0.25 * a, h - (2.4) * a * a), (c[0], c[1] + 0.25 * b, h - 2.4 * b * b), 0.035, (0.75, 0.82, 0.85))
    o.choca(3.4, 24.0, t - 2.6, t + 0.1, y1 + 0.1, FONDO - 0.5)
    g, agua = vaso()
    borde = g.buffer(0.55, join_style="mitre")
    o.prisma("estanque", borde.difference(g), FONDO - 0.8, FONDO + 0.42, (0.98, 0.72, 0.58))
    o.tapa("estanque", "hormigon", g, FONDO + 0.06, (0.20, 0.24, 0.12))
    for a, b, c, d in ((9.05, 20.95, 37.05, 37.6), (9.05, 20.95, 55.4, 55.95), (9.05, 9.6, 37.05, 55.95), (20.4, 20.95, 37.05, 55.95)):
        o.choca(a, b, c, d, FONDO + 0.42, FONDO - 0.5)
    r = np.random.default_rng(3)
    for s in np.arange(9.4, 23.0, 0.95):
        k = 0.24 + 0.16 * r.random()
        roca(o, "rocas@grande", (s, 36.45 + 0.25 * r.random(), FONDO + 0.45), (k * 1.25, k, k * 1.5), (0.98, 0.93, 0.84), int(s * 10), redonda=0.8)
    p = [(s, 35.2 - 0.8 * r.random(), FONDO + 0.3 + 0.5 * r.random()) for s in np.linspace(9.6, 22.0, 70)]
    hojas(o, "hiedra@grande", p, 2200, (0.30, 0.22, 0.18), 0.17, (0.14, 0.20, 0.10))
    p = [(21.6 + 2.2 * r.random(), t + 0.15, FONDO + 1.6 + 1.9 * r.random()) for _ in range(40)]
    hojas(o, "hiedra@grande", p, 1600, (0.34, 0.14, 0.26), 0.17, HIEDRA)
    # Dos copas de piedra sobre el muro.
    for s in (11.4, 16.0):
        o.torno("copas@grande", "revoco", (s, t - 0.25), [(0.22, y1 + 0.1), (0.22, y1 + 0.2), (0.08, y1 + 0.28), (0.08, y1 + 0.42), (0.28, y1 + 0.62), (0.36, y1 + 0.95), (0.30, y1 + 0.95), (0.0, y1 + 0.85)], BLANCO, 14)
    # La baranda negra del otro lado y los tiestos.
    for h in (0.12, 1.0):
        o.barra("baranda@grande", "hierro", (5.0, 54.4, FONDO + h), (24.0, 54.4, FONDO + h), 0.04, (0.08, 0.08, 0.08))
    for s in np.arange(5.0, 24.05, 0.14):
        o.barra("baranda@mediano", "hierro", (s, 54.4, FONDO - 0.1), (s, 54.4, FONDO + 1.0), 0.018 if round(s * 100) % 210 else 0.05, (0.08, 0.08, 0.08))
    o.choca(5.0, 24.0, 54.3, 54.5, FONDO + 1.0, FONDO - 0.5)
