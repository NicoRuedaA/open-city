"""Lo que se repite en las plazas y las casas de los pueblos de Mallorca: faroles, bancos de piedra, verjas con medallón,
macetas, suelos de losas rotas, persianas, esquinas de sillar y parras.

Visto en las fotos de la plaça Major de Montuïri; los tamaños, a ojo.
"""
import math

import numpy as np
import shapely
from shapely.geometry import MultiPoint, Polygon

from obra import Pared, arco, rect

NEGRO = (0.035, 0.04, 0.04)
DORADO = (0.85, 0.56, 0.14)
BLANCA = (0.98, 0.97, 0.95)
LOSA = (0.78, 0.64, 0.50)
BANDA = (0.86, 0.80, 0.72)


def farol(o, s, t, y, alto=3.5):
    """Farol negro de fundición."""
    o.prisma("faroles@grande", rect(s - 0.16, s + 0.16, t - 0.16, t + 0.16), y, y + 0.30, NEGRO, "hierro")
    o.torno("faroles@grande", "hierro", (s, t), [(0.13, y + 0.30), (0.08, y + 0.42), (0.075, y + 0.95), (0.10, y + 1.00), (0.05, y + 1.08), (0.04, y + alto - 0.75), (0.08, y + alto - 0.70), (0.05, y + alto - 0.62)], NEGRO, 8)
    abajo, arriba = rect(s - 0.10, s + 0.10, t - 0.10, t + 0.10), rect(s - 0.18, s + 0.18, t - 0.18, t + 0.18)
    o.tronco("faroles@grande", list(abajo.exterior.coords)[:-1], list(arriba.exterior.coords)[:-1], y + alto - 0.60, y + alto - 0.16, (0.80, 0.76, 0.62), "pintura")
    for a, b in zip(list(abajo.exterior.coords)[:-1], list(arriba.exterior.coords)[:-1]):
        o.barra("faroles@mediano", "hierro", (*a, y + alto - 0.60), (*b, y + alto - 0.16), 0.028, NEGRO)
    o.tronco("faroles@grande", list(arriba.buffer(0.04, join_style="mitre").exterior.coords)[:-1], [(s, t)] * 4, y + alto - 0.16, y + alto + 0.06, NEGRO, "hierro")
    o.choca(s - 0.14, s + 0.14, t - 0.14, t + 0.14, y + alto, y)
    o.luces.append((s, t, y + alto - 0.4, 420000))


def banco(o, s, t, y, giro=0.0, largo=2.1):
    """Banco de losa blanca sobre dos tacos. `giro`, de su largo, en grados desde `s`."""
    r = math.radians(giro)
    d, n = np.array([math.cos(r), math.sin(r)]), np.array([-math.sin(r), math.cos(r)])

    def taco(a, b, w, y0, y1, color):
        c = np.array([s, t])
        o.prisma("bancos@grande", Polygon([c + d * a - n * w, c + d * b - n * w, c + d * b + n * w, c + d * a + n * w]), y0, y1, color, "hormigon", base=y0 > y + 0.1)

    taco(-largo / 2, largo / 2, 0.24, y + 0.36, y + 0.47, BLANCA)
    for k in (-1, 1):
        taco(k * largo * 0.30 - 0.16, k * largo * 0.30 + 0.16, 0.19, y, y + 0.36, np.array(BLANCA) * 0.88)
    o.choca(s - largo / 2, s + largo / 2, t - 0.24, t + 0.24, y + 0.47, y, -giro)


def persiana(w, u, y0, y1, ancho, color, sale=0.02, hojas=2, marco=None, hondo=0.20):
    """Persiana mallorquina cerrada: hojas de lamas por fuera del hueco. `marco`, el color del cerco de piedra."""
    forma = arco(u, y0, y1, ancho, "recto")
    if marco is not None:
        w.aro("sillares@grande", forma, 0.17, 0.035, marco)
    for k in range(hojas):
        a, b = u - ancho / 2 + ancho * k / hojas + 0.01, u - ancho / 2 + ancho * (k + 1) / hojas - 0.01
        w.bloque("postigos@grande", a, b, y0, y1, sale + 0.045, color, "pintura", desde=-hondo)
        for y in np.arange(y0 + 0.10, y1 - 0.12, 0.085):
            q = [w.p(a + 0.07, y, sale + 0.075), w.p(b - 0.07, y, sale + 0.075), w.p(b - 0.07, y + 0.075, sale + 0.049), w.p(a + 0.07, y + 0.075, sale + 0.049)]
            w.o.cara("lamas@menudo", "pintura", q, (*w.n, 0.3), np.array(color) * 1.08)
    return {"forma": forma, "hondo": hondo}


