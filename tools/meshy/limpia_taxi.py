"""Quita las manchas oscuras de la chapa blanca del taxi.

Algunos triángulos de la carrocería apuntan a la parte de la textura que es de
las ventanillas o de las ruedas, y se veían como trozos negros. Mira el coche de
lado y desde arriba, busca las manchas pequeñas rodeadas de chapa blanca y manda
esos triángulos a una zona blanca de la textura (y los claros del parabrisas, a
una gris). La textura no cambia. No toca ventanas, faros, ruedas ni rótulos.

Uso: blender -b --factory-startup -P limpia_taxi.py -- taxi.glb textura.png salida.glb
(Blender solo hace falta para leer el PNG; trae numpy.)
"""
import json
import struct
import sys

import bpy
import numpy as np

GLB, TEXTURE, OUT = sys.argv[sys.argv.index("--") + 1:]
CELL_M = 0.005
MAX_SPOT_M2 = 0.03
WHEEL_R = 0.42
# Centro de una zona lisa de la textura (px): chapa blanca y luna gris.
WHITE_PX, GLASS_PX = (640, 700), (960, 800)
# Lo que se respeta de lado (x mínima, x máxima, y mínima, y máxima): letras,
# escudo, banda, pie del retrovisor y faro. Los dos lados son simétricos.
KEEP = [(0.77, 0.99, 0.71, 0.755), (0.53, 0.645, 0.625, 0.76), (0.14, 0.295, 0.25, 0.93), (0.45, 0.67, 0.83, 1.05), (1.50, 2.3, 0.63, 0.92)]
KIND = {5120: "i1", 5121: "u1", 5122: "i2", 5123: "u2", 5125: "u4", 5126: "f4"}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}

data = open(GLB, "rb").read()
size = struct.unpack("<I", data[12:16])[0]
doc, blob = json.loads(data[20:20 + size]), data[28 + size:]

img = bpy.data.images.load(TEXTURE)
img.colorspace_settings.name = "Non-Color"
W, H = img.size
px = np.empty(W * H * 4, "f4")
img.pixels.foreach_get(px)
px = px.reshape(H, W, 4)[::-1, :, :3]  # fila 0 arriba, como en glTF


def accessor(i):
    a = doc["accessors"][i]
    v = doc["bufferViews"][a["bufferView"]]
    t, c = np.dtype(KIND[a["componentType"]]), WIDTH[a["type"]]
    at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    return np.ndarray((a["count"], c), t, blob, at, (v.get("byteStride", t.itemsize * c), t.itemsize)).copy()


def shrink(mask, n, grow=False):
    for _ in range(n):
        m = np.pad(mask, 1, constant_values=not grow)
        parts = (m[1:-1, 1:-1], m[:-2, 1:-1], m[2:, 1:-1], m[1:-1, :-2], m[1:-1, 2:])
        mask = np.logical_or.reduce(parts) if grow else np.logical_and.reduce(parts)
    return mask


def labels(mask):
    """Grupos de celdas contiguas: propaga el índice mayor hasta que no cambia."""
    lab = np.where(mask, np.arange(1, mask.size + 1).reshape(mask.shape), 0)
    while True:
        m = np.pad(lab, 1)
        new = np.maximum.reduce([m[a:m.shape[0] - 2 + a, b:m.shape[1] - 2 + b] for a in range(3) for b in range(3)]) * mask
        if (new == lab).all():
            return lab
        lab = new


def samples(p3, p2):
    """Puntos repartidos por cada triángulo: cuál es, dónde está y su color."""
    side = np.linalg.norm(p3 - np.roll(p3, 1, 1), axis=2).max(1)
    who, bary = [], []
    for steps in np.unique(n := np.ceil(side / 0.003).astype(int).clip(1, 400)):
        g = np.flatnonzero(n == steps)
        a, b = np.meshgrid(np.arange(steps), np.arange(steps))
        k = a + b < steps
        w = np.stack([a[k] + 1 / 3, b[k] + 1 / 3], 1) / steps
        w = np.column_stack([1 - w.sum(1), w])
        who.append(np.repeat(g, len(w)))
        bary.append(np.tile(w, (len(g), 1)))
    who, bary = np.concatenate(who), np.concatenate(bary)
    where = np.einsum("nk,nkd->nd", bary, p3[who])
    at = (np.einsum("nk,nkd->nd", bary, p2[who]) * (W, H)).astype(int).clip(0, W - 1)
    return who, where, px[at[:, 1], at[:, 0]]


