"""Textura del autobús calcinado: ventanas vacías, óxido, ceniza y hollín.

Pinta cada punto de la textura según su sitio en el autobús (con las UV de
`bus-hi`; `bus-lo` usa las mismas), así las lunas salen huecas y el hollín sube
desde ellas. Transparencia 0 = hueco.

Uso: blender -b --factory-startup -P quema_bus.py -- bus.glb salida.png
Después, a KTX2 como en import.py (toktx UASTC -> BC7 -> zstd).
(Blender solo hace falta para escribir el PNG; trae numpy.)
"""
import json
import struct
import sys

import bpy
import numpy as np

GLB, OUT = sys.argv[sys.argv.index("--") + 1:]
N = 1024
KIND = {5121: "u1", 5123: "u2", 5125: "u4", 5126: "f4"}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}

data = open(GLB, "rb").read()
size = struct.unpack("<I", data[12:16])[0]
doc, blob = json.loads(data[20:20 + size]), data[28 + size:]


def accessor(i):
    a = doc["accessors"][i]
    v = doc["bufferViews"][a["bufferView"]]
    t, c = np.dtype(KIND[a["componentType"]]), WIDTH[a["type"]]
    at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    return np.ndarray((a["count"], c), t, blob, at, (v.get("byteStride", t.itemsize * c), t.itemsize)).copy()


def noise(p, seed):
    """Ruido suave 3D entre 0 y 1."""
    i = np.floor(p).astype(np.int64)
    f = p - i
    f = f * f * (3 - 2 * f)
    out = 0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                h = (i[..., 0] + dx) * 374761393 + (i[..., 1] + dy) * 668265263 + (i[..., 2] + dz) * 2147483647 + seed * 974711
                h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
                h = ((h ^ (h >> 16)) & 0xFFFF) / 65535
                w = np.abs(1 - dx - f[..., 0]) * np.abs(1 - dy - f[..., 1]) * np.abs(1 - dz - f[..., 2])
                out = out + h * w
    return out


def cloud(p, seed):
    return sum(noise(p * 2**k, seed + k) * 0.5**k for k in range(4)) / 1.875


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


prim = doc["meshes"][0]["primitives"][0]
pos, uv = accessor(prim["attributes"]["POSITION"]), accessor(prim["attributes"]["TEXCOORD_0"]) / 65535
tri = accessor(prim["indices"]).reshape(-1, 3)
where, normal = np.zeros((N, N, 3)), np.zeros((N, N, 3))
known = np.zeros((N, N), bool)
for t in tri:
    q = uv[t] * N - 0.5
    lo, hi = np.floor(q.min(0)).astype(int).clip(0, N - 1), np.ceil(q.max(0)).astype(int).clip(0, N - 1)
    x, y = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
    (ax, ay), (bx, by), (cx, cy) = q
    det = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
    if abs(det) < 1e-9:
        continue
    a = ((by - cy) * (x - cx) + (cx - bx) * (y - cy)) / det
    b = ((cy - ay) * (x - cx) + (ax - cx) * (y - cy)) / det
    k = (a > -0.02) & (b > -0.02) & (a + b < 1.02)
    p = pos[t]
    n = np.cross(p[1] - p[0], p[2] - p[0])
    where[y[k], x[k]] = a[k][:, None] * p[0] + b[k][:, None] * p[1] + (1 - a - b)[k][:, None] * p[2]
    normal[y[k], x[k]] = n / max(np.linalg.norm(n), 1e-9)
    known[y[k], x[k]] = True
# Margen alrededor de cada isla, para que no asome el fondo.
for _ in range(6):
    for d, ax in ((1, 0), (-1, 0), (1, 1), (-1, 1)):
        new = np.roll(known, d, ax) & ~known
        where[new], normal[new] = np.roll(where, d, ax)[new], np.roll(normal, d, ax)[new]
        known |= new

x, y, z = where[..., 0], where[..., 1], where[..., 2]
ragged = (cloud(where * 5, 11) - 0.5) * 0.16
bellows = (x > -1.15) & (x < 0.0)
pane = np.abs((x + 0.1) % 1.42 - 0.71) < 0.62 + ragged * 0.5
side = (np.abs(normal[..., 2]) > 0.7) & (np.abs(z) > 0.8) & ~bellows & (x > -4.95) & (x < 5.7) & pane
front = (normal[..., 0] > 0.5) & (x > 5.3) & (np.abs(z) < 1.08 + ragged)
rear = (normal[..., 0] < -0.5) & (x < -5.6) & (np.abs(z) < 0.85 + ragged)
hole = (side & (y > 1.22 + ragged) & (y < 2.30 + ragged)) | (front & (y > 1.32 + ragged) & (y < 2.40 + ragged)) | (rear & (y > 1.6 + ragged) & (y < 2.25 + ragged))

rust = step(0.40, 0.72, cloud(where * [2.6, 1.3, 2.6], 3)) * (1 - 0.5 * step(2.2, 2.6, y))
ash = step(0.50, 0.80, cloud(where * [5.0, 2.2, 5.0], 23))
soot = step(1.9, 2.35, y + (cloud(where * [2.0, 0.6, 2.0], 41) - 0.5) * 0.9) * (np.abs(z) > 0.8)
grain = 0.75 + 0.5 * cloud(where * 14, 31)
c = np.full((N, N, 3), (0.115, 0.105, 0.10))
for k, col in ((rust * 0.85, (0.29, 0.155, 0.09)), (ash * 0.6, (0.36, 0.34, 0.32)), (soot * 0.8, (0.03, 0.028, 0.027))):
    c = c * (1 - k[..., None]) + np.array(col) * k[..., None]
c = np.where(bellows[..., None], 0.05, c) * grain[..., None]
out = np.dstack([c, np.where(hole, 0.0, 1.0)]).astype("f4")[::-1]
img = bpy.data.images.new("bus", N, N, alpha=True)
img.alpha_mode = "CHANNEL_PACKED"
img.pixels.foreach_set(out.ravel())
img.filepath_raw, img.file_format = OUT, "PNG"
img.save()
print("huecos", hole.mean())
