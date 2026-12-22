"""Normales de las tiras de pelo de los personajes Rocketbox.

El pelo rizado son tiras puestas de canto sobre el casco de la cabeza. Con su
normal propia se iluminan como paredes y dibujan una cuadrícula oscura; con la
normal que sale del centro de la cabeza se iluminan como el casco.

Reescribe en el sitio las normales de los materiales `*_opacity` de los
vértices que siguen a la cabeza. Se puede repetir: el resultado es el mismo.

Uso: python3 tools/rocketbox/hair_normals.py [assets/rocketbox]
"""
import json, struct, sys
from pathlib import Path

import numpy as np

KIND = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
SIZE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def patch(path):
    raw = bytearray(path.read_bytes())
    n = struct.unpack_from("<I", raw, 12)[0]
    doc = json.loads(raw[20:20 + n])
    start = 28 + n

    def view(i):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        kind, cols = np.dtype(KIND[a["componentType"]]), SIZE[a["type"]]
        step = v.get("byteStride", kind.itemsize * cols)
        at = start + v.get("byteOffset", 0) + a.get("byteOffset", 0)
        return np.ndarray((a["count"], cols), kind, raw, at, (step, kind.itemsize))

    done = 0
    for node in doc["nodes"]:
        if "mesh" not in node or "skin" not in node:
            continue
        skin = doc["skins"][node["skin"]]
        names = [doc["nodes"][j].get("name", "") for j in skin["joints"]]
        head = names.index("Bip01 Head")
        bind = view(skin["inverseBindMatrices"])[head].reshape(4, 4).T
        origin = np.linalg.inv(bind)[:3, 3]
        for prim in doc["meshes"][node["mesh"]]["primitives"]:
            if not doc["materials"][prim["material"]].get("name", "").endswith("_opacity"):
                continue
            at = prim["attributes"]
            pos, normal = view(at["POSITION"]), view(at["NORMAL"])
            joints, weights = view(at["JOINTS_0"]), view(at["WEIGHTS_0"]).astype(np.float64)
            weights = weights / weights.sum(1, keepdims=True)
            on_head = (weights * (joints == head)).sum(1) > 0.5
            # El hueso nace en la nuca: el centro del cráneo queda más arriba.
            out = pos - (origin + [0, 0.09, 0.02])
            out /= np.linalg.norm(out, axis=1, keepdims=True)
            used = np.zeros(len(pos), bool)
            used[view(prim["indices"])[:, 0]] = True
            pick = on_head & used
            normal[pick] = out[pick]
            done += int(pick.sum())
    path.write_bytes(raw)
    return done


if __name__ == "__main__":
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "assets/rocketbox")
    for f in sorted(root.glob("*/lod*.glb")):
        print(f"{f}: {patch(f)} normales")
