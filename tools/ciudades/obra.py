"""Piezas de obra para modelar un edificio que existe: muros con huecos de verdad, arcos, cornisas, tejados de teja,
torres redondas, balaustradas y cajas de choque. Lo usan los programas de cada ciudad (`tools/ciudades/<ciudad>/`).

Cada edificio se dibuja en su propio eje: `s` a lo largo, `t` a lo ancho (a la derecha de `s` visto desde arriba) e
`y` en altura desde el suelo de su sitio, en metros. El giro lo pone la pieza `model` al colocarlo ([`Obra.pieza`]).

Los colores van en sRGB y tiñen la textura. La piedra y la teja cambian solas de tono de un sitio a otro, por ruido
fijo: la misma obra sale siempre igual.
"""
import math
import shutil
import struct
from pathlib import Path

import mapbox_earcut
import numpy as np
import shapely
import zstandard
from shapely.geometry import Polygon

from glb import Scene

RAIZ = Path(__file__).resolve().parents[2]
MATERIALES = {
    "piedra_mares": {"tex": "mares", "arm": "mares", "nor": "mares", "rough": 0.95},
    "piedra_mamposteria": {"tex": "piedra", "arm": "piedra", "nor": "piedra", "rough": 0.95},
    "piedra_tosca": {"tex": "mamposteria_vieja", "arm": "mamposteria_vieja", "nor": "mamposteria_vieja", "rough": 0.95},
    "losa_clara": {"tex": "enlosado", "arm": "enlosado", "nor": "enlosado", "rough": 0.9},
    "losa_cantos": {"tex": "empedrado", "arm": "empedrado", "nor": "empedrado", "rough": 0.95},
    "tejado": {"tex": "teja", "arm": "teja", "nor": "teja", "rough": 0.9},
    "revoco": {"tex": "fachada", "arm": "fachada", "nor": "fachada", "rough": 0.95},
    "hormigon": {"tex": "hormigon", "arm": "hormigon", "nor": "hormigon", "rough": 0.95},
    "tablas": {"tex": "tablas", "arm": "tablas", "nor": "tablas", "rough": 0.85},
    "hueco": {"rough": 0.8},
    "vidrio": {"rough": 0.12},
    "hierro": {"rough": 0.55, "metal": 0.6},
    "pintura": {"rough": 0.88},
    "follaje": {"rough": 1.0},
}
# Metros que cubre una vuelta de cada textura.
CUBRE = {"piedra_mares": 3.2, "piedra_mamposteria": 3.0, "piedra_tosca": 3.0, "losa_clara": 4.0, "losa_cantos": 2.4, "tejado": 3.6, "revoco": 6.0, "hormigon": 1.4, "tablas": 1.2}
# Cuánto cambia el tono, cuánta mancha gris le sale y cuánto se ensucia al pie.
GASTADO = {
    "piedra_mares": (0.11, 0.55, 0.22), "piedra_mamposteria": (0.12, 0.25, 0.22), "piedra_tosca": (0.10, 0.22, 0.20), "losa_clara": (0.07, 0.15, 0.0), "losa_cantos": (0.08, 0.15, 0.0),
    "tejado": (0.20, 0.45, 0.0), "revoco": (0.07, 0.18, 0.28), "hormigon": (0.10, 0.2, 0.15),
}

OSCURO = (0.10, 0.10, 0.11)
VIDRIO = (0.16, 0.20, 0.25)
MADERA = (0.36, 0.25, 0.17)
VERDE = (0.20, 0.33, 0.25)
TEJA = (0.90, 1.00, 1.00)
# Hasta dónde bajan los muros para que la cuesta no deje rendijas (m).
CIMIENTO = -1.6


def ruido(p, lado, k=0):
    """Ruido suave de -1 a 1 en puntos (n, 3), con manchas de `lado` metros."""
    q = p / lado + 137.0 + 31.7 * k
    b = np.floor(q).astype(np.int64)
    f = q - b
    f = f * f * (3 - 2 * f)
    s = 0.0
    for i in (0, 1):
        for j in (0, 1):
            for l in (0, 1):
                n = (b[:, 0] + i) * 73856093 ^ (b[:, 1] + j) * 19349663 ^ (b[:, 2] + l) * 83492791 ^ k * 2654435761
                n = (n ^ (n >> 13)) * 1274126177 & 0xFFFFFFFF
                n = ((n ^ (n >> 16)) & 0xFFFF) / 65535.0
                s = s + n * (f[:, 0] if i else 1 - f[:, 0]) * (f[:, 1] if j else 1 - f[:, 1]) * (f[:, 2] if l else 1 - f[:, 2])
    return s * 2 - 1


def parte(t, largo):
    """Triángulos (n, 3, 3) partidos por la mitad de su lado mayor hasta que ninguno pase de `largo`."""
    listos = []
    while len(t):
        lados = np.linalg.norm(t - np.roll(t, -1, 1), axis=2)
        k = lados.argmax(1)
        grande = lados.max(1) > largo
        listos.append(t[~grande])
        t, k = t[grande], k[grande]
        if len(t):
            i = np.arange(len(t))
            a, b, c = t[i, k], t[i, (k + 1) % 3], t[i, (k + 2) % 3]
            m = (a + b) / 2
            t = np.concatenate([np.stack([a, m, c], 1), np.stack([m, b, c], 1)])
    return np.concatenate(listos) if listos else t


def triangula(g):
    """Triángulos (n, 3, 2) de un polígono, con sus huecos."""
    salida = []
    for q in shapely.get_parts(g):
        if q.geom_type != "Polygon" or q.area < 1e-5:
            continue
        aros = [np.array(r.coords)[:-1] for r in (q.exterior, *q.interiors)]
        v = np.concatenate(aros)
        i = mapbox_earcut.triangulate_float64(v, np.cumsum([len(a) for a in aros]).astype(np.uint32))
        salida.append(v[i.reshape(-1, 3)])
    return np.concatenate(salida) if salida else np.zeros((0, 3, 2))


