"""Prepara coches para el juego. Cómo tiene que ser el modelo: `docs/COCHES.md`.

Un modelo cualquiera (`.glb` o `.blend`), con las ruedas sueltas:

    blender -b --factory-startup --python-exit-code 1 --python tools/coches/convierte.py \
        -- --modelo mi_furgo.glb --nombre furgo_vieja [--escala 1.0] [--ruedas 4] [--salida assets/coches]

Los remasterizados de `MW-Coches-Blender`:

    blender -b --factory-startup --python-exit-code 1 --python tools/coches/convierte.py \
        -- <carpeta Remasterizados> assets/coches [bmw skyline aspire pizza]

Cada coche sale en `assets/coches/<nombre>/`:
- `coche.glb`: mallas en el orden de PIEZAS, en tres niveles de detalle, ya en
  los ejes del juego (frente a -Z, origen en el centro de la caja de choque).
- `atlas` (color de todo lo que no es chapa), `arm` (rugosidad y metal) y, si
  la chapa lleva dibujo, `pintura`.
- `coche.json`: sitio y radio de las ruedas, y de las luces si es de policía.
Si las ruedas de atrás son otras (se llaman `rueda2…`), van en dos mallas más, la de cerca y la de media distancia.
- `ficha.toml`: cómo es el coche. Si ya la hay, no se toca.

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
# Mallas de coche.glb: cerca (7), media distancia (7) y lejos (2).
PIEZAS = ["pintura", "resto", "calcas", "vidrio", "faros", "pilotos", "rueda"]
# Triángulos de lejos: la pintura y lo demás.
LEJOS = (1600, 2600)
MID = {"pintura": 0.25, "resto": 0.18, "calcas": 0.5, "vidrio": 0.4, "faros": 0.12, "pilotos": 0.3, "rueda": 0.14}
CARS = {
    "bmw": dict(src="BMW-M3-GTR_BMWM3GTRH/BMWM3GTRH.glb", wheel="Wheel_front_right", scale=1.0, paint="tal cual"),
    "skyline": dict(src="Nissan-Skyline-R34_SKYLINER34F/SKYLINER34F.glb", wheel="Wheel_front_right", scale=1.0, paint=None),
    # El Aspire azul no trae las ruedas aparte: se saca del de las pizzas.
    "aspire": dict(src="Pizza-Aspire_TRAFPIZZA/TRAFPIZZA.glb", wheel="Wheel_axle1_right", scale=1.06, paint="gris", sign=False),
    "pizza": dict(src="Pizza-Aspire_TRAFPIZZA/TRAFPIZZA.glb", wheel="Wheel_axle1_right", scale=1.06, paint="gris"),
    # Flota remasterizada de la Policía Nacional (Palma / España).
    "patrulla": dict(src="Policia-patrulla_COPMIDSIZE/COPMIDSIZE-ligero.glb", paint_src="Policia-patrulla_COPMIDSIZE/textures/COPMIDSIZE_SKIN1.png", wheel="front_right", scale=0.92, paint="tal cual"),
    "patrulla_suvl": dict(src="Policia-todoterreno-ligero_COPSUVL/COPSUVL-ligero.glb", paint_src="Policia-todoterreno-ligero_COPSUVL/textures/COPSUVL_SKIN1.png", wheel="front_right", scale=1.00, paint="tal cual"),
    "patrulla_suv": dict(src="Policia-todoterreno-K9_COPSUV/COPSUV-ligero.glb", paint_src="Policia-todoterreno-K9_COPSUV/textures/COPSUV_SKIN1.png", wheel="front_right", scale=0.94, paint="tal cual"),
    "patrulla_gto": dict(src="Policia-GTO_COPGTO/COPGTO-ligero.glb", paint_src="Policia-GTO_COPGTO/textures/COPGTO_SKIN1.png", wheel="front_right", scale=0.96, paint="tal cual"),
    "patrulla_corvette": dict(src="Policia-Corvette-blanco_COPSPORTHENCH/COPSPORTHENCH-ligero.glb", paint_src="Policia-Corvette-blanco_COPSPORTHENCH/textures/COPSPORTHENCH_SKIN1.png", wheel="front_right", scale=0.97, paint="tal cual"),
    "patrulla_goes": dict(src="Policia-Corvette-Cross_COPSPORT/COPSPORT-ligero.glb", paint_src="Policia-Corvette-Cross_COPSPORT/textures/COPSPORT_SKIN1.png", wheel="front_right", scale=0.97, paint="tal cual", visor_beacons=True),
}
WHEEL_PREFIXES = ("Tyre_", "Rim_", "RimBarrel_", "RimBack_", "RimCap_", "Hub", "Disc_", "DiscCentre_")
WHEEL_SLOTS = ("front_left", "front_right", "rear_left", "rear_right")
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
    if (
        "WINDSHIELD" in name
        or "HEADLIGHTGLASS" in name
        or name.startswith(("LENSCLEAR", "LENSRED", "WINDOW_FRONT.CLEARPLASTIC", "Lamp_glass", "Lamp_lens", "Bar_blue", "Bar_red", "Bar_white"))
    ):
        return "vidrio"
    # `Lamp_chrome`: bombillas y espejos de los faros en los modelos de `remaster.py`.
    if name.startswith(("HEADLIGHT_", "KIT00_HEADLIGHT_OFF", "Lamp_chrome")):
        return "faros"
    if name.startswith(("BRAKELIGHT_", "TAILLIGHT_", "KIT00_BRAKELIGHT_")):
        return "pilotos"
    if name.startswith(("BADGE", "BADGING", "DOORLINE", "CALBADGE", "RIMBADGE", "REVERSELIGHT_", "ASPLENS")):
        return "calcas"
    return "resto"


# Modelos de cualquiera: cómo se llaman sus materiales. Lo que no empiece por nada de esto es «resto».
NOMBRES = {
    "pintura": ("pintura", "paint", "chapa"),
    "vidrio": ("vidrio", "cristal", "glass", "luna"),
    "faros": ("faro", "headlight"),
    "pilotos": ("piloto", "taillight", "brakelight"),
    "calcas": ("calca", "decal", "matricula"),
}
RUEDAS, SIRENAS = ("rueda", "wheel"), ("sirena", "beacon")


def own_piece_of(name):
    return next((piece for piece, starts in NOMBRES.items() if name.lower().startswith(starts)), "resto")


def bounds(ob):
    """Centro de la caja de un objeto en el mundo."""
    pts = np.array([ob.matrix_world @ v.co for v in ob.data.vertices])
    return (pts.min(axis=0) + pts.max(axis=0)) / 2


def stop(why):
    sys.exit(f"## No se puede convertir: {why}")


def open_own(path, count):
    """Abre el modelo de alguien y comprueba que se puede convertir."""
    if path.suffix.lower() == ".blend":
        bpy.ops.wm.open_mainfile(filepath=str(path))
    elif path.suffix.lower() in (".glb", ".gltf"):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=str(path))
    else:
        stop(f"«{path.name}» no es .glb ni .blend")
    objs = [o for o in bpy.data.objects if o.type == "MESH" and len(o.data.polygons)]
    wheels = [o for o in objs if o.name.lower().startswith(RUEDAS)]
    if len(wheels) != count:
        stop(f"hacen falta {count} objetos que empiecen por «rueda» o «wheel», y hay {len(wheels)}")
    mats = {s.material.name: s.material for o in objs for s in o.material_slots if s.material}
    if any(not o.material_slots or any(s.material is None for s in o.material_slots) for o in objs):
        stop("hay piezas sin material")
    for m in mats.values():
        if not m.node_tree or not any(n.type == "BSDF_PRINCIPLED" for n in m.node_tree.nodes):
            stop(f"el material «{m.name}» no es del tipo normal de Blender (Principled BSDF)")
    if not any(own_piece_of(m) == "pintura" for m in mats):
        stop("ningún material empieza por «pintura»: hace falta para saber qué se pinta")
    return objs, wheels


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
    """Casillas de 512 px para los dibujos y de 32 px para los colores lisos, si mide 2048; más pequeño, a escala."""

    def __init__(self, size=2048, own=False):
        self.own = own
        self.size, self.cell, self.dot = size, size // 4, size // 64
        self.color = np.zeros((size, size, 4), np.float32)
        self.color[..., 3] = 1.0
        self.arm = np.ones((64, 64, 4), np.float32)
        self.arm[..., 1] = 0.6
        self.arm[..., 2] = 0.0
        self.cells, self.solids, self.known = 1, 0, {}

    def solid(self, rgba, metal, rough):
        x, y = self.solids % 16, self.solids // 16
        self.solids += 1
        d = self.dot
        self.color[y * d:(y + 1) * d, x * d:(x + 1) * d] = [*rgba[:3], 1.0]
        self.arm[y, x, 1:3] = rough, min(metal, 0.85)
        return ("liso", ((x + 0.5) / 64, (y + 0.5) / 64))

    def picture(self, d, decal):
        key = d["img"].name
        if key not in self.known:
            cell, dot = self.cell, self.dot
            x, y = self.cells % 4 * cell, self.cells // 4 * cell
            assert self.cells < 16, "no caben más dibujos"
            self.cells += 1
            px = pixels(d["img"], (cell, cell)).copy()
            if not decal:
                px[..., 3] = 1.0
            elif px[..., 3].min() > 0.99 and not self.own:
                # Letrero sin transparencia: su fondo es morado liso.
                px[..., 3] = np.clip(np.abs(px[..., :3] - BADGE_BACK).max(axis=2) / 0.4, 0, 1)
            self.color[y:y + cell, x:x + cell] = px
            self.arm[y // dot:y // dot + 16, x // dot:x // dot + 16, 1:3] = d["rough"], min(d["metal"], 0.85)
            self.known[key] = ("dibujo", (x / self.size, y / self.size))
        return self.known[key]


def wrap(uv):
    """Lleva cada triángulo al cuadro 0-1; devuelve también los que no caben."""
    uv = uv - np.floor(uv.min(axis=1, keepdims=True) + 0.02)
    return np.clip(uv, 0, 1), uv.max(axis=(1, 2)) > 1.05


def place(uv, slot):
    kind, (x, y) = slot
    if kind == "liso":
        return np.full_like(uv, 0) + np.array([x, y], np.float32)
    edge = 1 / 1024
    return np.array([x, y]) + edge + uv * (0.25 - 2 * edge)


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


# Lo que puede apartarse un punto (en UV) de la proyección plana de su cara y contar como suyo.
SE_APARTA = 0.002


def flat_maps(part):
    """Los rótulos se proyectan en plano sobre cada cara del coche: la matriz de cada una, y cuál usa cada
    triángulo (−1, ninguna; −2, color liso)."""
    pos, _, uv = part
    normal = np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0])
    size = np.maximum(np.linalg.norm(normal, axis=1), 1e-12)
    at = np.concatenate([pos, np.ones((len(pos), 3, 1))], axis=2)
    plain = np.ptp(uv, axis=1).max(axis=1) < 1e-6
    maps, off = [], []
    for axis, sign in ((a, s) for a in range(3) for s in (1, -1)):
        side = np.flatnonzero((normal[:, axis] * sign > 0.8 * size) & ~plain)
        if len(side) < 40:
            continue
        # Se ajusta a la mayoría, y lo que no encaja (cantos, piezas con su propio dibujo) se va quedando fuera.
        keep = side
        for share in (0.9, 0.8, 0.7, 0.6, 0.6, 0.6):
            m = np.linalg.lstsq(at[keep].reshape(-1, 4), uv[keep].reshape(-1, 2), rcond=1e-6)[0]
            far = np.abs(at[side] @ m - uv[side]).max(axis=(1, 2))
            keep = side[far <= np.quantile(far, share)]
        far = np.abs(at @ m - uv).max(axis=(1, 2))
        if size[side][far[side] < SE_APARTA].sum() > 0.4 * size[side].sum():
            maps.append(m)
            off.append(far)
    if not maps:
        return maps, np.where(plain, -2, -1)
    off = np.array(off)
    return maps, np.where(plain, -2, np.where(off.min(axis=0) < SE_APARTA, off.argmin(axis=0), -1))


def redrawn(part, before):
    """Al aligerar, el dibujo se arrastra y las letras se deforman: cada triángulo recupera la proyección de su cara."""
    from mathutils.bvhtree import BVHTree

    maps, use = flat_maps(before)
    pos, nor, uv = part[0], part[1], part[2].copy()
    tree = BVHTree.FromPolygons(before[0].reshape(-1, 3).tolist(), np.arange(len(use) * 3).reshape(-1, 3).tolist())
    old = np.array([tree.find_nearest(p)[2] for p in pos.mean(axis=1).tolist()])
    use = use[old]
    uv[use == -2] = before[2][old[use == -2]]
    for i, m in enumerate(maps):
        uv[use == i] = np.concatenate([pos[use == i], np.ones((int((use == i).sum()), 3, 1))], axis=2) @ m
    return pos, nor, uv


def simplify(part, ratio, lettered=False):
    ob = temp_object([part])
    mod = ob.modifiers.new("d", "DECIMATE")
    mod.ratio = ratio
    bpy.context.view_layer.update()
    ev = ob.evaluated_get(bpy.context.evaluated_depsgraph_get())
    me = bpy.data.meshes.new_from_object(ev)
    me.set_sharp_from_angle(angle=math.radians(40))
    out = corners(ob, me, ob.matrix_world.inverted())[:3]
    bpy.data.objects.remove(ob)
    return redrawn(out, part) if lettered else out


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


def wheel_slot_of(name):
    """Para modelos remasterizados con `remaster.py` (Tyre_front_right, Rim_front_right, ...)."""
    if not name.startswith(WHEEL_PREFIXES):
        return None
    for s in WHEEL_SLOTS:
        if name.endswith("_" + s):
            return s
    return None


def convert(name, cfg, src, out):
    from mathutils import Matrix, Vector

    own = cfg.get("own", False)
    if own:
        objs, own_wheels = open_own(src, cfg.get("wheels", 4))
    else:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=str(src / cfg["src"]))
        objs = [o for o in bpy.data.objects if o.type == "MESH" and not o.name.endswith("_BASE")]
    legacy_wheels = {o.name: o for o in objs if o.name.startswith("Wheel_")}
    remastered_tyres = {o.name[len("Tyre_"):]: o for o in objs if o.name.startswith("Tyre_")}
    use_remastered_wheels = not own and not legacy_wheels and bool(remastered_tyres)
    if own:
        # Mirando a −Y, como la vista frontal de Blender, la derecha del coche es −X.
        def front_right(some):
            first = min(bounds(o)[1] for o in some)
            return min((o for o in some if bounds(o)[1] < first + 0.05), key=lambda o: bounds(o)[0])

        second = [o for o in own_wheels if o.name.lower().startswith("rueda2")]
        ref_wheel = front_right([o for o in own_wheels if o not in second])
        wheel_anchors = legacy_wheels = {o.name: o for o in own_wheels}
        cfg = {**cfg, "wheel": ref_wheel.name}
        body_objs = [o for o in objs if o.name not in legacy_wheels]
    elif use_remastered_wheels:
        wheel_anchors = remastered_tyres
        ref_wheel = wheel_anchors[cfg["wheel"]]
        body_objs = [
            o for o in objs
            if wheel_slot_of(o.name) is None and not o.name.startswith(("LightBar", "Caliper_", "Pads_"))
        ]
    else:
        wheel_anchors = legacy_wheels
        ref_wheel = wheel_anchors[cfg["wheel"]]
        body_objs = [next(o for o in objs if o.name == "BODY")]
    k = cfg["scale"]
    # Largo centrado en la caja de choque y ruedas en el suelo.
    center = (lambda o: Vector(bounds(o))) if own else (lambda o: o.matrix_world.translation)
    # Los de fuera miran a −Y; los remasterizados, a +X.
    facing = Matrix.Rotation(math.pi / 2, 4, "Z") if own else Matrix.Identity(4)
    body = [facing @ o.matrix_world @ v.co for o in body_objs for v in o.data.vertices]
    xs = [p.x for p in body]
    # A lo ancho, por las ruedas: un retrovisor a un solo lado descentra la caja.
    mid_y = float(np.mean([(facing @ center(o)).y for o in own_wheels])) if own else 0.0
    floor = min((ref_wheel.matrix_world @ v.co).z for v in ref_wheel.data.vertices)
    turn = Matrix(((0, -1, 0, 0), (0, 0, 1, 0), (-1, 0, 0, 0), (0, 0, 0, 1)))
    to_game = Matrix.Translation((0, GROUND_Y, 0)) @ Matrix.Scale(k, 4) @ turn @ Matrix.Translation((-(min(xs) + max(xs)) / 2, -mid_y, -floor)) @ facing

    atlas = Atlas(cfg.get("atlas", 2048), own)
    dark = atlas.solid((0.10, 0.11, 0.12), 0.0, 0.08)
    parts = {p: [] for p in [*PIEZAS, "rueda2"]}
    other_wheel = front_right(second) if own and second else None
    tints, paint_img = [], None
    for ob in objs:
        if use_remastered_wheels:
            slot_name = wheel_slot_of(ob.name)
            wheel = slot_name is not None
            if wheel and slot_name != cfg["wheel"]:
                continue
        else:
            wheel = ob.name in legacy_wheels
            if wheel and ob.name != cfg["wheel"] and ob is not other_wheel:
                continue
        frame, rolls = to_game, "rueda"
        if wheel:
            rolls = "rueda2" if ob is other_wheel else "rueda"
            c = to_game @ center(other_wheel if ob is other_wheel else ref_wheel)
            frame = Matrix.Translation(-c) @ to_game
        pos, nor, uv, mats = corners(ob, ob.data, frame)
        for mi, slot in enumerate(ob.material_slots):
            mat, sel = slot.material, mats == mi
            if not sel.any() or mat.name.startswith(SKIP):
                continue
            kind = own_piece_of(mat.name) if own else piece_of(mat.name)
            if cfg.get("sign") is False:
                if mat.name.startswith("BADGING"):
                    continue
                if mat.name.startswith("WINDOW_MASK"):
                    # El cartel del techo y la antena, trozos sueltos que asoman.
                    sel[sel] = ~tall_islands(pos[sel], GROUND_Y + 1.47 * k)
            d = describe(mat)
            t, wide = wrap(uv[sel])
            if wheel and kind in ("pintura", "vidrio"):
                kind = "resto"
            if kind == "pintura":
                paint_img = d["img"]
                # La V de Blender va hacia arriba y la del juego hacia abajo.
                parts[kind].append((pos[sel], nor[sel], t * [1, -1] + [0, 1]))
                continue
            if kind == "vidrio":
                rgba = average(d)
                if own:
                    rgba[3] = min(rgba[3], 0.7)
                elif "WINDSHIELD" in mat.name and not mat.name.startswith(("LENS", "Bar_", "Lamp_")):
                    rgba = np.array([0.06, 0.07, 0.08, 0.66])
                elif mat.name.startswith("Bar_"):
                    # Cúpulas azules/claras del puente policial: conservar su tono traslúcido.
                    rgba = np.array([*d["color"][:3], max(float(d["color"][3]), 0.55)])
                tints.append(np.tile([*linear(rgba[:3]), rgba[3]], (sel.sum() * 3, 1)))
                parts[kind].append((pos[sel], nor[sel], t))
                continue
            # Mantener en color liso las texturas repetidas o decorativas que no necesitan casilla en el atlas.
            flat = (
                d["img"] is None
                or max(d["img"].size) <= 16
                or wide.mean() > 0.15
                or mat.name.startswith(("CARBOTTOM", "CARBONFIBRE", "GRILL_", "WINDOW_MASK", "REAR_DEFROSTER", "ENGINE."))
            )
            slot = atlas.solid(average(d), d["metal"], d["rough"]) if flat else atlas.picture(d, kind == "calcas")
            if kind == "calcas" and wheel:
                kind = rolls
                keep = opaque(d["img"], t)
                sel[sel] = keep
                t = t[keep]
            elif wheel:
                kind = rolls
            parts[kind].append((pos[sel], nor[sel], place(t, slot) * [1, -1] + [0, 1]))

    none = (np.zeros((1, 3, 3)), np.tile([0.0, 1.0, 0.0], (1, 3, 1)), np.zeros((1, 3, 2)))
    whole = {p: tuple(np.concatenate(a) for a in zip(*v)) if v else none for p, v in parts.items()}
    tint = np.concatenate(tints) if tints else np.tile([0.0, 0.0, 0.0, 1.0], (3, 1))
    glb, count = Glb(), []
    count.append(sum(glb.mesh(p, whole[p], tint if p == "vidrio" else None) for p in PIEZAS))
    letters = own and cfg["paint"] == "tal cual"
    mids = {p: whole[p] if whole[p] is none else simplify(whole[p], MID[p], letters and p == "pintura") for p in PIEZAS}
    # De lejos, todas las lunas del mismo tono.
    glass = lambda part: np.tile([*linear([0.06, 0.07, 0.08]), 0.72], (len(part[0]) * 3, 1))
    count.append(sum(glb.mesh(p + "-media", mids[p], glass(mids[p]) if p == "vidrio" else None) for p in PIEZAS))
    spots = [[*(to_game @ center(o))] for o in wheel_anchors.values()]
    twin = [i for i, o in enumerate(wheel_anchors.values()) if own and o in second]
    far_paint, far_rest = cfg.get("lejos", LEJOS)
    far = [mids["resto"], mids["faros"], mids["pilotos"]]
    pane = mids["vidrio"]
    far.append((pane[0], pane[1], place(pane[2], dark) * [1, -1] + [0, 1]))
    for i, s in enumerate(spots):
        side = np.array([1.0, 1.0, 1.0]) if s[0] > -0.01 else np.array([-1.0, 1.0, -1.0])
        w = simplify(whole["rueda2" if i in twin else "rueda"], 0.03 if far_rest < 5000 else 0.06)
        far.append((w[0] * side + np.array(s), w[1] * side, w[2]))
    lo = [simplify(whole["pintura"], min(1.0, far_paint / len(whole["pintura"][0])), letters)]
    rest = tuple(np.concatenate(a) for a in zip(*far))
    lo.append(simplify(rest, min(1.0, far_rest / len(rest[0]))))
    count.append(glb.mesh("pintura-lejos", lo[0]) + glb.mesh("resto-lejos", lo[1]))
    if twin:
        count.append(glb.mesh("rueda2", whole["rueda2"]) + glb.mesh("rueda2-media", simplify(whole["rueda2"], MID["rueda"])))

    dest = out / name
    dest.mkdir(parents=True, exist_ok=True)
    glb.save(dest / "coche.glb")
    save_texture(atlas.color, dest / "atlas", True)
    save_texture(atlas.arm, dest / "arm", False)
    if cfg["paint"] and (paint_img or not own):
        if cfg.get("paint_src") and (src / cfg["paint_src"]).exists():
            hd_paint = bpy.data.images.load(str(src / cfg["paint_src"]), check_existing=False)
            px = pixels(hd_paint, (2048, 2048))
            bpy.data.images.remove(hd_paint)
        else:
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
    meta = dict(wheels=[[round(c, 4) for c in s] for s in spots], radius=round(radius, 4))
    if twin:
        meta["twin"], meta["twin_radius"] = twin, round(float(np.abs(whole["rueda2"][0][..., 1]).max()), 4)
    # Posición exacta de los destellos azules del puente (o del visor interior en deportivos sin puente).
    bar_objs = [o for o in objs if (o.name.lower().startswith(SIRENAS) if own else o.name.startswith("LightBar_"))]
    if bar_objs:
        bpts = np.array([to_game @ (o.matrix_world @ v.co) for o in bar_objs for v in o.data.vertices])
        left = bpts[bpts[:, 0] < -0.10]
        right = bpts[bpts[:, 0] > 0.10]
        if len(left) and len(right):
            meta["beacons"] = [
                [round(float(v), 4) for v in left.mean(axis=0)],
                [round(float(v), 4) for v in right.mean(axis=0)],
            ]
    elif cfg.get("visor_beacons"):
        # Estroboscópicos tras la parte superior del parabrisas (Corvette G.O.E.S.), dentro del cristal.
        y_top = float(allp[:, 1].max()) - 0.17
        z_visor = 0.05
        meta["beacons"] = [[-0.25, round(y_top, 4), z_visor], [0.25, round(y_top, 4), z_visor]]
    (dest / "coche.json").write_text(json.dumps(meta) + "\n")
    if not (dest / "ficha.toml").exists():
        known = Path(__file__).parent / "fichas" / name / "ficha.toml"
        (dest / "ficha.toml").write_text(known.read_text() if known.exists() else FICHA.format(name=name, police='"policia"' if "beacons" in meta else ""))
    print(f"## {name}: triángulos {count}, chapa {allp.min(0).round(2)} a {allp.max(0).round(2)}, radio {radius:.3f}, ruedas {np.round(spots, 2).tolist()}, beacons {meta.get('beacons')}, dibujos {atlas.cells - 1}, lisos {atlas.solids}")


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


FICHA = """# Cómo es este coche. Guía: docs/COCHES.md
nombre = "{name}"
conduce_como = "berlina"        # utilitario, berlina, todoterreno o deportivo
etiquetas = [{police}]
frecuencia = 5                  # 0 no sale, 1 raro, 10 muy visto
# colores = ["blanco", "rojo", "#1e90ff"]   # sin esto, cualquiera de la calle
autor = "Escribe aquí quién lo ha hecho"
licencia = "privado"            # CC0-1.0 o CC-BY-4.0 si se puede repartir
procedencia = ""
"""


def main(args):
    if "--modelo" in args:
        import argparse

        cli = argparse.ArgumentParser(prog="convierte.py")
        cli.add_argument("--modelo", type=Path, required=True)
        cli.add_argument("--nombre", required=True)
        cli.add_argument("--escala", type=float, default=1.0)
        cli.add_argument("--ruedas", type=int, default=4)
        cli.add_argument("--salida", type=Path, default=Path("assets/coches"))
        a = cli.parse_args(args)
        if a.nombre != Path(a.nombre).name or a.nombre.startswith("."):
            stop("el nombre es el de una carpeta, sin barras")
        convert(a.nombre, dict(own=True, scale=a.escala, wheels=a.ruedas, paint="tal cual"), a.modelo.resolve(), a.salida)
    else:
        for car in args[2:] or CARS:
            convert(car, CARS[car], Path(args[0]), Path(args[1]))


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1:])
