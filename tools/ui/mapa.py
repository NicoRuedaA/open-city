"""Pinta el minimapa de Palma con lo que mide el juego (`OC_PRUEBA=mapa`):
uv run --with numpy --with pillow --with scipy python tools/ui/mapa.py logs/mapa.bin ciudades/palma/mapa.png

Edificios y aceras salen de las alturas; las calles de la plaza, de las cotas de
`crates/city_render/src/plaza/streets.rs`, porque ahí el suelo físico es llano."""
import sys

import numpy as np
from PIL import Image
from scipy import ndimage as nd

K = 2  # muestras por metro del fichero
F = 2  # píxeles por muestra: 4 px por metro
h = np.fromfile(sys.argv[1], "<f4").reshape(320 * K, 512 * K)
z, x = np.mgrid[0 : 320 * K * F, 0 : 512 * K * F] / (K * F) + 0.5 / (K * F)

ROAD, WALK = (12, 12, 12), (146, 146, 146)
LAWN, WILD, PARK = (58, 104, 44), (86, 104, 48), (46, 118, 44)
ROOF, EDGE, WATER, RAIL = (244, 244, 238), (176, 176, 170), (74, 132, 168), (104, 84, 66)

img = np.zeros(x.shape + (3,), "u1")
img[:] = WILD


def box(x0, z0, x1, z1):
    return (x >= x0) & (x < x1) & (z >= z0) & (z < z1)


def smooth(mask, r=1.3):
    """Agranda la máscara con los bordes redondeados."""
    return nd.gaussian_filter(np.kron(mask.astype("f4"), np.ones((F, F), "f4")), r) > 0.5


# Distrito: manzanas de 118 m con acera y patio verde.
img[box(0, 0, 272, 272)] = WALK
for a in (3, 131, 259):
    img[box(a, 3, a + 10, 269) | box(3, a, 269, a + 10)] = ROAD
for a in (13, 141):
    for b in (13, 141):
        img[box(a + 3, b + 3, a + 115, b + 115)] = LAWN
# Plaza.
plaza = box(269, 0, 512, 256)
img[plaza] = WALK
axis = np.where(x < 430, 166 + (x - 256) * 20 / 174, 186 + (x - 430) * 10 / 82)
off = np.abs(z - axis) * 0.993
img[box(368, 0, 379, 118)] = RAIL
for x0, x1 in ((381, 401), (411, 423)):
    img[box(x0, 14, x1, 97)] = PARK
# Caminos del parque (`plaza/park.rs`); los de la franja este, encajados en ella.
for way in (
    ((382, 92), (390, 78), (397, 68), (401, 58)), ((383, 34), (392, 44), (398, 56), (401, 66)),
    ((423, 84), (417, 72), (413, 64), (411, 56)), ((422, 30), (417, 42), (413, 52), (411, 62)),
    ((381, 50), (392, 52.5), (406, 51), (423, 51)), ((384, 14), (394, 24), (401, 34)), ((421, 14), (416, 25), (411, 36)),
):
    for (ax, az), (bx, bz) in zip(way, way[1:]):
        t = np.clip(((x - ax) * (bx - ax) + (z - az) * (bz - az)) / ((bx - ax) ** 2 + (bz - az) ** 2), 0, 1)
        img[np.hypot(x - ax - t * (bx - ax), z - az - t * (bz - az)) < 1.2] = WALK
ring = np.hypot((x - 388) / 22, (z - 212) / 15.5)
img[ring < 1] = PARK
img[ring < 0.78] = WATER
img[ring < 0.3] = WALK
img[box(262, 3, 507, 12)] = ROAD
img[(off < 8.5) & (x > 262) & (x < 512)] = ROAD
img[(np.abs(x - 429.5) < 4) & (z > 8) & (z < axis)] = ROAD
img[box(429.5, 117, 480, 125)] = ROAD
median = (h > 0.05) & (h < 1) & (np.abs(z - axis)[::F, ::F] < 2)
img[smooth(median) & plaza] = LAWN

# Edificios: sin farolas, troncos ni otras cosas finas.
tall = nd.binary_opening(h > 2.5, np.ones((9, 9)))
tall = nd.binary_closing(np.pad(tall, 8), np.ones((9, 9)))[8:-8, 8:-8]
roof = smooth(tall)
img[roof] = EDGE
img[nd.binary_erosion(roof, iterations=4)] = ROOF
Image.fromarray(img).quantize(48).save(sys.argv[2], optimize=True)
