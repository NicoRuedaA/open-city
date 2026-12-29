"""Read the action moves of personas-3d for `build_captures.py`.

    uv run --with numpy python tools/read_actions.py <folder>

Downloads what the folder lacks from personas-3d by Cdevida (see actions.json):
55 moves for four people, made from the recordings of the Carnegie Mellon
Graphics Lab, and how their hands hold things. Writes for a woman (f) and a man
(m), who move the most like the recordings, one .npz file for each move with 60
moments a second, as `read_captures.py` does with 30, and actions.json with the
things that they use, their faces, when they hit and what others do.
"""

import hashlib
import json
import struct
import sys
import urllib.request
import zipfile
from pathlib import Path

import numpy as np

ACTIONS = json.loads(Path(__file__).with_name("actions.json").read_text())
KINDS = {5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
SIZES = {"SCALAR": 1, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def fetch(folder):
    pieces = ["Accion/Movimientos-accion.bin"]
    pieces += [f"Personajes/{who}/{who}_LOD0.glb" for who in ACTIONS["people"].values()]
    missing = [name for name in pieces if not (folder / name).exists()]
    if missing:
        whole = folder / "piezas.zip"
        urllib.request.urlretrieve(ACTIONS["pieces"], whole)
        with open(whole, "rb") as file:
            assert hashlib.file_digest(file, "sha256").hexdigest() == ACTIONS["sha256"], whole
        with zipfile.ZipFile(whole) as archive:
            for name in missing:
                (folder / name).parent.mkdir(parents=True, exist_ok=True)
                (folder / name).write_bytes(archive.read(name))
        whole.unlink()
    grips = folder / "Cuerpo/posturas.mjs"
    if not grips.exists():
        grips.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(ACTIONS["source"] + "Cuerpo/posturas.mjs", timeout=60) as answer:
            grips.write_bytes(answer.read())
    text = grips.read_text()
    return json.loads(text[text.index("export default") + 14 :].strip().rstrip(";"))


def matrices(q):
    q = np.asarray(q, float)
    x, y, z, w = np.moveaxis(q / np.linalg.norm(q, axis=-1, keepdims=True), -1, 0)
    rows = [
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ]
    return np.stack([np.stack(row, -1) for row in rows], -2)


class Person:
    """The skeleton and the skin of somebody."""

    def __init__(self, path):
        data = path.read_bytes()
        size = struct.unpack("<I", data[12:16])[0]
        self.model, self.bin = json.loads(data[20 : 20 + size]), data[28 + size :]
        model = self.model
        self.joints = model["skins"][0]["joints"]
        nodes = model["nodes"]
        above = {child: k for k, node in enumerate(nodes) for child in node.get("children", [])}
        number = {joint: k for k, joint in enumerate(self.joints)}
        self.above = [number.get(above.get(joint)) for joint in self.joints]
        self.names = [nodes[joint]["name"].removeprefix("Bip01 ") for joint in self.joints]
        self.bones = np.array([nodes[joint].get("translation", [0, 0, 0]) for joint in self.joints], float)
        # What is above the hips stays where it is.
        root = nodes[above[self.joints[0]]]
        assert not {"rotation", "translation", "scale", "matrix"} & set(root), root

    def values(self, index):
        accessor = self.model["accessors"][index]
        view = self.model["bufferViews"][accessor["bufferView"]]
        size = SIZES[accessor["type"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        kind = KINDS[accessor["componentType"]]
        out = np.frombuffer(self.bin, kind, accessor["count"] * size, start).reshape(-1, size)
        return out / 32767.0 if accessor.get("normalized") and kind == "<i2" else out

    def animation(self, name):
        """Turns of the bones against each other and places of the hips."""
        own = next(own for own in self.model["animations"] if own["name"] == name)
        number = {joint: k for k, joint in enumerate(self.joints)}
        read = {}
        for channel in own["channels"]:
            target = channel["target"]
            if target["node"] in number and target["path"] != "weights":
                values = self.values(own["samplers"][channel["sampler"]]["output"]).astype(float)
                read[number[target["node"]], target["path"]] = values
        count = max(map(len, read.values()))
        nodes = [self.model["nodes"][joint] for joint in self.joints]
        turns = [read.get((k, "rotation"), [node.get("rotation", [0, 0, 0, 1])]) for k, node in enumerate(nodes)]
        turns = [np.broadcast_to(np.asarray(own)[: 1 if len(own) != count else None], (count, 4)) for own in turns]
        return np.stack(turns, 1), np.broadcast_to(read[0, "translation"], (count, 3))

    def world(self, turns, hips):
        """Places and axes of the bones in space."""
        own = matrices(turns)
        places, axes = np.empty(own.shape[:2] + (3,)), np.empty_like(own)
        for k, above in enumerate(self.above):
            if above is None:
                places[:, k], axes[:, k] = hips, own[:, k]
            else:
                places[:, k] = places[:, above] + axes[:, above] @ self.bones[k]
                axes[:, k] = axes[:, above] @ own[:, k]
        return places, axes

    def lowest(self, places, axes):
        """Height of the lowest point of the body without forearms, hands and
        the lower half of the shins, in every moment."""
        inverse = self.values(self.model["skins"][0]["inverseBindMatrices"]).reshape(-1, 4, 4).astype(float)
        apart = [f"{side} {part}" for side in "RL" for part in ["Forearm", "Hand", "Foot", "Toe0"]]
        apart = [k for k, name in enumerate(self.names) if name in apart or "Finger" in name or "Drape" in name]
        shins = [self.names.index(f"{side} Calf") for side in "RL"]
        out = np.full(len(places), np.inf)
        for mesh in self.model["meshes"]:
            for part in mesh["primitives"]:
                attributes = part["attributes"]
                if "JOINTS_0" not in attributes or self.model["materials"][part["material"]]["name"] in ("Pelo", "Nacimiento"):
                    continue
                points = self.values(attributes["POSITION"]).astype(float)
                joints, shares = self.values(attributes["JOINTS_0"]), self.values(attributes["WEIGHTS_0"]).astype(float)
                first = np.take_along_axis(joints, shares.argmax(1)[:, None], 1)[:, 0]
                own = ~np.isin(first, apart)
                for shin in shins:
                    local = np.c_[points, np.ones(len(points))] @ inverse[shin]
                    own &= ~((first == shin) & (local[:, 0] > 0.15))
                points, joints, shares = points[own][::3], joints[own][::3], shares[own][::3]
                if not len(points):
                    continue
                whole = np.c_[points, np.ones(len(points))]
                height = np.zeros((len(places), len(points)))
                for k in range(4):
                    # Matrices are written by columns.
                    local = np.einsum("nj,njk->nk", whole, inverse[joints[:, k]])[:, :3]
                    own = np.einsum("tnj,nj->tn", axes[:, joints[:, k], 1], local) + places[:, joints[:, k], 1]
                    height += own * shares[:, k]
                out = np.minimum(out, height.min(1))
        return out


def main(folder):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    grips = fetch(folder)
    data = (folder / "Accion/Movimientos-accion.bin").read_bytes()
    size = struct.unpack("<I", data[4:8])[0]
    assert data[:4] == b"ACC1"
    table, data = json.loads(data[8 : 8 + size])["personas"], data[8 + size :]
    keys = {name: key for key, name in ACTIONS["clips"].items()}
    out = {"clips": {}, "grips": {}, "hands": {}}
    for sex, who in ACTIONS["people"].items():
        person = Person(folder / f"Personajes/{who}/{who}_LOD0.glb")
        still = person.world(*person.animation("reposo"))
        np.savez_compressed(folder / f"{sex}_straight.npz", names=person.names, places=still[0], turns=still[1])
        out["grips"][sex] = {
            name: {side: own[side] for side in sides} for name, (old, sides) in ACTIONS["grips"].items() for own in [grips[who][old]]
        }
        for key, name in ACTIONS["clips"].items():
            clip = table[who][name]
            count, at = clip["n"], clip["inicio"]
            hips = np.frombuffer(data, "<f4", 3 * count, at).reshape(-1, 3).astype(float)
            at += 12 * count
            turns = np.zeros((count, len(person.joints), 4))
            turns[..., 3] = 1
            for k in range(52):
                moments = 1 if k in clip["constantes"] else count
                turns[:, k] = np.frombuffer(data, "<i2", 4 * moments, at).reshape(-1, 4) / 32767
                at += 8 * moments
            places, axes = person.world(turns, hips)
            np.savez_compressed(
                folder / f"{sex}_{key}.npz", names=person.names, places=np.float32(places), turns=np.float32(axes)
            )
            stands = [
                [own["desde"], own["hasta"], "RL".index(person.names[own["hueso"]][0])]
                for own in clip["contactos"]
                if own["objeto"] == "suelo" and person.names[own["hueso"]].endswith("Foot")
            ]
            holds = [
                [own["desde"], own["hasta"], "RL".index(person.names[own["hueso"]][0])]
                for own in clip["contactos"]
                if person.names[own["hueso"]].endswith("Hand")
            ]
            others = [
                {"move": keys[own["nombre"]], "x": own["x"], "z": own["z"], "turn": own["giro"], "later": own["desfase"]}
                for own in clip["pareja"]
                if own["con"] in ACTIONS["people"].values()
            ]
            out["clips"].setdefault(key, {})[sex] = {
                "low": person.lowest(places, axes).round(4).tolist(),
                "stands": stands,
                "holds": holds,
                "faces": clip["caras"],
                "hits": [own["instante"] for own in clip["impactos"]],
                "others": others[:1],
                "props": [
                    {
                        "prop": ACTIONS["props"][own["nombre"]],
                        "bone": None if own["hueso"] is None else person.names[own["hueso"]],
                        "first": own["primero"],
                        "last": own["ultimo"],
                        "keys": own.get("claves") or [own["posicion"] + own["giro"]],
                        "rings": own.get("aros"),
                    }
                    for own in clip["objetos"]
                ],
            }
            print(sex, key, count, "lowest", round(min(out["clips"][key][sex]["low"]), 3), flush=True)
    (folder / "actions.json").write_text(json.dumps(out))


main(*sys.argv[1:])
