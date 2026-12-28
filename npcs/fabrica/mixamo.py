"""Mete en el juego un personaje de Meshy con esqueleto de Mixamo.

    blender -b --factory-startup --disable-autoexec --python-exit-code 1 \\
        -P npcs/fabrica/mixamo.py -- <Id> <modelo.fbx> [--limpia <fichero.json>] [--baile <fichero.json>] [--sin-ktx]

Al lado del FBX tienen que estar sus texturas, con el mismo nombre: `.png`,
`_normal.png` y `_roughness.png`. Hace con él lo mismo que `src/` con la gente
del generador:

1. Le pone el esqueleto `Bip01` a su medida, con cada hueso apuntando como en el
   modelo de origen, y reparte en él los pesos que trae de Mixamo.
2. Si tiene cola, le hace huesos propios: Mixamo no la conoce y la ata a una
   pierna.
3. Baja los triángulos a tres niveles de detalle.
4. Copia las animaciones, le separa brazos y piernas lo justo para que no se
   atraviesen y lo baja hasta que las suelas tocan el suelo.
5. Escribe `lod{0,1,2}.glb`, las texturas y su entrada en `manifiesto.json`,
   detrás de los vecinos y delante de la policía.
"""
import heapq
import json
import math
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import bpy
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
DONOR = "assets/rocketbox/Male_Adult_04/lod2.glb"
MOVES = "npcs/fabrica/animaciones.json"
KTX = ".cache/rocketbox/KTX-Software-4.4.2-Linux-x86_64/bin"
# Velocidad (m/s) a la que anda el modelo de origen.
WALK = 1.012
# Triángulos de cada nivel; los topes son 15000 / 5000 / 2500.
TRIANGLES = (14000, 4500, 2200)
# Lado de las texturas: de cerca (nivel 0) y de lejos (los otros dos).
SIZES = {"body": (1536, 1024, 512), "far": (512, 256, 256)}
# Lo que se abren antebrazo y pantorrilla por cada grado que se abren brazo y muslo.
ELBOW, KNEE = 0.55, 1.0
CELL = 0.02
# Un brazo puede apoyarse en el pelaje y hundirlo un poco.
PRESS = 0.03
# Huesos de la cola, y lo que tiene que medir (m) para que lo sea.
TAIL_BONES = 4
TAIL_MIN = 0.25


# --- Giros (x, y, z, w) -----------------------------------------------------

def unit(v):
    v = np.asarray(v, float)
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def mul(a, b):
    a, b = np.broadcast_arrays(np.asarray(a, float), np.asarray(b, float))
    av, aw, bv, bw = a[..., :3], a[..., 3:], b[..., :3], b[..., 3:]
    v = aw * bv + bw * av + np.cross(av, bv)
    return np.concatenate([v, aw * bw - (av * bv).sum(-1, keepdims=True)], -1)


def inv(q):
    return np.asarray(q, float) * [-1, -1, -1, 1]


def turn(q, v):
    q, v = np.asarray(q, float), np.asarray(v, float)
    t = 2 * np.cross(q[..., :3], v)
    return v + q[..., 3:] * t + np.cross(q[..., :3], t)


def about(axis, angle):
    angle = np.asarray(angle, float)[..., None] / 2
    return np.concatenate([np.sin(angle) * unit(axis), np.cos(angle)], -1)


def arc(a, b):
    """El giro más corto que lleva `a` hacia `b`."""
    a, b = unit(a), unit(b)
    q = np.append(np.cross(a, b), 1 + a @ b)
    assert np.linalg.norm(q) > 1e-6, "direcciones opuestas"
    return unit(q)


def matrix(q):
    return np.stack([turn(q, axis) for axis in np.eye(3)], -1)


def from_matrix(m):
    import mathutils
    w, x, y, z = mathutils.Matrix(m.tolist()).to_quaternion()
    return unit([x, y, z, w])


# --- Esqueleto --------------------------------------------------------------

def specs():
    """Los huesos en orden (cada uno después de su padre)."""
    rows = [("Pelvis", None), ("Spine", "Pelvis"), ("Spine1", "Spine"), ("Spine2", "Spine1"), ("Neck", "Spine2"), ("Head", "Neck")]
    for s in "RL":
        rows += [(f"{s} Thigh", "Spine"), (f"{s} Calf", f"{s} Thigh"), (f"{s} Foot", f"{s} Calf"), (f"{s} Toe0", f"{s} Foot")]
        rows += [(f"{s} Clavicle", "Neck"), (f"{s} UpperArm", f"{s} Clavicle"), (f"{s} Forearm", f"{s} UpperArm"), (f"{s} Hand", f"{s} Forearm")]
        for f in range(5):
            rows += [(f"{s} Finger{f}", f"{s} Hand"), (f"{s} Finger{f}1", f"{s} Finger{f}"), (f"{s} Finger{f}2", f"{s} Finger{f}1")]
    return rows


