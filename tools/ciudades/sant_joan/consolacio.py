"""El santuario de Nostra Senyora de Consolació.

Medido: la planta (Catastro) y lo alto de cada cuerpo (láser del IGN), y sobre la foto aérea, los tejados, el aljibe y las
escaleras. Visto en fotos: la fachada de la ermita con su ojo y su porche, las gradas en pirámide con los relojes de sol, el
portal curvo del patio, la espadaña y las contraventanas. A ojo: el patio por dentro y las fachadas del norte.

`s` va de la explanada de poniente (-35) al aljibe (33); `t`, de las casas del norte al cementerio.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

import planta
from calle import farol, farol_de_pared, persiana
from obra import CIMIENTO, VIDRIO, Obra, Pared, arco, casa, cipres, paredes, rect

REVOCO = (0.95, 0.80, 0.60)
SILLAR = (1.00, 0.95, 0.84)
PIEDRA = (0.98, 0.90, 0.78)
VIEJA = (0.80, 0.74, 0.64)
GRISAZUL = (0.36, 0.42, 0.48)
PARDO = (0.30, 0.16, 0.09)
VIGA = (0.34, 0.22, 0.14)


def modelo():
    o = Obra(1.1)
    suelo = planta.suelo("consolacio")
    ermita(o)
    casas(o)
    aljibe(o, suelo)
    patio(o, suelo)
    return o


def ermita(o):
    s0, s1, t0, t1, m = -22.2, -3.7, -10.1, 0.0, -5.05
    alero, cumbre = 8.4, 10.3
    # La fachada: ancha de abajo, con las esquinas en talud, y arriba tres paños.
    w = Pared(o, (s0, t0), (s0, t1), (0, m))
    h = w.largo / 2
    ojo = shapely.Point(0, 6.35).buffer(0.78, quad_segs=9)
    puerta = w.puerta(0, 0.35, 3.0, 1.55, "medio", 0.5, PARDO)
    ventano = arco(0, 8.55, 9.15, 0.38, "medio", 5)
    perfil = [(-h - 0.75, CIMIENTO), (h + 0.75, CIMIENTO), (h, alero), (1.5, cumbre), (-1.5, cumbre), (-h, alero)]
    w.muro("ermita", 0, 0, [puerta, {"forma": list(ojo.exterior.coords)[:-1], "hondo": 0.5}, {"forma": ventano, "hondo": 0.4, "fondo": "hueco"}], REVOCO, "revoco", perfil=perfil)
    w.panel("ventanas", "vidrio", ojo, -0.5, (0.12, 0.15, 0.20))
    w.placa("ermita", "piedra_mares", ojo.buffer(0.30).difference(ojo), -0.05, 0.12, SILLAR)
    w.aro("ermita", ventano, 0.12, 0.04, SILLAR)
    w.aro("ermita", puerta["forma"], 0.55, 0.05, SILLAR, pie=0.35)
    borde = shapely.LineString([(-h - 0.12, alero), (-1.5, cumbre + 0.02), (1.5, cumbre + 0.02), (h + 0.12, alero)]).buffer(0.11, cap_style="flat", join_style="mitre")
    w.placa("ermita", "piedra_mares", borde, -0.1, 0.22, SILLAR)
    for q in (-1, 1):
        # Los sillares de la esquina, que siguen el talud, y su canto.
        for i, y in enumerate(np.arange(CIMIENTO, alero - 0.3, 0.42)):
            x = lambda v: h + 0.75 * (alero - v) / (alero - CIMIENTO)  # noqa: E731
            d = 0.85 if i % 2 else 0.5
            w.placa("ermita@grande", "piedra_mares", Polygon([(q * (x(y) - d), y), (q * x(y), y), (q * x(y + 0.415), y + 0.415), (q * (x(y + 0.415) - d), y + 0.415)]).buffer(0), 0, 0.03, SILLAR)
        e = w.p(q * h, 0)[1]
        f = w.p(q * (h + 0.75), 0)[1]
        o.cara("ermita", "piedra_mares", [(s0, f, CIMIENTO), (s0 + 1.1, f, CIMIENTO), (s0 + 1.1, e, alero), (s0, e, alero)], (0, math.copysign(1, e - m), 0.1), SILLAR)
        o.cara("ermita", "piedra_mares", [(s0 + 1.1, f, CIMIENTO), (s0 + 1.1, e, CIMIENTO), (s0 + 1.1, e, alero)], (1, 0, 0), SILLAR)
    # Los costados, con sus ventanas altas, y los contrafuertes.
    for t, n in ((t0, -1), (t1, 1)):
        w = Pared(o, (s0, t), (s1, t), (-13, m))
        huecos = []
        for s in (-18.0, -12.9, -7.8):
            f = arco(w.de(s, t), 5.8, 7.2, 0.8, "medio")
            w.panel("ventanas", "vidrio", f, -0.35, VIDRIO)
            huecos.append({"forma": f, "hondo": 0.4})
            w.aro("ermita", f, 0.14, 0.04, SILLAR)
        w.muro("ermita", CIMIENTO, alero, huecos, REVOCO, "revoco")
        w.bloque("ermita", -w.largo / 2, w.largo / 2, alero - 0.2, alero, 0.14, SILLAR)
        for s in (-15.45, -10.35, -5.2):
            u = w.de(s, t)
            w.bloque("ermita", u - 0.35, u + 0.35, CIMIENTO, 6.6, 0.7, REVOCO, "revoco")
            o.cara("ermita", "tejado", [w.p(u - 0.42, 6.6, 0.78), w.p(u + 0.42, 6.6, 0.78), w.p(u + 0.42, 7.1, 0), w.p(u - 0.42, 7.1, 0)], (*w.n, 1), (0.9, 1, 1))
    # El tejado, plano arriba como el hastial.
    a, b = s0 - 0.15, s1 + 0.1
    for t, n in ((t0, -1), (t1, 1)):
        c = m + n * 1.5
        o.faldon("tejado", [(a, t + n * 0.35, alero), (b, t + n * 0.35, alero), (b, c, cumbre + 0.12), (a, c, cumbre + 0.12)])
        o.alero((a, t + n * 0.35, alero), (b, t + n * 0.35, alero), (0, n))
    o.faldon("tejado", [(a, m - 1.5, cumbre + 0.12), (b, m - 1.5, cumbre + 0.12), (b, m + 1.5, cumbre + 0.12), (a, m + 1.5, cumbre + 0.12)])
    fin = Pared(o, (s1, t0), (s1, t1), (-13, m))
    fin.muro("ermita", 0, 0, (), REVOCO, "revoco", perfil=[(-h, CIMIENTO), (h, CIMIENTO), (h, alero), (1.5, cumbre), (-1.5, cumbre), (-h, alero)])
    o.choca(s0, s1, t0, t1, 9.0, -1.5)
    # El presbiterio y el camarín, más bajos.
    casa(o, "ermita", s1, 4.0, t0 + 0.2, -0.3, 6.9, 8.6, [(3.4, 4.8, 0.8)], REVOCO, ciegos="oe")
    casa(o, "ermita", 4.0, 14.2, -10.1, -0.9, 4.0, 5.6, [(1.2, 2.4, 0.9)], REVOCO, postigos=GRISAZUL, ciegos="o")
    porche(o, s0, m)
    # La espadaña, sobre el camarín.
    w = Pared(o, (-3.6, -2.7), (-3.6, -0.3), (-10, -1.5))
    f = arco(0, 11.1, 12.5, 0.85, "medio")
    for v, k in ((w, 0.0), (Pared(o, w.a - w.n * 0.55, w.b - w.n * 0.55, w.medio + w.n), 0.55)):
        v.muro("espadana", 8.0, 0, [{"forma": f, "hondo": 0.28}], REVOCO, "piedra_mares", perfil=[(-1.05, 8.0), (1.05, 8.0), (1.05, 12.6), (0, 13.4), (-1.05, 12.6)])
    for q in (-1, 1):
        o.cara("espadana", "piedra_mares", [w.p(q * 1.05, 8.0, 0), w.p(q * 1.05, 8.0, -0.55), w.p(q * 1.05, 12.6, -0.55), w.p(q * 1.05, 12.6, 0)], (*(w.d * q), 0), REVOCO)
        o.faldon("espadana", [w.p(q * 1.25, 12.55, 0.12), w.p(q * 1.25, 12.55, -0.67), w.p(0, 13.5, -0.67), w.p(0, 13.5, 0.12)])
    o.torno("campanas@grande", "hierro", w.p(0, 0, -0.27)[:2], [(0.30, 11.35), (0.24, 11.6), (0.17, 11.9), (0.0, 12.05)], (0.34, 0.30, 0.20), 12)


def porche(o, s0, m):
    """Dos pilares de piedra blanca y un tejadillo de teja con sus vigas, sobre cinco peldaños."""
    fuera = s0 - 2.3
    for k, y in enumerate((-0.29, -0.13, 0.03, 0.19, 0.35)):
        d = 1.45 - k * 0.35
        o.prisma("porche", rect(fuera - d, s0, m - 2.7 - d, m + 2.7 + d), -1.2, y, SILLAR)
    o.choca(fuera - 0.4, s0, m - 3.0, m + 3.0, 0.32, -1)
    for q in (-1, 1):
        t = m + q * 2.3
        o.prisma("porche", rect(fuera, fuera + 0.42, t - 0.21, t + 0.21), 0.3, 3.55, SILLAR)
        o.prisma("porche", rect(s0 - 0.9, s0, t - 0.2, t + 0.2), 0.3, 1.9, SILLAR)
        o.choca(fuera, fuera + 0.42, t - 0.21, t + 0.21, 3.5)
    o.barra("porche", "tablas", (fuera + 0.2, m - 3.0, 3.66), (fuera + 0.2, m + 3.0, 3.66), 0.24, VIGA, 0.24)
    for t in np.linspace(m - 2.8, m + 2.8, 9):
        o.barra("porche@grande", "tablas", (fuera - 0.35, t, 3.78), (s0, t, 4.38), 0.12, VIGA, 0.14)
    o.faldon("porche", [(fuera - 0.45, m - 3.1, 3.92), (fuera - 0.45, m + 3.1, 3.92), (s0, m + 3.1, 4.55), (s0, m - 3.1, 4.55)])
    o.alero((fuera - 0.45, m - 3.1, 3.92), (fuera - 0.45, m + 3.1, 3.92), (-1, 0))
    farol_de_pared(Pared(o, (s0, -10), (s0, 0), (0, m)), Pared(o, (s0, -10), (s0, 0), (0, m)).de(s0, m + 3.9), 3.3)


def casas(o):
    # El ala del norte: dos plantas, con contraventanas gris azulado y el testero de levante de piedra vista.
    norte = [(-18.2, -16.5), (14.0, -15.2), (14.1, -10.2), (-18.2, -10.2)]
    for w in paredes(o, norte):
        este = w.n[0] > 0.7
        huecos = []
        if abs(w.n[1]) > 0.7:
            for s in np.arange(-16, 13, 3.6):
                if w.n[1] < 0 or s > 4.5:
                    huecos.append(persiana(w, w.de(s, w.medio[1]), 3.5, 4.75, 0.9, GRISAZUL, marco=SILLAR))
                if w.n[1] < 0:
                    huecos.append(persiana(w, w.de(s, w.medio[1]), 0.95, 2.2, 0.9, GRISAZUL, marco=SILLAR))
        elif este:
            huecos = [w.puerta(0.4, 0.55, 2.7, 1.0, "recto", 0.25, GRISAZUL, clavos=False), persiana(w, 0.4, 3.5, 4.7, 0.9, GRISAZUL, marco=SILLAR)]
        w.muro("casas", CIMIENTO - 1, 5.6, huecos, PIEDRA if este else REVOCO, "piedra_mamposteria" if este else "revoco")
        w.bloque("casas", -w.largo / 2, w.largo / 2, 5.4, 5.6, 0.12, SILLAR)
    o.dos_aguas_de("tejado", [norte[0], norte[1], norte[2], norte[3]], 5.6, 6.9, 0.35, "piedra_mamposteria", PIEDRA)
    o.choca_planta(Polygon(norte), 6.2, -2)
    # El ala del sur y los dos terrados blancos de poniente. Por detrás, la cuesta baja: un piso más.
    sur = [(-17.9, 12.8), (9.7, 12.8), (10.1, 19.55), (-17.9, 19.57)]
    for w in paredes(o, sur):
        huecos = []
        if w.n[1] > 0.7:
            for s in np.arange(-15.5, 9, 3.7):
                for y in (-0.6, 2.7):
                    huecos.append(persiana(w, w.de(s, 19.5), y, y + 1.3, 0.95, GRISAZUL, marco=SILLAR))
        elif w.n[1] < -0.7:
            for k, s in enumerate(np.arange(-15.5, 9, 3.7)):
                huecos.append(persiana(w, w.de(s, 12.8), 2.9, 4.1, 0.9, GRISAZUL, marco=SILLAR))
                huecos.append(w.puerta(w.de(s, 12.8), 0.0, 2.2, 1.1, "medio", 0.25, PARDO, clavos=False) if k % 2 else persiana(w, w.de(s, 12.8), 0.8, 2.0, 0.9, GRISAZUL, marco=SILLAR))
        elif w.n[0] > 0.7:
            huecos = [persiana(w, 0, 2.8, 4.1, 0.95, GRISAZUL, marco=SILLAR)]
        w.muro("casas", -4.5, 5.3, huecos, REVOCO, "revoco")
        w.bloque("casas", -w.largo / 2, w.largo / 2, 5.1, 5.3, 0.12, SILLAR)
    o.dos_aguas_de("tejado", sur, 5.3, 6.9, 0.35, "revoco", REVOCO)
    o.choca_planta(Polygon(sur), 6.0, -4)
    for planta_, y in ((rect(-29.6, -17.9, 13.2, 19.1), 3.6), (rect(-35.0, -29.6, 12.7, 18.1), 2.7)):
        for w in paredes(o, planta_):
            huecos = [persiana(w, u, 0.9, 2.1, 1.0, GRISAZUL, marco=SILLAR) for u in ((-3.2, 0, 3.2) if w.largo > 9 else (0,))] if w.n[1] < -0.7 or w.n[0] < -0.7 else []
            w.muro("casas", -4.5, y + 0.6, huecos, REVOCO, "revoco")
            w.bloque("casas", -w.largo / 2, w.largo / 2, y + 0.46, y + 0.6, 0.05, SILLAR, desde=-0.25)
            w._reves("casas", -w.largo / 2, w.largo / 2, y, y + 0.6, -0.25, SILLAR)
        o.tapa("casas", "hormigon", planta_, y, (0.92, 0.90, 0.86))
        o.choca_planta(planta_, y + 0.6, -4)
    # El claustro bajo que une la ermita con el ala del sur: una galería con su banco y la teja encima.
    for s, mira in ((-22.2, -1), (-16.9, 1)):
        w = Pared(o, (s, 0.4), (s, 12.7), (-19.5, 6))
        arcos = [arco(u, 0.05, 2.5, 2.3, "rebajado") for u in (-4.3, -1.4, 1.5, 4.4)] if mira < 0 else [arco(u, 0.05, 2.2, 1.2, "recto") for u in (-3.0, 3.0)]
        w.muro("claustro", CIMIENTO, 2.9, [{"forma": f, "hondo": 0.4} for f in arcos], REVOCO, "revoco")
        for f in arcos:
            w.aro("claustro", f, 0.2, 0.04, SILLAR, pie=0.05)
        for a, b in ((0.4, 1.0), (12.0, 12.7)):
            o.choca(s - 0.2, s + 0.2, a, b, 2.9, -1)
    w = Pared(o, (-21.8, 0.4), (-21.8, 12.7), (-30, 6))
    w.muro("claustro", 0, 2.7, [{"forma": arco(u, 0.05, 2.5, 2.3, "rebajado"), "hondo": 0.05} for u in (4.3, 1.4, -1.5, -4.4)], REVOCO, "revoco")
    o.prisma("claustro", rect(-22.2, -16.9, 0.3, 12.7), -1.0, 0.03, VIEJA, cubierta="losa_clara")
    o.faldon("tejado", [(-22.6, 0.0, 2.75), (-22.6, 12.8, 2.75), (-16.6, 12.8, 4.1), (-16.6, 0.0, 4.1)])
    o.alero((-22.6, 0.0, 2.75), (-22.6, 12.8, 2.75), (-1, 0))
    o.choca(-17.1, -16.7, 0.3, 4.2, 3.5, -1)
    o.choca(-17.1, -16.7, 9.5, 12.7, 3.5, -1)


def aljibe(o, suelo):
    """El gran cuerpo de piedra del aljibe, con su terraza, los dos relojes de sol y las gradas en pirámide."""
    alto = 0.75
    g = Polygon([(15.68, -11.13), (28.98, -13.76), (33.19, 4.44), (19.14, 7.43)])
    bajo = -5.0
    o.prisma("aljibe", g, bajo, alto, PIEDRA, "piedra_mamposteria", cubierta="losa_clara", color_tapa=(0.88, 0.82, 0.74))
    for w in paredes(o, g):
        if w.n[0] > -0.5:
            # El pretil, abierto donde llegan las gradas.
            h = w.largo / 2
            u = w.de(33.19, 4.44)
            a, b = (-h, h)
            if abs(u) > h - 0.1:
                a, b = (-h, h - 2.2) if u > 0 else (-h + 2.2, h)
            for desde, sale in ((-0.4, 0.0),):
                w.bloque("aljibe", a, b, alto - 0.05, alto + 0.85, sale, PIEDRA, "piedra_mamposteria", desde=desde)
                w._reves("aljibe", a, b, alto, alto + 0.85, desde, PIEDRA, "piedra_mamposteria")
            w.bloque("aljibe", a - 0.03, b + 0.03, alto + 0.85, alto + 0.97, 0.04, SILLAR, desde=-0.44)
            m = (a + b) / 2
            c = w.p(m, 0, -0.2)
            giro = -math.degrees(math.atan2(w.d[1], w.d[0]))
            o.choca(c[0] - (b - a) / 2, c[0] + (b - a) / 2, c[1] - 0.2, c[1] + 0.2, alto + 0.95, alto - 0.5, giro)
        if w.n[0] > 0.7 or w.n[1] > 0.7:
            u = (-1 if w.de(33.19, 4.44) > 0 else 1) * w.largo * 0.12
            y = -1.3
            w.bloque("aljibe", u - 0.62, u + 0.62, y, y + 1.5, 0.05, SILLAR)
            w.placa("aljibe@grande", "piedra_mares", shapely.box(u - 0.62, y, u + 0.62, y + 1.5).difference(shapely.box(u - 0.52, y + 0.1, u + 0.52, y + 1.4)), 0.05, 0.09, VIEJA)
            o.barra("aljibe@mediano", "hierro", w.p(u, y + 1.25, 0.05), w.p(u, y + 0.95, 0.35), 0.02, (0.1, 0.1, 0.1))
            for k in range(7):
                q = math.radians(-90 + (k - 3) * 20)
                w.panel("aljibe@mediano", "pintura", shapely.LineString([(u + 0.2 * math.cos(q), y + 1.2 + 0.2 * math.sin(q)), (u + 0.75 * math.cos(q), y + 1.2 + 0.75 * math.sin(q))]).buffer(0.012).intersection(shapely.box(u - 0.5, y + 0.1, u + 0.5, y + 1.4)), 0.056, (0.25, 0.22, 0.18))
    o.choca_planta(g, alto, bajo, 1.5)
    # Las gradas: cada una da la vuelta a la esquina del sudeste.
    esquina = np.array([33.19, 4.44])
    a, b = np.array([28.98, -13.76]) - esquina, np.array([19.14, 7.43]) - esquina
    a, b = a / np.hypot(*a), b / np.hypot(*b)
    fondo = suelo(36.5, 9.5)
    n = max(8, round((alto - fondo) / 0.21))
    for k in range(n):
        r = 0.9 + 0.36 * k
        y = alto - (alto - fondo) * (k + 0.5) / n
        fuera = -(a + b) / np.hypot(*(a + b))
        p = [esquina + a * r * 1.55, esquina + a * r * 1.55 - b * 0.42 * r, esquina + fuera * r * 0.72, esquina + b * r * 1.55 - a * 0.42 * r, esquina + b * r * 1.55]
        escalon = shapely.MultiPoint([*p, esquina]).convex_hull.difference(g)
        o.prisma("gradas", escalon, bajo, y, PIEDRA, "piedra_mares")
        if k % 2 == 0:
            o.choca_planta(escalon, y, bajo, 1.2)


def patio(o, suelo):
    """El muro del patio, con el portal que se levanta en curva y su borde de teja."""
    a, b = (10.0, 12.6), (18.9, 7.3)
    w = Pared(o, a, b, (5, 5))
    h = w.largo / 2
    puerta = arco(0.4, suelo(14.5, 10.2) - 0.1, suelo(14.5, 10.2) + 2.9, 1.75, "medio")
    y = suelo(14.5, 10.2)
    curva = [(0.4 + 2.5 * math.cos(q), y + 2.35 + 1.75 * math.sin(q)) for q in np.linspace(0, math.pi, 15)]
    perfil = [(-h, y - 2.5), (h, y - 2.5), (h, y + 2.35), *curva, (-h, y + 2.35)]
    for v, s in ((w, 1), (Pared(o, w.a - w.n * 0.45, w.b - w.n * 0.45, w.medio + w.n), None)):
        k = 1 if s or v.d @ w.d > 0 else -1
        v.muro("patio", 0, 0, [{"forma": [(k * u, z) for u, z in puerta], "hondo": 0.24}], REVOCO, "revoco", perfil=[(k * u, z) for u, z in perfil])
    w.aro("patio", puerta, 0.32, 0.05, SILLAR, pie=y)
    linea = [(h, y + 2.35), *curva, (-h, y + 2.35)]
    for p, q in zip(linea[:-1], linea[1:]):
        o.barra("patio", "tejado", w.p(p[0], p[1] + 0.05, -0.22), w.p(q[0], q[1] + 0.05, -0.22), 0.75, (0.95, 0.90, 0.85), 0.14)
    for x in np.arange(-0.75, 0.76, 0.15):
        o.barra("patio@mediano", "hierro", w.p(0.4 + x, y + 0.05, -0.2), w.p(0.4 + x, y + 2.05 + math.sqrt(max(0, 0.77 - x * x)), -0.2), 0.03, (0.18, 0.24, 0.27))
    for z in (0.15, 1.1, 2.0):
        o.barra("patio@mediano", "hierro", w.p(-0.45, y + z, -0.2), w.p(1.25, y + z, -0.2), 0.04, (0.18, 0.24, 0.27))
    giro = -math.degrees(math.atan2(w.d[1], w.d[0]))
    o.choca(w.medio[0] - h, w.medio[0] + h, w.medio[1] - 0.25, w.medio[1] + 0.25, y + 2.5, y - 2, giro)
    # Los cipreses del patio y los de la explanada, un pozo y los faroles.
    for s, t, z in ((-12.0, 3.4, 8.5), (-8.6, 9.4, 9.5), (-3.5, 9.8, 7.5), (12.3, 6.0, 9.0), (-33.6, -2.0, 7.5), (-33.8, 4.5, 8.0)):
        cipres(o, s, t, z, suelo(s, t))
    y = suelo(1.5, 5.0)
    o.torno("pozo", "piedra_mares", (1.5, 5.0), [(0.85, y - 0.5), (0.85, y + 0.85), (0.92, y + 0.88), (0.92, y + 1.0), (0.62, y + 1.0), (0.60, y + 0.2)], SILLAR, 16)
    o.choca(0.8, 2.2, 4.3, 5.7, y + 1.0, y - 0.5)
    for q in (-1, 1):
        o.barra("pozo@grande", "hierro", (1.5 + q * 0.75, 5.0, y + 0.95), (1.5 + q * 0.25, 5.0, y + 2.3), 0.05, (0.12, 0.12, 0.12))
    for s, t in ((-27.0, -11.6), (-30.0, 9.5), (36.8, -6.0), (20.5, 11.8), (12.5, 22.0)):
        farol(o, s, t, suelo(s, t))
