"""Cloth for shirts, trousers, socks and shoes.

    uv run --with numpy --with pillow python tools/build_fabrics.py [folder]

Downloads photographed cloth from Poly Haven (CC0, https://polyhaven.com/license)
to the folder, or uses the copies that are already there. Writes
crates/face-render/data/fabrics.png: squares below each other, slope in red and
green, tone in blue and roughness in alpha, both relative to their mean.
"""

import io
import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image

OUTPUT = Path(__file__).resolve().parents[1] / "crates/face-render/data/fabrics.png"
SOURCE = "https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/{0}/{0}_{1}_1k.jpg"
# Cloth in the order of the layers in mesh.frag, and how strong its tone is.
CLOTH = [("waffle_pique_cotton", 0.6), ("jersey_melange", 0.45), ("denim_fabric_04", 1.0), ("jogging_melange", 0.6), ("leather_white", 1.0)]
SIDE = 512
SEAM = 96


def tile(picture):
    """A square whose opposite sides fit: they fade into what follows them."""
    for axis in (0, 1):
        picture = np.moveaxis(picture, axis, 0)
        kept, after = picture[:SIDE].copy(), picture[SIDE : SIDE + SEAM]
        share = np.linspace(1, 0, SEAM).reshape(-1, *[1] * (picture.ndim - 1))
        # Keeps the contrast where two weaves lie on top of each other.
        gain = 1 / np.hypot(share, 1 - share)
        mean = picture.mean((0, 1), keepdims=True)
        kept[:SEAM] = mean + ((after - mean) * share + (kept[:SEAM] - mean) * (1 - share)) * gain
        picture = np.moveaxis(kept, 0, axis)
    return picture


def main(folder):
    folder.mkdir(parents=True, exist_ok=True)
    layers = []
    for name, strength in CLOTH:
        maps = {}
        for kind in ("nor_gl", "rough", "diff"):
            path = folder / f"{name}_{kind}.jpg"
            if not path.exists():
                request = urllib.request.Request(SOURCE.format(name, kind), headers={"User-Agent": "asset-build-script"})
                path.write_bytes(urllib.request.urlopen(request, timeout=60).read())
            image = Image.open(io.BytesIO(path.read_bytes())).convert("RGB" if kind != "rough" else "L")
            maps[kind] = np.asarray(image).astype(float)[: SIDE + SEAM, : SIDE + SEAM] / 255
        slope = maps["nor_gl"][..., :2] * 2 - 1
        slope -= slope.mean((0, 1))
        tone = maps["diff"] @ [0.2126, 0.7152, 0.0722]
        tone = np.log(np.maximum(tone, 0.02))
        # Only the weave, not the light of the photograph.
        tone = (tone - tone.mean()) * strength
        rough = (maps["rough"] - maps["rough"].mean())[..., None]
        stack = tile(np.concatenate([slope, tone[..., None], rough], -1))
        print(name, "deviation of slope, tone, roughness:", stack.std((0, 1)).round(3))
        stack = stack * [0.5, 0.5, 0.5, 0.5] + 128 / 255
        layers.append(np.clip(np.round(stack * 255), 0, 255).astype(np.uint8))
    Image.fromarray(np.concatenate(layers), "RGBA").save(OUTPUT, optimize=True)
    print(OUTPUT.name, OUTPUT.stat().st_size // 1024, "KiB")


if __name__ == "__main__":
    main(Path(sys.argv[1] if len(sys.argv) > 1 else "target/fabrics"))
