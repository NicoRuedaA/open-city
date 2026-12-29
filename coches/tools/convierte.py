"""Prepara coches para el juego. Cómo tiene que ser el modelo: https://github.com/NicoRuedaA/open-city/blob/main/docs/COCHES.md.

Un modelo cualquiera (`.glb` o `.blend`), con las ruedas sueltas:

    blender -b --factory-startup --python-exit-code 1 --python tools/convierte.py \
        -- --modelo mi_furgo.glb --nombre furgo_vieja [--escala 1.0] [--ruedas 4] [--salida listos]

Los remasterizados de `MW-Coches-Blender`:

    blender -b --factory-startup --python-exit-code 1 --python tools/convierte.py \
        -- <carpeta Remasterizados> listos [bmw skyline aspire pizza]

Para rehacer en los ya convertidos solo lo que se ve a media distancia y de lejos:

    blender -b --factory-startup --python-exit-code 1 --python tools/convierte.py -- --lejos listos/seat_ibiza …

Cada coche sale en `listos/<nombre>/`:
- `coche.glb`: mallas en el orden de PIEZAS, en tres niveles de detalle, ya en
  los ejes del juego (frente a -Z, origen en el centro de la caja de choque).
- `atlas` (color de todo lo que no es chapa), `arm` (rugosidad y metal) y, si
  la chapa lleva dibujo, `pintura`.
- `coche.json`: sitio y radio de las ruedas, y de las luces si es de policía.
Si las ruedas de atrás son otras (se llaman `rueda2…`), van en dos mallas más, la de cerca y la de media distancia.
- `ficha.toml`: cómo es el coche. Si ya la hay, no se toca.

Los modelos no se guardan en git (ver https://github.com/NicoRuedaA/open-city/blob/main/docs/CONDUCCION.md). Usa KTX-Software
si está en OC_KTX_BIN; si no, deja las texturas en PNG.
"""
import json
import math
import os
import struct
import subprocess
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

GROUND_Y = -0.75
# Mallas de coche.glb: cerca (7), media distancia (7) y lejos (2).
PIEZAS = ["pintura", "resto", "calcas", "vidrio", "faros", "pilotos", "rueda"]
# Triángulos de lejos, la pintura y lo demás sin ruedas: se prueba de menos a más hasta que la silueta pierda
# menos de PIERDE (%) por el lado que peor quede, sin pasar en total de CABEN (lo que admite `validate`).
# Un patinete es tan pequeño que le bastan los cuatro primeros.
LEJOS = ((1600, 1600), (2000, 2600), (2800, 4000), (3500, 6000), (4500, 9000), (5000, 13000))
PIERDE = 5.0
CABEN = 109_000
# Lo mismo con cada rueda, a media distancia y de lejos.
RUEDA = ((600, 900), (270, 450))
# A media distancia, la parte de cada pieza con la que se empieza, y el tope al que se sube.
MEDIA = 20_000
MID = {"pintura": 0.25, "resto": 0.18, "calcas": 0.5, "vidrio": 0.4, "faros": 0.12, "pilotos": 0.3}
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
    """Al aligerar, el dibujo se arrastra y las letras se deforman: cada triángulo recupera la proyección de su cara.
    La votan siete de sus puntos, entre las caras de antes que miran al mismo lado: solo con el centro, un triángulo
    grande podía tapar las letras con el color liso de al lado o con el de la chapa de dentro."""
    maps, use = flat_maps(before)
    pos, nor, uv = part[0], part[1], part[2].copy()
    wall, mine, theirs = tree(before[0]), facing(pos), facing(before[0])
    votes = np.empty((len(pos), 7), int)
    for k, w in enumerate(((1, 1, 1), (4, 1, 1), (1, 4, 1), (1, 1, 4), (4, 4, 1), (4, 1, 4), (1, 4, 4))):
        for i, p in enumerate(np.einsum("k,ikx->ix", np.array(w) / sum(w), pos)):
            face = wall.find_nearest(Vector(p))[2]
            if theirs[face] @ mine[i] <= 0.5:
                near = [f for f in wall.find_nearest_range(Vector(p), 0.06) if theirs[f[2]] @ mine[i] > 0.5]
                face = min(near, key=lambda f: f[3])[2] if near else face
            votes[i, k] = face
    for i, old in enumerate(votes):
        found, count = np.unique(use[old], return_counts=True)
        won = found[count.argmax()]
        if won == -2:
            tones, count = np.unique(before[2][old[use[old] == -2], 0], axis=0, return_counts=True)
            uv[i] = tones[count.argmax()]
        elif won >= 0:
            uv[i] = np.concatenate([pos[i], np.ones((3, 1))], axis=1) @ maps[won]
    return pos, nor, uv