class Skeleton:
    def __init__(self):
        self.names, self.parents, self.turns, self.places = [], [], [], []
        self.clips = []

    def add(self, name, parent, q, place):
        self.names.append(name)
        self.parents.append(None if parent is None else self.names.index(parent))
        self.turns.append(unit(q))
        self.places.append(np.asarray(place, float))

    def at(self, name):
        return self.names.index(name)

    def local(self, k):
        p = self.parents[k]
        if p is None:
            return self.turns[k], self.places[k]
        back = inv(self.turns[p])
        return unit(mul(back, self.turns[k])), turn(back, self.places[k] - self.places[p])

    def posed(self, clip):
        """Giro y sitio de cada hueso en cada momento: [hueso] -> (F×4, F×3)."""
        n = len(clip["times"])
        out = []
        for k, p in enumerate(self.parents):
            q, v = self.local(k)
            q = clip["turns"].get(k, np.tile(q, (n, 1)))
            v = clip["pelvis"] if p is None else np.tile(v, (n, 1))
            out.append((q, v) if p is None else (unit(mul(out[p][0], q)), out[p][1] + turn(out[p][0], v)))
        return out

    def skinned(self, clip, points, joints, weights):
        """Sitio de unos puntos en cada momento (F×V×3)."""
        posed = self.posed(clip)
        moves = []
        for (q, v), rest, place in zip(posed, self.turns, self.places):
            q = mul(q, inv(rest))
            moves.append(np.concatenate([matrix(q), (v - turn(q, place))[..., None]], -1))
        moves = np.stack(moves, 1)  # F×B×3×4
        out = np.zeros((len(clip["times"]), len(points), 3))
        for c in range(4):
            m = moves[:, joints[:, c]]
            out += weights[None, :, c, None] * (np.einsum("fvij,vj->fvi", m[..., :3], points) + m[..., 3])
        return out

    def open_limb(self, clip, upper, lower, last, angles, share):
        """Separa del cuerpo un brazo o una pierna, girándolo sobre el eje que mira
        al frente; `share` es la parte que recoge el codo o la rodilla. La mano o
        el pie (`last`) guarda su giro si se le pasa."""
        posed = self.posed(clip)
        above = posed[self.parents[upper]][0]
        front = [0, 0, 1]
        opened = mul(about(front, angles), posed[upper][0])
        bent = mul(about(front, angles * share), posed[lower][0])
        clip["turns"][upper] = unit(mul(inv(above), opened))
        clip["turns"][lower] = unit(mul(inv(opened), bent))
        if last is not None:
            clip["turns"][last] = unit(mul(inv(bent), posed[last][0]))


def read_glb(path):
    data = Path(path).read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    return json.loads(data[20:20 + size]), data[28 + size:]


def floats(info, blob, number):
    acc = info["accessors"][number]
    view = info["bufferViews"][acc["bufferView"]]
    width = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[acc["type"]]
    assert "byteStride" not in view, "datos entrelazados"
    form, top = {5126: ("<f4", 1), 5122: ("<i2", 32767)}[acc["componentType"]]
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    return np.frombuffer(blob, form, acc["count"] * width, start).reshape(-1, width) / top


def donor(extra=None):
    """El modelo que presta postura y animaciones. `extra`, más animaciones."""
    info, blob = read_glb(ROOT / DONOR)
    moves = json.loads((ROOT / MOVES).read_text())["male"]
    nodes = {node["name"]: k for k, node in enumerate(info["nodes"]) if "name" in node}
    own = Skeleton()
    for name, parent in specs():
        node = info["nodes"][nodes[f"Bip01 {name}"]]
        q, v = node.get("rotation", [0, 0, 0, 1]), np.array(node.get("translation", [0, 0, 0]), float)
        if parent is None:
            own.add(name, None, q, v)
        else:
            p = own.at(parent)
            own.add(name, parent, mul(own.turns[p], unit(q)), own.places[p] + turn(own.turns[p], v))
    number = {nodes[f"Bip01 {name}"]: k for k, name in enumerate(own.names)}
    for anim in info["animations"]:
        clip = {"name": anim["name"], "turns": {}}
        for channel in anim["channels"]:
            bone = number.get(channel["target"]["node"])
            if bone is None:
                continue
            sampler = anim["samplers"][channel["sampler"]]
            times, values = (floats(info, blob, sampler[k]) for k in ("input", "output"))
            # Todos los huesos guardan los mismos momentos.
            assert np.allclose(clip.setdefault("times", times[:, 0]), times[:, 0])
            if channel["target"]["path"] == "rotation":
                clip["turns"][bone] = unit(values)
            else:
                assert bone == 0, "solo se mueve la pelvis"
                clip["pelvis"] = values
        own.clips.append(clip)
    for name, clip in {**moves, **(json.loads(Path(extra).read_text()) if extra else {})}.items():
        if name == "run_fast":
            continue
        own.clips.append({
            "name": name,
            "times": np.array(clip["times"], float),
            "pelvis": np.array(clip["pelvis"], float),
            "turns": {k: unit(clip["turns"][f"Bip01 {bone}"]) for k, bone in enumerate(own.names)},
        })
    return own, moves["run"]["speed"]


