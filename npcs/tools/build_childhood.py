"""How a head of the generator changes back to that of a child.

    uv run --with numpy --with scipy python tools/build_childhood.py <mpfb2 folder> [--check <folder>]

The shapes are those of MakeHuman (CC0 1.0), as in the folder data/mpfb2 of
https://github.com/naver/anny: the average of men and women of three origins at
25 and at 10 years. Its head has another mesh, so ours is laid over it first.
Only the difference between both ages is kept, in heads of the same width: how
large a head is at every age is a matter of the program.

Output, crates/face-core/data/childhood.bin, little endian: "SFCHLD01", the
number of model vertices (u32), the size of a step (f32, m), and the movement of
every vertex from 25 to 10 years (3 i16, steps).
"""

import gzip
import json
import struct
import sys
from pathlib import Path

import numpy as np
from scipy import sparse
from scipy.sparse.linalg import splu
from scipy.spatial import cKDTree

DATA = Path(__file__).resolve().parents[1] / "crates/face-core/data"
ORIGINS, SEXES = ("african", "asian", "caucasian"), ("male", "female")
# Head breadth at 9.5-10.5 years compared with 17.5-19 (Snyder et al., 1977).
BREADTH = 14.4 / 15.2


def read_head():
    """Vertices of the average head and the triangles of its parts."""
    data = (DATA / "gnm-official-head-render.glb").read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    document, binary = json.loads(data[20 : 20 + size]), data[28 + size :]
    types = {5123: "<u2", 5125: "<u4", 5126: "<f4"}

    def values(index, width):
        accessor = document["accessors"][index]
        view = document["bufferViews"][accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        kind = types[accessor["componentType"]]
        return np.frombuffer(binary, kind, accessor["count"] * width, start).reshape(-1, width)

    parts, points = {}, {}
    for part in document["meshes"][0]["primitives"]:
        source = values(part["extras"]["sourceVertexIndicesAccessor"], 1).ravel().astype(int)
        points.update(zip(source.tolist(), values(part["attributes"]["POSITION"], 3).astype(float)))
        parts[part["extras"]["componentName"]] = source[values(part["indices"], 1).ravel().astype(int)].reshape(-1, 3)
    head = np.array([points[k] for k in range(len(points))])
    marks = json.loads((DATA / "gnm-player-generator.json").read_text())["landmarks"]["definitions"]
    marks = np.array([[head[int(row[2 * k])] * float(row[2 * k + 1]) for k in range(3)] for row in marks]).sum(1)
    return head, parts, marks


def read_people(folder):
    """The average head at 25 and at 10 years, its triangles, and its eyes."""
    points, groups, group = [], {}, ""
    for line in (folder / "3dobjs/base.obj").read_text().splitlines():
        kind, *rest = line.split() or [""]
        if kind == "v":
            points.append([float(x) for x in rest[:3]])
        elif kind == "g":
            group = rest[0]
        elif kind == "f":
            face = [int(x.split("/")[0]) - 1 for x in rest]
            groups.setdefault(group, []).extend([face[0], face[k], face[k + 1]] for k in range(1, len(face) - 1))
    base = np.array(points)
    people = {}
    for age in ("young", "child"):
        moved = np.zeros_like(base)
        for name in (f"{origin}-{sex}-{age}" for origin in ORIGINS for sex in SEXES):
            with gzip.open(folder / f"targets/macrodetails/{name}.target.gz", "rt") as lines:
                for line in lines:
                    if line.strip() and not line.startswith("#"):
                        vertex, *by = line.split()
                        moved[int(vertex)] += [float(x) for x in by[:3]]
        people[age] = base + moved / (len(ORIGINS) * len(SEXES))
    eyes = {side: np.unique(groups[f"helper-{side}-eye"]) for side in "lr"}
    return people["young"], people["child"], np.array(groups["body"]), eyes


def normals(points, triangles):
    a, b, c = (points[triangles[:, k]] for k in range(3))
    face = np.cross(b - a, c - a)
    result = np.zeros_like(points)
    for k in range(3):
        np.add.at(result, triangles[:, k], face)
    return result / np.maximum(np.linalg.norm(result, axis=1, keepdims=True), 1e-12)


def closest(points, corners):
    """Nearest places on triangles, one for each point, and their weights."""
    a, b, c = corners[:, 0], corners[:, 1], corners[:, 2]
    dot = lambda p, q: (p * q).sum(1)
    ab, ac, ap = b - a, c - a, points - a
    d1, d2 = dot(ab, ap), dot(ac, ap)
    d3, d4 = dot(ab, points - b), dot(ac, points - b)
    d5, d6 = dot(ab, points - c), dot(ac, points - c)
    va, vb, vc = d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2
    total = np.maximum(va + vb + vc, 1e-18)
    v, w = vb / total, vc / total
    edge = lambda p, q: np.clip(p / np.where(abs(p - q) < 1e-18, 1e-18, p - q), 0, 1)
    on_ab, on_ac = (vc <= 0) & (d1 >= 0) & (d3 <= 0), (vb <= 0) & (d2 >= 0) & (d6 <= 0)
    on_bc = (va <= 0) & (d4 - d3 >= 0) & (d5 - d6 >= 0)
    v, w = np.where(on_ab, edge(d1, d3), v), np.where(on_ab, 0, w)
    v, w = np.where(on_ac, 0, v), np.where(on_ac, edge(d2, d6), w)
    along = edge(d4 - d3, -(d5 - d6))
    v, w = np.where(on_bc, 1 - along, v), np.where(on_bc, along, w)
    for corner, own in (((d1 <= 0) & (d2 <= 0), (0, 0)), ((d3 >= 0) & (d4 <= d3), (1, 0)), ((d6 >= 0) & (d5 <= d6), (0, 1))):
        v, w = np.where(corner, own[0], v), np.where(corner, own[1], w)
    weights = np.stack([1 - v - w, v, w], 1)
    return (corners * weights[:, :, None]).sum(1), weights


class Surface:
    """A triangle mesh to find the nearest places on."""

    def __init__(self, points, triangles):
        self.points, self.triangles = points, triangles
        self.tree = cKDTree(points[triangles].mean(1))
        self.normals = normals(points, triangles)

    def nearest(self, points, facing=None):
        best = np.full(len(points), np.inf)
        found, share = np.zeros(len(points), int), np.zeros((len(points), 3))
        _, near = self.tree.query(points, 12)
        for k in range(near.shape[1]):
            place, weights = closest(points, self.points[self.triangles[near[:, k]]])
            far = np.linalg.norm(points - place, axis=1)
            if facing is not None:
                own = self.normals[self.triangles[near[:, k]]].mean(1)
                # Lips and nostrils: never the other side of the skin.
                far = far + 1e-2 * np.maximum(0.2 - (own * facing).sum(1), 0)
            better = far < best
            best = np.where(better, far, best)
            found, share = np.where(better, near[:, k], found), np.where(better[:, None], weights, share)
        return found, share

    def at(self, points, found, share):
        return (points[self.triangles[found]] * share[:, :, None]).sum(1)


def similarity(a, b):
    """Scale, turn and shift that take one set of points to another."""
    ca, cb = a.mean(0), b.mean(0)
    u, s, vt = np.linalg.svd((b - cb).T @ (a - ca))
    flip = np.diag([1, 1, np.sign(np.linalg.det(u @ vt))])
    turn = u @ flip @ vt
    size = (s * np.diag(flip)).sum() / ((a - ca) ** 2).sum()
    return size, turn, cb - size * turn @ ca


def main():
    folder = Path(sys.argv[1])
    head, parts, marks = read_head()
    young, child, triangles, eyes = read_people(folder)
    skin = parts["skin"]
    used = np.unique(skin)

    # Only the head of the other mesh, looking the same way (+z), in meters.
    young, child = young * 0.1, child * 0.1
    centers = np.array([young[eyes[side]].mean(0) for side in "lr"])
    ours = np.array([head[np.unique(parts[f"{side}_eye"])].mean(0) for side in ("left", "right")])
    level = centers[:, 1].mean()
    above = young[:, 1] > level - 0.16
    top = triangles[above[triangles].all(1)]
    middle = np.abs(young[:, 0]) < 0.004
    face = np.unique(top)
    front = face[middle[face] & (young[face, 1] < level) & (young[face, 1] > level - 0.06)]
    tip = young[front[young[front, 2].argmax()]]
    # The top of both heads, the eyes and the tip of the nose come together.
    a = np.array([*centers, tip, young[face[young[face, 1].argmax()]]])
    b = np.array([*ours, marks[30], head[used[head[used, 1].argmax()]]])
    size, turn, shift = similarity(a, b)
    place = lambda points: size * points @ turn.T + shift
    print(f"first fit: size {size:.3f}, off by {1000 * np.linalg.norm(place(a) - b, axis=1).round(4)} mm")
    young, child = place(young), place(child)
    target = Surface(young, top)

    # Lay our skin over it: every vertex goes to the nearest place, and its
    # neighbors go along.
    number = np.full(len(head), -1)
    number[used] = np.arange(len(used))
    local = number[skin]
    pairs = np.unique(np.sort(np.concatenate([local[:, [0, 1]], local[:, [1, 2]], local[:, [2, 0]]]), 1), axis=0)
    ones, rows = np.ones(len(pairs)), np.arange(len(pairs))
    edges = sparse.csr_matrix((np.r_[ones, -ones], (np.r_[rows, rows], np.r_[pairs[:, 0], pairs[:, 1]])), (len(pairs), len(used)))
    smooth = (edges.T @ edges).tocsc()
    rest = head[used]
    # The cut of the neck has nothing to go to.
    free = rest[:, 1] > marks[8][1] - 0.03
    moved = np.zeros_like(rest)
    for stiff in (200, 80, 30, 12, 5, 2.5):
        for _ in range(6):
            now = rest + moved
            found, share = target.nearest(now, normals(now, local))
            goal = target.at(young, found, share)
            far = np.linalg.norm(goal - now, axis=1)
            weight = np.where(free & (far < 0.02), 1.0, 1e-3)
            system = splu(smooth * stiff + sparse.diags(weight).tocsc())
            moved = system.solve(weight[:, None] * (goal - rest))
    now = rest + moved
    found, share = target.nearest(now, normals(now, local))
    far = np.linalg.norm(target.at(young, found, share) - now, axis=1)[free]
    print(f"laid over: median {1000 * np.median(far):.2f} mm, 95 % {1000 * np.quantile(far, 0.95):.2f} mm")

    # Both ages in heads of the same width, on the same eyes.
    width = lambda points: np.ptp(points[face][np.abs(points[face][:, 1] - points[np.concatenate(list(eyes.values()))][:, 1].mean() - 0.05) < 0.02][:, 0])
    same = width(young) / width(child)
    eye = lambda points: np.concatenate([points[eyes[side]] for side in "lr"]).mean(0)
    child = (child - eye(child)) * same + eye(young)
    print(f"a head at 10 years is {1 / same:.3f} times as wide as at 25 (Snyder: {BREADTH:.3f})")
    change = target.at(child, found, share) - target.at(young, found, share)

    # Without the noise of the mesh.
    weight = np.where(free, 1.0, 1e-3)
    system = splu((sparse.diags(weight) + smooth * 6).tocsc())
    change = system.solve(weight[:, None] * change)
    change = (change + mirror(rest, change)) / 2
    result = np.zeros_like(head)
    result[used] = change

    # Eyeballs keep their shape: they grow and move as those of the other mesh.
    for name, side in (("left_eye", "l"), ("right_eye", "r")):
        ball = np.unique(parts[name])
        own, then, now = head[ball], young[eyes[side]], child[eyes[side]]
        grown = np.linalg.norm(now - now.mean(0), axis=1).mean() / np.linalg.norm(then - then.mean(0), axis=1).mean()
        middle = own.mean(0)
        result[ball] = (own - middle) * (grown - 1) + now.mean(0) - then.mean(0)
        print(f"{name}: {grown:.3f} times as large, moves {1000 * (now.mean(0) - then.mean(0)).round(4)} mm")
    # Teeth and tongue go along with the lips in front of them.
    lips = marks[48:68].mean(0)
    near = np.exp(-((rest - lips) ** 2).sum(1) / 0.018**2)
    near /= near.sum()
    fit = np.c_[rest - lips, np.ones(len(rest))]
    slope = np.linalg.lstsq(fit * np.sqrt(near)[:, None], change * np.sqrt(near)[:, None], rcond=None)[0]
    for name in ("upper_teeth_and_gums", "lower_teeth_and_gums", "tongue"):
        inside = np.unique(parts[name])
        result[inside] = (head[inside] - lips) @ (slope[:3] * np.eye(3)) + slope[3]

    report(head, result, skin, marks)
    step = np.abs(result).max() / 32767
    file = b"SFCHLD01" + struct.pack("<If", len(head), step) + np.round(result / step).astype("<i2").tobytes()
    (DATA / "childhood.bin").write_bytes(file)
    print(f"childhood.bin: {len(file)} bytes")
    if "--check" in sys.argv:
        out = Path(sys.argv[sys.argv.index("--check") + 1])
        np.savez(out / "childhood.npz", head=head, change=result, skin=skin, laid=rest + moved, young=young, child=child, top=top, marks=marks, used=used, **{k: v for k, v in parts.items() if k != "skin"})


def mirror(points, change):
    """The same change seen in a mirror."""
    _, near = cKDTree(points).query(points * [-1, 1, 1], 4)
    far = np.linalg.norm(points[near] - (points * [-1, 1, 1])[:, None], axis=2)
    share = 1 / (far + 1e-6)
    share /= share.sum(1, keepdims=True)
    return (change[near] * share[:, :, None]).sum(1) * [-1, 1, 1]


def report(head, change, skin, marks):
    """Measures of the face compared with those of Snyder et al. (1977)."""
    tree = cKDTree(head[np.unique(skin)])
    own = np.unique(skin)
    _, near = tree.query(marks, 6)
    moved = marks + change[own[near]].mean(1)
    long = lambda p, a, b: np.linalg.norm(p[a] - p[b])
    for name, a, b, then in (("sellion to chin", 27, 8, 9.8 / 11.4), ("width of the face", 1, 15, 12.2 / 13.6), ("mouth", 48, 54, 4.0 / 4.7), ("nose", 27, 33, 4.1 / 5.0), ("between the eyes (39-42)", 39, 42, None), ("eye", 36, 39, None)):
        ratio = long(moved, a, b) / long(marks, a, b) * BREADTH
        print(f"{name}: {ratio:.3f}" + (f" (Snyder: {then:.3f})" if then else ""))


if __name__ == "__main__":
    main()
