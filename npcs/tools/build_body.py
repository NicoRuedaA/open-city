"""Extract the body of Google's GNM Body v4.0 (Apache-2.0) that goes under the head.

    uv run --with numpy --with scipy python tools/build_body.py <gnm_body.npz> [--poses | --children]

With --poses only the poses at the end of the file are written again. With
--children it writes the bodies of children, from tools/child-fits.json, to a
file of their own: "SFCHLB01" and then four shapes like those below (a boy and a
girl of 10 years, and what makes each of them heavier), for the same joints and
points.

The file is v4_0/gnm_body.npz of https://huggingface.co/google/gnm-v4. Its head
is the one of the generator with the vertices in another order; this finds which
is which and writes the rest of the body with the numbers of our head.

The shapes of GNM Body have no names. `fit_body.py` says which of them make a
heavy or a muscular body; here their sizes are set so that the girths are those
of ANSUR II: C. C. Gordon et al., "2012 Anthropometric Survey of U.S. Army
Personnel: Methods and Summary Statistics", NATICK/TR-15/007, 2014.

Output, little endian: "SFBODY02", the number of head vertices, of head vertices
that follow the body, of body vertices, of triangles, of shapes, of joints, of
turning parts and of poses (u32), and
- per head vertex, how much of the generated head it keeps (u8, 0 to 255),
  padded to four bytes,
- the head vertices that follow the body (u32). "Points" are these and then all
  of the body,
- per point, x, y, z (f32, m) on the average body,
- per vertex of head and body, distance along the arm from the shoulder (f32, m;
  negative elsewhere) and height over the ground (f32, m),
- the triangles (u32) that join and make up the body. Body vertices are numbered
  after those of the head,
- per joint, its parent (i32) and x, y, z (f32, m),
- per shape, in the order of `Shape` in body-core/src/data.rs: the size of a step
  (f32, m), the movement of every joint (3 f32, m), and that of every point
  (3 i16, steps), padded to four bytes,
- per turning part, the joint it turns around (u32),
- per point, the four parts it follows (u8) and how much (u8, 255 in all),
- per pose, in the order of tools/body-poses.json, the turn in space of every
  part (quaternion x, y, z, w, f32).
Everything is in the place of the generated head.
"""

import hashlib
import heapq
import json
import struct
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np
from scipy.spatial import ConvexHull, cKDTree

DATA = Path(__file__).resolve().parents[1] / "crates"
SHA256 = "262c7a3ff1a3b28926b3b251324a58c465eace7a8d1950c9da28f41db3556353"
# Distance (m) from the seam over which the neck of the body becomes our own.
TRANSITION = 0.09

# Mean and standard deviation (cm) of stature, girth of chest, waist and
# buttocks, and breadth between the shoulders (ANSUR II, tables of the report).
ANSUR = {
    "man": {"stature": (175.62, 6.86), "girths": [(105.87, 8.74), (94.06, 11.17), (101.95, 7.67)], "shoulders": (41.57, 1.92)},
    "woman": {"stature": (162.85, 6.42), "girths": [(94.69, 8.27), (86.09, 9.99), (102.12, 7.59)], "shoulders": (36.53, 1.83)},
}
# Heights (m) on the average body where the girths are taken.
GIRTHS = (1.245, 1.03, 0.87)
# Girths at the ends of the controls, in standard deviations from the mean.
HEAVY, LEAN, MUSCULAR = (2.2, 2.6, 2.3), (-1.8, -2.0, -1.9), (1.9, 0.3, 0.6)
# How much of a longer body is longer bones; the rest is a larger body.
BONES = 0.5


