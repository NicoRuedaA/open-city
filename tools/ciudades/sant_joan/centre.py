"""El Centre Catòlic, en la plaza de los árboles.

Medido: la planta (Catastro) y, cuadrando con ella una foto hecha desde la plaza, los huecos, las molduras, el balcón, el
torreón y la figura. A ojo: la fachada del norte, los tejados y el toldo.

`s` va de norte (-10) a sur (11); `t`, del patio a la plaza: la fachada está en 0.
"""
import numpy as np
import shapely
from shapely.geometry import Polygon

from figura import figura
from obra import CIMIENTO, Obra, Pared, arco, huecos_regulares, paredes, rect

MARES = (1.00, 0.95, 0.84)
SILLAR = (1.00, 0.98, 0.91)
VIEJA = (0.78, 0.73, 0.64)
REVOCO = (0.94, 0.80, 0.62)
VERDE = (0.20, 0.44, 0.35)
CORNISA = 9.0


def modelo():
    o = Obra(1.1)
    fachada(o)
    cuerpo(o)
    torreon(o)
    terraza(o)
    o.choca(-10.2, 10.8, -14.1, 0.0, 10.0, -2)
    return o


def persianas(w, u, y0, y1, ancho):
    """Dos hojas cerradas de lamas verdes."""
    f = arco(u, y0, y1, ancho, "recto")
    w.panel("carpinteria", "pintura", f, -0.22, np.array(VERDE) * 0.7)
    for k in (-1, 1):
        a, b = sorted((u + k * 0.015, u + k * (ancho / 2 - 0.03)))
        for x0, x1, z0, z1 in ((a, a + 0.07, y0, y1), (b - 0.07, b, y0, y1), (a, b, y0, y0 + 0.12), (a, b, y1 - 0.08, y1), (a, b, (y0 + y1) / 2 - 0.05, (y0 + y1) / 2 + 0.05)):
            w.bloque("postigos@grande", x0, x1, z0, z1, -0.14, VERDE, "pintura", desde=-0.22)
        for y in np.arange(y0 + 0.14, y1 - 0.12, 0.075):
            l = [w.p(a + 0.06, y, -0.145), w.p(b - 0.06, y, -0.145), w.p(b - 0.06, y + 0.068, -0.19), w.p(a + 0.06, y + 0.068, -0.19)]
            w.o.cara("lamas@mediano", "pintura", l, (*w.n, 0.3), np.array(VERDE) * 1.15)
    return {"forma": f, "hondo": 0.25, "color_jamba": SILLAR, "jamba": "piedra_mares"}