def fit(own, joints, thumb_side):
    """El esqueleto de `own` puesto en las articulaciones que se dan."""
    new = Skeleton()
    swings = {}

    def way(places, a, b):
        return unit(places[b] - places[a])

    donor_places = dict(zip(own.names, own.places))
    for (name, parent), rest in zip(specs(), own.turns):
        side, _, part = name.rpartition(" ")
        ahead = {"Thigh": "Calf", "Calf": "Foot", "Foot": "Toe0", "UpperArm": "Forearm", "Forearm": "Hand"}.get(part)
        swing = np.array([0, 0, 0, 1.0])
        if part == "Foot":
            # Solo gira sobre la vertical: las suelas siguen planas.
            flat = np.array([1, 0, 1])
            swing = arc(way(donor_places, name, f"{side} Toe0") * flat, way(joints, name, f"{side} Toe0") * flat)
        elif ahead:
            swing = arc(way(donor_places, name, f"{side} {ahead}"), way(joints, name, f"{side} {ahead}"))
        elif part == "Hand":
            # Aquí importa también hacia dónde mira la palma.
            def frame(places, across):
                a = way(places, name, f"{side} Finger2")
                b = unit(across - a * (a @ across))
                return np.stack([a, b, np.cross(a, b)], -1)
            theirs = frame(donor_places, donor_places[f"{side} Finger1"] - donor_places[f"{side} Finger4"])
            swing = from_matrix(frame(joints, thumb_side[side]) @ theirs.T)
            # Lo que se tuerce la muñeca se lo reparte con el antebrazo.
            axis = way(joints, name, f"{side} Finger2")
            twist = mul(swing, inv(arc(way(donor_places, name, f"{side} Finger2"), axis)))
            angle = 2 * math.atan2(twist[:3] @ axis, twist[3])
            angle = (angle + math.pi) % (2 * math.pi) - math.pi
            print(f"{name}: la palma se tuerce {math.degrees(angle):.0f}°")
            k = new.at(f"{side} Forearm")
            new.turns[k] = unit(mul(about(way(joints, f"{side} Forearm", name), angle / 2), new.turns[k]))
        elif "Finger" in part:
            hand = swings[f"{side} Hand"]
            tail = part[6:]
            if len(tail) == 1:
                a, b = name, name + "1"
            elif tail[1] == "1":
                a, b = name, name[:-1] + "2"
            else:
                a, b = name[:-1] + "1", name
            swing = mul(arc(turn(hand, way(donor_places, a, b)), way(joints, a, b)), hand)
        swings[name] = swing
        new.add(name, parent, mul(swing, rest), joints[name])
    leg = lambda p: np.linalg.norm(p["R Thigh"] - p["R Calf"]) + np.linalg.norm(p["R Calf"] - p["R Foot"]) + p["R Foot"][1]
    new.stride = leg(joints) / leg(donor_places)
    for clip in own.clips:
        new.clips.append({
            "name": clip["name"],
            "times": clip["times"].copy(),
            "turns": {k: v.copy() for k, v in clip["turns"].items()},
            "pelvis": new.places[0] + (clip["pelvis"] - own.places[0]) * new.stride,
        })
    return new


# --- Malla ------------------------------------------------------------------

def game(points):
    """De Blender (Z arriba, mira a −Y) al juego (Y arriba, mira a +Z)."""
    p = np.asarray(points, float)
    return np.stack([p[..., 0], p[..., 2], -p[..., 1]], -1)


def load_model(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(path), use_anim=False)
    body = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    rig = [o for o in bpy.context.scene.objects if o.type == "ARMATURE"]
    assert len(body) == 1 and len(rig) == 1, "hacen falta una malla y un esqueleto"
    body, rig = body[0], rig[0]
    joints = {b.name.split(":")[-1]: game(rig.matrix_world @ b.head_local) for b in rig.data.bones}
    # La malla, en metros y sin nada colgando.
    world = body.matrix_world.copy()
    body.parent = None
    body.modifiers.clear()
    body.animation_data_clear()
    body.data.transform(world)
    body.matrix_world.identity()
    mesh = body.data
    points = game([v.co for v in mesh.vertices])
    names = [g.name.split(":")[-1] for g in body.vertex_groups]
    weights = np.zeros((len(points), len(names)))
    for v in mesh.vertices:
        for g in v.groups:
            weights[v.index, g.group] = g.weight
    return body, points, joints, {n: weights[:, k] for k, n in enumerate(names)}


def walk_skin(near, start):
    """Distancia por la piel desde unos vértices a todos los demás."""
    far = np.full(len(near), np.inf)
    far[start] = 0
    queue = [(0.0, int(k)) for k in start]
    while queue:
        d, a = heapq.heappop(queue)
        if d > far[a]:
            continue
        for b, step in near[a]:
            if d + step < far[b]:
                far[b] = d + step
                heapq.heappush(queue, (d + step, b))
    return far


def find_tail(mesh, points, back):
    """La cola, si la hay: lo lejos que queda cada vértice de la punta siguiendo la
    piel, su eje desde el cuerpo hasta la punta y su largo. `back` es hasta dónde
    llega el cuerpo por detrás."""
    near = [[] for _ in points]
    for e in mesh.edges:
        a, b = e.vertices
        d = float(np.linalg.norm(points[a] - points[b]))
        near[a].append((b, d))
        near[b].append((a, d))
    step = 0.03
    # Lo más atrasado, sin contar los pies.
    tip = int(np.where(points[:, 1] > 0.25, -points[:, 2], -9).argmax())
    for again in (True, False):
        far = walk_skin(near, [tip])
        middles = []
        while True:
            ring = points[(far >= len(middles) * step) & (far < (len(middles) + 1) * step)]
            if len(ring) == 0 or (len(middles) > 3 and ring[:, 2].mean() > back):
                break
            middles.append(ring.mean(0))
        long = len(middles) * step
        if long < TAIL_MIN:
            return None
        if again:
            # Lo más atrasado puede ser una curva: la punta es lo más lejano de la raíz.
            root = np.nonzero((far > long - step) & (far < long))[0]
            tip = int(np.where(far < long, walk_skin(near, root), -1).argmax())
    return far, np.array(middles[::-1]), long


