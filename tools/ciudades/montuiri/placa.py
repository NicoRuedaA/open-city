"""Las cuatro casas de la plaça Major que miran a la iglesia: los números 2, 4, 6 y 7.

Medido: las plantas (Catastro). Visto en una foto hecha desde la escalinata de la rectoría: la 2, la 4 y la 6 enteras y
el primer eje de la 7; las alturas, de compararlas en ella con el ancho de cada fachada. A ojo: el resto de la 7, los
patios y lo que da al callejón.

Va en los ejes de la iglesia (`esglesia.py`) y con su altura 0. Las fachadas miran hacia `-t`.
"""
import numpy as np
import shapely
from shapely.geometry import Point

from calle import persiana
from esglesia import CERO
from obra import VIDRIO, Obra, Pared, arco, casa, rect
from planta import relieve, sitio

VERDE = (0.03, 0.20, 0.10)
PARDO = (0.17, 0.075, 0.045)
HIERRO = (0.045, 0.045, 0.05)
GRIS = (0.72, 0.70, 0.66)
HONDO = -9.0


def calle(s):
    """La calle delante de las casas."""
    return -2.46 if s < -24 else -2.45 + (s + 24) * 0.0153


def balcon(w, u0, u1, y, sale, alto=1.0, losa=(0.90, 0.88, 0.85), canto=0.13):
    """Balcón de losa y barrotes."""
    o = w.o
    w.bloque("balcones", u0, u1, y - canto, y, sale, losa, "hormigon")
    e, h = 0.04, y + alto
    for a, b in ((w.p(u0 + e, 0, 0.0), w.p(u0 + e, 0, sale - e)), (w.p(u0 + e, 0, sale - e), w.p(u1 - e, 0, sale - e)), (w.p(u1 - e, 0, sale - e), w.p(u1 - e, 0, 0.0))):
        a, b = np.array(a)[:2], np.array(b)[:2]
        for v, g in ((h, 0.045), (y + 0.08, 0.03)):
            o.barra("rejas@grande", "hierro", (*a, v), (*b, v), g, HIERRO)
        n = max(2, round(np.hypot(*(b - a)) / 0.12))
        for k in range(1, n):
            p = a + (b - a) * k / n
            o.barra("rejas@mediano", "hierro", (*p, y + 0.08), (*p, h), 0.016, HIERRO)


def alero_de_madera(o, s0, s1, t, y, vuelo=0.95, paso=0.85, que="aleros"):
    """Alero hondo de tablas sobre canes."""
    o.tapa(que, "tablas", rect(s0, s1, t - vuelo, t + 0.05), y, (0.26, 0.17, 0.11), abajo=True)
    for s in np.linspace(s0 + 0.12, s1 - 0.12, max(2, round((s1 - s0) / paso) + 1)):
        o.prisma(f"{que}@mediano", rect(s - 0.06, s + 0.06, t - vuelo * 0.86, t), y - 0.17, y, (0.20, 0.13, 0.085), "tablas", tapa=False, base=True)


def tejado(o, s0, s1, t0, t1, alero, cumbre, color, vuelo=0.35):
    o.dos_aguas("tejado", s0, s1, t0, t1, alero, cumbre, vuelo=vuelo, testero="revoco", color_testero=color)


def frente(o, s0, s1, t):
    w = Pared(o, (s0, t), (s1, t), ((s0 + s1) / 2, t + 5))
    # Desde el canto de levante, que en la foto es el izquierdo.
    return w, lambda m: w.de(s1 - m, t)


