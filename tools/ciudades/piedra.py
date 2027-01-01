"""Piedra sin labrar: paredes en seco, roca viva y piedras sueltas."""
import math

import numpy as np
from shapely.geometry import Polygon

from obra import CUBRE

_CUBO = [((1, 0, 0), (0, 1, 0)), ((-1, 0, 0), (0, 1, 0)), ((0, 1, 0), (1, 0, 0)), ((0, -1, 0), (1, 0, 0)), ((0, 0, 1), (1, 0, 0))]


def roca(o, que, centro, radios, color, semilla, giro=0.0, material="piedra_mares", redonda=0.45, rugosa=0.16, n=3):
    """Una piedra: un cubo gastado, sin la cara de abajo. `centro` (s, t, y) es el de su base; `radios`, lo que mide a cada
    lado y lo que sube; `redonda`, de 0 (sillar) a 1 (canto rodado)."""
    g = np.random.default_rng(semilla)
    # El ruido va por la esquina, no por la cara: así no se abren juntas entre caras.
    k = np.round(g.normal(size=(n + 2, n + 2, n + 2, 3)) * rugosa, 3)
    q = math.radians(giro)
    r = np.array(radios, float)
    e = np.linspace(-1, 1, n + 1)
    for eje, u in _CUBO:
        eje, u = np.array(eje, float), np.array(u, float)
        v = np.cross(eje, u)
        p = np.array([[eje + u * a + v * b for b in e] for a in e])
        i = np.rint((p + 1) / 2 * n).astype(int)
        largo = np.linalg.norm(p, axis=2)[..., None]
        p = p * (1 - redonda) + p / largo * redonda * 1.25
        p = p + k[i[..., 0], i[..., 1], i[..., 2]]
        p[..., 2] = (p[..., 2] + 1) / 2 * 2
        p = p * r * (1, 1, 0.5)
        s = p[..., 0] * math.cos(q) - p[..., 1] * math.sin(q) + centro[0]
        t = p[..., 0] * math.sin(q) + p[..., 1] * math.cos(q) + centro[1]
        y = np.maximum(p[..., 2], -0.02) + centro[2]
        m = np.stack([s, t, y], -1)
        c = np.array([centro[0], centro[1], centro[2] + r[2] * 0.4])
        tono = np.array(color) * (0.86 + 0.28 * g.random())
        for a in range(n):
            for b in range(n):
                cara = [m[a, b], m[a + 1, b], m[a + 1, b + 1], m[a, b + 1]]
                o.cara(que, material, cara, np.mean(cara, 0) - c, tono)


def pena(o, que, linea, pie, cima, color, vuelo=0.9, paso=0.30, filas=9, semilla=1, material="piedra_mares"):
    """La roca viva de un desmonte, a lo largo de una línea: de `pie(s, t)` a `cima(s, t)`, con el pie a la derecha de su
    marcha, `vuelo` metros por delante, y a escalones desiguales."""
    from shapely.geometry import LineString

    g = np.random.default_rng(semilla)
    l = LineString(linea)
    n = max(2, round(l.length / paso))
    v = []
    # Bultos grandes a lo largo y repisas a cada altura; lo menudo, encima, para que no se vean caras planas.
    bulto = np.convolve(g.normal(size=n + 13), np.hanning(13) / 3.2, "valid")
    repisa = np.convolve(g.normal(size=filas + 5), np.hanning(5) / 1.6, "valid")
    for k in range(n + 1):
        p, q = np.array(l.interpolate(k / n, True).coords[0]), np.array(l.interpolate(min(k / n + 0.01, 1), True).coords[0])
        if k == n:
            p, q = np.array(l.interpolate(0.99, True).coords[0]), p
        d = (q - p) / np.hypot(*(q - p))
        p = np.array(l.interpolate(k / n, True).coords[0])
        fuera = np.array([-d[1], d[0]])
        y0, y1 = pie(*p), cima(*p)
        columna = []
        for f in range(filas + 1):
            a = f / filas
            # Casi vertical por tramos, con repisas: lo que sale baja a saltos.
            dentro = 0 < f < filas
            sale = vuelo * (1 - a) ** 0.7 + (0.14 * bulto[k] + 0.12 * repisa[f] + g.normal() * 0.035 if dentro else 0)
            c = p + fuera * sale + d * g.normal() * 0.05
            columna.append((*c, y0 + (y1 - y0) * a + (0.05 * bulto[(k + 5 * f) % (n + 1)] + g.normal() * 0.03 if dentro else 0)))
        v.append(columna)
    # Sombreada de un punto a otro, no cara a cara, para que no parezca tallada. Los modelos van en (s, y, t).
    v = np.array(v)[:, :, [0, 2, 1]]
    largo, sube = np.gradient(v, axis=0), np.gradient(v, axis=1)
    nor = np.cross(largo, sube)
    nor /= np.linalg.norm(nor, axis=2, keepdims=True)
    fuera = v[:, 0] - v[:, -1]
    gira = np.sign((nor * fuera[:, None] * (1, 0, 1)).sum())
    nor *= gira
    u = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(v[:, 0], axis=0), axis=1))])
    alto = np.concatenate([np.zeros((n + 1, 1)), np.cumsum(np.linalg.norm(np.diff(v, axis=1), axis=2), axis=1)], axis=1)
    uv = np.dstack([np.broadcast_to(u[:, None], alto.shape), -alto]) / CUBRE[material]
    # Más oscura en lo hundido y al pie.
    hondo = 1 - 0.16 * np.clip(-(bulto[:, None] + repisa[None, : filas + 1]) * 0.5, -0.5, 1) - 0.10 * (1 - np.linspace(0, 1, filas + 1))
    tono = np.clip(np.array(color) * (hondo * g.uniform(0.97, 1.03, hondo.shape))[..., None], 0, 1)
    q = np.arange((n + 1) * (filas + 1)).reshape(n + 1, filas + 1)
    a, b, c, d_ = q[:-1, :-1].ravel(), q[1:, :-1].ravel(), q[1:, 1:].ravel(), q[:-1, 1:].ravel()
    idx = np.concatenate([np.column_stack([a, b, c]), np.column_stack([a, c, d_])])
    o.e.mesh(que, material).add(v.reshape(-1, 3), nor.reshape(-1, 3), uv.reshape(-1, 2), tono.reshape(-1, 3), idx if gira > 0 else idx[:, ::-1])


