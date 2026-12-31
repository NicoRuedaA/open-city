"""La ermita de Sant Honorat, bajo la cima del Puig de Randa.

Medido: la planta (Catastro, girada 6° para que case con la foto aérea), las alturas (láser del IGN) y el relieve, que cae
5 m hacia el huerto. Visto en fotos: la fachada de poniente con sus arquillos bajo el alero y la puerta con arquivolta, la
iglesia del patio con el portal, el ojo y la espadaña, y la fachada blanca del huerto con postigos rojos.
`s` va de la explanada de la entrada, al oeste, al ala de levante; `t`, del monte al huerto.
"""
import math

import numpy as np
from shapely.geometry import Polygon

import planta
from obra import VIDRIO, Obra, Pared, arco, casa, cipres, huecos_regulares, manto, poligono, rect, tapia

RUMBO = 5.4
PIEDRA = (1.00, 0.96, 0.85)
CLARO = (1.00, 1.00, 0.96)
CAL = (0.98, 0.95, 0.90)
ROJO = (0.36, 0.11, 0.09)


def poniente(o):
    """El ala de la entrada: la fachada con la puerta, la del patio, los testeros y su tejado."""
    s0, s1, t0, t1, alero = -37.9, -31.4, -10.3, 16.3, 4.9
    w = Pared(o, (s0, t0), (s0, t1), (0, 0))
    k = w.de(s0, -3.2)
    puerta = w.puerta(k, -0.75, 1.75, 1.75, "recto", 0.5, ROJO, clavos=False)
    otra = w.puerta(w.de(s0, 5.0), -1.45, 0.75, 1.1, "recto", 0.4, ROJO, clavos=False)
    huecos = [puerta, otra]
    for t in (-8.0, 1.2, 9.2, 13.4):
        f = arco(w.de(s0, t), 0.3, 1.6, 0.5, "medio", 6)
        huecos.append({"forma": f, "hondo": 0.45, "fondo": "vidrio", "color": VIDRIO})
        w.aro("poniente", f, 0.16, 0.05, CLARO)
    timpano = [(k + 0.88 * math.cos(q), 1.9 + 0.88 * math.sin(q)) for q in np.linspace(0, math.pi, 13)]
    huecos.append({"forma": timpano, "hondo": 0.25, "fondo": "piedra_mares", "color": CLARO})
    w.muro("poniente", -4.2, alero, huecos, PIEDRA, "piedra_mamposteria")
    w.bloque("poniente", k - 1.15, k + 1.15, 1.72, 1.92, 0.08, CLARO)
    for r, sale in ((0.88, 0.10), (1.55, 0.16)):
        anillo = [(k + q * math.cos(a), 1.92 + q * math.sin(a)) for q, a in [(r, a) for a in np.linspace(0, math.pi, 15)] + [(r + 0.2, a) for a in np.linspace(math.pi, 0, 15)]]
        w.placa("poniente", "piedra_mares", Polygon(anillo), 0, sale, CLARO)
    # La santa del tímpano.
    c = w.p(k, 0, -0.12)[:2]
    o.torno("poniente@mediano", "piedra_mares", c, [(0.13, 1.95), (0.11, 2.2), (0.15, 2.38), (0.06, 2.5), (0.08, 2.6), (0, 2.7)], CLARO, 8)
    arquillos(o, w, alero)
    p = Pared(o, (s1, -5.4), (s1, t1), (-35, 0))
    paso = p.puerta(p.de(s1, -3.2), -0.35, 1.95, 1.7, "medio", 0.4, ROJO, clavos=False)
    p.muro("poniente", -4.2, alero, [paso] + huecos_regulares(p, [(2.4, 3.6, 0.9)], 4.4, 1.6, ROJO), PIEDRA, "piedra_mamposteria")
    for t, n in ((t0, -1), (t1, 1)):
        e = Pared(o, (s0, t), (s1, t), (-34.6, 0))
        h = e.largo / 2
        e.muro("poniente", 0, 0, huecos_regulares(e, [(2.2, 3.4, 0.85)], 3.0, 1.2, ROJO), PIEDRA, "piedra_mamposteria", perfil=[(-h, -4.2), (h, -4.2), (h, alero), (0, 6.1), (-h, alero)])
    o.dos_aguas("tejados", s0, s1, t0, t1, alero, 6.1, a_lo_largo="t", vuelo=0.45)
    o.choca(s0, s1, t0, -4.1, 5.5, -4)
    o.choca(s0, s1, -2.3, t1, 5.5, -4)
    o.choca(s0, s1, -4.1, -2.3, 5.5, 1.75)