def numero_2(o):
    """La ocre de la esquina, con persianas verdes y un balcón corrido. Su costado baja con el callejón."""
    s0, s1, t, y = -21.05, -13.55, 19.40, calle(-17)
    color, alero = (0.82, 0.68, 0.52), y + 8.6
    w, u = frente(o, s0, s1, t)
    h = [persiana(w, u(2.3), y + 0.05, y + 2.65, 1.25, VERDE), persiana(w, u(5.75), y + 0.05, y + 2.65, 1.25, VERDE)]
    h += [persiana(w, u(m), y + 3.18, y + 5.78, 1.30, VERDE) for m in (2.3, 5.75)]
    h += [persiana(w, u(m), y + 6.62, y + 7.62, 1.15, VERDE) for m in (2.3, 5.75)]
    w.bloque("rotulos@grande", u(4.02) - 0.5, u(4.02) + 0.5, y + 1.2, y + 2.4, 0.05, (0.06, 0.07, 0.08), "pintura")
    w.muro("cuerpo", HONDO, alero, h, color, "revoco")
    w.bloque("cuerpo", -w.largo / 2, w.largo / 2, HONDO, y + 0.75, 0.03, GRIS, "hormigon")
    balcon(w, u(7.3), u(0.25), y + 3.12, 0.62, 0.95)
    for a, b, c in ((8.18, 8.32, 0.08), (8.32, 8.48, 0.18), (8.48, 8.62, 0.30)):
        w.bloque("cuerpo", -w.largo / 2, w.largo / 2, y + a, y + b, c, (0.86, 0.68, 0.48), "revoco")
    # El costado: mampostería con las esquinas de sillar, dos ventanas tapiadas y una con reja.
    v = Pared(o, (s1, t), (s1, 34.8), (-17, 27))
    q = lambda p: v.de(s1, p)  # noqa: E731
    v.muro("cuerpo", HONDO, alero, [v.ventana(q(24.0), y + 3.6, y + 4.9, 0.95, 0.25, VERDE, abiertos=False), v.ventana(q(31.0), y + 3.6, y + 4.8, 0.9, 0.25)], (0.98, 0.95, 0.92), "piedra_tosca")
    for m, a in ((27.4, y + 3.7), (24.0, y + 0.4)):
        v.bloque("cuerpo", q(m) - 0.5, q(m) + 0.5, a, a + 1.25, 0.03, (0.88, 0.85, 0.82))
        v.aro("cuerpo", arco(q(m), a, a + 1.25, 1.0, "recto"), 0.18, 0.05, (0.90, 0.88, 0.86))
    for k in range(21):
        for lado, x in ((1, -v.largo / 2), (-1, v.largo / 2)):
            largo = 0.62 if k % 2 else 0.36
            v.bloque("cuerpo", min(x, x + lado * largo), max(x, x + lado * largo), y - 1.6 + 0.48 * k, y - 1.6 + 0.48 * (k + 1), 0.035, (0.90, 0.88, 0.88))
    tejado(o, s0, s1, t, 34.8, alero, alero + 1.75, color)
    # El brazo del farol, en la esquina.
    o.barra("faroles@mediano", "hierro", v.p(q(19.9), y + 4.1, 0), v.p(q(19.9), y + 4.3, 0.8), 0.03, HIERRO)
    o.tronco("faroles@mediano", list(rect(s1 + 0.72, s1 + 0.88, 19.82, 19.98).exterior.coords)[:-1], list(rect(s1 + 0.66, s1 + 0.94, 19.76, 20.04).exterior.coords)[:-1], y + 3.75, y + 4.15, (0.80, 0.76, 0.62), "pintura")
    o.luces.append((s1 + 0.95, 19.9, y + 3.8, 320000))
    o.choca(s0, s1, t, 34.8, alero, HONDO)
    # Lo de detrás, de dos alturas, y su patio.
    casa(o, "cuerpo", -23.7, s1, 34.8, 47.5, y + 5.4, y + 7.0, [(-3.4, -2.0, 0.95), (3.4, 4.7, 1.0)], (0.84, 0.76, 0.64), "revoco", y, VERDE, ciegos="no", choque=False)
    o.choca(-23.7, s1, 34.8, 47.5, y + 6.0, HONDO)


