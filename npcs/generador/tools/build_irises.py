"""Turn photographs of irises into patterns that suit any eye color.

    python tools/build_irises.py <folder with the photographs>

The photographs come from Wikimedia Commons; names and authors are in
crates/face-render/data/LICENSE-IRISES.txt. Needs numpy, scipy and Pillow.

Writes irises.png and irises-more.png: one strip per iris, around it from left to right and from
the pupil (top) to the white (bottom). Red - logarithm of the brightness,
green - logarithm of red over blue, both relative to the whole iris; 128 is
no change. Hidden parts are filled with other parts of the same iris.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageOps
from scipy.ndimage import gaussian_filter, map_coordinates

OUTPUT = Path(__file__).resolve().parents[1] / "crates/face-render/data"
WIDTH, HEIGHT = 512, 128
BRIGHTNESS_RANGE = 1.6
WARMTH_RANGE = 1.6

# Circles as x, y and radius, in thousandths of the longer side from the
# middle of the picture; the angles (degrees, clockwise from the right) between
# which the iris is free of reflections and lids.
IRISES = [
    ("eye_I.jpg", (-28, 5, 156), (0, -3, 470), (-15, 215)),
    ("struktura_oko.jpg", (-89, -48, 60), (-70, -33, 252), (-50, 145)),
    ("green_iris.jpg", (1, -2, 101), (0, 0, 312), (-180, 180)),
    ("iris_4959.jpg", (-60, -17, 156), (-60, -17, 470), (-48, 52)),
]
# Only for players with the options of SF7; one light, two dark.
MORE = [
    ("iris_macro.jpg", (-109, -3, 104), (-100, -5, 257), (15, 190)),
    ("occhio_nocciola.jpg", (12, 27, 47), (5, 30, 184), (75, 320)),
    ("brown_eye.jpg", (26, 40, 66), (34, 34, 184), (-15, 95)),
]


def strip(folder, name, pupil, iris, free):
    image = ImageOps.exif_transpose(Image.open(folder / name)).convert("RGB")
    longer = max(image.size)
    pixels = (np.asarray(image, float) / 255.0) ** 2.2
    # As sharp as the strip, no sharper.
    blur = longer * iris[2] / 1000.0 / HEIGHT * 0.4
    pixels = np.stack([gaussian_filter(pixels[..., k], blur) for k in range(3)], -1)
    start, end = np.radians(free)
    angles = (np.arange(WIDTH) + 0.5) / WIDTH * 2.0 * np.pi
    along = (np.arange(HEIGHT) + 0.5) / HEIGHT

    def sample(angles):
        across, u = np.meshgrid(angles, along)
        point = []
        for axis, turn in ((0, np.cos(across)), (1, np.sin(across))):
            inner = pupil[axis] + pupil[2] * turn
            outer = iris[axis] + iris[2] * turn
            middle = image.size[axis] / 2.0
            point.append(middle + (inner + (outer - inner) * u) * longer / 1000.0)
        return np.stack([map_coordinates(pixels[..., k], point[::-1], order=1, mode="nearest") for k in range(3)], -1)

    span = end - start
    if span > 6.2:
        colors = sample(angles)
    else:
        # Repeat the free part, blended where the copies meet.
        overlap = np.radians(12.0)
        copies = int(np.ceil(2.0 * np.pi / (span - overlap)))
        step = 2.0 * np.pi / copies
        colors = np.zeros((HEIGHT, WIDTH, 3))
        total = np.zeros(WIDTH)
        for copy in range(copies):
            place = (angles - copy * step) % (2.0 * np.pi)
            slack = span - step - overlap
            shift = slack * (copy % 2)
            inside = place < step + overlap
            weight = np.clip(np.minimum(place, step + overlap - place) / overlap, 0.0, 1.0) * inside
            # Every other copy is mirrored, or the repetition would show.
            at = start + shift + place if copy % 2 == 0 else end - place
            colors += sample(np.where(inside, at, start)) * weight[None, :, None]
            total += weight
        colors /= np.maximum(total, 1e-6)[None, :, None]
    colors = np.maximum(colors, 1e-4)
    brightness = np.log(colors @ [0.2126, 0.7152, 0.0722])
    warmth = np.log(colors[..., 0] / colors[..., 2])
    # The light of the photograph comes from one side.
    light = gaussian_filter(brightness, (HEIGHT / 3, WIDTH / 9), mode=("nearest", "wrap"))
    brightness -= light - light.mean(axis=1, keepdims=True)
    middle = slice(HEIGHT // 5, HEIGHT * 4 // 5)
    brightness -= np.log(np.exp(brightness[middle]).mean())
    warmth -= warmth[HEIGHT // 2 : HEIGHT * 4 // 5].mean()
    # Black and strongly colored pixels carry no usable hue.
    warmth = gaussian_filter(np.clip(warmth, -WARMTH_RANGE, WARMTH_RANGE), 1.0, mode=("nearest", "wrap"))
    return brightness, warmth


def encode(value, reach):
    return np.clip(np.round(128.0 + value / reach * 127.0), 0, 255).astype(np.uint8)


def main():
    folder = Path(sys.argv[1])
    for name, irises in (("irises.png", IRISES), ("irises-more.png", MORE)):
        write(folder, OUTPUT / name, irises)


def write(folder, output, irises):
    strips = []
    for iris in irises:
        brightness, warmth = strip(folder, *iris)
        print(iris[0], "contrast", round(float(brightness.std()), 2))
        strips.append(np.stack([encode(brightness, BRIGHTNESS_RANGE), encode(warmth, WARMTH_RANGE), np.full_like(brightness, 128, np.uint8)], -1))
    # The program reads squares.
    empty = np.full((WIDTH - HEIGHT * len(strips), WIDTH, 3), 128, np.uint8)
    Image.fromarray(np.concatenate([*strips, empty])).save(output, optimize=True)


main()
