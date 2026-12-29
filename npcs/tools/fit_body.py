"""Fit GNM Body v4.0 to the reference bodies and read poses off their animations.

    uv run --with numpy --with scipy --with torch \
        python tools/fit_body.py <gnm_body.npz> <folder with base_*_animada.glb> [--poses | --children]

With --poses it only reads poses that are new in body-poses.json; the bodies and
the other poses stay as they are. With --children it fits the bodies of a boy and
a girl of 1.35 m, and those of heavier ones, with the length of every bone, and
writes tools/child-fits.json instead.

The references are the ten adult bodies of `open city`, made with Meshy: a slim,
a standard, a heavy, a muscular and an old one of each sex. Every one has a mesh
of its own, so the body model is laid over it: rotations of the joints, lengths
of the bones and the first shapes of the body, by iterated closest points.

Output: tools/body-fits.json, with the coefficients of the ten bodies and the
rotation in space of every joint in some still poses. `build_body.py` turns it
into the data of the generator.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np
import torch
from scipy.spatial import cKDTree

OUTPUT = Path(__file__).resolve().parent / "body-fits.json"
KINDS = {
    f"{sex}_{build}": f"base_{file}_animada.glb"
    for sex, files in {
        "man": ["hombre_delgado", "hombre_estandar", "hombre_gordo", "hombre_musculoso", "hombre_mayor"],
        "woman": ["mujer_delgada", "mujer_estandar", "mujer_gorda", "mujer_musculosa", "mujer_mayor"],
    }.items()
    for build, file in zip(["slim", "standard", "heavy", "muscular", "old"], files)
}
SHAPES = 40
# The references face the viewer, but call the side at their left hand `R`.
SIDES = {"left": "R", "right": "L"}
# Joint of the references for every joint of the model that moves.
JOINTS = {"hips": "Hips", "neck": "Neck", "head": "Head"} | {
    f"{side}_{ours}": f"{theirs}_{letter}"
    for side, letter in SIDES.items()
    for ours, theirs in {
        "arm": "UpperArm", "elbow": "Forearm", "hand": "Hand", "leg": "Thigh", "knee": "Shin", "foot": "Foot",
    }.items()
}
FREE = ["hips", "spine_1", "spine_2", "spine_3", "neck"] + [
    f"{side}_{name}"
    for side in ("right", "left")
    for name in ("shoulder", "arm", "elbow", "hand", "leg", "knee", "foot")
]
# Joints whose bones are too close together to tell their places apart.
UNSURE = ("leg", "shoulder", "arm", "hand", "foot")


class Glb:
    def __init__(self, path):
        data = path.read_bytes()
        size = struct.unpack("<I", data[12:16])[0]
        self.document, self.binary = json.loads(data[20 : 20 + size]), data[28 + size :]
        skin = self.document["skins"][0]
        self.joints = skin["joints"]
        self.names = {self.document["nodes"][k]["name"]: k for k in self.joints}
        inverse = self.values(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        self.bind = dict(zip(self.joints, np.linalg.inv(inverse)))

    def values(self, index):
        accessor = self.document["accessors"][index]
        view = self.document["bufferViews"][accessor["bufferView"]]
        kind = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[accessor["componentType"]]
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[accessor["type"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        assert view.get("byteStride", 0) in (0, width * np.dtype(kind).itemsize)
        return np.frombuffer(self.binary, kind, accessor["count"] * width, start).reshape(-1, width)

    def body(self):
        """Points and triangles of the first mesh, in the pose of its skeleton."""
        points, triangles, count = [], [], 0
        for part in self.document["meshes"][0]["primitives"]:
            points.append(self.values(part["attributes"]["POSITION"]).astype(float))
            triangles.append(self.values(part["indices"]).reshape(-1, 3).astype(int) + count)
            count += len(points[-1])
        return np.concatenate(points), np.concatenate(triangles)

    def turns(self, animation, moment):
        """Rotation of every joint in space at a moment (0 to 1) of an animation,
        relative to the pose of the mesh."""
        nodes = self.document["nodes"]
        local = {k: np.array(node.get("rotation", [0, 0, 0, 1.0])) for k, node in enumerate(nodes)}
        take = next(a for a in self.document["animations"] if a["name"] == animation)
        for channel in take["channels"]:
            if channel["target"]["path"] == "rotation":
                sampler = take["samplers"][channel["sampler"]]
                times, turns = self.values(sampler["input"]).ravel(), self.values(sampler["output"])
                step = np.searchsorted(times, moment * times[-1]).clip(0, len(times) - 1)
                local[channel["target"]["node"]] = turns[step].astype(float)
        parents = {child: k for k, node in enumerate(nodes) for child in node.get("children", [])}
        world = {}

        def turn(k):
            if k not in world:
                world[k] = (turn(parents[k]) if k in parents else np.eye(3)) @ matrix(local[k])
            return world[k]

        def pure(m):
            u, _, v = np.linalg.svd(m[:3, :3])
            return u @ v

        return {name: turn(k) @ pure(self.bind[k]).T for name, k in self.names.items()}


def matrix(q):
    x, y, z, w = q / np.linalg.norm(q)
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def rotations(vectors):
    """Rotation matrices of rotation vectors."""
    angle = torch.sqrt((vectors * vectors).sum(1) + 1e-12)
    x, y, z = (vectors / angle[:, None]).unbind(1)
    zero = torch.zeros_like(x)
    cross = torch.stack([zero, -z, y, z, zero, -x, -y, x, zero], 1).view(-1, 3, 3)
    return torch.eye(3) + torch.sin(angle)[:, None, None] * cross + (1 - torch.cos(angle))[:, None, None] * (cross @ cross)


def tensor(values):
    return torch.tensor(np.asarray(values), dtype=torch.float32)


class Model:
    def __init__(self, path, random):
        data = np.load(path, allow_pickle=False)
        self.joint_names = [str(name) for name in data["joint_names"]]
        self.parents = data["joint_parent_indices"]
        self.names = [str(name) for name in data["identity_names"]]
        head = data["vertex_groups"][[str(n) for n in data["vertex_group_names"]].index("head")] > 0.5
        used = np.sort(random.choice(np.where(~head)[0], 7000, replace=False))
        weights = data["skinning_weights"][:, used]
        # The bones of both sides change together, and fingers stay.
        self.bones = {}
        for k, name in enumerate(self.names):
            if name.startswith("skel_") and "hand_" not in name:
                self.bones.setdefault(name[5:].replace("left_", "").replace("right_", ""), []).append(k)
        self.shapes = [k for k, name in enumerate(self.names) if name.startswith("body_")][:SHAPES]
        vertices, joints = data["vertex_identity_basis"][:, used], data["joint_identity_basis"]
        groups = list(self.bones.values()) + [[k] for k in self.shapes]
        self.vertex_basis = tensor([vertices[g].sum(0) for g in groups])
        self.joint_basis = tensor([joints[g].sum(0) for g in groups])
        self.vertices = tensor(data["template_vertex_positions"][used])
        self.joints = tensor(data["template_joint_positions"])
        self.weights = tensor(weights)
        share = lambda *words: weights[[any(w in n for w in words) for n in self.joint_names]].sum(0)
        # Hands and feet of the references are too simple to follow.
        self.trust = tensor((1 - 0.85 * share("_hand")) * (1 - 0.6 * share("foot", "toe")))

    def pose(self, coefficients, vectors, move):
        points = self.vertices + torch.einsum("s,svk->vk", coefficients, self.vertex_basis)
        rest = self.joints + torch.einsum("s,sjk->jk", coefficients, self.joint_basis)
        own = dict(zip((self.joint_names.index(name) for name in FREE), rotations(vectors)))
        turns, places = [], []
        for k, parent in enumerate(self.parents):
            if parent < 0:
                turns.append(own[k])
                places.append(rest[k] + move)
            else:
                turns.append(turns[parent] @ own[k] if k in own else turns[parent])
                places.append(places[parent] + turns[parent] @ (rest[k] - rest[parent]))
        turns, places = torch.stack(turns), torch.stack(places)
        shifts = places - torch.einsum("kij,kj->ki", turns, rest)
        blended = torch.einsum("kv,kij->vij", self.weights, turns)
        return torch.einsum("vij,vj->vi", blended, points) + self.weights.T @ shifts, places, turns


def surface(points, triangles, count, random):
    """Points spread evenly over a mesh and its smooth normals there."""
    sides = np.cross(points[triangles[:, 1]] - points[triangles[:, 0]], points[triangles[:, 2]] - points[triangles[:, 0]])
    _, same = np.unique(points.round(5), axis=0, return_inverse=True)
    same = same.ravel()
    normals = np.zeros((same.max() + 1, 3))
    for k in range(3):
        np.add.at(normals, same[triangles[:, k]], sides)
    area = np.linalg.norm(sides, axis=1)
    chosen = triangles[random.choice(len(triangles), count, p=area / area.sum())]
    u = random.random((count, 2))
    u = np.where(u.sum(1, keepdims=True) > 1, 1 - u, u)
    a, b, c = points[chosen].transpose(1, 0, 2)
    normal = normals[same[chosen]].sum(1)
    return a + (b - a) * u[:, :1] + (c - a) * u[:, 1:], normal / np.linalg.norm(normal, axis=1, keepdims=True)


def fit(model, reference, random):
    points, normals = surface(*reference.body(), 24000, random)
    tree = cKDTree(points)
    target, normals = tensor(points), tensor(normals)
    coefficients = torch.zeros(len(model.bones) + SHAPES, requires_grad=True)
    vectors = torch.zeros(len(FREE), 3, requires_grad=True)
    move = torch.zeros(3, requires_grad=True)
    ours = [model.joint_names.index(name) for name in JOINTS]
    theirs = tensor([reference.bind[reference.names[name]][:3, 3] for name in JOINTS.values()])
    prior = tensor([6.0 if name in UNSURE else 2.0 for name in model.bones] + [1.0] * SHAPES)
    below = np.where(points[:, 1] < float(theirs[1, 1]) - 0.02)[0][::3]
    for stage in range(44):
        step = torch.optim.Adam([coefficients, vectors, move], lr=0.03 if stage < 6 else 0.012)
        near = stage >= 3
        if near:
            with torch.no_grad():
                now = model.pose(coefficients, vectors, move)[0].numpy()
            reach = 0.12 if stage < 8 else 0.06
            distance, there = tree.query(now)
            weight = model.trust * tensor(distance < reach)
            back, here = cKDTree(now).query(points[below])
            back_weight = model.trust[here] * tensor(back < reach)
        for _ in range(60 if near else 80):
            step.zero_grad()
            now, places, _ = model.pose(coefficients, vectors, move)
            loss = ((places[ours] - theirs) ** 2).sum(1).mean() * (400 if not near else 4 if stage < 8 else 0.3)
            if near:
                far = 0.03 if stage < 16 else 0.015
                robust = lambda e: far**2 * e**2 / (far**2 + e**2)
                there_error = ((now - target[there]) * normals[there]).sum(1)
                back_error = ((now[here] - target[below]) * normals[below]).sum(1)
                loss = loss + 12000 * ((weight * robust(there_error)).mean() + (back_weight * robust(back_error)).mean())
            loss = loss + (4e-3 if stage < 12 else 1.2e-3) * ((coefficients * prior) ** 2).sum()
            loss = loss + 0.02 * (vectors[1:] ** 2).sum()
            loss.backward()
            step.step()
    error = there_error.detach().numpy()[weight.numpy() > 0.5]
    with torch.no_grad():
        turns = model.pose(coefficients, vectors, move)[2].numpy()
    return coefficients.detach().numpy(), turns, float(np.median(abs(error)) * 1000)


# Animation, its moment, the curl of the fingers (degrees per joint), and what
# `build_body.py` changes about the arms.
POSES = json.loads((OUTPUT.parent / "body-poses.json").read_text())


PARENTS = {"spine_1": "Hips", "spine_2": "Spine", "spine_3": "Chest", "left_shoulder": "Shoulder_R", "right_shoulder": "Shoulder_L",
           "left_toe_base": "Toe_R", "right_toe_base": "Toe_L"}


def poses(model, reference, fitted):
    """Rotation in space of the joints in every pose, the chest facing ahead."""
    parent = PARENTS | JOINTS
    result = {}
    for name, pose in POSES.items():
        animation, moment = pose["animation"], pose["moment"]
        moved = reference.turns(animation, moment)
        chest = moved["Chest"] @ fitted[model.joint_names.index("spine_3")]
        ahead = np.arctan2(chest[0, 2], chest[2, 2])
        turn = np.array([[np.cos(ahead), 0, -np.sin(ahead)], [0, 1, 0], [np.sin(ahead), 0, np.cos(ahead)]])
        turns = []
        for k, joint in enumerate(model.joint_names):
            if joint in parent:
                turns.append(turn @ moved[parent[joint]] @ fitted[k])
            else:
                turns.append(turns[model.parents[k]])
        result[name] = {"turns": np.round(turns, 5).tolist()}
    return result


def stored_fit(names, reference, known):
    """Turns of the joints that lay the model over the standard man, from the
    poses that were read with them."""
    from scipy.optimize import least_squares

    moved = {name: reference.turns(POSES[name]["animation"], POSES[name]["moment"]) for name in known}
    joints = {theirs: names.index(ours) for ours, theirs in JOINTS.items()}
    joints |= {"Spine": names.index("spine_2"), "Chest": names.index("spine_3")}

    def about(angle):
        return np.array([[np.cos(angle), 0, -np.sin(angle)], [0, 1, 0], [np.sin(angle), 0, np.cos(angle)]])

    def fits(angles, theirs, k):
        return [
            moved[name][theirs].T @ about(angle).T @ np.array(pose["turns"][k])
            for angle, (name, pose) in zip(angles, known.items())
        ]

    def apart(angles):
        return np.concatenate([
            (np.array(every) - np.mean(every, 0)).ravel() for theirs, k in joints.items() for every in [fits(angles, theirs, k)]
        ])

    found = least_squares(apart, np.zeros(len(known)))
    print(f"the stored poses agree to {abs(apart(found.x)).max():.6f}")

    def pure(m):
        u, _, v = np.linalg.svd(m)
        return u @ v

    return lambda theirs, k: pure(np.mean(fits(found.x, theirs, k), 0))


def new_poses(path, folder):
    """Read only the poses that are not in the output yet."""
    data = np.load(path, allow_pickle=False)

    class Skeleton:
        joint_names = [str(name) for name in data["joint_names"]]
        parents = data["joint_parent_indices"]

    stored = json.loads(OUTPUT.read_text())
    reference = Glb(folder / KINDS["man_standard"])
    fit_of = stored_fit(Skeleton.joint_names, reference, stored["poses"])
    parent = PARENTS | JOINTS
    fitted = [fit_of(parent[name], k) if name in parent else None for k, name in enumerate(Skeleton.joint_names)]
    read = poses(Skeleton, reference, fitted)
    for name, pose in stored["poses"].items():
        print(f"{name}: {abs(np.array(pose['turns']) - np.array(read[name]['turns'])).max():.6f} from the stored one")
    stored["poses"] = {name: stored["poses"].get(name, read[name]) for name in POSES}
    OUTPUT.write_text(json.dumps(stored, separators=(",", ":")) + "\n")


def children(path, folder):
    """Bodies of children, whose bones are shorter as well."""
    random = np.random.default_rng(0)
    torch.set_num_threads(3)
    model = Model(path, random)
    kinds = {"boy": "nino", "girl": "nina", "boy_heavy": "nino_gordo", "girl_heavy": "nina_gorda"}
    file = OUTPUT.with_name("child-fits.json")
    chosen = [name for name in kinds if name in sys.argv] or list(kinds)
    result = {}
    for name in chosen:
        coefficients, _, error = fit(model, Glb(folder / f"base_{kinds[name]}_animada.glb"), random)
        result[name] = {"shapes": np.round(coefficients[len(model.bones) :], 4).tolist(),
                        "bones": {bone: round(float(value), 4) for bone, value in zip(model.bones, coefficients)}}
        print(f"{name}: median distance {error:.1f} mm", flush=True)
    # Those that were fitted before stay.
    result = (json.loads(file.read_text()) if file.exists() else {}) | result
    file.write_text(json.dumps(result, separators=(",", ":")) + "\n")


def main(path, folder):
    random = np.random.default_rng(0)
    torch.set_num_threads(4)
    model = Model(path, random)
    bodies = {}
    for name, file in KINDS.items():
        reference = Glb(folder / file)
        coefficients, turns, error = fit(model, reference, random)
        bodies[name] = {"shapes": np.round(coefficients[len(model.bones) :], 4).tolist(),
                        "shoulders": round(float(coefficients[list(model.bones).index("arm")]), 4)}
        print(f"{name}: median distance {error:.1f} mm", flush=True)
        if name == "man_standard":
            standing = poses(model, reference, turns)
    OUTPUT.write_text(json.dumps({"bodies": bodies, "poses": standing}, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    task = new_poses if "--poses" in sys.argv else children if "--children" in sys.argv else main
    task(Path(sys.argv[1]), Path(sys.argv[2]))
