"""La iglesia parroquial de Santa Bàrbara, con su escalinata y el jardín de las palmeras.

Medido: la planta y la escalera (Catastro) y la nave (láser del IGN). Medido en dos fotos cuadradas con la planta: las
molduras, el ojo, el portal y la torre; la cúpula, la linterna y la figura. Visto en fotos: los rosetones del crucero y las
cupulitas de los rincones. A ojo: la pared del norte y el fondo del jardín.

`s` va de la cabecera (-18) a la fachada (33) y la escalera (42); `t`, del patio del norte a la calle del sur.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

from figura import figura
from obra import CIMIENTO, OSCURO, VIDRIO, Obra, Pared, arco, paredes, poligono, rect

MARES = (0.98, 0.90, 0.76)
SILLAR = (1.00, 0.97, 0.88)
VIEJA = (0.80, 0.74, 0.64)
ROSA = (0.96, 0.70, 0.52)
TIERRA = (0.55, 0.45, 0.34)
VERDE = (0.05, 0.36, 0.20)
PIEDRA = (0.95, 0.88, 0.78)
F = 1.5  # el suelo de la iglesia sobre el de la calle de detrás
CERO = 95.38  # la altura sobre el mar de ese suelo
FRENTE = 32.8
ALA = 15.0


def modelo():
    o = Obra(1.1)
    fachada(o)
    nave(o)
    crucero(o)
    cupula(o)
    torre(o)
    jardin(o)
    o.choca(10.8, 33.0, -8.4, 9.75, 13.5, -2)
    o.choca(28.7, 33.05, 9.5, 14.2, 18.0, -2)
    o.choca(-6.0, 6.3, -15.5, 16.2, ALA, -2)
    o.choca(-17.8, -5.0, -5.7, 6.1, ALA, -2)
    o.choca(-17.8, 11.0, -11.0, -5.7, 7.5, -2)
    o.choca(-17.8, 11.0, 5.0, 11.4, 10.5, -2)
    o.choca(-17.8, -7.0, 11.0, 15.4, 10.5, -2)
    return o


def franja(w, y, que="fachada", sale=0.15):
    h = w.largo / 2
    w.bloque(que, -h - sale, h + sale, y, y + 0.10, sale, VIEJA)
    w.bloque(que, -h - sale / 2, h + sale / 2, y - 0.10, y, sale / 2, VIEJA)


def fachada(o):
    w = Pared(o, (32.63, -8.24), (32.97, 9.55), (0, 0))
    h, k = w.largo / 2, w.de(FRENTE, 0.48)
    ojo = shapely.Point(w.de(FRENTE, 0.62), F + 8.15).buffer(1.05, quad_segs=9)
    puerta = arco(k, F, F + 3.3, 2.1, "recto")
    color = (0.42, 0.20, 0.10)
    w.panel("puertas", "tablas", puerta, -0.4, color)
    for q in (-1, 1):
        for y in np.arange(F + 0.12, F + 3.1, 0.40):
            for x in (0.30, 0.76):
                w.bloque("puertas@mediano", k + q * x - 0.20, k + q * x + 0.20, y, y + 0.33, -0.36, np.array(color) * 1.12, "tablas", desde=-0.4)
        w.bloque("clavos@menudo", k + q * 0.2 - 0.05, k + q * 0.2 + 0.05, F + 1.2, F + 1.4, -0.31, (0.1, 0.1, 0.1), "hierro", desde=-0.36)
    w.bloque("puertas@mediano", k - 0.03, k + 0.03, F, F + 3.3, -0.33, np.array(color) * 0.6, "tablas", desde=-0.4)
    nicho = arco(k + 0.02, F + 4.55, F + 5.85, 0.95, "medio")
    w.muro("fachada", CIMIENTO, F + 13.2, [{"forma": puerta, "hondo": 0.4}, {"forma": list(ojo.exterior.coords)[:-1], "hondo": 0.5}, {"forma": nicho, "hondo": 0.45, "fondo": "piedra_mares", "color": VIEJA}], MARES)
    w.panel("ventanas", "vidrio", ojo, -0.5, (0.12, 0.10, 0.10))
    calado = [shapely.Point(w.de(FRENTE, 0.62) + 0.62 * math.cos(q), F + 8.15 + 0.62 * math.sin(q)).buffer(0.21, quad_segs=3) for q in np.linspace(0, 2 * math.pi, 9)[:-1]]
    w.placa("tracerias@mediano", "tablas", ojo.difference(shapely.union_all([*calado, shapely.Point(w.de(FRENTE, 0.62), F + 8.15).buffer(0.25)])), -0.45, -0.38, (0.24, 0.15, 0.11))
    for r, sale in ((0.33, 0.06), (0.16, 0.12)):
        w.placa("fachada", "piedra_mares", ojo.buffer(r).difference(ojo), 0, sale, SILLAR)
    for y in (6.85, 9.95):
        franja(w, F + y)
    w.bloque("fachada", -h - 0.12, h + 0.12, F + 13.05, F + 13.25, 0.12, VIEJA, desde=-1.3)
    # La parte de arriba, ennegrecida, y el hueco tapiado de la izquierda.
    a, b = sorted((w.de(FRENTE, 6.56), w.de(FRENTE, 4.6)))
    w.bloque("fachada", a, b, F + 1.95, F + 3.9, 0.012, (1.0, 0.86, 0.72), "revoco")
    # El remate se ve por detrás, por encima del tejado.
    d = Pared(o, w.a - w.n * 1.3, w.b - w.n * 1.3, w.medio + w.n)
    d.muro("fachada", 10.5, F + 13.2, (), VIEJA)
    o.tapa("fachada", "piedra_mares", [(31.33, -8.24), (32.63, -8.24), (32.97, 9.55), (31.67, 9.55)], F + 13.25, VIEJA)
    for t in (-8.24,):
        l = Pared(o, (31.33, t), (32.63, t), (31, 0))
        l.muro("fachada", CIMIENTO, F + 13.2, (), VIEJA)
    portal(o, w, k)
    # Los bancos de piedra a los lados de la puerta.
    for q in (-1, 1):
        a, b = sorted((k + q * 2.6, k + q * 7.0))
        w.bloque("fachada", a, b, F - 0.2, F + 0.42, 0.42, VIEJA)


def portal(o, w, k):
    """Yeso y piedra: dos pilastras, el entablamento, la hornacina con la santa, los jarrones y la cruz."""
    for q in (-1, 1):
        a, b = sorted((k + q * 1.18, k + q * 1.56))
        w.bloque("portal", a, b, F, F + 3.55, 0.16, SILLAR)
        w.bloque("portal", a + 0.09, b - 0.09, F + 1.25, F + 3.2, 0.20, PIEDRA)
        w.bloque("portal", a - 0.06, b + 0.06, F, F + 1.0, 0.24, SILLAR)
        w.bloque("portal", a - 0.10, b + 0.10, F + 1.0, F + 1.12, 0.29, SILLAR)
        w.bloque("portal", a - 0.08, b + 0.08, F + 3.45, F + 3.62, 0.26, SILLAR)
        c = w.p(k + q * 1.30, 0, 0.18)[:2]
        o.torno("portal@grande", "piedra_mares", c, [(0.17, F + 4.38), (0.17, F + 4.50), (0.08, F + 4.56), (0.20, F + 4.78), (0.13, F + 4.92), (0.05, F + 5.0), (0.10, F + 5.1), (0.0, F + 5.22)], SILLAR, 10)
        # Las volutas que abrazan la hornacina.
        x = [(k + q * u, F + y) for u, y in ((0.64, 4.42), (1.02, 4.42), (0.98, 4.60), (0.80, 4.70), (0.76, 5.0), (0.80, 5.2), (0.64, 5.25))]
        w.placa("portal", "piedra_mares", Polygon(x), 0, 0.12, SILLAR)
        a, b = sorted((k + q * 0.50, k + q * 0.66))
        w.bloque("portal", a, b, F + 4.42, F + 5.45, 0.17, SILLAR)
    w.bloque("portal", k - 1.18, k + 1.18, F + 3.3, F + 3.62, 0.14, SILLAR)
    w.bloque("portal", k - 1.60, k + 1.60, F + 3.62, F + 4.10, 0.17, PIEDRA)
    w.bloque("portal", k - 1.70, k + 1.70, F + 4.10, F + 4.20, 0.30, SILLAR)
    w.bloque("portal", k - 1.80, k + 1.80, F + 4.20, F + 4.33, 0.42, SILLAR)
    w.bloque("portal", k - 0.75, k + 0.75, F + 4.33, F + 4.55, 0.22, SILLAR)
    w.bloque("portal@mediano", k - 0.16, k + 0.16, F + 3.70, F + 4.02, 0.24, SILLAR, desde=0.17)
    w.aro("portal", arco(k + 0.02, F + 4.55, F + 5.85, 0.95, "medio"), 0.17, 0.20, SILLAR, pie=F + 5.35)
    w.placa("portal", "piedra_mares", Polygon([(k - 0.5, F + 6.0), (k + 0.5, F + 6.0), (k + 0.22, F + 6.14), (k + 0.12, F + 6.32), (k - 0.12, F + 6.32), (k - 0.22, F + 6.14)]), 0, 0.17, SILLAR)
    w.bloque("portal@grande", k - 0.045, k + 0.045, F + 6.3, F + 6.95, 0.10, SILLAR)
    w.bloque("portal@grande", k - 0.22, k + 0.22, F + 6.62, F + 6.71, 0.10, SILLAR)
    figura(o, w.p(k + 0.02, 0, -0.16)[:2], F + 4.55, 1.12, (0.86, 0.80, 0.70))


def nave(o):
    for t, n in ((9.75, 1), (-8.4, -1)):
        w = Pared(o, (10.8, t), (31.6, t), (20, 0))
        huecos = []
        if n < 0:
            for s in (14.5, 20.0, 25.5):
                f = arco(w.de(s, t), 8.6, 10.2, 0.9, "medio")
                w.panel("ventanas", "vidrio", f, -0.4, VIDRIO)
                huecos.append({"forma": f, "hondo": 0.45})
                w.aro("nave", f, 0.15, 0.04, SILLAR)
        w.muro("nave", CIMIENTO, 11.9, huecos, ROSA if n > 0 else MARES, "revoco" if n > 0 else "piedra_mares")
        w.bloque("nave", -w.largo / 2, w.largo / 2, 11.7, 11.9, 0.14, SILLAR)
        if n > 0:
            # Los agujeros de los andamios, que siguen abiertos.
            for i, y in enumerate((3.4, 5.6, 7.8, 10.0)):
                for s in np.arange(12.6 + (i % 2) * 1.3, 28, 2.6):
                    w.bloque("mechinales@mediano", w.de(s, t) - 0.07, w.de(s, t) + 0.07, y, y + 0.15, 0.006, OSCURO, "hueco")
            o.barra("bajantes@mediano", "hierro", w.p(w.de(28.2, t), 0.6, 0.09), w.p(w.de(28.2, t), 11.7, 0.09), 0.10, (0.32, 0.27, 0.24))
    o.dos_aguas("tejado", 9.5, 31.4, -8.4, 9.75, 11.9, 14.0, en=0.6, vuelo=0.3)


def crucero(o):
    """Los tres brazos, con su rosetón, y los rincones con cupulita."""
    brazos = [([(-5.98, 5.0), (-5.98, 15.68), (4.84, 16.33), (5.1, 5.0)], (0, 1)), ([(-4.72, -15.65), (-4.95, -5.0), (6.27, -5.0), (6.19, -15.31)], (0, -1)), ([(-17.67, -5.74), (-17.77, 6.13), (-5.0, 6.1), (-5.0, -5.7)], (-1, 0)), ([(5.0, -5.6), (5.0, 6.2), (10.8, 6.2), (10.8, -5.6)], (1, 0))]
    alto = [ALA, ALA, ALA, 14.6]
    for (planta, mira), y1 in zip(brazos, alto):
        for w in paredes(o, planta):
            if w.n @ np.array(mira) < -0.7:
                continue
            final = w.n @ np.array(mira) > 0.7
            h = w.largo / 2
            huecos = []
            if final and mira[0] <= 0:
                g = shapely.Point(0, 11.9).buffer(1.15, quad_segs=9)
                huecos.append({"forma": list(g.exterior.coords)[:-1], "hondo": 0.45})
                w.panel("ventanas", "vidrio", g, -0.45, (0.13, 0.13, 0.16))
                petalos = [shapely.Point(0.72 * math.cos(q), 11.9 + 0.72 * math.sin(q)).buffer(0.20, quad_segs=3) for q in np.linspace(0, 2 * math.pi, 13)[:-1]]
                w.placa("tracerias@mediano", "piedra_mares", g.difference(shapely.union_all([*petalos, shapely.box(-0.33, 11.57, 0.33, 12.23)])), -0.4, -0.24, SILLAR)
                w.placa("crucero", "piedra_mares", g.buffer(0.32).difference(g), 0, 0.08, SILLAR)
            w.muro("crucero", CIMIENTO, y1, huecos, ROSA, "revoco")
            for y, alto_, sale in ((y1 - 0.42, 0.10, 0.08), (y1 - 0.16, 0.16, 0.20), (y1, 0.14, 0.34)):
                w.bloque("crucero", -h - sale, h + sale, y, y + alto_, sale, VIEJA if y == y1 else SILLAR)
            w._reves("crucero", -h, h, y1 - 1.5, y1 + 0.14, -0.35, ROSA, "revoco")
            o.cara("crucero", "piedra_mares", [w.p(-h, y1 + 0.14, -0.35), w.p(h, y1 + 0.14, -0.35), w.p(h, y1 + 0.14, 0.34), w.p(-h, y1 + 0.14, 0.34)], (0, 0, 1), VIEJA)
            if final and mira[1] or mira == (-1, 0) and final:
                w.bloque("crucero", -h, h, CIMIENTO, 1.1, 0.10, VIEJA)
    o.dos_aguas("tejado", -5.6, 4.7, 4.6, 15.6, ALA - 1.1, ALA - 0.1, a_lo_largo="t", vuelo=0.0, tejas=False)
    o.dos_aguas("tejado", -4.6, 5.9, -15.2, -4.6, ALA - 1.1, ALA - 0.1, a_lo_largo="t", vuelo=0.0, tejas=False)
    o.dos_aguas("tejado", -17.4, -4.6, -5.4, 5.8, ALA - 1.1, ALA - 0.1, vuelo=0.0, tejas=False)
    o.dos_aguas("tejado", 4.6, 10.5, -5.3, 5.9, 13.4, 14.4, vuelo=0.0, tejas=False)
    # Los rincones: capillas bajas con teja y cada una con su cupulita.
    rincones = [((-17.78, -7.1, 5.6, 15.2), (-8.1, 7.8), 10.2, "t", 1), ((-17.55, -5.0, -11.0, -5.7), (-7.55, -7.8), 7.4, "t", -1), ((5.0, 10.85, 5.8, 11.35), (7.55, 8.2), 9.6, "t", 1), ((6.2, 11.0, -10.35, -5.6), (8.15, -7.7), 9.6, "t", -1)]
    for (s0, s1, t0, t1), c, y, _, n in rincones:
        for w in paredes(o, rect(s0, s1, t0, t1)):
            if w.n[1] * n > -0.5:
                huecos = []
                if w.n[1] * n > 0.5 and s0 > 0 and n > 0:
                    huecos.append(w.puerta(w.de(8.0, t1), 0.55, 2.9, 1.3, "recto", 0.3, (0.50, 0.07, 0.05), clavos=False))
                    w.aro("rincones", huecos[0]["forma"], 0.2, 0.06, SILLAR, pie=0.55)
                elif w.largo > 7 and w.n[1] * n > 0.5:
                    huecos += [w.ventana(u, 4.6, 6.0, 0.9, 0.25) for u in (-w.largo / 4, w.largo / 4)]
                w.muro("rincones", CIMIENTO, y, huecos, ROSA, "revoco")
                w.bloque("rincones", -w.largo / 2, w.largo / 2, y - 0.18, y, 0.16, SILLAR)
        a, b = (t1 + 0.3, t0) if n > 0 else (t0 - 0.3, t1)
        sube = min(1.5, abs(b - a) * 0.28)
        o.faldon("tejado", [(s0 - 0.25, a, y + 0.1), (s1 + 0.25, a, y + 0.1), (s1 + 0.25, b, y + 0.1 + sube), (s0 - 0.25, b, y + 0.1 + sube)])
        o.alero((s0 - 0.25, a, y + 0.1), (s1 + 0.25, a, y + 0.1), (0, n))
        for s, m in ((s0, -1), (s1, 1)):
            o.cara("rincones", "revoco", [(s, a - n * 0.3, y), (s, b, y), (s, b, y + sube)], (m, 0, 0), ROSA)
        o.prisma("cupulitas", poligono(*c, 1.5, 8), y - 0.2, 12.7, ROSA, "revoco")
        o.cornisa("cupulitas", poligono(*c, 1.5, 8), 12.7, [(0.10, 0.08), (0.12, 0.20)], SILLAR)
        o.torno("cupulitas", "hormigon", c, [(1.52 * math.cos(q), 12.92 + 1.45 * math.sin(q)) for q in np.linspace(0, math.pi / 2, 7)], (0.62, 0.58, 0.52), 16)
        o.torno("cupulitas@grande", "piedra_mares", c, [(0.12, 14.3), (0.2, 14.5), (0.0, 14.8)], SILLAR, 8)


def cupula(o):
    c = (0.0, 0.0)
    gris, claro = (0.66, 0.59, 0.50), (0.80, 0.70, 0.56)
    o.prisma("cupula", poligono(*c, 5.55, 8), 12.5, 15.0, ROSA, "revoco")
    o.cornisa("cupula", poligono(*c, 5.55, 8), 15.0, [(0.12, 0.10), (0.14, 0.25)], VIEJA)
    # Un primer escalón y la media naranja, con sus nervios.
    o.torno("cupula", "hormigon", c, [(5.45, 15.2), (5.35, 16.0), (4.95, 16.45), (4.75, 16.5)], gris, 40)
    media = [(4.72 * math.cos(q), 16.45 + 2.75 * math.sin(q)) for q in np.linspace(0, math.radians(66), 9)]
    o.torno("cupula", "hormigon", c, media, claro, 40)
    for k in range(12):
        q = 2 * math.pi * k / 12
        for (r0, y0), (r1, y1) in zip(media[:-1], media[1:]):
            o.barra("cupula", "hormigon", (r0 * math.cos(q), r0 * math.sin(q), y0 + 0.03), (r1 * math.cos(q), r1 * math.sin(q), y1 + 0.03), 0.34, gris, 0.16)
    # La linterna, de ocho lados, con ventanas de medio punto.
    ocho = poligono(*c, 1.55, 8)
    o.cornisa("linterna", poligono(*c, 1.85, 8), 18.75, [(0.22, 0.0), (0.12, 0.10)], SILLAR)
    for w in paredes(o, ocho):
        f = arco(0, 19.75, 21.35, 0.66, "medio", 6)
        w.muro("linterna", 19.0, 22.0, [{"forma": f, "hondo": 0.3, "fondo": "vidrio", "color": (0.20, 0.24, 0.28)}], ROSA, "revoco")
        w.aro("linterna", f, 0.10, 0.05, SILLAR)
        for q in (-1, 1):
            w.bloque("linterna", *sorted((q * w.largo / 2, q * (w.largo / 2 - 0.16))), 19.0, 22.0, 0.06, SILLAR)
        for u in np.arange(-w.largo / 2 + 0.1, w.largo / 2, 0.21):
            w.bloque("linterna@mediano", u, u + 0.10, 22.0, 22.13, 0.16, SILLAR)
    y = o.cornisa("linterna", ocho, 22.13, [(0.10, 0.22), (0.12, 0.34)], SILLAR)
    o.torno("linterna", "hormigon", c, [(1.70, y), (1.70, y + 0.12)] + [(1.62 * math.cos(q), y + 0.12 + 1.35 * math.sin(q)) for q in np.linspace(0, math.radians(75), 7)], gris, 24)
    o.torno("linterna", "piedra_mares", c, [(0.50, 23.7), (0.52, 23.9), (0.36, 24.0), (0.34, 24.45), (0.46, 24.5), (0.46, 24.6), (0.0, 24.6)], SILLAR, 12)
    figura(o, c, 24.6, 3.2, (0.92, 0.78, 0.58), "figura_alta", (0.8, 0.6))


def torre(o):
    planta = [(28.81, 9.55), (32.97, 9.55), (33.05, 14.21), (28.70, 14.0)]
    m = Polygon(planta).centroid.coords[0]
    fin = 17.05
    for w in paredes(o, planta):
        h = w.largo / 2
        f = arco(0, 14.95, 16.65, 0.95, "medio")
        w.muro("torre", CIMIENTO, 14.5, (), MARES)
        w.muro("torre", 14.5, fin, [{"forma": f, "hondo": 0.6}], (1.0, 0.80, 0.62))
        w.aro("torre", f, 0.10, 0.05, SILLAR)
        for x in np.arange(-0.36, 0.4, 0.12):
            w.bloque("rejas@menudo", x - 0.012, x + 0.012, 14.95, 15.75, -0.25, OSCURO, "hierro", desde=-0.28)
        w.bloque("rejas@menudo", -0.47, 0.47, 15.73, 15.77, -0.24, OSCURO, "hierro", desde=-0.29)
        for y in (7.2, 9.85, 12.4, 14.5):
            franja(w, y, "torre", 0.11)
        if w.n[0] > 0.7:
            # El reloj de sol, bajo las campanas.
            w.bloque("torre@grande", -0.55, 0.55, 13.05, 14.15, 0.02, (0.72, 0.70, 0.66), "revoco")
            w.bloque("torre@mediano", -0.02, 0.02, 13.25, 13.95, 0.18, OSCURO, "hierro", desde=0.02)
        w.bloque("torre", -h - 0.06, h + 0.06, CIMIENTO, F + 0.5, 0.06, VIEJA)
    p = Polygon(planta)
    o.tapa("torre", "piedra_mares", p, 14.6, VIEJA)
    o.tapa("torre", "piedra_mares", p, fin - 0.02, VIEJA, abajo=True)
    o.torno("campanas@grande", "hierro", m, [(0.62, 15.1), (0.50, 15.5), (0.38, 16.1), (0.22, 16.4), (0.0, 16.45)], (0.34, 0.30, 0.20), 14)
    o.barra("campanas@grande", "tablas", (m[0], m[1] - 1.9, 16.5), (m[0], m[1] + 1.9, 16.5), 0.2, (0.34, 0.26, 0.18))
    y = o.cornisa("torre", p, fin, [(0.10, 0.10), (0.10, 0.24), (0.12, 0.42)], VIEJA)
    q = 1.45
    c = lambda r: [(m[0] - r, m[1] - r), (m[0] + r, m[1] - r), (m[0] + r, m[1] + r), (m[0] - r, m[1] + r)]  # noqa: E731
    o.tronco("torre", c(q), c(0.13), y, 21.9, VIEJA)
    o.torno("torre@grande", "piedra_mares", m, [(0.18, 21.75), (0.24, 21.9), (0.24, 22.05), (0.12, 22.2), (0.0, 22.3)], SILLAR, 8)
    for s, t in p.buffer(-0.05, join_style="mitre").exterior.coords[:-1]:
        o.torno("remates@grande", "piedra_mares", (s, t), [(0.20, y), (0.20, y + 0.3), (0.13, y + 0.36), (0.19, y + 0.55), (0.12, y + 0.85), (0.15, y + 0.95), (0.0, y + 1.05)], SILLAR, 8)


def jardin(o):
    """La escalinata entre muros de piedra, las barandas verdes y el jardín del costado."""
    escalera = (37.0, 42.0, -1.25, 6.2)
    s0, s1, t0, t1 = escalera
    n = 13
    alto = 1.95 / n
    # Delante de la puerta y los dos parterres.
    o.prisma("jardin", rect(32.5, s0, -8.4, 16.9), CIMIENTO, F, PIEDRA, "piedra_mamposteria", cubierta="losa_clara", color_tapa=(0.92, 0.86, 0.78))
    for k in range(n):
        a = s0 + k * (s1 - s0) / n
        y = F - k * alto
        o.prisma("escalera", rect(a, a + (s1 - s0) / n + 0.03, t0 - 0.1, t1 + 0.1), CIMIENTO, y - alto + 0.002, PIEDRA, base=False)
        o.prisma("escalera@grande", rect(a + (s1 - s0) / n - 0.03, a + (s1 - s0) / n + 0.05, t0 - 0.05, t1 + 0.05), y - alto - 0.05, y - alto + 0.01, SILLAR, base=True)
    for a, b in ((-8.4, t0), (t1, 16.9)):
        g = rect(s0, s1 + 0.2, a, b)
        o.prisma("jardin", g, -2.4, F + 0.12, (0.95, 0.86, 0.74), "piedra_mamposteria", tapa=False)
        o.tapa("jardin", "piedra_mamposteria", g.difference(rect(s0 + 0.0, s1 - 0.25, a + 0.45, b - 0.45)), F + 0.12, SILLAR)
        o.tapa("jardin", "revoco", rect(s0, s1 - 0.25, a + 0.45, b - 0.45), F + 0.02, TIERRA)
        o.choca(s0, s1 + 0.2, a, b, F + 0.1, -2)
    # El jardín al pie de la nave: baja hacia el crucero.
    s = [(4.9, 0.25), (12.0, 0.45), (28.0, F), (32.6, F)]
    for (a, y0), (b, y1) in zip(s[:-1], s[1:]):
        o.cara("jardin", "revoco", [(a, 9.7, y0), (b, 9.7, y1), (b, 16.6, y1), (a, 16.6, y0)], (0, 0, 1), TIERRA)
        w = Pared(o, (a, 16.9), (b, 16.9), (10, 0))
        k = 1 if w.d[0] > 0 else -1
        h = w.largo / 2
        f = [(-k * h, -2.0), (k * h, -2.0), (k * h, y1 + 0.55), (-k * h, y0 + 0.55)]
        w.placa("jardin", "piedra_mamposteria", Polygon(f), -0.35, 0, (0.95, 0.86, 0.74))
        Pared(o, w.a - w.n * 0.35, w.b - w.n * 0.35, w.medio + w.n).panel("jardin", "piedra_mamposteria", [(-u, v) for u, v in f], 0, (0.95, 0.86, 0.74))
        m = max(1, round((b - a) / 2))
        for i in range(m):
            p, q = a + (b - a) * i / m, a + (b - a) * (i + 1) / m
            o.choca(p, q, 9.7, 16.9, y0 + (y1 - y0) * (i + 0.5) / m, -2)
        o.choca(a, b, 16.5, 16.95, max(y0, y1) + 0.5, -2)
    for k in range(7):
        a = s0 + k * 2 * (s1 - s0) / n
        o.choca(a, min(a + 2 * (s1 - s0) / n, s1 + 0.1), t0 - 0.1, t1 + 0.1, F - (2 * k + 1) * alto, -2)
    o.choca(32.5, s0, -8.4, 16.9, F, -2)
    # Barandas verdes de tubo, junto a la escalera y al borde de los muros.
    for a, b in (((s1, t1 + 0.2), (s1, 16.6)), ((s1, t0 - 0.2), (s1, -8.2)), ((s1, t1 + 0.2), (s0 - 1.0, t1 + 0.2)), ((s1, t0 - 0.2), (s0 - 1.0, t0 - 0.2))):
        a, b = np.array(a), np.array(b)
        y = F + 0.12
        for h in (0.45, 0.9):
            o.barra("barandas@grande", "pintura", (*a, y + h), (*b, y + h), 0.05, VERDE)
        m = max(2, round(np.hypot(*(b - a)) / 1.8))
        for f in np.linspace(0, 1, m + 1):
            p = a + (b - a) * f
            o.barra("barandas@grande", "pintura", (*p, y - 0.1), (*p, y + 0.9), 0.05, VERDE)
