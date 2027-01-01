"""La parroquia de Sant Pere i Sant Pau, en el centro de Algaida.

Medido: la planta (Catastro) y las alturas de la nave, las capillas y la torre hasta su cornisa (láser del IGN).
Visto en fotos: el costado sur con sus arcos, las gárgolas, los pisos de la torre, el cuerpo de campanas y la linterna.
Leído: la fachada (portal de tres arquivoltas, rosetón, frontón barroco con la Virgen); sus medidas son a ojo.

`s` va de la fachada (-20,8) a la cabecera (18); `t`, del callejón del norte a la plaza del sur.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

from obra import CIMIENTO, OSCURO, VIDRIO, Obra, Pared, arco, paredes, poligono, rect

# El marès rojizo de Algaida, y el gris que le sale donde no le da el sol.
NARANJA = (1.00, 0.85, 0.76)
CLARO = (1.00, 0.93, 0.88)
GRIS = (0.74, 0.80, 0.86)
MOLDURA = (0.55, 0.54, 0.52)
CUMBRE_T, CUMBRE, ALERO_N, ALERO_S = 8.8, 17.9, 15.2, 15.1
NORTE, SUR, OESTE, ESTE, TORRE = -0.6, 16.6, -20.8, 18.0, -13.95


def nave(o):
    # Los muros del norte y del este, que asoman por encima de las capillas y de las casas de al lado.
    norte = Pared(o, (OESTE, NORTE), (ESTE, NORTE))
    huecos = []
    for s in (-17.5, -11.6, 9.4, 15.0):
        f = arco(norte.de(s, NORTE), 11.6, 14.0, 1.0, "ojiva")
        norte.panel("ventanas", "vidrio", f, -0.45, VIDRIO)
        huecos.append({"forma": f, "hondo": 0.5})
    norte.muro("cuerpo", CIMIENTO, ALERO_N, huecos, GRIS)
    for s in (-20.4, -14.5, 6.0, 12.2, 17.6):
        norte.bloque("cuerpo", norte.de(s, 0) - 0.45, norte.de(s, 0) + 0.45, CIMIENTO, 14.2, 0.55, GRIS)
    este = Pared(o, (ESTE, NORTE), (ESTE, SUR))
    k = este.de(ESTE, CUMBRE_T)
    m = este.largo / 2
    este.muro("cuerpo", 0, 0, (), NARANJA, perfil=[(-m, CIMIENTO), (m, CIMIENTO), (m, ALERO_S), (k, CUMBRE), (-m, ALERO_N)])
    # Tejado: una cumbrera, y el faldón del sur que baja hasta tapar los arcos.
    v = 0.42
    baja = (CUMBRE - ALERO_S) / (SUR - CUMBRE_T)
    en = lambda t: CUMBRE - (t - CUMBRE_T) * baja  # noqa: E731
    o.faldon("tejado", [(OESTE + 0.1, NORTE - v, ALERO_N - 0.17), (ESTE + 0.15, NORTE - v, ALERO_N - 0.17), (ESTE + 0.15, CUMBRE_T, CUMBRE), (OESTE + 0.1, CUMBRE_T, CUMBRE)])
    o.faldon("tejado", [(OESTE + 0.1, 12.2, en(12.2)), (ESTE + 0.15, 12.2, en(12.2)), (ESTE + 0.15, CUMBRE_T, CUMBRE), (OESTE + 0.1, CUMBRE_T, CUMBRE)])
    o.faldon("tejado", [(TORRE, SUR + v, en(SUR + v)), (ESTE + 0.15, SUR + v, en(SUR + v)), (ESTE + 0.15, 12.2, en(12.2)), (TORRE, 12.2, en(12.2))])
    o.barra("tejado", "tejado", (OESTE, CUMBRE_T, CUMBRE + 0.05), (ESTE, CUMBRE_T, CUMBRE + 0.05), 0.3, (0.9, 0.95, 0.95), 0.2)
    o.alero((TORRE, SUR + v, en(SUR + v)), (ESTE, SUR + v, en(SUR + v)), (0, 1))
    o.alero((OESTE + 0.1, NORTE - v, ALERO_N - 0.17), (ESTE, NORTE - v, ALERO_N - 0.17), (0, -1))


def costado(o):
    """El lado de la plaza: abajo, los arcos cegados de las capillas; arriba, una galería entre contrafuertes."""
    w = Pared(o, (TORRE, SUR), (ESTE, SUR), (0, 0))
    n, hondo, alfeizar = 6, 3.4, 9.6
    paso = (ESTE - TORRE) / n
    huecos = []
    for k in range(n):
        c = w.de(TORRE + (k + 0.5) * paso, SUR)
        ancho = paso - 1.18
        galeria = arco(c, alfeizar, 14.25, ancho, "carpanel", 10)
        huecos.append({"forma": galeria, "hondo": hondo, "color_jamba": (0.97, 0.80, 0.70)})
        # Al fondo, el muro de la nave con su ventana de dos luces.
        luz = arco(c, 10.5, 13.9, 1.75, "ojiva", 8)
        w.panel("galeria", "piedra_mares", Polygon(galeria).difference(Polygon(luz)), -hondo, (0.95, 0.78, 0.68))
        w.panel("ventanas", "vidrio", luz, -hondo - 0.4, VIDRIO)
        w._canto("galeria", "piedra_mares", np.array(shapely.geometry.polygon.orient(Polygon(luz)).exterior.coords), -hondo - 0.4, -hondo, CLARO, -1)
        w.aro("galeria", luz, 0.16, -hondo + 0.10, CLARO, desde=-hondo, pie=10.5)
        lancetas = shapely.union_all([Polygon(arco(c + q * 0.42, 10.4, 12.75, 0.68, "ojiva", 6)) for q in (-1, 1)])
        ojo = shapely.Point(c, 13.02).buffer(0.27, quad_segs=5)
        w.placa("tracerias@mediano", "piedra_mares", Polygon(luz).difference(lancetas).difference(ojo), -hondo - 0.32, -hondo - 0.14, CLARO)
        # El arco cegado de la capilla, con sus dovelas y sus ménsulas.
        ciego = arco(c, CIMIENTO, 8.1, 3.75, "ojiva", 10)
        huecos.append({"forma": ciego, "hondo": 0.16, "fondo": "piedra_mares", "color": (0.98, 0.93, 0.90) if k % 2 else (0.92, 0.84, 0.80)})
        w.aro("cuerpo", ciego, 0.42, 0.035, (1.0, 0.80, 0.68), pie=4.9)
        for q in (-1, 1):
            u = c + q * 1.98
            for y, a in ((4.66, 0.16), (4.80, 0.24), (4.94, 0.32)):
                w.bloque("mensulas@mediano", u - a, u + a, y, y + 0.14, 0.06 + a * 0.7, MOLDURA)
    w.muro("cuerpo", CIMIENTO, ALERO_S - 0.05, huecos, NARANJA)
    h = w.largo / 2
    # Las líneas de piedra oscura: el alféizar de la galería, la imposta de los pilares y la del cuerpo bajo.
    for k in range(n):
        c = w.de(TORRE + (k + 0.5) * paso, SUR)
        w.bloque("molduras@grande", c - paso / 2 + 0.5, c + paso / 2 - 0.5, alfeizar - 0.18, alfeizar + 0.04, 0.16, MOLDURA)
    for k in range(n + 1):
        c = w.de(TORRE + k * paso, SUR)
        a, b = max(c - 0.62, -h), min(c + 0.62, h)
        w.bloque("molduras@grande", a, b, 11.7, 11.86, 0.12, MOLDURA)
        w.bloque("molduras@grande", a, b, alfeizar - 0.1, alfeizar + 0.02, 0.08, MOLDURA)
        if 0 < k:
            gargola(o, w, c, 13.55, 0.95)
            if k < n:
                gargola(o, w, c, 8.75, 0.55)
    w.bloque("molduras@grande", -h, h, ALERO_S - 0.42, ALERO_S - 0.05, 0.12, CLARO)
    w.bloque("zocalo", -h, h, CIMIENTO, 0.55, 0.14, (0.86, 0.80, 0.76))
    # La caseta clásica arrimada a la torre.
    u0, u1 = sorted((w.de(TORRE + 0.1, SUR), w.de(TORRE + 2.7, SUR)))
    c = (u0 + u1) / 2
    ventana = arco(c, 1.75, 3.75, 1.05, "recto")
    caja = Pared(o, w.p(u0, 0, 1.15)[:2], w.p(u1, 0, 1.15)[:2], w.medio)
    caja.muro("caseta", CIMIENTO, 4.35, [{"forma": arco(0, 1.75, 3.75, 1.05, "recto"), "hondo": 0.12, "fondo": "revoco", "color": (0.93, 0.89, 0.78)}], (0.94, 0.83, 0.68), "revoco")
    for a in (u0, u1):
        p, q = w.p(a, 0, 0)[:2], w.p(a, 0, 1.15)[:2]
        Pared(o, p, q, w.p(c, 0, 0.5)[:2]).muro("caseta", CIMIENTO, 4.35, (), (0.92, 0.80, 0.66), "revoco")
    caja.aro("caseta", arco(0, 1.75, 3.75, 1.05, "recto"), 0.14, 0.06, (0.90, 0.72, 0.55), "revoco")
    for a in (-1.15, 1.15):
        caja.bloque("caseta", a - 0.13, a + 0.13, 0.5, 4.2, 0.07, (0.95, 0.86, 0.73), "revoco")
    caja.bloque("caseta", -1.38, 1.38, 4.2, 4.42, 0.16, (0.90, 0.76, 0.60), "revoco", desde=-0.2)
    o.faldon("caseta", [w.p(u0 - 0.1, 4.42, 1.5), w.p(u1 + 0.1, 4.42, 1.5), w.p(u1 + 0.1, 5.0, 0.0), w.p(u0 - 0.1, 5.0, 0.0)])
    o.alero(w.p(u0 - 0.1, 4.42, 1.5), w.p(u1 + 0.1, 4.42, 1.5), w.n)
    del ventana


def gargola(o, w, u, y, largo):
    """Un animal de piedra que asoma: cuerpo, cabeza y hocico."""
    que, c = "gargolas@mediano", (0.62, 0.58, 0.54)
    o.barra(que, "piedra_mares", w.p(u, y, 0), w.p(u, y + 0.10, largo * 0.72), 0.24, c, 0.28)
    m = w.p(u, y + 0.16, largo * 0.80)
    o.torno(que, "piedra_mares", m[:2], [(0.02, m[2] - 0.20), (0.15, m[2] - 0.10), (0.19, m[2] + 0.04), (0.12, m[2] + 0.17), (0.0, m[2] + 0.21)], c, 8)
    o.barra(que, "piedra_mares", w.p(u, y + 0.10, largo * 0.85), w.p(u, y + 0.04, largo * 1.12), 0.15, c, 0.13)
    for q in (-0.12, 0.12):
        o.barra(que, "piedra_mares", w.p(u + q, y + 0.28, largo * 0.72), w.p(u + q * 1.3, y + 0.42, largo * 0.66), 0.07, c)
        o.barra(que, "piedra_mares", w.p(u + q * 1.2, y - 0.08, largo * 0.25), w.p(u + q * 1.2, y - 0.10, largo * 0.62), 0.09, c)


def fachada(o):
    """La de poniente: un muro liso con dos impostas, el portal, el rosetón y el frontón barroco."""
    w = Pared(o, (OESTE, 12.2), (OESTE, NORTE), (0, 6))
    h, suelo, eje = w.largo / 2, 0.50, 0.0
    # Contorno: sube en dos curvas hasta la hornacina de la Virgen.
    media = [(h, 15.7), (h, 16.2), (h - 0.35, 16.2)]
    media += [(3.4 + 2.4 * (1 - math.sin(q)) ** 1.0, 18.3 - 2.1 * math.cos(q)) for q in np.linspace(0.05, math.pi / 2, 7)]
    media += [(3.4, 18.6), (2.2, 18.6)] + [(2.2 * math.cos(q), 18.6 + 1.9 * math.sin(q)) for q in np.linspace(0.12, math.pi / 2, 7)]
    contorno = [(-h, CIMIENTO), (h, CIMIENTO)] + media + [(-u, y) for u, y in media[-2::-1]]
    formas = [arco(eje, suelo - 0.02, y1, a, "ojiva", 10) for a, y1 in ((4.3, 7.0), (3.65, 6.4), (3.0, 5.8), (2.35, 5.2))]
    rosa = Polygon([(1.75 * math.cos(q), 11.3 + 1.75 * math.sin(q)) for q in np.linspace(0, 2 * math.pi, 32, endpoint=False)])
    nicho = arco(eje, 16.9, 19.3, 1.15, "medio")
    huecos = [{"forma": formas[0], "hondo": 0.30}, {"forma": rosa, "hondo": 0.30}, {"forma": nicho, "hondo": 0.45, "fondo": "piedra_mares", "color": (0.80, 0.70, 0.62)}]
    w.muro("fachada", 0, 0, huecos, NARANJA, perfil=contorno)
    # El canto y la espalda, que se ven desde arriba.
    v = np.array(contorno)
    for (u0, y0), (u1, y1) in zip(v[1:], np.roll(v, -1, 0)[1:]):
        if (u0, y0) != tuple(v[0]) and (u1, y1) != tuple(v[0]):
            f = w.d * (y1 - y0)
            o.cara("fachada", "piedra_mares", [w.p(u0, y0, -0.8), w.p(u1, y1, -0.8), w.p(u1, y1), w.p(u0, y0)], (*f, u0 - u1), GRIS)
    atras = Pared(o, w.a - w.n * 0.8, w.b - w.n * 0.8, w.medio + w.n)
    atras.muro("fachada", 0, 0, (), GRIS, perfil=[(-u, max(y, 12.0)) for u, y in contorno])
    # El portal: tres arquivoltas que se meten hacia dentro, sobre columnas finas.
    for k in range(3):
        aro = Polygon(formas[k]).difference(Polygon(formas[k + 1]))
        w.placa("portal", "piedra_mares", aro, -0.30 * (k + 2), -0.30 * (k + 1), (CLARO, NARANJA, CLARO)[k])
        a = (4.3, 3.65, 3.0)[k] / 2
        for q in (-1, 1):
            c = w.p(eje + q * (a - 0.10), 0, -0.30 * (k + 1) + 0.14)[:2]
            pie = 7.0 - 0.6 * k - (4.3, 3.65, 3.0)[k] * 0.86
            o.torno("columnas@grande", "piedra_mares", c, [(0.17, suelo), (0.17, suelo + 0.28), (0.12, suelo + 0.36), (0.085, suelo + 0.45), (0.085, pie - 0.30), (0.10, pie - 0.28), (0.12, pie - 0.12), (0.18, pie), (0.18, pie + 0.08)], CLARO, 10)
        # El bocel que sigue el arco.
        borde = np.array(arco(eje, suelo, (7.0, 6.4, 5.8)[k], (4.3, 3.65, 3.0)[k] - 0.2, "ojiva", 10))[2:]
        for p, q in zip(borde[:-1], borde[1:]):
            if min(p[1], q[1]) > 3.0:
                o.barra("columnas@grande", "piedra_mares", w.p(*p, -0.30 * (k + 1) + 0.12), w.p(*q, -0.30 * (k + 1) + 0.12), 0.13, CLARO)
    # Tímpano con dintel, y las hojas de madera.
    timpano = Polygon(formas[3]).intersection(shapely.box(-2, 3.55, 2, 8))
    w.placa("portal", "piedra_mares", timpano, -1.15, -1.0, (1.0, 0.90, 0.82))
    w.placa("portal", "piedra_mares", shapely.Point(0, 4.25).buffer(0.38, quad_segs=5), -1.0, -0.92, CLARO)
    w.bloque("portal", -1.2, 1.2, 3.42, 3.58, -0.95, MOLDURA, desde=-1.15)
    w.puerta(eje, suelo, 3.45, 2.35, "recto", hondo=1.15, color=(0.40, 0.27, 0.18))
    w.aro("portal", formas[0], 0.28, 0.12, CLARO, pie=3.2)
    o.torno("remates@mediano", "piedra_mares", w.p(0, 0, 0.12)[:2], [(0.05, 7.25), (0.22, 7.45), (0.12, 7.7), (0.26, 7.9), (0.0, 8.35)], CLARO, 8)
    # Dos impostas, y el rosetón con su tracería.
    for y in (8.75, 14.1):
        w.bloque("molduras@grande", -h, h, y, y + 0.16, 0.10, MOLDURA)
        w.bloque("molduras@grande", -h, h, y + 0.16, y + 0.30, 0.18, MOLDURA)
    w.panel("ventanas", "vidrio", rosa, -0.62, (0.22, 0.24, 0.30))
    for r, sale in ((2.15, 0.10), (1.95, 0.17)):
        w.placa("fachada", "piedra_mares", shapely.Point(0, 11.3).buffer(r, quad_segs=8).difference(rosa), 0, sale, CLARO)
    w._canto("fachada", "piedra_mares", np.array(shapely.geometry.polygon.orient(rosa).exterior.coords), -0.62, -0.28, CLARO, -1)
    calado = [shapely.Point(0, 11.3).buffer(0.30, quad_segs=5)]
    for k in range(8):
        q = 2 * math.pi * k / 8
        p = lambda r, a: (r * math.cos(q + a), 11.3 + r * math.sin(q + a))  # noqa: E731, B023
        petalo = Polygon([p(0.52, -0.22), p(1.05, -0.30), p(1.05, 0.30), p(0.52, 0.22)]).buffer(0.04).union(shapely.Point(p(1.12, 0)).buffer(0.33, quad_segs=5))
        calado += [petalo, shapely.Point(p(1.55, math.pi / 8)).buffer(0.13, quad_segs=4)]
    w.placa("tracerias@mediano", "piedra_mares", rosa.difference(shapely.union_all(calado)), -0.55, -0.32, CLARO)
    # El frontón: su moldura, y la Virgen en la hornacina.
    linea = shapely.LineString([(u, y - 0.12) for u, y in media + [(-u, y) for u, y in media[-2::-1]]])
    w.placa("molduras@grande", "piedra_mares", linea.buffer(0.15, cap_style="flat", join_style="mitre"), -0.1, 0.16, CLARO)
    w.aro("molduras@grande", nicho, 0.16, 0.12, CLARO)
    w.bloque("molduras@grande", -0.85, 0.85, 16.66, 16.9, 0.28, CLARO)
    c = w.p(0, 0, -0.12)[:2]
    o.torno("figura@grande", "revoco", c, [(0.30, 16.9), (0.30, 17.05), (0.26, 17.1), (0.24, 17.7), (0.20, 18.05), (0.24, 18.25), (0.10, 18.45), (0.09, 18.5)], (0.93, 0.90, 0.84), 10)
    o.torno("figura@grande", "revoco", c, [(0.08, 18.45), (0.13, 18.58), (0.12, 18.72), (0.0, 18.8)], (0.95, 0.92, 0.86), 10)
    for q in (-1, 1):
        c = w.p(q * (h - 0.35), 0, -0.4)[:2]
        o.prisma("remates@grande", poligono(*c, 0.30, 4, 45), 16.2, 16.8, CLARO, base=False)
        o.torno("remates@grande", "piedra_mares", c, [(0.12, 16.8), (0.30, 17.15), (0.32, 17.35), (0.12, 17.65), (0.18, 17.72), (0.0, 18.15)], CLARO, 10)
    o.torno("remates@grande", "piedra_mares", w.p(0, 0, -0.4)[:2], [(0.22, 20.45), (0.1, 20.7), (0.2, 20.95), (0.0, 21.15)], CLARO, 10)
    for a, b in ((w.p(0, 21.1, -0.4), w.p(0, 22.2, -0.4)), (w.p(-0.33, 21.8, -0.4), w.p(0.33, 21.8, -0.4))):
        o.barra("remates@grande", "hierro", a, b, 0.07, (0.18, 0.17, 0.16))
    # Dos peldaños delante del portal.
    m = w.medio
    for sale, y in ((1.9, 0.36), (1.45, suelo)):
        o.prisma("grada", rect(OESTE - sale, OESTE + 0.1, m[1] - 2.4 - sale * 0.5, m[1] + 2.4 + sale * 0.5), CIMIENTO, y, (0.86, 0.82, 0.78))


def torre(o):
    s, t = -17.47, 15.72
    c = lambda m: [(s - m, t - m), (s + m, t - m), (s + m, t + m), (s - m, t + m)]  # noqa: E731
    # Al sur y a poniente, naranja; al norte y a levante, gris de líquenes.
    tono = lambda w: NARANJA if w.n[1] > 0.5 or w.n[0] < -0.5 else GRIS  # noqa: E731
    pisos = [(CIMIENTO, 1.3, 3.66), (1.3, 6.4, 3.55), (6.4, 11.2, 3.49), (11.2, 15.8, 3.43), (15.8, 19.6, 3.37)]
    for y0, y1, m in pisos:
        for w in paredes(o, c(m)):
            huecos = []
            if y0 == 6.4 and w.n[0] > 0.5:
                f = arco(w.de(s, t + 2.2), 7.7, 8.7, 0.72, "recto")
                huecos.append({"forma": f, "hondo": 0.6, "fondo": "hueco"})
                w.bloque("torre", w.de(s, t + 2.2) - 0.5, w.de(s, t + 2.2) + 0.5, 7.58, 7.7, 0.10, MOLDURA)
            w.muro("torre", y0, y1, huecos, tono(w))
        if y1 < 19:
            o.cornisa("torre", c(m), y1 - 0.12, [(0.12, 0.05), (0.14, 0.13)], MOLDURA)
        o.tapa("torre", "piedra_mares", Polygon(c(m)), y1, GRIS)
    # El reloj de sol, en el cuarto piso, hacia la plaza.
    w = next(w for w in paredes(o, c(3.37)) if w.n[1] > 0.5)
    w.bloque("reloj", -0.95, 0.95, 16.85, 18.75, 0.06, CLARO)
    w.bloque("reloj", -0.85, 0.85, 16.95, 18.65, 0.09, (0.62, 0.70, 0.72), "revoco")
    w.bloque("reloj@mediano", -0.02, 0.02, 17.35, 18.35, 0.11, (0.2, 0.2, 0.2), "hierro")
    o.barra("reloj@mediano", "hierro", w.p(0, 18.35, 0.09), w.p(0, 17.75, 0.5), 0.03, (0.2, 0.2, 0.2))
    # El cuerpo de campanas: dos arcos por lado con sus celosías y una pilastra en cada esquina.
    m = 3.30
    o.cornisa("torre", c(m), 19.5, [(0.12, 0.08), (0.16, 0.20), (0.08, 0.10)], MOLDURA)
    for w in paredes(o, c(m)):
        huecos = []
        for u in (-1.0, 1.0):
            f = arco(u, 20.55, 23.35, 1.22, "medio")
            huecos.append({"forma": f, "hondo": 0.62, "fondo": "hueco"})
            w.aro("torre", f, 0.17, 0.07, tono(w), pie=20.55)
            w.placa("celosias@grande", "pintura", Polygon(f).difference(Polygon(f).buffer(-0.07)), -0.36, -0.30, (0.36, 0.25, 0.19))
            for y in np.arange(20.66, 23.1, 0.17):
                tira = shapely.box(u - 0.6, y, u + 0.6, y + 0.09).intersection(Polygon(f))
                w.placa("celosias@grande", "pintura", tira, -0.42, -0.33, (0.42, 0.28, 0.21))
        w.muro("torre", 19.6, 24.5, huecos, tono(w))
        for u in (-m + 0.42, m - 0.42):
            w.bloque("torre", u - 0.42, u + 0.42, 19.9, 23.3, 0.10, tono(w))
            for k, (a, y0, y1) in enumerate(((0.16, 23.3, 23.5), (0.12, 23.5, 23.9), (0.26, 23.9, 24.15), (0.36, 24.15, 24.5))):
                w.bloque("torre", u - 0.42 - (0.0 if k == 1 else 0.04 * k), u + 0.42 + (0.0 if k == 1 else 0.04 * k), y0, y1, a, CLARO if tono(w) is NARANJA else GRIS)
    y = o.cornisa("torre", c(m), 24.4, [(0.18, 0.12), (0.16, 0.30), (0.16, 0.52), (0.12, 0.70), (0.16, 0.78)], (0.72, 0.66, 0.60))
    azotea = c(m + 0.42)
    for w in paredes(o, azotea):
        w.balaustrada(y, 0.92, 0.30, color=(0.74, 0.70, 0.66), pilares=2.4)
    for p in c(m + 0.30):
        o.torno("remates@grande", "piedra_mares", p, [(0.10, y + 0.92), (0.22, y + 1.1), (0.20, y + 1.3), (0.06, y + 1.5), (0.0, y + 1.75)], (0.74, 0.70, 0.66), 8)
    # Tambor de ocho caras, cúpula y linterna.
    gris = (0.72, 0.72, 0.74)
    o.prisma("cupula", poligono(s, t, 2.45), y, y + 1.55, gris)
    y = o.cornisa("cupula", Polygon(poligono(s, t, 2.45)), y + 1.45, [(0.12, 0.10), (0.14, 0.24)], gris)
    o.torno("cupula", "piedra_mares", (s, t), [(2.42 * math.cos(q), y + 2.15 * math.sin(q)) for q in np.linspace(0, 1.18, 8)], gris, 24)
    for k in range(8):
        q = math.radians(22.5 + 45 * k)
        for a, b in zip(np.linspace(0, 1.18, 6)[:-1], np.linspace(0, 1.18, 6)[1:]):
            en = lambda e: (s + 2.47 * math.cos(e) * math.cos(q), t + 2.47 * math.cos(e) * math.sin(q), y + 2.18 * math.sin(e))  # noqa: E731, B023
            o.barra("cupula", "piedra_mares", en(a), en(b), 0.17, gris, 0.12)
    y += 1.95
    o.cornisa("cupula", Polygon(poligono(s, t, 0.95)), y, [(0.16, 0.16), (0.10, 0.06)], gris)
    linterna = poligono(s, t, 0.86)
    for w in paredes(o, linterna):
        f = arco(0, y + 0.62, y + 1.72, 0.40, "medio", 5)
        w.muro("cupula", y + 0.2, y + 2.05, [{"forma": f, "hondo": 0.28, "fondo": "hueco"}], gris)
    for p in poligono(s, t, 0.92):
        o.torno("remates@grande", "piedra_mares", p, [(0.10, y + 0.26), (0.08, y + 0.35), (0.08, y + 1.85), (0.13, y + 2.0)], gris, 6)
    y = o.cornisa("cupula", Polygon(linterna), y + 2.0, [(0.12, 0.14), (0.12, 0.27)], gris)
    for p in poligono(s, t, 1.02):
        o.torno("remates@mediano", "piedra_mares", p, [(0.09, y), (0.12, y + 0.12), (0.0, y + 0.42)], gris, 6)
    o.torno("cupula", "piedra_mares", (s, t), [(0.98, y), (0.92, y + 0.22), (0.66, y + 0.55), (0.30, y + 0.78), (0.16, y + 0.95), (0.16, y + 1.05), (0.34, y + 1.22), (0.40, y + 1.42), (0.32, y + 1.62), (0.05, y + 1.74)], gris, 16)
    o.barra("cupula", "hierro", (s, t, y + 1.7), (s, t, y + 3.3), 0.07, (0.25, 0.24, 0.23))
    o.barra("cupula", "hierro", (s - 0.36, t, y + 2.75), (s + 0.36, t, y + 2.75), 0.06, (0.25, 0.24, 0.23))


def capillas(o):
    """Al norte: la capilla del Roser, de seis lados y con su tejado, rodeada de un cuerpo bajo, y las de los lados."""
    hexagono = [(-5.8, -0.6), (-7.2, -6.0), (-5.5, -11.7), (1.7, -11.6), (3.3, -6.0), (1.8, -0.6)]
    alero = 16.9
    for w in paredes(o, hexagono)[:]:
        if w.n[1] > 0.8:
            continue
        f = arco(0, 13.4, 15.6, 1.1, "medio")
        w.panel("ventanas", "vidrio", f, -0.45, VIDRIO)
        w.muro("roser", 9.5, alero, [{"forma": f, "hondo": 0.45}], (0.90, 0.80, 0.74))
        w.aro("roser", f, 0.14, 0.06, CLARO, pie=13.4)
        w.bloque("roser", -w.largo / 2, w.largo / 2, alero - 0.28, alero, 0.16, CLARO)
    vuelo = list(Polygon(hexagono).buffer(0.45, join_style="mitre").exterior.coords)[:-1]
    centro = (-2.0, -6.1)
    for a, b in zip(vuelo, vuelo[1:] + vuelo[:1]):
        m = (np.array(a) + b) / 2 - centro
        o.cara("roser", "tejado", [(*a, alero + 0.06), (*b, alero + 0.06), (*centro, alero + 2.5)], (*m, 5), (0.90, 1.0, 1.0))
        o.cara("roser", "revoco", [(*a, alero - 0.08), (*b, alero - 0.08), (*b, alero + 0.06), (*a, alero + 0.06)], (*m, 0), (0.8, 0.72, 0.62))
        o.alero((*a, alero + 0.06), (*b, alero + 0.06), m / np.hypot(*m))
        o.barra("roser", "tejado", (*a, alero + 0.12), (*centro, alero + 2.56), 0.24, (0.88, 0.92, 0.92), 0.14)
    o.torno("roser", "piedra_mares", centro, [(0.35, alero + 2.4), (0.35, alero + 2.8), (0.16, alero + 2.95), (0.24, alero + 3.2), (0.0, alero + 3.5)], CLARO, 10)
    # El cuerpo que la rodea, con el tejado pegado a ella.
    fuera = [(-8.3, -0.6), (-9.4, -5.6), (-8.2, -12.2), (-5.3, -15.3), (5.5, -15.2), (5.0, -12.0), (4.8, -10.7), (6.2, -5.9), (4.8, -0.6)]
    o.prisma("capillas", fuera, CIMIENTO, 10.2, (0.88, 0.80, 0.74), tapa=False)
    anillo = Polygon(fuera).buffer(0.3, join_style="mitre").intersection(shapely.box(-20, -20, 20, -0.6)).difference(Polygon(hexagono))
    from obra import triangula
    for tri in triangula(anillo):
        p = [(*v, 12.5 if shapely.Point(v).distance(Polygon(hexagono)) < 0.05 else 10.2) for v in tri]
        o.cara("capillas", "tejado", p, (0, 0, 1), (0.88, 1.0, 1.0))
    # La capilla de al lado, de tejado casi plano; la redonda, y el patio de la esquina con su tapia.
    lado = Polygon([(5.0, -12.0), (12.5, -12.0), (12.4, -2.1), (13.6, -0.6), (4.8, -0.7), (6.2, -5.9), (4.8, -10.7)])
    o.prisma("capillas", lado, CIMIENTO, 9.6, (0.85, 0.78, 0.73), tapa=False)
    o.cara("capillas", "tejado", [(4.7, -12.3, 9.6), (12.8, -12.3, 9.6), (13.2, -0.6, 11.2), (4.7, -0.6, 11.2)], (0, 0, 1), (0.86, 1.0, 1.0))
    o.prisma("capillas", [(5.0, -12.0), (5.5, -15.2), (7.5, -15.1), (7.9, -14.4), (9.0, -12.0)], CIMIENTO, 8.8, (0.86, 0.80, 0.75), cubierta="tejado", color_tapa=(0.86, 1, 1))
    redonda = Polygon([(-14.5, -0.6), (-14.5, -6.4), (-13.8, -7.5), (-12.4, -8.0), (-10.9, -7.6), (-10.1, -6.6), (-10.0, -0.6)])
    o.prisma("capillas", redonda, CIMIENTO, 8.6, (0.88, 0.80, 0.74), tapa=False)
    o.cara("capillas", "tejado", [(-14.7, -8.2, 8.6), (-9.8, -8.2, 8.6), (-9.8, -0.6, 9.9), (-14.7, -0.6, 9.9)], (0, 0, 1), (0.88, 1.0, 1.0))
    o.prisma("capillas", Polygon([(-20.6, -0.5), (-20.6, -1.2), (-14.4, -6.8), (-14.4, -0.5)]), CIMIENTO, 3.2, (0.90, 0.80, 0.72), color_tapa=(0.8, 0.76, 0.7))
    for w in paredes(o, fuera):
        if w.largo > 5 and w.n[1] < 0.5:
            f = arco(0, 5.2, 7.2, 0.9, "medio")
            w.placa("capillas", "hueco", f, 0.0, 0.03, OSCURO)
            w.aro("capillas", f, 0.16, 0.08, CLARO, pie=5.2)


def modelo():
    o = Obra()
    nave(o)
    costado(o)
    fachada(o)
    torre(o)
    capillas(o)
    o.choca(OESTE, ESTE, NORTE, SUR, 15.5)
    o.choca(OESTE + 2, ESTE, 5.0, 12.5, 17.5)
    o.choca(-21.1, -13.9, 12.1, 19.4, 25.6)
    o.choca(-19.9, -15.1, 13.3, 18.1, 29.0)
    o.choca(TORRE, TORRE + 2.8, SUR, SUR + 1.2, 4.5)
    o.choca(OESTE - 1.9, OESTE, 2.4, 9.2, 0.5)
    o.choca_planta([(-8.3, -0.6), (-9.4, -5.6), (-8.2, -12.2), (-5.3, -15.3), (5.5, -15.2), (7.5, -15.1), (9.0, -12.0), (12.5, -12.0), (12.4, -2.1), (13.6, -0.6)], 10.4)
    o.choca(-6.4, 2.5, -11.6, -0.6, 17.5)
    o.choca_planta([(-14.5, -0.6), (-14.5, -6.4), (-12.4, -8.0), (-10.1, -6.6), (-10.0, -0.6)], 8.8)
    o.choca_planta([(-20.6, -0.5), (-20.6, -1.2), (-14.4, -6.8), (-14.4, -0.5)], 3.2)
    return o
