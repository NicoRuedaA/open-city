"""Junta las imágenes de alturas y vegetación en dos rejillas de 2 m con las coordenadas del juego, y en otra el color
de la foto aérea, si la ciudad lo mide.

    python -I mosaico.py CIUDAD CARPETA_DATOS CARPETA_TRABAJO

El servicio del IGN da las alturas redondeadas al metro. Aquí se busca la superficie más suave que
redondeada da lo mismo, y al final se redondean los bordes: en llano se queda a menos de medio metro de lo
publicado, y en los cortados casi verticales puede separarse varios.
"""
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, uniform_filter

sys.path.insert(0, str(Path(__file__).parent))
import alturas  # noqa: E402
import descarga  # noqa: E402
import marco  # noqa: E402

CELDA = 2.0
TESELA = 256.0
# Teselas que cubre la rejilla: x0, z0, x1, z1 (sin incluir las últimas).
TESELAS = marco.TESELAS
X0, Z0 = TESELAS[0] * TESELA, TESELAS[1] * TESELA
COLS = int((TESELAS[2] - TESELAS[0]) * TESELA / CELDA) + 1
FILAS = int((TESELAS[3] - TESELAS[1]) * TESELA / CELDA) + 1
BLOQUE = 512


def bloque(t):
    datos, i, j = t
    x = X0 + np.arange(j, min(j + BLOQUE, COLS)) * CELDA
    z = Z0 + np.arange(i, min(i + BLOQUE, FILAS)) * CELDA
    q = np.stack(np.meshgrid(x, z), -1).reshape(-1, 2)
    forma = (len(z), len(x))
    v = np.clip(alturas.alto(datos / "raster", "veg", q), 0, 40)
    return i, j, alturas.suelo_entero(datos / "raster", q).reshape(forma), v.reshape(forma).astype(np.uint8)


def colores(datos):
    """El color de la foto en cada punto de la rejilla."""
    sale = np.zeros((FILAS, COLS, 3), np.uint8)
    cuadros = {}
    for i in range(0, FILAS, BLOQUE):
        z = Z0 + np.arange(i, min(i + BLOQUE, FILAS)) * CELDA
        x = X0 + np.arange(COLS) * CELDA
        p = marco.al_real(np.stack(np.meshgrid(x, z), -1))
        c = np.floor(p / descarga.FOTO_M).astype(int)
        for k in {tuple(q) for q in np.unique(c.reshape(-1, 2), axis=0)}:
            if k not in cuadros:
                with Image.open(datos / "foto" / f"{k[0] * descarga.FOTO_M}_{k[1] * descarga.FOTO_M}.jpg") as im:
                    cuadros[k] = np.asarray(im.convert("RGB"))
            m = (c == k).all(-1)
            d = (p[m] / descarga.FOTO_M - k) * descarga.FOTO_PX
            sale[i : i + BLOQUE][m] = cuadros[k][np.clip(descarga.FOTO_PX - 1 - d[:, 1].astype(int), 0, None), d[:, 0].astype(int)]
    return sale


def tupe(v, color):
    """Los bosques, cerrados como en la foto: el láser no da la mata baja, y su vuelo es de otro año. Donde la foto enseña
    verde oscuro dentro de un bosque y no hay copa, se pone una de la altura de las de al lado, de 3 a 6 m."""
    c = uniform_filter(color.astype(np.float32), (3, 3, 1))
    r, g, b = c[..., 0], c[..., 1], c[..., 2]
    # Una sombra también es oscura, pero azulada; y la de un árbol suelto no está rodeada de verde.
    verde = (c.mean(-1) < 100) & (g >= r) & (g >= b + 2)
    copa = v >= 3
    cerrado = uniform_filter((verde | copa).astype(np.float32), 11) > 0.6
    falta = verde & ~copa & cerrado
    peso = gaussian_filter(copa.astype(np.float32), 6)
    cerca = gaussian_filter(np.where(copa, v, 0).astype(np.float32), 6) / np.maximum(peso, 1e-3)
    return np.where(falta, np.clip(np.where(peso > 0.02, cerca * 0.8, 3), 3, 6), v).astype(np.uint8), falta


def suaviza(q):
    h = q.astype(np.float32)
    lo, hi = h - 0.5, h + 0.5
    # El mar se queda a cero.
    mar = q <= 0
    lo[mar], hi[mar] = -0.4, 0.1
    for metros in (48, 32, 24, 16, 12, 8, 6, 4, 4, 3, 3):
        h = np.clip(gaussian_filter(h, metros / CELDA, mode="nearest", truncate=3), lo, hi)
    return gaussian_filter(h, 1.0, mode="nearest")


def main():
    datos, trabajo = Path(sys.argv[2]), Path(sys.argv[3])
    trabajo.mkdir(exist_ok=True)
    q = np.zeros((FILAS, COLS), np.int16)
    v = np.zeros((FILAS, COLS), np.uint8)
    tareas = [(datos, i, j) for i in range(0, FILAS, BLOQUE) for j in range(0, COLS, BLOQUE)]
    with ProcessPoolExecutor(6) as p:
        for i, j, a, b in p.map(bloque, tareas):
            q[i : i + a.shape[0], j : j + a.shape[1]] = a
            v[i : i + a.shape[0], j : j + a.shape[1]] = b
    if marco.CAMPOS:
        color = colores(datos)
        np.save(trabajo / "color.npy", color)
        v, nuevas = tupe(v, color)
        print("monte que el láser no da y la foto sí: %.2f km²" % (nuevas.sum() * CELDA**2 / 1e6))
    np.save(trabajo / "vegetacion.npy", v)
    h = suaviza(q)
    print("separación del dato: máxima %.2f m, media %.2f m" % (np.abs(h - q)[q > 0].max(), np.abs(h - q)[q > 0].mean()))
    np.save(trabajo / "suelo.npy", h.astype(np.float32))


if __name__ == "__main__":
    main()