def game_weights(points, own, joints, tail):
    """Los pesos de Mixamo pasados a los huesos del juego: V×B."""
    names = [name for name, _ in specs()]
    out = np.zeros((len(points), len(names) + (TAIL_BONES if tail else 0)))
    put = lambda bone, w: out.__setitem__((slice(None), names.index(bone)), out[:, names.index(bone)] + w)
    plain = {"Hips": "Pelvis", "Spine": "Spine", "Spine1": "Spine1", "Spine2": "Spine2", "Neck": "Neck"}
    for mixamo, w in own.items():
        side = {"L": "L ", "R": "R "}[mixamo[0]] if mixamo.startswith(("Left", "Right")) else ""
        part = mixamo.removeprefix("Left").removeprefix("Right")
        if mixamo in plain:
            put(plain[mixamo], w)
        elif not side:
            put("Head", w)
        elif part.startswith("HandThumb"):
            put(side + ["Finger0", "Finger01", "Finger02"][min(int(part[-1]), 3) - 1], w)
        elif part.startswith("HandMiddle"):
            # Mixamo mueve a la vez todos los dedos: cada vértice, con el que tiene más cerca.
            k = min(int(part[-1]), 3) - 1
            fingers = [side + f"Finger{f}" + ["", "1", "2"][k] for f in (1, 2, 3)]
            across = joints[side + "across"]
            at = np.stack([(points - joints[name]) @ across for name in fingers], -1)
            share = np.exp(-(at / 0.012) ** 2) + 1e-9
            share /= share.sum(1, keepdims=True)
            for f, name in enumerate(fingers):
                put(name, w * share[:, f])
        else:
            put(side + {"Shoulder": "Clavicle", "Arm": "UpperArm", "ForeArm": "Forearm", "Hand": "Hand", "UpLeg": "Thigh", "Leg": "Calf",
                        "Foot": "Foot", "ToeBase": "Toe0", "Toe_End": "Toe0"}[part], w)
    if tail:
        far, _, long = tail
        # Cuánto es cola (0 en el cuerpo, 1 fuera de él) y en qué hueso cae.
        root = 0.14
        mine = np.clip((long - far) / root, 0, 1)
        mine = mine * mine * (3 - 2 * mine)
        along = np.clip((long - far) / long, 0, 1) * TAIL_BONES
        rest = out[:, :len(names)] * (1 - mine)[:, None]
        # Lo que queda junto a la raíz va con la cadera, no con una pierna.
        legs = [names.index(s + "Thigh") for s in ("L ", "R ")]
        behind = np.clip(1 - (far - long) / 0.10, 0, 1) * (far < long + 0.10)
        for leg in legs:
            moved = rest[:, leg] * behind
            rest[:, leg] -= moved
            rest[:, 0] += moved
        out[:, :len(names)] = rest
        for b in range(TAIL_BONES):
            share = np.clip(1 - np.abs(along - (b + 0.5)), 0, 1)
            if b == 0:
                share = np.where(along < 0.5, 1, share)
            if b == TAIL_BONES - 1:
                share = np.where(along > TAIL_BONES - 0.5, 1, share)
            out[:, len(names) + b] = mine * share
    return out / out.sum(1, keepdims=True)


def add_tail(skeleton, line):
    """Los huesos de la cola, uno detrás de otro desde la cadera."""
    at = np.linspace(0, len(line) - 1, TAIL_BONES + 1)
    parent = "Pelvis"
    for b in range(TAIL_BONES):
        place = np.array([np.interp(at[b], range(len(line)), line[:, c]) for c in range(3)])
        name = "Tail" if b == 0 else f"Tail{b}"
        # Sin giro propio: la cola se mueve sobre los ejes del cuerpo.
        skeleton.add(name, parent, [0, 0, 0, 1], place)
        parent = name


def wag(skeleton):
    """La cola se balancea al compás de los pasos. Quien se agacha la recoge."""
    first = skeleton.at("Tail")
    pelvis = skeleton.turns[0]
    for clip in skeleton.clips:
        name, n = clip["name"], len(clip["times"])
        phase = np.linspace(0, 2 * math.pi, n)
        # Vueltas por ciclo, grados a los lados, grados arriba y abajo, y lo levantada que va.
        beats, side, hop, lift = {
            "walk": (1, 7, 2, 0), "stroll": (1, 6, 1.5, 0), "run": (1, 6, 6, 9), "idle_breathe": (1, 5, 1, 0), "crouch": (3, 1.2, 0, 0),
            "sixseven": (1, 10, 3, 6), "remo": (4, 9, 3, 6), "olas": (2, 9, 2, 5), "carga": (1, 1.5, 2, 16), "espera": (2, 6, 1, 0), "gana": (2, 13, 4, 12),
            "pierde": (1, 1.5, 0, -7),
        }.get(name, (1, 5, 1, 0))
        own = {}
        for b in range(TAIL_BONES):
            late = phase * beats - b * 0.7
            yaw = np.radians(side) * np.sin(late)
            pitch = np.radians(hop) * np.sin(2 * phase - b * 0.7) + np.radians(lift) * (1 if b == 0 else 0.35)
            q = mul(about([0, 1, 0], yaw), about([1, 0, 0], pitch))
            if b == 0:
                # Cuelga de la pelvis, que tiene sus propios ejes.
                q = mul(inv(pelvis), q)
            own[first + b] = unit(q)
        clip["turns"].update(own)