def cadenas(w, y0, y1, color, lados=(-1, 1), alto=0.40):
    """Los sillares de las esquinas, uno largo y uno corto."""
    for lado in lados:
        x = lado * w.largo / 2
        for k in range(int((y1 - y0) / alto)):
            largo = 0.78 if k % 2 else 0.46
            w.bloque("sillares@grande", *sorted((x, x - lado * largo)), y0 + k * alto + 0.008, y0 + (k + 1) * alto, 0.03, np.array(color) * (0.94 + 0.12 * ((k * 7) % 5) / 5))


def farol_de_pared(w, u, y):
    """Farol de brazo."""
    o, c = w.o, np.array(w.p(u, 0, 0.48))[:2]
    o.barra("faroles@mediano", "hierro", w.p(u, y, 0), w.p(u, y + 0.10, 0.48), 0.035, NEGRO)
    caja = lambda r: [(c[0] - r, c[1] - r), (c[0] + r, c[1] - r), (c[0] + r, c[1] + r), (c[0] - r, c[1] + r)]  # noqa: E731
    o.tronco("faroles@grande", caja(0.09), caja(0.17), y + 0.12, y + 0.52, (0.80, 0.76, 0.62), "pintura")
    for a, b in zip(caja(0.09), caja(0.17)):
        o.barra("faroles@mediano", "hierro", (*a, y + 0.12), (*b, y + 0.52), 0.022, NEGRO)
    o.tronco("faroles@grande", caja(0.21), caja(0.02), y + 0.52, y + 0.74, NEGRO, "hierro")
    o.luces.append((*w.p(u, 0, 0.75)[:2], y + 0.2, 260000))


def verja(o, a, b, y, alto=1.02, tramo=2.4, medallas=True, que="verjas"):
    """Verja de hierro de barrotes, con un medallón dorado en medio de cada tramo."""
    w = Pared(o, a, b)
    n = max(1, round(w.largo / tramo))
    for k in range(n + 1):
        u = -w.largo / 2 + w.largo * k / n
        o.barra(f"{que}@grande", "hierro", w.p(u, y, 0), w.p(u, y + alto + 0.10, 0), 0.06, NEGRO)
    for h, g in ((alto, 0.05), (alto - 0.16, 0.025), (0.10, 0.035)):
        o.barra(f"{que}@grande", "hierro", w.p(-w.largo / 2, y + h, 0), w.p(w.largo / 2, y + h, 0), g, NEGRO)
    for k in range(n):
        u0, u1 = -w.largo / 2 + w.largo * k / n, -w.largo / 2 + w.largo * (k + 1) / n
        c = (u0 + u1) / 2
        for u in np.arange(u0 + 0.12, u1 - 0.06, 0.125):
            if not medallas or abs(u - c) > 0.24:
                o.barra(f"{que}@mediano", "hierro", w.p(u, y + 0.10, 0), w.p(u, y + alto, 0), 0.018, NEGRO)
        if medallas:
            for lado in (1, -1):
                m = Pared(o, a, b) if lado > 0 else Pared(o, b, a)
                e = c * lado
                m.placa(f"{que}@mediano", "hierro", shapely.box(e - 0.22, y + 0.10, e + 0.22, y + alto), 0.0, 0.012, NEGRO)
                m.placa(f"{que}@mediano", "pintura", shapely.Point(e, y + 0.52).buffer(0.15, quad_segs=3), 0.012, 0.024, DORADO)
    s, t = w.medio
    giro = math.degrees(math.atan2(w.d[1], w.d[0]))
    o.choca(s - w.largo / 2, s + w.largo / 2, t - 0.05, t + 0.05, y + alto, y - 0.2, -giro)


