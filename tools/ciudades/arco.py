"""Hace `ciudades/ejemplo/models/arco.glb`, el arco de la plaza de la ciudad de ejemplo:
uv run --with numpy python tools/ciudades/arco.py ciudades/ejemplo/models/arco.glb

Es solo una muestra de modelo propio. Lo normal es hacerlo en Blender y exportarlo como .glb, en
metros y con el origen en el suelo."""
import json
import struct
import sys

import numpy as np

# Cajas: centro, tamaño y color (rojo, verde, azul) de 0 a 1.
STONE, RED = (0.62, 0.56, 0.46), (0.45, 0.07, 0.04)
BOXES = [((0, 0.2, 0), (6.4, 0.4, 3.0), STONE)]
for side in (-1, 1):
    BOXES += [((side * 2.2, 2.6, 0), (1.0, 4.4, 1.0), RED), ((side * 2.2, 0.55, 0), (1.5, 0.3, 1.5), STONE)]
BOXES += [((0, 5.1, 0), (6.0, 0.6, 1.2), RED), ((0, 5.65, 0), (4.4, 0.5, 0.9), RED), ((0, 6.1, 0), (2.4, 0.4, 0.7), STONE)]

FACES = [((1, 0, 0), (0, 0, -1), (0, 1, 0)), ((-1, 0, 0), (0, 0, 1), (0, 1, 0)), ((0, 1, 0), (1, 0, 0), (0, 0, -1)), ((0, -1, 0), (1, 0, 0), (0, 0, 1)), ((0, 0, 1), (1, 0, 0), (0, 1, 0)), ((0, 0, -1), (-1, 0, 0), (0, 1, 0))]
colors = sorted({b[2] for b in BOXES})
blob, views, accessors, primitives = b"", [], [], []


def add(data, kind, component, target):
    global blob
    views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": data.nbytes, "target": target})
    a = {"bufferView": len(views) - 1, "componentType": component, "count": len(data), "type": kind}
    if kind == "VEC3":
        a |= {"min": data.min(0).tolist(), "max": data.max(0).tolist()}
    accessors.append(a)
    blob += data.tobytes() + b"\0" * (-data.nbytes % 4)
    return len(accessors) - 1


for m, color in enumerate(colors):
    points, normals, index = [], [], []
    for center, size, own in BOXES:
        if own != color:
            continue
        for n, u, v in np.array(FACES, "f4"):
            i = len(points)
            points += [np.array(center) + np.array(size) / 2 * (n + a * u + b * v) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            normals += [n] * 4
            index += [i, i + 1, i + 2, i, i + 2, i + 3]
    primitives.append({"attributes": {"POSITION": add(np.array(points, "<f4"), "VEC3", 5126, 34962), "NORMAL": add(np.array(normals, "<f4"), "VEC3", 5126, 34962)}, "indices": add(np.array(index, "<u2"), "SCALAR", 5123, 34963), "material": m})

doc = {
    "asset": {"version": "2.0", "generator": "tools/ciudades/arco.py", "copyright": "CC0-1.0"},
    "scene": 0,
    "scenes": [{"nodes": [0]}],
    "nodes": [{"name": "arco", "mesh": 0}],
    "meshes": [{"primitives": primitives}],
    "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [*c, 1], "metallicFactor": 0, "roughnessFactor": 0.75}} for c in colors],
    "buffers": [{"byteLength": len(blob)}],
    "bufferViews": views,
    "accessors": accessors,
}
text = json.dumps(doc, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
with open(sys.argv[1], "wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)))
    f.write(struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob)
