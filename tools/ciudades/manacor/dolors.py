"""La iglesia dels Dolors de Manacor, para `ciudades/manacor`.

    python -I dolors.py CIUDAD

Escribe `models/dolors.glb` y sus piezas en `scenery/d0_0.toml`. Medido: la planta (Catastro) y las alturas de la
nave, el crucero, el cimborrio, la cabecera y los cuerpos bajos (láser del IGN, con `reconstructor`: LEEME.md).
Visto en fotos: ventanas, contrafuertes, rosetón, la fachada sin acabar y los pisos del campanario. A ojo: la altura
del campanario, 75 m, sacada de sus proporciones con el cimborrio en una foto lejana.

Las cuentas van en el eje de la iglesia: `s` hacia la fachada, `t` hacia el sureste, y la altura desde el suelo. El
origen es el centro del cimborrio.
"""
import json
import math
import sys
from pathlib import Path

import mapbox_earcut
import numpy as np
import shapely
from shapely.geometry import Polygon

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1])]
from glb import Scene  # noqa: E402

# Dónde cae el centro del dossier (39,56859 N 3,21069 E) en el juego: el centro del distrito.
SITIO = np.array([128.0, 128.0])
# Desde ahí, el centro del cimborrio, y hacia dónde mira la fachada (grados desde el este hacia el sur).
CENTRO = np.array([-5.93, 1.95])
RUMBO = math.radians(-42.1)
A = np.array([math.cos(RUMBO), math.sin(RUMBO)])
B = np.array([-A[1], A[0]])

MARES = (0.80, 0.63, 0.42)  # la piedra de Manacor, dorada
VIEJO = (0.62, 0.52, 0.38)  # donde le da la lluvia
CLARO = (0.86, 0.80, 0.66)  # la aguja y lo más nuevo
BORDE = (0.55, 0.46, 0.34)
OSCURO = (0.10, 0.10, 0.11)
VIDRIO = (0.20, 0.27, 0.34)
MATERIALES = {
    "piedra_mares": {"rough": 0.95},
    "tejado_dolors": {"rough": 0.9},
    "hueco": {"rough": 0.6},
    "vidriera": {"rough": 0.25},
    "chapa": {"rough": 0.7, "metal": 0.4},
}
NAVE, ALERO, CIMBORRIO, TORRE = 6.6, 26.0, 7.5, -22.9


def suelo(s, t):
    return CENTRO + A * s + B * t


class Obra:
    """Piezas de la iglesia en un modelo. `que`: el trozo, con su tamaño si solo se ve de cerca."""

    def __init__(self, escena):
        self.e = escena

    def cara(self, que, material, puntos, fuera, color):
        """Polígono convexo de puntos (s, t, altura), visto desde el lado al que mira `fuera` (s, t, altura)."""
        p = np.array([[*suelo(s, t), y] for s, t, y in puntos])[:, [0, 2, 1]]
        n = np.cross(p[1] - p[0], p[2] - p[0])
        for k in range(3, len(p)):
            if np.linalg.norm(n) > 1e-6:
                break
            n = np.cross(p[k - 1] - p[0], p[k] - p[0])
        n /= max(np.linalg.norm(n), 1e-9)
        f = np.array([*(A * fuera[0] + B * fuera[1]), fuera[2]])[[0, 2, 1]]
        if n @ f < 0:
            p, n = p[::-1], -n
        self.e.mesh(que, material).add(p, n, (0, 0), color, [(0, k, k + 1) for k in range(1, len(p) - 1)])

    def tapa(self, que, material, planta, y, color):
        for g in shapely.get_parts(planta):
            v = np.array(g.exterior.coords)[:-1]
            for a, b, c in mapbox_earcut.triangulate_float64(v, np.array([len(v)], np.uint32)).reshape(-1, 3):
                self.cara(que, material, [(*v[k], y) for k in (a, b, c)], (0, 0, 1), color)

    def prisma(self, que, planta, y0, y1, color=MARES, material="piedra_mares", tapa=True, color_tapa=None, cubierta=None):
        """Planta (polígono en s, t) levantada de y0 a y1."""
        planta = planta if hasattr(planta, "geoms") or hasattr(planta, "exterior") else Polygon(planta)
        for g in shapely.get_parts(planta):
            v = np.array(g.exterior.coords)[:-1]
            if g.exterior.is_ccw:
                v = v[::-1]
            for a, b in zip(v, np.roll(v, -1, 0)):
                d = b - a
                self.cara(que, material, [(*a, y0), (*b, y0), (*b, y1), (*a, y1)], (-d[1], d[0], 0), color)
        if tapa:
            self.tapa(que, cubierta or material, planta, y1, color_tapa or color)

    def tronco(self, que, abajo, arriba, y0, y1, color=MARES, material="piedra_mares"):
        """De un polígono a otro con las mismas esquinas: chaflanes, agujas, tejados."""
        c = np.mean(abajo, 0)
        for k in range(len(abajo)):
            j = (k + 1) % len(abajo)
            m = (np.array(abajo[k]) + abajo[j]) / 2 - c
            puntos = [(*abajo[k], y0), (*abajo[j], y0), (*arriba[j], y1), (*arriba[k], y1)]
            if np.hypot(*(np.array(arriba[k]) - arriba[j])) < 1e-3:
                puntos = puntos[:3]
            self.cara(que, material, puntos, (*m, 0.3), color)

    def pinaculo(self, s, t, y, alto=4.2, lado=0.62, color=VIEJO, que="remates@grande"):
        """Aguja con hojas y cruz, como las de los contrafuertes."""
        c = lambda r: [(s + r, t + r), (s - r, t + r), (s - r, t - r), (s + r, t - r)]
        self.prisma(que, c(lado), y, y + alto * 0.28, color, tapa=False)
        self.tronco(que, c(lado * 1.25), c(lado * 0.12), y + alto * 0.28, y + alto * 0.86, color)
        for k in (0.42, 0.56, 0.70):
            r = lado * (1.55 - 1.45 * k) + 0.08
            self.prisma("remates@pequeno", c(r), y + alto * k, y + alto * k + 0.13, color)
        self.prisma("remates@pequeno", c(0.09), y + alto * 0.86, y + alto, color)
        self.prisma("remates@pequeno", [(s + 0.09, t + 0.32), (s - 0.09, t + 0.32), (s - 0.09, t - 0.32), (s + 0.09, t - 0.32)], y + alto * 0.92, y + alto * 0.96, color)


