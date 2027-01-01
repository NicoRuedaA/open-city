"""El horno de vidrio con forma de castillo, junto a la carretera de Manacor, sin ningún nombre ni marca.

Medido: la planta (Catastro) y las alturas de la fachada, el patio y los talleres (láser del IGN). Visto en fotos: las
torres almenadas, los tres arcos de abajo, la galería de arcos apuntados, el balcón calado y la torre lisa de atrás.
`t` crece hacia la explanada y la carretera.
"""
import math

import numpy as np
import shapely

import planta
from obra import CIMIENTO, VIDRIO, Obra, Pared, arco, cuatro_aguas, huecos_regulares, manto, paredes, rect

PIEDRA = (0.95, 1.00, 1.00)
CLARA = (1.00, 1.00, 1.00)
MURO = (0.92, 0.94, 0.95)
CUBIERTA = (0.66, 0.60, 0.55)


def almenas(o, pie, y, que="almenas@grande", alto=0.75, ancho=0.62, hueco=0.48, color=PIEDRA):
    for w in paredes(o, pie):
        n = max(2, round((w.largo + hueco) / (ancho + hueco)))
        paso = (w.largo + hueco) / n
        for k in range(n):
            u = -w.largo / 2 + k * paso
            # La de la esquina la pone el paño de antes.
            a = u + (0.34 if k == 0 else 0)
            w.bloque(que, a, u + paso - hueco, y, y + alto, 0.0, color, desde=-0.34)
            w._reves(que, a, u + paso - hueco, y, y + alto, -0.34, color)


def torre(o, s0, s1, t0, t1, alto, almenada=True, saeteras=((5.0, 6.1),), ventanas=()):
    pie = rect(s0, s1, t0, t1)
    for w in paredes(o, pie):
        huecos = [{"forma": arco(0, a, b, 0.14, "recto"), "hondo": 0.4, "fondo": "hueco"} for a, b in saeteras]
        for y0, y1, ancho, forma in ventanas:
            f = arco(0, y0, y1, ancho, forma)
            huecos.append({"forma": f, "hondo": 0.4, "fondo": "vidrio", "color": VIDRIO})
        w.muro("torres", CIMIENTO, alto, huecos, PIEDRA)
    if almenada:
        o.cornisa("torres", pie, alto - 0.05, [(0.14, 0.07), (0.16, 0.16)], CLARA)
        ancha = pie.buffer(0.16, join_style="mitre")
        almenas(o, ancha, alto + 0.25)
    else:
        o.cornisa("torres", pie, alto - 0.1, [(0.16, 0.14), (0.12, 0.24)], CLARA)
        cuatro_aguas(o, "torres", s0, s1, t0, t1, alto + 0.18, alto + 1.05, 0.3)
    o.choca(s0, s1, t0, t1, alto + (1.0 if almenada else 0.5))