def spots(sel, up, keep, odd, good_colour, who, where, count):
    """Triángulos con manchas en una vista (x por `up`), y cuáles no pisan lo que se respeta."""
    origin = np.array([-2.3, -1.1])
    cell = np.floor((where[sel][:, [0, up]] - origin) / CELL_M).astype(int)
    shape = (int(4.6 / CELL_M), int(2.8 / CELL_M))
    spot, good = np.zeros(shape, bool), np.zeros(shape, bool)
    np.logical_or.at(spot, tuple(cell.T), odd[sel])
    np.logical_or.at(good, tuple(cell.T), good_colour[sel])
    core = shrink(shrink(spot, 1), 1, grow=True) & spot  # sin rayas finas
    lab = labels(core)
    x, y = np.meshgrid(*(origin[k] + (np.arange(shape[k]) + 0.5) * CELL_M for k in (0, 1)), indexing="ij")
    fix = np.zeros(shape, bool)
    for l in np.unique(lab[lab > 0]):
        g = lab == l
        if g.sum() * CELL_M**2 > MAX_SPOT_M2 or keep(x[g], y[g]).any():
            continue
        ring = shrink(g, 4, grow=True) & ~shrink(g, 2, grow=True)
        if (good & ~spot)[ring].mean() > 0.6:
            fix |= shrink(g, 1, grow=True)
    hit = np.zeros(len(who), bool)
    hit[np.flatnonzero(sel)[fix[tuple(cell.T)]]] = True
    hits = np.bincount(who[hit & odd], minlength=len(count))
    held = np.bincount(who[keep(where[:, 0], where[:, up])], minlength=len(count))
    return (hits >= 3) & (hits > 0.004 * count), held < 0.05 * count


def dirty(pos, uv, tri):
    p3 = pos[tri]
    normal = np.cross(p3[:, 1] - p3[:, 0], p3[:, 2] - p3[:, 0])
    normal /= np.linalg.norm(normal, axis=1, keepdims=True) + 1e-12
    who, where, rgb = samples(p3, uv[tri])
    count = np.bincount(who, minlength=len(tri))
    light, hue = rgb.min(1), rgb.max(1) - rgb.min(1)
    low = pos[pos[:, 1] < 0.03][:, 0]  # la goma toca el suelo
    axles = (low[low < 0].mean(), low[low > 0].mean())
    dark, white = (light < 0.75) & (hue < 0.25), light > 0.85

    def keep_side(x, y):
        k = (y < 0.27) | ((y > 0.925 - (x - 0.9) * 0.05) & (x > -1.7) & (x < 1.0))  # ventanillas
        for a in axles:
            k |= np.hypot(x - a, y - 0.33) < WHEEL_R
        for x0, x1, y0, y1 in KEEP:
            k |= (x > x0) & (x < x1) & (y > y0) & (y < y1)
        return k

    facing = normal[who]
    bad = np.zeros(len(tri), bool)
    touched = bad.copy()
    for side in (1, -1):
        hit, free = spots(facing[:, 2] * side > 0.5, 1, keep_side, dark, white, who, where, count)
        bad, touched = bad | hit & free, touched | hit
    top = (facing[:, 1] > 0.5) & (where[:, 1] > 0.6)
    z = where[top & (hue > 0.3) & (where[:, 0] > 1.4)][:, 2]  # banda del capó
    z0, z1 = np.percentile(z, [2, 98])

    def keep_top(x, z):
        band = (x > 1.38) & (z > z0 - 0.01) & (z < z1 + 0.01)
        sign = (x > -0.12) & (x < 0.1) & (abs(z) < 0.3)
        return (x < -1.6) | (x > 1.6) | ((x > 0.25) & (x < 1.2)) | band | sign

    hit, free = spots(top, 2, keep_top, dark, white, who, where, count)
    bad, touched = bad | hit & free, touched | hit
    glass, _ = spots(top, 2, lambda x, z: (x < 0.3) | (x > 1.1) | (abs(z) > 0.4), light > 0.4, light < 0.35, who, where, count)
    return bad, glass & ~bad, touched | glass