def arquillos(o, w, alero):
    """La fila de arquillos ciegos bajo el alero."""
    n = round(w.largo / 0.78)
    l = w.largo / n
    banda = Polygon([(-w.largo / 2, alero - 0.95), (w.largo / 2, alero - 0.95), (w.largo / 2, alero), (-w.largo / 2, alero)])
    for k in range(n):
        banda = banda.difference(Polygon(arco(-w.largo / 2 + (k + 0.5) * l, alero - 1.2, alero - 0.42, l - 0.14, "medio", 4)))
    w.placa("arquillos", "piedra_mares", banda, 0, 0.16, CLARO)
    w.bloque("arquillos", -w.largo / 2, w.largo / 2, alero - 0.18, alero, 0.28, CLARO, desde=0.16)


def iglesia(o):
    s0, s1, t0, t1, alero, cumbre = -22.5, -4.0, -5.5, 3.3, 7.3, 8.3
    m = (t0 + t1) / 2
    w = Pared(o, (s0, t0), (s0, t1), (0, m))
    h, k = w.largo / 2, 0.0
    puerta = w.puerta(k, 0.05, 2.35, 1.5, "recto", 0.5, ROJO, clavos=False)
    ojo = [(k + 0.55 * math.cos(q), 5.6 + 0.55 * math.sin(q)) for q in np.linspace(0, 2 * math.pi, 18, endpoint=False)]
    w.muro("iglesia", 0, 0, [puerta, {"forma": ojo, "hondo": 0.5, "fondo": "vidrio", "color": VIDRIO}], PIEDRA, "piedra_mamposteria", perfil=[(-h, -1.8), (h, -1.8), (h, alero), (k, cumbre), (-h, alero)])
    w.aro("iglesia", ojo, 0.26, 0.10, CLARO)
    # El portal: jambas, dintel, hornacina con el santo y frontón.
    for q in (-1, 1):
        a, b = sorted((q * 0.78, q * 1.25))
        w.bloque("portal", a, b, -0.5, 2.4, 0.14, CLARO)
        w.placa("portal", "piedra_mares", poligono(q * 1.0, 3.35, 0.24, 12), 0.10, 0.20, CLARO)
    for y, a, sale in ((2.4, 1.35, 0.20), (2.72, 1.55, 0.36)):
        w.bloque("portal", -a, a, y, y + 0.14, sale, CLARO)
    w.placa("portal", "piedra_mares", Polygon([(-1.35, 2.54), (1.35, 2.54), (1.35, 3.75), (0, 4.45), (-1.35, 3.75)]).difference(Polygon(arco(0, 3.0, 3.95, 0.5, "medio"))), 0, 0.10, CLARO)
    w.placa("portal", "piedra_mares", Polygon([(-1.75, 3.62), (0, 4.5), (1.75, 3.62), (1.75, 3.8), (0, 4.72), (-1.75, 3.8)]), 0, 0.32, CLARO)
    c = w.p(0, 0, 0.12)[:2]
    o.torno("portal@mediano", "piedra_mares", c, [(0.13, 3.0), (0.10, 3.3), (0.14, 3.5), (0.06, 3.62), (0.08, 3.72), (0, 3.82)], CLARO, 8)
    o.barra("portal", "piedra_mares", w.p(0, 4.6, 0.12), w.p(0, 5.0, 0.12), 0.10, CLARO)
    o.barra("portal", "piedra_mares", w.p(-0.15, 4.85, 0.12), w.p(0.15, 4.85, 0.12), 0.10, CLARO)
    # La espadaña.
    cuerpo = Polygon([(-1.0, 7.9), (1.0, 7.9), (1.0, 10.1), (0, 10.75), (-1.0, 10.1)]).difference(Polygon(arco(0, 8.6, 9.95, 0.95, "medio", 8)))
    for lado, cara in ((0.0, w), (0.0, Pared(o, (s0 + 0.6, t0), (s0 + 0.6, t1), (s0, m)))):
        cara.placa("iglesia", "piedra_mares", cuerpo, -0.3, lado, CLARO)
    for q in (-1, 1):
        o.barra("iglesia", "piedra_mares", w.p(q * 1.2, 10.05, -0.3), w.p(0, 10.85, -0.3), 0.75, CLARO, 0.12)
    c = w.p(0, 0, -0.3)[:2]
    o.torno("campanas@mediano", "hierro", c, [(0.33, 8.75), (0.24, 9.05), (0.17, 9.45), (0, 9.6)], (0.34, 0.28, 0.18), 12)
    o.barra("iglesia", "hierro", (*c, 10.8), (*c, 11.6), 0.05, (0.2, 0.2, 0.2))
    o.barra("iglesia", "hierro", (c[0], c[1] - 0.22, 11.3), (c[0], c[1] + 0.22, 11.3), 0.05, (0.2, 0.2, 0.2))
    for t in (t0, t1):
        p = Pared(o, (s0, t), (s1, t), (-13, m))
        huecos = [{"forma": arco(u, 4.2, 6.2, 0.8, "medio"), "hondo": 0.45, "fondo": "vidrio", "color": VIDRIO} for u in (-6, 0, 6)]
        p.muro("iglesia", -2.6, alero, huecos, CAL if t > 0 else PIEDRA, "revoco" if t > 0 else "piedra_mamposteria")
        for u in np.linspace(-9.0, 9.0, 5):
            p.bloque("iglesia", u - 0.25, u + 0.25, -2.6, alero, 0.18, CLARO)
    e = Pared(o, (s1, t0), (s1, t1), (-13, m))
    e.muro("iglesia", 0, 0, (), PIEDRA, "piedra_mamposteria", perfil=[(-h, 4), (h, 4), (h, alero), (0, cumbre), (-h, alero)])
    o.dos_aguas("tejados", s0 + 0.25, s1, t0, t1, alero, cumbre)
    o.choca(s0, s1, t0, t1, 7.8, -3)
    # La tapia que cierra el patio por el lado del huerto.
    tapia(o, [(-31.4, 3.1), (-22.5, 3.1)], planta.suelo("honorat", RUMBO), 2.6, (0.95, 0.86, 0.76), que="iglesia")


