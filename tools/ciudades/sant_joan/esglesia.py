"""La iglesia parroquial de Sant Joan Baptista.

Medido: la planta (Catastro), la nave (láser del IGN) y, cuadrando con la planta una foto hecha desde la calle, las
alturas de la torre, las molduras, el portal y las ventanas del sur. Visto en fotos de lejos: la cabecera, las sacristías
y el remate curvo del este. A ojo: el portal y el rosetón del este, y la pared del norte.

`s` va de la cabecera (-21) a la fachada del este (20); `t`, del huerto del norte a la calle del sur.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

from obra import CIMIENTO, OSCURO, VIDRIO, Obra, Pared, arco, paredes, rect

MARES = (1.00, 0.93, 0.80)
SILLAR = (1.00, 0.97, 0.88)
OSCURA = (0.86, 0.80, 0.70)
REVOCO = (0.88, 0.70, 0.50)
BAJO = -3.4
MEDIO = -1.9
ALERO, CUMBRE = 16.35, 19.3
VANOS = (-10.3, -5.1, 0.2, 5.6, 10.9)


def moldura(w, y, sale=0.14, que="molduras@grande", u0=None, u1=None):
    u0, u1 = -w.largo / 2 if u0 is None else u0, w.largo / 2 if u1 is None else u1
    w.bloque(que, u0 - sale, u1 + sale, y, y + 0.13, sale, SILLAR)
    w.bloque(que, u0 - sale * 0.5, u1 + sale * 0.5, y - 0.12, y, sale * 0.5, OSCURA)


def modelo():
    o = Obra(1.15)
    lado_sur(o)
    lado_norte(o)
    cabecera(o)
    este(o)
    torre(o)
    terraza(o)
    o.dos_aguas("tejado", -13.15, 19.3, -7.35, 8.35, ALERO, CUMBRE, en=MEDIO, vuelo=0.35)
    o.choca(-13.2, 19.8, -12.1, 10.9, 11.4, BAJO)
    o.choca(-13.2, 19.8, -7.35, 8.35, 18.0, 11.0)
    o.choca(-21.2, -13.2, -12.1, 8.2, 10.0, BAJO)
    o.choca(-21.2, -13.2, -7.3, 3.8, 15.5, 9.0)
    return o


def lado_sur(o):
    # La pared baja, la de las capillas: revoco entre cadenas de sillares.
    w = Pared(o, (-13.1, 10.9), (13.4, 10.9), (0, 0))
    h = w.largo / 2
    huecos = []
    for s, y0, y1, a in [(s + 0.25, 9.2, 9.95, 1.0) for s in VANOS[:4]] + [(5.7, 4.75, 5.5, 0.65)]:
        u = w.de(s, 10.9)
        f = arco(u, y0, y1, a, "recto")
        w.panel("ventanas", "vidrio", f, -0.45, VIDRIO)
        huecos.append({"forma": f, "hondo": 0.5, "color_jamba": SILLAR})
        w.aro("molduras@grande", f, 0.2, 0.04, SILLAR)
    k = w.de(5.95, 10.9)
    puerta = portal(w, k)
    w.muro("capillas", BAJO, 11.2, [*huecos, puerta], REVOCO, "revoco")
    # Las cadenas: sillares largos y cortos, a paño.
    for s in (-12.7, -7.3, -2.55, 2.8, 8.2, 12.95):
        u = w.de(s, 10.9)
        for i, y in enumerate(np.arange(BAJO, 10.9, 0.42)):
            m = 0.52 if i % 2 else 0.36
            if not (abs(u - k) < 2.0 and y < 4.4):
                w.bloque("cadenas@grande", max(-h, u - m), min(h, u + m), y, min(y + 0.415, 11.1), 0.03, SILLAR)
    moldura(w, 11.12, 0.30, "nave")
    o.faldon("tejado", [(-13.2, 11.15, 11.3), (13.3, 11.15, 11.3), (13.3, 8.35, 12.2), (-13.2, 8.35, 12.2)])
    o.alero((-13.2, 11.15, 11.3), (13.3, 11.15, 11.3), (0, 1))
    for s in (-7.3, 8.9):
        o.barra("bajantes@mediano", "hierro", w.p(w.de(s, 10.9), -1.5, 0.10), w.p(w.de(s, 10.9), 11.1, 0.10), 0.10, (0.30, 0.24, 0.20))
    # La hornacina que sobresale junto al portal, con su cruz y su tejadillo.
    a, b = w.de(-1.45, 10.9), w.de(0.75, 10.9)
    w.bloque("hornacina", a, b, 1.15, 4.75, 0.55, SILLAR)
    w.bloque("hornacina", a + 0.1, b - 0.1, 0.85, 1.15, 0.42, SILLAR)
    w.bloque("hornacina", a + 0.3, b - 0.3, 0.6, 0.85, 0.25, SILLAR)
    o.faldon("hornacina", [(*w.p(a - 0.15, 4.75, 0.85)[:2], 4.82), (*w.p(b + 0.15, 4.75, 0.85)[:2], 4.82), (*w.p(b + 0.15, 4.75, 0)[:2], 5.15), (*w.p(a - 0.15, 4.75, 0)[:2], 5.15)])
    m = (a + b) / 2
    w.bloque("hornacina", m - 0.05, m + 0.05, 1.5, 2.6, 0.63, OSCURA, desde=0.55)
    w.bloque("hornacina", m - 0.32, m + 0.32, 2.1, 2.2, 0.63, OSCURA, desde=0.55)
    # La nave, por encima, con sus ventanas de medio punto.
    w = Pared(o, (-13.15, 8.35), (13.3, 8.35), (0, 0))
    huecos = []
    for s in VANOS:
        u = w.de(s, 8.35)
        huecos.append(alta(w, u))
        w.bloque("cadenas@grande", u + 2.2, u + 3.0, 11.5, ALERO - 0.25, 0.05, SILLAR)
    w.muro("nave", 11.0, ALERO, huecos, REVOCO, "revoco")
    w.bloque("nave", -w.largo / 2, w.largo / 2, ALERO - 0.25, ALERO, 0.12, SILLAR)


def alta(w, u, y0=13.6, y1=15.05, ancho=1.05):
    f = arco(u, y0, y1, ancho, "medio")
    w.panel("ventanas", "vidrio", f, -0.45, VIDRIO)
    g = Polygon(f)
    reja = shapely.union_all([shapely.box(u + x - 0.02, y0, u + x + 0.02, y1) for x in (-0.26, 0, 0.26)] + [shapely.box(u - 1, y - 0.02, u + 1, y + 0.02) for y in np.arange(y0 + 0.3, y1, 0.32)]).intersection(g)
    w.placa("rejas@mediano", "hierro", reja, -0.42, -0.36, (0.13, 0.13, 0.13))
    w.aro("molduras@grande", f, 0.17, 0.05, SILLAR)
    return {"forma": f, "hondo": 0.5, "color_jamba": SILLAR}


def portal(w, k):
    """El de 1587: arquivoltas en punta que se meten en la pared, tímpano y puerta de cuarterones."""
    f = arco(k, 0.45, 3.65, 1.75, "ojiva")
    w.aro("portal", f, 0.42, 0.16, SILLAR, pie=0.45)
    w.aro("portal", Polygon(f).buffer(0.30, join_style="mitre").exterior.coords[:-1], 0.13, 0.24, OSCURA, pie=2.0)
    for i, (dentro, hondo) in enumerate(((0.14, 0.18), (0.28, 0.34))):
        g = Polygon(f)
        aro = g.buffer(-dentro + 0.14, join_style="mitre").difference(g.buffer(-dentro, join_style="mitre")).intersection(shapely.box(k - 3, 0.45, k + 3, 9))
        w.placa("portal", "piedra_mares", aro, -0.6, -hondo, SILLAR if i else MARES)
    g = Polygon(f).buffer(-0.2)
    w.panel("portal", "piedra_mares", g.intersection(shapely.box(k - 3, 2.45, k + 3, 9)), -0.46, SILLAR)
    w.bloque("portal", k - 0.75, k + 0.75, 2.40, 2.62, -0.36, OSCURA, desde=-0.6)
    hoja = shapely.box(k - 0.66, 0.4, k + 0.66, 2.42)
    color = (0.28, 0.15, 0.11)
    w.panel("puertas", "tablas", hoja, -0.56, color)
    for x in (-0.33, 0.33):
        for y in (0.6, 1.2, 1.8):
            w.placa("puertas@mediano", "tablas", shapely.box(k + x - 0.24, y, k + x + 0.24, y + 0.5), -0.56, -0.51, np.array(color) * 1.2)
    w.bloque("puertas@mediano", k - 0.03, k + 0.03, 0.4, 2.42, -0.50, np.array(color) * 0.6, "tablas", desde=-0.56)
    for q in (-1, 1):
        a, b = sorted((k + q * 0.86, k + q * 1.34))
        w.bloque("portal", a, b, 1.95, 2.14, 0.28, SILLAR)
        w.bloque("portal", a, b, 0.3, 0.75, 0.24, SILLAR)
    return {"forma": f, "hondo": 0.6, "color_jamba": SILLAR, "jamba": "piedra_mares"}


def lado_norte(o):
    w = Pared(o, (-13.6, -12.12), (19.9, -12.12), (0, 0))
    huecos = []
    for s in (-9.0, 1.0, 11.0):
        u = w.de(s, 0)
        f = arco(u, 7.4, 8.4, 0.9, "recto")
        w.panel("ventanas", "vidrio", f, -0.4, VIDRIO)
        huecos.append({"forma": f, "hondo": 0.45})
    w.muro("capillas", BAJO, 10.3, huecos, REVOCO, "revoco")
    w.bloque("capillas", -w.largo / 2, w.largo / 2, 10.1, 10.3, 0.15, SILLAR)
    o.faldon("tejado", [(-13.6, -12.5, 10.45), (19.4, -12.5, 10.45), (19.4, -7.35, 12.3), (-13.6, -7.35, 12.3)])
    o.alero((-13.6, -12.5, 10.45), (19.4, -12.5, 10.45), (0, -1))
    w = Pared(o, (-13.15, -7.35), (19.6, -7.35), (0, 0))
    w.muro("nave", 10.0, ALERO, [alta(w, w.de(s, 0)) for s in VANOS], REVOCO, "revoco")
    w.bloque("nave", -w.largo / 2, w.largo / 2, ALERO - 0.25, ALERO, 0.12, SILLAR)


def cabecera(o):
    # El hastial de poniente de la nave, con su ventana sobre la sacristía del sur.
    w = Pared(o, (-13.15, -7.35), (-13.15, 8.35), (0, 0))
    h, m, b = w.largo / 2, w.de(-13.15, MEDIO), w.de(-13.15, 8.35)
    vent = alta(w, w.de(-13.15, 6.3), 11.2, 13.4, 1.3)
    w.muro("nave", 0, 0, [vent], MARES, perfil=[(-h, BAJO), (h, BAJO), (h, ALERO), (m, CUMBRE), (-h, ALERO)])
    borde = shapely.LineString([(-h, ALERO + 0.05), (m, CUMBRE + 0.05), (h, ALERO + 0.05)]).buffer(0.12, cap_style="flat", join_style="mitre")
    w.placa("nave", "piedra_mares", borde, 0, 0.18, SILLAR)
    for t in (-7.35, 8.35):
        for i, y in enumerate(np.arange(9.5, ALERO - 0.4, 0.42)):
            u, q = w.de(-13.15, t), 0.75 if i % 2 else 0.45
            w.bloque("cadenas@grande", *sorted((u, u - math.copysign(q, u))), y, y + 0.415, 0.03, SILLAR)
    # Los extremos de las naves de capillas.
    for t0, t1, y0, y1 in ((8.35, 10.9, 12.2, 11.2), (-12.12, -7.35, 10.3, 12.2)):
        w = Pared(o, (-13.15, t0), (-13.15, t1), (0, 0))
        k = 1 if w.de(-13.15, t1) > 0 else -1
        w.muro("capillas", 0, 0, (), REVOCO, "revoco", perfil=[(-k * w.largo / 2, BAJO), (k * w.largo / 2, BAJO), (k * w.largo / 2, y1), (-k * w.largo / 2, y0)])
    # El presbiterio, más bajo y más estrecho, también a dos aguas.
    t0, t1, a, c = -7.3, 3.85, 14.6, 16.4
    for w in paredes(o, rect(-21.1, -13.15, t0, t1)):
        if w.n[0] < 0.5:
            hueco = []
            if w.n[1] < -0.5:
                f = arco(0, 11.2, 12.9, 0.8, "medio")
                hueco = [{"forma": f, "hondo": 0.4, "fondo": "vidrio", "color": VIDRIO}]
            w.muro("cabecera", BAJO, a, hueco, MARES)
            w.bloque("cabecera", -w.largo / 2, w.largo / 2, a - 0.2, a, 0.12, SILLAR)
            for u in (-w.largo / 2 + 1.4, 0, w.largo / 2 - 1.4) if w.n[0] < -0.5 else ():
                w.placa("cabecera", "hueco", shapely.box(u - 0.1, 9.0, u + 0.1, 9.25), 0, 0.01, OSCURO)
    o.dos_aguas("tejado", -21.1, -13.15, t0, t1, a, c, color_testero=MARES, vuelo=0.3)
    # Las dos sacristías, con el tejado cayendo hacia fuera.
    sur = [(-20.75, 3.85), (-13.15, 3.85), (-13.1, 10.8), (-18.9, 8.75), (-20.75, 8.1)]
    for w in paredes(o, sur):
        if w.n[1] > -0.5:
            alto = [10.3 - (p[1] - 3.85) * 0.27 for p in (w.a, w.b)]
            w.muro("sacristia", 0, 0, (), MARES, perfil=[(-w.largo / 2, BAJO), (w.largo / 2, BAJO), (w.largo / 2, alto[1]), (-w.largo / 2, alto[0])])
    q = [(-21.0, 3.85), (-13.1, 3.85), (-12.9, 11.2), (-18.8, 9.15), (-21.0, 8.4)]
    o.faldon("tejado", [(s, t, 10.42 - (t - 3.85) * 0.27) for s, t in q])
    o.alero((-18.8, 9.15, 8.99), (-12.9, 11.2, 8.44), (-0.33, 0.94))
    norte = [(-21.1, -12.2), (-13.15, -12.1), (-13.15, -7.3), (-21.1, -7.3)]
    for w in paredes(o, norte):
        if w.n[1] < 0.5 and w.n[0] < 0.5:
            alto = [10.2 - (-7.3 - p[1]) * 0.45 for p in (w.a, w.b)]
            hueco = []
            if w.n[0] < -0.5:
                f = arco(0.4, 4.4, 6.6, 0.95, "recto")
                w.panel("ventanas", "vidrio", f, -0.35, VIDRIO)
                w.placa("rejas@mediano", "hierro", shapely.union_all([shapely.box(0.4 + x - 0.012, 4.4, 0.4 + x + 0.012, 6.6) for x in np.arange(-0.4, 0.41, 0.1)]), -0.1, -0.07, OSCURO)
                hueco = [{"forma": f, "hondo": 0.4}]
            w.muro("sacristia", 0, 0, hueco, MARES, perfil=[(-w.largo / 2, BAJO), (w.largo / 2, BAJO), (w.largo / 2, alto[1]), (-w.largo / 2, alto[0])])
    o.faldon("tejado", [(-21.65, -12.5, 7.99), (-13.15, -12.5, 7.99), (-13.15, -7.3, 10.33), (-21.65, -7.3, 10.33)])
    o.alero((-21.65, -12.5, 7.99), (-13.15, -12.5, 7.99), (0, -1))


def este(o):
    """La fachada del este, lisa, con el remate de curvas que asoma por encima del tejado."""
    w = Pared(o, (19.66, -12.1), (19.66, 8.4), (0, 0))
    h, m = w.largo / 2, w.de(19.66, MEDIO)
    lado = lambda q: [(m + q * d, y) for d, y in ((10.3, 17.6), (9.9, 18.3), (8.6, 18.45), (7.6, 18.75), (6.7, 19.3), (6.1, 19.35), (5.4, 19.35))]  # noqa: E731
    arriba = [(m + d, 19.75 + 1.45 * math.cos(d / 5.4 * math.pi / 2)) for d in np.linspace(-5.2, 5.2, 15)]
    izq = [(max(-h, u), y) for u, y in lado(-1)]
    der = [(min(h, u), y) for u, y in lado(1)][::-1]
    linea = izq + arriba + der
    rosa = shapely.Point(m, 12.6).buffer(1.45, quad_segs=8)
    puerta = w.puerta(m, 0.15, 3.7, 2.3, "medio", 0.45, (0.26, 0.17, 0.12))
    perfil = Polygon([(-h, BAJO), (h, BAJO), *linea[::-1]])
    w.muro("fachada", 0, 0, [puerta, {"forma": list(rosa.exterior.coords)[:-1], "hondo": 0.5}], MARES, perfil=list(perfil.exterior.coords)[:-1])
    w.panel("ventanas", "vidrio", rosa, -0.5, VIDRIO)
    w.placa("fachada", "piedra_mares", rosa.buffer(0.35).difference(rosa), 0, 0.12, SILLAR)
    petalos = [shapely.Point(m, 12.6).buffer(0.28, quad_segs=4)] + [shapely.Point(m + 0.85 * math.cos(q), 12.6 + 0.85 * math.sin(q)).buffer(0.29, quad_segs=4) for q in np.linspace(0, 2 * math.pi, 9)[:-1]]
    w.placa("tracerias@mediano", "piedra_mares", rosa.difference(shapely.union_all(petalos)), -0.45, -0.25, SILLAR)
    w.aro("fachada", puerta["forma"], 0.45, 0.14, SILLAR, pie=0.15)
    w.bloque("fachada", m - 2.1, m + 2.1, 4.35, 4.6, 0.32, SILLAR)
    for q in (-1, 1):
        a, b = sorted((m + q * 1.62, m + q * 2.0))
        w.bloque("fachada", a, b, BAJO, 4.35, 0.2, SILLAR)
    borde = shapely.LineString(linea).buffer(0.13, cap_style="flat", join_style="mitre")
    w.placa("fachada", "piedra_mares", borde, -0.35, 0.2, SILLAR)
    dentro = Pared(o, w.a - w.n * 0.35, w.b - w.n * 0.35, w.medio + w.n)
    signo = -1 if dentro.d @ w.d < 0 else 1
    dentro.panel("fachada", "piedra_mares", perfil.intersection(shapely.box(-h, 11, h, 30)) if signo > 0 else shapely.affinity.scale(perfil.intersection(shapely.box(-h, 11, h, 30)), -1, 1, origin=(0, 0)), 0, MARES)
    w.bloque("fachada", -h, h, BAJO, 1.0, 0.12, OSCURA)
    for u, a in ((-h, 0.8), (h, -0.8)):
        w.bloque("fachada", *sorted((u, u + a)), 1.0, 17.5, 0.10, SILLAR)
    c = w.p(m, 0, -0.1)[:2]
    o.barra("cruz@grande", "hierro", (*c, 21.2), (*c, 22.6), 0.07, (0.15, 0.13, 0.12))
    o.barra("cruz@grande", "hierro", (c[0], c[1] - 0.4, 22.15), (c[0], c[1] + 0.4, 22.15), 0.07, (0.15, 0.13, 0.12))
    for k, alto in enumerate((-0.05, 0.12)):
        o.prisma("grada", rect(19.75, 20.75 - k * 0.4, MEDIO - 2.3 + k * 0.3, MEDIO + 2.3 - k * 0.3), -1.2, alto, OSCURA)


def torre(o):
    c = [(13.35, 8.36), (19.63, 8.37), (19.56, 13.98), (13.45, 14.21)]
    franjas = (8.0, 10.97, 13.94, 17.38)
    fin = 20.55
    for w in paredes(o, c):
        sur, este_, oeste = w.n[1] > 0.7, w.n[0] > 0.7, w.n[0] < -0.7
        h = w.largo / 2
        huecos = []
        if sur or este_ or oeste or w.n[1] < -0.7:
            k = w.d[0] if abs(w.d[0]) > 0.7 else w.d[1]
            centros = [w.de(15.62, 14.1), w.de(17.5, 14.1)] if abs(w.n[1]) > 0.7 else [w.de(19.6, 10.35), w.de(19.6, 12.15)]
            for u in centros:
                for y0, y1 in ((14.02, 16.65), (17.52, 20.08)):
                    f = arco(u, y0, y1, 1.02, "ojiva")
                    huecos.append({"forma": f, "hondo": 0.75, "color_jamba": SILLAR})
                    w.aro("torre", f, 0.30, 0.02, SILLAR, pie=y1 - 1.0)
            del k
        if sur:
            u = w.de(16.68, 14.1)
            f = arco(u, 5.6, 7.5, 0.72, "ojiva")
            huecos.append({"forma": f, "hondo": 0.45, "fondo": "vidrio", "color": (0.12, 0.12, 0.13)})
            w.aro("torre", f, 0.13, 0.05, SILLAR)
            reloj(w, u, 10.95)
        w.muro("torre", BAJO, fin, huecos, MARES)
        for y in franjas:
            tramos = [(-h, h)]
            if sur and y == 10.97:
                u = w.de(16.68, 14.1)
                tramos = [(-h, u - 1.25), (u + 1.25, h)]
            for a, b in tramos:
                w.bloque("torre", a - (0.13 if a == -h else 0), b + (0.13 if b == h else 0), y - 0.09, y + 0.07, 0.13, OSCURA)
        # El zócalo, más saliente, de piedra comida por el tiempo.
        if sur or este_:
            w.bloque("torre", -h - 0.1, h + 0.1, BAJO, 1.35, 0.10, OSCURA)
            w.o.cara("torre", "piedra_mares", [w.p(-h - 0.1, 1.35, 0.10), w.p(h + 0.1, 1.35, 0.10), w.p(h, 1.5, 0), w.p(-h, 1.5, 0)], (*w.n, 1), OSCURA)
    planta = Polygon(c)
    # El hueco de las campanas: suelo, techo y las paredes por dentro.
    dentro = planta.buffer(-0.75, join_style="mitre")
    for y0, y1 in ((13.96, 17.2), (17.45, 20.5)):
        o.tapa("torre", "piedra_mares", planta, y0, OSCURA)
        o.tapa("torre", "piedra_mares", planta, y1, OSCURA, abajo=True)
    for x, y, r in ((15.6, 15.9, 0.52), (17.5, 15.7, 0.42), (16.5, 19.2, 0.45)):
        o.torno("campanas@grande", "hierro", (x, 11.2), [(r, y - r * 1.5), (r * 0.78, y - r * 1.1), (r * 0.6, y - r * 0.3), (r * 0.35, y), (0, y + 0.05)], (0.34, 0.30, 0.20), 14)
        o.barra("campanas@grande", "tablas", (x, dentro.bounds[1], y + 0.12), (x, dentro.bounds[3], y + 0.12), 0.16, (0.34, 0.26, 0.18))
    y = o.cornisa("torre", planta, fin, [(0.16, 0.12), (0.12, 0.22), (0.14, 0.40), (0.10, 0.52)], SILLAR)
    o.prisma("torre", planta.buffer(0.02), y, y + 0.72, OSCURA, tapa=False)
    o.prisma("torre", planta.buffer(-0.28, join_style="mitre"), y + 0.1, y + 0.72, OSCURA, tapa=False)
    o.tapa("torre", "piedra_mares", planta.difference(planta.buffer(-0.28, join_style="mitre")), y + 0.72, SILLAR)
    o.tapa("torre", "piedra_mares", planta, y + 0.12, OSCURA)
    aguja(o, planta.centroid.coords[0], y + 0.1)
    # Pararrayos y bocinas del ayuntamiento, que se ven desde la plaza.
    for (s, t), g in (((19.3, 13.7), 30), ((13.7, 13.9), 120), ((19.35, 8.6), -40)):
        d = np.array([math.cos(math.radians(g)), math.sin(math.radians(g))])
        o.barra("bocinas@mediano", "hierro", (s, t, y + 0.7), (s, t, y + 1.15), 0.05, (0.3, 0.3, 0.3))
        for k in range(5):
            a, b = np.array([s, t]) + d * (0.02 + k * 0.1), np.array([s, t]) + d * (0.13 + k * 0.1)
            o.barra("bocinas@mediano", "pintura", (*a, y + 1.12), (*b, y + 1.12), 0.09 + 0.075 * k, (0.62, 0.66, 0.64))
    o.choca(13.4, 19.6, 8.4, 14.1, 22.0, BAJO)


def reloj(w, u, y):
    disco = shapely.Point(u, y).buffer(0.80, quad_segs=10)
    w.placa("torre", "piedra_mares", shapely.Point(u, y).buffer(1.22, quad_segs=10).difference(disco), 0, 0.16, SILLAR)
    w.placa("torre", "piedra_mares", shapely.Point(u, y).buffer(1.05, quad_segs=10).difference(disco), 0.16, 0.22, (1.0, 0.95, 0.84))
    w.panel("reloj@grande", "pintura", disco, 0.04, (0.66, 0.78, 0.82))
    for k in range(12):
        q = math.radians(30 * k)
        a, b = (0.58, 0.74) if k % 3 else (0.52, 0.76)
        n = np.array([math.sin(q), math.cos(q)])
        marca = shapely.LineString([(u + n[0] * a, y + n[1] * a), (u + n[0] * b, y + n[1] * b)]).buffer(0.025, cap_style="flat")
        w.panel("reloj@mediano", "pintura", marca, 0.05, OSCURO)
    for q, l, g in ((38, 0.42, 0.035), (0, 0.62, 0.025)):
        q = math.radians(q)
        w.panel("reloj@mediano", "pintura", shapely.LineString([(u - math.sin(q) * 0.12, y - math.cos(q) * 0.12), (u + math.sin(q) * l, y + math.cos(q) * l)]).buffer(g, cap_style="flat"), 0.06, OSCURO)


def aguja(o, centro, y):
    """La pirámide, con sus ganchos en las aristas, la bola y la veleta."""
    s, t = centro
    c = lambda r: [(s - r, t - r), (s + r, t - r), (s + r, t + r), (s - r, t + r)]  # noqa: E731
    r0, r1, fin = 2.0, 0.36, 27.7
    n = 6
    for k in range(n):
        a, b = k / n, (k + 1) / n
        o.tronco("aguja", c(r0 + (r1 - r0) * a), c(r0 + (r1 - r0) * b), y + (fin - y) * a, y + (fin - y) * b, MARES)
    for k in range(11):
        f = (k + 0.9) / 11.4
        r, h = r0 + (r1 - r0) * f, y + (fin - y) * f
        for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            p = (s + i * (r + 0.05), t + j * (r + 0.05))
            o.torno("ganchos@grande", "piedra_mares", p, [(0.06, h - 0.10), (0.13, h + 0.02), (0.15, h + 0.12), (0.11, h + 0.22), (0.0, h + 0.24)], OSCURA, 6)
    o.prisma("aguja", c(0.50), fin, fin + 0.16, SILLAR, base=True)
    o.prisma("aguja", c(0.60), fin + 0.16, fin + 0.30, SILLAR, base=True)
    o.torno("aguja", "piedra_mares", centro, [(0.18, fin + 0.3), (0.38, fin + 0.48), (0.42, fin + 0.68), (0.34, fin + 0.92), (0.0, fin + 1.06)], SILLAR, 12)
    h, hierro = fin + 1.0, (0.20, 0.13, 0.10)
    o.barra("veleta@grande", "hierro", (s, t, h), (s, t, h + 3.2), 0.05, hierro)
    for i, j in ((1, 0), (0, 1)):
        o.barra("veleta@grande", "hierro", (s - i * 0.45, t - j * 0.45, h + 0.9), (s + i * 0.45, t + j * 0.45, h + 0.9), 0.035, hierro)
    o.barra("veleta@grande", "hierro", (s - 0.5, t - 0.15, h + 1.6), (s + 0.55, t + 0.18, h + 1.6), 0.03, (0.45, 0.20, 0.12), 0.16)


def terraza(o):
    """El rellano del portal del sur: escalera, barandas de piedra con bolas y dos palmas en maceta."""
    y = 0.42
    planta = Polygon([(3.9, 10.9), (13.4, 10.9), (13.4, 15.6), (3.9, 15.6)])
    o.prisma("terraza", planta, BAJO, y, OSCURA, cubierta="losa_clara", color_tapa=(0.95, 0.90, 0.82))
    # La escalera baja hacia poniente y hacia la calle.
    n = 10
    for k in range(n):
        a = 3.9 - (k + 1) * 0.36
        o.prisma("terraza", rect(a, a + 0.36, 11.1, 15.6), BAJO, y - (k + 1) * 0.165, (0.95, 0.90, 0.82))
    for (a, b, y0, y1) in (((3.9 - n * 0.36, 15.75), (3.9, 15.75), y - n * 0.165, y), ((3.9, 15.75), (13.4, 15.75), y, y)):
        w = Pared(o, a, b, (6, 11))
        k = 1 if w.d[0] > 0 else -1
        h = w.largo / 2
        for sale, alto in ((0.0, 0.62), (0.08, 0.78)):
            perfil = [(-k * h, y0 - 2.6 if sale == 0 else y0 + 0.62), (k * h, y1 - 2.6 if sale == 0 else y1 + 0.62), (k * h, y1 + alto), (-k * h, y0 + alto)]
            w.placa("terraza", "piedra_mares", Polygon(perfil), -0.26 - sale, sale, SILLAR if sale else MARES)
            Pared(o, w.a - w.n * (0.26 + sale), w.b - w.n * (0.26 + sale), w.medio + w.n).panel("terraza", "piedra_mares", [(-u, v) for u, v in perfil] if k else perfil, 0, MARES)
    for s, z in ((3.9 - n * 0.36, y - n * 0.165), (3.9, y), (13.2, y)):
        o.prisma("terraza", rect(s - 0.24, s + 0.24, 15.4, 15.9), BAJO, z + 1.0, SILLAR)
        o.cornisa("terraza", rect(s - 0.24, s + 0.24, 15.4, 15.9), z + 1.0, [(0.12, 0.07)], SILLAR)
        o.torno("bolas@grande", "piedra_mares", (s, 15.65), [(0.10, z + 1.12), (0.21, z + 1.24), (0.24, z + 1.38), (0.18, z + 1.54), (0.0, z + 1.62)], SILLAR, 12)
    for s, t in ((8.6, 12.6), (12.5, 12.2), (11.4, 14.6)):
        o.torno("macetas@grande", "pintura", (s, t), [(0.24, y), (0.36, y + 0.55), (0.41, y + 0.56), (0.41, y + 0.66), (0.33, y + 0.66), (0.0, y + 0.60)], (0.10, 0.10, 0.11), 12)
        palma(o, s, t, y + 0.6)
    # La cruz de hierro al lado de la hornacina.
    o.barra("cruz@grande", "hierro", (0.9, 11.8, -1.2), (0.9, 11.8, 3.1), 0.09, (0.12, 0.11, 0.11))
    o.barra("cruz@grande", "hierro", (0.45, 11.8, 2.5), (1.35, 11.8, 2.5), 0.09, (0.12, 0.11, 0.11))
    o.choca(3.9, 13.4, 10.9, 15.6, y, BAJO)
    for k in range(5):
        o.choca(3.9 - (k + 1) * 0.72, 3.9 - k * 0.72, 11.1, 15.6, y - (2 * k + 1.5) * 0.165, BAJO)
    o.choca(3.9, 13.4, 15.45, 15.8, y + 0.8, BAJO)


def palma(o, s, t, y):
    """Un palmito de maceta: hojas en abanico sobre un tallo corto."""
    g = np.random.default_rng(int(abs(s * 100 + t * 10)))
    o.torno("palmas@grande", "tablas", (s, t), [(0.10, y - 0.1), (0.08, y + 0.5)], (0.32, 0.24, 0.16), 7)
    for _ in range(13):
        q, alza = g.random() * 2 * math.pi, 0.25 + g.random() * 1.0
        d = np.array([math.cos(q) * math.cos(alza), math.sin(q) * math.cos(alza), math.sin(alza)])
        lado = np.array([-math.sin(q), math.cos(q), 0.0])
        base = np.array([s, t, y + 0.45])
        c = base + d * (0.45 + 0.35 * g.random())
        o.barra("palmas@grande", "follaje", base, c, 0.025, (0.25, 0.33, 0.16))
        for k in np.linspace(-1.25, 1.25, 11):
            r = d * math.cos(k) + lado * math.sin(k)
            n = np.cross(d, lado)
            punta = c + r * 0.62 - np.array([0, 0, 0.10])
            m = c + r * 0.36
            tono = np.array([0.20, 0.30, 0.12]) * (0.8 + 0.4 * g.random())
            e = np.cross(n, r) * 0.032
            for cara in (1, -1):
                o.cara("palmas@grande", "follaje", [c, m + e, punta, m - e], n * cara, tono)