def read_head():
    """Vertices of the average head, and the triangles of its skin."""
    data = (DATA / "face-core/data/gnm-official-head-render.glb").read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    document, binary = json.loads(data[20 : 20 + size]), data[28 + size :]
    types = {5123: "<u2", 5125: "<u4", 5126: "<f4"}

    def values(index, width):
        accessor = document["accessors"][index]
        view = document["bufferViews"][accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        kind = types[accessor["componentType"]]
        return np.frombuffer(binary, kind, accessor["count"] * width, start).reshape(-1, width)

    parts = document["meshes"][0]["primitives"]
    sources = [values(p["extras"]["sourceVertexIndicesAccessor"], 1).ravel().astype(int) for p in parts]
    head = np.full((max(s.max() for s in sources) + 1, 3), np.nan)
    for part, source in zip(parts, sources):
        head[source] = values(part["attributes"]["POSITION"], 3)
    assert not np.isnan(head).any()
    return head, sources[0][values(parts[0]["indices"], 1).ravel().astype(int)].reshape(-1, 3)


def match(head, skin, body, triangles, candidates):
    """Body vertex of every vertex of the head skin (-1 elsewhere) and the shift."""
    used = np.unique(skin)
    tree = cKDTree(body[candidates])
    # The faces are the same, so the top of the head gives the shift.
    top = used[head[used, 1] > 0.25]
    shift = body[candidates].max(0) - head[top].max(0)
    for _ in range(100):
        distance, near = tree.query(head[top] + shift)
        good = distance <= np.quantile(distance, 0.7)
        shift = shift + np.median(body[candidates][near[good]] - head[top][good] - shift, axis=0)
    distance, near = tree.query(head[used] + shift)
    found = np.full(len(head), -1)
    exact = distance < 1e-5
    found[used[exact]] = candidates[near[exact]]
    print(f"{exact.sum()} of {len(used)} vertices are in the same place")
    # The others follow from their neighbors, triangle by triangle.
    third = {}
    for a, b, c in triangles.tolist():
        third[a, b], third[b, c], third[c, a] = c, a, b
    pending = True
    while pending:
        pending = False
        for corners in skin.tolist():
            for k in range(3):
                a, b, c = corners[k], corners[(k + 1) % 3], corners[(k + 2) % 3]
                if found[c] < 0 <= min(found[a], found[b]) and (found[a], found[b]) in third:
                    found[c] = third[found[a], found[b]]
                    pending = True
    known = {tuple(sorted(t)) for t in triangles.tolist()}
    assert (found[used] >= 0).all() and len(set(found[used])) == len(used)
    assert all(tuple(sorted(found[t])) in known for t in skin)
    print(f"all {len(skin)} triangles of the head skin are in the body")
    return found, shift


def distances(points, triangles, start):
    """Shortest way along the edges from any of the first vertices."""
    around = defaultdict(set)
    for a, b, c in triangles.tolist():
        around[a] |= {b, c}
        around[b] |= {a, c}
        around[c] |= {a, b}
    result = np.full(len(points), np.inf)
    result[start] = 0
    queue = [(0.0, int(v)) for v in start]
    while queue:
        far, v = heapq.heappop(queue)
        if far > result[v]:
            continue
        for other in around[v]:
            way = far + float(np.linalg.norm(points[v] - points[other]))
            if way < result[other]:
                result[other] = way
                heapq.heappush(queue, (way, other))
    return result


FITS = json.loads((Path(__file__).resolve().parent / "body-fits.json").read_text())
BODY = "body-core/data/body.bin"
CHILDREN = "body-core/data/children.bin"
POSES = json.loads((Path(__file__).resolve().parent / "body-poses.json").read_text())


def body_shapes(model, body, triangles, groups):
    """Movements of vertices and joints: man, woman; heavy, lean, muscular and
    old man; the same of a woman; taller, longer legs, broader shoulders, wider
    waist; and some differences between one person and the next."""
    names = [str(name) for name in model["identity_names"]]
    joints = [str(name) for name in model["joint_names"]]
    first = names.index("body_000")
    count = len(FITS["bodies"]["man_slim"]["shapes"])
    mirror = model["mirror_indices"]
    basis = model["vertex_identity_basis"][first : first + count].astype(float)
    # Both sides alike.
    basis = (basis + basis[:, mirror] * [-1, 1, 1]) / 2
    trunk = [k for k, n in enumerate(joints) if n in ("hips", "left_leg", "right_leg", "left_shoulder", "right_shoulder") or n.startswith("spine")]
    weights = model["skinning_weights"]
    trunk = np.isin(weights.argmax(0), trunk)
    sides = triangles[trunk[triangles].all(1)]

    def girths(coefficients):
        """Length (cm) of a tape around chest, waist and buttocks."""
        corners = (body + np.tensordot(coefficients, basis, 1))[sides]
        result = []
        for height in GIRTHS:
            cut = []
            for a, b in ((0, 1), (1, 2), (2, 0)):
                p, q = corners[:, a], corners[:, b]
                through = (p[:, 1] < height) != (q[:, 1] < height)
                t = (height - p[through, 1]) / (q[through, 1] - p[through, 1])
                cut.append((p[through] + (q[through] - p[through]) * t[:, None])[:, [0, 2]])
            result.append(ConvexHull(np.concatenate(cut)).area * 100)
        return np.array(result)

    def slopes(at):
        return np.array([(girths(at + step) - girths(at - step)) / 0.4 for step in np.eye(count) * 0.2]).T

    def reach(at, wanted):
        """The nearest body with these girths."""
        for _ in range(6):
            at = at + np.linalg.pinv(slopes(at)) @ (wanted - girths(at))
        assert abs(girths(at) - wanted).max() < 0.5
        return at

    fits = {name: np.array(fit["shapes"]) for name, fit in FITS["bodies"].items()}
    average = (body[:, 1].max() - body[:, 1].min()) * 100
    result, middle = [], {}
    for sex, table in ANSUR.items():
        # Longer bones do not make a body wider.
        size = 1 + (1 - BONES) * (table["stature"][0] / average - 1)
        wanted = lambda ends: np.array([(mean + end * deviation) / size for (mean, deviation), end in zip(table["girths"], ends)])
        base = reach(0.7 * fits[f"{sex}_standard"], wanted((0, 0, 0)))
        middle[sex] = base
        builds = [base]
        for build, ends in (("heavy", HEAVY), ("slim", LEAN), ("muscular", MUSCULAR)):
            towards = 0.7 * (fits[f"{sex}_{build}"] - fits[f"{sex}_standard"])
            builds.append(reach(base + towards, wanted(ends)) - base)
        builds.append(0.6 * (fits[f"{sex}_old"] - fits[f"{sex}_standard"]))
        print(sex, "chest, waist, buttocks (cm):", *(f"{name} {(girths(base + move * (name != 'middle')) * size).round(1)}" for name, move in zip(("middle", "heavy", "lean", "muscular", "old"), builds)))
        shoulder = model["template_joint_positions"][joints.index("left_arm")][0] - model["template_joint_positions"][joints.index("left_shoulder")][0]
        others = np.mean([t["shoulders"][0] for t in ANSUR.values()])
        broader = (table["shoulders"][0] / size - others) / 200 / shoulder
        result.append([(moves, {"left_arm": broader, "right_arm": broader} if k == 0 else {}) for k, moves in enumerate(builds)])
    man, woman = result
    none = np.zeros(count)
    limbs = ("arm", "elbow", "hand", "knee", "foot")
    both = lambda names, value: {f"{side}_{name}": value for side in ("left", "right") for name in names}
    fingers = {n: 0.5 for n in joints if "_hand_" in n}
    taller = {f"spine_{k}": 1.0 for k in (1, 2, 3)} | {"neck": 1.0, "head": 0.5}
    taller |= both(limbs, 1.0) | both(("leg", "shoulder", "toe_base"), 0.5) | fingers
    legs = 2.5 * 0.0145 * average / 100
    lengths = np.linalg.norm(model["template_joint_positions"] - model["template_joint_positions"][model["joint_parent_indices"]], axis=1)
    lower = lengths[joints.index("left_knee")] + lengths[joints.index("left_foot")]
    upper = lengths[[joints.index(f"spine_{k}") for k in (1, 2, 3)] + [joints.index("neck")]].sum()
    longer = both(("knee", "foot"), legs / lower) | {f"spine_{k}": -legs / upper for k in (1, 2, 3)} | {"neck": -legs / upper}
    broader = both(("arm",), 2.5 * 1.9 / 200 / shoulder)
    controls = [man[0], woman[0], *man[1:], *woman[1:], (none, taller), (none, longer), (none, broader)]
    # The waist alone, by one deviation, and what else tells people apart,
    # without changing the girths.
    slope = slopes((middle["man"] + middle["woman"]) / 2)
    back = np.linalg.pinv(slope)
    controls.append((back @ [0, 10.6, 0], {}))
    free = np.eye(count) - back @ slope
    controls += [(free[k], {}) for k in range(8)]
    shapes = []
    for coefficients, bones in controls:
        bones = {names.index(f"skel_{name}"): value for name, value in bones.items()}
        moved = np.tensordot(coefficients, basis, 1)
        joint = np.zeros((len(joints), 3))
        for k, value in bones.items():
            moved = moved + value * model["vertex_identity_basis"][k]
            joint = joint + value * model["joint_identity_basis"][k]
        shapes.append((moved, joint))
    return shapes


def child_shapes(model):
    """Movements of vertices and joints from the average body to those of
    children, and from these to heavier ones."""
    fits = json.loads((Path(__file__).resolve().parent / "child-fits.json").read_text())
    names = [str(name) for name in model["identity_names"]]
    joints = [str(name) for name in model["joint_names"]]
    first, mirror = names.index("body_000"), model["mirror_indices"]
    places = model["template_joint_positions"].astype(float)
    lengths = np.linalg.norm(places - places[model["joint_parent_indices"]], axis=1)
    spine = [f"spine_{k}" for k in (1, 2, 3)]
    share = lengths[[joints.index(name) for name in spine]]

    def movement(fit):
        coefficients = np.array(fit["shapes"])
        basis = model["vertex_identity_basis"][first : first + len(coefficients)].astype(float)
        moved = np.tensordot(coefficients, (basis + basis[:, mirror] * [-1, 1, 1]) / 2, 1)
        joint = np.zeros((len(joints), 3))
        # The fit cannot tell the bones of the back apart, nor see fingers.
        back = share @ [fit["bones"][name] for name in spine] / share.sum()
        for k, name in enumerate(names):
            if not name.startswith("skel_"):
                continue
            bone = name[5:].replace("left_", "").replace("right_", "")
            value = back if bone in spine else 0 if bone == "head" else fit["bones"]["hand" if "hand_" in bone else bone]
            moved = moved + value * model["vertex_identity_basis"][k]
            joint = joint + value * model["joint_identity_basis"][k]
        return moved, joint

    result = []
    for sex in ("boy", "girl"):
        result.append(movement(fits[sex]))
    for k, sex in enumerate(("boy", "girl")):
        result.append(tuple(a - b for a, b in zip(movement(fits[f"{sex}_heavy"]), result[k])))
    return result


def packed(moved, joints_moved):
    """A shape as it is in the files."""
    step = abs(moved).max() / 32767
    steps = np.round(moved / step).astype("<i2").tobytes()
    return struct.pack("<f", step) + joints_moved.astype("<f4").tobytes() + steps + bytes(-len(steps) % 4)


def turning_parts(model, points):
    """Joint of every part of the skeleton that turns, and what the points follow."""
    weights = model["deformation_rig/skinning_weights"][:, points]
    most = np.argsort(-weights, axis=0)[:4]
    share = np.take_along_axis(weights, most, 0)
    share = share / share.sum(0) * 255
    whole = np.floor(share)
    # The largest remainders fill up to 255.
    order = np.argsort(np.argsort(-(share - whole), axis=0), axis=0)
    whole += order < 255 - whole.sum(0)
    assert (whole.sum(0) == 255).all()
    data = np.concatenate([most, whole]).T.astype("u1").tobytes()
    return model["deformation_rig/control_joint_indices"], data


def turn(axis, angle):
    x, y, z = axis
    cross = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(angle) * cross + (1 - np.cos(angle)) * cross @ cross


def between(a, b):
    """The shortest turn that takes one direction to another."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    axis = np.cross(a, b)
    size = np.linalg.norm(axis)
    return turn(axis / size, np.arctan2(size, a @ b)) if size > 1e-9 else np.eye(3)


def quaternion(m):
    w = np.sqrt(max(0, 1 + m[0, 0] + m[1, 1] + m[2, 2])) / 2
    v = [np.sqrt(max(0, 1 + 2 * m[k, k] - np.trace(m))) / 2 for k in range(3)]
    signs = [m[2, 1] - m[1, 2], m[0, 2] - m[2, 0], m[1, 0] - m[0, 1]]
    if w > 1e-3:
        return np.array([np.copysign(a, s) for a, s in zip(v, signs)] + [w])
    k = int(np.argmax(v))
    v = [v[n] if n == k else (m[n, k] + m[k, n]) / (4 * v[k]) for n in range(3)]
    return np.array([*v, w])


def joint_turns(model, entry):
    """Rotation of every joint. The head stands still: the neck makes up for the body."""
    names = [str(name) for name in model["joint_names"]]
    at = {name: k for k, name in enumerate(names)}
    parents, places = model["joint_parent_indices"], model["template_joint_positions"].astype(float)
    turns = np.array(entry["turns"])
    if "left_arm_of" in entry:
        other = np.array(FITS["poses"][entry["left_arm_of"]]["turns"])
        for k, name in enumerate(names):
            if name.startswith(("left_shoulder", "left_arm", "left_elbow", "left_hand")):
                turns[k] = other[k]
    head = at["head"]
    neck = turns[at["spine_3"]]
    half = quaternion(neck)
    angle = np.arccos(np.clip(half[3], -1, 1))
    turns[at["neck"]] = turn(half[:3] / max(np.linalg.norm(half[:3]), 1e-9), angle) if angle > 1e-4 else np.eye(3)
    for k in (head, at["left_eye"], at["right_eye"]):
        turns[k] = np.eye(3)
    # The trunk further ahead, and the arms with it.
    lean = turn(np.array([1.0, 0.0, 0.0]), np.radians(entry.get("lean", 0)))
    for k, name in enumerate(names):
        if "lean" in entry and name.startswith(("hips", "spine", "left_shoulder", "right_shoulder")):
            turns[k] = lean @ turns[k]
    for side, more in entry.get("legs", {}).items():
        # Thigh, shin and foot further ahead than in the animation (degrees).
        for names_of, angle in zip((("leg",), ("knee",), ("foot", "toe_base")), np.radians(more)):
            for name in names_of:
                k = at[f"{side}_{name}"]
                turns[k] = turn(np.array([1.0, 0.0, 0.0]), -angle) @ turns[k]
    for side, sign in (("left", 1), ("right", -1)):
        hand = at[f"{side}_hand"]
        # Arms of the references hang far out, palms ahead.
        closer, arm_turn, hand_turn = np.radians(entry["arms"][side]) * sign
        way = lambda a, b: turns[a] @ (places[b] - places[a]) / np.linalg.norm(places[b] - places[a])
        arm, elbow = at[f"{side}_arm"], at[f"{side}_elbow"]
        inwards = turn(np.array([0.0, 0.0, 1.0]), -closer)
        inwards = turn(inwards @ way(arm, elbow), arm_turn) @ inwards
        for k in (arm, elbow):
            turns[k] = inwards @ turns[k]
        # Hands of the references say little; ours go on like the forearm.
        turns[hand] = turn(way(elbow, hand), hand_turn) @ turns[elbow]
        if side in entry.get("hanging", {}):
            # Arms that just hang: outwards, backwards and bent at the elbow.
            # From the arms of the model, half raised, the palms come to face
            # the thighs.
            out, back, bent = np.radians(entry["hanging"][side])
            rest = lambda a, b: (places[b] - places[a]) / np.linalg.norm(places[b] - places[a])
            down = np.array([sign * np.sin(out), -np.cos(out), -np.sin(back)])
            turns[arm] = between(rest(arm, elbow), down)
            ahead = turn(np.array([1.0, 0.0, 0.0]), -bent)
            turns[elbow] = between(rest(elbow, hand), ahead @ (down / np.linalg.norm(down)))
            turns[hand] = ahead @ ahead @ turns[arm]
        fingers = [[at[f"{side}_hand_{name}_{k}"] for k in (1, 2, 3, 4)] for name in ("index", "middle", "ring", "pinky", "thumb")]
        way = lambda a, b: (places[b] - places[a]) / np.linalg.norm(places[b] - places[a])
        # The side of the palm is where the thumb is; the little finger bends most.
        across = fingers[3][0], fingers[0][0]
        across = way(across[1], across[0])
        palm = np.cross(way(hand, fingers[1][0]), across)
        palm *= np.sign(palm @ (places[fingers[4][3]] - places[fingers[0][0]]))
        palm /= np.linalg.norm(palm)
        if side in entry.get("hanging", {}):
            # Palms towards the thighs and a little back.
            axis = turns[elbow] @ way(elbow, hand)
            flat = lambda v: v - axis * (v @ axis)
            now, wanted = flat(turns[hand] @ palm), flat(np.array([-sign * 0.92, 0.0, -0.4]))
            angle = np.arctan2(np.cross(now, wanted) @ axis, now @ wanted)
            turns[elbow] = turn(axis, 0.4 * angle) @ turns[elbow]
            turns[hand] = turn(axis, angle) @ turns[hand]
        for number, finger in enumerate(fingers):
            straight = way(finger[0], finger[3])
            towards = palm if number < 4 else palm * 0.5 + across * 0.8
            axis = np.cross(straight, towards)
            axis /= np.linalg.norm(axis)
            # A loose fist, or relaxed fingers.
            share = entry.get("fingers", (0.72, 0.95, 1.15, 1.3, 0.45))[number]
            for step, k in enumerate(finger):
                bend = (0.8, 1.9, 2.6, 2.6)[step] * entry["curl"] * share
                turns[k] = turns[hand] @ turn(axis, np.radians(bend))
    return turns


def pose(model, entry):
    """Turn of every part."""
    parents, turns = model["joint_parent_indices"], joint_turns(model, entry)
    axes = model["bone_aligned_template_joint_orientations"][:, :, 2]
    result = []
    rig = [model[f"deformation_rig/{name}"] for name in ("control_joint_indices", "twist_driver_indices", "twist_fractions")]
    for joint, driver, share in zip(*rig):
        now = turns[joint]
        if driver >= 0:
            axis = axes[joint] / np.linalg.norm(axes[joint])
            own = quaternion(turns[parents[driver]].T @ turns[driver])
            twist = 2 * np.arctan2(own[:3] @ axis, own[3])
            twist = (twist + np.pi) % (2 * np.pi) - np.pi
            now = now @ turn(axis, (share - 1 if driver == joint else share) * twist)
        result.append(quaternion(now))
    return result


def main(path, children=False):
    assert hashlib.sha256(path.read_bytes()).hexdigest() == SHA256, "not the expected GNM Body v4.0"
    model = np.load(path, allow_pickle=False)
    body = model["template_vertex_positions"].astype(float)
    triangles = model["triangles"]
    groups = {name: model["vertex_groups"][k] > 0.5 for k, name in enumerate(model["vertex_group_names"])}
    joints = {str(name): k for k, name in enumerate(model["joint_names"])}

    head, skin = read_head()
    found, shift = match(head, skin, body, triangles, np.where(groups["head"] & groups["skin"])[0])

    covered = found >= 0
    ours = np.full(len(body), -1)
    ours[found[covered]] = np.where(covered)[0]
    rest = np.where(~groups["head"])[0]
    ours[rest] = len(head) + np.arange(len(rest))

    in_head = groups["head"][triangles].sum(1)
    seam = np.unique(triangles[(in_head > 0) & (in_head < 3)])
    seam = seam[groups["head"][seam]]
    away = distances(body, triangles[(groups["head"] & groups["skin"])[triangles].all(1)], seam)
    share = np.ones(len(head))
    t = np.clip(away[found[covered]] / TRANSITION, 0, 1)
    share[covered] = t * t * (3 - 2 * t)
    share = np.round(share * 255).astype("u1")
    print(f"seam of {len(seam)} vertices; {((share > 0) & (share < 255)).sum()} in the transition")

    # Where clothes begin and end.
    weights, points = model["skinning_weights"], model["template_joint_positions"].astype(float)
    along = np.full(len(body), -0.1)
    for side in ("left", "right"):
        shoulder, elbow = points[joints[f"{side}_arm"]], points[joints[f"{side}_elbow"]]
        chain = [k for name, k in joints.items() if name.startswith((f"{side}_arm", f"{side}_elbow", f"{side}_hand"))]
        axis = (elbow - shoulder) / np.linalg.norm(elbow - shoulder)
        moved = weights[chain].sum(0)
        along += moved * ((body - shoulder) @ axis + 0.1)
    places = np.stack([along, body[:, 1] - body[:, 1].min()], axis=1)
    head_places = np.where(covered[:, None], places[found], [-0.1, 2.0])

    joined = ours[triangles[in_head < 3]]
    assert joined.min() >= 0
    # A bit more than the transition: the collar can be above it in front.
    around = np.full(len(head), np.inf)
    around[covered] = away[found[covered]]
    active = np.where((share < 255) | (around < TRANSITION + 0.05))[0]
    points_of = np.concatenate([found[active], rest])
    assert (points_of >= 0).all()

    if children:
        output = b"SFCHLB01" + b"".join(packed(moved[points_of], joint) for moved, joint in child_shapes(model))
        (DATA / CHILDREN).write_bytes(output)
        print(f"4 shapes of children, {len(output) / 1e6:.2f} MB")
        return

    shapes = body_shapes(model, body, triangles, groups)
    parts, weights = turning_parts(model, points_of)
    poses = [pose(model, entry | FITS["poses"][name]) for name, entry in POSES.items()]

    output = b"SFBODY02" + struct.pack(
        "<8I", len(head), len(active), len(rest), len(joined), len(shapes), len(points), len(parts), len(poses)
    )
    output += share.tobytes() + bytes(-len(share) % 4)
    output += active.astype("<u4").tobytes()
    output += (body[points_of] - shift).astype("<f4").tobytes()
    output += np.concatenate([head_places, places[rest]]).astype("<f4").tobytes()
    output += joined.astype("<u4").tobytes()
    output += model["joint_parent_indices"].astype("<i4").tobytes()
    output += (points - shift).astype("<f4").tobytes()
    for moved, joints_moved in shapes:
        output += packed(moved[points_of], joints_moved)
    output += parts.astype("<u4").tobytes() + weights
    output += np.array(poses).astype("<f4").tobytes()
    file = DATA / BODY
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_bytes(output)
    print(f"{len(rest)} vertices, {len(joined)} triangles, {len(shapes)} shapes and {len(poses)} poses, {len(output) / 1e6:.1f} MB")


def write_poses(path):
    """Put the poses of now at the end of a body that is already built."""
    model = np.load(path, allow_pickle=False)
    poses = np.array([pose(model, entry | FITS["poses"][name]) for name, entry in POSES.items()]).astype("<f4")
    file = DATA / BODY
    data = file.read_bytes()
    *_, parts, before = struct.unpack("<8I", data[8:40])
    assert parts == poses.shape[1]
    file.write_bytes(data[:36] + struct.pack("<I", len(poses)) + data[40 : len(data) - before * parts * 16] + poses.tobytes())
    print(f"{before} poses before, {len(poses)} now")


if __name__ == "__main__":
    if "--poses" in sys.argv:
        write_poses(Path(sys.argv[1]))
    else:
        main(Path(sys.argv[1]), "--children" in sys.argv)
