"""Junta las imágenes de alturas y vegetación en dos rejillas de 2 m con las coordenadas del juego.

    python -I mosaico.py CIUDAD CARPETA_DATOS CARPETA_TRABAJO

El servicio del IGN da las alturas redondeadas al metro. Aquí se busca la superficie más suave que
redondeada da lo mismo, y al final se redondean los bordes: en llano se queda a menos de medio metro de lo
publicado, y en los cortados casi verticales puede separarse varios.
"""
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter

sys.path.insert(0, str(Path(__file__).parent))
import alturas  # noqa: E402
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
    np.save(trabajo / "vegetacion.npy", v)
    h = suaviza(q)
    print("separación del dato: máxima %.2f m, media %.2f m" % (np.abs(h - q)[q > 0].max(), np.abs(h - q)[q > 0].mean()))
    np.save(trabajo / "suelo.npy", h.astype(np.float32))


if __name__ == "__main__":
    main()