def facing(pos):
    """Hacia dónde mira cada triángulo."""
    way = np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0])
    return way / np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-12)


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


def tree(pos):
    return BVHTree.FromPolygons(pos.reshape(-1, 3).tolist(), np.arange(len(pos) * 3).reshape(-1, 3).tolist())


def rays(pos, ways, step):
    """Rayos en rejilla hacia el coche desde cada dirección de `ways`: de dónde sale cada uno y hacia dónde va."""
    pts = pos.reshape(-1, 3)
    for way in ways:
        way = np.array(way, float) / np.linalg.norm(way)
        side = np.cross(way, [0.0, 1.0, 0.0] if abs(way[1]) < 0.9 else [0.0, 0.0, 1.0])
        side /= np.linalg.norm(side)
        up = np.cross(side, way)
        u, v, w = pts @ side, pts @ up, pts @ way
        for a in np.arange(u.min() + step / 2, u.max(), step):
            for b in np.arange(v.min() + step / 2, v.max(), step):
                yield Vector(side * a + up * b + way * (w.min() - 1)), Vector(way)


def first(wall, at, way):
    """El primer triángulo que se ve por ese rayo y a qué distancia. El juego no dibuja los que están de espaldas."""
    gone = 0.0
    for _ in range(12):
        where, normal, face, far = wall.ray_cast(at, way)
        if face is None:
            break
        gone += far
        if normal.dot(way) < 0:
            return face, gone
        at, gone = where + way * 1e-4, gone + 1e-4
    return None, None


def outside(pos, step):
    """Qué triángulos se ven desde la calle o desde arriba, con sus vecinos. Las lunas tapan: de lejos son opacas."""
    ways = [(-math.sin(a), -t, -math.cos(a)) for t in (0.05, 0.6) for a in np.arange(12) * math.pi / 6] + [(0, -1, 0)]
    wall, hit = tree(pos), np.zeros(len(pos), bool)
    for at, way in rays(pos, ways, step):
        found = first(wall, at, way)[0]
        if found is not None:
            hit[found] = True
    weld = np.unique(np.round(pos.reshape(-1, 3), 4), axis=0, return_inverse=True)[1].reshape(-1, 3)
    near = np.zeros(weld.max() + 1, bool)
    near[weld[hit]] = True
    return near[weld].any(axis=1)


def flatten(part, tiny, angle=6):
    """Une las caras casi planas del mismo color y quita las piezas sueltas más pequeñas que `tiny` (m)."""
    pos = part[0]
    weld = np.unique(np.round(pos.reshape(-1, 3), 4), axis=0, return_inverse=True)[1].reshape(-1, 3)
    label = np.arange(weld.max() + 1)
    while True:
        new = label.copy()
        np.minimum.at(new, weld.ravel(), np.repeat(label[weld].min(axis=1), 3))
        if (new == label).all():
            break
        label = new
    piece, low, high = label[weld[:, 0]], np.full((len(label), 3), 9e9), np.full((len(label), 3), -9e9)
    np.minimum.at(low, piece, pos.min(axis=1))
    np.maximum.at(high, piece, pos.max(axis=1))
    big = np.linalg.norm(high - low, axis=1)[piece] >= tiny
    if big.any():
        part = tuple(a[big] for a in part)
    ob = temp_object([part])
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(angle), verts=bm.verts[:], edges=bm.edges[:], delimit={"UV"})
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.to_mesh(ob.data)
    bm.free()
    ob.data.set_sharp_from_angle(angle=math.radians(40))
    out = corners(ob, ob.data, ob.matrix_world.inverted())[:3]
    bpy.data.objects.remove(ob)
    return out


