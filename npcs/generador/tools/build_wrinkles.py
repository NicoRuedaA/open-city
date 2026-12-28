"""Folds of the skin where the muscles of the face press it together.

    uv run --with numpy --with scipy --with pillow python tools/build_wrinkles.py [preview.png]

Draws them on the average head, from the way they run in anatomy, and moves
them to the texture layout of the head. Own work, no scans or photographs.
Writes crates/face-render/data/wrinkles.png, heights with valleys below 128.
Upper half: red the forehead, green between the brows, blue next to the eyes,
alpha from the nose around the mouth and on the cheeks. Lower half, what only
the years bring: red the upright lines around the lips, green the cheeks, blue
the thin skin around the eyes, alpha the finer lines of the forehead and those
from the corners of the mouth down.
"""

import json
import sys
from pathlib import Path

import numpy as np
from build_thickness import DATA, read_glb
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates

SIDE = 1024
REGION = (0.25, 0.33, 0.5)  # must match SCAN_REGION in mesh.frag
OUTPUT = DATA.parents[1] / "face-render/data/wrinkles.png"


def places():
    """Point of the average head (mm) under each pixel, and which have one."""
    head, accessor = read_glb(DATA / "gnm-official-head-render.glb")
    skin = head["meshes"][0]["primitives"][0]
    points = accessor(skin["attributes"]["POSITION"]).astype(float) * 1000
    uvs = accessor(skin["attributes"]["TEXCOORD_0"]).astype(float)
    faces = accessor(skin["indices"]).reshape(-1, 3).astype(int)
    sources = accessor(skin["extras"]["sourceVertexIndicesAccessor"]).ravel()
    at = (uvs - REGION[:2]) / REGION[2] * SIDE - 0.5
    picture, found = np.zeros((SIDE, SIDE, 3)), np.zeros((SIDE, SIDE), bool)
    for face in faces:
        a, b, c = at[face]
        low = np.maximum(np.floor(np.minimum(np.minimum(a, b), c)), 0).astype(int)
        high = np.minimum(np.ceil(np.maximum(np.maximum(a, b), c)), SIDE - 1).astype(int)
        # The lining of mouth and eyes lies in other parts of the layout.
        if (high < low).any() or points[face][:, 2].mean() < 40:
            continue
        x, y = np.meshgrid(np.arange(low[0], high[0] + 1), np.arange(low[1], high[1] + 1))
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(area) < 1e-9:
            continue
        v = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area
        w = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
        ok = (v >= -0.02) & (w >= -0.02) & (v + w <= 1.02)
        place = points[face[0]] + v[..., None] * (points[face[1]] - points[face[0]]) + w[..., None] * (points[face[2]] - points[face[0]])
        picture[y[ok], x[ok]] = place[ok]
        found[y[ok], x[ok]] = True
    template = {}
    for vertex, source in enumerate(sources):
        template.setdefault(int(source), points[vertex])
    metadata = json.loads((DATA / "gnm-player-generator.json").read_text())
    rows = metadata["landmarks"]["definitions"]
    marks = [sum(template[row[k]] * row[k + 1] for k in (0, 2, 4)) if all(row[k] in template for k in (0, 2, 4)) else None for row in rows]
    return picture, found, marks


def noise(shape_seed, at, scale):
    """Smooth random numbers around 0 (deviation about 1) at places (mm)."""
    grid = np.random.default_rng(shape_seed).normal(size=(64, 64))
    grid = gaussian_filter(grid, 0.7, mode="wrap")
    grid /= grid.std()
    return map_coordinates(grid, [np.asarray(v) / scale + 20 for v in at], order=3, mode="wrap")


def fold(distance, width, ridge):
    """A sharp valley with the skin bulging on both sides of it."""
    valley = np.exp(-np.abs(distance / width) ** 1.5)
    bulge = np.exp(-((np.abs(distance) - 2.4 * ridge) / ridge) ** 2)
    return -valley + 0.32 * bulge


