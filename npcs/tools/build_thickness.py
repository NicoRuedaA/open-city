"""How thick the head is under each point of its skin.

    uv run --with numpy python tools/build_thickness.py

Sends rays into the average head and keeps the distance to the other side, one
byte per vertex: 0 to 30 mm. Ears and the wings of the nose let light through.
Writes crates/face-core/data/gnm-thickness.bin, derived from the GNM head.
"""

import json
import struct
from pathlib import Path

import numpy as np

DATA = Path(__file__).resolve().parents[1] / "crates/face-core/data"
LIMIT = 0.03


def read_glb(path):
    raw = path.read_bytes()
    size = struct.unpack_from("<I", raw, 12)[0]
    head = json.loads(raw[20 : 20 + size])
    body = raw[20 + size + 8 :]

    def accessor(index):
        item = head["accessors"][index]
        view = head["bufferViews"][item["bufferView"]]
        kind = {5126: np.float32, 5125: np.uint32, 5123: np.uint16, 5121: np.uint8}[item["componentType"]]
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[item["type"]]
        start = view.get("byteOffset", 0) + item.get("byteOffset", 0)
        assert view.get("byteStride", 0) in (0, width * kind().nbytes)
        return np.frombuffer(body, kind, item["count"] * width, start).reshape(-1, width)

    return head, accessor


def hits(origins, rays, corners):
    """Distance along each ray to the first triangle it leaves the head by."""
    first, edge1, edge2 = corners[:, 0], corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]
    result = np.full(len(origins), LIMIT)
    for at in range(0, len(origins), 128):
        origin, ray = origins[at : at + 128, None], rays[at : at + 128, None]
        # Only triangles near the start of these rays.
        p = np.cross(ray, edge2[None])
        determinant = (edge1[None] * p).sum(-1)
        with np.errstate(divide="ignore", invalid="ignore"):
            inverse = 1 / determinant
            offset = origin - first[None]
            u = (offset * p).sum(-1) * inverse
            q = np.cross(offset, edge1[None])
            v = (ray * q).sum(-1) * inverse
            t = (edge2[None] * q).sum(-1) * inverse
        ok = (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 4e-4)
        result[at : at + 128] = np.minimum(result[at : at + 128], np.where(ok, t, LIMIT).min(1))
    return result


def main():
    head, accessor = read_glb(DATA / "gnm-official-head-render.glb")
    primitives = head["meshes"][0]["primitives"]
    total = sum(head["accessors"][p["attributes"]["POSITION"]]["count"] for p in primitives)
    assert primitives[0]["extras"]["componentName"] == "skin"
    points = accessor(primitives[0]["attributes"]["POSITION"]).astype(np.float64)
    faces = accessor(primitives[0]["indices"]).reshape(-1, 3).astype(int)
    # Vertices along texture seams share a place.
    places, own = np.unique(points.round(7), axis=0, return_inverse=True)
    own = own.ravel()
    faces = own[faces]
    corners = places[faces]
    normals = np.zeros_like(places)
    flat = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    for k in range(3):
        np.add.at(normals, faces[:, k], flat)
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)
    # The mean of a few rays, the thin ways counting the most.
    side = np.cross(normals, np.where(abs(normals[:, 1:2]) < 0.9, [[0.0, 1.0, 0.0]], [[1.0, 0.0, 0.0]]))
    side /= np.linalg.norm(side, axis=1, keepdims=True)
    other = np.cross(normals, side)
    inverse = np.zeros(len(places))
    # Only where it matters: the front and the ears.
    ways = [(0.0, 0.0)] + [(0.5 * np.cos(a), 0.5 * np.sin(a)) for a in np.arange(4) * np.pi / 2 + 0.4]
    for x, y in ways:
        ray = -normals + x * side + y * other
        ray /= np.linalg.norm(ray, axis=1, keepdims=True)
        inverse += 1 / hits(places - normals * 1e-5, ray, corners)
    thick = len(ways) / inverse
    # Neighbors share some of it: no spots of single vertices.
    for _ in range(2):
        total_, count = thick.copy(), np.ones(len(places))
        for a, b in ((0, 1), (1, 2), (2, 0)):
            np.add.at(total_, faces[:, a], thick[faces[:, b]])
            np.add.at(count, faces[:, a], 1)
        thick = total_ / count
    data = np.full(total, 255, np.uint8)
    data[: len(points)] = np.clip(np.round(thick[own] / LIMIT * 255), 0, 255)
    (DATA / "gnm-thickness.bin").write_bytes(data.tobytes())
    for name, box in {
        "ear": abs(points[:, 0]) > 0.078,
        "nose tip": (abs(points[:, 0]) < 0.004) & (points[:, 2] > points[:, 2].max() - 0.006),
        "forehead": (points[:, 1] > 0.33) & (points[:, 2] > 0.09),
    }.items():
        print(name, box.sum(), "vertices, mm:", np.percentile(thick[own][box] * 1000, [5, 50, 95]).round(1))


if __name__ == "__main__":
    main()