def split(raw, tri, which):
    """Parte en cuatro los triángulos `which` por la mitad de cada lado."""
    t = tri[which]
    first = len(raw["POSITION"])
    for k, v in raw.items():
        mids = [(v[t[:, a]].astype("f8") + v[t[:, b]]) / 2 for a, b in ((0, 1), (1, 2), (2, 0))]
        mids = np.concatenate(mids)
        raw[k] = np.concatenate([v, (mids if v.dtype.kind == "f" else np.round(mids)).astype(v.dtype)])
    ab, bc, ca = (np.arange(len(t)) + first + k * len(t) for k in range(3))
    a, b, c = t.T
    parts = [np.stack(x, 1) for x in ((a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca))]
    return np.concatenate([tri[~which], *parts]).astype(tri.dtype)


chunks, views = [], []


def store(i, array):
    """Guarda los datos de un accessor en su propio trozo del fichero."""
    a = doc["accessors"][i]
    old = doc["bufferViews"][a["bufferView"]]
    stride = old.get("byteStride")
    raw = array.tobytes()
    if stride:
        item = array.dtype.itemsize * array.shape[1]
        raw = b"".join(raw[k:k + item].ljust(stride, b"\0") for k in range(0, len(raw), item))
    view = {k: v for k, v in old.items() if k not in ("byteOffset", "byteLength")}
    view |= {"byteOffset": sum(map(len, chunks)), "byteLength": len(raw)}
    chunks.append(raw + b"\0" * (-len(raw) % 4))
    views.append(view)
    a.pop("byteOffset", None)
    a.update(bufferView=len(views) - 1, count=len(array))


for mesh in doc["meshes"]:
    prim = mesh["primitives"][0]
    raw = {k: accessor(i) for k, i in prim["attributes"].items()}
    tri = accessor(prim["indices"]).reshape(-1, 3)
    uv = raw["TEXCOORD_0"]
    full = np.iinfo(uv.dtype).max if doc["accessors"][prim["attributes"]["TEXCOORD_0"]].get("normalized") else 1
    # Los triángulos grandes se parten para corregir solo el trozo manchado.
    for _ in range(3):
        _, _, touched = dirty(raw["POSITION"], raw["TEXCOORD_0"] / full, tri)
        p3 = raw["POSITION"][tri]
        tri = split(raw, tri, touched & (np.linalg.norm(p3 - np.roll(p3, 1, 1), axis=2).max(1) > 0.05))
    bad, glass, _ = dirty(raw["POSITION"], raw["TEXCOORD_0"] / full, tri)
    for which, spot_px in ((bad, WHITE_PX), (glass, GLASS_PX)):
        verts, index = np.unique(tri[which], return_inverse=True)
        first = len(raw["POSITION"])
        for k in raw:
            extra = raw[k][verts]
            if k == "TEXCOORD_0":
                extra[:] = np.array(spot_px) / (W, H) * full
            raw[k] = np.concatenate([raw[k], extra])
        tri[which] = (index.reshape(-1, 3) + first).astype(tri.dtype)
    assert len(raw["POSITION"]) <= np.iinfo(tri.dtype).max
    print(f"MANCHAS {mesh.get('name')}: {bad.sum()} de chapa y {glass.sum()} de parabrisas, de {len(tri)} triángulos")
    for k, i in prim["attributes"].items():
        store(i, raw[k])
    store(prim["indices"], tri.reshape(-1, 1))

doc["bufferViews"] = views
body = b"".join(chunks)
doc["buffers"][0]["byteLength"] = len(body)
head = json.dumps(doc, separators=(",", ":")).encode()
head += b" " * (-len(head) % 4)
with open(OUT, "wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(head) + len(body)))
    f.write(struct.pack("<I4s", len(head), b"JSON") + head + struct.pack("<I4s", len(body), b"BIN\0") + body)