def modelo():
    o = Obra(0.9)
    suelo = planta.suelo("honorat", RUMBO)
    poniente(o)
    casa(o, "norte", -31.4, -15.8, -10.3, -5.4, 4.3, 5.5, [(1.6, 2.7, 0.7)], PIEDRA, "piedra_mamposteria", postigos=ROJO, paso=4.2, ciegos="oe", suelo=0.2)
    iglesia(o)
    casa(o, "alto", -4.0, 6.1, -6.9, -1.1, 8.3, 9.4, [(1.2, 2.3, 0.8), (4.0, 5.2, 0.8), (6.5, 7.4, 0.8)], PIEDRA, "piedra_mamposteria", postigos=ROJO, paso=3.2, ciegos="so", suelo=0.2)
    casa(o, "alto", 6.1, 12.4, -10.8, -3.4, 7.2, 8.3, [(1.2, 2.3, 0.8), (4.2, 5.4, 0.8)], PIEDRA, "piedra_mamposteria", postigos=ROJO, paso=3.0, ciegos="s", suelo=0.2)
    # La fachada blanca del huerto.
    casa(o, "huerto", -4.0, 21.6, -3.4, 3.3, 6.0, 7.2, [(1.0, 2.6, 1.0), (4.0, 5.3, 1.0)], CAL, postigos=ROJO, paso=2.9, ciegos="noe", suelo=-0.6, puertas=[("s", -0.35, 2.4, 1.3, "recto"), ("s", 0.45, 2.4, 1.3, "recto")])
    w = Pared(o, (-4.0, 3.3), (21.6, 3.3), (0, 0))
    for u in np.linspace(-w.largo / 2 + 0.3, w.largo / 2 - 0.3, 40):
        w.bloque("mensulas@grande", u - 0.07, u + 0.07, 5.5, 5.8, 0.32, CLARO)
    casa(o, "levante", 18.6, 32.7, -10.9, -1.0, 4.4, 5.8, [(1.1, 2.3, 0.9)], PIEDRA, "piedra_mamposteria", postigos=ROJO, paso=3.6, ciegos="s", suelo=-0.3)
    casa(o, "levante", 21.6, 32.7, -1.0, 15.9, 5.2, 7.0, [(0.9, 2.1, 0.95), (4.2, 5.5, 0.95)], CAL, postigos=ROJO, paso=3.7, ciegos="n", suelo=-1.2, cuatro=True, puertas=[("o", 0.35, 2.3, 1.2, "recto")])
    # Las casas sueltas de abajo.
    casa(o, "sueltas", 14.7, 29.8, 24.6, 31.2, -3.6, -2.2, [(1.0, 2.1, 0.85)], PIEDRA, "piedra_mamposteria", postigos=ROJO, paso=4.0, suelo=-6.5, puertas=[("n", 0.2, 2.3, 1.1, "recto")])
    casa(o, "sueltas", 44.0, 52.0, 14.2, 19.8, 1.0, 2.2, [(1.0, 2.1, 0.85)], PIEDRA, "piedra_mamposteria", postigos=ROJO, paso=3.4, suelo=-2.0)
    # Los suelos: la explanada, el patio y el camino enlosado del huerto con su pretil.
    losa = (0.86, 0.80, 0.70)
    manto(o, "suelos", "piedra_mamposteria", rect(-31.4, -22.5, -5.4, 3.0), suelo, 0.08, losa)
    # La explanada de poniente, de cemento, donde acaba la carretera.
    llegada = [(-68, -4), (-58, -10), (-42, -12), (-37.6, -4), (-37.6, 21), (-52, 24), (-66, 14)]
    manto(o, "suelos", "hormigon", llegada, suelo, 0.08, (0.50, 0.48, 0.44), 3.0)
    camino = Polygon([(-41, 16.9), (-31, 16.6), (-20, 15.0), (24, 15.6), (24, 16.4), (42, 16.8), (42, 20.6), (24, 20.4), (-20, 18.9), (-41, 20.5)])
    manto(o, "suelos", "piedra_mamposteria", camino, suelo, 0.07, losa)
    tapia(o, [(-38, 20.9), (-20, 19.3), (12, 20.4), (24, 20.8)], suelo, 0.75, PIEDRA)
    tapia(o, [(-20.5, 14.6), (-20.5, 6.5)], suelo, 0.6, PIEDRA)
    tapia(o, [(-20.5, 14.6), (2.0, 14.9)], suelo, 0.6, PIEDRA)
    tapia(o, [(6.0, 14.9), (20.5, 15.2)], suelo, 0.6, PIEDRA)
    # Las hileras de la viña, de verde apagado sobre alambres.
    for s in np.arange(-17.5, 12, 2.1):
        if abs(s - 1.8) > 1.4:
            for t in np.arange(7.2, 13.6, 1.6):
                y = suelo(s, t)
                o.barra("vina@grande", "tablas", (s, t, y - 0.3), (s, t, y + 1.4), 0.07, (0.42, 0.34, 0.26))
            a, b = suelo(s, 7.2), suelo(s, 13.6)
            for h in (0.7, 1.3):
                o.barra("vina@mediano", "hierro", (s, 7.2, a + h), (s, 13.6, b + h), 0.015, (0.4, 0.4, 0.4))
    for s, t, alto in ((-27.8, 5.2, 8.5), (-25.4, 5.6, 9.5), (-23.2, 5.4, 8.0), (13.2, 6.6, 8.8), (15.0, 8.4, 7.6), (14.2, 12.0, 7.0), (30.5, 21.6, 9.5)):
        cipres(o, s, t, alto, suelo(s, t))
        o.choca(s - 0.25, s + 0.25, t - 0.25, t + 0.25, suelo(s, t) + 2, suelo(s, t) - 1)
    return o
