"""Prepara para el juego los coches remasterizados de `MW-Coches-Blender`.

    blender -b --factory-startup --python-exit-code 1 --python tools/coches/convierte.py \
        -- <carpeta Remasterizados> assets/coches [bmw skyline aspire pizza]

Cada coche sale en `assets/coches/<nombre>/`:
- `coche.glb`: mallas en el orden de PIEZAS, en tres niveles de detalle, ya en
  los ejes del juego (frente a -Z, origen en el centro de la caja de choque).
- `atlas` (color de todo lo que no es chapa), `arm` (rugosidad y metal) y, si
  la chapa lleva dibujo, `pintura`.
- `coche.json`: sitio y radio de las ruedas.

Los modelos no se guardan en git (ver `docs/CONDUCCION.md`). Usa KTX-Software
si está en OC_KTX_BIN; si no, deja las texturas en PNG.
"""
import json
import math
import os
import struct
import subprocess
import sys
from pathlib import Path

import bpy
import numpy as np

GROUND_Y = -0.75
ATLAS, CELL, SOLID = 2048, 512, 32
# Mallas de coche.glb: cerca (7), media distancia (7) y lejos (2).
PIEZAS = ["pintura", "resto", "calcas", "vidrio", "faros", "pilotos", "rueda"]
MID = {"pintura": 0.25, "resto": 0.18, "calcas": 0.5, "vidrio": 0.4, "faros": 0.12, "pilotos": 0.3, "rueda": 0.14}
CARS = {
    "bmw": dict(src="BMW-M3-GTR_BMWM3GTRH/BMWM3GTRH.glb", wheel="Wheel_front_right", scale=1.0, paint="tal cual"),
    "skyline": dict(src="Nissan-Skyline-R34_SKYLINER34F/SKYLINER34F.glb", wheel="Wheel_front_right", scale=1.0, paint=None),
    # El Aspire azul no trae las ruedas aparte: se saca del de las pizzas.
    "aspire": dict(src="Pizza-Aspire_TRAFPIZZA/TRAFPIZZA.glb", wheel="Wheel_axle1_right", scale=1.06, paint="gris", sign=False),
    "pizza": dict(src="Pizza-Aspire_TRAFPIZZA/TRAFPIZZA.glb", wheel="Wheel_axle1_right", scale=1.06, paint="gris"),
}
SKIP = ("DRIVER_PLAYER",)
BADGE_BACK = np.array([33, 16, 58]) / 255


def linear(c):
    c = np.asarray(c, dtype=np.float64)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def encoded(c):
    c = np.asarray(c, dtype=np.float64)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 0) ** (1 / 2.4) - 0.055)


def pixels(img, size=None):
    if size:
        img = img.copy()
        img.scale(*size)
    out = np.empty(img.size[0] * img.size[1] * 4, dtype=np.float32)
    img.pixels.foreach_get(out)
    return out.reshape(img.size[1], img.size[0], 4)


def describe(mat):
    """Imagen, color (codificado, RGBA), metal, rugosidad y si es transparente."""
    node = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    img = next((n.image for n in mat.node_tree.nodes if n.type == "TEX_IMAGE" and n.image), None)
    base = node.inputs["Base Color"].default_value
    alpha = node.inputs["Alpha"].default_value
    return dict(
        img=img,
        color=np.append(encoded(base[:3]), alpha),
        metal=node.inputs["Metallic"].default_value,
        rough=node.inputs["Roughness"].default_value,
    )


def piece_of(name):
    if name.startswith("SKIN1"):
        return "pintura"
    if "WINDSHIELD" in name or name.startswith(("LENSCLEAR", "LENSRED")):
        return "vidrio"
    if name.startswith("HEADLIGHT_"):
        return "faros"
    if name.startswith(("BRAKELIGHT_", "TAILLIGHT_")):
        return "pilotos"
    if name.startswith(("BADGE", "CALBADGE", "RIMBADGE", "REVERSELIGHT_", "ASPLENS")):
        return "calcas"
    return "resto"