def cica(o, s, t, y, alto=1.0, que="macetas"):
    """Tiesto negro con una cica."""
    o.torno(f"{que}@grande", "pintura", (s, t), [(0.20, y), (0.27, y + 0.36), (0.29, y + 0.38), (0.24, y + 0.38), (0.0, y + 0.34)], (0.05, 0.05, 0.055), 10)
    for k in range(20):
        q, sube = k * 2.399, (0.30 + 0.40 * ((k * 37) % 20) / 20) * alto
        d = np.array([math.cos(q), math.sin(q)])
        p = [np.array([s, t, y + 0.40]), np.array([s + d[0] * 0.30, t + d[1] * 0.30, y + 0.46 + sube]), np.array([s + d[0] * 0.62, t + d[1] * 0.62, y + 0.34 + sube * 0.85])]
        n = np.array([-d[1], d[0], 0]) * 0.055
        for a, b in zip(p[:-1], p[1:]):
            for lado in (1, -1):
                o.cara(f"{que}@mediano", "follaje", [a - n, a + n, b + n * 0.7, b - n * 0.7], (0, 0, lado), (0.13, 0.22, 0.08))
    o.choca(s - 0.26, s + 0.26, t - 0.26, t + 0.26, y + 0.9, y)


def losas_rotas(o, que, zona, y, bandas=(), lado=0.52, junta=0.014, semilla=7, color=LOSA):
    """Suelo de losas de forma irregular, con franjas rectas de losa clara (`bandas`, polígonos) y la junta oscura."""
    azar = np.random.default_rng(semilla)
    s0, t0, s1, t1 = zona.bounds
    o.tapa(que, "hormigon", zona, y - 0.010, (0.44, 0.38, 0.31))
    franjas = shapely.union_all(list(bandas)).intersection(zona) if bandas else Polygon()
    for b in bandas:
        # Cada franja, en losas de algo más de un metro.
        v = np.array(shapely.minimum_rotated_rectangle(b).exterior.coords)
        i = 0 if np.hypot(*(v[1] - v[0])) > np.hypot(*(v[2] - v[1])) else 1
        d, largo = v[i + 1] - v[i], np.hypot(*(v[i + 1] - v[i]))
        ancho = v[(i + 2) % 4] - v[i + 1]
        n = max(1, round(largo / 1.15))
        for k in range(n):
            p, q = v[i] + d * k / n, v[i] + d * (k + 1) / n
            trozo = Polygon([p, q, q + ancho, p + ancho]).buffer(-junta / 3, join_style="mitre").intersection(zona)
            for g in shapely.get_parts(trozo):
                if g.geom_type == "Polygon" and g.area > 0.02:
                    o.tapa(que, "hormigon", g, y + 0.003, np.array(BANDA) * azar.uniform(0.88, 1.06))
    a, b = np.meshgrid(np.arange(s0 - 1, s1 + 1, lado), np.arange(t0 - 1, t1 + 1, lado))
    p = np.c_[a.ravel(), b.ravel()] + azar.uniform(-0.40, 0.40, (a.size, 2)) * lado
    resto = zona.difference(franjas.buffer(junta / 2, join_style="mitre")) if not franjas.is_empty else zona
    shapely.prepare(resto)
    for c in shapely.get_parts(shapely.voronoi_polygons(MultiPoint(p))):
        if not resto.intersects(c):
            continue
        g = c.buffer(-junta, join_style="mitre").intersection(resto)
        for h in shapely.get_parts(g):
            if h.geom_type == "Polygon" and h.area > 0.015:
                k = azar.uniform(0.80, 1.10)
                tono = np.array(color) * k * (1.0, azar.uniform(0.95, 1.03), azar.uniform(0.90, 1.06))
                o.tapa(que, "hormigon", shapely.simplify(h, 0.01), y + azar.uniform(-0.003, 0.004), tono)