def fachada(o):
    w = Pared(o, (-10.14, -0.13), (10.84, -0.13), (0, -5))
    k = 1 if w.d[0] > 0 else -1
    u = lambda s: w.de(s, -0.13)  # noqa: E731
    h = w.largo / 2
    bajo, alto = [], []
    # Planta baja: el bar, dos puertas, una persiana y la cochera.
    bar = arco(u(-6.9), 0.0, 2.95, 2.45, "rebajado")
    w.panel("puertas", "vidrio", bar, -0.35, (0.10, 0.11, 0.12))
    for x in (-1.2, -0.4, 0.4, 1.2):
        w.bloque("carpinteria@grande", u(-6.9) + x - 0.04, u(-6.9) + x + 0.04, 0, 2.6, -0.28, (0.22, 0.14, 0.09), "pintura", desde=-0.35)
    w.bloque("carpinteria@grande", u(-6.9) - 1.22, u(-6.9) + 1.22, 2.15, 2.27, -0.27, (0.22, 0.14, 0.09), "pintura", desde=-0.35)
    bajo.append({"forma": bar, "hondo": 0.4})
    bajo.append(w.puerta(u(-2.97), 0, 2.45, 1.15, "recto", 0.3, (0.17, 0.13, 0.11), clavos=False))
    bajo.append(persianas(w, u(0.87), 0.05, 2.45, 1.55))
    bajo.append(persianas(w, u(4.65), 0.05, 2.75, 1.05))
    coch = arco(u(8.48), 0.0, 2.95, 2.6, "rebajado")
    w.panel("puertas", "tablas", coch, -0.3, (0.24, 0.50, 0.40))
    for x in np.arange(-1.25, 1.3, 0.19):
        w.placa("puertas@mediano", "tablas", shapely.box(u(8.48) + x - 0.008, 0, u(8.48) + x + 0.008, 3).intersection(Polygon(coch)), -0.3, -0.285, (0.12, 0.26, 0.20))
    w.bloque("puertas@mediano", u(8.48) - 0.03, u(8.48) + 0.03, 0, 2.93, -0.25, (0.17, 0.38, 0.30), "tablas", desde=-0.3)
    bajo.append({"forma": coch, "hondo": 0.35})
    for f, a in ((bar, 0.30), (coch, 0.30), (bajo[3]["forma"], 0.22)):
        w.aro("bajos", f, a, 0.05, SILLAR)
    # Planta noble: pilastras, ventanas con su frontón, y el balcón delante de las tres de en medio.
    ventanas = [(-6.75, 4.65, 1.75, "curvo"), (-3.12, 4.0, 1.12, "punta"), (0.6, 4.0, 1.35, "curvo"), (4.3, 4.0, 1.08, "punta"), (8.1, 4.65, 1.62, "curvo")]
    for s, y0, ancho, corona in ventanas:
        c = u(s)
        if y0 > 4.5:
            for q in (-1, 1):
                alto.append(persianas(w, c + q * (ancho / 4 + 0.09), y0, 7.0, ancho / 2 - 0.16))
            w.bloque("ventanas_marco", c - ancho / 2 - 0.35, c + ancho / 2 + 0.35, y0 - 0.22, y0, 0.12, SILLAR)
        else:
            alto.append(persianas(w, c, y0, 7.0, ancho))
        m = ancho / 2
        for q in (-1, 1):
            w.bloque("ventanas_marco", *sorted((c + q * (m + 0.02), c + q * (m + 0.24))), y0, 7.12, 0.07, SILLAR)
        w.bloque("ventanas_marco", c - m - 0.24, c + m + 0.24, 7.02, 7.30, 0.07, SILLAR)
        w.bloque("ventanas_marco", c - m - 0.42, c + m + 0.42, 7.30, 7.42, 0.24, SILLAR)
        if corona == "punta":
            g = Polygon([(c - m - 0.42, 7.42), (c + m + 0.42, 7.42), (c, 7.85)])
        else:
            l = [(c + q * (m + 0.42), 7.42) for q in (1, -1)]
            g = Polygon([*l, *[(c + (m + 0.42) * x, 7.44 + 0.40 * (1 - x * x) ** 0.5) for x in np.linspace(-0.98, 0.98, 11)]]).buffer(0)
        w.placa("ventanas_marco", "piedra_mares", g, 0, 0.08, MARES)
        borde = g.difference(g.buffer(-0.10, join_style="mitre"))
        if corona != "punta":
            borde = borde.difference(shapely.box(c - 0.22, 7.6, c + 0.22, 8.2))
        w.placa("ventanas_marco", "piedra_mares", borde, 0.08, 0.24, SILLAR)
    w.muro("bajos", CIMIENTO - 1.5, 3.45, bajo, MARES)
    w.muro("noble", 3.45, CORNISA, alto, REVOCO, "revoco")
    for y in np.arange(0.35, 3.3, 0.42):
        # El almohadillado: las juntas de las hiladas.
        juntas = shapely.box(-h, y, h, y + 0.03).difference(shapely.union_all([Polygon(b["forma"]).buffer(0.3) for b in bajo]))
        w.panel("bajos@grande", "piedra_mares", juntas, 0.004, (0.55, 0.50, 0.42))
    for q in (-1, 1):
        w.bloque("noble", *sorted((q * h, q * (h - 0.45))), CIMIENTO, 3.5, 0.05, SILLAR)
    for s in (-9.7, -4.9, -1.6, 2.7, 5.9, 10.3):
        c = u(s)
        w.bloque("noble", c - 0.30, c + 0.30, 3.55, 8.0, 0.09, SILLAR)
        w.bloque("noble", c - 0.36, c + 0.36, 3.55, 3.95, 0.13, SILLAR)
        w.bloque("noble", c - 0.36, c + 0.36, 7.78, 7.88, 0.15, SILLAR)
        w.bloque("noble", c - 0.40, c + 0.40, 7.98, 8.10, 0.19, SILLAR)
        for x in np.arange(-0.24, 0.27, 0.12):
            w.bloque("noble@mediano", c + x - 0.03, c + x + 0.03, 7.6, 7.78, 0.13, SILLAR)
    w.bloque("noble", -h - 0.12, h + 0.12, 3.40, 3.56, 0.16, SILLAR)
    w.bloque("noble", -h - 0.06, h + 0.06, 8.10, 8.32, 0.12, SILLAR)
    for y0, y1, sale, c in ((8.55, 8.63, 0.16, SILLAR), (8.76, 8.86, 0.34, SILLAR), (8.86, 9.02, 0.50, VIEJA)):
        w.bloque("noble", -h - sale, h + sale, y0, y1, sale, c)
    for x in np.arange(-h, h, 0.27):
        w.bloque("noble@mediano", x, x + 0.13, 8.63, 8.76, 0.28, SILLAR)
    # El pretil de balaustres, con el rótulo de piedra debajo del torreón.
    for a, b in ((-10.14, -2.55), (3.0, 10.84)):
        p = Pared(o, (a, -0.13), (b, -0.13), (0, -5))
        p.balaustrada(CORNISA, 1.15, 0.36, 0.02, 0.30, SILLAR, 3.6)
    w.bloque("noble", *sorted((u(-2.55), u(3.0))), CORNISA, 10.15, 0.10, SILLAR, desde=-0.3)
    # El rótulo, labrado en la piedra.
    x = u(-1.7)
    for palabra in ("CENTRE", "CATOLIC"):
        for letra in palabra:
            w.placa("letras@mediano", "piedra_mares", letra_de(letra, x, 9.35, 0.24 * k, 0.42), 0.10, 0.15, (0.80, 0.74, 0.62))
            x += 0.30 * k
        x += 0.25 * k
    balcon(o, w, u)


