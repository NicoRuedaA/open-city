"""Una figura de piedra con túnica, para hornacinas, cúpulas y fuentes: solo su bulto, sin cara."""
import math

import numpy as np


def figura(o, centro, y, alto, color, que="figura@grande", brazo=None):
    """Una figura de piedra con túnica. `brazo`, hacia dónde levanta uno."""
    s, t = centro
    k = alto / 1.8
    perfil = [(0.30, 0), (0.33, 0.10), (0.26, 0.55), (0.22, 0.95), (0.27, 1.25), (0.25, 1.40), (0.09, 1.50), (0.08, 1.54), (0.125, 1.62), (0.13, 1.72), (0.07, 1.80), (0.0, 1.82)]
    o.torno(que, "piedra_mares", centro, [(r * k, y + h * k) for r, h in perfil], color, 12)
    for q in range(5):
        a = q * 2 * math.pi / 5 + 0.4
        o.barra(que, "piedra_mares", (s + math.cos(a) * 0.27 * k, t + math.sin(a) * 0.27 * k, y), (s + math.cos(a) * 0.19 * k, t + math.sin(a) * 0.19 * k, y + 1.1 * k), 0.07 * k, color)
    if brazo is not None:
        d = np.array(brazo, float)
        hombro = np.array([s, t, y + 1.36 * k]) + np.array([*d, 0]) * 0.22 * k
        codo = hombro + np.array([*d, 0.25]) * 0.32 * k
        o.barra(que, "piedra_mares", hombro, codo, 0.13 * k, color)
        o.barra(que, "piedra_mares", codo, codo + np.array([*(d * 0.05), 0.42 * k]), 0.10 * k, color)
        hombro = np.array([s, t, y + 1.36 * k]) - np.array([*d, 0]) * 0.22 * k
        o.barra(que, "piedra_mares", hombro, hombro + np.array([*(-d * 0.10), -0.45]) * k, 0.13 * k, color)
