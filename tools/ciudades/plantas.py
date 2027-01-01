"""Las plantas del Catastro de los sitios con modelo propio, cada una en su eje: `s` a lo largo, `t` a lo ancho.

    python -I plantas.py CIUDAD

Escribe `<ciudad>/zonas/plantas.json` con los sitios de `<ciudad>/zonas/sitios.toml` y los edificios que ya leyó
`municipio/rehaz.py` (en `~/.cache/open-city-<ciudad>`). Solo hace falta al añadir un sitio o cambiarle el eje.
"""
import functools
import json
import os
import pickle
import sys
import tomllib
from pathlib import Path

import numpy as np
import shapely
from shapely.geometry import Polygon

AQUI = Path(__file__).resolve().parent


class Plantas:
    """Las de una ciudad, con el relieve de cada sitio."""

    def __init__(self, ciudad):
        self.ciudad = AQUI.parents[1] / "ciudades" / ciudad
        self.datos = json.loads((AQUI / ciudad / "zonas/plantas.json").read_text())

    def sitio(self, nombre):
        """Dónde cae en el juego y hacia dónde mira su eje (grados del este hacia el sur)."""
        return self.datos[nombre]["sitio"], self.datos[nombre]["rumbo"]

    def cambia(self, de, a):
        """`(s, t)` de los ejes del sitio `de` a los del sitio `a`."""
        (p, r), (q, u) = self.sitio(de), self.sitio(a)
        r, u = np.radians(r), np.radians(u)

        def f(s, t):
            x, z = p[0] + s * np.cos(r) - t * np.sin(r) - q[0], p[1] + s * np.sin(r) + t * np.cos(r) - q[1]
            return float(x * np.cos(u) + z * np.sin(u)), float(-x * np.sin(u) + z * np.cos(u))

        return f

    def cuerpos(self, nombre):
        """[(plantas, polígono)], en el orden del Catastro."""
        return [(n, Polygon(c).buffer(0)) for n, c in self.datos[nombre]["partes"]]

    def contornos(self, nombre):
        return [Polygon(c).buffer(0) for c in self.datos[nombre]["contorno"]]

    @functools.cached_property
    def _relieve(self):
        from obra import Relieve

        return Relieve(self.ciudad)

    def relieve(self):
        return self._relieve

    def suelo(self, nombre, giro=None):
        """`(s, t) -> y`, la cuesta de su sitio. `giro`, si el modelo no usa el eje del Catastro."""
        at, rumbo = self.sitio(nombre)
        return self._relieve.sitio(at, rumbo if giro is None else giro)


def eje(g):
    """Hacia dónde va el lado largo, de −90° a 90°."""
    v = np.array(shapely.minimum_rotated_rectangle(g).exterior.coords)
    largo = np.hypot(*(v[1:3] - v[:2]).T)
    k = v[1] - v[0] if largo[0] > largo[1] else v[2] - v[1]
    return (np.degrees(np.arctan2(k[1], k[0])) + 90) % 180 - 90


def main():
    if len(sys.argv) != 2:
        raise SystemExit("plantas.py CIUDAD")
    ciudad = sys.argv[1]
    cache = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache")) / f"open-city-{ciudad}"
    leido = pickle.loads((cache / "trabajo/datos.pickle").read_bytes())
    partes = {}
    for ref, plantas, g in leido["partes"]:
        partes.setdefault(ref, []).append((plantas, g))
    lineas = []
    for nombre, p in tomllib.loads((AQUI / ciudad / "zonas/sitios.toml").read_text()).items():
        if "ref" not in p:
            # Lo que el Catastro no da por edificio: solo su sitio y su eje.
            lineas.append(f'{json.dumps(nombre)}: {{"ref": null, "sitio": {json.dumps(p["at"])}, "rumbo": {json.dumps(p["turn"])}, "contorno": [], "partes": []}}')
            continue
        refs = [r for r in leido["casas"] if r.startswith(p["ref"])]
        if len(refs) != 1:
            raise SystemExit(f"{nombre}: la referencia {p['ref']} es de {len(refs)} edificios")
        g, (x, z) = leido["casas"][refs[0]]["g"], p["at"]
        rumbo = float(round(eje(g), 1)) if "turn" not in p else p["turn"]
        q = np.radians(rumbo)
        a, b = np.array([np.cos(q), np.sin(q)]), np.array([-np.sin(q), np.cos(q)])
        aro = lambda h: [[round(float((np.array(v) - (x, z)) @ a), 2), round(float((np.array(v) - (x, z)) @ b), 2)] for v in h.exterior.coords[:-1]]  # noqa: E731, B023
        contorno = [aro(h) for h in shapely.get_parts(g)]
        cuerpos = [[n, aro(h)] for n, gs in partes.get(refs[0], []) for h in shapely.get_parts(gs) if h.geom_type == "Polygon"]
        j = functools.partial(json.dumps, ensure_ascii=False)
        lineas.append(f'{j(nombre)}: {{"ref": {j(refs[0])}, "sitio": {j(p["at"])}, "rumbo": {j(rumbo)}, \n  "contorno": {j(contorno)}, \n  "partes": {j(cuerpos)}}}')
    (AQUI / ciudad / "zonas/plantas.json").write_text("{" + ",\n ".join(lineas) + "}\n")


if __name__ == "__main__":
    main()