TRAZOS = {"C": [((1, 1), (0, 1), (0, 0), (1, 0))], "E": [((1, 1), (0, 1), (0, 0), (1, 0)), ((0, 0.5), (0.8, 0.5))], "N": [((0, 0), (0, 1), (1, 0), (1, 1))], "T": [((0, 1), (1, 1)), ((0.5, 1), (0.5, 0))], "R": [((0, 0), (0, 1), (1, 1), (1, 0.5), (0, 0.5)), ((0.4, 0.5), (1, 0))], "A": [((0, 0), (0.5, 1), (1, 0)), ((0.2, 0.4), (0.8, 0.4))], "O": [((0, 0), (0, 1), (1, 1), (1, 0), (0, 0))], "L": [((0, 1), (0, 0), (1, 0))], "I": [((0.5, 0), (0.5, 1))]}


def letra_de(c, x, y, ancho, alto):
    return shapely.union_all([shapely.LineString([(x + p * ancho, y + q * alto) for p, q in t]).buffer(0.03, cap_style="square", join_style="mitre") for t in TRAZOS[c]])


def balcon(o, w, u):
    a, b = -5.3, 7.15
    y = 3.92
    o.prisma("balcon", rect(a, b, -0.13, 1.0), y - 0.16, y, SILLAR, base=True)
    o.prisma("balcon", rect(a + 0.1, b - 0.1, -0.13, 0.88), y - 0.28, y - 0.16, VIEJA, base=True)
    for s in (-4.9, -1.5, 2.8, 6.0):
        c = u(s)
        for sale, y0, y1 in ((0.85, y - 0.42, y - 0.28), (0.60, y - 0.62, y - 0.42), (0.30, y - 0.85, y - 0.62)):
            w.bloque("balcon", c - 0.17, c + 0.17, y0, y1, sale, SILLAR)
            o.tapa("balcon", "piedra_mares", rect(s - 0.17, s + 0.17, -0.13, -0.13 + sale), y0, VIEJA, abajo=True)
    Pared(o, (a, 0.95), (b, 0.95), (0, -5)).balaustrada(y, 1.05, 0.34, 0, 0.24, SILLAR, 4.1)
    for s, d in ((a + 0.02, 5), (b - 0.02, -5)):
        Pared(o, (s, -0.13), (s, 0.95), (s + d, 0)).balaustrada(y, 1.05, 0.34, 0, 0.24, SILLAR, 1.1)