def levels(body, weights):
    """Los tres niveles de detalle: puntos, normales, tangentes, textura y pesos."""
    mesh = body.data
    body.vertex_groups.clear()
    for b in range(weights.shape[1]):
        group = body.vertex_groups.new(name=str(b))
        for v in np.nonzero(weights[:, b] > 1e-4)[0]:
            group.add([int(v)], float(weights[v, b]), "REPLACE")
    if mesh.has_custom_normals:
        bpy.context.view_layer.objects.active = body
        body.select_set(True)
        bpy.ops.mesh.customdata_custom_splitnormals_clear()
    mesh.shade_smooth()
    mesh.calc_loop_triangles()
    full = len(mesh.loop_triangles)
    out = []
    for most in TRIANGLES:
        copy = body.copy()
        copy.data = mesh.copy()
        bpy.context.scene.collection.objects.link(copy)
        copy.modifiers.new("t", "TRIANGULATE")
        less = copy.modifiers.new("d", "DECIMATE")
        less.ratio = min(1, most / full)
        less.use_collapse_triangulate = True
        graph = bpy.context.evaluated_depsgraph_get()
        done = bpy.data.meshes.new_from_object(copy.evaluated_get(graph), preserve_all_data_layers=True, depsgraph=graph)
        done.calc_loop_triangles()
        uv = done.uv_layers[0]
        done.calc_tangents(uvmap=uv.name)
        places = game([v.co for v in done.vertices])
        near = np.zeros((len(places), weights.shape[1]))
        for v in done.vertices:
            for g in v.groups:
                near[v.index, g.group] = g.weight
        joints = np.argsort(-near, 1, kind="stable")[:, :4]
        shares = np.take_along_axis(near, joints, 1)
        shares /= shares.sum(1, keepdims=True)
        joints = np.where(shares > 0, joints, 0)
        corners, index = {}, []
        rows = []
        for tri in done.loop_triangles:
            for k in tri.loops:
                corner = done.loops[k]
                n, t = corner.normal, corner.tangent
                u, w = uv.data[k].uv
                key = (corner.vertex_index, round(u, 5), round(w, 5), round(n.x, 2), round(n.y, 2), round(n.z, 2), corner.bitangent_sign > 0)
                if key not in corners:
                    corners[key] = len(rows)
                    rows.append((corner.vertex_index, *n, *t, corner.bitangent_sign, u, 1 - w))
                index.append(corners[key])
        rows = np.array(rows)
        at = rows[:, 0].astype(int)
        out.append({
            "points": places[at], "normals": unit(game(rows[:, 1:4])),
            "tangents": np.concatenate([unit(game(rows[:, 4:7])), rows[:, 7:8]], 1),
            "uv": rows[:, 8:10], "joints": joints[at], "weights": shares[at], "index": np.array(index),
        })
        print(f"nivel {len(out) - 1}: {len(index) // 3} triángulos, {len(rows)} vértices")
    return out


# --- Que no se atraviese ----------------------------------------------------

def share_of(level, bones):
    return np.where(np.isin(level["joints"], bones), level["weights"], 0).sum(1)


def smooth(need):
    """Sin tirones: se abre un poco antes y se cierra un poco después. El último
    momento es otra vez el primero."""
    turns = len(need) - 1
    near = (np.arange(turns)[:, None] + np.arange(-4, 5)) % turns
    held = need[near].max(1)[near].mean(1)
    return np.append(held, held[0])


def clear_limb(skeleton, level, side, kind, most):
    """Abre brazos o piernas lo justo para que no se metan en el cuerpo o en la otra."""
    arm = kind == "arm"
    upper, lower = (skeleton.at(f"{side} {part}") for part in (("UpperArm", "Forearm") if arm else ("Thigh", "Calf")))
    out = 1.0 if side == "L" else -1.0
    points = level["points"]
    if arm:
        last = skeleton.at(f"{side} Finger42")
        limb = share_of(level, range(lower, last + 1)) > 0.5
        hip = skeleton.places[skeleton.at("R Thigh")][1]
        rest = (share_of(level, range(upper, last + 1)) < 0.05) & (points[:, 1] > hip - 0.3) & (points[:, 0] * out > 0)
    else:
        limb = share_of(level, range(lower, skeleton.at(f"{side} Toe0") + 1)) > 0.5
        other = "R" if side == "L" else "L"
        rest = share_of(level, range(skeleton.at(f"{other} Calf"), skeleton.at(f"{other} Toe0") + 1)) > 0.5
    pick = lambda mask: (points[mask], level["joints"][mask], level["weights"][mask])
    report = {}
    for clip in skeleton.clips:
        posed = skeleton.posed(clip)
        moving, still = skeleton.skinned(clip, *pick(limb)), skeleton.skinned(clip, *pick(rest))
        need = []
        for f in range(len(clip["times"])):
            a, b = posed[upper][1][f], posed[lower][1][f]
            cells = lambda p: np.floor(p[:, 1:] / CELL).astype(int)
            # Hasta dónde sale lo demás a cada altura y fondo.
            wide = np.full((220, 220), -np.inf)
            c = np.clip(cells(still[f]) + [20, 110], 1, 218)
            for dy in (-1, 0, 1):
                for dz in (-1, 0, 1):
                    np.maximum.at(wide, (c[:, 0] + dy, c[:, 1] + dz), still[f][:, 0] * out)
            for degrees in range(most + 1):
                angle = math.radians(degrees) * out
                q, bent = about([0, 0, 1], angle), about([0, 0, 1], angle * (ELBOW if arm else KNEE))
                p = turn(q, b - a) + a + turn(bent, moving[f] - b)
                c = np.clip(cells(p) + [20, 110], 0, 219)
                # Las piernas se abren las dos: cada una pone la mitad.
                give = PRESS if arm else 0.0
                if (p[:, 0] * out > wide[c[:, 0], c[:, 1]] - give).all():
                    break
            need.append(degrees if arm else degrees / 2)
        report[clip["name"]] = max(need)
        clip[f"{side} {kind}"] = smooth(np.array(need, float))
    print(f"{'brazo' if arm else 'pierna'} {side}: {report}")


def open_all(skeleton, level):
    for kind, most in (("leg", 24), ("arm", 30)):
        for side in "RL":
            clear_limb(skeleton, level, side, kind, most)
        for side in "RL":
            upper, lower = (skeleton.at(f"{side} {part}") for part in (("UpperArm", "Forearm") if kind == "arm" else ("Thigh", "Calf")))
            last = None if kind == "arm" else skeleton.at(f"{side} Foot")
            for clip in skeleton.clips:
                angles = np.radians(clip.pop(f"{side} {kind}")) * (1 if side == "L" else -1)
                skeleton.open_limb(clip, upper, lower, last, angles, ELBOW if kind == "arm" else KNEE)