def octogono(s, t, r, giro=22.5):
    """`r`: del centro a las caras."""
    k = r / math.cos(math.pi / 8)
    return [(s + k * math.cos(math.radians(giro + 45 * i)), t + k * math.sin(math.radians(giro + 45 * i))) for i in range(8)]


def ochavado(s, t, medio, corte):
    """Cuadrado de medio lado `medio` con las esquinas cortadas."""
    m, c = medio, medio - corte
    return [(s + a, t + b) for a, b in ((m, c), (c, m), (-c, m), (-m, c), (-m, -c), (-c, -m), (c, -m), (m, -c))]


class Pared:
    """Un paño visto de frente, para ponerle ventanas y barandas: `u` a lo largo desde el medio, `y` en altura."""

    def __init__(self, obra, a, b, fuera_de=(0, 0)):
        self.o, self.a, self.b = obra, np.array(a, float), np.array(b, float)
        d = self.b - self.a
        self.largo = float(np.hypot(*d))
        self.d = d / self.largo
        self.n = np.array([-self.d[1], self.d[0]])
        self.medio = (self.a + self.b) / 2
        if self.n @ (self.medio - np.array(fuera_de)) < 0:
            self.n = -self.n

    def p(self, u, y, sale=0.0):
        return (*(self.medio + self.d * u + self.n * sale), y)

    def panel(self, que, material, puntos, sale, color):
        """Polígono convexo pegado a la pared."""
        self.o.cara(que, material, [self.p(u, y, sale) for u, y in puntos], (*self.n, 0), color)

    def bloque(self, que, u0, u1, y0, y1, sale, color=MARES, material="piedra_mares", desde=0.0):
        a, b = desde, sale
        c = lambda u, k: self.medio + self.d * u + self.n * k
        self.o.prisma(que, Polygon([c(u0, a), c(u1, a), c(u1, b), c(u0, b)]), y0, y1, color, material)
        if y0 > 1:
            self.o.cara(que, material, [(*c(u0, a), y0), (*c(u1, a), y0), (*c(u1, b), y0), (*c(u0, b), y0)], (0, 0, -1), color)

    @staticmethod
    def ojiva(u, y0, y1, ancho, n=5):
        """Ventana acabada en punta."""
        h = ancho / 2
        alto = min(h * 1.75, (y1 - y0) * 0.6)
        arco = lambda x: y1 - alto + alto * (1 - abs(x) ** 1.7)  # noqa: E731
        x = np.linspace(1, -1, 2 * n + 1)
        return [(u - h, y0), (u + h, y0)] + [(u + h * q, arco(q)) for q in x]

    def ventana(self, u, y0, y1, ancho, material="vidriera", que="cuerpo", barras=True, marco=0.3):
        color = VIDRIO if material == "vidriera" else OSCURO
        self.panel(que, "piedra_mares", self.ojiva(u, y0 - marco * 0.6, y1 + marco * 1.4, ancho + 2 * marco), 0.05, BORDE)
        self.panel(que, material, self.ojiva(u, y0, y1, ancho), 0.09, color)
        if barras:
            for y in np.arange(y0 + 0.8, y1 - ancho * 0.6, 0.8):
                self.panel("tracerias@pequeno", "piedra_mares", [(u - ancho / 2, y), (u + ancho / 2, y), (u + ancho / 2, y + 0.06), (u - ancho / 2, y + 0.06)], 0.11, BORDE)

    def ojo(self, u, y, r, que="tracerias@mediano", petalos=8):
        aro = lambda k, n=14: [(u + k * math.cos(q), y + k * math.sin(q)) for q in np.linspace(0, 2 * math.pi, n, endpoint=False)]  # noqa: E731
        self.panel(que, "piedra_mares", aro(r * 1.3), 0.05, BORDE)
        self.panel(que, "hueco", aro(r), 0.08, OSCURO)
        for k in range(petalos // 2):
            q = math.pi * k / (petalos // 2)
            c, s = math.cos(q), math.sin(q)
            g = r * 0.07
            self.panel(que, "piedra_mares", [(u + c * r - s * g, y + s * r + c * g), (u - c * r - s * g, y - s * r + c * g), (u - c * r + s * g, y - s * r - c * g), (u + c * r + s * g, y + s * r - c * g)], 0.10, CLARO)

    def baranda(self, y, alto=1.0, sale=0.12, que="barandas@mediano", hueco=0.55):
        """Pretil calado: dos molduras y los calados en medio, en oscuro."""
        h = self.largo / 2
        self.bloque("cornisas@grande", -h, h, y - 0.22, y, sale + 0.14, VIEJO)
        for lado in (1, -1):
            n = self.n
            self.n = n * lado
            sal = sale if lado > 0 else 0.10
            self.panel("cornisas@grande", "piedra_mares", [(-h, y), (h, y), (h, y + alto), (-h, y + alto)], sal, VIEJO)
            k = max(1, int(self.largo / (2 * hueco)))
            for i in range(k):
                u = -h + (i + 0.5) * self.largo / k
                g = hueco * 0.62
                self.panel(que, "hueco", [(u - g, y + alto * 0.5), (u, y + alto * 0.18), (u + g, y + alto * 0.5), (u, y + alto * 0.82)], sal + 0.02, (0.24, 0.20, 0.15))
            self.n = n
        self.bloque("cornisas@grande", -h, h, y + alto, y + alto + 0.14, sale + 0.06, VIEJO, desde=-0.16)


def paredes(obra, planta):
    v = list(planta)
    c = np.mean(v, 0)
    return [Pared(obra, a, b, c) for a, b in zip(v, v[1:] + v[:1])]


def brazo(s0, medio, fin, corte):
    """Planta de un brazo que sale del crucero hacia +x y acaba en tres paños."""
    return [(s0, -medio), (fin - corte, -medio), (fin, -medio * 0.42), (fin, medio * 0.42), (fin - corte, medio), (s0, medio)]


def cabecera(o, gira, medio, fin, corte, alto_bajo, ancho_bajo, ventanas):
    """Un brazo del crucero o la cabecera: cuerpo alto con sus contrafuertes y, alrededor, uno bajo."""
    alto = [gira(*p) for p in brazo(0, medio, fin, corte)]
    bajo = [gira(*p) for p in brazo(0, medio + ancho_bajo, fin + ancho_bajo, corte + 0.6)]
    o.prisma("cuerpo", Polygon(alto), 0, ALERO, color_tapa=(0.55, 0.53, 0.50), cubierta="tejado_dolors")
    # Tejado de poca cuesta, a varias aguas.
    cumbre = gira(fin * 0.62, 0)
    interior = [tuple(np.array(p) + (np.array(cumbre) - p) * 0.96) for p in alto]
    o.tronco("cuerpo", alto, interior, ALERO, ALERO + 1.3, (0.52, 0.50, 0.47), "tejado_dolors")
    o.prisma("cuerpo", Polygon(bajo), 0, alto_bajo, VIEJO, color_tapa=(0.56, 0.52, 0.45))
    for k, w in enumerate(paredes(o, alto)):
        if k == 5:
            continue
        w.baranda(ALERO)
        if k in ventanas:
            w.ventana(0, alto_bajo + 3.2, ALERO - 2.6, 1.5)
            w.ojo(0, ALERO - 1.2, 0.33, petalos=4)
    for k, w in enumerate(paredes(o, bajo)):
        if k in ventanas:
            w.baranda(alto_bajo)
            w.ventana(0, alto_bajo * 0.36, alto_bajo - 2.6, 1.2, "hueco", marco=0.35)
    # Contrafuertes en las cuatro esquinas de fuera, cada uno con dos agujas.
    for k in (1, 2, 3, 4):
        p, c = np.array(alto[k]), np.array(gira(fin - corte - 1.0, 0))
        d = (p - c) / np.hypot(*(p - c))
        contrafuerte(o, p - d * 0.4, d, ancho_bajo + 0.2, alto_bajo)


def contrafuerte(o, p, d, vuelo, base):
    n = np.array([-d[1], d[0]]) * 0.72
    fuera = p + d * vuelo
    o.prisma("cuerpo", Polygon([p - n, fuera - n, fuera + n, p + n]), 0, 23.4, VIEJO, tapa=False)
    # Acaba en cuesta hacia el muro.
    a, b, c, e = p - n, fuera - n, fuera + n, p + n
    o.cara("cuerpo", "piedra_mares", [(*a, 26.0), (*b, 23.4), (*c, 23.4), (*e, 26.0)], (*d, 2), BORDE)
    o.cara("cuerpo", "piedra_mares", [(*a, 23.4), (*b, 23.4), (*a, 26.0)], (*-n, 0), VIEJO)
    o.cara("cuerpo", "piedra_mares", [(*e, 23.4), (*c, 23.4), (*e, 26.0)], (*n, 0), VIEJO)
    # Cornisa donde el contrafuerte asoma del cuerpo bajo.
    m = n * 1.18
    o.prisma("cornisas@grande", Polygon([p - m, fuera + d * 0.18 - m, fuera + d * 0.18 + m, p + m]), base + 3.0, base + 3.3, BORDE)
    o.pinaculo(*(fuera - d * 0.75), 23.6, 4.6)
    if vuelo > 2.6:
        o.pinaculo(*(p + d * 1.0), 25.0, 4.2)


def nave(o):
    fin = 34.4
    o.prisma("cuerpo", Polygon([(0, -NAVE), (fin, -NAVE), (fin, NAVE), (0, NAVE)]), 0, ALERO, tapa=False)
    for lado in (-1, 1):
        o.cara("cuerpo", "tejado_dolors", [(0, lado * NAVE, ALERO + 0.1), (fin, lado * NAVE, ALERO + 0.1), (fin, 0, ALERO + 1.3), (0, 0, ALERO + 1.3)], (0, 0, 1), (0.55, 0.53, 0.50))
        # Capillas y galería: dos escalones, cada uno con su baranda. En el lado sur, la de abajo lleva tejado.
        pisos = ((14.2 if lado > 0 else 12.9, 8.2), (10.9, 11.2), (9.4, 13.3))
        for ancho, alto in pisos:
            o.prisma("cuerpo", Polygon([(6, 0), (fin - 0.6, 0), (fin - 0.6, lado * ancho), (6, lado * ancho)]), 0, alto, color_tapa=(0.60, 0.55, 0.46))
        tramos = np.linspace(8.8, fin - 1.2, 5)
        for k, (ancho, alto) in enumerate(pisos):
            w = Pared(o, (7, lado * ancho), (fin - 0.6, lado * ancho))
            if k == 0 and lado > 0:
                o.cara("cuerpo", "tejado_dolors", [(7, lado * 14.5, 8.1), (fin - 0.6, lado * 14.5, 8.1), (fin - 0.6, lado * 10.9, 9.6), (7, lado * 10.9, 9.6)], (0, lado, 2), (0.60, 0.42, 0.28))
            else:
                w.baranda(alto)
            for a, b in zip(tramos[:-1], tramos[1:]):
                u = ((a + b) / 2 - (7 + fin - 0.6) / 2) * w.d[0]
                if k == 0:
                    w.ventana(u, 2.6, 6.6, 1.15, "hueco", marco=0.4)
                elif k == 1:
                    w.ventana(u, 9.4, 10.7, 0.8, "hueco", barras=False)
                else:
                    w.ojo(u, 12.4, 0.45)
        alto = Pared(o, (7, lado * NAVE), (fin, lado * NAVE))
        alto.baranda(ALERO)
        for a, b in zip(tramos[:-1], tramos[1:]):
            u = ((a + b) / 2 - (7 + fin) / 2) * alto.d[0]
            alto.ventana(u, 16.6, 23.2, 1.55)
            alto.ojo(u, 24.7, 0.35, petalos=4)
        for s in tramos[:-1]:
            contrafuerte(o, np.array([s, lado * (NAVE - 0.4)]), np.array([0.0, lado]), 3.6, 11.2)
        contrafuerte(o, np.array([fin - 0.9, lado * (NAVE - 0.4)]), np.array([0.0, lado]), 2.4, 11.2)


def cimborrio(o):
    planta = octogono(0, 0, CIMBORRIO)
    o.prisma("cuerpo", planta, ALERO - 2, 35.6, tapa=False)
    o.tronco("cuerpo", octogono(0, 0, CIMBORRIO), octogono(0, 0, 0.4), 35.6, 37.6, (0.56, 0.54, 0.50), "tejado_dolors")
    for w in paredes(o, planta):
        w.ventana(0, 29.4, 33.2, 1.15)
        w.bloque("cornisas@grande", -w.largo / 2, w.largo / 2, 35.2, 35.7, 0.35, VIEJO)
        # Crestería: puntas de piedra por todo el borde.
        for u in np.linspace(-w.largo / 2 + 0.8, w.largo / 2 - 0.8, 4):
            w.panel("remates@mediano", "piedra_mares", [(u - 0.32, 35.7), (u + 0.32, 35.7), (u, 36.7)], 0.30, VIEJO)
            w.n = -w.n
            w.panel("remates@mediano", "piedra_mares", [(u - 0.32, 35.7), (u + 0.32, 35.7), (u, 36.7)], -0.28, VIEJO)
            w.n = -w.n
    for p in octogono(0, 0, CIMBORRIO + 0.05):
        o.pinaculo(*p, 34.2, 4.6, 0.55)


def fachada(o):
    """Sin acabar, como está: el muro del rosetón, con las piedras de espera a los lados, y dos torres a medias."""
    s = 35.6
    o.prisma("cuerpo", Polygon([(s - 1.6, -7.4), (s, -7.4), (s, 7.4), (s - 1.6, 7.4)]), 0, 26.6, CLARO)
    w = Pared(o, (s, -7.4), (s, 7.4))
    lado = 1 if w.d[1] > 0 else -1  # hacia el sureste, `u` crece o decrece
    # El rosetón.
    aro = lambda r, n=28: [(r * math.cos(q), 20.3 + r * math.sin(q)) for q in np.linspace(0, 2 * math.pi, n, endpoint=False)]  # noqa: E731
    w.panel("cuerpo", "piedra_mares", aro(4.15), 0.10, MARES)
    w.panel("cuerpo", "piedra_mares", aro(3.75), 0.16, BORDE)
    w.panel("cuerpo", "hueco", aro(3.35), 0.20, OSCURO)
    for k in range(12):
        q = math.pi * 2 * k / 12
        c, z = math.cos(q), math.sin(q)
        g = 0.09
        w.panel("cuerpo", "piedra_mares", [(c * 0.4 - z * g, 20.3 + z * 0.4 + c * g), (c * 3.3 - z * g, 20.3 + z * 3.3 + c * g), (c * 3.3 + z * g, 20.3 + z * 3.3 - c * g), (c * 0.4 + z * g, 20.3 + z * 0.4 - c * g)], 0.24, CLARO)
        for r, y in ((0.62, 2.55), (0.34, 1.35)):
            q2 = q + math.pi / 12
            cu, cy = math.cos(q2) * y, 20.3 + math.sin(q2) * y
            m = [(math.cos(v), math.sin(v)) for v in np.linspace(0, 2 * math.pi, 10, endpoint=False)]
            for a, b in zip(m, m[1:] + m[:1]):
                w.panel("tracerias@mediano", "piedra_mares", [(cu + a[0] * r, cy + a[1] * r), (cu + b[0] * r, cy + b[1] * r), (cu + b[0] * (r - 0.13), cy + b[1] * (r - 0.13)), (cu + a[0] * (r - 0.13), cy + a[1] * (r - 0.13))], 0.25, CLARO)
    w.panel("cuerpo", "piedra_mares", [(0.42 * math.cos(q), 20.3 + 0.42 * math.sin(q)) for q in np.linspace(0, 2 * math.pi, 12, endpoint=False)], 0.26, CLARO)
    # Arquillos ciegos sobre la puerta.
    w.bloque("cuerpo", -7.4, 7.4, 15.5, 16.3, 0.35, VIEJO)
    for u in np.linspace(-5.7, 5.7, 7):
        w.panel("cuerpo", "piedra_mares", w.ojiva(u, 12.6, 15.3, 1.45), 0.05, (0.66, 0.45, 0.27))
    for u in np.linspace(-6.65, 6.65, 8):
        w.bloque("columnas@mediano", u - 0.17, u + 0.17, 12.5, 14.4, 0.30, MARES)
    w.bloque("cuerpo", -7.4, 7.4, 11.4, 12.1, 0.7, BORDE)
    # La puerta: dos hojas oscuras con paños lisos encima, y pilares en haz a los lados.
    w.panel("cuerpo", "piedra_mares", [(-4.5, 6.0), (4.5, 6.0), (4.5, 11.3), (-4.5, 11.3)], 0.06, (0.90, 0.86, 0.74))
    w.panel("cuerpo", "hueco", [(-4.5, 0.0), (4.5, 0.0), (4.5, 6.0), (-4.5, 6.0)], 0.07, (0.13, 0.09, 0.07))
    w.bloque("cuerpo", -0.42, 0.42, 0, 11.4, 0.45, MARES)
    w.bloque("cuerpo", -4.5, 4.5, 5.9, 6.3, 0.2, BORDE)
    for u in (-5.6, -5.0, 5.0, 5.6):
        w.bloque("cuerpo", u - 0.26, u + 0.26, 0, 11.4, 0.55, MARES)
    # Lo alto quedó con huecos y piedras sueltas.
    for u in np.linspace(-5.4, 5.4, 7):
        w.panel("cuerpo", "hueco", w.ojiva(u, 24.9, 26.1, 0.8, 3), 0.05, (0.20, 0.17, 0.13))
    for k in range(26):
        for q in (-1, 1):
            largo = (0.5, 0.95, 0.7)[(k * 7 + (q > 0)) % 3]
            w.bloque("sillares@grande", q * 7.4 if q > 0 else -7.4 - largo, 7.4 + largo if q > 0 else -7.4, 12.6 + k * 0.54, 12.6 + k * 0.54 + 0.42, 0.0, VIEJO, desde=-0.9)
    # Las torres de los lados: una se quedó a 12 m y la otra, algo más alta y con un tejado de chapa.
    for q in (-1, 1):
        centro = lado * 0 + q * 9.6
        o.prisma("cuerpo", Polygon([(31.4, centro - 3.0), (s + 1.2, centro - 3.0), (s + 1.2, centro + 3.0), (31.4, centro + 3.0)]), 0, 12.0)
        for t in (centro - 2.1, centro + 2.1):
            pilar = octogono(s + 1.5, t, 1.25)
            o.prisma("cuerpo", pilar, 0, 11.0)
            o.tronco("cuerpo", pilar, octogono(s + 1.5, t, 1.65), 11.0, 11.7, BORDE)
            o.prisma("cuerpo", octogono(s + 1.5, t, 1.65), 11.7, 12.3, VIEJO)
            if q > 0:
                o.prisma("cuerpo", octogono(s + 1.5, t, 1.15), 12.3, 17.0, CLARO)
        if q > 0:
            o.prisma("cuerpo", Polygon([(s - 2.8, centro - 3.6), (s + 3.0, centro - 3.6), (s + 3.0, centro + 3.6), (s - 2.8, centro + 3.6)]), 17.0, 17.2, (0.22, 0.21, 0.20), "chapa")
            o.cara("cuerpo", "chapa", [(s - 2.8, centro - 3.6, 17.0), (s + 3.0, centro - 3.6, 17.0), (s + 3.0, centro + 3.6, 17.0), (s - 2.8, centro + 3.6, 17.0)], (0, 0, -1), (0.18, 0.17, 0.16))
            for a in (centro - 2.4, centro + 2.4):
                o.prisma("cuerpo", octogono(s - 2.0, a, 0.8), 12.0, 17.0, CLARO)
        else:
            for k, (a, b, h) in enumerate(((-1.8, -0.4, 13.6), (-0.4, 0.9, 12.9), (0.9, 2.2, 13.9))):
                o.prisma("cuerpo", Polygon([(32.6 + k * 0.5, centro + a), (34.9, centro + a), (34.9, centro + b), (32.6 + k * 0.5, centro + b)]), 12.0, h, VIEJO)


def campanario(o):
    s, t = TORRE, 0.0
    c = lambda m, k: ochavado(s, t, m, k)  # noqa: E731
    frentes = lambda planta: paredes(o, planta)[1::2]  # noqa: E731
    # El arranque, abierto por abajo, hasta la baranda.
    base = c(4.6, 1.5)
    o.prisma("cuerpo", base, 0, 23.0)
    for w in paredes(o, base):
        if w.largo > 4:
            w.ventana(0, 0.0, 6.6, 3.4, "hueco", barras=False, marco=0.45)
            w.ventana(0, 9.0, 19.8, 2.3, "hueco", marco=0.45)
            for y in (9.6, 14.2):
                w.bloque("barandas@mediano", -1.15, 1.15, y, y + 0.9, 0.18, MARES)
            w.panel("tracerias@mediano", "piedra_mares", [(-0.09, 9.0), (0.09, 9.0), (0.09, 18.8), (-0.09, 18.8)], 0.13, CLARO)
    o.tronco("cuerpo", c(4.6, 1.5), c(5.4, 1.7), 22.2, 23.3, BORDE)
    balcon = c(5.4, 1.7)
    o.prisma("cuerpo", balcon, 23.3, 23.6, VIEJO)
    for w in paredes(o, balcon):
        w.baranda(23.6, 1.2, sale=0.0)
    for p in balcon:
        o.pinaculo(*p, 23.6, 2.6, 0.24)
    # Las campanas: dos arcos por lado y una figura en cada esquina.
    cuerpo = c(4.0, 1.3)
    o.prisma("cuerpo", cuerpo, 23.6, 31.4)
    for w in paredes(o, cuerpo):
        if w.largo > 4:
            for u in (-1.05, 1.05):
                w.ventana(u, 25.0, 29.8, 1.3, "hueco", barras=False, marco=0.28)
            w.bloque("columnas@mediano", -0.24, 0.24, 24.6, 28.4, 0.3, MARES)
        else:
            q = w.medio + w.n * 0.75
            o.prisma("figuras@mediano", octogono(*q, 0.62), 23.6, 26.0, MARES)
            o.tronco("figuras@mediano", octogono(*q, 0.55), octogono(*q, 0.34), 26.0, 28.6, VIEJO)
            o.tronco("figuras@mediano", octogono(*q, 0.42), octogono(*q, 0.40), 27.2, 28.2, VIEJO)
            o.prisma("figuras@mediano", octogono(*q, 0.21), 28.6, 29.1, MARES)
    # El reloj: se ensancha y vuelve a cerrarse en ocho caras iguales.
    ancho, caña = c(4.35, 1.75), c(3.7, 3.7 * (1 - math.tan(math.pi / 8)))
    o.tronco("cuerpo", cuerpo, ancho, 31.4, 33.4)
    o.prisma("cuerpo", ancho, 33.4, 37.0, tapa=False)
    o.tronco("cuerpo", ancho, caña, 37.0, 39.4)
    o.prisma("cornisas@grande", c(4.12, 1.36), 31.2, 31.5, BORDE)
    for w in paredes(o, ancho):
        if w.largo < 4:
            continue
        aro = lambda r, n=24: [(r * math.sin(q), 35.0 + r * math.cos(q)) for q in np.linspace(0, 2 * math.pi, n, endpoint=False)]  # noqa: E731
        w.panel("cuerpo", "piedra_mares", aro(1.95), 0.10, BORDE)
        w.panel("cuerpo", "hueco", aro(1.65), 0.14, (0.90, 0.90, 0.86))
        for k in range(12):
            q = math.pi * k / 6
            a, b, g = 1.22, 1.52, 0.055
            n, d = np.array([math.sin(q), math.cos(q)]), np.array([math.cos(q), -math.sin(q)]) * g
            w.panel("reloj@mediano", "hueco", [tuple(np.array([0, 35.0]) + v) for v in (n * a - d, n * b - d, n * b + d, n * a + d)], 0.16, OSCURO)
        # Las once y veintiocho, como en la foto.
        for q, r, g in ((math.radians(344), 0.85, 0.10), (math.radians(168), 1.30, 0.07)):
            n, d = np.array([math.sin(q), math.cos(q)]), np.array([math.cos(q), -math.sin(q)]) * g
            w.panel("reloj@grande", "hueco", [tuple(np.array([0, 35.0]) + v) for v in (n * -0.2 - d, n * r, n * -0.2 + d)], 0.18, OSCURO)
    # La caña de ocho caras, con nervios, y su cornisa.
    o.prisma("cuerpo", caña, 39.4, 47.0, tapa=False)
    for w in paredes(o, caña):
        for u in np.linspace(-w.largo / 2, w.largo / 2, 5)[:-1]:
            w.bloque("nervios@grande", u - 0.09, u + 0.09, 39.6, 45.2, 0.16, VIEJO)
        for u in (-0.95, 0.0, 0.95):
            w.panel("nervios@grande", "hueco", w.ojiva(u * 0.8, 45.3, 46.6, 0.55, 3), 0.05, (0.30, 0.24, 0.17))
    o.prisma("cornisas@grande", octogono(s, t, 3.95), 39.2, 39.6, BORDE)
    o.tronco("cuerpo", octogono(s, t, 3.7), octogono(s, t, 4.6), 47.0, 48.0, BORDE)
    o.prisma("cuerpo", octogono(s, t, 4.6), 48.0, 48.6, VIEJO)
    # La linterna, con ocho pilares, y la aguja calada.
    linterna = octogono(s, t, 2.9)
    o.prisma("cuerpo", linterna, 48.6, 55.6, MARES)
    for w in paredes(o, linterna):
        w.ventana(0, 49.4, 53.8, 1.35, "hueco", barras=False, marco=0.2)
        w.panel("cuerpo", "piedra_mares", [(-1.15, 54.0), (1.15, 54.0), (0, 56.8)], 0.22, CLARO)
    for p in octogono(s, t, 3.15):
        o.prisma("cuerpo", octogono(*p, 0.36), 48.6, 54.6, MARES)
        o.pinaculo(*p, 54.4, 3.2, 0.34, CLARO)
    pie, punta = octogono(s, t, 3.05), octogono(s, t, 0.30)
    o.tronco("cuerpo", pie, punta, 55.6, 71.4, CLARO)
    for k in range(8):
        a, b, a1, b1 = (np.array(q) for q in (pie[k], pie[(k + 1) % 8], punta[k], punta[(k + 1) % 8]))
        m = (a + b) / 2 - (s, t)
        m = m / np.hypot(*m)
        for i in range(9):
            y0, y1 = 0.05 + i * 0.1, 0.05 + i * 0.1 + 0.075
            en = lambda f, y: np.array([*(a + (b - a) * f) * (1 - y) + (a1 + (b1 - a1) * f) * y + m * 0.04, 55.6 + 15.8 * y])  # noqa: E731, B023
            medio = (y0 + y1) / 2
            o.cara("cuerpo", "hueco", [en(0.18, medio), en(0.5, y0), en(0.82, medio), en(0.5, y1)], (*m, 0.2), (0.30, 0.27, 0.22))
        for y in np.linspace(0.06, 0.92, 13):
            q = a * (1 - y) + a1 * y
            r = 0.17 * (1 - y * 0.5)
            o.prisma("remates@mediano", octogono(*q, r), 55.6 + 15.8 * y, 55.6 + 15.8 * y + 0.26, CLARO)
    o.prisma("cuerpo", octogono(s, t, 0.42), 71.2, 71.8, CLARO)
    o.prisma("cuerpo", octogono(s, t, 0.16), 71.8, 75.0, CLARO)
    for y, r in ((72.6, 0.42), (73.6, 0.3)):
        o.prisma("remates@grande", octogono(s, t, r), y, y + 0.35, CLARO)


def al_eje(p):
    """De metros desde el centro del dossier (este, norte) al eje de la iglesia."""
    d = np.array(p, float) * [1, -1] - CENTRO
    return np.c_[d @ A, d @ B]


def bajos(o):
    """Lo que rodea a la iglesia y es suyo, con la planta exacta del Catastro: sacristía, vicaría y capillas."""
    partes = json.loads((Path(__file__).parent / "zonas/dolors-planta.json").read_text())["parts"]
    norte, sur = (Polygon(al_eje(partes[k])).buffer(0) for k in ("part3", "part4"))
    norte = shapely.simplify(norte, 0.15)
    sur = shapely.simplify(sur, 0.15)
    # Al oeste el láser da 7 m; a lo largo de la nave manda la capilla, algo más estrecha.
    oeste = shapely.intersection(norte, shapely.box(-40, -40, 6, -6))
    o.prisma("cuerpo", oeste, 0, 7.2, color_tapa=(0.60, 0.55, 0.46))
    o.prisma("cuerpo", shapely.intersection(norte, shapely.box(6, -40, 33.4, 40)), 0, 7.4, color_tapa=(0.60, 0.55, 0.46))
    o.prisma("cuerpo", sur, 0, 11.6, (0.78, 0.63, 0.44), color_tapa=(0.62, 0.45, 0.31), cubierta="tejado_dolors")
    for g in shapely.get_parts(sur):
        v = np.array(g.exterior.coords)
        for a, b in zip(v[:-1], v[1:]):
            w = Pared(o, a, b, (0, 0))
            medio = w.medio + w.n * 0.3
            if w.largo < 4 or not shapely.disjoint(shapely.Point(medio), shapely.union(sur, norte)):
                continue
            for k in range(int(w.largo // 4.2)):
                u = -w.largo / 2 + (k + 0.5) * w.largo / int(w.largo // 4.2)
                for y, alto in ((1.4, 2.0), (5.4, 2.0)):
                    w.panel("huecos@grande", "hueco", [(u - 0.5, y), (u + 0.5, y), (u + 0.5, y + alto), (u - 0.5, y + alto)], 0.05, (0.23, 0.16, 0.11))
    return norte, sur


def choques():
    """Cajas con las que se choca: centro (x, altura, z), tamaño y giro, desde el pie del modelo."""
    giro = -math.degrees(RUMBO)
    cajas = [
        # s0, s1, t0, t1, altura
        (-1, 34.4, -NAVE, NAVE, 27.0), (6, 33.8, -12.9, -NAVE, 8.2), (6, 33.8, -10.9, -NAVE, 13.3), (6, 33.8, NAVE, 14.2, 8.2), (6, 33.8, NAVE, 10.9, 13.3),
        (34.0, 35.6, -7.4, 7.4, 26.6), (31.4, 38.3, -12.6, -6.6, 12.3), (31.4, 38.3, 6.6, 12.6, 17.0),
        (-5.6, 5.6, -17, 17, 26.0), (-3.6, 3.6, -20.5, 20.5, 26.0), (-9.0, 9.0, -20.5, 20.5, 12.0), (-5.0, 5.0, -24.0, 24.0, 12.0),
        (-16.0, 0, -6.4, 6.4, 26.0), (-18.4, -16.0, -3.4, 3.4, 26.0), (-17.0, 0, -9.8, 9.8, 11.6),
        (-CIMBORRIO, CIMBORRIO, -3.2, 3.2, 36.0), (-3.2, 3.2, -CIMBORRIO, CIMBORRIO, 36.0), (-5.4, 5.4, -5.4, 5.4, 36.0),
        (TORRE - 4.6, TORRE + 4.6, -4.6, 4.6, 48.0), (TORRE - 2.9, TORRE + 2.9, -2.9, 2.9, 56.0), (TORRE - 1.5, TORRE + 1.5, -1.5, 1.5, 65.0),
    ]
    for s0, s1, t0, t1, alto in cajas:
        x, z = suelo((s0 + s1) / 2, (t0 + t1) / 2)
        yield [x, alto / 2, z], [s1 - s0, alto, t1 - t0], giro


def en_cajas(planta, alto, paso=2.0):
    """Una planta irregular, en franjas de cajas a lo largo del eje."""
    s0, t0, s1, t1 = planta.bounds
    for a in np.arange(s0, s1, paso):
        tira = shapely.intersection(planta, shapely.box(a, t0 - 1, min(a + paso, s1), t1 + 1))
        for g in shapely.get_parts(tira):
            if g.geom_type != "Polygon" or g.area < 1.5:
                continue
            u0, v0, u1, v1 = g.bounds
            # Lo que cabe de verdad, sin asomar por las esquinas.
            largo = g.area / max(u1 - u0, 0.1)
            medio = g.centroid.y
            x, z = suelo((u0 + u1) / 2, medio)
            yield [x, alto / 2, z], [u1 - u0, alto, min(largo, v1 - v0)], -math.degrees(RUMBO)


def main():
    ciudad = Path(sys.argv[1])
    escena = Scene(MATERIALES)
    o = Obra(escena)
    norte, sur = bajos(o)
    nave(o)
    # Los brazos del crucero y la cabecera.
    cabecera(o, lambda a, b: (b, a), 5.7, 20.4, 4.6, 11.8, 3.4, (1, 2, 3))
    cabecera(o, lambda a, b: (b, -a), 5.7, 20.4, 4.6, 11.8, 3.4, (1, 2, 3))
    cabecera(o, lambda a, b: (-a, b), 6.4, 18.2, 4.4, 11.6, 0.6, (1, 3))
    cimborrio(o)
    fachada(o)
    campanario(o)
    (ciudad / "models").mkdir(parents=True, exist_ok=True)
    escena.write(ciudad / "models/dolors.glb")
    solidas = [*choques(), *en_cajas(norte, 7.2), *en_cajas(sur, 11.6)]
    r = lambda v: "[" + ", ".join(f"{q:.2f}" for q in v) + "]"  # noqa: E731
    lineas = ",\n".join(f"    {{ center = {r(c)}, size = {r(t)}, yaw_deg = {g:.1f} }}" for c, t, g in solidas)
    (ciudad / "scenery").mkdir(exist_ok=True)
    (ciudad / "scenery/d0_0.toml").write_text(
        "# Lo que se añade al centro de Manacor. Lo escribe tools/ciudades/manacor/dolors.py: no se edita a mano.\n\n"
        '[[group]]\nname = "Església dels Dolors"\n\n[[group.pieces]]\nkind = "model"\nfile = "dolors.glb"\n'
        f"at = {r(SITIO)}\nsolid = [\n{lineas},\n]\n")
    print(len(solidas), "cajas de choque")


if __name__ == "__main__":
    main()
