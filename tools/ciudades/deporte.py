"""Lo que se repite en los polideportivos: rayas, vallas, campos de fútbol, pistas y canastas.

Cada pista se dibuja en los ejes de su sitio; `suelo(s, t)` es la cuesta. Las medidas son las del reglamento; los colores, los
que se ven en las fotos.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

from obra import manto, rect

OSCURO = (0.10, 0.11, 0.12)
CESPED = (0.105, 0.17, 0.075)
LINEA = (0.92, 0.92, 0.90)
METAL = (0.62, 0.64, 0.64)
BLANCO = (0.93, 0.93, 0.92)
ALZA = 0.08


def raya(o, suelo, puntos, ancho=0.10, color=LINEA, alza=ALZA + 0.035):
    for a, b in zip(puntos[:-1], puntos[1:]):
        manto(o, "rayas@grande", "pintura", shapely.LineString([a, b]).buffer(ancho / 2, cap_style="square"), suelo, alza, color, 4.0, 0.0)


def marco(s0, s1, t0, t1):
    return [(s0, t0), (s1, t0), (s1, t1), (s0, t1), (s0, t0)]


def arco_(s, t, r, a, b, n=16):
    return [(s + r * math.cos(q), t + r * math.sin(q)) for q in np.linspace(math.radians(a), math.radians(b), n)]


def poste(o, s, t, y0, y1, r=0.05, color=(0.80, 0.81, 0.80), que="postes@grande"):
    o.barra(que, "pintura", (s, t, y0), (s, t, y1), r * 2, color)


def valla(o, puntos, suelo, alto, paso=3.0, color=(0.80, 0.81, 0.80), medio=True):
    """Valla de tubo: postes, pasamanos y una barra a media altura."""
    for a, b in zip(puntos[:-1], puntos[1:]):
        a, b = np.array(a, float), np.array(b, float)
        n = max(1, round(np.hypot(*(b - a)) / paso))
        v = [a + (b - a) * k / n for k in range(n + 1)]
        y = [suelo(*p) for p in v]
        for k in range(n + 1):
            poste(o, *v[k], y[k] - 0.2, y[k] + alto, 0.03, color, "vallas@grande")
        for k in range(n):
            for h in (1.0, 0.5) if medio else (1.0,):
                o.barra("vallas@grande", "pintura", (*v[k], y[k] + alto * h), (*v[k + 1], y[k + 1] + alto * h), 0.045, color)


def porteria(o, suelo, s, t, lado, fondo=1.9, medio=3.66, alto=2.44):
    """Una portería: sus postes, su larguero y los hierros de la red. `lado`, hacia dónde queda la red, 1 o -1."""
    y = suelo(s, t) + ALZA
    for q in (t - medio, t + medio):
        poste(o, s, q, y - 0.1, y + alto, 0.06, BLANCO, "porterias@grande")
        o.barra("porterias@grande", "pintura", (s, q, y + alto), (s + lado * (fondo - 0.3), q, y + alto - 0.54), 0.05, BLANCO)
        o.barra("porterias@grande", "pintura", (s + lado * (fondo - 0.3), q, y + alto - 0.54), (s + lado * fondo, q, y), 0.05, BLANCO)
        o.choca(s - 0.08, s + 0.08, q - 0.08, q + 0.08, y + alto - 0.04, y)
    o.barra("porterias@grande", "pintura", (s, t - medio - 0.06, y + alto), (s, t + medio + 0.06, y + alto), 0.12, BLANCO)


def futbol(o, suelo, a, b, franjas=5, color=CESPED):
    """El césped a franjas, las rayas y las porterías de un campo de `2a` por `2b` metros, a lo largo de `s`."""
    for k in range(-franjas, franjas, 2):
        manto(o, "suelos", "hormigon", rect(k * a / franjas, (k + 1) * a / franjas, -b, b), suelo, ALZA + 0.02, tuple(np.array(color) * 1.14), 3.3, 0.0)
    raya(o, suelo, marco(-a, a, -b, b))
    raya(o, suelo, [(0, -b), (0, b)])
    raya(o, suelo, arco_(0, 0, 9.15, 0, 360, 36))
    for q in (-1, 1):
        raya(o, suelo, [(q * a, -20.15), (q * (a - 16.5), -20.15), (q * (a - 16.5), 20.15), (q * a, 20.15)])
        raya(o, suelo, [(q * a, -9.15), (q * (a - 5.5), -9.15), (q * (a - 5.5), 9.15), (q * a, 9.15)])
        raya(o, suelo, arco_(q * (a - 11), 0, 9.15, 127 if q > 0 else -53, 233 if q > 0 else 53, 10))
        porteria(o, suelo, q * a, 0, q)


def red_de_fondo(o, suelo, s, medio=18.0, alto=5.2):
    """La red alta de detrás de una portería: postes y dos cables."""
    for t in np.arange(-medio, medio + 1, 6.0):
        poste(o, s, t, suelo(s, t) - 0.3, suelo(s, t) + alto, 0.05, (0.45, 0.47, 0.46))
    for h in (alto / 2, alto - 0.05):
        o.barra("vallas@mediano", "pintura", (s, -medio, suelo(s, 0) + h), (s, medio, suelo(s, 0) + h), 0.03, (0.45, 0.47, 0.46))


def foco(o, suelo, s, t, mira, alto=18.0):
    """Una torre de focos, que alumbra hacia `mira`: 1 o -1 a lo ancho."""
    y = suelo(s, t)
    o.torno("focos", "pintura", (s, t), [(0.24, y - 0.3), (0.10, y + alto), (0.0, y + alto)], METAL, 10)
    for h in (alto - 0.8, alto - 0.1):
        o.barra("focos", "pintura", (s - 1.5, t, y + h), (s + 1.5, t, y + h), 0.08, (0.50, 0.52, 0.52))
        for k in range(4):
            c = s - 1.2 + k * 0.8
            o.prisma("focos@grande", rect(c - 0.26, c + 0.26, t + mira * 0.10 - 0.12, t + mira * 0.10 + 0.12), y + h - 0.45, y + h - 0.02, (0.30, 0.31, 0.32), "pintura", base=True)
    o.choca(s - 0.25, s + 0.25, t - 0.25, t + 0.25, y + alto, y - 0.3)


def canasta(o, suelo, s, t, hacia, color=(0.20, 0.28, 0.40)):
    """Una canasta en (s, t), que mira hacia el punto `hacia`."""
    y = suelo(s, t) + ALZA
    d = np.array(hacia, float) - (s, t)
    d = d / np.hypot(*d)
    o.torno("canastas@grande", "pintura", (s, t), [(0.10, y - 0.2), (0.08, y + 3.2), (0, y + 3.2)], color, 8)
    o.barra("canastas@grande", "pintura", (s, t, y + 3.1), (*(np.array([s, t]) + d * 1.2), y + 3.3), 0.10, color)
    c = np.array([s, t]) + d * 1.2
    n = np.array([-d[1], d[0]])
    o.prisma("canastas@grande", Polygon([c - n * 0.9, c + n * 0.9, c + n * 0.9 + d * 0.05, c - n * 0.9 + d * 0.05]), y + 2.9, y + 3.95, (0.90, 0.90, 0.89), "pintura", base=True)
    o.torno("canastas@grande", "pintura", tuple(c + d * 0.32), [(0.24, y + 3.04), (0.25, y + 3.08), (0.22, y + 3.06)], (0.62, 0.17, 0.05), 12)
    o.choca(s - 0.2, s + 0.2, t - 0.2, t + 0.2, y + 3, y - 0.2)


def pista(o, suelo, esquinas, color, fondo, tenis=True):
    """Una pista pintada a lo largo de `s`, con sus rayas y su red: de tenis o, más corta y sin pasillos, de pádel. `esquinas`, las cuatro."""
    v = np.array(esquinas)
    s0, s1, t0, t1 = (*np.sort(v[:, 0])[[0, -1]], *np.sort(v[:, 1])[[0, -1]])
    s0, s1, t0, t1 = s0 + 0.4, s1 - 0.4, t0 + 0.4, t1 - 0.4
    if fondo:
        manto(o, "suelos", "hormigon", rect(s0 - 3, s1 + 3, t0 - 2.4, t1 + 2.4), suelo, ALZA + 0.02, fondo, 4.0, 0.0)
    manto(o, "suelos", "hormigon", rect(s0, s1, t0, t1), suelo, ALZA + 0.035, color, 4.0, 0.0)
    a, m = ALZA + 0.055, (s0 + s1) / 2
    raya(o, suelo, marco(s0 + 0.1, s1 - 0.1, t0 + 0.1, t1 - 0.1), 0.08, alza=a)
    c = (t0 + t1) / 2
    if tenis:
        for t in (t0 + 1.4, t1 - 1.4):
            raya(o, suelo, [(s0 + 0.1, t), (s1 - 0.1, t)], 0.08, alza=a)
    for s in (m - 6.4, m + 6.4):
        raya(o, suelo, [(s, t0 + 1.4), (s, t1 - 1.4)], 0.08, alza=a)
    raya(o, suelo, [(m - 6.4, c), (m + 6.4, c)], 0.08, alza=a)
    y = suelo(m, c) + ALZA
    for t in (t0 - 0.3, t1 + 0.3):
        poste(o, m, t, y - 0.2, y + 1.07, 0.05, OSCURO)
    o.cara("redes@grande", "pintura", [(m, t0 - 0.3, y + 0.10), (m, t1 + 0.3, y + 0.10), (m, t1 + 0.3, y + 0.95), (m, t0 - 0.3, y + 0.95)], (1, 0, 0), (0.07, 0.08, 0.08))
    o.cara("redes@grande", "pintura", [(m, t0 - 0.3, y + 0.10), (m, t1 + 0.3, y + 0.10), (m, t1 + 0.3, y + 0.95), (m, t0 - 0.3, y + 0.95)], (-1, 0, 0), (0.07, 0.08, 0.08))
    o.barra("redes@grande", "pintura", (m, t0 - 0.3, y + 0.98), (m, t1 + 0.3, y + 0.98), 0.07, LINEA)
    o.choca(m - 0.08, m + 0.08, t0 - 0.3, t1 + 0.3, y + 1.0, y - 0.2)
    return s0, s1, t0, t1


def paredes_de_padel(o, suelo, s0, s1, t0, t1):
    """Los fondos de cristal de una pista de pádel, con su armazón."""
    for s in (s0, s1):
        y = suelo(s, (t0 + t1) / 2)
        for t in np.linspace(t0, t1, 6):
            poste(o, s, t, y - 0.2, y + 3.0, 0.05, OSCURO)
        for h in (0.1, 2.0, 3.0):
            o.barra("postes@grande", "pintura", (s, t0, y + h), (s, t1, y + h), 0.06, OSCURO)
        o.choca(s - 0.08, s + 0.08, t0, t1, y + 3, y - 0.2)
