"""De qué es el suelo de cada finca y de cada patio según su color en la foto aérea del IGN (`color.npy`).

La foto solo se mide: al juego llega uno de los suelos que ya tiene (tierra arada, rastrojo, tierra clara, hierba,
patio o jardín), nunca la imagen.
"""
import numpy as np
import shapely

import mosaico
import superficies as sup

# Luz (media de rojo, verde y azul, de 0 a 255) que separa la tierra arada del rastrojo y el rastrojo de la tierra
# caliza. Sale del reparto de las 4.374 fincas de labor de Montuïri: la mitad oscura es parda y el quinto más claro, blanco.
ARADO, CLARO = 124, 146
# Lo que se mide: lo que en el juego sería labor, prado o tierra suelta. Los bosques y el matorral se quedan como están.
SUYOS = {210, 231, 232, 233, 234, 235, 236, 240, 250, 260, 320, 353, 354}

# La grava y la tierra pelada: si en la foto son claras, tierra clara; si no, como estaban.
SUELTOS = {172, 354}


class Foto:
    def __init__(self, trabajo):
        self.color = np.load(trabajo / "color.npy", mmap_mode="r")
        self.copas = np.load(trabajo / "vegetacion.npy", mmap_mode="r")

    def dentro(self, g):
        """El color de cada punto de la rejilla de 2 m que cae dentro, y si allí hay una copa."""
        if g.is_empty:
            return np.zeros((0, 3)), np.zeros(0, bool)
        x0, z0, x1, z1 = g.bounds
        i0, i1 = max(int(np.ceil((z0 - mosaico.Z0) / 2)), 0), min(int((z1 - mosaico.Z0) / 2) + 1, mosaico.FILAS)
        j0, j1 = max(int(np.ceil((x0 - mosaico.X0) / 2)), 0), min(int((x1 - mosaico.X0) / 2) + 1, mosaico.COLS)
        if i1 <= i0 or j1 <= j0:
            return np.zeros((0, 3)), np.zeros(0, bool)
        m = shapely.contains_xy(g, *np.meshgrid(mosaico.X0 + np.arange(j0, j1) * 2.0, mosaico.Z0 + np.arange(i0, i1) * 2.0))
        return self.color[i0:i1, j0:j1][m].astype(float), self.copas[i0:i1, j0:j1][m] >= 2


def clase(c):
    """El suelo de campo de un color."""
    luz = c.mean()
    if c[1] >= c[0] - 1 and luz < 132:
        return sup.PASTO
    return sup.LABRADO if luz < ARADO else sup.RASTROJO if luz < CLARO else sup.TIERRA_CLARA


def fincas(cubierta, foto):
    """`cubierta`, con el suelo de cada recinto de cultivo decidido por la foto."""
    salida = []
    for codigo, g in cubierta:
        if codigo in SUYOS and g.area > 250:
            c, copa = foto.dentro(g.buffer(-1.5))
            if (~copa).sum() >= 20:
                codigo = sup.MEDIDO + clase(np.median(c[~copa], 0))
        elif codigo in SUELTOS and g.area > 100:
            c, copa = foto.dentro(g.buffer(-1.0))
            if (~copa).sum() >= 10 and np.median(c[~copa], 0).mean() >= ARADO:
                codigo = sup.MEDIDO + sup.TIERRA_CLARA
        salida.append((codigo, g))
    return salida


def caminos(calles, foto):
    """Los caminos de tierra que en la foto son claros: aquí, casi todos son de piedra caliza machacada."""
    salida = []
    for c in calles:
        if not c.asfalto:
            g = sup.cinta(c)
            color, copa = foto.dentro(g)
            if (~copa).sum() >= 5 and np.median(color[~copa], 0).mean() >= ARADO:
                salida.append(g)
    return salida


def patio(que, g, suyas, foto):
    """Lo que hay en la parte sin construir de una parcela urbana: verde, tierra o patio. `que` es lo que se supondría."""
    if que not in (sup.PATIO, sup.JARDIN, sup.PASTO):
        return que
    libre = g.buffer(-1.0)
    if suyas:
        libre = libre.difference(shapely.union_all([c["g"] for c in suyas]).buffer(1.0))
    c, copa = foto.dentro(libre)
    if len(c) < 12:
        return que
    verde = copa | ((c[:, 1] >= c[:, 0]) & (c.mean(1) < 128))
    if verde.mean() > 0.45:
        return sup.JARDIN
    # Un corral o un solar grande es de tierra; lo pequeño, un patio.
    return clase(np.median(c[~verde], 0)) if len(c) > 110 else sup.PATIO
