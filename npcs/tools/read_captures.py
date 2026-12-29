"""Read the motion captures of Microsoft Rocketbox (MIT) for `build_captures.py`.

    blender -b --factory-startup --python-exit-code 1 -P tools/read_captures.py \
        -- <folder> [<part>/<parts>]

Downloads the recordings of captures.json that the folder lacks, for a woman (f)
and a man (m), and writes next to each one a .npz file with 30 moments a second:
where the bones are (m) and how they are turned, with x to the left of the
person, y up and z ahead. Several parts can run at once.

The way to read these files comes from tools/npcs/animaciones.py of Open City by
Nico Rueda, and from the changes made to it in Taller/fabrica/capturas.py of
personas-3d by Cdevida, both GPL-2.0.
"""

import json
import re
import sys
import urllib.request
from pathlib import Path

import bpy
import numpy as np

CAPTURES = json.loads(Path(__file__).with_name("captures.json").read_text())
BONE = re.compile(
    r"Bip01 (Pelvis|Spine\d?|Neck|Head|MJaw|REye|[RL] (Thigh|Calf|Foot|Toe0|Clavicle|UpperArm|Forearm|Hand|Finger\d[12]?))"
)
# Blender has z up and people looking along -y.
AXES = np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], float)


def file_of(folder, sex, path):
    return folder / f"{sex}_{path.split('/')[1]}.fbx"


def fetch(sex, path, target):
    if target.exists():
        return
    kind, name = path.split("/")
    url = f"{CAPTURES['source']}{kind}/{sex}_{name}.max.fbx"
    with urllib.request.urlopen(url, timeout=60) as answer:
        target.write_bytes(answer.read())


def read(source, target):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(source))
    scene = bpy.context.scene
    assert scene.render.fps == 30, source
    skeleton = bpy.data.objects["Bip01"]
    bones = [bone for bone in skeleton.pose.bones if BONE.fullmatch(bone.name)]
    first, last = map(int, skeleton.animation_data.action.frame_range)
    places, turns = [], []
    for frame in range(first, last + 1):
        scene.frame_set(frame)
        world = np.array(skeleton.matrix_world)
        own = np.array([world @ np.array(bone.matrix) for bone in bones])
        places.append(own[:, :3, 3] @ AXES.T)
        axes = own[:, :3, :3]
        turns.append(AXES @ (axes / np.linalg.norm(axes, axis=1, keepdims=True)))
    names = [bone.name.removeprefix("Bip01 ") for bone in bones]
    np.savez_compressed(target, names=names, places=np.float32(places), turns=np.float32(turns))
    print("read", source.name, len(places), "moments", len(names), "bones", flush=True)


def main(folder, part="0/1"):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    part, parts = map(int, part.split("/"))
    clips = [("", CAPTURES["straight"]), *CAPTURES["clips"].items()]
    takes = [
        (sex, path)
        for key, path in clips
        for sex in ("m" if key in CAPTURES["only_of_men"] else "fm")
    ]
    for sex, path in takes[part::parts]:
        source = file_of(folder, sex, path)
        target = source.with_suffix(".npz")
        if not target.exists():
            fetch(sex, path, source)
            read(source, target)


main(*sys.argv[sys.argv.index("--") + 1 :])