def pared_seca(o, puntos, suelo, alto, grueso=0.55, color=(1.0, 0.97, 0.93), que="pared_seca", choque=True):
    """Pared de piedra seca a lo largo de una línea, con su última hilada de piedras puestas de canto."""
    g = np.random.default_rng(int(abs(puntos[0][0] * 131 + puntos[0][1] * 17)) + 7)
    for a, b in zip(puntos[:-1], puntos[1:]):
        a, b = np.array(a, float), np.array(b, float)
        largo = np.hypot(*(b - a))
        d, n = (b - a) / largo, max(1, round(largo / 2.5))
        lado = np.array([-d[1], d[0]])
        giro = -math.degrees(math.atan2(d[1], d[0]))
        for k in range(n):
            p, q = a + (b - a) * k / n, a + (b - a) * (k + 1) / n
            yp, yq = suelo(*p) + alto, suelo(*q) + alto
            for l in (-1, 1):
                e = lado * l * grueso / 2
                pie = lado * l * grueso * 0.62
                o.cara(que, "piedra_tosca", [(*(p + pie), yp - alto - 0.8), (*(q + pie), yq - alto - 0.8), (*(q + e), yq), (*(p + e), yp)], (*(lado * l), 0.1), color)
            o.cara(que, "piedra_tosca", [(*(p + lado * grueso / 2), yp), (*(q + lado * grueso / 2), yq), (*(q - lado * grueso / 2), yq), (*(p - lado * grueso / 2), yp)], (0, 0, 1), np.array(color) * 0.8)
            for f, r, y in ((p, -1, yp), (q, 1, yq)):
                if (k == 0 and r < 0) or (k == n - 1 and r > 0):
                    o.cara(que, "piedra_tosca", [(*(f + lado * grueso * 0.6), y - alto - 0.8), (*(f - lado * grueso * 0.6), y - alto - 0.8), (*(f - lado * grueso / 2), y), (*(f + lado * grueso / 2), y)], (*(d * r), 0), color)
            if choque:
                m, l = (p + q) / 2, largo / n / 2
                o.choca(m[0] - l, m[0] + l, m[1] - grueso / 2, m[1] + grueso / 2, max(yp, yq) + 0.2, min(yp, yq) - alto - 0.5, giro)
        x = 0.0
        while x < largo - 0.05:
            w = min(0.10 + 0.13 * g.random(), largo - x)
            c, h = a + d * (x + w / 2), 0.20 + 0.06 * g.random()
            y = suelo(*c) + alto - 0.03
            t, m = d * (w / 2 - 0.008), lado * grueso * (0.40 + 0.10 * g.random())
            o.prisma(que + "@mediano", Polygon([c - t - m, c + t - m, c + t + m, c - t + m]), y, y + h, np.array(color) * (0.78 + 0.30 * g.random()), "piedra_mares")
            x += w
