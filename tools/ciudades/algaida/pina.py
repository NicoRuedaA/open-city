"""La iglesia de Sant Cosme i Sant Damià, en Pina.

Medido: la planta (Catastro) y las alturas de la nave, las torres y la cabecera (láser del IGN). Leído: puerta con dintel
y frontón de triángulo, rosetón encima, remate en frontón con cruz y dos campanarios coronados por los dos santos. Las
medidas de esos adornos son a ojo.

`s` va de la fachada (-23,5) a la rectoría (21); `t`, de la calle del norte a la del sur.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

from obra import CIMIENTO, OSCURO, VIDRIO, Obra, Pared, arco, huecos_regulares, paredes, poligono, rect

MARES = (1.00, 0.97, 0.90)
CLARO = (1.00, 1.00, 0.97)
REVOCO = (0.88, 0.80, 0.68)


def modelo():
    o = Obra()
    frente, fin, t0, t1, medio = -23.45, -0.15, -7.9, 7.15, -0.35
    alero, cumbre = 13.2, 17.6
    # La nave, con contrafuertes y ventanas de medio punto.
    for n, t in ((-1, t0), (1, t1)):
        w = Pared(o, (-19.4, t), (fin, t), (-10, 0))
        huecos = []
        for k in range(4):
            c = w.de(-19.4 + (k + 0.5) * 4.81, t)
            f = arco(c, 7.6, 10.7, 1.5, "medio")
            w.panel("ventanas", "vidrio", f, -0.4, VIDRIO)
            huecos.append({"forma": f, "hondo": 0.45})
            w.aro("nave", f, 0.2, 0.07, CLARO, pie=7.6)
            calado = Polygon(f).difference(shapely.union_all([Polygon(arco(c + q * 0.34, 7.6, 9.9, 0.56, "medio", 5)) for q in (-1, 1)] + [shapely.Point(c, 10.2).buffer(0.22, quad_segs=4)]))
            w.placa("tracerias@mediano", "piedra_mares", calado, -0.4, -0.25, CLARO)
        w.muro("nave", CIMIENTO, alero, huecos, MARES)
        for k in range(1, 5):
            c = w.de(-19.4 + k * 4.81, t) + (0.0 if k < 4 else -n * 0.35 * w.d[0])
            w.bloque("nave", c - 0.38, c + 0.38, CIMIENTO, 11.2, 0.42, MARES)
            o.cara("nave", "piedra_mares", [w.p(c - 0.38, 11.2, 0.42), w.p(c + 0.38, 11.2, 0.42), w.p(c + 0.38, 12.0, 0), w.p(c - 0.38, 12.0, 0)], (*w.n, 1), CLARO)
        w.bloque("nave", -w.largo / 2, w.largo / 2, 6.6, 6.76, 0.10, CLARO)
        w.bloque("nave", -w.largo / 2, w.largo / 2, alero - 0.35, alero, 0.18, CLARO)
        w.bloque("nave", -w.largo / 2, w.largo / 2, CIMIENTO, 0.8, 0.12, (0.86, 0.82, 0.76))
    atras = Pared(o, (fin, t0), (fin, t1), (-10, 0))
    h = atras.largo / 2
    atras.muro("nave", 0, 0, (), MARES, perfil=[(-h, 5), (h, 5), (h, alero), (atras.de(fin, medio), cumbre), (-h, alero)])
    o.dos_aguas("tejado", -20.6, fin, t0, t1, alero, cumbre, en=medio, vuelo=0.4)
    fachada(o, frente, medio)
    # Las dos torres; en la del sur, el cuerpo de campanas es más alto.
    torre(o, -21.4, -5.88, 1.98, 13.6, 17.6)
    torre(o, -21.45, 5.1, 2.0, 14.9, 19.8)
    # La cabecera, algo más baja que la nave, la sacristía y la rectoría.
    for w in paredes(o, rect(fin, 9.75, -5.3, 3.5)):
        if w.n[0] > -0.5:
            w.muro("cabecera", CIMIENTO, 12.6, huecos_regulares(w, [(8.4, 10.2, 1.0)], 4.8, 1.4, forma="medio"), MARES)
            w.bloque("cabecera", -w.largo / 2, w.largo / 2, 12.3, 12.6, 0.15, CLARO)
    o.dos_aguas("tejado", fin, 9.75, -5.3, 3.5, 12.6, 14.6, color_testero=MARES)
    for w in paredes(o, rect(fin, 9.8, -7.9, -5.3)):
        if w.n[1] < 0.5 and w.n[0] > -0.5:
            w.muro("cabecera", CIMIENTO, 6.4, huecos_regulares(w, [(3.6, 4.7, 0.8)], 4.4, 1.2), REVOCO, "revoco")
    o.faldon("tejado", [(fin, -8.3, 6.3), (10.1, -8.3, 6.3), (10.1, -5.3, 7.4), (fin, -5.3, 7.4)])
    o.alero((fin, -8.3, 6.3), (10.0, -8.3, 6.3), (0, -1))
    rectoria = [(fin, 7.0), (fin, 3.5), (9.75, 3.5), (9.6, -0.9), (20.95, -0.9), (21.0, 9.1)]
    postigos = (0.36, 0.24, 0.17)
    for w in paredes(o, rectoria):
        huecos = []
        if w.n[1] > 0.7 and w.largo > 15:
            for s in (4.0, 13.5):
                huecos.append(w.puerta(w.de(s, 8), 0.05, 2.7, 1.5, "medio", 0.3))
            huecos += huecos_regulares(w, [(4.0, 5.4, 0.95), (1.0, 2.3, 0.95)], 3.6, 1.6, postigos, salta=[(q["forma"][0][0], q["forma"][1][0], 3) for q in huecos])
        elif w.largo > 3 and w.n[0] > -0.5 and w.medio[0] > 9:
            huecos = huecos_regulares(w, [(4.0, 5.4, 0.95), (1.0, 2.3, 0.95)], 3.6, 1.6, postigos)
        w.muro("rectoria", CIMIENTO, 6.3, huecos, REVOCO, "revoco")
    o.dos_aguas("tejado", 9.75, 20.95, -0.9, 8.6, 6.3, 8.2, color_testero=REVOCO, testero="revoco")
    o.faldon("tejado", [(fin, 7.45, 6.35), (9.75, 8.2, 6.35), (9.75, 3.5, 7.9), (fin, 3.5, 7.9)])
    o.choca(-23.45, fin, t0, t1, 15.0)
    o.choca(-23.4, -19.4, -7.9, -3.9, 19.0)
    o.choca(-23.45, -19.45, 3.1, 7.1, 21.0)
    o.choca(fin, 9.75, -5.3, 3.5, 13.4)
    o.choca(fin, 9.8, -7.9, -5.3, 6.6)
    o.choca_planta(rectoria, 7.0)
    return o


def fachada(o, s, medio):
    w = Pared(o, (s, -3.9), (s, 3.1), (0, 0))
    h, k = w.largo / 2, w.de(s, medio)
    puerta = w.puerta(k, 0.45, 3.9, 2.3, "recto", 0.5, (0.34, 0.23, 0.16))
    rosa = Polygon([(k + 1.35 * math.cos(q), 9.1 + 1.35 * math.sin(q)) for q in np.linspace(0, 2 * math.pi, 28, endpoint=False)])
    w.muro("fachada", CIMIENTO, 14.2, [puerta, {"forma": rosa, "hondo": 0.5}], MARES)
    w.panel("ventanas", "vidrio", rosa, -0.5, VIDRIO)
    for r, sale in ((1.75, 0.09), (1.55, 0.16)):
        w.placa("fachada", "piedra_mares", shapely.Point(k, 9.1).buffer(r, quad_segs=7).difference(rosa), 0, sale, CLARO)
    calado = [shapely.Point(k, 9.1).buffer(0.26, quad_segs=5)]
    for i in range(8):
        q = 2 * math.pi * i / 8
        calado.append(Polygon([(k + r * math.cos(q + a), 9.1 + r * math.sin(q + a)) for r, a in ((0.40, -0.24), (1.02, -0.30), (1.20, 0.0), (1.02, 0.30), (0.40, 0.24))]))
    w.placa("tracerias@mediano", "piedra_mares", rosa.difference(shapely.union_all(calado)), -0.42, -0.22, CLARO)
    # La portada: jambas, dintel y frontón de triángulo.
    for q in (-1, 1):
        a, b = sorted((k + q * 1.2, k + q * 1.75))
        w.bloque("portada", a, b, CIMIENTO, 4.2, 0.16, CLARO)
        w.bloque("portada", a - 0.06, b + 0.06, CIMIENTO, 1.1, 0.22, CLARO)
        w.bloque("portada", a - 0.06, b + 0.06, 4.05, 4.25, 0.24, CLARO)
    w.bloque("portada", k - 1.95, k + 1.95, 4.25, 4.75, 0.18, CLARO)
    w.bloque("portada", k - 2.15, k + 2.15, 4.75, 4.93, 0.36, CLARO)
    punta = Polygon([(k - 2.15, 4.93), (k + 2.15, 4.93), (k, 6.15)])
    w.placa("portada", "piedra_mares", punta, 0, 0.12, MARES)
    w.placa("portada", "piedra_mares", punta.difference(punta.buffer(-0.17, join_style="mitre")), 0.12, 0.36, CLARO)
    for y in (6.6, 11.6, 14.0):
        w.bloque("fachada", -h, h, y, y + 0.16, 0.12, CLARO)
        w.bloque("fachada", -h, h, y + 0.16, y + 0.28, 0.24, CLARO)
    # El remate: frontón con su ojo y la cruz.
    remate = Polygon([(-h, 14.2), (h, 14.2), (h, 14.7), (k, 18.7), (-h, 14.7)])
    w.placa("fachada", "piedra_mares", remate, -0.6, 0.0, MARES)
    w._canto("fachada", "piedra_mares", np.array([(-h, 14.0), (h, 14.0)]), -0.6, 0, MARES, 1)
    Pared(o, w.a - w.n * 0.6, w.b - w.n * 0.6, w.medio + w.n).panel("fachada", "piedra_mares", [(-u, y) for u, y in remate.exterior.coords[:-1]], 0, MARES)
    borde = shapely.LineString([(-h, 14.65), (k, 18.6), (h, 14.65)]).buffer(0.17, cap_style="flat", join_style="mitre")
    w.placa("fachada", "piedra_mares", borde, 0, 0.22, CLARO)
    ojo = shapely.Point(k, 15.9).buffer(0.5, quad_segs=5)
    w.placa("fachada", "hueco", ojo, 0, 0.03, OSCURO)
    w.placa("fachada", "piedra_mares", ojo.buffer(0.18).difference(ojo), 0, 0.10, CLARO)
    c = w.p(k, 0, -0.3)[:2]
    o.prisma("cruz", poligono(*c, 0.28, 4, 45), 18.5, 19.0, CLARO)
    o.barra("cruz", "piedra_mares", (*c, 19.0), (*c, 20.7), 0.20, CLARO)
    o.barra("cruz", "piedra_mares", (c[0], c[1] - 0.5, 20.15), (c[0], c[1] + 0.5, 20.15), 0.20, CLARO)
    m = w.p(k, 0)[:2]
    for sale, y in ((1.7, 0.15), (1.35, 0.3), (1.0, 0.45)):
        o.prisma("grada", rect(s - sale, s, m[1] - 1.9 - sale * 0.5, m[1] + 1.9 + sale * 0.5), CIMIENTO, y, (0.86, 0.82, 0.76))
    o.choca(s - 1.4, s, m[1] - 2.5, m[1] + 2.5, 0.45)


def torre(o, s, t, m, base, alto):
    c = lambda r: [(s - r, t - r), (s + r, t - r), (s + r, t + r), (s - r, t + r)]  # noqa: E731
    for w in paredes(o, c(m)):
        huecos = []
        for y in (3.4, 9.2):
            f = arco(0, y, y + 1.6, 0.6, "medio", 6)
            huecos.append({"forma": f, "hondo": 0.4, "fondo": "hueco"})
            w.aro("torres", f, 0.14, 0.05, CLARO, pie=y)
        w.muro("torres", CIMIENTO, base, huecos, MARES)
        for q in (-1, 1):
            a, b = sorted((q * m, q * (m - 0.45)))
            w.bloque("torres", a, b, 0.9, base, 0.07, CLARO)
        w.bloque("torres", -m, m, CIMIENTO, 0.9, 0.14, (0.86, 0.82, 0.76))
        w.bloque("torres", -m, m, 6.6, 6.88, 0.14, CLARO)
    y = o.cornisa("torres", c(m), base - 0.1, [(0.14, 0.12), (0.14, 0.28), (0.10, 0.14)], CLARO)
    r = m - 0.22
    for w in paredes(o, c(r)):
        f = arco(0, y + 0.55, alto - 0.85, 1.5, "medio", 9)
        w.muro("torres", y, alto, [{"forma": f, "hondo": 0.55, "fondo": "hueco", "color": (0.07, 0.07, 0.08)}], MARES)
        w.aro("torres", f, 0.2, 0.08, CLARO, pie=y + 0.55)
        o.torno("campanas@mediano", "hierro", w.p(0, 0, -0.45)[:2], [(0.48, y + 1.1), (0.35, y + 1.45), (0.26, y + 1.95), (0.0, y + 2.15)], (0.34, 0.28, 0.18), 12)
        for q in (-1, 1):
            a, b = sorted((q * r, q * (r - 0.36)))
            w.bloque("torres", a, b, y, alto, 0.07, CLARO)
    y = o.cornisa("torres", c(r), alto - 0.1, [(0.14, 0.12), (0.12, 0.30), (0.12, 0.40)], CLARO)
    # Pirámide baja de piedra y, encima, el santo.
    o.tronco("torres", c(r + 0.25), c(0.5), y, y + 1.3, (0.90, 0.88, 0.82))
    for p in c(r + 0.18):
        o.torno("remates@grande", "piedra_mares", p, [(0.16, y), (0.16, y + 0.2), (0.24, y + 0.45), (0.07, y + 0.75), (0.0, y + 0.95)], CLARO, 8)
    o.prisma("torres", c(0.42), y + 1.2, y + 1.75, CLARO)
    y += 1.75
    o.torno("santos@grande", "piedra_mares", (s, t), [(0.33, y), (0.31, y + 0.5), (0.24, y + 0.95), (0.29, y + 1.25), (0.12, y + 1.48), (0.09, y + 1.54), (0.16, y + 1.68), (0.14, y + 1.84), (0.0, y + 1.94)], CLARO, 12)
    o.barra("santos@grande", "piedra_mares", (s - 0.3, t, y + 1.15), (s - 0.5, t + 0.05, y + 0.75), 0.13, CLARO)