def step(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def path(points, x, y):
    """Distance (signed) to a smooth line through points, and place along it."""
    points = np.array(points, float)
    t = np.linspace(0, 1, len(points))
    fine = np.linspace(0, 1, 60)
    degree = min(len(points) - 1, 3)
    line = np.stack([np.polyval(np.polyfit(t, points[:, k], degree), fine) for k in (0, 1)], -1)
    best, side, along = np.full(x.shape, 1e9), np.ones(x.shape), np.zeros(x.shape)
    for k in range(len(line) - 1):
        a, d = line[k], line[k + 1] - line[k]
        s = np.clip(((x - a[0]) * d[0] + (y - a[1]) * d[1]) / (d @ d), 0, 1)
        gap = np.hypot(x - a[0] - s * d[0], y - a[1] - s * d[1])
        closer = gap < best
        best[closer] = gap[closer]
        side[closer] = np.sign((x - a[0]) * d[1] - (y - a[1]) * d[0])[closer]
        along[closer] = (fine[k] + s * (fine[1] - fine[0]))[closer]
    return best * side, along


def expressions(picture, marks):
    x, y, _ = np.moveaxis(picture, -1, 0)
    channels = [np.zeros((SIDE, SIDE)) for _ in range(4)]
    brow = np.mean([marks[k] for k in (19, 24)], 0)
    root = np.mean([marks[k] for k in (21, 22)], 0)

    # Forehead: lines that follow the pull of its muscle, dipping in the
    # middle, none of them whole.
    for k, (height, strength) in enumerate([(9.5, 0.75), (16, 1.0), (22.5, 0.95), (29.5, 0.7), (37, 0.4)]):
        wander = 1.3 * noise(10 + k, (x, y * 0.2), 17) + 0.35 * noise(30 + k, (x, y * 0.2), 6)
        line = brow[1] + height + 2.6 * np.cos(x / 13.5) * (1 - 0.1 * k) - (np.abs(x) / 42) ** 2.5 * 5 + wander
        here = np.clip(0.75 + 0.42 * noise(50 + k, (x, y * 0.1), 14), 0.1, 1.15)
        end = 1 - step(27 + 4 * np.sin(k * 2.1), 47 + 3 * np.cos(k), np.abs(x + 2.5 * np.sin(k * 3.3)))
        channels[0] += fold(y - line, 0.62, 1.5) * strength * here * end
    # Short lines that join them.
    for k in range(7):
        rng = np.random.default_rng(90 + k)
        cx, cy = rng.uniform(-30, 30), brow[1] + rng.uniform(12, 33)
        distance, along = path([(cx - 6, cy - rng.uniform(-1.5, 1.5)), (cx, cy), (cx + 6, cy + rng.uniform(-1.5, 1.5))], x, y)
        channels[0] += fold(distance, 0.4, 0.8) * 0.4 * np.sin(np.pi * along) ** 1.2 * (np.abs(distance) < 6)

    # Between the brows: two upright folds, a shorter one, and lines across
    # the root of the nose.
    for k, (px, low, high, lean, strength) in enumerate([(-6.6, -7, 14, -2.4, 1.0), (7.4, -6, 11, 2.0, 0.85), (1.2, -1, 9, 0.6, 0.35), (-10.5, 1, 9, -2.5, 0.35)]):
        line = [(px * 0.8, root[1] + low), (px, root[1] + low + 0.45 * (high - low)), (px + lean, root[1] + high)]
        distance, along = path(line, x + 0.6 * noise(70 + k, (y, x * 0.2), 7), y)
        channels[1] += fold(distance, 0.75, 1.9) * strength * np.sin(np.pi * np.clip(along, 0, 1)) ** 0.7 * (np.abs(distance) < 11)
    for k, (height, strength) in enumerate([(-9.5, 0.6), (-13.5, 0.4)]):
        line = root[1] + height + 0.03 * x**2 + 0.5 * noise(80 + k, (x, y * 0.2), 7)
        channels[1] += fold(y - line, 0.5, 1.2) * strength * (1 - step(4, 10, np.abs(x)))

    for side, (corner, under, wing, mouth) in enumerate([(36, 41, 31, 48), (45, 46, 35, 54)]):
        way = -1.0 if side == 0 else 1.0
        rng = np.random.default_rng(7 + side)
        # Crow's feet: a fan that starts a little away from the corner.
        for k, (angle, long, strength) in enumerate([(38, 11, 0.55), (20, 15, 0.9), (3, 17, 1.0), (-14, 16, 0.9), (-31, 13, 0.6), (-46, 10, 0.35)]):
            angle = np.radians(angle + rng.uniform(-4, 4))
            start = 4.2 + rng.uniform(0, 1.8)
            points = []
            for t in (0, 0.5, 1):
                reach = start + t * (long + rng.uniform(-1.5, 1.5))
                points.append((marks[corner][0] + way * reach * np.cos(angle), marks[corner][1] + reach * np.sin(angle) - 1.6 * np.sin(np.pi * t) * np.sign(angle + 1e-6) - 1.5 * t))
            distance, along = path(points, x, y)
            channels[2] += fold(distance, 0.45, 1.05) * strength * np.sin(np.pi * np.clip(along, 0, 1) ** 0.8) ** 0.8 * (np.abs(distance) < 6)
        # Fine lines under the lower lid.
        for k, (drop, strength) in enumerate([(4.2, 0.6), (6.8, 0.45), (9.6, 0.3)]):
            cx = marks[under][0] + way * 3
            line = marks[under][1] - drop + 0.02 * (x - cx) ** 2 + 0.3 * noise(120 + k + side * 9, (x, y * 0.2), 5)
            channels[2] += fold(y - line, 0.4, 0.8) * strength * np.exp(-(((x - cx) / 8.5) ** 2)) * (np.abs(y - line) < 5)
        # From the wing of the nose around the corner of the mouth.
        a, b = marks[wing], marks[mouth]
        line = [(a[0] + way * 4.5, a[1] + 3), (a[0] + way * 9.5, a[1] - 6), (b[0] + way * 5.5, (a[1] + b[1]) / 2 - 3), (b[0] + way * 7.5, b[1] - 2), (b[0] + way * 6, b[1] - 9)]
        distance, along = path(line, x + 0.7 * noise(140 + side, (y, x * 0.2), 10), y)
        shape = np.sin(np.pi * np.clip(along * 0.86 + 0.08, 0, 1)) ** 0.8
        channels[3] += fold(distance, 1.15, 3.0) * 0.95 * shape * (np.abs(distance) < 14)
        # Cheeks fold a second time outside of it.
        line = [(b[0] + way * 13, b[1] + 13), (b[0] + way * 15.5, b[1] + 4), (b[0] + way * 14, b[1] - 6)]
        distance, along = path(line, x + 0.8 * noise(150 + side, (y, x * 0.2), 9), y)
        channels[3] += fold(distance, 0.8, 2.2) * 0.35 * np.sin(np.pi * np.clip(along, 0, 1)) * (np.abs(distance) < 9)

    return np.stack(channels, -1)


def broken(seed, at, scale, share):
    """Where a line can be seen: fine lines are never whole."""
    return np.clip(0.5 + 1.1 * (noise(seed, at, scale) + share), 0, 1)


def years(picture, marks):
    x, y, z = np.moveaxis(picture, -1, 0)
    channels = [np.zeros((SIDE, SIDE)) for _ in range(4)]
    brow = np.mean([marks[k] for k in (19, 24)], 0)

    # Upright lines from the edge of the lips, spread like a fan.
    left, right = marks[48], marks[54]
    half = (right[0] - left[0]) / 2
    middle = (left + right) / 2
    top = np.mean([marks[k][1] for k in (50, 52)])
    low = marks[57][1]
    rng = np.random.default_rng(31)
    for upper, count in ((True, 13), (False, 10)):
        for k in range(count):
            at = -0.92 + 1.84 * (k + rng.uniform(-0.28, 0.28)) / (count - 1)
            if upper and abs(at) < 0.09:
                continue
            px = middle[0] + at * half
            arch = 1 - abs(at) ** 2.4
            edge = middle[1] + ((top - middle[1]) if upper else (low - middle[1])) * arch
            way = 1.0 if upper else -1.0
            long = rng.uniform(4.5, 9.0) * (1.0 if upper else 0.72)
            lean = at * (3.2 if upper else 2.2) + rng.uniform(-0.5, 0.5)
            line = [(px, edge - way * 1.2), (px + 0.45 * lean, edge + way * 0.5 * long), (px + lean, edge + way * long)]
            distance, along = path(line, x + 0.25 * noise(200 + k + 40 * upper, (y, x * 0.2), 4), y)
            shape = np.clip(along / 0.12, 0, 1) * (1 - np.clip(along, 0, 1)) ** 0.7
            channels[0] += fold(distance, 0.42, 0.85) * rng.uniform(0.45, 1.0) * shape * (np.abs(distance) < 5)

    # Cheeks: long, shallow curves that go around the corners of the mouth, and
    # finer ones across them.
    for side, (mouth, eye) in enumerate([(48, 36), (54, 45)]):
        way = -1.0 if side == 0 else 1.0
        rng = np.random.default_rng(61 + side)
        b = marks[mouth]
        # The way over the cheek, which turns to the back.
        out = way * (x - b[0]) + 0.75 * np.clip(b[2] - z, 0, None)
        area = step(7, 20, out) * (1 - step(46, 74, out)) * step(-34, -16, y - b[1]) * (1 - step(24, 44, y - b[1]))
        ring = np.hypot(out + 9, (y - b[1] - 4) * 0.6)
        for k in range(15):
            radius = 22 + 3.7 * k + rng.uniform(-0.9, 0.9)
            line = ring - radius + 1.1 * noise(240 + k + 20 * side, (out, y), 9)
            seen = broken(260 + k + 20 * side, (out, y), 7, -0.35)
            channels[1] += fold(line, 0.6, 1.35) * area * seen * rng.uniform(0.4, 0.8) * (np.abs(line) < 4)
        for k in range(24):
            slope = -0.6
            line = (y - b[1] + 34 - 4.0 * k) - slope * out + 1.6 * noise(280 + k + 30 * side, (out, y), 8)
            line = line / np.hypot(1, slope)
            seen = broken(340 + k + 30 * side, (out, y), 5, -0.55)
            channels[1] += fold(line, 0.5, 1.1) * area * seen * rng.uniform(0.25, 0.5) * (np.abs(line) < 3)

        # Crepe under the eye, and more rays on the temple.
        corner, inner = marks[eye], marks[39 if side == 0 else 42]
        cx = (corner[0] + inner[0]) / 2 + way * 3
        for k in range(9):
            line = marks[41 if side == 0 else 46][1] - 3.0 - 1.75 * k + (0.021 - 0.0008 * k) * (x - cx) ** 2
            line = y - line + 0.45 * noise(430 + k + 20 * side, (x, y * 0.3), 5)
            seen = broken(470 + k + 20 * side, (x, y * 0.4), 5, 0.1)
            here = np.exp(-(((x - cx) / (11 + 0.7 * k)) ** 4)) * (1 - 0.06 * k)
            channels[2] += fold(line, 0.34, 0.75) * seen * here * 0.55 * (np.abs(line) < 4)
        for k in range(9):
            angle = np.radians(52 - 13.5 * k + rng.uniform(-3, 3))
            start, long = 9 + rng.uniform(0, 4), 13 + rng.uniform(-3, 5)
            points = [(corner[0] + way * (start + t * long) * np.cos(angle), corner[1] + (start + t * long) * np.sin(angle) - 3.0 * t * t) for t in (0, 0.5, 1)]
            distance, along = path(points, x, y)
            channels[2] += fold(distance, 0.4, 0.95) * rng.uniform(0.35, 0.7) * np.sin(np.pi * np.clip(along, 0, 1)) ** 0.8 * (np.abs(distance) < 5)

        # From the corner of the mouth to the jaw.
        line = [(b[0] + way * 2.5, b[1] - 3), (b[0] + way * 6.0, b[1] - 11), (b[0] + way * 7.0, b[1] - 20), (b[0] + way * 5.5, b[1] - 27)]
        distance, along = path(line, x + 0.6 * noise(510 + side, (y, x * 0.2), 9), y)
        channels[3] += fold(distance, 0.95, 2.4) * 0.9 * np.sin(np.pi * np.clip(0.12 + 0.88 * along, 0, 1)) ** 0.8 * (np.abs(distance) < 11)

    # Finer lines between those of the forehead.
    for k in range(9):
        rng = np.random.default_rng(520 + k)
        line = brow[1] + 7.5 + 4.1 * k + 2.4 * np.cos(x / 13.5) - (np.abs(x) / 42) ** 2.5 * 5 + 1.6 * noise(530 + k, (x, y * 0.2), 12)
        seen = broken(550 + k, (x, y * 0.3), 7, -0.1) * (1 - step(30, 48, np.abs(x)))
        channels[3] += fold(y - line, 0.4, 0.9) * seen * rng.uniform(0.35, 0.65) * (np.abs(y - line) < 5)
    return np.stack(channels, -1)


def main(preview):
    picture, found, marks = places()
    sheets = []
    for result in (expressions(picture, marks), years(picture, marks)):
        result[~found] = 0
        sheets.append(sheet(result))
    data = np.concatenate(sheets, 0)
    Image.fromarray(data, "RGBA").save(OUTPUT, optimize=True)
    print(OUTPUT.name, OUTPUT.stat().st_size // 1024, "KiB")
    if preview:
        rows = [np.concatenate([data[:SIDE, :, k], data[SIDE:, :, k]], 1) for k in range(4)]
        Image.fromarray(np.concatenate(rows, 0)).resize((SIDE, SIDE * 2)).save(preview)


def sheet(result):
    # Nothing sharper than the picture can show.
    result = gaussian_filter(result, (0.8, 0.8, 0))
    print("range of each channel", result.min((0, 1)).round(2), result.max((0, 1)).round(2))
    return np.clip(np.round(128 + 127 * np.clip(result, -1, 1)), 0, 255).astype(np.uint8)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else None)
