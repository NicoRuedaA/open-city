"""Extract more expressions of Google's GNM Head v3.0 (Apache-2.0).

    python tools/build_expressions.py <gnm-official-head.glb> <expression_decoder_model.h5>

The first file is the full head of the original project (tools/gnm/work); the
second one is gnm/shape/data/semantic_sampler/expression_decoder_model.h5 of
https://github.com/google/GNM, revision 8ea2906a. Needs numpy and h5py.

Output, little endian: the number of vertices (u32), and per expression a
scale (f32) and x, y, z (i16) of every vertex: meters = value * scale.
"""

import json
import struct
import sys
from pathlib import Path

import h5py
import numpy as np

OUTPUT = Path(__file__).resolve().parents[1] / "crates/face-core/data/gnm-expressions.bin"
CLASS_COUNT = 20
LATENT = 64
# Position of the official classes in the decoder. Must match `PRESETS` in model.rs.
CLASSES = {"smile": 10, "corners down": 11, "snarl": 18}


def decode(path, label):
    value = np.zeros(LATENT + CLASS_COUNT)
    value[LATENT + label] = 1.0
    with h5py.File(path) as file:
        weights = file["model_weights"]
        names = sorted((n for n in weights if n.startswith("dense")), key=lambda n: int(n.split("_")[1]))
        for name in names:
            layer = weights[name][name]
            value = value @ np.array(layer["kernel:0"], float) + np.array(layer["bias:0"], float)
            if name != names[-1]:
                value = np.maximum(value, 0.0)
    return value


def basis(path):
    with open(path, "rb") as file:
        header = file.read(20)
        document = json.loads(file.read(struct.unpack("<I", header[12:16])[0]))
        start = file.tell() + 8
        info = document["extras"]["sportsFaceGnmOfficial"]["basis"]["expression"]
        accessor = document["accessors"][info["accessor"]]
        view = document["bufferViews"][accessor["bufferView"]]
        file.seek(start + view.get("byteOffset", 0) + accessor.get("byteOffset", 0))
        values = np.frombuffer(file.read(view["byteLength"]), "<f4")
    return values.reshape(info["count"], -1, 3)


def main(head, decoder):
    vectors = basis(head)
    output = struct.pack("<I", vectors.shape[1])
    for name, label in CLASSES.items():
        moved = np.einsum("e,evc->vc", decode(decoder, label), vectors.astype(float))
        scale = np.float32(np.abs(moved).max() / 32767)
        output += struct.pack("<f", scale) + np.round(moved / scale).clip(-32767, 32767).astype("<i2").tobytes()
        print(name, f"{np.linalg.norm(moved, axis=1).max() * 1000:.1f} mm")
    OUTPUT.write_bytes(output)


if __name__ == "__main__":
    main(*sys.argv[1:3])
