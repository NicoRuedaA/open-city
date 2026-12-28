"""Turn MakeHuman's modelled eyebrows into hairs that grow on any face.

    uv run --with numpy tools/build_brows.py <folder of the unpacked eyebrows01_cc0.zip>

The eyebrows are by Mindfront and CC0:
https://static.makehumancommunity.org/assets/assetpacks/eyebrows01.html

Every hair of the models is a thin tube of three-cornered rings, from the root,
about 1 mm inside the head, to the tip. The output keeps the middle of the
rings relative to the eyebrow: where the root is along it (0 to 1) and across it
(mm from the average eyebrow), and how far (mm) every point is from the root
along, across and off the skin.

Layout, little endian: number of eyebrows (u32); for each one the number of
hairs (u32) and a map of its density (MAP bytes, rows across); for each hair
its side (u8: 0 right, 1 left), root along (i16, 1/10000), root across (i16,
1/1000 mm) and POINTS times along, across and off the skin (i16, 1/1000 mm).
The hairs come in random order, so that the first ones stand for them all.
"""

import struct
import sys
from pathlib import Path

import numpy as np

OUTPUT = Path(__file__).parent.parent / "crates/face-core/data/brows.bin"
POINTS = 4  # after the root
MAP = (16, 32)  # across, along
ALONG, ACROSS = (-0.25, 1.35), (-9.0, 9.0)
MILLIMETERS = 100.0  # MakeHuman counts in decimeters


def hairs(path):
    """Middle of the rings of every hair."""
    points, parent = [], []

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for line in path.read_text().splitlines():
        if line.startswith("v "):
            points.append([float(value) for value in line.split()[1:4]])
            parent.append(len(parent))
        elif line.startswith("f "):
            corners = [int(corner.split("/")[0]) - 1 for corner in line.split()[1:]]
            for corner in corners[1:]:
                parent[find(corner)] = find(corners[0])
    points = np.array(points) * MILLIMETERS
    groups = {}
    for vertex in range(len(points)):
        groups.setdefault(find(vertex), []).append(vertex)
    return [points[group].reshape(-1, 3, 3).mean(1) for group in groups.values() if len(group) % 3 == 0]


def resample(line, count):
    lengths = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    at = np.linspace(0, lengths[-1], count)
    return np.stack([np.interp(at, lengths, line[:, k]) for k in range(3)], 1)


def main():
    models = [hairs(path) for path in sorted(Path(sys.argv[1]).rglob("mind_eyebrows_*.obj"))]
    assert len(models) == 14, len(models)
    # Both sides on the left one.
    sides = [[(line[0, 0] > 0, line * [np.sign(line[0, 0]), 1, 1]) for line in model] for model in models]
    roots = np.array([line[0] for model in sides for _, line in model])

    # The skin around the roots: depth by place.
    def terms(x, y):
        x, y = (x - 40) / 25, (y - 745) / 10
        return np.stack([x**i * y**j for i in range(6) for j in range(4) if i + j < 6], -1)

    skin = np.linalg.lstsq(terms(roots[:, 0], roots[:, 1]), roots[:, 2], rcond=None)[0]
    depth = lambda x, y: terms(x, y) @ skin
    print("skin fits the roots to", np.abs(depth(roots[:, 0], roots[:, 1]) - roots[:, 2]).mean().round(3), "mm")

    def normal(x, y):
        step = 0.05
        slope_x = (depth(x + step, y) - depth(x - step, y)) / (2 * step)
        slope_y = (depth(x, y + step) - depth(x, y - step)) / (2 * step)
        n = np.stack([-slope_x, -slope_y, np.ones_like(slope_x)], -1)
        return n / np.linalg.norm(n, axis=-1, keepdims=True)

    # The average eyebrow: middle height by distance from the nose, and the
    # length of its line over the skin.
    inner, outer = np.median([np.percentile([line[0, 0] for _, line in model], (1.5, 98.5)) for model in sides], 0)
    x = np.linspace(inner - 14, outer + 14, 400)
    middle = []
    for model in sides:
        own = np.array([line[0] for _, line in model])
        order = np.linspace(*np.percentile(own[:, 0], (2, 98)), 24)
        heights = [np.median(own[np.abs(own[:, 0] - at) < 3, 1]) for at in order]
        middle.append(np.polyval(np.polyfit(order, heights, 4), np.clip(x, order[0], order[-1])))
    middle = np.mean(middle, 0)
    line = np.stack([x, middle, depth(np.clip(x, inner - 4, outer + 4), middle)], 1)
    walked = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    start, end = np.interp([inner, outer], x, walked)
    print("average eyebrow:", (end - start).round(1), "mm long, from", inner.round(1), "to", outer.round(1))
    along = lambda at: np.interp(at, x, walked) - start

    random = np.random.default_rng(7)
    output = [struct.pack("<I", len(sides))]
    for index, model in enumerate(sides):
        rows, density = [], np.zeros(MAP)
        for left, path in model:
            path = resample(path, 25)
            n = normal(path[:, 0], path[:, 1])
            height = (path[:, 2] - depth(path[:, 0], path[:, 1])) * n[:, 2] - 1.0  # roots are 1 mm deep
            out = np.argmax(height > 0) if (height > 0).any() else 0
            path, height = path[out:], np.maximum(height[out:], 0)
            if len(path) < 6:
                continue
            place = np.stack([along(path[:, 0]), path[:, 1] - np.interp(path[:, 0], x, middle), height], 1)
            place = resample(place, POINTS + 1)
            t, d = place[0, 0] / (end - start), place[0, 1]
            if not (ALONG[0] < t < ALONG[1] and ACROSS[0] < d < ACROSS[1]):
                continue
            moved = (place[1:] - place[0]) * [1, 1, 1]
            moved[:, 2] = place[1:, 2]
            rows.append((left, t, d, moved))
            for at in place:
                row = (at[1] - ACROSS[0]) / (ACROSS[1] - ACROSS[0]) * MAP[0] - 0.5
                column = (at[0] / (end - start) - ALONG[0]) / (ALONG[1] - ALONG[0]) * MAP[1] - 0.5
                r, c = np.meshgrid(np.arange(MAP[0]), np.arange(MAP[1]), indexing="ij")
                density += np.exp(-((r - row) ** 2 + (c - column) ** 2) / 1.2)
        density = np.clip(density / np.percentile(density[density > density.max() * 0.2], 70), 0, 1)
        output.append(struct.pack("<I", len(rows)) + (density * 255).astype(np.uint8).tobytes())
        lengths = [np.linalg.norm(np.diff(np.vstack([[0, 0, 0], m]), axis=0), axis=1).sum() for *_, m in rows]
        print(index + 1, len(rows), "hairs,", np.mean(lengths).round(1), "mm long,", np.max([m[:, 2].max() for *_, m in rows]).round(2), "mm high")
        for row in random.permutation(len(rows)):
            left, t, d, moved = rows[row]
            output.append(struct.pack("<Bhh", int(left), round(t * 10000), round(d * 1000)))
            output.append(np.round(moved * 1000).clip(-32767, 32767).astype("<i2").tobytes())
    OUTPUT.write_bytes(b"".join(output))
    print(OUTPUT.name, OUTPUT.stat().st_size, "bytes")


main()