def settle(skeleton, level):
    """Baja o sube cada animación hasta que las suelas tocan el suelo, y levanta la
    cola que se meta en él."""
    tail = [k for k, name in enumerate(skeleton.names) if name.startswith("Tail")]
    is_tail = share_of(level, tail) > 0.3
    low = (level["points"][:, 1] < 0.12) & ~is_tail
    pick = lambda mask: (level["points"][mask], level["joints"][mask], level["weights"][mask])
    for clip in skeleton.clips:
        least = skeleton.skinned(clip, *pick(low))[..., 1].min()
        assert abs(least) < 0.5, f"los pies no están en su sitio: {least}"
        clip["pelvis"][:, 1] -= least
        if not tail:
            continue
        raised = 0
        while skeleton.skinned(clip, *pick(is_tail))[..., 1].min() < 0.015 and raised < 90:
            raised += 3
            lift = about([1, 0, 0], math.radians(3))
            first = clip["turns"][tail[0]]
            pelvis = skeleton.turns[0]
            clip["turns"][tail[0]] = unit(mul(inv(pelvis), mul(lift, mul(pelvis, first))))
        print(f"{clip['name']}: suelas a {least:+.3f} m, cola levantada {raised}°")


# --- Ficheros ---------------------------------------------------------------

def write_glb(path, name, material, skeleton, level):
    blob, views, accessors = bytearray(), [], []

    def add(values, kind, form="<f4", target=None, limits=False):
        values = np.ascontiguousarray(values, form)
        view = {"buffer": 0, "byteOffset": len(blob), "byteLength": values.nbytes}
        if target:
            view["target"] = target
        views.append(view)
        code = {"<f4": 5126, "<u2": 5123, "<u4": 5125, "u1": 5121}[form]
        accessor = {"bufferView": len(views) - 1, "componentType": code, "count": len(values), "type": kind}
        if limits:
            flat = values.reshape(len(values), -1)
            accessor["min"], accessor["max"] = ([float(v) for v in f] for f in (flat.min(0), flat.max(0)))
        accessors.append(accessor)
        blob.extend(values.tobytes())
        blob.extend(b"\0" * (-len(blob) % 4))
        return len(accessors) - 1

    primitive = {
        "attributes": {
            "POSITION": add(level["points"], "VEC3", target=34962, limits=True),
            "NORMAL": add(level["normals"], "VEC3", target=34962),
            "TEXCOORD_0": add(level["uv"], "VEC2", target=34962),
            "JOINTS_0": add(level["joints"], "VEC4", "u1", target=34962),
            "WEIGHTS_0": add(level["weights"], "VEC4", target=34962),
            "TANGENT": add(level["tangents"], "VEC4", target=34962),
        },
        "indices": add(level["index"], "SCALAR", "<u2" if len(level["points"]) < 65535 else "<u4", target=34963),
        "material": 0,
    }
    nodes = [{"name": "Bip01", "children": [1, 2]}, {"name": name, "mesh": 0, "skin": 0}]
    for k, bone in enumerate(skeleton.names):
        q, v = skeleton.local(k)
        node = {"name": f"Bip01 {bone}", "translation": v.tolist(), "rotation": q.tolist()}
        children = [c + 2 for c, p in enumerate(skeleton.parents) if p == k]
        if children:
            node["children"] = children
        nodes.append(node)
    inverse = []
    for q, v in zip(skeleton.turns, skeleton.places):
        m = np.eye(4)
        m[:3, :3] = matrix(q)
        m[:3, 3] = v
        inverse.append(np.linalg.inv(m).T.ravel())
    inverse = add(np.array(inverse), "MAT4")
    animations = []
    for clip in skeleton.clips:
        times = add(clip["times"][:, None], "SCALAR", limits=True)
        samplers = [{"input": times, "output": add(clip["pelvis"], "VEC3"), "interpolation": "LINEAR"}]
        channels = [{"sampler": 0, "target": {"node": 2, "path": "translation"}}]
        for bone, turns in sorted(clip["turns"].items()):
            # El lado corto entre un momento y el siguiente.
            flips = np.cumprod(np.append(1, np.where((turns[1:] * turns[:-1]).sum(1) < 0, -1, 1)))
            channels.append({"sampler": len(samplers), "target": {"node": bone + 2, "path": "rotation"}})
            samplers.append({"input": times, "output": add(turns * flips[:, None], "VEC4"), "interpolation": "LINEAR"})
        animations.append({"name": clip["name"], "channels": channels, "samplers": samplers})
    files = [f"{name}_{material}_{kind}" for kind in ("surface", "color", "normal")]
    info = {
        "asset": {"version": "2.0", "generator": "open-city npcs/fabrica"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [0]}],
        "nodes": nodes,
        "meshes": [{"name": name, "primitives": [primitive]}],
        "skins": [{"inverseBindMatrices": inverse, "joints": list(range(2, len(nodes))), "skeleton": 2}],
        "animations": animations,
        "materials": [{
            "name": f"{name}_{material}",
            "doubleSided": False,
            "pbrMetallicRoughness": {"baseColorTexture": {"index": 1}, "metallicRoughnessTexture": {"index": 0}},
            "normalTexture": {"index": 2},
            "occlusionTexture": {"index": 0},
        }],
        "textures": [{"source": k, "sampler": 0} for k in range(3)],
        "images": [{"name": f, "uri": f"tex/{f}.ktx2", "mimeType": "image/ktx2"} for f in files],
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}],
        "bufferViews": views,
        "accessors": accessors,
        "buffers": [{"byteLength": len(blob)}],
    }
    text = json.dumps(info, separators=(",", ":"), ensure_ascii=False).encode()
    text += b" " * (-len(text) % 4)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"glTF" + struct.pack("<II", 2, 28 + len(text) + len(blob))
        + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob
    )


