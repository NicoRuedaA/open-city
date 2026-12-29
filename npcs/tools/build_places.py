"""Prepare the 360 degree photographs that light the portraits.

    uv run --with numpy --with pillow python tools/build_places.py [folder]

Downloads each photograph from Poly Haven (CC0, https://polyhaven.com/license)
to the folder, or uses the copy that is already there. Writes one PNG per
place: linear color with a shared exponent in the alpha channel
(color = rgb * 2^(alpha - 136)). The middle of each picture is behind the
player and its left and right ends are behind the camera.

The sun and the lamps are capped: the key light of each place stands for them.
`lamps.txt` says where they are, their color and how large they look.

Poly Haven has no photograph of a stadium at night. That place is a day
photograph of one, relit: dark sky, dimmed stands and drawn floodlights.
"""

import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image

OUTPUT = Path(__file__).resolve().parents[1] / "crates/face-render/data/places"
SOURCE = "https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/{1}/{0}_{1}.hdr"
# Place: photograph, its size, key light (x, z) relative to the camera, width.
PLACES = {
    "studio": ("studio_small_03", "1k", (-0.45, 0.64), 512),
    "passport": ("studio_small_09", "1k", (-0.3, 0.86), 512),
    "stadium": ("stadium_01", "2k", (-0.62, 0.5), 1024),
    "daylight": ("orlando_stadium", "1k", (-0.52, 0.46), 1024),
    "overcast": ("suburban_football_field", "1k", (-0.32, 0.5), 1024),
    "sunset": ("belfast_sunset", "1k", (-0.8, 0.55), 1024),
}
LUMINANCE = np.array([0.2126, 0.7152, 0.0722])
# Brightest pixels that stay in the picture, over its mean.
CAP = 14
# Pixels over this many times the mean belong to lamps.
LAMP = 6


def read_hdr(data):
    """Radiance picture with run-length encoded rows."""
    head, _, rest = data.partition(b"\n\n")
    assert head.startswith(b"#?")
    size, _, body = rest.partition(b"\n")
    _, height, _, width = size.split()
    height, width, at = int(height), int(width), 0
    pixels = np.zeros((height, 4, width), np.uint8)
    for row in range(height):
        assert body[at : at + 2] == b"\x02\x02"
        at += 4
        for channel in range(4):
            x = 0
            while x < width:
                count = body[at]
                if count > 128:
                    pixels[row, channel, x : x + count - 128] = body[at + 1]
                    x, at = x + count - 128, at + 2
                else:
                    pixels[row, channel, x : x + count] = np.frombuffer(body, np.uint8, count, at + 1)
                    x, at = x + count, at + 1 + count
    exponent = np.ldexp(1.0, pixels[:, 3].astype(int) - 136)
    return pixels[:, :3].transpose(0, 2, 1) * exponent[..., None] * (pixels[:, 3] > 0)[..., None]


def encode(color):
    peak = np.maximum(color.max(-1), 1e-9)
    exponent = np.ceil(np.log2(peak * 256 / 255)).astype(int)
    rgb = np.clip(np.round(color * np.ldexp(1.0, 8 - exponent)[..., None]), 0, 255)
    return np.concatenate([rgb, np.clip(exponent + 128, 0, 255)[..., None]], -1).astype(np.uint8)


def sphere(height, width):
    """Direction (relative to the camera) and solid angle of every pixel."""
    down = (np.arange(height) + 0.5) / height * np.pi
    around = (np.arange(width) + 0.5) / width * 2 * np.pi - np.pi
    down, around = np.meshgrid(down, around, indexing="ij")
    ways = np.stack([np.sin(down) * np.sin(around), np.cos(down), -np.sin(down) * np.cos(around)], -1)
    return ways, np.sin(down) * np.pi / height * 2 * np.pi / width


