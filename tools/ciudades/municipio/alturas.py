"""Alturas del terreno (MDT de 2 m) y de la vegetación (2,5 m) del IGN en cualquier punto del juego."""
from functools import lru_cache
from pathlib import Path

import numpy as np
import tifffile
from pyproj import Transformer

import marco

GEO = Transformer.from_crs(marco.EPSG, 4326, always_xy=True)
HUSO30 = Transformer.from_crs(4326, 25830, always_xy=True)
PASO = 0.02
# De cada zona: esquina (longitud y latitud) y cuántos cuadros hay, como mucho, hacia el este y hacia el norte.
ZONAS = {n: (a, b, round((c - a) / PASO + 0.5), round((d - b) / PASO + 0.5)) for n, (a, b, c, d) in marco.ZONAS.items()}


@lru_cache(maxsize=24)
def trozo(carpeta, clase, zona, i, j):
    f = Path(carpeta) / f"{clase}_{zona}_{i:02}_{j:02}.tif"
    if not f.exists():
        return None
    with tifffile.TiffFile(f) as t:
        p = t.pages[0]
        a = p.asarray().astype(np.float32)
        ex, ey, _ = p.tags["ModelPixelScaleTag"].value
        tie = p.tags["ModelTiepointTag"].value
        if p.tags.get("GDAL_NODATA"):
            a[a == float(p.tags["GDAL_NODATA"].value)] = np.nan
    a[(a < -500) | (a > 5000)] = np.nan
    return a, tie[3] - tie[0] * ex, tie[4] + tie[1] * ey, ex, ey


def _mira(carpeta, clase, xy, lonlat, fuera, cercano):
    """xy: coordenadas en el sistema de la imagen. Entre píxeles, a partes."""
    v = np.full(len(xy), np.nan, np.float32)
    for zona, (lon, lat, columnas, filas) in ZONAS.items():
        ci = np.floor((lonlat[:, 0] - lon) / PASO).astype(int)
        cj = np.floor((lonlat[:, 1] - lat) / PASO).astype(int)
        for i, j in {*zip(ci.tolist(), cj.tolist())}:
            t = trozo(carpeta, clase, zona, i, j) if 0 <= i < columnas and 0 <= j < filas else None
            if t is None:
                continue
            k = np.nonzero((ci == i) & (cj == j))[0]
            a, x0, y0, ex, ey = t
            u = (xy[k, 0] - x0) / ex - 0.5
            w = (y0 - xy[k, 1]) / ey - 0.5
            h, l = a.shape
            if cercano:
                v[k] = a[np.clip(np.round(w).astype(int), 0, h - 1), np.clip(np.round(u).astype(int), 0, l - 1)]
                continue
            c, r = np.clip(np.floor(u).astype(int), 0, l - 2), np.clip(np.floor(w).astype(int), 0, h - 2)
            fu, fw = np.clip(u - c, 0, 1), np.clip(w - r, 0, 1)
            v[k] = (a[r, c] * (1 - fu) + a[r, c + 1] * fu) * (1 - fw) + (a[r + 1, c] * (1 - fu) + a[r + 1, c + 1] * fu) * fw
    return np.where(np.isnan(v), fuera, v)


def suelo_entero(carpeta, q):
    """Altura sobre el nivel del mar, en metros enteros, tal como la publica el IGN. En el mar, 0."""
    e = marco.al_real(q)
    ll = np.c_[GEO.transform(e[:, 0], e[:, 1])]
    return _mira(str(carpeta), "mdt", ll, ll, 0.0, True)


def alto(carpeta, clase, q):
    """Alto sobre el suelo de las plantas ("veg") o de los edificios ("edi") en esos puntos (0 donde no hay)."""
    e = marco.al_real(q)
    ll = np.c_[GEO.transform(e[:, 0], e[:, 1])]
    return _mira(str(carpeta), clase, np.c_[HUSO30.transform(ll[:, 0], ll[:, 1])], ll, 0.0, True)