def pixels(path):
    """Los valores del fichero tal cual, de arriba abajo (alto × ancho × 3, de 0 a 1)."""
    image = bpy.data.images.load(str(path))
    image.colorspace_settings.name = "Non-Color"
    w, h = image.size
    data = np.empty(w * h * image.channels, "f4")
    image.pixels.foreach_get(data)
    return data.reshape(h, w, image.channels)[::-1, :, :3].copy()


def shrink(image, size, srgb=False):
    """Media de lo que cae en cada punto, con los colores sumados en luz y no en código."""
    full = image.shape[0]
    assert image.shape[0] == image.shape[1] >= size, "la textura no es cuadrada o es más pequeña"
    if srgb:
        image = np.where(image <= 0.04045, image / 12.92, ((image + 0.055) / 1.055) ** 2.4)
    # Cuánto de cada punto de antes entra en cada uno de los nuevos.
    edges = np.arange(size + 1) * full / size
    for _ in range(2):
        total = np.concatenate([np.zeros_like(image[:1], "f8"), np.cumsum(image, 0, "f8")])
        low = np.minimum(edges.astype(int), full - 1)
        at = total[low] + (edges - low)[:, None, None] * image[low]
        image = (np.diff(at, axis=0) * size / full).transpose(1, 0, 2)
    if srgb:
        image = np.where(image <= 0.0031308, image * 12.92, 1.055 * np.maximum(image, 0) ** (1 / 2.4) - 0.055)
    return image


def save(image, path):
    size = image.shape[0]
    out = bpy.data.images.new(path.stem, size, size)
    out.colorspace_settings.name = "Non-Color"
    data = np.ones((size, size, 4), "f4")
    data[..., :3] = image[::-1]
    out.pixels.foreach_set(data.ravel())
    out.file_format = "PNG"
    out.filepath_raw = str(path)
    out.save()


def clean(color, mesh_uv, points, zones):
    """Pinta del color de alrededor las manchas que se digan: `zones` trae, para cada
    una, de qué altura a qué altura está y qué color sobra."""
    size = color.shape[0]
    for zone in zones:
        (low, high), wrong, near = zone["alto_m"], np.array(zone["color"]) / 255, zone["parecido"]
        inside = np.zeros((size, size), bool)
        for uv, p in zip(mesh_uv, points):
            if not ((p[:, 1] > low) & (p[:, 1] < high)).all():
                continue
            at = uv * [size, size]
            x0, y0 = np.maximum(np.floor(at.min(0)).astype(int) - 1, 0)
            x1, y1 = np.minimum(np.ceil(at.max(0)).astype(int) + 2, size)
            gx, gy = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
            (ax, ay), (bx, by), (cx, cy) = at
            area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
            if abs(area) < 1e-9:
                continue
            u = ((bx - gx) * (cy - gy) - (cx - gx) * (by - gy)) / area
            v = ((cx - gx) * (ay - gy) - (ax - gx) * (cy - gy)) / area
            inside[y0:y1, x0:x1] |= (u > -0.05) & (v > -0.05) & (u + v < 1.05)
        # El tinte de cada punto, sin contar lo claro u oscuro que sea.
        tint = lambda c: c - c.mean(-1, keepdims=True)
        off = np.clip((tint(color) @ unit(tint(wrong))) / np.linalg.norm(tint(wrong)) / near, 0, 1) * inside
        for _ in range(12):  # el borde difuminado también
            off = np.maximum.reduce([off, *(np.roll(off, s, a) * 0.98 for s in (1, -1) for a in (0, 1))])
        off *= inside
        good = np.median(color[inside & (off < 0.02)], 0)
        print(f"mancha: {int((off > 0.5).sum())} puntos pintados de {np.round(good * 255).astype(int).tolist()}")
        color[:] = color * (1 - off[..., None]) + good * off[..., None]