class Obra:
    """Un edificio: sus mallas y sus cajas de choque. `que` es el nombre del trozo; con `@pequeno` y demás, solo se ve
    de cerca (`data/detalle.toml`). `alza`, lo que queda su altura cero por encima del relieve de su sitio."""

    def __init__(self, vejez=1.0, alza=0.0):
        self.e, self.vejez, self.alza, self.cajas = Scene(MATERIALES), vejez, alza, []
        # Lado mayor de los triángulos en los que cambia el tono (m), y manchas: ((s, t, y), (radio en cada eje), de 0 a 1).
        self.fino, self.manchas = 2.6, []
        # Altura a la que las paredes tocan el suelo: por ahí están más sucias.
        self.pisa = 0.0
        # Las bombillas de sus faroles, (s, t, y, lúmenes): se encienden de noche. Las pone `escena.escribe`.
        self.luces = []

    # ------------------------------------------------------------ mallas

    def triangulos(self, que, material, t, n, color):
        """Triángulos (k, 3, 3) en (s, t, y) que miran hacia `n`."""
        t = np.asarray(t, float).reshape(-1, 3, 3)[:, :, [0, 2, 1]]
        n = np.asarray(n, float)[[0, 2, 1]]
        n = n / np.linalg.norm(n)
        if not len(t):
            return
        c = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]) @ n
        t = t[np.abs(c) > 1e-9]
        c = c[np.abs(c) > 1e-9]
        t = np.where((c < 0)[:, None, None], t[:, ::-1], t)
        if material in GASTADO:
            t = parte(t, self.fino)
            if self.manchas:
                cerca = np.any([np.linalg.norm((t.mean(axis=1) - (s, y, z)) / (r[0], r[2], r[1]), axis=1) < 1.5 for (s, z, y), r, _ in self.manchas], axis=0)
                t = np.concatenate([t[~cerca], parte(t[cerca], self.fino * 0.45)])
        p = t.reshape(-1, 3)
        uv = (0, 0)
        if material in CUBRE:
            if material == "tejado" and abs(n[1]) < 0.999:
                u = np.array([0.0, 1.0, 0.0]) - n * n[1]
            else:
                u = np.cross([0.0, 1.0, 0.0], n) if abs(n[1]) < 0.9 else np.array([1.0, 0.0, 0.0]) - n * n[0]
            u = u / np.linalg.norm(u)
            uv = np.column_stack([p @ u, -(p @ np.cross(n, u))]) / CUBRE[material]
        self.e.mesh(que, material).add(p, n, uv, self.tono(p, n, color, material), np.arange(len(p)))

    def tono(self, p, n, color, material):
        c = np.broadcast_to(np.asarray(color, float), (len(p), 3))
        if material not in GASTADO:
            return c
        cambia, gris, pie = (k * self.vejez for k in GASTADO[material])
        claro = 1 + cambia * ruido(p, 5.5) + cambia * 0.6 * ruido(p, 2.3, 1)
        g = np.clip(ruido(p, 6.5, 2) * 1.6 + ruido(p, 2.9, 3) * 0.5, 0, 1) * gris
        medio = c.mean(1, keepdims=True) * np.array([0.90, 0.93, 0.94])
        c = (c * (1 - g[:, None]) + medio * g[:, None]) * claro[:, None]
        if abs(n[1]) < 0.5:
            c = c * (1 - pie * np.exp(-np.clip(p[:, 1] - self.pisa, 0, None) / 0.8))[:, None]
        for (s, t, y), radio, cuanto in self.manchas:
            d = np.linalg.norm((p - (s, y, t)) / (radio[0], radio[2], radio[1]), axis=1) + 0.35 * ruido(p, 0.8, 4)
            c = c * (1 - cuanto * np.clip(1.3 - d, 0, 1) * (0.7 + 0.5 * ruido(p, 0.35, 5)))[:, None]
        return np.clip(c, 0, 1)

    def cara(self, que, material, puntos, fuera, color):
        """Polígono convexo de puntos (s, t, y), visto desde el lado al que mira `fuera`."""
        p = np.asarray(puntos, float)
        n = sum(np.cross(p[k] - p[0], p[k + 1] - p[0]) for k in range(1, len(p) - 1))
        if np.linalg.norm(n) < 1e-9:
            return
        n = n if n @ np.asarray(fuera, float) >= 0 else -n
        self.triangulos(que, material, [[p[0], p[k], p[k + 1]] for k in range(1, len(p) - 1)], n, color)

    def tapa(self, que, material, planta, y, color, abajo=False):
        t = triangula(planta if hasattr(planta, "geom_type") else Polygon(planta))
        if len(t):
            self.triangulos(que, material, np.dstack([t, np.full(t.shape[:2], y)]), (0, 0, -1 if abajo else 1), color)

    def prisma(self, que, planta, y0, y1, color, material="piedra_mares", tapa=True, base=False, color_tapa=None, cubierta=None):
        """Planta (polígono en s, t) levantada de y0 a y1."""
        planta = planta if hasattr(planta, "geom_type") else Polygon(planta)
        for g in shapely.get_parts(planta):
            for aro in (g.exterior, *g.interiors) if g.geom_type == "Polygon" else ():
                v = np.array(aro.coords)[:-1]
                # Fuera del macizo, a la derecha si el aro va al revés que las agujas.
                gira = 1 if aro.is_ccw == (aro is g.exterior or aro.equals(g.exterior)) else -1
                for a, b in zip(v, np.roll(v, -1, 0)):
                    d = b - a
                    self.cara(que, material, [(*a, y0), (*b, y0), (*b, y1), (*a, y1)], (d[1] * gira, -d[0] * gira, 0), color)
        if tapa:
            self.tapa(que, cubierta or material, planta, y1, color_tapa or color)
        if base:
            self.tapa(que, material, planta, y0, color, abajo=True)

    def cornisa(self, que, planta, y, pasos, color, material="piedra_mares"):
        """Moldura alrededor de una planta: `pasos` son (alto, lo que sale), de abajo arriba."""
        planta = planta if hasattr(planta, "geom_type") else Polygon(planta)
        for alto, sale in pasos:
            self.prisma(que, planta.buffer(sale, join_style="mitre"), y, y + alto, color, material, base=True)
            y += alto
        return y

    def tronco(self, que, abajo, arriba, y0, y1, color, material="piedra_mares"):
        """De un polígono a otro con las mismas esquinas: chaflanes, agujas, tejados a varias aguas."""
        c = np.mean(abajo, 0)
        for k in range(len(abajo)):
            j = (k + 1) % len(abajo)
            m = (np.array(abajo[k]) + abajo[j]) / 2 - c
            p = [(*abajo[k], y0), (*abajo[j], y0), (*arriba[j], y1), (*arriba[k], y1)]
            self.cara(que, material, p[:3] if np.hypot(*(np.array(arriba[k]) - arriba[j])) < 1e-3 else p, (*m, 0.3), color)

    def torno(self, que, material, centro, perfil, color, n=24, desde=0.0, hasta=2 * math.pi, dentro=False):
        """Lo que sale de girar un perfil de (radio, y): torres redondas, cúpulas, bolas y columnas."""
        s, t = centro
        q = np.linspace(desde, hasta, n + 1)
        cs = np.column_stack([np.cos(q), np.sin(q)])
        cubre = CUBRE.get(material)
        for (r0, y0), (r1, y1) in zip(perfil[:-1], perfil[1:]):
            tramos = max(1, math.ceil(math.hypot(r1 - r0, y1 - y0) / 2.4)) if material in GASTADO else 1
            f = np.linspace(0, 1, tramos + 1)
            r, y = r0 + (r1 - r0) * f, y0 + (y1 - y0) * f
            nr, ny = y1 - y0, r0 - r1
            k = math.hypot(nr, ny)
            if k < 1e-9:
                continue
            nr, ny = nr / k, ny / k
            if dentro:
                nr, ny = -nr, -ny
            p = np.array([[s + cs[j, 0] * r[i], y[i], t + cs[j, 1] * r[i]] for i in range(tramos + 1) for j in range(n + 1)])
            nor = np.array([[cs[j, 0] * nr, ny, cs[j, 1] * nr] for i in range(tramos + 1) for j in range(n + 1)])
            largo = math.hypot(r1 - r0, y1 - y0)
            radio = max(r0, r1)
            uv = np.array([[q[j] * radio, -f[i] * largo] for i in range(tramos + 1) for j in range(n + 1)]) / cubre if cubre else (0, 0)
            if material == "tejado":
                uv = np.array([[f[i] * largo, q[j] * radio] for i in range(tramos + 1) for j in range(n + 1)]) / cubre
            idx = []
            for i in range(tramos):
                for j in range(n):
                    a, b, c, d = i * (n + 1) + j, i * (n + 1) + j + 1, (i + 1) * (n + 1) + j + 1, (i + 1) * (n + 1) + j
                    idx += [(a, c, b), (a, d, c)] if not dentro else [(a, b, c), (a, c, d)]
            idx = [v for v in idx if min(np.linalg.norm(p[v[0]] - p[v[1]]), np.linalg.norm(p[v[1]] - p[v[2]]), np.linalg.norm(p[v[2]] - p[v[0]])) > 1e-6]
            self.e.mesh(que, material).add(p, nor, uv, self.tono(p, np.zeros(3), color, material), idx)

    def barra(self, que, material, a, b, grueso, color, alto=None):
        """Listón de `a` a `b`, puntos (s, t, y). `grueso`, de lado; `alto`, del otro."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        d = (b - a) / max(np.linalg.norm(b - a), 1e-9)
        u = np.cross(d, (0, 0, 1) if abs(d[2]) < 0.95 else (1, 0, 0))
        u = u / np.linalg.norm(u) * grueso / 2
        v = np.cross(d, u)
        v = v / np.linalg.norm(v) * (alto or grueso) / 2
        e = [u + v, u - v, -u - v, -u + v]
        for k in range(4):
            i, j = e[k], e[(k + 1) % 4]
            self.cara(que, material, [a + i, a + j, b + j, b + i], i + j, color)
        for p, s in ((a, -d), (b, d)):
            self.cara(que, material, [p + q for q in e], s, color)

    # ------------------------------------------------------------ tejados

    def faldon(self, que, puntos, color=TEJA, grueso=0.16, canto=(0.80, 0.72, 0.62), debajo=True):
        """Paño de tejado: teja por encima, tabla por debajo y el canto a la vista."""
        p = np.asarray(puntos, float)
        self.cara(que, "tejado", p, (0, 0, 1), color)
        b = p - (0, 0, grueso)
        if debajo:
            self.cara(que, "tablas", b, (0, 0, -1), (0.46, 0.36, 0.27))
        c = p.mean(0)
        for i in range(len(p)):
            j = (i + 1) % len(p)
            m = (p[i] + p[j]) / 2 - c
            self.cara(que, "revoco", [b[i], b[j], p[j], p[i]], (m[0], m[1], 0), canto)

    def alero(self, a, b, fuera, color=(0.80, 0.62, 0.50), paso=0.27, que="tejas@pequeno"):
        """Las bocas de las tejas que asoman por el borde de un tejado, de `a` a `b` (s, t, y)."""
        a, b, f = np.asarray(a, float), np.asarray(b, float), np.array([*fuera, -0.28], float)
        largo = np.linalg.norm(b - a)
        d, f = (b - a) / largo, f / np.linalg.norm(f)
        arr = np.cross(d, f)
        arr = arr if arr[2] > 0 else -arr
        n = max(2, int(largo / paso))
        aro = [(math.cos(q) * 0.105, math.sin(q) * 0.105) for q in np.linspace(0, math.pi, 5)]
        for k in range(n):
            c = a + d * (k + 0.5) * largo / n + arr * 0.0
            tono = np.array(color) * (0.86 + 0.28 * ((k * 7919) % 13) / 13)
            for (x0, y0), (x1, y1) in zip(aro[:-1], aro[1:]):
                p0, p1 = c + d * x0 + arr * y0, c + d * x1 + arr * y1
                self.cara(que, "pintura", [p0 - f * 0.25, p1 - f * 0.25, p1 + f * 0.12, p0 + f * 0.12], d * (x0 + x1) + arr * (y0 + y1), tono)
            self.cara(que, "pintura", [c + d * x + arr * y + f * 0.12 for x, y in aro], f, np.array(color) * 0.45)

    def dos_aguas(self, que, s0, s1, t0, t1, alero, cumbre, a_lo_largo="s", vuelo=0.35, testero="piedra_mares", color_testero=None, color=TEJA, en=None, tejas=True):
        """Tejado a dos aguas sobre un rectángulo, con la cumbrera en `en` (por defecto, en medio) y sus testeros."""
        g = (lambda a, b, y: (a, b, y)) if a_lo_largo == "s" else (lambda a, b, y: (b, a, y))
        l0, l1, w0, w1 = (s0, s1, t0, t1) if a_lo_largo == "s" else (t0, t1, s0, s1)
        m = (w0 + w1) / 2 if en is None else en
        for w, lado in ((w0, -1), (w1, 1)):
            baja = (cumbre - alero) / abs(w - m) * vuelo
            q = [g(l0 - 0.12, w + lado * vuelo, alero - baja), g(l1 + 0.12, w + lado * vuelo, alero - baja), g(l1 + 0.12, m, cumbre), g(l0 - 0.12, m, cumbre)]
            self.faldon(que, [np.add(p, (0, 0, 0.16)) for p in q], color)
            if tejas:
                self.alero(np.add(q[0], (0, 0, 0.16)), np.add(q[1], (0, 0, 0.16)), g(0, lado, 0)[:2])
        self.barra(que, "tejado", g(l0 - 0.15, m, cumbre + 0.18), g(l1 + 0.15, m, cumbre + 0.18), 0.26, np.array(color) * 0.95, 0.16)
        for l, lado in ((l0, -1), (l1, 1)):
            if color_testero is not None:
                self.cara(que, testero, [g(l, w0, alero), g(l, w1, alero), g(l, m, cumbre)], g(lado, 0, 0), color_testero)

    def dos_aguas_de(self, que, esquinas, alero, cumbre, vuelo=0.35, testero="piedra_mares", color_testero=None, color=TEJA, tejas=True):
        """Como `dos_aguas`, sobre cuatro esquinas cualesquiera (s, t): los aleros van de la primera a la segunda y de la
        tercera a la cuarta. Con `cumbre` igual a (y, y), un solo faldón: la altura de cada alero."""
        a, b, c, d = (np.array(p, float) for p in esquinas)
        centro = (a + b + c + d) / 4
        aguas = [(a, b, (b + c) / 2, (d + a) / 2), (c, d, (d + a) / 2, (b + c) / 2)]
        if isinstance(cumbre, tuple):
            aguas, alero, cumbre = [(a, b, c, d)], cumbre[0], cumbre[1]
        for p, q, r, u in aguas:
            f = (p + q) / 2 - (r + u) / 2
            ancho = np.hypot(*f)
            f = f / ancho
            l = (q - p) / np.hypot(*(q - p)) * 0.12
            baja = (cumbre - alero) / ancho * vuelo
            v = [(*(p + f * vuelo - l), alero - baja + 0.16), (*(q + f * vuelo + l), alero - baja + 0.16), (*(r + l), cumbre + 0.16), (*(u - l), cumbre + 0.16)]
            self.faldon(que, v, color)
            if tejas and vuelo:
                self.alero(v[0], v[1], f)
        m, n = (aguas[0][3], aguas[0][2]) if len(aguas) == 2 else (d, c)
        if len(aguas) == 2:
            self.barra(que, "tejado", (*m, cumbre + 0.18), (*n, cumbre + 0.18), 0.26, np.array(color) * 0.95, 0.16)
        if color_testero is not None:
            # Lo que queda de pared entre los aleros y la teja.
            panos = [(d, a, m), (b, c, n)] if len(aguas) == 2 else [(a, d, d), (b, c, c), (d, c, c, d)]
            for p, q, *r in panos:
                fuera = (p + q) / 2 - centro
                self.cara(que, testero, [(*p, alero), (*q, alero), *((*v, cumbre) for v in r)], (*fuera, 0), color_testero)

    # ------------------------------------------------------------ choques y colocación

    def choca(self, s0, s1, t0, t1, alto, y0=0.0, giro=0.0):
        """Caja con la que se choca. `giro`, el suyo, en grados como `yaw_deg`."""
        self.cajas.append(((s0 + s1) / 2, y0 + (alto - y0) / 2, (t0 + t1) / 2, s1 - s0, alto - y0, t1 - t0, giro))

    def choca_planta(self, planta, alto, y0=0.0, paso=2.0):
        """Una planta irregular, en franjas de cajas a lo largo del eje."""
        planta = planta if hasattr(planta, "geom_type") else Polygon(planta)
        s0, t0, s1, t1 = planta.bounds
        n = max(1, round((s1 - s0) / paso))
        for a, b in zip(np.linspace(s0, s1, n + 1)[:-1], np.linspace(s0, s1, n + 1)[1:]):
            for g in shapely.get_parts(shapely.intersection(planta, shapely.box(a, t0 - 1, b, t1 + 1))):
                if g.geom_type == "Polygon" and g.area > 0.4:
                    u0, _, u1, _ = g.bounds
                    m, h = g.centroid.y, g.area / max(u1 - u0, 0.1) / 2
                    self.choca(u0, u1, m - h, m + h, alto, y0)

    def texturas(self):
        """Los nombres de las que usa."""
        return {MATERIALES[m]["tex"] for (_, m), malla in self.e.meshes.items() if malla.k and "tex" in MATERIALES[m]}

    def pieza(self, fichero, at, yaw_deg):
        """El trozo de `scenery/*.toml` que la coloca."""
        r = lambda v: "[" + ", ".join(f"{q:.2f}" for q in v) + "]"  # noqa: E731
        cajas = "".join(f"    {{ center = {r((s, h, t))}, size = {r((a, b, c))}" + (f", yaw_deg = {g:.1f}" if g else "") + " },\n" for s, h, t, a, b, c, g in self.cajas)
        alza = f"y = {self.alza:.2f}\n" if self.alza else ""
        return f'[[group.pieces]]\nkind = "model"\nfile = "{fichero}"\nat = {r(at)}\n{alza}yaw_deg = {yaw_deg:.2f}\nsolid = [\n{cajas}]\n'

    def escribe(self, ruta):
        ruta.parent.mkdir(parents=True, exist_ok=True)
        self.e.write(ruta)


class Pared:
    """Un paño visto de frente: `u` a lo largo desde su mitad, `y` en altura y `sale` hacia fuera."""

    def __init__(self, obra, a, b, fuera_de=None):
        """De `a` a `b`, en (s, t). Mira al lado contrario de `fuera_de`; sin él, a la izquierda de a→b."""
        self.o, self.a, self.b = obra, np.array(a, float), np.array(b, float)
        d = self.b - self.a
        self.largo = float(np.hypot(*d))
        self.d = d / self.largo
        self.n = np.array([self.d[1], -self.d[0]])
        self.medio = (self.a + self.b) / 2
        if fuera_de is not None and self.n @ (self.medio - np.array(fuera_de)) < 0:
            self.n = -self.n

    def p(self, u, y, sale=0.0):
        return (*(self.medio + self.d * u + self.n * sale), y)

    def de(self, s, t):
        """La `u` que le toca a un punto (s, t)."""
        return float((np.array([s, t]) - self.medio) @ self.d)

    def _en(self, uy, sale):
        """Puntos (…, 2) del paño, a (…, 3) de la obra."""
        uy = np.asarray(uy, float)
        q = self.medio + self.d * uy[..., :1] + self.n * sale
        return np.concatenate([q, uy[..., 1:]], -1)

    def panel(self, que, material, forma, sale, color):
        """Superficie lisa, sin canto."""
        g = forma if hasattr(forma, "geom_type") else Polygon(forma)
        self.o.triangulos(que, material, self._en(triangula(g), sale), (*self.n, 0), color)

    def placa(self, que, material, forma, desde, sale, color):
        """Relieve de cualquier forma, con su canto: molduras, tracerías, letras."""
        g = forma if hasattr(forma, "geom_type") else Polygon(forma)
        self.panel(que, material, g, sale, color)
        for q in shapely.get_parts(g):
            if q.geom_type == "Polygon":
                q = shapely.geometry.polygon.orient(q)
                for aro in (q.exterior, *q.interiors):
                    self._canto(que, material, np.array(aro.coords), desde, sale, color, 1)

    def _canto(self, que, material, v, s0, s1, color, lado):
        for (u0, y0), (u1, y1) in zip(v[:-1], v[1:]):
            f = self.d * (y1 - y0) * lado
            self.o.cara(que, material, [self.p(u0, y0, s0), self.p(u1, y1, s0), self.p(u1, y1, s1), self.p(u0, y0, s1)], (*f, -(u1 - u0) * lado), color)

    def bloque(self, que, u0, u1, y0, y1, sale, color, material="piedra_mares", desde=0.0):
        self.placa(que, material, shapely.box(u0, y0, u1, y1), desde, sale, color)

    def muro(self, que, y0, y1, huecos=(), color=(1, 1, 1), material="piedra_mares", perfil=None, sale=0.0):
        """El paño entero con sus huecos abiertos. `perfil`, si no es un rectángulo."""
        g = Polygon(perfil) if perfil is not None else shapely.box(-self.largo / 2, y0, self.largo / 2, y1)
        if huecos:
            g = g.difference(shapely.union_all([Polygon(h["forma"]) for h in huecos]))
        self.panel(que, material, g, sale, color)
        for h in huecos:
            v = shapely.geometry.polygon.orient(Polygon(h["forma"])).exterior.coords
            self._canto(que, h.get("jamba", material), np.array(v), sale - h["hondo"], sale, h.get("color_jamba", color), -1)
            if h.get("fondo"):
                self.panel(h.get("que", que), h["fondo"], h["forma"], sale - h["hondo"], h.get("color", OSCURO))

    def aro(self, que, forma, ancho, sale, color, material="piedra_mares", desde=0.0, pie=None, dentro=0.0):
        """Moldura que sigue un arco por fuera; por debajo de `pie` no hay."""
        g = Polygon(forma)
        m = g.buffer(ancho, join_style="mitre").difference(g.buffer(-dentro) if dentro else g)
        if pie is not None:
            u0, _, u1, y1 = m.bounds
            m = m.intersection(shapely.box(u0 - 1, pie, u1 + 1, y1 + 1))
        self.placa(que, material, m, desde, sale, color)

    def ventana(self, u, y0, y1, ancho, hondo=0.28, postigos=None, forma="recto", marco=(0.42, 0.30, 0.22), abiertos=True):
        """Hueco con su ventana de madera. Devuelve el hueco, para `muro`; los postigos (color) se dibujan ya."""
        f = arco(u, y0, y1, ancho, forma)
        g = Polygon(f)
        self.panel("ventanas", "vidrio", g, -hondo + 0.02, VIDRIO)
        hojas = g.difference(g.buffer(-0.07)).union(shapely.box(u - 0.04, y0, u + 0.04, y1).intersection(g))
        for y in np.arange(y0 + 0.62, y1 - 0.3, 0.62):
            hojas = hojas.union(shapely.box(u - ancho / 2, y - 0.02, u + ancho / 2, y + 0.02).intersection(g))
        self.placa("carpinteria@mediano", "pintura", hojas, -hondo + 0.02, -hondo + 0.08, marco)
        self.bloque("molduras@mediano", u - ancho / 2 - 0.12, u + ancho / 2 + 0.12, y0 - 0.12, y0, 0.09, (0.95, 0.95, 0.92))
        if postigos is not None:
            m = ancho / 2
            for k in (-1, 1):
                if abiertos:
                    a, b, s0, s1 = (u + k * m, u + k * (m + m * 0.98), 0.02, 0.07) if k > 0 else (u - m * 1.98, u - m, 0.02, 0.07)
                else:
                    a, b, s0, s1 = (u + 0.01, u + m, -0.12, -0.06) if k > 0 else (u - m, u - 0.01, -0.12, -0.06)
                self.bloque("postigos@grande", a, b, y0 + 0.02, y1 - 0.02, s1, postigos, "pintura", desde=s0)
                for y in np.arange(y0 + 0.12, y1 - 0.16, 0.085):
                    # Cada lama, un listón inclinado: por abajo sale más.
                    l = [self.p(a + 0.06, y, s1 + 0.028), self.p(b - 0.06, y, s1 + 0.028), self.p(b - 0.06, y + 0.075, s1 + 0.004), self.p(a + 0.06, y + 0.075, s1 + 0.004)]
                    self.o.cara("lamas@menudo", "pintura", l, (*self.n, 0.3), np.array(postigos) * 1.12)
        return {"forma": f, "hondo": hondo}

    def puerta(self, u, y0, y1, ancho, forma="medio", hondo=0.35, color=MADERA, clavos=True):
        """Portal con dos hojas de tablas. Devuelve el hueco, para `muro`."""
        f = arco(u, y0, y1, ancho, forma)
        g = Polygon(f)
        self.panel("puertas", "tablas", g, -hondo, color)
        for y in (y0 + 0.35, (y0 + y1) / 2, y1 - ancho * (0.5 if forma != "recto" else 0.12)):
            self.placa("puertas@mediano", "tablas", shapely.box(u - ancho / 2, y - 0.09, u + ancho / 2, y + 0.09).intersection(g), -hondo, -hondo + 0.05, np.array(color) * 0.85)
        self.placa("puertas@mediano", "tablas", shapely.box(u - 0.035, y0, u + 0.035, y1).intersection(g), -hondo, -hondo + 0.07, np.array(color) * 0.7)
        if clavos:
            for y in np.arange(y0 + 0.35, y1 - ancho * 0.45, 0.45):
                for x in np.linspace(-ancho / 2 + 0.18, ancho / 2 - 0.18, max(4, int(ancho / 0.3))):
                    self.bloque("clavos@menudo", u + x - 0.025, u + x + 0.025, y - 0.025, y + 0.025, -hondo + 0.09, (0.12, 0.11, 0.10), "hierro", desde=-hondo)
        return {"forma": f, "hondo": hondo}

    def balaustrada(self, y, alto=0.95, paso=0.34, sale=0.0, fondo=0.26, color=(1, 1, 1), pilares=2.6, material="piedra_mares"):
        """Pretil de balaustres, con sus dos barandas y un pilar cada tanto. `sale`, su cara de fuera."""
        h = self.largo / 2
        for a, b in ((0, 0.14), (alto - 0.16, alto)):
            self.bloque("cornisas@grande", -h, h, y + a, y + b, sale, color, material, desde=sale - fondo)
            self._reves("cornisas@grande", -h, h, y + a, y + b, sale - fondo, color, material)
        n = max(1, round(self.largo / pilares))
        for u in np.linspace(-h, h, n + 1):
            u = min(max(u, -h + 0.14), h - 0.14)
            self.bloque("cornisas@grande", u - 0.14, u + 0.14, y, y + alto, sale + 0.02, color, material, desde=sale - fondo - 0.02)
            self._reves("cornisas@grande", u - 0.14, u + 0.14, y, y + alto, sale - fondo - 0.02, color, material)
        for u in np.linspace(-h, h, max(2, int(self.largo / paso)) + 1)[1:-1]:
            c = self.medio + self.d * u + self.n * (sale - fondo / 2)
            m = y + alto * 0.42
            self.o.torno("balaustres@mediano", material, c, [(0.05, y + 0.14), (0.09, m), (0.045, y + alto * 0.70), (0.06, y + alto - 0.16)], color, 6)

    def _reves(self, que, u0, u1, y0, y1, sale, color, material="piedra_mares"):
        self.o.cara(que, material, [self.p(u0, y0, sale), self.p(u1, y0, sale), self.p(u1, y1, sale), self.p(u0, y1, sale)], (*-self.n, 0), color)


def arco(u, y0, y1, ancho, forma="medio", n=8):
    """Contorno de un hueco: `recto`, `medio` punto, `carpanel` (medio punto aplastado), `rebajado` u `ojiva`."""
    h = ancho / 2
    if forma == "recto":
        return [(u - h, y0), (u + h, y0), (u + h, y1), (u - h, y1)]
    if forma == "medio":
        c = y1 - h
        arriba = [(u + h * math.cos(q), c + h * math.sin(q)) for q in np.linspace(0, math.pi, 2 * n + 1)]
    elif forma == "carpanel":
        f = ancho * 0.40
        arriba = [(u + h * math.cos(q), y1 - f + f * math.sin(q)) for q in np.linspace(0, math.pi, 2 * n + 1)]
    elif forma == "rebajado":
        f = ancho * 0.24
        r = (h * h + f * f) / (2 * f)
        q0 = math.asin(h / r)
        arriba = [(u + r * math.sin(q), y1 - r + r * math.cos(q)) for q in np.linspace(q0, -q0, 2 * n + 1)]
    else:
        f = min(ancho * 0.86, (y1 - y0) * 0.7)
        k = f / (ancho * math.sin(math.pi / 3))
        lado = [(-h + ancho * math.cos(q), y1 - f + ancho * math.sin(q) * k) for q in np.linspace(0, math.pi / 3, n + 1)]
        arriba = [(u + x, y) for x, y in lado] + [(u - x, y) for x, y in lado[-2::-1]]
    return [(u - h, y0), (u + h, y0)] + arriba


def paredes(obra, planta):
    """Los paños de una planta (polígono o lista de esquinas), mirando hacia fuera."""
    v = np.array(shapely.geometry.polygon.orient(planta if hasattr(planta, "geom_type") else Polygon(planta)).exterior.coords)[:-1]
    # En sentido contrario a las agujas en (s, t): fuera queda a la derecha.
    return [Pared(obra, a, b) for a, b in zip(v, np.roll(v, -1, 0))]


def rect(s0, s1, t0, t1):
    return Polygon([(s0, t0), (s1, t0), (s1, t1), (s0, t1)])


def poligono(s, t, r, n=8, giro=22.5):
    """Polígono regular. `r`: del centro a las caras."""
    k = r / math.cos(math.pi / n)
    return [(s + k * math.cos(math.radians(giro + 360 / n * i)), t + k * math.sin(math.radians(giro + 360 / n * i))) for i in range(n)]


def copia_texturas(ciudad, obras):
    """Las texturas propias que usan los modelos, junto a ellos (`models/tex/`)."""
    destino = ciudad / "models/tex"
    destino.mkdir(parents=True, exist_ok=True)
    for nombre in sorted(set().union(*(o.texturas() for o in obras))):
        for mapa in ("albedo", "arm", "nor"):
            shutil.copy2(RAIZ / f"assets/materials/propios/{nombre}_{mapa}.ktx2", destino / f"{nombre}_{mapa}.ktx2")


def huecos_regulares(w, filas, paso, margen=1.6, postigos=None, salta=(), hondo=0.26, forma="recto", abiertos=True):
    """Ventanas en filas a lo largo de un paño: `filas` son (alféizar, dintel, ancho); `salta`, tramos (u0, u1) sin ellas."""
    libre = w.largo - 2 * margen
    if libre < 0.8:
        return []
    n = max(1, round(libre / paso))
    salida = []
    for k in range(n):
        u = -w.largo / 2 + margen + (k + 0.5) * libre / n
        for y0, y1, ancho in filas:
            if not any(a - ancho / 2 < u < b + ancho / 2 and y0 < c for a, b, c in salta):
                salida.append(w.ventana(u, y0, y1, ancho, hondo, postigos, forma, abiertos=abiertos))
    return salida


def cuatro_aguas(o, que, s0, s1, t0, t1, alero, cumbre, vuelo=0.45, color=TEJA, tejas=True):
    """Tejado de cuatro faldones sobre un rectángulo, con la cumbrera a lo largo de su lado mayor."""
    a, b, c, d = s0 - vuelo, s1 + vuelo, t0 - vuelo, t1 + vuelo
    m = min(b - a, d - c) / 2
    p, q = ((a + m, (c + d) / 2), (b - m, (c + d) / 2)) if b - a >= d - c else (((a + b) / 2, c + m), ((a + b) / 2, d - m))
    e = [(a, c), (b, c), (b, d), (a, d)]
    P, Q, E = (*p, cumbre), (*q, cumbre), [(*v, alero) for v in e]
    largo = b - a >= d - c
    caras = [((E[0], E[1], Q, P), (0, -1)), ((E[1], E[2], Q), (1, 0)), ((E[2], E[3], P, Q), (0, 1)), ((E[3], E[0], P), (-1, 0))] if largo else [((E[0], E[1], P), (0, -1)), ((E[1], E[2], Q, P), (1, 0)), ((E[2], E[3], Q), (0, 1)), ((E[3], E[0], P, Q), (-1, 0))]
    for f, n in caras:
        o.cara(que, "tejado", f, (*n, 4), color)
        i, j = f[0], f[1]
        o.cara(que, "revoco", [(*i[:2], alero - 0.14), (*j[:2], alero - 0.14), j, i], (*n, 0), (0.80, 0.72, 0.62))
        if tejas:
            o.alero(i, j, n)
    o.cara(que, "tablas", [(*v, alero - 0.14) for v in e], (0, 0, -1), (0.46, 0.36, 0.27))
    for i, j in ((P, Q), (E[0], P), (E[3], P), (E[1], Q if largo else P), (E[2], Q)) if largo else ((P, Q), (E[0], P), (E[1], P), (E[2], Q), (E[3], Q)):
        o.barra(que, "tejado", np.add(i, (0, 0, 0.05)), np.add(j, (0, 0, 0.05)), 0.24, np.array(color) * 0.96, 0.14)


def casa(o, que, s0, s1, t0, t1, alero, cumbre, filas, color, material="revoco", suelo=0.0, postigos=None, paso=3.6, puertas=(), ciegos="", cuatro=False, cornisa=(1.0, 0.98, 0.94), choque=True):
    """Una casa rectangular con sus ventanas y su tejado. `suelo` y `alero`, alturas del modelo; `filas`, sus ventanas
    contadas desde `suelo`; `puertas` son (lado, posición de -1 a 1, alto, ancho, forma), y `ciegos`, los lados sin nada:
    `n`, `s`, `e`, `o` para t0, t1, s1 y s0."""
    for w in paredes(o, rect(s0, s1, t0, t1)):
        lado = "n" if w.n[1] < -0.5 else "s" if w.n[1] > 0.5 else "e" if w.n[0] > 0.5 else "o"
        huecos = []
        for l, u, alto, ancho, forma in puertas:
            if l == lado:
                # La posición crece con s o con t, no según se mire.
                x = u * w.largo / 2 * (w.d.sum() if abs(w.d.sum()) > 0.5 else 1)
                h = w.puerta(float(x), suelo + 0.05, suelo + alto, ancho, forma, 0.3)
                huecos.append(h)
                w.aro(que, h["forma"], 0.2, 0.05, cornisa, pie=suelo + 0.05)
        tapados = [(h["forma"][0][0] - 0.3, h["forma"][1][0] + 0.3, h["forma"][2][1] + 1.0) for h in huecos]
        if lado not in ciegos:
            huecos += huecos_regulares(w, [(suelo + a, suelo + b, c) for a, b, c in filas], paso, 1.3, postigos, tapados)
        w.muro(que, suelo + CIMIENTO, alero, huecos, color, material)
        w.bloque(que, -w.largo / 2, w.largo / 2, alero - 0.22, alero, 0.13, cornisa)
    if cuatro:
        cuatro_aguas(o, que, s0, s1, t0, t1, alero + 0.12, cumbre)
    else:
        largo = "s" if s1 - s0 >= t1 - t0 else "t"
        o.dos_aguas(que, s0, s1, t0, t1, alero, cumbre, a_lo_largo=largo, testero=material, color_testero=color)
    if choque:
        o.choca(s0, s1, t0, t1, (alero + cumbre) / 2, min(suelo, 0) - 0.5)


def cipres(o, s, t, alto, suelo=0.0, que="cipreses"):
    """Un ciprés: huso oscuro cubierto de penachos que suben pegados al tronco."""
    g = np.random.default_rng(int(abs(s * 7919 + t * 104729) * 10) % 2**32)
    radio = lambda h: alto * 0.105 * np.interp(h, [0.0, 0.05, 0.12, 0.35, 0.6, 0.85, 1.0], [0.15, 0.45, 0.85, 1.0, 0.82, 0.42, 0.03])  # noqa: E731
    o.torno(que, "follaje", (s, t), [(float(radio(h)) * 0.80, suelo + h * alto * 0.97) for h in np.linspace(0, 1, 9)], (0.13, 0.17, 0.09), 8)
    o.torno(que, "follaje", (s, t), [(0.13, suelo - 0.3), (0.11, suelo + alto * 0.08)], (0.30, 0.25, 0.20), 6)
    n = int(230 * alto)
    h = 1 - np.sqrt(g.random(n) * 0.98 + 0.0)
    q, r = g.random(n) * 2 * np.pi, radio(h)
    # Más bultos que un huso perfecto: cada ciprés tiene sus ramas.
    r = r * (1 + 0.13 * np.sin(q * 3 + h * 9 + s) + 0.10 * np.sin(q * 5 - h * 17 + t))
    fuera, lado = np.c_[np.cos(q), np.zeros(n), np.sin(q)], np.c_[-np.sin(q), np.zeros(n), np.cos(q)]
    sube = np.array([0.0, 1.0, 0.0])
    largo, ancho = (0.22 + 0.030 * alto + 0.30 * g.random(n))[:, None], (0.040 + 0.055 * g.random(n))[:, None]
    pie = np.array([s, suelo, t]) + fuera * r[:, None] * 0.72 + sube * (h * alto * 0.93)[:, None]
    gira = lado * (g.random(n)[:, None] - 0.5) * 0.5
    punta = pie + (sube + fuera * 0.10 + gira) * largo + fuera * r[:, None] * 0.22
    medio = (pie * 0.55 + punta * 0.45) + fuera * r[:, None] * 0.18
    p = np.stack([pie, medio + lado * ancho, punta, medio - lado * ancho], 1).reshape(-1, 3)
    nor = fuera + sube * 0.35 + lado * (g.random(n)[:, None] - 0.5) * 0.9
    nor = np.repeat(nor / np.linalg.norm(nor, axis=1)[:, None], 4, 0)
    tono = np.array([0.215, 0.275, 0.150]) * (0.62 + 0.75 * g.random(n))[:, None] + np.array([0.03, 0.02, 0.0]) * g.random(n)[:, None]
    k = np.arange(n)[:, None] * 4
    c = np.cross(p[1::4] - p[0::4], p[2::4] - p[0::4])
    dentro = (np.einsum("ij,ij->i", c, fuera) < 0)[:, None]
    a = np.where(dentro, k + [0, 2, 1], k + [0, 1, 2])
    b = np.where(dentro, k + [0, 3, 2], k + [0, 2, 3])
    o.e.mesh(que, "follaje").add(p, nor, (0, 0), np.repeat(tono, 4, 0), np.concatenate([a, b]).ravel())


class Relieve:
    """Las alturas del municipio ya escrito (`territorio/a_*.zst`), cada 2 m."""

    def __init__(self, ciudad):
        self.t = {}
        for f in sorted((ciudad / "territorio").glob("a_*.zst")):
            crudo, i, n = zstandard.ZstdDecompressor().decompress(f.read_bytes(), max_output_size=1 << 26), 0, 129 * 129
            while i < len(crudo):
                x, z, base = struct.unpack_from("<hhi", crudo, i)
                b = np.frombuffer(crudo, np.uint8, 2 * n, i + 8).astype(np.uint16)
                u = np.cumsum(b[:n] | (b[n:] << 8), dtype=np.uint16)
                self.t[x, z] = (u.astype(float) + base).reshape(129, 129) / 100
                i += 8 + 2 * n

    def alto(self, x, z):
        k = (math.floor(x / 256), math.floor(z / 256))
        if k not in self.t:
            return 0.0
        u, v = (x - k[0] * 256) / 2, (z - k[1] * 256) / 2
        j, i = min(int(u), 127), min(int(v), 127)
        a, b, h = u - j, v - i, self.t[k]
        return float((h[i, j] * (1 - a) + h[i, j + 1] * a) * (1 - b) + (h[i + 1, j] * (1 - a) + h[i + 1, j + 1] * a) * b)

    def sitio(self, at, rumbo):
        """`(s, t) -> y`: lo que sube el suelo respecto al del sitio, en el eje de un edificio."""
        c, s, cero = math.cos(math.radians(rumbo)), math.sin(math.radians(rumbo)), self.alto(*at)
        return lambda a, b: self.alto(at[0] + a * c - b * s, at[1] + a * s + b * c) - cero


def manto(o, que, material, planta, suelo, alza, color, paso=2.0, canto=0.25):
    """Un suelo que sigue la cuesta: la `planta`, a `alza` m sobre `suelo(s, t)`, con su canto."""
    planta = planta if hasattr(planta, "geom_type") else Polygon(planta)
    s0, t0, s1, t1 = planta.bounds
    y = lambda p: [(a, b, suelo(a, b) + alza) for a, b in p]  # noqa: E731
    for a in np.arange(s0, s1, paso):
        for b in np.arange(t0, t1, paso):
            t = triangula(shapely.intersection(planta, shapely.box(a, b, a + paso, b + paso)))
            for q in t:
                o.cara(que, material, y(q), (0, 0, 1), color)
    for g in shapely.get_parts(planta) if canto else ():
        for aro in (g.exterior, *g.interiors):
            v = np.array(shapely.segmentize(aro, paso).coords)
            # Fuera del macizo queda a la derecha si el aro va en contra de las agujas.
            gira = 1 if aro.is_ccw == aro.equals(g.exterior) else -1
            for p, q in zip(y(v[:-1]), y(v[1:])):
                o.cara(que, material, [np.subtract(p, (0, 0, canto)), np.subtract(q, (0, 0, canto)), q, p], ((q[1] - p[1]) * gira, (p[0] - q[0]) * gira, 0), color)


def tapia(o, puntos, suelo, alto, color, material="piedra_mamposteria", grueso=0.45, que="tapias", remate=(0.95, 0.93, 0.88), choque=True):
    """Muro bajo a lo largo de una línea, escalonado con la cuesta, con su albardilla."""
    for a, b in zip(puntos[:-1], puntos[1:]):
        a, b = np.array(a, float), np.array(b, float)
        largo = np.hypot(*(b - a))
        d, n = (b - a) / largo, max(1, round(largo / 4))
        lado = np.array([-d[1], d[0]]) * grueso / 2
        for k in range(n):
            p, q = a + (b - a) * k / n, a + (b - a) * (k + 1) / n
            y0, y1 = sorted((suelo(*p), suelo(*q)))
            planta = Polygon([p - lado, q - lado, q + lado, p + lado])
            o.prisma(que, planta, y0 - 0.8, y1 + alto, color, material, tapa=False)
            o.prisma(que, planta.buffer(0.05, join_style="mitre"), y1 + alto, y1 + alto + 0.10, remate, base=True)
            if choque:
                m = (p + q) / 2
                # Una caja gira al revés que los ángulos del plano (x, z).
                l = largo / n / 2
                o.choca(m[0] - l, m[0] + l, m[1] - grueso / 2, m[1] + grueso / 2, y1 + alto + 0.1, y0 - 0.5, -math.degrees(math.atan2(d[1], d[0])))