def fachada(o):
    """El cuerpo largo, entre las dos torres: tres arcos abajo y la galería arriba."""
    alto, frente = 9.9, 17.35
    w = Pared(o, (-9.9, frente), (22.95, frente), (5, 10))
    eje = w.de(8.1, frente)
    huecos = []
    # Abajo, tres arcos grandes que dan a un porche.
    for k in (-1, 0, 1):
        f = arco(eje + k * 4.75, CIMIENTO, 4.35, 3.7, "medio", 12)
        huecos.append({"forma": f, "hondo": 3.0, "color_jamba": MURO})
        w.aro("fachada", f, 0.42, 0.06, CLARA, pie=0.0)
    porche = Pared(o, (0.2, frente - 3.0), (16.0, frente - 3.0), (8, 0))
    dentro = [porche.puerta(porche.de(8.1 + k * 4.75, 0), 0.1, 3.0, 2.2, "recto", 0.3, (0.32, 0.22, 0.15)) for k in (-1, 0, 1)]
    porche.muro("fachada", CIMIENTO, 4.5, dentro, MURO)
    # Arriba, siete arcos apuntados sobre columnas, y ventanas de dos en dos a los lados.
    for k in range(-3, 4):
        f = arco(eje + k * 1.72, 5.75, 8.55, 1.34, "ojiva", 8)
        huecos.append({"forma": f, "hondo": 0.9, "fondo": "vidrio", "color": (0.13, 0.15, 0.18)})
        w.aro("fachada", f, 0.16, 0.08, CLARA, pie=7.4)
    for k in range(-3, 5):
        c = w.p(eje + (k - 0.5) * 1.72, 0, -0.18)[:2]
        o.torno("columnas@grande", "piedra_mares", c, [(0.17, 5.75), (0.17, 5.9), (0.10, 6.0), (0.09, 7.2), (0.19, 7.42), (0.19, 7.52)], CLARA, 10)
    w.bloque("fachada", eje - 6.4, eje + 6.4, 5.52, 5.75, 0.16, CLARA)
    for lado in (-1, 1):
        for c in (8.9, 12.0, 14.9):
            for q in (-0.36, 0.36):
                f = arco(eje + lado * c + q, 6.2, 7.75, 0.5, "medio", 6)
                huecos.append({"forma": f, "hondo": 0.3, "fondo": "vidrio", "color": VIDRIO})
            w.bloque("fachada", eje + lado * c - 0.75, eje + lado * c + 0.75, 6.02, 6.2, 0.10, CLARA)
            w.aro("fachada", shapely.geometry.box(eje + lado * c - 0.7, 6.2, eje + lado * c + 0.7, 7.95).exterior.coords, 0.12, 0.05, CLARA)
        for c in (9.4, 13.6):
            f = arco(eje + lado * c, 1.3, 3.0, 0.95, "medio", 8)
            huecos.append({"forma": f, "hondo": 0.3, "fondo": "vidrio", "color": VIDRIO})
            w.aro("fachada", f, 0.15, 0.05, CLARA, pie=1.3)
    h = w.largo / 2
    huecos = [q for q in huecos if min(u for u, _ in q["forma"]) > -h + 0.1 and max(u for u, _ in q["forma"]) < h - 0.1]
    w.muro("fachada", CIMIENTO, alto, huecos, PIEDRA)
    w.bloque("fachada", -h, h, 4.95, 5.1, 0.07, CLARA)
    w.bloque("fachada", -h, h, alto - 0.3, alto - 0.1, 0.12, CLARA)
    w.bloque("fachada", -h, h, alto - 0.1, alto + 0.1, 0.22, CLARA, desde=-0.35)
    w._reves("fachada", -h, h, alto - 1.0, alto + 0.1, -0.35, MURO)
    cuerpo = rect(-12.8, 22.9, 8.2, frente)
    for v in paredes(o, cuerpo):
        if v.n[1] < 0.5:
            huecos = huecos_regulares(v, [(6.0, 7.6, 0.9)], 4.4, 1.5) if v.n[1] < -0.5 else []
            v.muro("fachada", CIMIENTO, alto, huecos, MURO)
    Pared(o, (-12.8, frente - 0.01), (-9.9, frente - 0.01), (0, 0)).muro("fachada", CIMIENTO, alto, (), PIEDRA)
    o.tapa("cubiertas", "tejado", rect(-12.6, 22.7, 8.4, frente - 0.3), alto - 0.35, (0.92, 0.98, 0.98))
    o.choca(-12.8, 0.4, 8.2, frente, alto)
    o.choca(15.9, 22.9, 8.2, frente, alto)
    o.choca(0.4, 15.9, 8.2, frente - 3.0, alto)
    for s in (0.4, 5.7, 10.5, 15.4):
        o.choca(s - 0.45, s + 0.45, frente - 3.0, frente, alto)


def ala(o):
    """Entre la torre de levante y la de atrás: un arco rebajado con su balcón calado."""
    w = Pared(o, (26.0, 11.0), (26.0, 16.1), (20, 14))
    f = arco(0, CIMIENTO, 3.7, 4.4, "rebajado", 10)
    v = arco(0, 5.6, 7.3, 1.7, "carpanel", 8)
    w.muro("ala", CIMIENTO, 9.2, [{"forma": f, "hondo": 2.6, "fondo": "hueco", "color": (0.16, 0.15, 0.13)}, {"forma": v, "hondo": 0.35, "fondo": "vidrio", "color": VIDRIO}], PIEDRA)
    w.aro("ala", v, 0.14, 0.05, CLARA)
    w.bloque("ala", -2.7, 2.52, 4.35, 4.6, 0.95, CLARA)
    o.cara("ala", "piedra_mares", [w.p(-2.52, 4.35, 0), w.p(2.52, 4.35, 0), w.p(2.52, 4.35, 0.95), w.p(-2.52, 4.35, 0.95)], (0, 0, -1), MURO)
    b = Pared(o, w.p(-2.52, 0, 0.92)[:2], w.p(2.52, 0, 0.92)[:2], w.medio)
    calado = shapely.box(-2.52, 4.6, 2.52, 5.45)
    for u in np.arange(-2.25, 2.3, 0.75):
        calado = calado.difference(shapely.Point(u, 5.02).buffer(0.24, quad_segs=4))
    b.placa("ala@grande", "piedra_mares", calado, -0.14, 0, CLARA)
    b.panel("ala@grande", "piedra_mares", calado, -0.14, CLARA)
    for u in np.arange(-2.25, 2.3, 0.75):
        for q in (0, math.pi / 3, 2 * math.pi / 3):
            o.barra("ala@pequeno", "piedra_mares", b.p(u - 0.24 * math.cos(q), 5.02 - 0.24 * math.sin(q), -0.07), b.p(u + 0.24 * math.cos(q), 5.02 + 0.24 * math.sin(q), -0.07), 0.05, CLARA)
    o.tapa("cubiertas", "tejado", rect(22.9, 26.0, 11.0, 16.1), 9.2, (0.92, 0.98, 0.98))
    o.choca(22.9, 26.0, 11.0, 16.6, 9.2)


