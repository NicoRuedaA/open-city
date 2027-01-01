"""El Pou de Viguet: un pozo viejo al borde del camino, con su capilla de piedra y una reja.

Visto en una foto, de la que salen todas las medidas, a ojo. `t` mira al camino.
"""
import numpy as np
from shapely.geometry import Polygon

from obra import Obra, Pared, arco
from piedra import roca

PIEDRA = (0.86, 0.76, 0.62)


def modelo():
    o = Obra(1.8)
    perfil = [(-1.55, -0.8), (1.55, -0.8), (1.50, 1.28), (0.62, 1.95), (0.18, 2.12), (-0.45, 2.02), (-1.48, 1.40)]
    f = arco(0, 0.85, 1.95, 0.98, "medio")
    frente, fondo = Pared(o, (-1.55, 0.62), (1.55, 0.62), (0, 0)), Pared(o, (-1.55, -0.95), (1.55, -0.95), (0, 0))
    q = 1 if frente.de(1, 0.62) > 0 else -1
    frente.muro("pozo", 0, 0, [{"forma": f, "hondo": 0.42, "fondo": "hueco"}], PIEDRA, "piedra_mamposteria", perfil=[(q * u, y) for u, y in perfil])
    fondo.muro("pozo", 0, 0, (), PIEDRA, "piedra_mamposteria", perfil=[(-q * u, y) for u, y in perfil])
    v = [(u, y) for u, y in perfil]
    for (a, b), (c, d) in zip(v[1:], [*v[2:], v[0]]):
        n = np.array([d - b, -(c - a)])
        n = n if n @ (np.array([(a + c) / 2, (b + d) / 2]) - (0, 0.8)) > 0 else -n
        o.cara("pozo", "piedra_mamposteria", [(a, 0.62, b), (c, 0.62, d), (c, -0.95, d), (a, -0.95, b)], (n[0], 0, n[1]), PIEDRA)
    frente.aro("pozo", f, 0.22, 0.05, (0.92, 0.82, 0.68), "piedra_tosca", pie=0.85)
    for u in np.arange(-0.48, 0.49, 0.06):
        o.barra("pozo@mediano", "hierro", frente.p(u, 0.85, -0.05), frente.p(u, 1.92 - 0.5 * (u / 0.49) ** 2 * 0.9, -0.05), 0.012, (0.45, 0.44, 0.42))
    for y in np.arange(0.9, 1.9, 0.06):
        m = 0.49 if y < 1.46 else float(np.sqrt(max(0.0, 0.24 - (y - 1.46) ** 2)))
        o.barra("pozo@mediano", "hierro", frente.p(-m, y, -0.045), frente.p(m, y, -0.045), 0.012, (0.45, 0.44, 0.42))
    # La losa del brocal y las piedras sueltas de alrededor.
    o.prisma("pozo", Polygon([(-0.75, 0.6), (0.78, 0.6), (0.62, 1.0), (-0.55, 1.05)]), -0.6, 0.62, (0.84, 0.78, 0.66), "piedra_mares")
    for k, (s, t, r) in enumerate(((-1.35, 0.80, 0.24), (1.05, 0.82, 0.27), (1.55, 0.72, 0.29), (-0.95, 0.95, 0.17), (0.0, 0.0, 0.17), (-1.6, 0.3, 0.2))):
        roca(o, "pozo@grande", (s, t, 2.02 if k == 4 else -0.1), (r * 1.2, r, r * 1.3), PIEDRA, k + 2)
    o.choca(-1.6, 1.6, -0.95, 0.65, 2.0, -0.8)
    o.choca(-0.8, 0.8, 0.6, 1.05, 0.62, -0.6)
    return o