def corners(obj, mesh, to_game):
    """Triángulos de una malla: posición, normal y UV por esquina, y material."""
    mesh.calc_loop_triangles()
    n = len(mesh.loop_triangles)
    loops = np.empty(n * 3, np.int32)
    verts = np.empty(n * 3, np.int32)
    mats = np.empty(n, np.int32)
    mesh.loop_triangles.foreach_get("loops", loops)
    mesh.loop_triangles.foreach_get("vertices", verts)
    mesh.loop_triangles.foreach_get("material_index", mats)
    co = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", co)
    nor = np.empty(len(mesh.loops) * 3, np.float32)
    mesh.corner_normals.foreach_get("vector", nor)
    uv = np.zeros(len(mesh.loops) * 2, np.float32)
    if mesh.uv_layers:
        mesh.uv_layers[0].data.foreach_get("uv", uv)
    m = np.array(to_game @ obj.matrix_world)
    pos = co.reshape(-1, 3)[verts] @ m[:3, :3].T + m[:3, 3]
    nor = nor.reshape(-1, 3)[loops] @ np.linalg.inv(m[:3, :3])
    nor /= np.maximum(np.linalg.norm(nor, axis=1, keepdims=True), 1e-9)
    return pos.reshape(-1, 3, 3), nor.reshape(-1, 3, 3), uv.reshape(-1, 2)[loops].reshape(-1, 3, 2), mats


