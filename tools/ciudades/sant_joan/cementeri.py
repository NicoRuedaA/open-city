"""El cementerio de Sant Joan, en terrazas por debajo del santuario.

Medido sobre la foto aérea del IGN: las tres hileras de panteones, los cuadros de tumbas, los paseos y las tapias. A ojo: el
frente de cada panteón y cada lápida, sin nombres.
`s` va de poniente (-52) a levante (58); `t`, del santuario al fondo: cada hilera queda dos metros más abajo.
"""
import numpy as np
from shapely.geometry import Polygon

import planta
from nichos import CAL, CLARO, cruz, dado, losas
from obra import Obra, Pared, arco, cipres, manto, paredes, rect, tapia

PASEO = (0.66, 0.62, 0.55)
TIERRA = (0.56, 0.49, 0.40)
PIEDRA = (0.96, 0.90, 0.80)
CARAS = [CAL, (0.92, 0.84, 0.72), (0.86, 0.80, 0.72), (0.95, 0.90, 0.82)]
ALZA = 0.07


def modelo():
    o = Obra(1.1)
    suelo = planta.suelo("cementeri")
    # Los paseos entre hileras y los dos cuadros de tumbas.
    for s0, s1, t0, t1, color in ((-46, 57, -1.2, 1.8, PASEO), (-44, 14, 8.4, 14.2, PASEO), (-44, 57, 20.2, 24.4, PASEO), (14, 57, 1.8, 20.2, TIERRA), (14, 57, -5.6, -1.2, TIERRA)):
        manto(o, "suelos", "hormigon", rect(s0, s1, t0, t1), suelo, ALZA, color, 3.0)
    for s0, s1, t0, t1, frente, n in ((-48.5, 17.0, -5.4, -1.2, 1, 3.2), (-52.0, -45.4, 1.8, 8.2, -1, 3.2), (-36.0, -21.6, 1.8, 8.2, -1, 3.2), (-8.0, 7.0, 2.4, 8.2, -1, 3.0), (-54.0, -43.2, 14.2, 19.8, -1, 3.2), (-37.0, -20.0, 14.2, 19.8, -1, 3.2), (-15.6, 10.0, 14.4, 20.2, -1, 3.2), (39.5, 53.5, -4.6, -1.2, 1, 3.4)):
        hilera(o, suelo, s0, s1, t0, t1, frente, n)
    losas(o, rect(16.0, 34.5, 2.6, 13.2), suelo, paso=(2.6, 1.6), largo=2.1, ancho=1.0, a_lo_largo="t", pasillo=99)
    losas(o, rect(39.0, 53.0, 2.6, 13.2), suelo, paso=(2.6, 1.6), largo=2.1, ancho=1.0, a_lo_largo="t", pasillo=99)
    losas(o, rect(16.0, 34.5, 15.6, 20.0), suelo, paso=(2.4, 1.7), largo=2.0, ancho=1.1, a_lo_largo="t", pasillo=99)
    losas(o, rect(39.0, 53.0, 15.6, 20.0), suelo, paso=(2.4, 1.7), largo=2.0, ancho=1.1, a_lo_largo="t", pasillo=99)
    losas(o, rect(22.5, 34.0, -5.0, -1.4), suelo, paso=(3.0, 1.6), largo=2.1, ancho=1.0, a_lo_largo="t", pasillo=99)
    for linea, alto in (([(-49, -6.0), (18.0, -6.0)], 1.6), ([(57.6, -7.0), (58.4, 25.0)], 2.2), ([(58.4, 25.0), (-44, 24.8), (-55, 21.0), (-54, 1.0), (-49, -6.0)], 1.5), ([(21.0, -6.2), (57.6, -7.0)], 2.0)):
        tapia(o, linea, suelo, alto, PIEDRA)
    # Los muros que sujetan cada terraza.
    for s0, s1, t in ((-44, 14, 8.6), (14, 57, 14.4)):
        tapia(o, [(s0, t), (s1, t)], suelo, 0.45, PIEDRA, choque=False)
    # El portal de arriba, que da al santuario, con su cruz.
    y = suelo(19.5, -6.1)
    for s in (18.2, 20.8):
        g = rect(s - 0.32, s + 0.32, -6.5, -5.8)
        o.prisma("portal", g, y - 0.9, y + 3.0, PIEDRA)
        o.cornisa("portal", g, y + 3.0, [(0.10, 0.08), (0.10, 0.14)], CLARO)
        o.choca(s - 0.32, s + 0.32, -6.5, -5.8, y + 3.2, y - 0.5)
    w = Pared(o, (18.0, -6.15), (21.0, -6.15), (19, 0))
    f = arco(0, y - 0.2, y + 3.0, 2.0, "medio")
    w.aro("portal", f, 0.45, 0.25, PIEDRA, desde=-0.25, pie=y + 2.0)
    cruz(o, "portal", 19.5, -6.15, y + 3.4, 1.0, a_lo_largo=True)
    for s, t, h in ((16.2, -3.4, 9.0), (-18.0, 4.0, 8.5), (-15.5, 6.2, 7.0), (11.4, 4.2, 9.5), (12.6, 6.6, 8.0), (55.6, 8.0, 8.0), (55.8, 0.4, 9.5)):
        cipres(o, s, t, h, suelo(s, t))
    return o