def lost(wall, now, pos, step, slack):
    """Por el lado que peor queda, % de la silueta en que `now` no tiene nada o queda más de `slack` metros por detrás.
    También, qué triángulos de `wall` son los que faltan."""
    then, worst, gone = tree(now), 0.0, []
    for way in ((1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)):
        there, before = 0, len(gone)
        for at, to in rays(pos, [way], step):
            face, a = first(wall, at, to)
            if face is not None:
                there, b = there + 1, first(then, at, to)[1]
                if b is None or b > a + slack:
                    gone.append(face)
        worst = max(worst, 100 * (len(gone) - before) / max(there, 1))
    return worst, gone


def fewer(part, n):
    return simplify(part, n / len(part[0])) if len(part[0]) > n else part


def small_wheel(part, sizes):
    """La rueda con los menos triángulos de `sizes` que la dejan entera."""
    size = float(np.ptp(part[0][..., 1]))
    wall, plain = tree(part[0]), flatten(part, 0)
    for n in sizes:
        now = fewer(plain, n)
        if lost(wall, now[0], part[0], size / 30, size / 5)[0] <= PIERDE:
            break
    return now


def mid_level(whole, letters):
    """Las mallas de media distancia, por pieza. Mientras la silueta pierda más de un 2 %, sube la pieza que más falta."""
    body = [p for p in PIEZAS if p != "rueda"]
    pos = np.concatenate([whole[p][0] for p in body])
    owner = np.repeat(np.arange(len(body)), [len(whole[p][0]) for p in body])
    size = float(np.linalg.norm(np.ptp(pos.reshape(-1, 3), axis=0)))
    wall, clear, plain = tree(pos), dict(whole), dict(whole)
    # Lo que no se ve ni por fuera ni por las lunas no gasta.
    solid = [p for p in body if p != "vidrio"]
    seen = outside(np.concatenate([whole[p][0] for p in solid]), size / 250)
    for p, sight in zip(solid, np.split(seen, np.cumsum([len(whole[p][0]) for p in solid])[:-1])):
        if len(whole[p][0]) >= 60 and sight.any():
            clear[p] = tuple(a[sight] for a in whole[p])
            plain[p] = flatten(clear[p], 0, 4)
    # Si el de cerca ya gasta mucho, se guarda sitio para lo de lejos.
    room = min(MEDIA, CABEN - len(pos) - len(whole["rueda"][0]) - 15_000)

    def cut(p, k):
        """Cada subida se prueba primero desde las caras unidas y luego desde las de cerca."""
        return fewer((plain, clear)[k % 2][p], max(1, int(len(whole[p][0]) * min(1, MID[p] * 1.4 ** (k // 2)))))

    step, mids, best = dict.fromkeys(body, 0), {p: cut(p, 0) for p in body}, (999,)
    for _ in range(14):
        bad, gone = lost(wall, np.concatenate([m[0] for m in mids.values()]), pos, size / 80, 0.12)
        if bad < best[0]:
            best = bad, dict(mids)
        worst = [p for i, p in sorted(enumerate(body), key=lambda e: -(owner[gone] == e[0]).sum()) if step[p] < 9 and (owner[gone] == i).any()]
        if bad <= 2 or not worst:
            break
        step[worst[0]] += 1
        mids[worst[0]] = cut(worst[0], step[worst[0]])
        if sum(len(m[0]) for m in mids.values()) > room:
            break
    bad, mids = best
    if letters:
        mids["pintura"] = redrawn(mids["pintura"], whole["pintura"])
    mids["rueda"] = small_wheel(whole["rueda"], RUEDA[0])
    print(f"## a media distancia: {sum(len(m[0]) for m in mids.values())}; pierde un {bad:.1f} %")
    return mids


def far_level(whole, spots, twin, letters, used):
    """Las dos mallas de lejos, la pintura y lo demás: solo lo que se ve por fuera, con las lunas opacas y oscuras."""
    glass = whole["vidrio"]
    glass = (glass[0], glass[1], np.zeros_like(glass[2]) + [0.5 / 64, 1 - 0.5 / 64])
    paint, rest = whole["pintura"], tuple(np.concatenate(a) for a in zip(whole["resto"], whole["faros"], whole["pilotos"], glass))
    pos = np.concatenate([paint[0], rest[0]])
    size = float(np.linalg.norm(np.ptp(pos.reshape(-1, 3), axis=0)))
    seen = outside(pos, size / 220)
    trim = lambda part, sight: tuple(a[sight] for a in part) if sight.any() else part
    paint, rest = trim(paint, seen[: len(paint[0])]), trim(rest, seen[len(paint[0]):])
    plain = [flatten(p, min(0.12, 0.03 * size)) for p in (paint, rest)]
    small = [small_wheel(whole[k], RUEDA[1]) for k in ("rueda", "rueda2")[: 2 if twin else 1]]
    wheels = []
    for i, s in enumerate(spots):
        side = np.array([1.0, 1.0, 1.0]) if s[0] > -0.01 else np.array([-1.0, 1.0, -1.0])
        w = small[i in twin]
        wheels.append((w[0] * side + np.array(s), w[1] * side, w[2]))
    used += sum(len(w[0]) for w in wheels)
    wall, best = tree(pos), None
    for sizes in LEJOS[: 4 if size < 3 else None]:
        now = [fewer(p, n) for p, n in zip(plain, sizes)]
        if best and used + sum(len(p[0]) for p in now) > CABEN:
            break
        best, bad = now, lost(wall, np.concatenate([p[0] for p in now]), pos, size / 60, 0.25)[0]
        if bad <= PIERDE:
            break
    print(f"## de lejos: {[len(p[0]) for p in best]} y {sum(len(w[0]) for w in wheels)} de ruedas; pierde un {bad:.1f} %")
    if letters:
        best[0] = redrawn(best[0], paint)
    return best[0], tuple(np.concatenate(a) for a in zip(best[1], *wheels))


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
    # Los rodillos de una oruga no llegan al suelo: `floor` dice dónde está.
    floor = cfg["floor"] if "floor" in cfg else min((ref_wheel.matrix_world @ v.co).z for v in ref_wheel.data.vertices)
    turn = Matrix(((0, -1, 0, 0), (0, 0, 1, 0), (-1, 0, 0, 0), (0, 0, 0, 1)))
    to_game = Matrix.Translation((0, GROUND_Y, 0)) @ Matrix.Scale(k, 4) @ turn @ Matrix.Translation((-(min(xs) + max(xs)) / 2, -mid_y, -floor)) @ facing

    atlas = Atlas(cfg.get("atlas", 2048), own)
    atlas.solid((0.10, 0.11, 0.12), 0.0, 0.08)  # La primera casilla: las lunas, de lejos (`far_level`).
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
    mids = mid_level(whole, letters)
    # De lejos, todas las lunas del mismo tono.
    glass = lambda part: np.tile([*linear([0.06, 0.07, 0.08]), 0.72], (len(part[0]) * 3, 1))
    count.append(sum(glb.mesh(p + "-media", mids[p], glass(mids[p]) if p == "vidrio" else None) for p in PIEZAS))
    spots = [[*(to_game @ center(o))] for o in wheel_anchors.values()]
    twin = [i for i, o in enumerate(wheel_anchors.values()) if own and o in second]
    lo = far_level(whole, spots, twin, letters, sum(count) + (len(whole["rueda2"][0]) + RUEDA[0][-1] if twin else 0))
    count.append(glb.mesh("pintura-lejos", lo[0]) + glb.mesh("resto-lejos", lo[1]))
    if twin:
        count.append(glb.mesh("rueda2", whole["rueda2"]) + glb.mesh("rueda2-media", small_wheel(whole["rueda2"], RUEDA[0])))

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


def again_from_afar(folder):
    """Rehace las mallas de media distancia y de lejos de un coche ya convertido, desde las de cerca, que no cambian."""
    raw = (folder / "coche.glb").read_bytes()
    size = int.from_bytes(raw[12:16], "little")
    doc, data = json.loads(raw[20:20 + size]), raw[28 + size:]

    def read(i):
        a = doc["accessors"][i]
        view, n = doc["bufferViews"][a["bufferView"]], {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        kind = {5126: np.float32, 5125: np.uint32}[a["componentType"]]
        return np.frombuffer(data, kind, a["count"] * n, view["byteOffset"]).reshape(-1, n)

    meshes, tints = {}, {}
    for m in doc["meshes"]:
        prim = m["primitives"][0]
        ix, att = read(prim["indices"]).ravel(), prim["attributes"]
        meshes[m["name"]] = tuple(read(att[k])[ix].astype(float).reshape(-1, 3, n) for k, n in (("POSITION", 3), ("NORMAL", 3), ("TEXCOORD_0", 2)))
        tints[m["name"]] = read(att["COLOR_0"])[ix] if "COLOR_0" in att else None
    meta = json.loads((folder / "coche.json").read_text())
    letters = any((folder / f"pintura.{e}").exists() for e in ("ktx2", "png"))
    print(f"## {folder.name}")
    meshes |= {f"{k}-media": m for k, m in mid_level(meshes, letters).items()}
    pane = meshes["vidrio-media"][0]
    tints["vidrio-media"] = np.tile([*linear([0.06, 0.07, 0.08]), 0.72], (len(pane) * 3, 1))
    if "rueda2" in meshes:
        meshes["rueda2-media"] = small_wheel(meshes["rueda2"], RUEDA[0])
    used = sum(len(p[0]) for k, p in meshes.items() if not k.endswith("-lejos"))
    meshes["pintura-lejos"], meshes["resto-lejos"] = far_level(meshes, meta["wheels"], meta.get("twin", []), letters, used)
    glb = Glb()
    for name, part in meshes.items():
        glb.mesh(name, part, tints[name])
    glb.save(folder / "coche.glb.tmp")
    (folder / "coche.glb.tmp").replace(folder / "coche.glb")


FICHA = """# Cómo es este coche. Guía: https://github.com/NicoRuedaA/open-city/blob/main/docs/COCHES.md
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
    if args[0] == "--lejos":
        for folder in args[1:]:
            again_from_afar(Path(folder))
    elif "--modelo" in args:
        import argparse

        cli = argparse.ArgumentParser(prog="convierte.py")
        cli.add_argument("--modelo", type=Path, required=True)
        cli.add_argument("--nombre", required=True)
        cli.add_argument("--escala", type=float, default=1.0)
        cli.add_argument("--ruedas", type=int, default=4)
        cli.add_argument("--salida", type=Path, default=Path(__file__).resolve().parent.parent / "listos")
        a = cli.parse_args(args)
        if a.nombre != Path(a.nombre).name or a.nombre.startswith("."):
            stop("el nombre es el de una carpeta, sin barras")
        convert(a.nombre, dict(own=True, scale=a.escala, wheels=a.ruedas, paint="tal cual"), a.modelo.resolve(), a.salida)
    else:
        for car in args[2:] or CARS:
            convert(car, CARS[car], Path(args[0]), Path(args[1]))


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1:])