class Atlas:
    """Casillas de 512 px para los dibujos y de 32 px para los colores lisos."""

    def __init__(self):
        self.color = np.zeros((ATLAS, ATLAS, 4), np.float32)
        self.color[..., 3] = 1.0
        self.arm = np.ones((ATLAS // SOLID, ATLAS // SOLID, 4), np.float32)
        self.arm[..., 1] = 0.6
        self.arm[..., 2] = 0.0
        self.cells, self.solids, self.known = 1, 0, {}

    def solid(self, rgba, metal, rough):
        x, y = self.solids % 16, self.solids // 16
        self.solids += 1
        self.color[y * SOLID:(y + 1) * SOLID, x * SOLID:(x + 1) * SOLID] = [*rgba[:3], 1.0]
        self.arm[y, x, 1:3] = rough, min(metal, 0.85)
        return ("liso", ((x + 0.5) * SOLID / ATLAS, (y + 0.5) * SOLID / ATLAS))

    def picture(self, d, decal):
        key = d["img"].name
        if key not in self.known:
            x, y = self.cells % 4 * CELL, self.cells // 4 * CELL
            assert self.cells < 16, "no caben más dibujos"
            self.cells += 1
            px = pixels(d["img"], (CELL, CELL)).copy()
            if not decal:
                px[..., 3] = 1.0
            elif px[..., 3].min() > 0.99:
                # Letrero sin transparencia: su fondo es morado liso.
                px[..., 3] = np.clip(np.abs(px[..., :3] - BADGE_BACK).max(axis=2) / 0.4, 0, 1)
            self.color[y:y + CELL, x:x + CELL] = px
            k = CELL // SOLID
            self.arm[y // SOLID:y // SOLID + k, x // SOLID:x // SOLID + k, 1:3] = d["rough"], min(d["metal"], 0.85)
            self.known[key] = ("dibujo", (x / ATLAS, y / ATLAS))
        return self.known[key]


def wrap(uv):
    """Lleva cada triángulo al cuadro 0-1; devuelve también los que no caben."""
    uv = uv - np.floor(uv.min(axis=1, keepdims=True) + 0.02)
    return np.clip(uv, 0, 1), uv.max(axis=(1, 2)) > 1.05


def place(uv, slot):
    kind, (x, y) = slot
    if kind == "liso":
        return np.full_like(uv, 0) + np.array([x, y], np.float32)
    edge = 2.0 / ATLAS
    return np.array([x, y]) + edge + uv * (CELL / ATLAS - 2 * edge)


def average(d):
    if d["img"] is None:
        return d["color"]
    px = pixels(d["img"]).reshape(-1, 4)
    return np.array([*encoded((linear(px[:, :3])).mean(axis=0)), px[:, 3].mean()])


def temp_object(parts):
    """Junta trozos (pos, nor, uv) en una malla soldada, para simplificarla."""
    pos = np.concatenate([p[0] for p in parts]).reshape(-1, 3)
    uv = np.concatenate([p[2] for p in parts]).reshape(-1, 2)
    weld, idx = np.unique(np.round(pos, 4), axis=0, return_inverse=True)
    tris = idx.reshape(-1, 3)
    ok = (tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 0] != tris[:, 2])
    me = bpy.data.meshes.new("t")
    me.from_pydata(weld.tolist(), [], tris[ok].tolist())
    me.uv_layers.new().data.foreach_set("uv", uv.reshape(-1, 3, 2)[ok].astype(np.float32).ravel())
    me.shade_smooth()
    ob = bpy.data.objects.new("t", me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def simplify(part, ratio):
    ob = temp_object([part])
    mod = ob.modifiers.new("d", "DECIMATE")
    mod.ratio = ratio
    bpy.context.view_layer.update()
    ev = ob.evaluated_get(bpy.context.evaluated_depsgraph_get())
    me = bpy.data.meshes.new_from_object(ev)
    me.set_sharp_from_angle(angle=math.radians(40))
    out = corners(ob, me, ob.matrix_world.inverted())[:3]
    bpy.data.objects.remove(ob)
    return out


class Glb:
    def __init__(self):
        self.bin, self.views, self.acc, self.meshes = b"", [], [], []

    def data(self, arr, target, kind, comp, bounds=False):
        raw = arr.tobytes()
        self.views.append(dict(buffer=0, byteOffset=len(self.bin), byteLength=len(raw), target=target))
        self.bin += raw + b"\0" * (-len(raw) % 4)
        a = dict(bufferView=len(self.views) - 1, componentType=comp, count=len(arr), type=kind)
        if bounds:
            a.update(min=arr.min(axis=0).tolist(), max=arr.max(axis=0).tolist())
        self.acc.append(a)
        return len(self.acc) - 1

    def mesh(self, name, part, color=None):
        pos, nor, uv = [a.reshape(-1, a.shape[-1]).astype(np.float32) for a in part]
        cols = [pos, nor, uv] + ([color.astype(np.float32)] if color is not None else [])
        rows, idx = np.unique(np.concatenate(cols, axis=1).round(5), axis=0, return_inverse=True)
        rows = rows.astype(np.float32)
        att = dict(
            POSITION=self.data(rows[:, :3].copy(), 34962, "VEC3", 5126, True),
            NORMAL=self.data(rows[:, 3:6].copy(), 34962, "VEC3", 5126),
            TEXCOORD_0=self.data(rows[:, 6:8].copy(), 34962, "VEC2", 5126),
        )
        if color is not None:
            att["COLOR_0"] = self.data(rows[:, 8:12].copy(), 34962, "VEC4", 5126)
        ix = self.data(idx.astype(np.uint32).ravel(), 34963, "SCALAR", 5125)
        self.meshes.append(dict(name=name, primitives=[dict(attributes=att, indices=ix)]))
        return len(pos) // 3

    def save(self, path):
        doc = dict(asset=dict(version="2.0"), buffers=[dict(byteLength=len(self.bin))], bufferViews=self.views,
                   accessors=self.acc, meshes=self.meshes)
        js = json.dumps(doc).encode()
        js += b" " * (-len(js) % 4)
        head = struct.pack("<III", 0x46546C67, 2, 28 + len(js) + len(self.bin))
        path.write_bytes(head + struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(self.bin), 0x004E4942) + self.bin)


def save_texture(px, path, srgb):
    """Blender guarda de abajo arriba, igual que sus UV: se da la vuelta a ambos."""
    h, w = px.shape[:2]
    img = bpy.data.images.new("t", w, h, alpha=True)
    img.colorspace_settings.name = "sRGB" if srgb else "Non-Color"
    img.alpha_mode = "CHANNEL_PACKED"
    img.pixels.foreach_set(px.astype(np.float32).ravel())
    img.filepath_raw, img.file_format = str(path.with_suffix(".png")), "PNG"
    img.save()
    ktx = os.environ.get("OC_KTX_BIN")
    if not ktx:
        return
    png, tmp, out = path.with_suffix(".png"), path.with_suffix(".tmp.ktx2"), path.with_suffix(".ktx2")
    space = ["--assign_oetf", "srgb" if srgb else "linear", "--assign_primaries", "srgb" if srgb else "bt709"]
    subprocess.run([f"{ktx}/toktx", "--t2", "--encode", "uastc", "--uastc_quality", "1", "--genmipmap", *space, str(tmp), str(png)], check=True)
    subprocess.run([f"{ktx}/ktx", "transcode", "--target", "bc7", str(tmp), str(out)], check=True)
    tmp.unlink()
    png.unlink()


def convert(name, cfg, src, out):
    from mathutils import Matrix

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(src / cfg["src"]))
    objs = [o for o in bpy.data.objects if o.type == "MESH" and not o.name.endswith("_BASE")]
    wheels = {o.name: o for o in objs if o.name.startswith("Wheel_")}
    body = next(o for o in objs if o.name == "BODY")
    k = cfg["scale"]
    # Largo centrado en la caja de choque y ruedas en el suelo.
    xs = [(body.matrix_world @ v.co).x for v in body.data.vertices]
    floor = min((wheels[cfg["wheel"]].matrix_world @ v.co).z for v in wheels[cfg["wheel"]].data.vertices)
    turn = Matrix(((0, -1, 0, 0), (0, 0, 1, 0), (-1, 0, 0, 0), (0, 0, 0, 1)))
    to_game = Matrix.Translation((0, GROUND_Y, 0)) @ Matrix.Scale(k, 4) @ turn @ Matrix.Translation((-(min(xs) + max(xs)) / 2, 0, -floor))

    atlas = Atlas()
    dark = atlas.solid((0.10, 0.11, 0.12), 0.0, 0.08)
    parts = {p: [] for p in PIEZAS}
    tints, paint_img = [], None
    for ob in objs:
        wheel = ob.name in wheels
        if wheel and ob.name != cfg["wheel"]:
            continue
        frame = to_game
        if wheel:
            c = to_game @ ob.matrix_world.translation
            frame = Matrix.Translation(-c) @ to_game
        pos, nor, uv, mats = corners(ob, ob.data, frame)
        for mi, slot in enumerate(ob.material_slots):
            mat, sel = slot.material, mats == mi
            if not sel.any() or mat.name.startswith(SKIP):
                continue
            kind = piece_of(mat.name)
            if cfg.get("sign") is False:
                if mat.name.startswith("BADGING"):
                    continue
                if mat.name.startswith("WINDOW_MASK"):
                    # El cartel del techo y la antena, trozos sueltos que asoman.
                    sel[sel] = ~tall_islands(pos[sel], GROUND_Y + 1.47 * k)
            d = describe(mat)
            t, wide = wrap(uv[sel])
            if kind == "pintura":
                paint_img = d["img"]
                # La V de Blender va hacia arriba y la del juego hacia abajo.
                parts[kind].append((pos[sel], nor[sel], t * [1, -1] + [0, 1]))
                continue
            if kind == "vidrio":
                rgba = average(d)
                if "WINDSHIELD" in mat.name and not mat.name.startswith("LENS"):
                    rgba = np.array([0.06, 0.07, 0.08, 0.66])
                tints.append(np.tile([*linear(rgba[:3]), rgba[3]], (sel.sum() * 3, 1)))
                parts[kind].append((pos[sel], nor[sel], t))
                continue
            flat = d["img"] is None or max(d["img"].size) <= 16 or wide.mean() > 0.15
            slot = atlas.solid(average(d), d["metal"], d["rough"]) if flat else atlas.picture(d, kind == "calcas")
            if kind == "calcas" and wheel:
                kind = "rueda"
                keep = opaque(d["img"], t)
                sel[sel] = keep
                t = t[keep]
            elif wheel:
                kind = "rueda"
            parts[kind].append((pos[sel], nor[sel], place(t, slot) * [1, -1] + [0, 1]))

    none = (np.zeros((1, 3, 3)), np.tile([0.0, 1.0, 0.0], (1, 3, 1)), np.zeros((1, 3, 2)))
    whole = {p: tuple(np.concatenate(a) for a in zip(*v)) if v else none for p, v in parts.items()}
    tint = np.concatenate(tints)
    glb, count = Glb(), []
    count.append(sum(glb.mesh(p, whole[p], tint if p == "vidrio" else None) for p in PIEZAS))
    mids = {p: whole[p] if whole[p] is none else simplify(whole[p], MID[p]) for p in PIEZAS}
    # De lejos, todas las lunas del mismo tono.
    glass = lambda part: np.tile([*linear([0.06, 0.07, 0.08]), 0.72], (len(part[0]) * 3, 1))
    count.append(sum(glb.mesh(p + "-media", mids[p], glass(mids[p]) if p == "vidrio" else None) for p in PIEZAS))
    spots = [[*(to_game @ o.matrix_world.translation)] for o in wheels.values()]
    far = [mids["resto"], mids["faros"], mids["pilotos"]]
    pane = mids["vidrio"]
    far.append((pane[0], pane[1], place(pane[2], dark) * [1, -1] + [0, 1]))
    for s in spots:
        side = np.array([1.0, 1.0, 1.0]) if s[0] > 0 else np.array([-1.0, 1.0, -1.0])
        w = simplify(whole["rueda"], 0.03)
        far.append((w[0] * side + np.array(s), w[1] * side, w[2]))
    lo = [simplify(whole["pintura"], min(1.0, 1600 / len(whole["pintura"][0])))]
    rest = tuple(np.concatenate(a) for a in zip(*far))
    lo.append(simplify(rest, min(1.0, 2600 / len(rest[0]))))
    count.append(glb.mesh("pintura-lejos", lo[0]) + glb.mesh("resto-lejos", lo[1]))

    dest = out / name
    dest.mkdir(parents=True, exist_ok=True)
    glb.save(dest / "coche.glb")
    save_texture(atlas.color, dest / "atlas", True)
    save_texture(atlas.arm, dest / "arm", False)
    if cfg["paint"]:
        px = pixels(paint_img, (2048, 2048))
        if cfg["paint"] == "gris":
            # Chapa en gris claro, con su suciedad y sus juntas, para teñirla.
            v = px[..., :3].max(axis=2)
            v = np.clip(v / np.percentile(v, 75), 0, 1)
            px[..., :3] = v[..., None]
        px[..., 3] = 1.0
        save_texture(px, dest / "pintura", True)
    radius = float(np.abs(whole["rueda"][0][..., 1]).max())
    allp = whole["pintura"][0].reshape(-1, 3)
    (dest / "coche.json").write_text(json.dumps(dict(wheels=[[round(c, 4) for c in s] for s in spots], radius=round(radius, 4))) + "\n")
    print(f"## {name}: triángulos {count}, chapa {allp.min(0).round(2)} a {allp.max(0).round(2)}, radio {radius:.3f}, ruedas {np.round(spots, 2).tolist()}, dibujos {atlas.cells - 1}, lisos {atlas.solids}")


def opaque(img, t):
    """Triángulos de una calca que caen en zona visible (la rueda no lleva transparencia)."""
    px = pixels(img)
    mid = t.mean(axis=1)
    x = (mid[:, 0] * (px.shape[1] - 1)).astype(int)
    y = (mid[:, 1] * (px.shape[0] - 1)).astype(int)
    return px[y, x, 3] > 0.5


def tall_islands(pos, limit):
    """Marca los triángulos de los trozos sueltos que pasan de `limit` de alto."""
    _, idx = np.unique(np.round(pos.reshape(-1, 3), 3), axis=0, return_inverse=True)
    tris = idx.reshape(-1, 3)
    label = np.arange(tris.max() + 1)
    while True:
        low = label[tris].min(axis=1)
        new = label.copy()
        np.minimum.at(new, tris.ravel(), np.repeat(low, 3))
        if (new == label).all():
            break
        label = new
    top = np.full(len(label), -9.0)
    np.maximum.at(top, label[tris].ravel(), pos.reshape(-1, 3)[:, 1])
    return top[label[tris[:, 0]]] > limit


args = sys.argv[sys.argv.index("--") + 1:]
for car in args[2:] or CARS:
    convert(car, CARS[car], Path(args[0]), Path(args[1]))