def talleres(o):
    p = [c for _, c in planta.cuerpos("castell")]
    # El horno: la nave alta del patio, con tejado a cuatro aguas.
    horno = rect(2.2, 18.0, -16.9, 8.2)
    for w in paredes(o, horno):
        if w.n[1] < 0.5:
            w.muro("talleres", CIMIENTO, 6.6, huecos_regulares(w, [(3.4, 5.0, 1.3)], 4.6, 1.8), MURO)
    cuatro_aguas(o, "talleres", 2.2, 18.0, -16.9, 8.2, 6.6, 8.2)
    # Los talleres bajos, de cubierta plana con su pretil, y las dos naves largas del fondo.
    bajos = shapely.union_all([p[0], p[1], p[5]]).buffer(0.01).simplify(0.1)
    for cuerpo, alto in ((bajos, 4.0), (p[2], 4.3), (p[10], 4.9)):
        for g in shapely.get_parts(cuerpo):
            for w in paredes(o, g):
                huecos = huecos_regulares(w, [(1.5, 2.7, 1.4)], 5.2, 2.0) if w.largo > 7 else []
                w.muro("talleres", CIMIENTO, alto, huecos, MURO)
                w.bloque("talleres", -w.largo / 2, w.largo / 2, alto - 0.12, alto + 0.08, 0.07, CLARA, desde=-0.3)
                w._reves("talleres", -w.largo / 2, w.largo / 2, alto - 0.4, alto + 0.08, -0.3, MURO)
            o.tapa("cubiertas", "hormigon", g.buffer(-0.28, join_style="mitre"), alto - 0.3, CUBIERTA)
            o.choca_planta(g, alto, paso=4.0)
    o.choca(2.2, 18.0, -16.9, 8.2, 7.0)
    # La puerta almenada del patio, a poniente.
    w = Pared(o, (-26.1, 17.3), (-15.6, 17.3), (-20, 10))
    f = arco(-1.0, CIMIENTO, 3.3, 2.6, "medio", 10)
    w.placa("talleres", "tablas", f, 0, 0.05, (0.35, 0.25, 0.17))
    w.aro("talleres", f, 0.35, 0.12, CLARA, pie=0)
    almenas(o, rect(-26.1, -15.6, 16.96, 17.3), 4.05, alto=0.6)


def modelo():
    o = Obra(0.9)
    fachada(o)
    ala(o)
    talleres(o)
    torre(o, -15.55, -9.9, 15.4, 20.95, 12.6, ventanas=((8.6, 9.7, 0.42, "medio"),))
    torre(o, 23.0, 28.35, 16.05, 19.95, 12.4, ventanas=((8.4, 9.5, 0.42, "medio"),))
    torre(o, 22.7, 27.5, 3.1, 11.0, 15.2, almenada=False, saeteras=((12.6, 13.5),), ventanas=((9.4, 10.5, 0.8, "medio"), (6.0, 7.2, 0.8, "medio")))
    torre(o, 41.3, 48.3, -53.6, -47.4, 11.6)
    # La explanada de los coches, de hormigón, hasta la vía de servicio.
    manto(o, "suelos", "hormigon", [(-37, 8), (-37, 33.4), (28, 29.7), (34, 25), (34, 4), (28, 4)], planta.suelo("castell"), 0.06, (0.62, 0.60, 0.56), 3.0)
    # Las banderas ondean sobre las torres: sus mástiles.
    for s, t, y in ((-12.7, 18.2, 12.9), (25.7, 17.4, 12.7)):
        o.barra("mastiles", "hierro", (s, t, y - 0.3), (s, t, y + 3.6), 0.07, (0.75, 0.75, 0.74))
    return o
