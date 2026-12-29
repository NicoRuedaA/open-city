"""Move the skin of a scanned head to the texture layout of the head model.

Input: the folder `examples/models/gltf/LeePerrySmith` of three.js, which holds
"Infinite, 3D Head Scan" by Lee Perry-Smith (CC BY 3.0, www.triplegangers.com).

    python tools/build_skin_scan.py <scan folder>

Needs numpy, scipy and Pillow. Writes, for the face region of the layout:
- skin-relief.png: fine height of the skin (pores, creases, lip lines)
- skin-tone.png: red - brightness, green - redness, blue - shine, all relative
  to the surroundings, so that they apply to any skin tone; 128 is no change.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.interpolate import RBFInterpolator
from scipy.ndimage import gaussian_filter, map_coordinates

ROOT = Path(__file__).resolve().parents[1]
CORE = ROOT / "crates/face-core/data"
OUTPUT = ROOT / "crates/face-render/data"

# Face region of the layout: left, top (v) and side. Must match `SCAN_REGION`.
REGION = (0.25, 0.33, 0.5)
RELIEF_SIZE = 2048
TONE_SIZE = 1024
RELIEF_RANGE = 9.0
TONE_RANGE = 0.35
SHINE_RANGE = 0.5

# Standard facial landmarks on the scan (u, distance from the top of the image).
LANDMARKS = {
    17: (0.370, 0.278), 18: (0.392, 0.258), 19: (0.415, 0.253), 20: (0.445, 0.255), 21: (0.482, 0.264),
    22: (0.514, 0.264), 23: (0.547, 0.256), 24: (0.580, 0.253), 25: (0.605, 0.258), 26: (0.626, 0.273),
    27: (0.500, 0.290), 28: (0.500, 0.320), 29: (0.500, 0.350), 30: (0.500, 0.380),
    31: (0.468, 0.408), 32: (0.484, 0.413), 33: (0.500, 0.415), 34: (0.516, 0.413), 35: (0.532, 0.407),
    36: (0.401, 0.296), 37: (0.418, 0.285), 38: (0.438, 0.286), 39: (0.461, 0.296), 40: (0.438, 0.301), 41: (0.418, 0.301),
    42: (0.539, 0.297), 43: (0.562, 0.287), 44: (0.583, 0.287), 45: (0.602, 0.294), 46: (0.583, 0.302), 47: (0.562, 0.302),
    48: (0.441, 0.468), 49: (0.460, 0.457), 50: (0.482, 0.451), 51: (0.500, 0.453), 52: (0.518, 0.451), 53: (0.540, 0.457),
    54: (0.559, 0.466), 55: (0.540, 0.478), 56: (0.520, 0.485), 57: (0.500, 0.487), 58: (0.480, 0.485), 59: (0.460, 0.478),
    62: (0.500, 0.4645), 66: (0.500, 0.4660), 8: (0.500, 0.570),
}  # fmt: skip
# Ears and forehead: layout of the model (u, v) and of the scan (u, from the top).
ANCHORS = [
    ((0.247, 0.600), (0.288, 0.400)),
    ((0.753, 0.600), (0.712, 0.400)),
    ((0.210, 0.690), (0.250, 0.285)),
    ((0.790, 0.690), (0.750, 0.285)),
    ((0.220, 0.490), (0.250, 0.475)),
    ((0.780, 0.490), (0.750, 0.475)),
    ((0.500, 0.800), (0.500, 0.130)),
    ((0.300, 0.780), (0.320, 0.150)),
    ((0.700, 0.780), (0.680, 0.150)),
]


def model_landmarks():
    """Texture position of the landmarks on the head model."""
    data = (CORE / "gnm-official-head-render.glb").read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    document, binary = json.loads(data[20 : 20 + size]), data[28 + size :]

    def read(index, kind, width):
        accessor = document["accessors"][index]
        view = document["bufferViews"][accessor["bufferView"]]
        offset = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        return np.frombuffer(binary, kind, accessor["count"] * width, offset).reshape(-1, width)

    skin = document["meshes"][0]["primitives"][0]
    uvs = read(skin["attributes"]["TEXCOORD_0"], "<f4", 2)
    sources = read(skin["extras"]["sourceVertexIndicesAccessor"], "<u4", 1)[:, 0]
    first = {}
    for vertex, source in enumerate(sources):
        first.setdefault(int(source), vertex)
    metadata = json.loads((CORE / "gnm-player-generator.json").read_text())
    rows = metadata["landmarks"]["definitions"]
    return {k: sum(uvs[first[rows[k][i]]] * rows[k][i + 1] for i in (0, 2, 4)) for k in LANDMARKS}


def warp(size):
    """Scan position (u, from the top) of every texel of the region."""
    own = model_landmarks()
    pairs = [(own[k], LANDMARKS[k]) for k in LANDMARKS] + ANCHORS
    source, target = (np.array([pair[i] for pair in pairs], float) for i in (0, 1))
    fit = RBFInterpolator(source, target, kernel="thin_plate_spline", smoothing=2e-6)
    u, v, side = REGION
    steps = np.linspace(0, 1, 129)
    grid = np.stack(np.meshgrid(u + side * steps, v + side * steps), -1)
    coarse = fit(grid.reshape(-1, 2)).reshape(129, 129, 2)
    at = (np.arange(size) + 0.5) / size * 128
    rows, columns = np.meshgrid(at, at, indexing="ij")
    return [map_coordinates(coarse[..., k], [rows, columns], order=1) for k in (0, 1)], own


def sample(image, place):
    height, width = image.shape
    return map_coordinates(image, [place[1] * height - 0.5, place[0] * width - 0.5], order=3, mode="nearest")


def spot(place, center, radii, power=4):
    """1 inside a rounded box around `center`, 0 outside."""
    distance = ((np.abs(place[0] - center[0]) / radii[0]) ** power + (np.abs(place[1] - center[1]) / radii[1]) ** power) ** (1 / power)
    return 1 - np.clip((distance - 0.8) / 0.4, 0, 1)


def masks(place):
    """Parts of the scan that belong to that person: hair, eyes and stubble."""
    holes = np.zeros_like(place[0])
    for center, radii in [
        ((0.430, 0.262), (0.075, 0.026)),
        ((0.568, 0.262), (0.075, 0.026)),
        ((0.431, 0.294), (0.040, 0.014)),
        ((0.570, 0.294), (0.040, 0.014)),
        ((0.480, 0.400), (0.012, 0.010)),
        ((0.520, 0.400), (0.012, 0.010)),
    ]:
        holes = np.maximum(holes, spot(place, center, radii))
    u, y = place
    side = np.abs(u - 0.5)
    # Beard line: from the ears down to the corners of the mouth.
    line = np.interp(side, [0.0, 0.05, 0.075, 0.12, 0.2], [0.49, 0.488, 0.47, 0.385, 0.33])
    beard = np.clip((y - line) / 0.02 + 0.5, 0, 1)
    beard = np.maximum(beard, spot(place, (0.5, 0.434), (0.07, 0.022)))
    lips = spot(place, (0.5, 0.468), (0.068, 0.024), 2)
    return holes, beard * (1 - lips), lips


def steady(place):
    """1 where the scan keeps its proportions, 0 where the layout stretches it."""
    rows, columns = (np.gradient(gaussian_filter(axis, 6)) for axis in place[::-1])
    a, b, c, d = rows[0], rows[1], columns[0], columns[1]
    total, area = a * a + b * b + c * c + d * d, np.abs(a * d - b * c)
    spread = np.sqrt(np.maximum(total * total - 4 * area * area, 0))
    stretch = np.sqrt((total + spread) / np.maximum(total - spread, 1e-12))
    return gaussian_filter(1 - np.clip((stretch - 1.5) / 0.9, 0, 1), 12)


def soft_limit(value, limit):
    """Tame single marks (scars, specks, deep lines) that belong to that person."""
    return limit * np.tanh(value / limit)


def local(image, sigma, hole):
    """Difference with the surroundings, ignoring the holes."""
    weight = 1 - hole
    around = gaussian_filter(image * weight, sigma) / np.maximum(gaussian_filter(weight, sigma), 1e-3)
    return image - around


def encode(value, limit):
    return np.clip(np.round(128 + value / limit * 127), 0, 255).astype(np.uint8)


def main(folder):
    def load(name, mode):
        return np.asarray(Image.open(folder / name).convert(mode), float)

    place, own = warp(RELIEF_SIZE)
    holes, beard, _ = masks(place)
    height = sample(load("Infinite-Level_02_Disp_NoSmoothUV-4096.jpg", "L"), place)
    relief = local(height, 9, holes) * (1 - holes) * (1 - 0.8 * beard)
    relief = soft_limit(relief, 2.6) * steady(place)
    Image.fromarray(encode(relief, RELIEF_RANGE)).save(OUTPUT / "skin-relief.png", optimize=True)

    place, _ = warp(TONE_SIZE)
    holes, beard, lips = masks(place)
    color = load("Map-COL.jpg", "RGB") / 255
    linear = np.where(color <= 0.04045, color / 12.92, ((color + 0.055) / 1.055) ** 2.4)
    red, green, blue = (np.log(np.maximum(sample(linear[..., k], place), 0.004)) for k in range(3))
    personal = np.maximum(holes, np.maximum(beard, lips))
    keep = (1 - personal) * steady(place)
    bright = local(0.3 * red + 0.6 * green + 0.1 * blue, 45, personal) * keep
    ruddy = local(red - green, 60, personal) * keep
    shine = local(sample(load("Map-SPEC.jpg", "L"), place) / 255, 24, personal) * keep
    # Moles are placed by the generator, not by the scan.
    bright = soft_limit(bright, 0.2)
    ruddy = soft_limit(ruddy, 0.22)
    # The photograph is compressed in blocks.
    bright, ruddy, shine = (gaussian_filter(layer, 1.6) for layer in (bright, ruddy, shine))
    tone = np.stack([encode(bright, TONE_RANGE), encode(ruddy, TONE_RANGE), encode(shine, SHINE_RANGE)], -1)
    Image.fromarray(tone).save(OUTPUT / "skin-tone.png", optimize=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
