"""Mide cuánto se meten las armas en el cuerpo del protagonista.

Antes, `OC_PRUEBA=protagonista ./target/release/open-city`. Después:

    blender -b -P npcs/fabrica/choques.py [-- <persona>]

Por cada arma y postura dice lo más que entra (cm) en cada parte del cuerpo, y
lo que entran los antebrazos y las manos en el torso. Las manos no cuentan
contra el arma, que para eso la agarran.
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ROOT = Path(__file__).resolve().parents[2]
WEAPONS = {"launcher": "RocketLauncher", "rifle": "AssaultRifle_4", "pistol": "Pistol_5"}
TYPES = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
SIZES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
WAYS = [Vector(way) for way in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))]
PARTS = {
    "cabeza": ("Head", "Neck"),
    "brazo D": ("R UpperArm",),
    "brazo I": ("L UpperArm",),
    "antebrazo D": ("R Forearm",),
    "antebrazo I": ("L Forearm",),
    "mano": ("Hand", "Finger"),
    "piernas": ("Thigh", "Calf", "Foot", "Toe"),
}


def load(path):
    data = path.read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    info = json.loads(data[20 : 20 + size])
    blob = data[28 + size :]

    def read(index):
        own = info["accessors"][index]
        view = info["bufferViews"][own["bufferView"]]
        kind, wide = np.dtype(TYPES[own["componentType"]]), SIZES[own["type"]]
        start = view.get("byteOffset", 0) + own.get("byteOffset", 0)
        step = view.get("byteStride", kind.itemsize * wide)
        return np.ndarray((own["count"], wide), kind, blob, start, (step, kind.itemsize))

    return info, read


def part(bone):
    return next((name for name, marks in PARTS.items() if any(mark in bone for mark in marks)), "torso")


def body(person):
    info, read = load(ROOT / "assets/npcs" / person / "lod0.glb")
    skin = info["skins"][0]
    names = [info["nodes"][joint]["name"] for joint in skin["joints"]]
    points, bones, shares, faces, count = [], [], [], [], 0
    for mesh in info["meshes"]:
        for own in mesh["primitives"]:
            at = own["attributes"]
            points.append(read(at["POSITION"]).astype(float))
            bones.append(read(at["JOINTS_0"]).astype(int))
            shares.append(read(at["WEIGHTS_0"]).astype(float))
            faces.append(read(own["indices"]).reshape(-1, 3).astype(int) + count)
            count += len(points[-1])
    points, bones, shares, faces = map(np.concatenate, (points, bones, shares, faces))
    back = read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float)
    main = bones[np.arange(len(bones)), shares.argmax(1)]
    parts = np.array([part(names[bone]) for bone in main])
    return names, points, bones, shares, faces, back, parts


def samples(kind):
    """Puntos repartidos por la superficie del arma, cada par de centímetros."""
    info, read = load(ROOT / "assets/quaternius" / f"{kind}.glb")
    spots = []
    for own in info["meshes"][0]["primitives"]:
        points = read(own["attributes"]["POSITION"]).astype(float)
        for a, b, c in points[read(own["indices"]).reshape(-1, 3)]:
            for u in np.linspace(0, 1, 7):
                for v in np.linspace(0, 1 - u, 1 + round(6 * (1 - u))):
                    spots.append(a + (b - a) * u + (c - a) * v)
    spots = np.array(spots)
    return np.unique(np.round(spots / np.ptp(spots, 0).max() * 60), axis=0) * np.ptp(spots, 0).max() / 60


def edges(points, faces):
    """Caras del borde de la ropa: junto a ellas no hay dentro ni fuera."""
    _, same = np.unique(np.round(points, 4), axis=0, return_inverse=True)
    sides = np.sort(same.reshape(-1)[faces][:, [[0, 1], [1, 2], [2, 0]]], axis=2)
    _, which, times = np.unique(sides.reshape(-1, 2), axis=0, return_inverse=True, return_counts=True)
    return (times[which.reshape(-1)].reshape(-1, 3) == 1).any(1)


def inside(tree, spot):
    """De verdad dentro: casi mire adonde mire, ve la ropa o la piel del revés."""
    seen = 0
    for way in WAYS:
        near, normal, _, _ = tree.ray_cast(spot, way)
        seen += near is not None and way.dot(normal) > 0
    return seen >= len(WAYS) - 1


def deepest(tree, faces, border, parts, spots, skip):
    """Lo más que entra en cada parte un punto de `spots` (m)."""
    found = {}
    for spot in spots:
        near, normal, face, gap = tree.find_nearest(Vector(spot), 0.25)
        if near is None or border[face] or (Vector(spot) - near).dot(normal) >= 0:
            continue
        name = parts[faces[face][0]]
        if name not in skip and gap > found.get(name, 0.004) and inside(tree, Vector(spot)):
            found[name] = gap
    return found


def main():
    extra = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    names, points, bones, shares, faces, back, parts = body(extra[0] if extra else "Protagonista")
    clouds = {kind: samples(kind) for kind in WEAPONS}
    whole = np.concatenate([points, np.ones((len(points), 1))], 1)
    trunk = faces[(parts[faces] == "torso").all(1)]
    border, trunk_border = edges(points, faces), edges(points, trunk)
    arms = np.isin(parts, ["antebrazo D", "antebrazo I", "mano"])
    worst = {}
    for line in (ROOT / "logs/protagonista.jsonl").read_text().splitlines():
        moment = json.loads(line)
        kind = moment["caso"].split()[0]
        place = {name: np.array(own).reshape(4, 4).T for name, own in moment["sitios"].items()}
        if WEAPONS[kind] not in place or names[0] not in place:
            continue
        moved = np.array([place[name] for name in names]) @ back
        now = np.einsum("vk,vkij,vj->vi", shares, moved[bones], whole)[:, :3]
        own = worst.setdefault(moment["caso"], {})
        turn = place[WEAPONS[kind]]
        spots = clouds[kind] @ turn[:3, :3].T + turn[:3, 3]
        tree = BVHTree.FromPolygons(now.tolist(), faces.tolist())
        for name, gap in deepest(tree, faces, border, parts, spots, ("mano",)).items():
            own[name] = max(own.get(name, 0), gap)
        tree = BVHTree.FromPolygons(now.tolist(), trunk.tolist())
        for gap in deepest(tree, trunk, trunk_border, parts, now[arms], ()).values():
            own["(antebrazos en torso)"] = max(own.get("(antebrazos en torso)", 0), gap)
    for case, own in worst.items():
        text = ", ".join(f"{name} {gap * 100:.1f}" for name, gap in sorted(own.items(), key=lambda e: -e[1]) if gap > 0.004)
        print(f"CHOQUE {case:26} {text or 'nada'}")


main()