def numero_4(o):
    """La blanca: planta baja aplacada de piedra menuda y dos balcones con persianas pardas."""
    s0, s1, t, y = -27.40, -21.05, 19.50, calle(-24)
    color, alero = (0.98, 0.98, 0.97), y + 9.1
    w, u = frente(o, s0, s1, t)
    h = [w.puerta(u(1.1), y + 0.05, y + 2.45, 1.15, "recto", 0.22, (0.24, 0.10, 0.05), False), w.puerta(u(5.45), y + 0.05, y + 2.45, 1.25, "recto", 0.22, (0.24, 0.10, 0.05), False)]
    ancha = arco(u(3.2), y + 0.75, y + 2.45, 1.95, "recto")
    w.panel("postigos", "pintura", ancha, -0.12, PARDO)
    for a in np.arange(y + 0.80, y + 2.42, 0.09):
        w.bloque("lamas@mediano", u(3.2) - 0.96, u(3.2) + 0.96, a, a + 0.012, -0.105, np.array(PARDO) * 0.55, "pintura", desde=-0.12)
    h.append({"forma": ancha, "hondo": 0.12})
    for k in (-0.28, 0.28):
        w.bloque("puertas@mediano", u(5.45) + k - 0.20, u(5.45) + k + 0.20, y + 0.95, y + 2.25, -0.16, (0.10, 0.11, 0.12), "vidrio", desde=-0.2)
    for planta in (3.32, 5.97):
        for m in (1.70, 4.45):
            h.append(persiana(w, u(m), y + planta + 0.04, y + planta + 2.14, 1.28, PARDO))
        balcon(w, u(5.60), u(0.35), y + planta, 0.72, 0.95, (0.97, 0.97, 0.96), 0.17)
    w.muro("cuerpo", HONDO, alero, h, color, "revoco")
    # El aplacado, por delante del revoco.
    bajo = shapely.box(-w.largo / 2 + 0.02, HONDO, w.largo / 2 - 0.02, y + 3.05)
    for g in h[:3]:
        bajo = bajo.difference(shapely.Polygon(g["forma"]).buffer(0.02, join_style="mitre"))
    w.placa("cuerpo", "piedra_tosca", bajo, 0, 0.05, (1.0, 1.0, 1.0))
    w.bloque("cuerpo", -w.largo / 2, w.largo / 2, alero - 0.25, alero, 0.12, color, "revoco")
    o.dos_aguas("tejado", s0, s1, t, 30.6, alero, alero + 1.3, testero="revoco", color_testero=color)
    o.choca(s0, s1, t, 30.6, alero, HONDO)
    # El cuerpo alto de detrás y la azotea.
    o.prisma("cuerpo", rect(s0, s1, 30.6, 39.4), HONDO, y + 11.6, color, "revoco", color_tapa=(0.62, 0.42, 0.32))
    o.choca(s0, s1, 30.6, 39.4, y + 11.6, HONDO)
    o.prisma("cuerpo", rect(s0, -23.7, 39.4, 42.0), HONDO, y + 5.6, color, "revoco", color_tapa=(0.62, 0.42, 0.32))