def cuerpo(o):
    planta = Polygon([(-10.14, -0.14), (10.84, -0.14), (9.75, -6.32), (8.39, -14.15), (-10.22, -13.95)])
    for w in paredes(o, planta):
        if w.n[1] > 0.7:
            continue
        huecos = []
        if w.n[0] < -0.7:
            huecos = huecos_regulares(w, [(4.6, 6.6, 1.0), (1.2, 2.6, 0.9)], 3.4, 1.6, VERDE)
        elif w.n[1] < -0.7:
            huecos = huecos_regulares(w, [(4.6, 6.2, 0.95)], 4.2, 1.8, VERDE)
        w.muro("cuerpo", CIMIENTO - 1.5, CORNISA, huecos, REVOCO, "revoco")
        w.bloque("cuerpo", -w.largo / 2, w.largo / 2, CORNISA - 0.2, CORNISA, 0.15, SILLAR)
    o.tapa("cuerpo", "revoco", planta, CORNISA - 0.05, (0.75, 0.68, 0.58))
    q = [(-10.3, -3.9), (10.2, -3.9), (8.6, -14.3), (-10.35, -14.1)]
    o.dos_aguas_de("tejado", q, CORNISA + 0.1, CORNISA + 1.5, color_testero=REVOCO, testero="revoco")


def torreon(o):
    t0, t1, s0, s1 = -3.7, -0.12, -2.05, 2.5
    base, fin = CORNISA, 12.55
    for w in paredes(o, rect(s0, s1, t0, t1)):
        h = w.largo / 2
        ancho = 1.05 if abs(w.n[1]) > 0.7 else 0.8
        f = arco(0, 10.3, 12.1, ancho, "medio")
        w.panel("ventanas", "vidrio", f, -0.3, (0.10, 0.17, 0.30))
        g = Polygon(f)
        cruz = shapely.union_all([shapely.box(x - 0.03, 10, x + 0.03, 13) for x in (-0.26, 0, 0.26)] + [shapely.box(-1, y - 0.03, 1, y + 0.03) for y in (10.75, 11.2, 11.6)] + [g.difference(g.buffer(-0.07))]).intersection(g)
        w.placa("carpinteria@mediano", "pintura", cruz, -0.3, -0.24, (0.30, 0.22, 0.16))
        w.muro("torreon", base, fin, [{"forma": f, "hondo": 0.35}], MARES)
        w.aro("torreon", f, 0.22, 0.09, SILLAR, pie=11.45)
        w.bloque("torreon", -ancho / 2 - 0.3, ancho / 2 + 0.3, 11.38, 11.48, 0.13, SILLAR)
        for q in (-1, 1):
            w.bloque("torreon", *sorted((q * h, q * (h - 0.42))), base, fin, 0.08, SILLAR)
            w.bloque("torreon", *sorted((q * (h + 0.06), q * (h - 0.48))), 12.2, 12.42, 0.15, SILLAR)
    y = o.cornisa("torreon", rect(s0, s1, t0, t1), fin, [(0.12, 0.10), (0.10, 0.22), (0.14, 0.38)], VIEJA)
    # Los pilarcillos, las guirnaldas y el pedestal de la figura.
    for s in (s0 + 0.35, s1 - 0.35):
        for t in (t0 + 0.35, t1 - 0.25):
            o.prisma("torreon", rect(s - 0.2, s + 0.2, t - 0.2, t + 0.2), y, y + 0.55, SILLAR)
            o.torno("remates@grande", "piedra_mares", (s, t), [(0.24, y + 0.55), (0.24, y + 0.63), (0.10, y + 0.68), (0.20, y + 0.82), (0.0, y + 0.92)], VIEJA, 8)
    m = ((s0 + s1) / 2, -1.0)
    w = Pared(o, (s0 + 0.5, t1 - 0.2), (s1 - 0.5, t1 - 0.2), (0, -5))
    perfil = [(-w.largo / 2, y), (w.largo / 2, y), (w.largo / 2, y + 0.42), (0.75, y + 0.35), (0.42, y + 0.80), (-0.42, y + 0.80), (-0.75, y + 0.35), (-w.largo / 2, y + 0.42)]
    w.placa("torreon", "piedra_mares", Polygon(perfil), -0.25, 0, MARES)
    w.placa("torreon", "piedra_mares", shapely.Point(0, y + 0.42).buffer(0.30, quad_segs=5), 0, 0.10, SILLAR)
    ocho = lambda r: [(m[0] - r, m[1] - r), (m[0] + r, m[1] - r), (m[0] + r, m[1] + r), (m[0] - r, m[1] + r)]  # noqa: E731
    o.prisma("torreon", ocho(0.62), y, y + 0.5, SILLAR)
    o.tronco("torreon", ocho(0.55), ocho(0.44), y + 0.5, y + 1.15, MARES)
    y = o.cornisa("torreon", ocho(0.44), y + 1.15, [(0.08, 0.08), (0.10, 0.20)], VIEJA)
    figura(o, m, y, 2.25, (0.74, 0.70, 0.62), brazo=(-0.95, 0.3))
    mano = np.array([m[0], m[1], y + 1.36 * 1.25]) + np.array([-0.95, 0.3, 0]) * 0.54 * 1.25 + np.array([-0.06, 0.02, 0.62])
    o.barra("figura@grande", "hierro", mano - (0, 0, 0.15), mano + (0, 0, 1.0), 0.05, (0.2, 0.19, 0.18))
    o.barra("figura@grande", "hierro", mano + (-0.24, 0, 0.72), mano + (0.24, 0, 0.72), 0.05, (0.2, 0.19, 0.18))