def guirnalda(o, a, b, comba=0.9, n=14):
    """Cable con bombillas de `a` a `b`."""
    a, b = np.array(a, float), np.array(b, float)
    p = [a + (b - a) * f - (0, 0, comba * 4 * f * (1 - f)) for f in np.linspace(0, 1, n + 1)]
    for q, r in zip(p[:-1], p[1:]):
        o.barra("guirnaldas@grande", "hierro", q, r, 0.012, NEGRO)
    for q in p[1:-1:2]:
        o.torno("guirnaldas@mediano", "pintura", q[:2], [(0.0, q[2] - 0.13), (0.03, q[2] - 0.10), (0.028, q[2] - 0.065), (0.014, q[2] - 0.035), (0.0, q[2])], (0.90, 0.88, 0.80), 6)


def hojas(o, que, puntos, n, radio, lado, color=(0.13, 0.20, 0.055)):
    """`n` hojas sueltas alrededor de unos puntos (s, t, y): parras, hiedras y enredaderas."""
    puntos = np.asarray(puntos, float)
    g = np.random.default_rng(int(abs(puntos[0] @ (71, 13, 5)) * 10) % 2**31)
    c = puntos[g.integers(len(puntos), size=n)] + g.normal(size=(n, 3)) * np.asarray(radio)
    u = g.normal(size=(n, 3)) * (1, 1, 0.35)
    u /= np.linalg.norm(u, axis=1)[:, None]
    v = np.cross(u, g.normal(size=(n, 3)) * (0.4, 0.4, 0.2) + (0, 0, 1))
    v /= np.linalg.norm(v, axis=1)[:, None]
    m = (lado * (0.6 + 0.8 * g.random(n)))[:, None] / 2
    p = np.stack([c - u * m, c - v * m * 0.9, c + u * m, c + v * m * 0.9], 1)[:, :, [0, 2, 1]].reshape(-1, 3)
    nor = np.repeat(np.cross(v, u)[:, [0, 2, 1]] * 0.5 + (0, 1, 0) + g.normal(size=(n, 3)) * 0.35, 4, 0)
    nor /= np.linalg.norm(nor, axis=1)[:, None]
    tono = np.repeat(np.array(color) * (0.6 + 0.8 * g.random(n))[:, None] + np.array([0.05, 0.02, 0.0]) * g.random(n)[:, None], 4, 0)
    k = np.arange(n)[:, None] * 4
    una = np.concatenate([k + [0, 1, 2], k + [0, 2, 3]])
    o.e.mesh(que, "follaje").add(p, nor, (0, 0), tono, np.concatenate([una, una[:, ::-1]]).ravel())


def parra(o, a, b, suelo, alto=2.9, vuelo=(0.0, 1.5), hoja=520):
    """Una parra sobre alambres delante de una fachada, de `a` a `b` (s, t). `vuelo`, lo que se separa de ella."""
    a, b, f = np.array(a, float), np.array(b, float), np.array(vuelo, float)
    tronco = (0.23, 0.17, 0.12)
    for p in (a, b):
        q, y = p + f, suelo(*(p + f))
        for i, (x0, x1) in enumerate(((0, 0.09), (0.09, -0.03), (-0.03, 0.05), (0.05, 0.0))):
            o.barra("parra", "tablas", (q[0] + x0, q[1], y + i * alto / 4 - 0.1), (q[0] + x1, q[1], y + (i + 1) * alto / 4 - 0.1), 0.085 - 0.010 * i, tronco)
        o.barra("parra@mediano", "hierro", (*q, y + alto - 0.1), (*p, y + alto), 0.03, NEGRO)
    y = (suelo(*a) + suelo(*b)) / 2 + alto - 0.1
    for k in (0.35, 0.7, 1.0):
        o.barra("parra@mediano", "tablas", (*(a + f * k), y), (*(b + f * k), y), 0.045, tronco)
    puntos = [(*(a + (b - a) * u + f * v), y + 0.05) for u in np.linspace(0, 1, 24) for v in (0.2, 0.5, 0.8, 1.0)]
    hojas(o, "parra", puntos, hoja, (0.16, 0.16, 0.10), 0.17)
