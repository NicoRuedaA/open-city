"""El poblado talayótico de Son Fornés: los dos talaiots grandes y las paredes de las casas y los santuarios.

Medido: el centro, el radio y la cámara de cada talaiot y el trazado de las paredes, sobre la foto aérea del IGN, con los
puntos del levantamiento arqueológico para saber qué es cada cosa. Visto en fotos: las piedras, el alto de lo que queda, la
losa hincada del santuario, las columnas de tambores y los atriles. A ojo: qué piedra va en cada sitio.

En ejes del juego: `s` al este, `t` al sur, desde (−1117, −1706). El suelo sigue la cuesta.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Point, Polygon

import planta
from obra import Obra, Pared, manto
from piedra import roca

CALIZA = (1.00, 0.97, 0.92)
LIQUEN = (0.72, 0.71, 0.69)
GRAVA = (0.92, 0.86, 0.78)
TIERRA = (0.66, 0.58, 0.46)

# Las paredes, sobre la foto aérea de 70 m de lado y 20 puntos por metro que empieza en (−1160, −1745), con su alto.
PAREDES = [
    (0.9, [(685, 460), (715, 540), (710, 610), (695, 645)]),
    (1.2, [(705, 680), (725, 760), (765, 810)]),
    (1.0, [(765, 825), (805, 885), (830, 905), (850, 960), (900, 975)]),
    # La casa del medio y el santuario de la losa
    (0.9, [(770, 630), (880, 575), (950, 660), (830, 730), (770, 630)]),
    (1.1, [(893, 548), (955, 500), (1030, 585), (985, 638)]),
    (1.1, [(972, 640), (893, 548)]),
    (0.6, [(865, 565), (930, 650)]),
    (0.5, [(800, 460), (775, 495)]),
    (0.6, [(835, 490), (770, 590)]),
    # Al pie del talaiot grande
    (0.9, [(480, 645), (545, 605), (590, 635), (520, 690), (480, 645)]),
    (0.8, [(530, 700), (585, 665), (610, 700), (545, 735)]),
    (1.0, [(500, 330), (560, 360)]),
    (1.0, [(645, 340), (640, 375), (605, 395)]),
    # Las casas grandes del sur
    (0.9, [(460, 840), (580, 950), (600, 970), (705, 1075)]),
    (0.8, [(460, 840), (560, 790), (650, 862), (580, 950)]),
    (0.8, [(600, 970), (700, 885), (800, 1005), (715, 1085)]),
    (0.6, [(660, 860), (715, 800)]),
    (0.6, [(690, 1010), (725, 975)]),
    (0.7, [(770, 830), (845, 800)]),
    (1.3, [(830, 905), (895, 840), (960, 900), (925, 965)]),
    (0.8, [(935, 980), (965, 1040)]),
    (0.9, [(905, 1035), (960, 1110), (1020, 1130), (1110, 1190)]),
    (0.6, [(810, 1140), (880, 1065)]),
    (0.6, [(720, 1110), (800, 1020)]),
    (0.5, [(915, 1215), (965, 1145)]),
    (0.5, [(400, 940), (460, 885)]),
    # Alrededor del segundo talaiot
    (1.1, [(1235, 1000), (1275, 1015), (1290, 1050), (1280, 1085), (1240, 1112)]),
    (0.7, [(1240, 930), (1310, 1000), (1350, 1020), (1355, 1060), (1310, 1115)]),
    (0.8, [(1130, 1110), (1180, 1080), (1235, 1020)]),
    (0.7, [(1090, 1100), (1110, 1150), (1140, 1195)]),
    # La excavación del nordeste
    (0.8, [(1085, 240), (1140, 320), (1195, 368)]),
    (0.6, [(1115, 215), (1160, 270), (1195, 285), (1230, 235)]),
    (0.8, [(1150, 300), (1197, 358)]),
    # El bancal de poniente
    (0.9, [(138, 580), (150, 650), (200, 750)]),
    (0.7, [(125, 385), (155, 330), (200, 280)]),
    (0.7, [(180, 400), (205, 340), (240, 300)]),
]
CAMINO = [(280, 985), (340, 1100), (410, 1240), (480, 1385)]
# Centro, radio de fuera, radio de la cámara, alto a cada lado (este, sur, oeste, norte) y hacia dónde se entra.
TALAIOTS = [((-20.4, -14.8), 8.3, 2.9, (3.7, 3.0, 2.0, 2.9), 48.0), ((11.8, 9.0), 6.3, 1.9, (3.1, 2.3, 2.0, 2.8), 118.0)]


def en(p):
    return np.array([p[0] / 20 - 43, p[1] / 20 - 39])


def talaiot(o, centro, fuera, dentro, altos, entrada, suelo, semilla):
    """Un anillo de piedras de una tonelada, con su cámara, su pilar y el corredor de la entrada."""
    g = np.random.default_rng(semilla)
    c = np.array(centro)
    q0 = math.radians(entrada)
    u = np.array([math.cos(q0), math.sin(q0)])
    v = np.array([-u[1], u[0]])
    pasillo = Polygon([c + v * 0.55, c + v * 0.55 + u * (fuera + 1), c - v * 0.55 + u * (fuera + 1), c - v * 0.55])
    base = suelo(*c)

    def alto(q):
        e, s, w, n = altos
        a, b = math.cos(q), math.sin(q)
        return (e * max(a, 0) ** 2 + w * max(-a, 0) ** 2 + s * max(b, 0) ** 2 + n * max(-b, 0) ** 2) * (1 + 0.05 * math.sin(5 * q + semilla))

    # El macizo, por cuñas: cada una llega a su alto.
    anillo = Point(c).buffer(fuera - 0.55, 24).difference(Point(c).buffer(dentro, 16)).difference(pasillo)
    n = 26
    for k in range(n):
        a, b = 2 * math.pi * k / n, 2 * math.pi * (k + 1) / n
        cuna = Polygon([c, c + 20 * np.array([math.cos(a), math.sin(a)]), c + 20 * np.array([math.cos(b), math.sin(b)])]).intersection(anillo)
        h = alto((a + b) / 2) - 0.25 - 0.45 * g.random()
        for t in shapely.get_parts(cuna):
            if t.geom_type == "Polygon" and t.area > 0.2:
                o.prisma("talaiots", t, base - 1.2, base + h, np.array(CALIZA) * 0.88, "piedra_tosca", color_tapa=tuple(np.array(TIERRA) * (0.9 + 0.3 * g.random())))
                m = np.array(t.centroid.coords[0])
                giro = -math.degrees(math.atan2(*(m - c)[::-1]))
                r = np.hypot(*(m - c))
                w = 2 * r * math.tan(math.pi / n)
                o.choca(m[0] - (fuera - dentro) / 2, m[0] + (fuera - dentro) / 2, m[1] - w / 2, m[1] + w / 2, base + h, base - 1, giro)
                for _ in range(4):
                    d = m + g.normal(size=2) * (1.0, 1.0)
                    if t.contains(Point(d)):
                        e = 0.25 + 0.35 * g.random()
                        roca(o, "talaiots", (*d, base + h - 0.08), (e, e * 0.8, e * 1.0), CALIZA, int(g.integers(9999)), g.random() * 180, redonda=0.35, n=2)
    # La cara de fuera, por hiladas de piedras grandes, y la de la cámara, más menuda.
    for r, hiladas, ancho, afuera in ((fuera - 0.45, (0.95, 0.85, 0.75, 0.65, 0.6), 1.45, 1), (dentro + 0.25, (0.6, 0.55, 0.5, 0.5, 0.5, 0.45), 0.85, -1)):
        y = 0.0
        for f, h in enumerate(hiladas):
            q = g.random()
            fin = q + 2 * math.pi
            while q < fin - 0.03:
                w = min(ancho * (0.6 + 0.9 * g.random()) * (1.25 if f == 0 and afuera > 0 else 1.0), (fin - q) * r)
                m = q + w / r / 2
                p = c + r * np.array([math.cos(m), math.sin(m)])
                quedan = alto(m) - y
                if not pasillo.buffer(0.15).contains(Point(p)) and quedan > h * 0.55:
                    s0 = suelo(*p) if f == 0 and afuera > 0 else base
                    pie = min(s0, base) if f == 0 else base
                    tono = np.array(LIQUEN if g.random() < 0.55 and afuera > 0 else CALIZA) * (0.92 + 0.14 * g.random())
                    grueso = 0.62 if afuera > 0 else 0.30
                    roca(o, "talaiots", (*p, pie + (y if f else -0.35 + (base - pie) * 0)), (grueso, w / 2 * 0.985, h + (0.35 + base - pie if f == 0 else 0.03)), tono, int(g.integers(99999)), math.degrees(m), redonda=0.16, rugosa=0.075, n=3 if afuera > 0 else 2)
                q += w / r
            y += h
    # El pilar de la cámara, de losas apiladas.
    y = base - 0.1
    for k, (r, h) in enumerate(((0.95, 0.55), (0.80, 0.50), (0.85, 0.45), (1.05, 0.50))[: 4 if fuera > 7 else 3]):
        roca(o, "talaiots", (*c, y), (r, r * 0.82, h), CALIZA, k + semilla, 30 * k, redonda=0.4, rugosa=0.06)
        y += h * 0.98
    o.choca(c[0] - 0.8, c[0] + 0.8, c[1] - 0.8, c[1] + 0.8, y, base - 0.5)
    o.tapa("suelos", "hormigon", Point(c).buffer(dentro, 16), base + 0.03, GRAVA)


def muret(o, puntos, alto, suelo, grueso=0.75, semilla=0):
    """Una pared vieja de dos caras: el relleno, las piedras de abajo, más grandes, y las sueltas de arriba."""
    g = np.random.default_rng(semilla)
    for a, b in zip(puntos[:-1], puntos[1:]):
        largo = np.hypot(*(b - a))
        if largo < 0.3:
            continue
        d = (b - a) / largo
        lado = np.array([-d[1], d[0]])
        rumbo = math.degrees(math.atan2(d[1], d[0]))
        n = max(1, round(largo / 1.6))
        for k in range(n):
            p, q = a + d * largo * k / n, a + d * largo * (k + 1) / n
            m = (p + q) / 2
            h = alto * (0.72 + 0.28 * g.random())
            y = suelo(*m)
            e = lado * grueso * 0.42
            o.prisma("paredes", Polygon([p - e, q - e, q + e, p + e]), y - 0.7, y + h * 0.86, np.array(CALIZA) * (0.90 + 0.08 * g.random()), "piedra_tosca", color_tapa=tuple(np.array(TIERRA) * 1.1))
            l = largo / n / 2
            o.choca(m[0] - l, m[0] + l, m[1] - grueso / 2, m[1] + grueso / 2, y + h, y - 0.7, -rumbo)
            for cara in (-1, 1):
                x = -l
                while x < l - 0.12:
                    w = min(0.42 + 0.55 * g.random(), l - x)
                    c = m + d * (x + w / 2) + lado * cara * grueso * 0.36
                    grande = h * (0.45 + 0.35 * g.random())
                    roca(o, "paredes@grande", (*c, y - 0.12), (w / 2 * 0.98, 0.20 + 0.07 * g.random(), grande + 0.12), np.array(CALIZA) * (0.88 + 0.16 * g.random()), int(g.integers(99999)), rumbo, redonda=0.22, rugosa=0.09, n=2)
                    x += w
            x = -l
            while x < l - 0.1:
                w = min(0.28 + 0.42 * g.random(), l - x)
                c = m + d * (x + w / 2) + lado * (g.random() - 0.5) * grueso * 0.35
                roca(o, "paredes@grande", (*c, y + h * 0.78), (w / 2, grueso * (0.26 + 0.16 * g.random()), h * 0.22 + 0.10 * g.random()), np.array(CALIZA) * (0.86 + 0.20 * g.random()), int(g.integers(99999)), rumbo + 12 * g.normal(), redonda=0.25, rugosa=0.10, n=1)
                x += w


def atril(o, s, t, rumbo, suelo):
    """El cartel de la visita: un pie de madera y un tablero inclinado, sin texto."""
    q = math.radians(rumbo)
    d = np.array([math.cos(q), math.sin(q)])
    y = suelo(s, t)
    for k in (-0.28, 0.28):
        p = np.array([s, t]) + np.array([-d[1], d[0]]) * k
        o.barra("atriles@mediano", "tablas", (*p, y - 0.2), (*p, y + 0.86), 0.08, (0.25, 0.16, 0.10))
    w = Pared(o, np.array([s, t]) + np.array([-d[1], d[0]]) * -0.42, np.array([s, t]) + np.array([-d[1], d[0]]) * 0.42, np.array([s, t]) - d)
    a, b = w.p(-0.42, y + 0.80, 0.22), w.p(0.42, y + 0.80, 0.22)
    c, e = w.p(0.42, y + 1.10, -0.18), w.p(-0.42, y + 1.10, -0.18)
    for lista, cara, color in (([a, b, c, e], 1, (0.80, 0.78, 0.72)), ([a, b, c, e], -1, (0.25, 0.16, 0.10))):
        o.cara("atriles@mediano", "pintura", [np.array(p) + (0, 0, 0.012 * cara) for p in lista], (*(d * 0.6 * cara), cara), color)


def modelo():
    o = Obra(1.2)
    suelo = planta.suelo("fornes")
    # Dentro de las casas, tierra batida; en el santuario, gravilla.
    for zona, color in (
        ([(770, 630), (880, 575), (950, 660), (830, 730)], TIERRA), ([(893, 548), (955, 500), (1030, 585), (975, 640)], GRAVA),
        ([(460, 840), (560, 790), (650, 862), (580, 950)], TIERRA), ([(600, 970), (700, 885), (800, 1005), (715, 1085)], TIERRA),
        ([(830, 905), (895, 840), (960, 900), (925, 965)], GRAVA), ([(1240, 1000), (1290, 1050), (1240, 1110), (1200, 1060)], GRAVA),
        ([(1085, 240), (1160, 270), (1230, 235), (1197, 368)], TIERRA), ([(820, 1140), (905, 1040), (1100, 1190), (960, 1290)], TIERRA),
    ):
        manto(o, "suelos", "hormigon", Polygon([en(p) for p in zona]), suelo, 0.05, color, 2.0, 0.0)
    for k, t in enumerate(TALAIOTS):
        talaiot(o, *t, suelo, 5 + k)
    for k, (alto, linea) in enumerate(PAREDES):
        muret(o, [en(p) for p in linea], alto, suelo, 0.75 if alto < 1 else 0.95, 40 + k)
    muret(o, [en(p) for p in CAMINO], 1.15, suelo, 1.1, 90)
    # La losa hincada del santuario, con su escalón, y el pozo a su lado.
    c = en((958, 560))
    y = suelo(*c)
    roca(o, "losa", (*c, y - 0.2), (0.17, 0.36, 1.75), CALIZA, 3, 38, redonda=0.10, rugosa=0.05)
    roca(o, "losa", (c[0] - 0.42, c[1] + 0.32, y - 0.1), (0.36, 0.42, 0.38), CALIZA, 4, 38, redonda=0.2, rugosa=0.06)
    o.choca(c[0] - 0.4, c[0] + 0.4, c[1] - 0.4, c[1] + 0.4, y + 1.5, y - 0.3)
    p = en((985, 610))
    y = suelo(*p)
    o.torno("losa", "piedra_mares", tuple(p), [(0.62, y - 0.1), (0.60, y + 0.20), (0.42, y + 0.22), (0.40, y - 0.1)], CALIZA, 18)
    o.tapa("losa", "hueco", Point(p).buffer(0.41), y + 0.07, (0.03, 0.03, 0.03))
    # Las columnas de tambores de la casa del pie del talaiot.
    for q, alto in (((655, 575), 0.75), ((672, 605), 1.05), ((640, 610), 0.5)):
        c = en(q)
        y = suelo(*c)
        roca(o, "losa", (*c, y - 0.1), (0.30, 0.28, alto * 0.6), CALIZA, int(alto * 100), 10, redonda=0.6, rugosa=0.05)
        roca(o, "losa", (*c, y + alto * 0.5), (0.26, 0.27, alto * 0.5), CALIZA, int(alto * 90), 50, redonda=0.6, rugosa=0.05)
    for s, t, r in ((-8.6, -10.2, 210), (6.0, -14.6, 200), (1.6, 12.6, 160), (18.2, 16.2, 320)):
        atril(o, s, t, r, suelo)
    return o
