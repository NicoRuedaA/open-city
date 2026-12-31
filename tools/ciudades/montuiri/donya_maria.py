"""Ca Dona Maria Ferrando, la casa alta de la plaça Vella, que asoma por encima de todo el pueblo.

Medido: la planta y las plantas que tiene (Catastro) y las alturas (láser del IGN). Visto en dos fotos hechas desde el museo:
la fachada del jardín, con su tribuna de tres arcos, las ventanas, el alero hondo y el pararrayos, medida en ellas a partir
de lo que mide la fachada en el Catastro. A ojo: las otras tres fachadas.

`s` va hacia el jardín, al nordeste; `t`, hacia la plaça Vella. La altura 0 es la del jardín.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

from calle import cadenas, persiana
from obra import CIMIENTO, OSCURO, Obra, Pared, arco, paredes, rect
from planta import relieve, sitio

# Metros sobre el mar de la altura 0.
CERO = 165.0
MURO = (0.74, 0.71, 0.67)
PIEDRA = (0.67, 0.69, 0.74)
PARDO = (0.33, 0.20, 0.115)
CASA = [(-4.8, -6.1), (9.4, -5.45), (8.05, 6.0), (-5.1, 5.3)]
PORXO = [(-5.1, 5.3), (8.05, 6.0), (7.5, 6.6), (3.9, 8.9), (-5.2, 8.9)]
ALERO, CUMBRE, VUELO = 15.8, 18.2, 1.25


def tejado(o):
    """Cuatro aguas con el alero hondo, de canes a la vista, y el pararrayos en la punta."""
    centro = np.mean(CASA, 0)
    fuera = list(Polygon(CASA).buffer(VUELO, join_style="mitre").exterior.coords)[:-1]
    # Cada esquina de fuera, con la de la casa que le toca.
    fuera = [min(fuera, key=lambda q: math.dist(q, p)) for p in CASA]
    a, b = centro - (2.2, 0.1), centro + (2.2, 0.1)
    e = [(*p, ALERO + 0.10) for p in fuera]
    P, Q = (*a, CUMBRE), (*b, CUMBRE)
    for f, n in (((e[0], e[1], Q, P), (0, -1)), ((e[1], e[2], Q), (1, 0)), ((e[2], e[3], P, Q), (0, 1)), ((e[3], e[0], P), (-1, 0))):
        o.cara("tejado", "tejado", f, (*n, 4), (0.90, 0.96, 0.92))
        i, j = f[0], f[1]
        o.cara("tejado", "tablas", [(*i[:2], ALERO - 0.04), (*j[:2], ALERO - 0.04), j, i], (*n, 0), (0.24, 0.17, 0.12))
        o.alero(i, j, n)
    o.cara("tejado", "tablas", [(*p, ALERO - 0.04) for p in fuera], (0, 0, -1), (0.28, 0.20, 0.14))
    for i, j in ((P, Q), (e[0], P), (e[3], P), (e[1], Q), (e[2], Q)):
        o.barra("tejado", "tejado", np.add(i, (0, 0, 0.05)), np.add(j, (0, 0, 0.05)), 0.24, (0.86, 0.94, 0.92), 0.14)
    for w in paredes(o, CASA):
        for u in np.arange(-w.largo / 2 + 0.3, w.largo / 2, 0.75):
            o.barra("canes@mediano", "tablas", w.p(u, ALERO - 0.13, 0), w.p(u, ALERO - 0.13, VUELO - 0.10), 0.12, (0.20, 0.14, 0.095), 0.17)
    o.barra("pararrayos", "hierro", (*b, CUMBRE), (*b, CUMBRE + 5.4), 0.045, (0.55, 0.52, 0.50))
    for s, t in ((-0.6, 1.9), (4.9, -2.4)):
        g = rect(s - 0.4, s + 0.4, t - 0.28, t + 0.28)
        o.prisma("chimeneas", g, ALERO + 0.6, CUMBRE + 0.35, (0.84, 0.72, 0.58), "revoco")
        o.cornisa("chimeneas", g, CUMBRE + 0.35, [(0.08, 0.08), (0.10, -0.06)], (0.70, 0.42, 0.28), "revoco")


def tribuna(w, u):
    """El mirador de piedra: tres arcos entre columnillas, balaustrada, ménsulas y un copete de ondas."""
    o, ancho, sale = w.o, 5.85, 0.62
    a, b, pie, alto = u - ancho / 2, u + ancho / 2, 9.45, 13.9
    esquina = lambda x, d: np.array(w.p(x, 0, d))[:2]  # noqa: E731
    o.prisma("tribuna", Polygon([esquina(a, 0), esquina(b, 0), esquina(b, sale), esquina(a, sale)]), pie - 0.28, pie, PIEDRA, base=True)
    for x in (a + 0.35, b - 0.35):
        for y0, y1, d in ((pie - 0.60, pie - 0.28, 0.52), (pie - 0.92, pie - 0.60, 0.28)):
            w.bloque("tribuna", x - 0.24, x + 0.24, y0, y1, d, PIEDRA)
    frente = Pared(o, esquina(a, sale), esquina(b, sale), w.medio)
    f = 1.0 if frente.d @ w.d > 0 else -1.0
    huecos = []
    for k in (-1, 0, 1):
        c = f * 0 + k * 1.52
        g = arco(c, pie + 0.03, 13.10, 1.20, "medio")
        huecos.append({"forma": g, "hondo": 0.26})
        frente.aro("tribuna", g, 0.13, 0.05, PIEDRA, pie=12.4)
        # Persianas en arco, cerradas las de los lados y abierta la del centro.
        if k:
            frente.placa("postigos@grande", "pintura", Polygon(arco(c, pie + 0.03, 13.08, 1.16, "medio")), -0.30, -0.22, PARDO)
            for y in np.arange(pie + 1.2, 12.9, 0.10):
                m = 0.50 if y < 12.45 else math.sqrt(max(0.25 - (y - 12.45) ** 2, 0.01))
                frente.bloque("lamas@menudo", c - m, c + m, y, y + 0.03, -0.195, np.array(PARDO) * 1.15, "pintura", desde=-0.22)
        else:
            frente.panel("ventanas", "hueco", g, -0.30, OSCURO)
            frente.bloque("carpinteria@mediano", c - 0.03, c + 0.03, pie, 13.05, -0.24, PARDO, "pintura", desde=-0.30)
    frente.muro("tribuna", pie, alto, huecos, PIEDRA)
    for x in (-0.76, 0.76, -2.28, 2.28):
        o.torno("tribuna@grande", "piedra_mares", frente.p(x, 0, 0.02)[:2], [(0.15, pie + 1.0), (0.15, pie + 1.1), (0.10, pie + 1.16), (0.095, 12.15), (0.16, 12.28), (0.17, 12.45), (0.12, 12.47)], PIEDRA, 10)
    frente.balaustrada(pie, 0.98, 0.24, 0.16, 0.16, PIEDRA, pilares=1.52)
    for x, n in ((a, -1), (b, 1)):
        lado = Pared(o, esquina(x, 0), esquina(x, sale), w.p(u, 0, 0)[:2])
        lado.muro("tribuna", pie, alto, (), PIEDRA)
    # El copete: una cornisa y, encima, ondas que suben hacia el centro.
    o.prisma("tribuna", Polygon([esquina(a - 0.12, 0), esquina(b + 0.12, 0), esquina(b + 0.12, sale + 0.16), esquina(a - 0.12, sale + 0.16)]), alto - 0.10, alto + 0.08, PIEDRA, base=True)
    x = np.linspace(-ancho / 2, ancho / 2, 61)
    y = alto + 0.26 + 0.17 * np.abs(np.sin(x / ancho * math.pi * 5)) + 0.20 * np.exp(-((x / 0.75) ** 2))
    onda = Polygon([(-ancho / 2, alto + 0.05), (ancho / 2, alto + 0.05), *zip(x[::-1], y[::-1])])
    frente.placa("tribuna", "piedra_mares", onda, -0.24, -0.02, PIEDRA)
    Pared(o, frente.b, frente.a, w.medio + w.n * 9).panel("tribuna", "piedra_mares", shapely.affinity.scale(onda, -1, 1, origin=(0, 0)), 0.24, PIEDRA)
    o.choca_planta(Polygon([esquina(a, 0), esquina(b, 0), esquina(b, sale), esquina(a, sale)]), alto, pie - 0.3)


def fachada(w, lado):
    """Los huecos de cada lado: el del jardín, como en la foto; los otros, con las mismas ventanas."""
    ventana = lambda u, y0, y1, ancho=1.32: persiana(w, u, y0, y1, ancho, PARDO, 0.0, marco=PIEDRA)  # noqa: E731
    altillo = lambda *us: [persiana(w, u + k, 14.62, 15.40, 0.98, PARDO, 0.0, marco=None) for u in us for k in (-0.62, 0.62)]  # noqa: E731
    if lado == "jardin":
        u = lambda t: w.de(8.7, t)  # noqa: E731
        tribuna(w, u(3.05))
        h = [ventana(u(-2.85), 10.42, 12.25), ventana(u(-2.85), 6.0, 7.9), ventana(u(3.05), 4.9, 7.8, 1.42)]
        h += altillo(u(3.05), u(-2.85)) + [ventana(u(t), 1.2, 2.6, 1.1) for t in (3.05, -2.85)]
        w.bloque("cuerpo", *sorted((u(0.1), u(-5.45))), 13.48, 13.62, 0.09, PIEDRA)
        return h
    # Por debajo, en los lados que tapan las casas vecinas, no hay nada.
    pisos = {"placa": 0.0, "ponent": 9.6, "nord": 9.6}[lado]
    n = 3 if w.largo > 12 else 2
    us = [(k - (n - 1) / 2) * w.largo / n for k in range(n)]
    h = altillo(*us) + [ventana(u, 10.0 if lado == "placa" else 10.42, 12.4) for u in us]
    if pisos == 0:
        h += [ventana(u, 4.75, 7.3) for u in us]
    w.bloque("cuerpo", -w.largo / 2, w.largo / 2, 13.48, 13.62, 0.09, PIEDRA)
    return h


def modelo():
    at, _ = sitio("donya_maria")
    o = Obra(1.9, CERO - relieve().alto(*at))
    o.fino = 1.4
    lados = {(1, 0): "jardin", (0, 1): "placa", (-1, 0): "ponent", (0, -1): "nord"}
    for w in paredes(o, CASA):
        lado = lados[tuple(int(v) for v in np.round(w.n))]
        if lado == "jardin":
            # La humedad, a la derecha de la tribuna, como en la foto.
            o.manchas = [((9.0, -3.6, 11.8), (1.2, 2.2, 1.9), 0.42), ((8.9, -1.0, 8.8), (1.2, 2.4, 1.0), 0.32)]
        w.muro("cuerpo", CIMIENTO - 1.5, ALERO, fachada(w, lado), MURO, "revoco")
        o.manchas = []
        cadenas(w, 0.0, 4.2, PIEDRA)
        w.bloque("cuerpo", -w.largo / 2, w.largo / 2, 4.25, 4.42, 0.07, PIEDRA)
    tejado(o)
    # El porche de la plaza: tres arcos y, encima, la terraza del piso noble.
    for w in paredes(o, PORXO):
        if w.n[1] < -0.5:
            continue
        huecos = []
        if w.largo > 6:
            for k in (-1, 0, 1):
                g = arco(k * w.largo / 3.2, 0.05, 3.25, 2.05, "medio")
                huecos.append({"forma": g, "hondo": 0.42})
                w.aro("porxo", g, 0.24, 0.05, PIEDRA, pie=0.05)
        w.muro("porxo", CIMIENTO - 1.5, 3.95, huecos, MURO, "revoco")
        w.balaustrada(4.05, 0.95, 0.26, 0.02, 0.2, PIEDRA, pilares=2.4)
    g = Polygon(PORXO)
    o.cornisa("porxo", g, 3.90, [(0.10, 0.08), (0.08, 0.14)], PIEDRA)
    o.tapa("porxo", "hormigon", g, 4.09, (0.72, 0.56, 0.44))
    o.tapa("porxo", "revoco", g, 3.70, MURO, abajo=True)
    o.tapa("porxo", "losa_clara", g.buffer(0.3), 0.06, (0.95, 0.93, 0.90))
    fondo = Pared(o, (-4.4, 5.36), (7.6, 5.98), (1, 0))
    fondo.panel("porxo", "tablas", arco(0, 0.05, 2.7, 1.5, "recto"), 0.03, (0.30, 0.17, 0.10))
    # El cuartito de una planta que se le arrima por el norte.
    g = Polygon([(9.4, -7.2), (12.9, -7.0), (12.6, -4.3), (9.3, -4.45)])
    o.prisma("cuerpo", g, CIMIENTO - 1.5, 3.0, MURO, "revoco", color_tapa=(0.72, 0.56, 0.44), cubierta="hormigon")
    o.choca_planta(Polygon(CASA), ALERO + 1.2, -2.0)
    o.choca_planta(g, 3.0, -2.0)
    # Del porche, solo sus pilares: por debajo se pasa.
    for w in paredes(o, PORXO):
        if w.n[1] < -0.5:
            continue
        paso = w.largo / 3.2
        cortes = [-w.largo / 2, -paso - 1.0, -paso + 1.0, -1.0, 1.0, paso - 1.0, paso + 1.0, w.largo / 2] if w.largo > 6 else [-w.largo / 2, w.largo / 2]
        for a, b in zip(cortes[::2], cortes[1::2]):
            (s, t), giro = w.medio + w.d * (a + b) / 2 - w.n * 0.2, -math.degrees(math.atan2(w.d[1], w.d[0]))
            o.choca(s - (b - a) / 2, s + (b - a) / 2, t - 0.22, t + 0.22, 3.9, -2.0, giro)
    return o
