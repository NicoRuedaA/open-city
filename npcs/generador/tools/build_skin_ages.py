"""Move the color of MakeHuman's skins to the texture layout of the head model.

    uv run --with numpy --with scipy --with pillow python tools/build_skin_ages.py <folder>

The folder holds the pictures of the system assets of MakeHuman (CC0,
https://static.makehumancommunity.org/assets/assetpacks/makehuman_system_assets.html)
named <age>_<tone>_<sex>.png, such as old_asian_male.png.

Writes skin-ages.png: 18 squares of 400 pixels, 5 in a row, each with the
color of a face relative to its average (logarithm; 128 is no change).
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.interpolate import RBFInterpolator
from scipy.ndimage import gaussian_filter, map_coordinates

from build_skin_scan import OUTPUT, REGION, model_landmarks, spot

# Must match `ageTone` in mesh.frag.
TONES, SEXES, AGES = ["african", "asian", "caucasian"], ["male", "female"], ["young", "middleage", "old"]
SIDE, TILE, COLUMNS = 2048, 400, 5
RANGE = 0.6

# The face, turned upright: left, top, width and height in the picture.
FACE = (1470, 660, 560, 760)
# Standard facial landmarks there, on the left; the right is the mirror image.
CENTER = 361
LEFT = {
    17: (238, 226), 18: (252, 214), 19: (270, 208), 20: (295, 205), 21: (318, 212),
    31: (338, 334), 32: (348, 337),
    36: (262, 246), 37: (275, 233), 38: (296, 232), 39: (314, 253), 40: (298, 257), 41: (275, 256),
    48: (320, 385), 49: (333, 372), 50: (349, 364), 58: (345, 424), 59: (330, 412),
}  # fmt: skip
MIRROR = {17: 26, 18: 25, 19: 24, 20: 23, 21: 22, 31: 35, 32: 34, 36: 45, 37: 44, 38: 43, 39: 42, 40: 47, 41: 46, 48: 54, 49: 53, 50: 52, 58: 56, 59: 55}
MIDDLE = {27: 243, 28: 268, 29: 292, 30: 314, 33: 338, 51: 367, 57: 425, 62: 390, 66: 392, 8: 480}
ANCHORS = [((0.247, 0.6), (118, 290)), ((0.753, 0.6), (604, 290)), ((0.5, 0.8), (361, 90)), ((0.3, 0.78), (190, 105)), ((0.7, 0.78), (532, 105))]


def warp():
    marks = LEFT | {MIRROR[k]: (2 * CENTER - x, y) for k, (x, y) in LEFT.items()} | {k: (CENTER, y) for k, y in MIDDLE.items()}
    own = model_landmarks()
    pairs = [(own[k], marks[k]) for k in marks if k in own] + ANCHORS
    source, target = (np.array([pair[i] for pair in pairs], float) for i in (0, 1))
    fit = RBFInterpolator(source, target, kernel="thin_plate_spline", smoothing=1e-5)
    u, v, side = REGION
    steps = (np.arange(TILE) + 0.5) / TILE
    grid = np.stack(np.meshgrid(u + side * steps, v + side * steps), -1)
    return fit(grid.reshape(-1, 2)).reshape(TILE, TILE, 2)


def main(folder):
    place = warp()
    x, y = place[..., 0], place[..., 1]
    # Eyes, nostrils and lips have colors of their own; hair does not count.
    holes = np.zeros((TILE, TILE))
    for center, radii in [((288, 245), (40, 19)), ((434, 245), (40, 19)), ((345, 329), (11, 11)), ((377, 329), (11, 11)), ((361, 393), (50, 34))]:
        holes = np.maximum(holes, spot((x, y), center, radii, 2))
    hair = np.clip((175 - y + 0.0016 * (x - CENTER) ** 2) / 25, 0, 1)
    sides = np.clip((np.abs(x - CENTER) - 165) / 45, 0, 1)
    keep = gaussian_filter((1 - holes) * (1 - hair) * (1 - sides), 2)
    atlas = np.full((SIDE, SIDE, 3), 128, np.uint8)
    names = [f"{age}_{tone}_{sex}" for tone in TONES for sex in SEXES for age in AGES]
    for index, name in enumerate(names):
        left, top, width, height = FACE
        picture = Image.open(folder / f"{name}.png").convert("RGB").crop((left, top, left + width, top + height))
        color = np.asarray(picture.transpose(Image.Transpose.ROTATE_270), float) / 255
        linear = np.log(np.maximum(np.where(color <= 0.04045, color / 12.92, ((color + 0.055) / 1.055) ** 2.4), 0.003))
        tile = np.stack([map_coordinates(linear[..., k], [y, x], order=3, mode="nearest") for k in range(3)], -1)
        average = (tile * keep[..., None]).sum((0, 1)) / keep.sum()
        tile = RANGE * np.tanh((tile - average) / RANGE) * keep[..., None]
        row, column = divmod(index, COLUMNS)
        atlas[row * TILE : (row + 1) * TILE, column * TILE : (column + 1) * TILE] = np.round(128 + tile / RANGE * 127)
    Image.fromarray(atlas).save(OUTPUT / "skin-ages.png", optimize=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