def hilera(o, suelo, s0, s1, t0, t1, mira, ancho):
    """Panteones pegados unos a otros, cada uno un escalón más alto o más bajo que el de al lado."""
    n = max(1, round((s1 - s0) / ancho))
    frente, fondo = (t1, t0) if mira > 0 else (t0, t1)
    for k in range(n):
        a, b = s0 + (s1 - s0) * k / n, s0 + (s1 - s0) * (k + 1) / n
        m = (a + b) / 2
        q = dado(a, t0)
        y = suelo(m, frente) + ALZA
        bajo = min(suelo(m, fondo), y) - 1.0
        alto = y + 2.75 + 0.35 * dado(t0, a)
        color = CARAS[int(q * 3.99)]
        for w in paredes(o, rect(a, b, t0, t1)):
            huecos = []
            if w.n[1] * mira > 0.5:
                forma = "medio" if q < 0.55 else "recto"
                puerta = w.puerta(0.0, y + 0.05, y + 2.05, 1.05, forma, 0.22, ((0.12, 0.14, 0.13), (0.26, 0.17, 0.11), (0.20, 0.23, 0.22))[int(q * 29) % 3], False)
                huecos = [puerta]
                w.aro("panteones", puerta["forma"], 0.15, 0.05, CLARO, pie=y + 0.05)
                h = w.largo / 2
                w.bloque("panteones", -h, h, alto - 0.30, alto - 0.15, 0.12, CLARO)
                for e in (-1, 1):
                    w.bloque("panteones", *sorted((e * h, e * (h - 0.25))), y - 0.3, alto, 0.05, CLARO)
            w.muro("panteones", bajo, alto + (0.42 if w.n[1] * mira < -0.5 else 0), huecos, color, "revoco")
        # Una sola agua de teja entre los dos muretes blancos, y la cruz en el frente.
        g = lambda s, t, h: (s, t, h)  # noqa: E731
        o.faldon("tejado", [g(a + 0.42, frente, alto + 0.10), g(b - 0.42, frente, alto + 0.10), g(b - 0.42, fondo, alto + 0.42), g(a + 0.42, fondo, alto + 0.42)], debajo=False)
        for c, d in ((a, a + 0.42), (b - 0.42, b)):
            o.prisma("panteones", rect(c, d, t0, t1), alto, alto + 0.50, CLARO, "revoco")
        w = Pared(o, (a, frente), (b, frente), (m, fondo))
        w.placa("panteones", "revoco", Polygon([(-w.largo / 2, alto), (w.largo / 2, alto), (w.largo / 2, alto + 0.5), (0, alto + 0.95), (-w.largo / 2, alto + 0.5)]), -0.18, 0.02, color)
        cruz(o, "panteones@grande", m, frente - 0.08 * mira, alto + 0.85, 0.75, a_lo_largo=True)
    for a in np.arange(s0, s1 - 0.1, 6.4):
        b = min(a + 6.4, s1)
        y = suelo((a + b) / 2, frente)
        o.choca(a, b, t0, t1, y + 3.4, y - 2.5)