def terraza(o):
    """El toldo claro del bar, sobre dos postes, y el de rayas de la puerta."""
    a, b, t = -4.9, 2.2, 3.1
    crema = (0.86, 0.82, 0.72)
    o.cara("toldo", "pintura", [(a, -0.05, 2.95), (b, -0.05, 2.95), (b, t, 2.35), (a, t, 2.35)], (0, 0.2, 1), crema)
    o.cara("toldo", "pintura", [(a, -0.05, 2.93), (b, -0.05, 2.93), (b, t, 2.33), (a, t, 2.33)], (0, -0.2, -1), np.array(crema) * 0.8)
    for n in (1, -1):
        o.cara("toldo", "pintura", [(a, t + 0.01 * n, 2.35), (b, t + 0.01 * n, 2.35), (b, t + 0.01 * n, 2.05), (a, t + 0.01 * n, 2.05)], (0, n, 0), crema)
    for s in (a + 0.1, b - 0.1):
        o.barra("toldo", "pintura", (s, t - 0.1, 0.0), (s, t - 0.1, 2.35), 0.08, (0.85, 0.85, 0.82))
        o.barra("toldo@grande", "pintura", (s, 0, 2.85), (s, t - 0.1, 2.28), 0.05, (0.85, 0.85, 0.82))
        o.choca(s - 0.06, s + 0.06, t - 0.16, t - 0.04, 2.3)
    w = Pared(o, (-9.2, -0.13), (-5.35, -0.13), (0, -5))
    n = 16
    for i in range(n):
        x0, x1 = -w.largo / 2 + w.largo * i / n, -w.largo / 2 + w.largo * (i + 1) / n
        c = (0.10, 0.27, 0.22) if i % 2 else (0.72, 0.78, 0.70)
        for cara in (1, -1):
            o.cara("toldo@grande", "pintura", [w.p(x0, 3.30, 0.02), w.p(x1, 3.30, 0.02), w.p(x1, 2.98, 0.85), w.p(x0, 2.98, 0.85)], (*(w.n * 0.3 * cara), cara), c)
            o.cara("toldo@grande", "pintura", [w.p(x0, 2.98, 0.85), w.p(x1, 2.98, 0.85), w.p(x1, 2.78, 0.85), w.p(x0, 2.78, 0.85)], (*(w.n * cara), 0), c)