def numero_6(o):
    """La del mirador: planta baja de sillar gris con cochera, mirador en chaflán de cinco ventanas y terraza con toldo."""
    s0, s1, t, y = -33.00, -27.40, 19.70, calle(-30)
    color, alero = (0.92, 0.78, 0.64), y + 9.5
    w, u = frente(o, s0, s1, t)
    cochera = arco(u(2.70), y + 0.03, y + 2.85, 2.15, "recto")
    w.panel("puertas", "hierro", cochera, -0.35, (0.03, 0.032, 0.036))
    for k in np.linspace(-1.0, 1.0, 9):
        w.bloque("puertas@mediano", u(2.70) + k - 0.012, u(2.70) + k + 0.012, y + 0.05, y + 2.83, -0.335, (0.015, 0.015, 0.018), "hierro", desde=-0.35)
    h = [{"forma": cochera, "hondo": 0.35, "jamba": "piedra_mares", "color_jamba": (0.84, 0.86, 0.92)}, persiana(w, u(0.80), y + 0.05, y + 2.75, 0.95, PARDO, 0.0), persiana(w, u(4.75), y + 0.05, y + 2.75, 1.15, PARDO, 0.0)]
    h += [persiana(w, u(m), y + 6.45, y + 8.35, 0.95, PARDO, 0.0) for m in (1.05, 2.80, 4.55)]
    w.muro("cuerpo", HONDO, alero, h, color, "revoco")
    bajo = shapely.box(-w.largo / 2 + 0.01, HONDO, w.largo / 2 - 0.01, y + 3.45)
    for g in h[:3]:
        bajo = bajo.difference(shapely.Polygon(g["forma"]))
    w.placa("cuerpo", "piedra_mares", bajo, 0, 0.06, (0.80, 0.84, 0.95))
    w.bloque("cuerpo", -w.largo / 2, w.largo / 2, y + 3.45, y + 3.62, 0.14, (0.90, 0.88, 0.84), "hormigon")
    # El mirador: tres paños al frente y uno en cada chaflán.
    a, b, m, v = s1 - 0.35, s0 + 0.45, 0.72, t - 0.85
    planta = [(b, t), (a, t), (a - m, v), (b + m, v)]
    g = shapely.Polygon(planta)
    o.prisma("cuerpo", g, y + 3.62, y + 3.90, (0.95, 0.82, 0.68), "revoco", base=True)
    for (p, q), n in (((planta[1], planta[2]), 1), ((planta[2], planta[3]), 3), ((planta[3], planta[0]), 1)):
        c = Pared(o, p, q, (-30.2, t + 2))
        hs = []
        for k in range(n):
            x = (k - (n - 1) / 2) * c.largo / n
            hs.append(c.ventana(x, y + 4.30, y + 5.95, 0.62, 0.12, None, marco=(0.12, 0.055, 0.03)))
        c.muro("cuerpo", y + 3.90, y + 6.30, hs, (0.95, 0.82, 0.68), "revoco")
        c.balaustrada(y + 6.44, 0.92, 0.25, 0.0, 0.18, (0.96, 0.88, 0.78), pilares=9, material="hormigon")
    o.cornisa("cuerpo", g, y + 6.28, [(0.08, 0.06), (0.09, 0.14)], (0.96, 0.88, 0.78), "revoco")
    # El toldo a rayas.
    for k in range(18):
        e = b + 0.15 + k * (a - b - 0.3) / 18
        f = e + (a - b - 0.3) / 18
        c = (0.03, 0.26, 0.14) if k % 2 else (0.92, 0.91, 0.86)
        for n in (1, -1):
            o.cara("toldos", "pintura", [(e, t - 0.05, y + 8.62), (f, t - 0.05, y + 8.62), (f, t - 0.80, y + 8.36), (e, t - 0.80, y + 8.36)], (0, -0.3 * n, n), c)
            o.cara("toldos", "pintura", [(e, t - 0.80, y + 8.36), (f, t - 0.80, y + 8.36), (f, t - 0.80, y + 8.14), (e, t - 0.80, y + 8.14)], (0, -n, 0), c)
    alero_de_madera(o, s0 - 0.05, s1 + 0.05, t, alero)
    tejado(o, s0, s1, t - 0.60, 29.2, alero, alero + 1.6, color)
    o.choca(s0, s1, t, 39.4, alero, HONDO)
    o.choca(b + 0.4, a - 0.4, t - 0.85, t, y + 7.3, y + 3.6)
    o.prisma("cuerpo", rect(s0, s1, 29.2, 39.4), HONDO, y + 9.0, color, "revoco", color_tapa=(0.62, 0.42, 0.32))
    o.prisma("cuerpo", rect(s0, s1, 39.4, 51.6), HONDO, y + 3.2, (0.90, 0.86, 0.78), "revoco", color_tapa=(0.62, 0.42, 0.32))


