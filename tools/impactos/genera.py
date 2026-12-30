"""Marcas de bala, dibujadas a mano por fórmula (propias):
uv run --with numpy --with pillow --with scipy python tools/impactos/genera.py assets/materials/impactos

Una fila por superficie y cuatro variantes por fila, en el orden de `Surface` en
`gameplay/protagonista/src/bullet_marks.rs`. Hace falta KTX-Software (como npcs/fabrica)."""
import os
import subprocess
import sys

import numpy as np
from PIL import Image
from scipy import ndimage as nd

N, VARIANTS = 256, 4
y, x = (np.mgrid[0:N, 0:N] + 0.5) / N * 2 - 1
r, ang = np.hypot(x, y), np.arctan2(y, x)


def step(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


class Tile:
    def __init__(self, seed):
        self.rng = np.random.default_rng(seed)
        self.rgb = np.full((N, N, 3), 0.5)
        self.a = np.zeros((N, N))
        self.h = np.zeros((N, N))  # relieve, hacia fuera

    def noise(self, size, stretch=(1, 1)):
        n = nd.gaussian_filter(self.rng.standard_normal((N, N)), (size * stretch[0], size * stretch[1]), mode="wrap")
        return n / n.std()

    def around(self, teeth, rough=1.0):
        """Azar según el ángulo, con picos: para bordes desconchados."""
        k = self.rng.uniform(-1, 1, teeth)
        t = (ang / (2 * np.pi) + 0.5) * teeth
        i = t.astype(int) % teeth
        return (k[i] + (k[(i + 1) % teeth] - k[i]) * (t % 1)) * rough

    def paint(self, color, alpha):
        """Encima de lo que haya."""
        alpha = np.clip(alpha, 0, 1)
        out = alpha + self.a * (1 - alpha)
        w = np.divide(alpha, out, out=np.zeros_like(out), where=out > 1e-6)[..., None]
        color = np.asarray(color, float)
        if color.ndim == 1:
            color = color[None, None]
        # Lo transparente también toma el color: si no, asoma un borde gris.
        w = np.where(self.a[..., None] < 1e-3, 1.0, w)
        self.rgb = self.rgb * (1 - w) + color * w
        self.a = out

    def lines(self, count, reach, width, bend=0.25):
        """Grietas desde el centro: 1 en la raya, 0 fuera."""
        out = np.zeros((N, N))
        for i in range(count):
            a = (i + self.rng.uniform(-0.35, 0.35)) / count * 2 * np.pi
            p, long = np.zeros(2), self.rng.uniform(*reach)
            steps = 60
            for s in range(steps):
                a += self.rng.normal(0, bend / 6) if s % 6 else self.rng.normal(0, bend)
                p = p + np.array([np.cos(a), np.sin(a)]) * long / steps
                w = width * (1 - 0.8 * s / steps)
                out = np.maximum(out, 1 - step(w * 0.4, w, np.hypot(x - p[0], y - p[1])))
        return out


def gray(v):
    return np.repeat(np.asarray(v)[..., None], 3, -1)


def stone(t):
    edge = 0.40 + 0.09 * t.around(13) + 0.05 * t.around(31)
    t.paint((0.74, 0.71, 0.66), 0.42 * np.exp(-((r / 0.52) ** 2)) * (0.75 + 0.25 * t.noise(5)))
    t.paint((0.13, 0.12, 0.11), 0.75 * t.lines(5, (0.45, 0.9), 0.022))
    chip = 1 - step(edge - 0.03, edge, r)
    facets = 0.62 + 0.10 * t.around(9) + 0.045 * t.noise(2.2) + 0.05 * t.noise(8)
    deep = step(0.08, 0.36, r)
    t.paint(gray(facets * (0.42 + 0.58 * deep)) * (1.0, 0.95, 0.87), chip)
    t.paint((0.10, 0.09, 0.08), 0.6 * chip * (1 - step(0.0, 0.05, np.abs(r - edge + 0.02))) * (y < 0.1))
    t.paint((0.035, 0.03, 0.03), 1 - step(0.10, 0.145 + 0.02 * t.around(9), r))
    t.h = -np.where(r < edge, np.clip(1 - r / edge, 0, 1) ** 0.7 + 0.12, 0) + 0.02 * t.noise(3) * chip


def asphalt(t):
    edge = 0.34 + 0.08 * t.around(15) + 0.05 * t.around(37)
    speck = t.noise(1.3)
    t.paint((0.60, 0.59, 0.57), np.exp(-((r / 0.5) ** 2)) * (0.40 + 0.28 * speck))
    chip = 1 - step(edge - 0.03, edge, r)
    t.paint(gray(0.34 + 0.09 * speck + 0.05 * t.noise(4)) * (1.0, 0.98, 0.95), chip)
    t.paint((0.03, 0.03, 0.03), 1 - step(0.11, 0.21 + 0.03 * t.around(9), r))
    t.h = -np.where(r < edge, 1 - r / edge, 0) + 0.07 * speck * chip


def metal(t):
    flake = 0.60 + 0.14 * t.around(11) + 0.05 * t.around(29)
    t.paint((0.13, 0.12, 0.12), 0.85 * (1 - step(flake - 0.05, flake, r)))
    lip = 0.47 + 0.05 * t.around(9)
    bare = 1 - step(lip - 0.04, lip, r)
    shine = 0.62 + 0.26 * np.cos(ang * 2 + t.rng.uniform(0, 6)) * step(0.2, 0.45, r) + 0.05 * t.noise(1.5)
    t.paint(gray(shine) * (0.97, 0.99, 1.0), bare)
    t.paint((0.015, 0.015, 0.017), 1 - step(0.25, 0.29 + 0.025 * t.around(8), r))
    t.h = 0.7 * np.exp(-(((r - 0.33) / 0.09) ** 2)) - 1.2 * (1 - step(0.2, 0.32, r))


def wood(t):
    grain = t.noise(1.6, (14, 1))
    rr = np.hypot(x / 0.42, y / 1.05)
    edge = 0.62 + 0.13 * grain
    split = 1 - step(edge - 0.10, edge, rr)
    t.paint((0.16, 0.10, 0.06), 0.55 * (1 - step(0.7, 0.95, rr + 0.1 * grain)))
    t.paint(np.stack([0.70 + 0.09 * grain, 0.52 + 0.08 * grain, 0.32 + 0.06 * grain], -1), split)
    rr = np.hypot(x / 0.17, y / 0.24)
    t.paint((0.05, 0.03, 0.02), 1 - step(0.75, 1.0, rr + 0.12 * grain))
    t.h = -np.clip(1 - rr, 0, 1) * 1.2 + 0.16 * grain * split


def glass(t):
    k = int(t.rng.integers(13, 18))
    cracks = t.lines(k, (0.55, 0.98), 0.011, 0.10)
    rings = np.zeros((N, N))
    for at in (0.17, 0.33, 0.56):
        ring = at * (1 + 0.16 * t.around(k))
        part = t.around(k * 2) > (-0.7 if at < 0.3 else 0.05)
        rings = np.maximum(rings, (1 - step(0.004, 0.012, np.abs(r - ring))) * part)
    t.paint((0.86, 0.92, 0.94), 0.20 * np.exp(-((r / 0.28) ** 2)))
    t.paint((0.90, 0.95, 0.97), 0.85 * np.maximum(cracks, rings * 0.8))
    crush = 0.085 + 0.02 * t.around(17)
    t.paint(gray(0.86 + 0.08 * t.noise(1.0)), 0.95 * (1 - step(crush, crush + 0.03, r)))
    t.paint((0.02, 0.025, 0.03), 1 - step(0.036, 0.048, r))


def earth(t):
    n = 0.10 * t.noise(9) + 0.05 * t.noise(3)
    clod = t.noise(3.2)
    t.paint((0.17, 0.115, 0.07), 0.9 * (1 - step(0.42, 0.62, r + n)))
    t.paint((0.21, 0.145, 0.09), 0.95 * step(1.3, 1.6, clod) * (1 - step(0.75, 0.95, r)))
    t.paint((0.05, 0.034, 0.02), 1 - step(0.12, 0.30, r + n))
    t.h = 0.5 * np.exp(-(((r - 0.42) / 0.15) ** 2)) - np.exp(-((r / 0.2) ** 2)) + 0.08 * clod * (r < 0.8)


def cloth(t):
    frayed = 0.46 + 0.10 * t.around(23) + 0.08 * t.around(47)
    t.paint((0.55, 0.52, 0.48), 0.7 * (1 - step(frayed, frayed + 0.12, r)))
    t.paint((0.03, 0.028, 0.026), 1 - step(frayed - 0.14, frayed - 0.06, r))


rows = (stone, asphalt, metal, wood, glass, earth, cloth)
size = (N * len(rows), N * VARIANTS)
rgba, normal = np.zeros(size + (4,)), np.zeros(size + (3,))
for i, draw in enumerate(rows):
    for v in range(VARIANTS):
        t = Tile(100 * i + v + 1)
        draw(t)
        at = np.s_[i * N : (i + 1) * N, v * N : (v + 1) * N]
        fade = 1 - step(0.90, 0.99, np.maximum(np.abs(x), np.abs(y)))
        rgba[at] = np.dstack([np.clip(t.rgb, 0, 1), np.clip(t.a, 0, 1) * fade])
        h = nd.gaussian_filter(t.h, 1.2) * 9
        gy, gx = np.gradient(h)
        n = np.dstack([-gx, gy, np.ones_like(h)])
        normal[at] = n / np.linalg.norm(n, axis=-1, keepdims=True) * 0.5 + 0.5

out = sys.argv[1]
ktx = os.environ.get("OC_KTX_BIN", ".cache/rocketbox/KTX-Software-4.4.2-Linux-x86_64/bin")
for name, data, space in (("albedo", rgba, "srgb"), ("nor", normal, "linear")):
    png = f"{out}/impactos_{name}.png"
    Image.fromarray((data * 255).round().astype("u1")).save(png)
    tmp = f"{out}/impactos_{name}.uastc.ktx2"
    subprocess.run([f"{ktx}/toktx", "--t2", "--encode", "uastc", "--uastc_quality", "2", "--genmipmap", "--assign_oetf", space, tmp, png], check=True)
    subprocess.run([f"{ktx}/ktx", "transcode", "--target", "bc7", "--zstd", "18", tmp, png.replace(".png", ".ktx2")], check=True)
    os.remove(tmp)
    if "--png" not in sys.argv:
        os.remove(png)
