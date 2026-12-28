"""Extract the rest of the head shapes of Google's GNM Head v3.0 (Apache-2.0).

    uv run --with numpy python tools/build_identities.py <gnm_head.npz>

The file is gnm/shape/data/versions/v3_0/gnm_head.npz of
https://github.com/google/GNM, revision 8ea2906a. The generator already holds
the first shapes; this writes the ones after them, up to all that belong to
the head.

Output, little endian: the number of vertices and of shapes (u32), a scale
(f32) per shape, and per shape x, y, z (i8) of every vertex: meters = value *
scale.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np

DATA = Path(__file__).resolve().parents[1] / "crates/face-core/data"


def main(path):
    basis = np.load(path, allow_pickle=False)["vertex_identity_basis"].astype(float)
    sizes = json.loads((DATA / "gnm-player-generator.json").read_text())["dimensions"]
    first, count, vertices = sizes["identityPriorCount"], sizes["headIdentityCount"], sizes["sourceVertexCount"]

    # The shapes that the generator has must be the first ones of the file.
    payload = (DATA / "gnm-player-generator.bin").read_bytes()
    header = struct.unpack("<13I", payload[8:60])
    scales = np.frombuffer(payload, "<f4", first, header[7])
    known = np.frombuffer(payload, "<i2", first * vertices * 3, header[8]).reshape(first, -1, 3) * scales[:, None, None]
    difference = np.abs(known - basis[:first]).max() * 1000
    print(f"known shapes differ by up to {difference:.5f} mm")
    assert difference < 0.001

    more = basis[first:count]
    scales = (np.abs(more).max((1, 2)) / 127).astype("<f4")
    values = np.round(more / scales[:, None, None]).clip(-127, 127).astype("i1")
    error = (values * scales[:, None, None].astype(float) - more) * 1000
    size = np.linalg.norm(more, axis=2).max(1) * 1000
    print(f"{len(more)} shapes move up to {size.max():.2f} mm; rounding adds {np.sqrt((error**2).sum((0, 2))).max():.4f} mm on a typical face")
    output = struct.pack("<II", vertices, len(more)) + scales.tobytes() + values.tobytes()
    (DATA / "gnm-identities.bin").write_bytes(output)
    print(f"{len(output) / 1e6:.1f} MB")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
