"""Saca de Microsoft Rocketbox (MIT) las animaciones de correr y agacharse, que
no están en los modelos ya convertidos, y las deja en animaciones.json. Solo hay
que lanzarlo si se quieren cambiar:

    blender -b -P npcs/fabrica/animaciones.py

Cada animación guarda el giro de cada hueso respecto al hueso del que cuelga y el
sitio de la pelvis, en metros, sin el avance: de mover a la gente se encarga el
juego. Ese avance queda en "speed" (m/s).
"""

import json
import re
import struct
import tempfile
import urllib.request
from pathlib import Path

import bpy
import numpy as np

COMMIT = "0943055db6ec570bcef9f2c8b41c9e5467c808f9"
SOURCE = (
    "https://raw.githubusercontent.com/microsoft/Microsoft-Rocketbox/"
    f"{COMMIT}/Assets/Animations/all_animations_max_"
)
# Nombre en el juego, archivo de origen y cada cuántos fotogramas se guarda uno.
CLIPS = [("run", "motextr_xy/{}_run_neutral", 1), ("crouch", "motextr_static/{}_crouch_idle", 5)]
# El protagonista corre a 5 m/s: el trote de los demás, acelerado, daba pasitos.
FAST = ("run_fast", "motextr_xy/{}_run_fast_01", 1)
BONE = re.compile(r"Bip01 (Pelvis|Spine\d?|Neck|Head|[RL] (Thigh|Calf|Foot|Toe0|Clavicle|UpperArm|Forearm|Hand|Finger\d[12]?))")


def convert(url, folder):
    """Baja un FBX y lo devuelve como GLB: el JSON y los datos."""
    source, target = folder / "clip.fbx", folder / "clip.glb"
    with urllib.request.urlopen(url, timeout=60) as answer:
        source.write_bytes(answer.read())
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(source))
    bpy.ops.export_scene.gltf(
        filepath=str(target), export_format="GLB", export_optimize_animation_size=False
    )
    data = target.read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    return json.loads(data[20 : 20 + size]), data[28 + size :]


def times_quat(a, b):
    ax, ay, az, aw = a.T
    bx, by, bz, bw = b.T
    return np.stack([
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ], axis=1)


def turned(q, v):
    side = 2.0 * np.cross(q[:, :3], v)
    return v + q[:, 3:] * side + np.cross(q[:, :3], side)


def read(url, every, folder):
    gltf, data = convert(url, folder)

    def numbers(index):
        accessor = gltf["accessors"][index]
        assert accessor["componentType"] == 5126
        view = gltf["bufferViews"][accessor["bufferView"]]
        width = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[accessor["type"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        return np.frombuffer(data, "<f4", accessor["count"] * width, start).astype(float).reshape(-1, width)

    nodes = gltf["nodes"]
    parents = {child: k for k, node in enumerate(nodes) for child in node.get("children", [])}
    clip = max(gltf["animations"], key=lambda clip: len(clip["channels"]))
    times = numbers(clip["samplers"][0]["input"])[:, 0]
    moves = {}
    for channel in clip["channels"]:
        sampler = clip["samplers"][channel["sampler"]]
        assert len(numbers(sampler["input"])) == len(times)
        moves[channel["target"]["node"], channel["target"]["path"]] = numbers(sampler["output"])
    usual = {"rotation": [0, 0, 0, 1], "translation": [0, 0, 0], "scale": [1, 1, 1]}

    def own(k, path):
        still = np.tile(np.array(nodes[k].get(path, usual[path]), float), (len(times), 1))
        return moves.get((k, path), still)

    def world(k):
        """Giro, sitio y escala de un nodo en cada momento."""
        turn, place, scale = (own(k, path) for path in usual)
        if k not in parents:
            return turn, place, scale
        above, at, size = world(parents[k])
        return times_quat(above, turn), at + turned(above, size * place), size * scale

    frames = list(range(0, len(times) - 1, every)) + [len(times) - 1]
    names = {node.get("name"): k for k, node in enumerate(nodes)}
    _, pelvis, _ = world(names["Bip01 Pelvis"])
    span = times - times[0]
    gone = pelvis[-1] - pelvis[0]
    pelvis = pelvis - np.outer(span / span[-1], gone * [1, 0, 1])
    turns = {}
    for name, k in names.items():
        if name and BONE.fullmatch(name):
            turn = world(k)[0] if name == "Bip01 Pelvis" else own(k, "rotation")
            turn = turn / np.linalg.norm(turn, axis=1, keepdims=True)
            # El último momento es otra vez el primero.
            turn[-1] = turn[0]
            turns[name] = turn[frames].round(5).tolist()
    pelvis[-1] = pelvis[0]
    return {
        "speed": round(float(np.hypot(gone[0], gone[2]) / span[-1]), 3),
        "times": span[frames].round(4).tolist(),
        "pelvis": pelvis[frames].round(5).tolist(),
        "turns": turns,
    }


def evened(clip):
    """Con el mismo empuje en los dos pasos: en la carrera rápida la cadera daba
    un tirón de 18 cm una vez por zancada, y el juego avanza siempre igual."""
    times, pelvis = np.array(clip["times"]), np.array(clip["pelvis"])
    other = np.interp((times + times[-1] / 2) % times[-1], times, pelvis[:, 2])
    pelvis[:, 2] = (pelvis[:, 2] + other) / 2
    return clip | {"pelvis": pelvis.round(5).tolist()}


made = {}
with tempfile.TemporaryDirectory() as folder:
    for sex in ["female", "male"]:
        made[sex] = {
            name: read(SOURCE + path.format(sex[0]) + ".max.fbx", every, Path(folder))
            for name, path, every in CLIPS + [FAST] * (sex == "male")
        }
made["male"][FAST[0]] = evened(made["male"][FAST[0]])
out = Path(__file__).with_name("animaciones.json")
out.write_text(json.dumps(made, separators=(",", ":")) + "\n")
for sex, clips in made.items():
    for name, clip in clips.items():
        print(f"{sex} {name}: {clip['speed']} m/s, {clip['times'][-1]} s, {len(clip['times'])} momentos, {len(clip['turns'])} huesos")
