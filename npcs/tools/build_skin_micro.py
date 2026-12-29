"""Turn close pictures of skin into relief that repeats over the face.

    python tools/build_skin_micro.py <folder with the pictures>

The pictures were made with an image generator, see
crates/face-render/data/LICENSE-MICRO.txt: the relief is an estimate from
brightness (pores and creases are darker), not a measurement. Needs numpy,
scipy and Pillow.

Writes skin-micro.png, one square below the other; 128 is the mean height.
First the ages 20, 40 and 70:
- red, green, blue: forehead, cheek and nose, 4 cm wide, repeating
- alpha: lips, LIPS_WIDTH by LIPS_HEIGHT mm around the middle of the mouth
Then the people of PEOPLE, with the chin in alpha instead of the lips.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates, zoom

OUTPUT = Path(__file__).resolve().parents[1] / "crates/face-render/data/skin-micro.png"
SIZE = 512
# Must match `lipPlace` in mesh.frag.
LIPS_WIDTH, LIPS_HEIGHT = 56.0, 28.0
RANGE = 4.5  # standard deviations at the age of 40; must match `microLevel`
# Width of a picture in mm; the nose is closer.
WIDTHS = {"forehead": 40.0, "cheek": 40.0, "nose": 20.0}
# Files of each age, and where the mouth is: its width and its middle as shares
# of the picture.
AGES = [
    ("20yo_{}.png", "03_nose", 0.84, (0.5, 0.503)),
    ("*40yo_{}.png", "03_nose_side", 0.79, (0.497, 0.498)),
    ("70yo_{}.png", "03_nose", 0.83, (0.5, 0.505)),
]

# Skin of other people: the clean square of each picture (left, top and side as
# shares of it), and how often it repeats in 4 cm. Folds, nostrils and the edge
# of the lips stay out.
ZONES = ("01_forehead", "02_cheek", "03_nose_side", "04_chin")
PEOPLE = {
    "A": [(0.20, 0.15, 0.60, 2), (0.26, 0.05, 0.60, 2), (0.02, 0.27, 0.70, 3), (0.20, 0.39, 0.56, 2)],
    "B": [(0.20, 0.12, 0.60, 2), (0.15, 0.12, 0.58, 2), (0.20, 0.30, 0.68, 3), (0.22, 0.40, 0.55, 2)],
    "C": [(0.20, 0.02, 0.55, 2), (0.10, 0.12, 0.60, 2), (0.28, 0.27, 0.70, 3), (0.22, 0.38, 0.57, 2)],
    "D": [(0.20, 0.25, 0.60, 2), (0.15, 0.14, 0.62, 2), (0.27, 0.28, 0.66, 3), (0.22, 0.42, 0.52, 2)],
}
# The same relief gives more contrast on dark skin, where little light comes out
# of the skin itself: as deep as on the fairer person with pores of that kind.
AS_DEEP_AS = {"B": "A", "D": "C"}


def load(folder, pattern, part):
    (path,) = folder.glob(pattern.format(part))
    # The pictures are enlarged from 1024 pixels; there is no more in them.
    image = Image.open(path).convert("RGB").resize((1024, 1024), Image.LANCZOS)
    linear = (np.asarray(image, float) / 255.0) ** 2.2
    return np.log(np.maximum(linear @ [0.2126, 0.7152, 0.0722], 1e-3))


def relief(brightness, pixel, broadest):
    """Height without shades broader than `broadest` mm; `pixel` in mm."""
    height = brightness - gaussian_filter(brightness, broadest / pixel)
    # Fair hairs and glints are bright but not high.
    height = np.minimum(height, 1.2 * height.std())
    height = gaussian_filter(height, 0.04 / pixel)
    # As deep everywhere, so that repeating it does not show.
    deviation = np.sqrt(gaussian_filter(height**2, 2.5 * broadest / pixel))
    level = np.median(deviation)
    height /= deviation + 0.35 * deviation.mean()
    return (height - height.mean()) / height.std(), level


def repeat(height, size):
    """Cut a square that repeats without a seam: the margins are blended."""
    margin = height.shape[0] - size
    for _ in range(2):
        weight = np.clip(np.arange(size) / margin, 0.0, 1.0)[:, None]
        tail = np.zeros((size, height.shape[1]))
        tail[:margin] = height[size:]
        # Keeps the depth where two patterns are mixed.
        height = (height[:size] * weight + tail * (1.0 - weight)) / np.hypot(weight, 1.0 - weight)
        height = height.T
    return height


# Long creases that would show again and again: a box (left, top, right,
# bottom) and how far to the right the skin that covers it is.
COVERED = {
    "70yo_02_cheek": [(0.14, 0.66, 0.38, 1.0, 0.42)],
    "70yo_01_forehead": [(0.32, 0.72, 0.42, 1.0, -0.22), (0.54, 0.72, 0.66, 1.0, 0.2)],
}


def cover(height, boxes):
    side = height.shape[0]
    axis = (np.arange(side) + 0.5) / side
    for left, top, right, bottom, shift in boxes:
        across = np.clip(np.minimum(axis - left, right - axis) / 0.03, 0.0, 1.0)
        down = np.clip((axis - top) / 0.03, 0.0, 1.0) * (axis < bottom)
        weight = down[:, None] * across[None, :]
        height = height * (1.0 - weight) + np.roll(height, -int(shift * side), axis=1) * weight
    return height


def patch(folder, pattern, part, width):
    brightness = load(folder, pattern, part)
    pixels = brightness.shape[0]
    height, level = relief(brightness, width / pixels, 0.9)
    height = cover(height, COVERED.get(pattern.format(part).removesuffix(".png"), []))
    copies = round(40.0 / width)
    size = SIZE // copies
    height = zoom(height, size * 1.15 / pixels, order=1)
    return np.tile(repeat(height, size), (copies, copies)), level


def lips(folder, pattern, mouth, center):
    brightness = load(folder, pattern, "04_lips")
    pixels = brightness.shape[0]
    # The mouth of the head is 51 mm wide from corner to corner.
    scale = mouth * pixels / 51.0
    height, level = relief(brightness, 1.0 / scale, 1.1)
    across = (np.arange(SIZE) + 0.5) / SIZE - 0.5
    x = center[0] * pixels + across * LIPS_WIDTH * scale
    y = center[1] * pixels + across * LIPS_HEIGHT * scale
    height = map_coordinates(height, np.meshgrid(y, x, indexing="ij"), order=1, mode="nearest")
    # The line between the lips is drawn by the shader.
    seam = np.abs(across * LIPS_HEIGHT)
    return height * np.clip((seam - 0.8) / 1.2, 0.0, 1.0)[:, None], level


def person(folder, name):
    """Heights of the four zones of one person, and how deep they are."""
    zones = []
    for index, (part, (left, top, side, copies)) in enumerate(zip(ZONES, PEOPLE[name])):
        brightness = load(folder, name + "_{}.png", part)
        pixels = brightness.shape[0]
        width = 20.0 if index == 2 else 40.0
        height, level = relief(brightness, width / pixels, 0.9)
        y, x, side = (int(share * pixels) for share in (top, left, side))
        size = SIZE // copies
        height = zoom(height[y : y + side, x : x + side], size * 1.15 / side, order=1)
        height = repeat(height, size)
        height = np.pad(height, (0, SIZE - size), mode="wrap")
        zones.append((height / height.std(), level))
    return zones


def level_with(zones, fairer):
    """Bring the depth of a dark person to that of a fairer one."""
    scale = np.exp(np.mean([np.log(fair[1] / dark[1]) for dark, fair in zip(zones, fairer)]))
    return [(height, level * scale) for height, level in zones]


def main():
    folder = Path(sys.argv[1])
    ages = [
        [
            patch(folder, pattern, "01_forehead", WIDTHS["forehead"]),
            patch(folder, pattern, "02_cheek", WIDTHS["cheek"]),
            patch(folder, pattern, nose, WIDTHS["nose"]),
            lips(folder, pattern, mouth, center),
        ]
        for pattern, nose, mouth, center in AGES
    ]
    rows = []
    people = {name: person(folder, name) for name in PEOPLE}
    for dark, fair in AS_DEEP_AS.items():
        people[dark] = level_with(people[dark], people[fair])
    # The skin of the chin next to that of the cheek at 40.
    middle = ages[1][:3] + [ages[1][1]]
    for zones, middle in [(zones, ages[1]) for zones in ages] + [(zones, middle) for zones in people.values()]:
        # How deep each age is next to the age of 40, as far as shade tells.
        strengths = [np.clip(zone[1] / middle[1], 0.6, 1.5) for zone, middle in zip(zones, middle)]
        print("relief next to the age of 40:", np.round([z[1] / m[1] for z, m in zip(zones, middle)], 2))
        heights = np.stack([zone[0] * strength for zone, strength in zip(zones, strengths)], -1)
        rows.append(np.clip(np.round(128.0 + heights / RANGE * 127.0), 0, 255).astype(np.uint8))
    Image.fromarray(np.concatenate(rows)).save(OUTPUT, optimize=True)


main()
