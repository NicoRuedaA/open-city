"""El polideportivo de Vilafranca: el campo de césped artificial, las pistas, el pabellón, la piscina cubierta y el parque.

Medido sobre la foto aérea del IGN: el campo, las pistas, las cubiertas y el parque; lo alto de las naves, con el láser. A
ojo: todas las paredes, la grada, el bar y los juegos. Sin letreros.
`s` va de la calle (-60) al pabellón; `t`, de las casas del este al cementerio. El centro, el del campo.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

import planta
from deporte import ALZA, CESPED, OSCURO, canasta, foco, futbol, marco, paredes_de_padel, pista, porteria, poste, raya, red_de_fondo, valla
from obra import Obra, manto, paredes, rect

BLANCO = (0.88, 0.89, 0.89)
CLARO = (0.90, 0.86, 0.78)
CEMENTO = (0.60, 0.58, 0.54)
AZUL = (0.10, 0.23, 0.48)
AZUL_CLARO = (0.12, 0.33, 0.58)
VERDE = (0.24, 0.33, 0.20)
ARTIFICIAL = (0.10, 0.22, 0.09)
ARENA = (0.72, 0.62, 0.47)


def en(i, j):
    """De la foto aérea girada 65°, con su cero en (128, 351), a los ejes del campo."""
    (x, z), q = planta.sitio("esports")[0], math.radians(planta.sitio("esports")[1])
    g = math.radians(65)
    u, v = 128 + i * math.cos(g) - j * math.sin(g) - x, 351 + i * math.sin(g) + j * math.cos(g) - z
    return u * math.cos(q) + v * math.sin(q), -u * math.sin(q) + v * math.cos(q)


def zona(*puntos):
    return Polygon([en(*p) for p in puntos])


def caja(a, b, c, d):
    return zona((a, c), (b, c), (b, d), (a, d))


def campo(o, suelo):
    manto(o, "suelos", "hormigon", caja(-47.8, 57.2, -35.2, 33.4), suelo, ALZA, CESPED, 3.0, 0.0)
    futbol(o, suelo, 49.6, 31.2, color=(0.085, 0.165, 0.085))
    red_de_fondo(o, suelo, 52.6)
    red_de_fondo(o, suelo, -52.2)
    borde = [en(-48.2, -35.4), en(57.4, -37.2), en(58.6, 33.2), en(-46.8, 33.9), en(-48.2, -35.4)]
    # El murete blanco con su valla encima.
    for a, b in zip(borde[:-1], borde[1:]):
        n = round(math.dist(a, b) / 6)
        for k in range(n):
            p, q = (np.array(a) + (np.array(b) - a) * f / n for f in (k, k + 1))
            y = suelo(*((p + q) / 2))
            g = shapely.LineString([p, q]).buffer(0.10, cap_style="square")
            o.prisma("murete", g, y - 0.7, y + 0.55, CLARO, "revoco")
            o.choca_planta(g, y + 1.1, y - 0.6, 1.5)
    valla(o, borde, lambda s, t: suelo(s, t) + 0.5, 0.6)
    for s, t in ((-20, 31.8), (26, 31.8), (-19, -36.6), (30, -37.6)):
        a, b = en(s, t)
        foco(o, suelo, a, b, -1 if t > 0 else 1, 16.0)
    # Los banquillos cubiertos de enfrente y la grada, con su cubierta blanca.
    cubierta(o, suelo, caja(-7.0, 16.0, -39.4, -37.2), 2.5, 0.3)
    s0, s1 = -14.6, 25.4
    for k in range(4):
        for i in range(8):
            a, b = s0 + (s1 - s0) * i / 8, s0 + (s1 - s0) * (i + 1) / 8
            g = caja(a, b, 35.2 + 0.85 * k, 40.2)
            y = suelo(*en((a + b) / 2, 35))
            o.prisma("grada", g, y - 0.8, y + 0.42 * (k + 1), (0.70, 0.69, 0.66), "hormigon")
            if k % 2:
                o.choca_planta(g, y + 0.42 * (k + 1), y - 0.7, 3.0)
    cubierta(o, suelo, caja(s0 - 0.4, s1 + 0.4, 34.4, 40.8), 4.6, 0.35, detras=True)


def cubierta(o, suelo, g, alto, canto, detras=False):
    """Un techo claro y plano sobre postes."""
    v = np.array(g.exterior.coords)[:4]
    y = max(suelo(*p) for p in v)
    o.prisma("cubiertas", g, y + alto, y + alto + canto, BLANCO, "pintura", base=True)
    largo = math.dist(v[0], v[1])
    n = max(2, round(largo / 5))
    for a, b in (((v[3], v[2]),) if detras else ((v[0], v[1]), (v[3], v[2]))):
        for f in np.linspace(0.02, 0.98, n + 1):
            p = a + (b - a) * f
            poste(o, *p, suelo(*p) - 0.3, y + alto, 0.07, (0.50, 0.52, 0.52))
            o.choca(p[0] - 0.1, p[0] + 0.1, p[1] - 0.1, p[1] + 0.1, y + alto, suelo(*p) - 0.3)


def pistas(o, suelo):
    manto(o, "suelos", "hormigon", caja(-66.0, -50.4, -29.0, 7.6), suelo, ALZA, VERDE, 3.0, 0.0)
    # La de tenis va de través: se pinta con los ejes cambiados.
    c = np.array(en(-58.3, -11.5))
    a, b = 11.9, 5.5
    manto(o, "suelos", "hormigon", rect(c[0] - b, c[0] + b, c[1] - a, c[1] + a), suelo, ALZA + 0.035, AZUL, 4.0, 0.0)
    l = lambda *v: raya(o, suelo, [tuple(c + p) for p in v], 0.09, alza=ALZA + 0.055)  # noqa: E731
    l((-b, -a), (b, -a), (b, a), (-b, a), (-b, -a))
    for q in (-1, 1):
        l((q * 4.1, -a), (q * 4.1, a))
        l((-4.1, q * 6.4), (4.1, q * 6.4))
    l((0, -6.4), (0, 6.4))
    red(o, suelo, c - (b + 0.4, 0), c + (b + 0.4, 0))
    pista(o, suelo, [en(*p) for p in ((-65.6, 8.4), (-49.8, 8.4), (-49.8, 15.6), (-65.6, 15.6))], AZUL_CLARO, None, False)
    valla(o, [en(-66.4, -29.4), en(-50.2, -29.4), en(-50.2, 16.4), en(-66.4, 16.4), en(-66.4, -29.4)], suelo, 3.2, 3.0, (0.16, 0.24, 0.18))
    for p in ((-66.4, -6.5, 46), (-50.2, -6.5, 46)):
        a, b = en(p[0], p[1])
        o.choca(a - 0.06, a + 0.06, b - 23, b + 23, suelo(a, b) + 3.2, suelo(a, b) - 0.4)
    # Las dos de pádel, verdes, con sus fondos de cristal.
    manto(o, "suelos", "hormigon", caja(5.5, 29.0, 46.0, 72.0), suelo, ALZA, CEMENTO, 3.0, 0.0)
    for t0, t1 in ((47.6, 58.0), (60.6, 71.0)):
        s0, s1, a, b = pista(o, suelo, [en(*p) for p in ((7.6, t0), (28.4, t0), (28.4, t1), (7.6, t1))], (0.17, 0.36, 0.20), None, False)
        paredes_de_padel(o, suelo, s0, s1, a, b)


def red(o, suelo, a, b):
    y = suelo(*((a + b) / 2)) + ALZA
    n = (-(b - a)[1], (b - a)[0], 0)
    for p in (a, b):
        poste(o, *p, y - 0.2, y + 1.07, 0.05, OSCURO)
    for q in (1, -1):
        o.cara("redes@grande", "pintura", [(*a, y + 0.1), (*b, y + 0.1), (*b, y + 0.95), (*a, y + 0.95)], tuple(q * k for k in n), (0.07, 0.08, 0.08))
    o.barra("redes@grande", "pintura", (*a, y + 0.98), (*b, y + 0.98), 0.07, (0.92, 0.92, 0.90))


def nave(o, suelo, g, alero, cumbre, color, tejado=BLANCO, material="pintura", huecos=None, cristal=False):
    """Una nave de cubierta clara a dos aguas, con la cumbrera a lo largo de su primer lado."""
    v = np.array(g.exterior.coords)[:4]
    y0, y1 = min(suelo(*p) for p in v), max(suelo(*p) for p in v)
    for w in paredes(o, g):
        m = w.largo / 2
        largo = abs(w.d @ (v[1] - v[0])) > 0.7 * math.dist(v[0], v[1])
        perfil = [(-m, y0 - 1), (m, y0 - 1), (m, y1 + alero), (-m, y1 + alero)] if largo else [(-m, y0 - 1), (m, y0 - 1), (m, y1 + alero), (0, y1 + cumbre), (-m, y1 + alero)]
        w.muro("naves", 0, 0, huecos(w, y1, largo) if huecos else (), color, "revoco", perfil=perfil)
        if cristal:
            n = round(w.largo / 2.0)
            for k in range(n):
                a, b = -m + w.largo * k / n + 0.09, -m + w.largo * (k + 1) / n - 0.09
                w.panel("naves", "vidrio", shapely.box(a, y1 + 0.35, b, y1 + alero - 0.15), 0.02, (0.20, 0.27, 0.30))
    a, b, c, d = (v[k] + 0.0 for k in range(4))
    e, f = (d + a) / 2, (b + c) / 2
    for p, q, r, s in ((a, b, f, e), (c, d, e, f)):
        n = (p + q) / 2 - (r + s) / 2
        n = n / np.hypot(*n)
        o.faldon("cubiertas", [(*(p + n * 0.3), y1 + alero), (*(q + n * 0.3), y1 + alero), (*r, y1 + cumbre), (*s, y1 + cumbre)], tejado, 0.14, tejado, True) if material == "tejado" else o.cara("cubiertas", material, [(*(p + n * 0.3), y1 + alero + 0.05), (*(q + n * 0.3), y1 + alero + 0.05), (*r, y1 + cumbre + 0.05), (*s, y1 + cumbre + 0.05)], (*n, 6), tejado)
        if material != "tejado":
            o.barra("cubiertas", "pintura", (*(p + n * 0.34), y1 + alero), (*(q + n * 0.34), y1 + alero), 0.12, (0.72, 0.73, 0.73), 0.24)
            for k in np.arange(0.5, 12) / 12:
                i, j = p + (q - p) * k, s + (r - s) * k
                o.barra("cubiertas@grande", "pintura", (*(i + n * 0.3), y1 + alero + 0.07), (*j, y1 + cumbre + 0.07), 0.12, (0.76, 0.77, 0.77), 0.05)
    o.choca_planta(g, y1 + (alero + cumbre) / 2, y0 - 1, 3.0)
    return y1


def edificios(o, suelo):
    def altas(w, y, largo):
        m = w.largo / 2
        salen = [w.ventana(u, y + 4.2, y + 5.3, 3.2, 0.2) for u in np.arange(-m + 4, m - 3, 5.2)]
        if not largo:
            salen.append(w.ventana(0, y + 0.05, y + 2.5, 2.6, 0.25, marco=(0.20, 0.22, 0.24)))
        return salen

    nave(o, suelo, caja(29.5, 75.5, 42.2, 71.8), 6.0, 7.9, CLARO, huecos=altas)
    # La piscina cubierta, baja y con las paredes de cristal, en medio del césped artificial.
    manto(o, "suelos", "hormigon", zona((-44.5, 47.0), (-35.0, 41.6), (4.0, 44.0), (4.6, 47.5), (2.4, 70.6), (-10.6, 70.8), (-38.0, 63.0), (-43.2, 55.0)), suelo, ALZA, ARTIFICIAL, 3.0, 0.1)
    nave(o, suelo, zona((-29.2, 47.9), (-4.4, 54.6), (-9.2, 67.4), (-33.6, 60.8)), 2.8, 3.6, BLANCO, (0.90, 0.86, 0.78), cristal=True)
    manto(o, "suelos", "losa_clara", zona((-35.6, 46.2), (-29.6, 48.0), (-32.4, 55.0), (-38.4, 53.4)), suelo, ALZA + 0.05, (0.86, 0.82, 0.74), 3.0, 0.1)
    bar = lambda w, y, largo: [w.ventana(u, y + 0.95, y + 2.2, 1.5, 0.22) if k % 2 else w.puerta(u, y + 0.05, y + 2.3, 1.3, "recto", 0.25, (0.20, 0.22, 0.24), False) for k, u in enumerate(np.arange(-w.largo / 2 + 2, w.largo / 2 - 1, 3.1))] if largo else []  # noqa: E731
    nave(o, suelo, zona((-61.0, 36.4), (-42.6, 48.0), (-47.4, 55.0), (-65.6, 42.0)), 3.1, 4.4, CLARO, (0.90, 1, 1), "tejado", bar)
    nave(o, suelo, zona((-22.0, 41.8), (-8.2, 43.2), (-8.8, 47.8), (-22.4, 46.6)), 2.6, 3.4, CLARO, (0.90, 1, 1), "tejado")
    cubierta(o, suelo, zona((-56.8, 31.4), (-37.4, 44.6), (-38.8, 46.4), (-58.2, 33.4)), 2.8, 0.16)
    # La tapia que separa la piscina del cementerio y de la calle.
    for a, b in (((-44.8, 47.0), (-43.4, 55.2)), ((-43.4, 55.2), (-38.2, 63.4)), ((-38.2, 63.4), (-10.6, 71.2)), ((-10.6, 71.2), (2.6, 71.0))):
        p, q = en(*a), en(*b)
        g = shapely.LineString([p, q]).buffer(0.14)
        y = suelo(*np.mean([p, q], axis=0))
        o.prisma("murete", g, y - 1.4, y + 1.9, CLARO, "revoco")
        o.choca_planta(g, y + 1.9, y - 1.2, 1.5)


def parque(o, suelo):
    """El parque de poniente: la pista azul, la cubierta, la arena de los juegos y el suelo de colores."""
    manto(o, "suelos", "hormigon", caja(-129.0, -80.0, 8.0, 31.5), suelo, ALZA, (0.17, 0.24, 0.10), 3.0, 0.0)
    manto(o, "suelos", "hormigon", zona((-117.5, 14.5), (-81.0, 15.0), (-81.0, 27.0), (-110.0, 27.4), (-117.5, 23.0)), suelo, ALZA + 0.04, ARENA, 3.0, 0.0)
    manto(o, "suelos", "hormigon", zona((-137.5, 26.5), (-127.0, 26.5), (-122.5, 39.0), (-138.0, 40.0)), suelo, ALZA, ARENA, 3.0, 0.0)
    manto(o, "suelos", "hormigon", caja(-124.8, -113.2, 51.0, 77.0), suelo, ALZA, (0.74, 0.71, 0.65), 3.0, 0.1)
    # La pista azul de futbito y baloncesto, con las gradas y la cubierta de al lado.
    a, b, c, d = -151.6, -130.8, 62.8, 75.6
    manto(o, "suelos", "hormigon", caja(a, b, c, d).buffer(1.4), suelo, ALZA, AZUL_CLARO, 3.0, 0.0)
    m = np.array(en((a + b) / 2, (c + d) / 2))
    l = lambda v: raya(o, suelo, [tuple(m + p) for p in v], 0.08, alza=ALZA + 0.03)  # noqa: E731
    l([(q[0], q[1]) for q in marco(-10.2, 10.2, -6.2, 6.2)])
    l([(0, -6.2), (0, 6.2)])
    l([(2.4 * math.cos(q), 2.4 * math.sin(q)) for q in np.linspace(0, 2 * math.pi, 25)])
    for q in (-1, 1):
        porteria(o, suelo, m[0] + q * 10.2, m[1], q, 1.0, 1.5, 2.0)
        canasta(o, suelo, m[0] + q * 11.2, m[1], tuple(m))
    for k in range(3):
        g = caja(-150.6, -131.2, 57.8 + 0.8 * k, 60.4)
        y = suelo(*en(-141, 59))
        o.prisma("grada", g, y - 0.6, y + 0.4 * (k + 1), (0.74, 0.70, 0.62), "hormigon")
    o.choca_planta(caja(-150.6, -131.2, 57.8, 60.4), suelo(*en(-141, 59)) + 1.2, suelo(*en(-141, 59)) - 0.5, 3.0)
    g = caja(-151.0, -131.0, 44.6, 57.0)
    manto(o, "suelos", "hormigon", g.buffer(0.8), suelo, ALZA, (0.55, 0.53, 0.50), 3.0, 0.1)
    v = np.array(g.exterior.coords)[:4]
    y = max(suelo(*p) for p in v)
    for p, q, r, s in ((v[0], v[1], (v[1] + v[2]) / 2, (v[3] + v[0]) / 2), (v[2], v[3], (v[3] + v[0]) / 2, (v[1] + v[2]) / 2)):
        n = np.append((p + q) / 2 - (r + s) / 2, 40)
        o.cara("cubiertas", "pintura", [(*p, y + 5.0), (*q, y + 5.0), (*r, y + 6.4), (*s, y + 6.4)], tuple(n), BLANCO)
        o.cara("cubiertas", "pintura", [(*p, y + 4.95), (*q, y + 4.95), (*r, y + 6.35), (*s, y + 6.35)], tuple(-n), (0.70, 0.71, 0.70))
        for f in np.linspace(0.02, 0.98, 5):
            a, b = p + (q - p) * f, s + (r - s) * f
            o.barra("cubiertas", "pintura", (*a, suelo(*a) - 0.3), (*a, y + 5.0), 0.20, (0.55, 0.57, 0.58))
            o.barra("cubiertas", "pintura", (*a, y + 4.8), (*b, y + 6.2), 0.16, (0.55, 0.57, 0.58), 0.26)
            o.choca(a[0] - 0.14, a[0] + 0.14, a[1] - 0.14, a[1] + 0.14, y + 5, suelo(*a) - 0.3)
    # El suelo de colores, con un tobogán, un columpio y el sombrero de la torre de arena.
    manto(o, "suelos", "hormigon", caja(-93.4, -72.8, 63.0, 74.0), suelo, ALZA, (0.10, 0.27, 0.47), 3.0, 0.0)
    for (s, t), r, color in (((-90.0, 67.6), 2.6, (0.16, 0.46, 0.36)), ((-83.4, 65.8), 1.9, (0.36, 0.52, 0.16)), ((-76.8, 68.6), 3.4, (0.80, 0.55, 0.20))):
        manto(o, "suelos", "hormigon", shapely.Point(en(s, t)).buffer(r, quad_segs=6), suelo, ALZA + 0.03, color, 2.0, 0.0)
    juegos(o, suelo, en(-76.8, 68.6), (0.72, 0.16, 0.10))
    juegos(o, suelo, en(-94.0, 21.6), (0.78, 0.20, 0.12))
    for s, t in ((-110.5, 18.0), (-132.0, 33.5)):
        columpio(o, suelo, en(s, t))


def juegos(o, suelo, p, color):
    """Una torre de juegos: cuatro postes, tarima, tejadillo de pico y tobogán."""
    s, t = p
    y = suelo(s, t) + ALZA
    for a in (-0.7, 0.7):
        for b in (-0.7, 0.7):
            o.barra("juegos@grande", "tablas", (s + a, t + b, y - 0.2), (s + a, t + b, y + 2.9), 0.11, (0.62, 0.46, 0.30))
    o.prisma("juegos@grande", rect(s - 0.8, s + 0.8, t - 0.8, t + 0.8), y + 1.30, y + 1.40, (0.62, 0.46, 0.30), "tablas", base=True)
    o.torno("juegos@grande", "pintura", p, [(1.35, y + 2.75), (0.0, y + 3.75)], color, 8)
    o.torno("juegos@grande", "pintura", p, [(0.0, y + 2.74), (1.35, y + 2.74)], color, 8)
    for q in (-0.28, 0.28):
        o.barra("juegos@grande", "pintura", (s + 0.8, t + q, y + 1.5), (s + 3.3, t + q, y + 0.35), 0.05, color, 0.22)
    o.barra("juegos@grande", "pintura", (s + 0.8, t, y + 1.40), (s + 3.3, t, y + 0.25), 0.52, (0.86, 0.72, 0.20), 0.05)
    for k in range(5):
        o.barra("juegos@grande", "tablas", (s - 0.85 - 0.16 * (4 - k) / 2, t - 0.5, y + 0.25 * (k + 1)), (s - 0.85 - 0.16 * (4 - k) / 2, t + 0.5, y + 0.25 * (k + 1)), 0.07, (0.55, 0.40, 0.26))
    o.choca(s - 0.9, s + 0.9, t - 0.9, t + 0.9, y + 1.4, y - 0.2)


def columpio(o, suelo, p):
    s, t = p
    y = suelo(s, t) + ALZA
    for a in (-1.8, 1.8):
        for b in (-0.8, 0.8):
            o.barra("juegos@grande", "tablas", (s + a, t + b, y - 0.2), (s + a, t, y + 2.2), 0.10, (0.62, 0.46, 0.30))
    o.barra("juegos@grande", "tablas", (s - 1.95, t, y + 2.2), (s + 1.95, t, y + 2.2), 0.12, (0.62, 0.46, 0.30))
    for a in (-0.8, 0.8):
        for b in (-0.22, 0.22):
            o.barra("juegos@mediano", "hierro", (s + a + b, t, y + 2.2), (s + a + b, t, y + 0.5), 0.02, (0.4, 0.4, 0.4))
        o.barra("juegos@grande", "pintura", (s + a - 0.26, t, y + 0.48), (s + a + 0.26, t, y + 0.48), 0.20, (0.12, 0.12, 0.13), 0.05)


def modelo():
    o = Obra(1.1)
    suelo = planta.suelo("esports")
    manto(o, "suelos", "hormigon", zona((-49.0, 16.6), (-68.0, 16.6), (-66.0, 41.0), (-46.0, 55.2), (-44.6, 46.8), (-36.0, 41.2), (5.0, 43.6), (29.0, 44.0), (29.4, 41.8), (58.8, 41.8), (58.8, 33.8), (-46.6, 34.4)), suelo, ALZA - 0.01, CEMENTO, 3.0, 0.0)
    campo(o, suelo)
    pistas(o, suelo)
    edificios(o, suelo)
    parque(o, suelo)
    return o


# Las palmeras altas de la piscina, por su sombra, en los ejes de la foto: dónde y lo que miden.
PALMERAS = ((-34.6, 41.0, 9.5), (-28.6, 40.4, 9.0), (-24.6, 45.6, 10.0), (-13.6, 49.4, 9.5), (-7.2, 50.4, 9.0), (-3.2, 49.6, 8.5), (-54.0, 21.4, 7.5), (-60.4, 26.0, 7.0))