def numero_7(o):
    """La casona de 1840: cuatro ejes, portal redondo, persianas verdes y alero de madera."""
    s0, s1, t, y = -49.95, -33.00, 19.90, calle(-41)
    color, alero = (0.93, 0.90, 0.84), y + 10.6
    w, u = frente(o, s0, s1, t)
    ejes = (2.2, 6.35, 10.6, 14.75)
    portal = arco(u(8.45), y + 0.03, y + 3.20, 2.10, "medio")
    h = [w.puerta(u(8.45), y + 0.03, y + 3.20, 2.10, "medio", 0.40, (0.20, 0.095, 0.05))]
    w.aro("cuerpo", portal, 0.48, 0.05, (0.90, 0.88, 0.86), pie=y + 2.1)
    w.aro("cuerpo", portal, 0.26, 0.04, (0.90, 0.88, 0.86), pie=y + 0.03)
    for m in (ejes[0], 5.0, 12.0, ejes[3]):
        h.append(persiana(w, u(m), y + 0.10, y + 2.85, 1.45, VERDE))
    for m in ejes:
        g = persiana(w, u(m), y + 4.35, y + 6.95, 1.45, VERDE)
        h += [g, w.ventana(u(m), y + 8.75, y + 9.75, 1.0, 0.25)]
        w.aro("cuerpo", g["forma"], 0.24, 0.035, (0.84, 0.86, 0.92))
    for k in (0, 1):
        # Cadenas de sillar en las dos esquinas.
        x, lado = ((-w.largo / 2, 1), (w.largo / 2, -1))[k]
        for i in range(17):
            largo = 0.70 if i % 2 else 0.42
            w.bloque("cuerpo", min(x, x + lado * largo), max(x, x + lado * largo), y + 0.48 * i, y + 0.48 * (i + 1), 0.03, (0.84, 0.86, 0.92))
    w.muro("cuerpo", HONDO, alero, h, color, "revoco")
    w.bloque("cuerpo", -w.largo / 2, w.largo / 2, y + 4.02, y + 4.16, 0.08, (0.90, 0.87, 0.80), "hormigon")
    for a, b, c in ((8.18, 8.30, 0.08), (8.30, 8.44, 0.17)):
        w.bloque("cuerpo", -w.largo / 2, w.largo / 2, y + a, y + b, c, (0.92, 0.89, 0.82), "hormigon")
    alero_de_madera(o, s0 - 0.05, s1 + 0.05, t, alero)
    tejado(o, s0, s1, t - 0.60, 31.5, alero, alero + 1.9, color)
    o.prisma("chimeneas", rect(-34.6, -34.0, 24.6, 25.2), alero + 0.6, alero + 2.5, (0.72, 0.42, 0.28), "revoco")
    for a, b in (((s0, 31.5), (s0, t)), ((s1, t), (s1, 31.5)), ((s1, 31.5), (s0, 31.5))):
        v = Pared(o, a, b, (-41, 25))
        v.muro("cuerpo", HONDO, alero, [v.ventana(x, y + 4.5, y + 6.1, 1.1, 0.25, VERDE) for x in (-5.4, 0, 5.4)] if v.n[1] > 0.5 else (), (0.98, 0.95, 0.92), "piedra_tosca")
    o.choca(s0, s1, t, 31.5, alero, HONDO)
    casa(o, "cuerpo", s0, -41.5, 31.5, 37.0, y + 5.6, y + 7.0, [(3.6, 4.8, 0.95)], (0.98, 0.95, 0.92), "piedra_tosca", y, VERDE, ciegos="noe")
    casa(o, "cuerpo", -41.45, s1 + 0.1, 31.5, 49.2, y + 5.8, y + 7.6, [(3.6, 4.8, 0.95)], (0.98, 0.95, 0.92), "piedra_tosca", y, VERDE, ciegos="ne")


def modelo():
    at, _ = sitio("esglesia")
    o = Obra(alza=CERO - relieve().alto(*at))
    o.pisa = -2.4
    numero_2(o)
    numero_4(o)
    numero_6(o)
    numero_7(o)
    return o