def at_night(picture):
    """Relight a stadium: the sky goes dark and floodlights go on."""
    height, width = picture.shape[:2]
    ways, _ = sphere(height, width)
    light = picture @ LUMINANCE
    # The sky reaches down to the first dark edge of each column.
    edge = np.array([
        np.argmax((light[:, x] < 0.35 * np.median(light[: height // 5, x])) & (np.arange(height) > height // 5))
        for x in range(width)
    ])
    wide = np.array([np.median(np.take(edge, range(x - 6, x + 7), mode="wrap")) for x in range(width)])
    rows = np.arange(height)[:, None]
    sky = np.clip((wide[None] - rows) / 2 + 0.5, 0, 1)[..., None]
    grass = np.clip((rows - height * 0.512) / (height * 0.01), 0, 1)[..., None]
    # Light of the photograph without its sun, in balanced floodlight.
    ground = picture / np.median(light[height * 3 // 5 :])
    gray = (ground @ LUMINANCE)[..., None]
    lawn = (gray * 0.35 + ground * 0.65) * np.array([1.05, 1.0, 1.25]) * 0.24
    stands = np.minimum(gray * 0.4 + ground * 0.6, 1.8)
    stands = stands * (0.3 + 0.7 * np.minimum(gray, 1.0)) * np.array([0.85, 0.9, 1.1]) * 0.14
    haze = np.exp(-np.maximum(wide[None] - rows, 0) / (height * 0.05))[..., None]
    night = np.array([0.002, 0.003, 0.008]) + haze * np.array([0.008, 0.01, 0.015])
    out = (stands * (1 - grass) + lawn * grass) * (1 - sky) + night * sky
    # Lamps of the aisles and under the roof, and the lit boards by the pitch.
    draw = np.random.default_rng(7)
    for number in range(420):
        azimuth = draw.uniform(-np.pi, np.pi)
        column = int((azimuth + np.pi) / (2 * np.pi) * width) % width
        roof = 90 - wide[column] / height * 180
        up = np.radians(draw.choice([roof * 0.93, roof * 0.52, roof * 0.3]) + draw.normal(0, 0.25))
        way = np.array([np.cos(up) * np.sin(azimuth), np.sin(up), -np.cos(up) * np.cos(azimuth)])
        warm = draw.uniform(0, 1)
        color = np.array([1.0, 0.86 + 0.14 * warm, 0.62 + 0.5 * warm]) * draw.uniform(4.0, 30.0)
        apart = np.degrees(np.arccos(np.clip(ways @ way, -1, 1)))[..., None]
        out += color * np.clip((0.3 - apart) / 0.15, 0, 1)
    up = np.degrees(np.arcsin(ways[..., 1]))
    board = np.clip(1.0 - np.abs(up - 0.6) / 0.6, 0, 1) ** 0.5
    panel = np.floor((np.arange(width) + 0.5) / width * 40).astype(int)
    colors = np.array([[0.5, 0.55, 0.65], [0.08, 0.14, 0.5], [0.5, 0.1, 0.08], [0.6, 0.6, 0.6]])
    out += board[..., None] * colors[draw.integers(0, 4, 40)][panel][None] * 0.5
    # Banks of lamps on masts over the roof.
    for number in range(8):
        azimuth = number / 8 * 2 * np.pi
        column = int(azimuth / (2 * np.pi) * width)
        rise = np.pi / 2 - wide[column] / height * np.pi + np.radians(3.5)
        middle = azimuth - np.pi
        power = 900 if number else 1600
        for line in range(4):
            for lamp in range(9):
                side = middle + np.radians((lamp - 4) * 1.15) / np.cos(rise)
                up = rise + np.radians(line * 1.15)
                way = np.array([np.cos(up) * np.sin(side), np.sin(up), -np.cos(up) * np.cos(side)])
                apart = np.degrees(np.arccos(np.clip(ways @ way, -1, 1)))[..., None]
                out += np.array([0.93, 1.0, 1.12]) * power * np.clip(((0.42 if number else 0.5) - apart) / 0.12, 0, 1)
        up = rise + np.radians(1.7)
        way = np.array([np.cos(up) * np.sin(middle), np.sin(up), -np.cos(up) * np.cos(middle)])
        apart = np.degrees(np.arccos(np.clip(ways @ way, -1, 1)))[..., None]
        out += np.array([0.85, 1.0, 1.3]) * (0.25 * np.exp(-apart / 3) + 0.02 * np.exp(-apart / 14))
    return out


def lamp_of(picture, mean):
    """Direction, color, apparent size (tangent) and strength of the main lamp."""
    ways, solid = sphere(*picture.shape[:2])
    peak = np.maximum(picture.max(-1, keepdims=True), 1e-9)
    beyond = picture * (1 - np.minimum(1, LAMP * mean / peak)) * solid[..., None]
    energy = beyond @ LUMINANCE
    if energy.sum() / mean < 0.5:
        # Only a brighter part of the sky.
        light = picture @ LUMINANCE
        energy = np.where(light > np.quantile(light, 0.99), light, 0) * solid
        beyond = picture * (energy > 0)[..., None] * solid[..., None]
        way = (ways * energy[..., None]).sum((0, 1))
        color = beyond.sum((0, 1))
        return way / np.linalg.norm(way), color / (color @ LUMINANCE), 0.3, 0.0
    # The strongest group of lamps within 12 degrees. A softbox counts for more
    # than a bare bulb of the same power: it lights the face, not the wall.
    soft = np.minimum(energy, 60 * mean * solid)
    small = soft.reshape(energy.shape[0] // 8, 8, -1, 8).sum((1, 3))
    small = sum(np.roll(small, (a, b), (0, 1)) for a in (-1, 0, 1) for b in (-1, 0, 1))
    row, column = np.unravel_index(small.argmax(), small.shape)
    way = ways[row * 8 + 4, column * 8 + 4]
    for _ in range(4):
        near = (ways @ way > np.cos(np.radians(12)))
        way = (ways * (soft * near)[..., None]).sum((0, 1))
        way /= np.linalg.norm(way)
    color = (beyond * near[..., None]).sum((0, 1))
    size = np.sqrt(((energy > 0) * near * solid).sum() / np.pi)
    return way, color / (color @ LUMINANCE), np.tan(size), (color @ LUMINANCE) / mean


def main(folder):
    folder.mkdir(parents=True, exist_ok=True)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    lamps = ["# place, direction (x y z, relative to the camera), color (r g b), tangent of its radius, strength"]
    for place, (name, detail, key, width) in PLACES.items():
        path = folder / f"{name}_{detail}.hdr"
        if not path.exists():
            request = urllib.request.Request(SOURCE.format(name, detail), headers={"User-Agent": "asset-build-script"})
            path.write_bytes(urllib.request.urlopen(request, timeout=60).read())
        picture = read_hdr(path.read_bytes())
        if place == "stadium":
            picture = picture.reshape(picture.shape[0] // 2, 2, -1, 2, 3).mean((1, 3))
            picture = at_night(picture)
        full = picture.shape[1]
        _, solid = sphere(*picture.shape[:2])
        mean = ((picture @ LUMINANCE) * solid).sum() / solid.sum()
        # Turn the main lamp towards the key light.
        way, *_ = lamp_of(picture, mean)
        turn = np.arctan2(key[0], -key[1]) - np.arctan2(way[0], -way[2])
        picture = np.roll(picture, round(turn / (2 * np.pi) * full), axis=1)
        way, color, size, strength = lamp_of(picture, mean)
        numbers = " ".join(f"{value:.3f}" for value in [*way, *color, size, strength])
        lamps.append(f"{place} {numbers}")
        peak = picture.max(-1, keepdims=True)
        # At night nearly all the light comes from the lamps.
        cap = CAP * 12 if place == "stadium" else CAP
        picture *= np.minimum(1, cap * mean / np.maximum(peak, 1e-9))
        picture /= ((picture @ LUMINANCE) * solid).sum() / solid.sum()
        step = full // width
        picture = picture.reshape(-1, step, width, step, 3).mean((1, 3))
        Image.fromarray(encode(picture)).save(OUTPUT / f"{place}.png", optimize=True)
        print(lamps[-1], (OUTPUT / f"{place}.png").stat().st_size // 1024, "KiB")
    (OUTPUT / "lamps.txt").write_text("\n".join(lamps) + "\n")


if __name__ == "__main__":
    main(Path(sys.argv[1] if len(sys.argv) > 1 else "target/places"))
