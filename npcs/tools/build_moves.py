"""Extract the named movements of the face of Google's GNM Head v4.0 (Apache-2.0).

    uv run --with numpy tools/build_moves.py <gnm_openxr_head.npz>

The file is v4_0/gnm_openxr_head.npz of https://huggingface.co/google/gnm-v4,
revision 8d61589a. It has the mesh of the head of this project, and one shape for
each parameter of the OpenXR extension XR_ANDROID_face_tracking: closed eyes, a
dropped jaw, the corners of the mouth pulled up and so on.

Output, little endian: "SFMOVE01", the number of vertices and of movements (u32),
and per movement its name (24 bytes, zeros at the end), a scale (f32), the number
of vertices that move (u32), their numbers (u16) and then x, y, z (i16) of each of
them: meters = value * scale. Both lists take a multiple of four bytes.
"""

import hashlib
import struct
import sys
from pathlib import Path

import numpy as np

OUTPUT = Path(__file__).resolve().parents[1] / "crates/face-core/data/gnm-moves.bin"
SHA256 = "92b12b276fa9612c529ff58ff68847691ba31ec3551f498f8f7e32a5dc544229"
# Shorter ways (m) than this stay out.
LEAST = 0.00002


def padded(array):
    data = array.tobytes()
    return data + bytes(-len(data) % 4)


def main(path):
    path = Path(path)
    assert hashlib.sha256(path.read_bytes()).hexdigest() == SHA256, "not the expected GNM Head v4.0"
    model = np.load(path, allow_pickle=False)
    names, shapes = model["expression_names"], model["expression_basis"].astype(float)
    output = b"SFMOVE01" + struct.pack("<II", shapes.shape[1], len(names))
    for name, shape in zip(names, shapes):
        far = np.linalg.norm(shape, axis=1)
        moved = np.where(far > LEAST)[0]
        scale = np.float32(np.abs(shape).max() / 32767)
        steps = np.round(shape[moved] / scale).clip(-32767, 32767).astype("<i2")
        output += str(name).encode().ljust(24, b"\0") + struct.pack("<fI", scale, len(moved))
        output += padded(moved.astype("<u2")) + padded(steps)
        print(f"{name}: {len(moved)} vertices, up to {far.max() * 1000:.1f} mm")
    OUTPUT.write_bytes(output)
    print(f"{len(output) / 1e6:.2f} MB")


if __name__ == "__main__":
    main(*sys.argv[1:])