def to_ktx2(tools, png, out, srgb):
    out.parent.mkdir(parents=True, exist_ok=True)
    first = png.with_suffix(".uastc.ktx2")
    oetf, primaries = ("srgb", "srgb") if srgb else ("linear", "none")
    subprocess.run([tools / "toktx", "--t2", "--encode", "uastc", "--uastc_quality", "2", "--genmipmap", "--threads", "4",
                    "--assign_oetf", oetf, "--assign_primaries", primaries, first, png], check=True)
    second = png.with_suffix(".bc7.ktx2")
    subprocess.run([tools / "ktx", "transcode", "--target", "bc7", first, second], check=True)
    subprocess.run([tools / "ktx", "deflate", "--zstd", "10", second, out], check=True)


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    name, model = args[0], Path(args[1]).resolve()
    assert name.replace("_", "").isalnum() and name.isascii(), "el nombre es también el de su carpeta"
    option = lambda key: args[args.index(key) + 1] if key in args else None
    zones = json.loads(Path(option("--limpia")).read_text()) if option("--limpia") else []
    out = Path(option("--out") or ROOT / "assets/npcs") / name

    body, points, mixamo, own = load_model(model)
    # Las articulaciones con los nombres del juego.
    joints = {"Pelvis": mixamo["Hips"], "Spine": mixamo["Spine"], "Spine1": mixamo["Spine1"], "Spine2": mixamo["Spine2"], "Neck": mixamo["Neck"], "Head": mixamo["Head"]}
    thumb_side = {}
    for s, long in (("R", "Right"), ("L", "Left")):
        for part, there in {"Thigh": "UpLeg", "Calf": "Leg", "Foot": "Foot", "Toe0": "ToeBase", "Clavicle": "Shoulder", "UpperArm": "Arm", "Forearm": "ForeArm", "Hand": "Hand"}.items():
            joints[f"{s} {part}"] = mixamo[long + there].copy()
        joints[f"{s} Toe0"][1] = max(joints[f"{s} Toe0"][1], 0.03)
        thumb = [mixamo[f"{long}HandThumb{k}"] for k in (1, 2, 3)]
        middle = [mixamo[f"{long}HandMiddle{k}"] for k in (1, 2, 3)]
        way = unit(middle[0] - joints[f"{s} Hand"])
        across = thumb[1] - middle[0]
        across = unit(across - way * (way @ across))
        thumb_side[s] = joints[f"{s} across"] = across
        # Dónde cae cada dedo de la zarpa: el más cercano al pulgar es el índice.
        w = sum(own[f"{long}HandMiddle{k}"] for k in (1, 2, 3))
        at = (points[w > 0.5] - middle[0]) @ across
        centers = np.quantile(at, [0.84, 0.5, 0.16])
        for _ in range(20):
            mine = np.abs(at[:, None] - centers).argmin(1)
            centers = np.array([at[mine == k].mean() for k in range(3)])
        print(f"{s}: dedos a {np.round(centers, 3).tolist()} m del centro")
        for f, shift in enumerate([None, centers[0], centers[1], centers[2], centers[2] - 0.008]):
            for k, end in enumerate(["", "1", "2"]):
                joints[f"{s} Finger{f}{end}"] = thumb[k] if f == 0 else middle[k] + across * shift
    theirs, run = donor(option("--baile"))
    skeleton = fit(theirs, joints, thumb_side)
    tail = find_tail(body.data, points, back=points[own["Hips"] > 0.5][:, 2].min())
    if tail:
        print(f"cola de {tail[2]:.2f} m, de {tail[1][0].round(2).tolist()} a {tail[1][-1].round(2).tolist()}")
        add_tail(skeleton, tail[1])
        wag(skeleton)
    weights = game_weights(points, own, joints, tail)
    done = levels(body, weights)
    open_all(skeleton, done[0])
    settle(skeleton, done[0])

    lods = []
    for k, level in enumerate(done):
        path = out / f"lod{k}.glb"
        write_glb(path, name, "body" if k == 0 else "far", skeleton, level)
        lods.append({"name": f"lod{k}", "file": path.name, "bytes": path.stat().st_size, "tris": len(level["index"]) // 3, "verts": len(level["points"]), "prims": 1})

    # Texturas.
    color, normal, rough = (pixels(model.with_name(model.stem + end)) for end in (".png", "_normal.png", "_roughness.png"))
    if zones:
        base = done[0]
        clean(color, base["uv"][base["index"]].reshape(-1, 3, 2), base["points"][base["index"]].reshape(-1, 3, 3), zones)
    surface = np.zeros_like(rough)
    surface[..., 0], surface[..., 1] = 1, rough[..., 0]
    textures = []
    tools = Path(os.environ.get("OC_KTX_BIN") or ROOT / KTX)
    keep = option("--png")
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(keep) if keep else Path(tmp)
        for kind, sizes in SIZES.items():
            for (part, image), size in zip((("color", color), ("normal", normal), ("surface", surface)), sizes):
                file = f"{name}_{kind}_{part}"
                small = shrink(image, size, srgb=part == "color")
                if part == "normal":
                    small = unit(small * 2 - 1) / 2 + 0.5
                save(small, tmp / f"{file}.png")
                if "--sin-ktx" in args:
                    continue
                to_ktx2(tools, tmp / f"{file}.png", out / f"tex/{file}.ktx2", part == "color")
                textures.append({"bytes": (out / f"tex/{file}.ktx2").stat().st_size, "file": f"tex/{file}.ktx2", "height": size, "name": file, "srgb": part == "color", "width": size})
    if "--sin-ktx" in args:
        return

    hip = skeleton.places[skeleton.at("R Thigh")][1]
    front = done[0]["points"]
    chest = front[(done[0]["joints"][:, 0] < 4) & (front[:, 1] > hip + 0.1) & (front[:, 1] < hip + 0.4) & (np.abs(front[:, 0]) < 0.15)]
    entry = {
        "belly_m": round(max(0.0, float(chest[:, 2].max())), 3),
        "clips": [clip["name"] for clip in skeleton.clips],
        "id": name,
        "lods": lods,
        "pelvis_m": round(float(skeleton.places[0][1]), 4),
        "run_speed": round(run * skeleton.stride, 3),
        "source": "meshy",
        "texture_bytes": sum(t["bytes"] for t in textures),
        "texture_gpu_bytes": sum(t["width"] * t["height"] * 4 // 3 for t in textures),
        "textures": textures,
        "trade": None,
        "walk_speed": round(WALK * skeleton.stride, 3),
    }
    path = out.parent / "manifiesto.json"
    manifest = json.loads(path.read_text())
    people = [p for p in manifest["identities"] if p["id"] != name]
    # Hay vecinos con oficio: detrás van solo la policía y el protagonista.
    first = next((k for k, p in enumerate(people) if p["trade"] in ("police", "player")), len(people))
    manifest["identities"] = people[:first] + [entry] + people[first:]
    path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False, sort_keys=True) + "\n")
    print(f"{name}: anda a {entry['walk_speed']} m/s, corre a {entry['run_speed']}, {entry['texture_gpu_bytes'] / 1e6:.1f} MB en la tarjeta")


if __name__ == "__main__":
    main()
