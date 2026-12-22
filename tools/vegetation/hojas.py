#!/usr/bin/env python3
"""Hojas, cortezas y tierra del jardín de la plaza (fase 2 del plan).

Monta ramitas con hojas sueltas escaneadas de Poly Haven (CC0) y las guarda en
láminas de 2x2 ramitas:
- `ficus_hojas_diff`: hoja pequeña, ovalada y oscura de los ficus.
- `seto_verde`, `seto_plata`: ramitas de los setos; la segunda, como la mata
  plateada que rodea el monumento.
- `flores`: fila de arriba magenta, fila de abajo roja.
- `hierba`: matas de gramínea.
- `platano_*`, `tierra_*`: corteza de plátano de sombra y tierra de alcorque.
- `palmera_diff`, `palmera_tronco_*`: dátiles y palmas menos chillones y
  tronco con las cicatrices de las hojas en relieve. Reescribe `palmera.glb`
  para que use el relieve.

Los colores de `palmera_diff` parten de la versión de `REV`, así que repetirlo
no los cambia dos veces.

Uso: python3 tools/vegetation/hojas.py [ficus setos flores hierba suelo palmera]
Requiere lo mismo que tools/materials/import_polyhaven.py; `palmera`, además,
git-lfs, zstd e ImageMagick.
"""
import hashlib, json, struct, subprocess, sys, tempfile
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "materials"))
import import_polyhaven as ph  # noqa: E402

VEG = ROOT / "assets" / "vegetation"
REV = "77a6afc"
ph.OUT = VEG / "tex"
# Hojas: (base, punta, medio ancho) en una lámina de 700 px de lado.
VINCA = [((224, 676), (425, 565), 47), ((426, 676), (611, 562), 47), ((384, 500), (520, 478), 37), ((146, 105), (258, 118), 30), ((411, 57), (526, 85), 29)]
PLATA = [((186, 596), (165, 206), 50), ((395, 593), (393, 224), 36), ((542, 573), (483, 288), 32), ((646, 571), (585, 288), 32)]
FLOR = [((283, 339), (283, 163), 88), ((613, 545), (613, 417), 64)]
MATAS = [((242, 612), (242, 530), 100), ((490, 594), (490, 532), 66), ((262, 692), (262, 632), 80), ((475, 692), (475, 632), 66)]


# ---------------------------------------------------------------- ramitas
class Source:
    """Lámina escaneada: color lineal y transparencia."""

    def __init__(self, pid, alpha):
        p, self.src = ph.asset(pid, {"Diffuse": ("2k", "jpg"), alpha: ("2k", "png")})
        self.rgb = ph.to_linear(ph.read_rgb(p["Diffuse"]))
        self.a = ph.read_rgb(p[alpha])[..., 0]
        self.k = self.a.shape[0] / 700.0

    def sample(self, u, v, piece):
        """`u` en [-1, 1] a lo ancho y `v` en [0, 1] de la base a la punta."""
        (bx, by), (tx, ty), half = piece
        d = np.array([tx - bx, ty - by], float)
        n = np.array([-d[1], d[0]]) / np.hypot(*d) * half
        x = (bx + d[0] * v + n[0] * u) * self.k
        y = (by + d[1] * v + n[1] * u) * self.k
        inside = (np.abs(u) <= 1) & (v >= -0.02) & (v <= 1.02)
        x, y = (np.clip(t, 0, self.a.shape[0] - 1.001) for t in (x, y))
        i, j = x.astype(int), y.astype(int)
        fx, fy = (x - i)[..., None], (y - j)[..., None]

        def bil(im):
            return (im[j, i] * (1 - fx) + im[j, i + 1] * fx) * (1 - fy) + (im[j + 1, i] * (1 - fx) + im[j + 1, i + 1] * fx) * fy

        a = bil(self.a[..., None])[..., 0] * inside
        return bil(self.rgb), a

    def mean(self, pieces):
        """Color medio de las hojas, para llevarlas al tono que toca."""
        v, u = np.mgrid[0:1:80j, -1:1:80j]
        c = [self.sample(u, v, p) for p in pieces]
        return sum((rgb * a[..., None]).sum((0, 1)) for rgb, a in c) / sum(a.sum() for _, a in c)


class Sheet:
    """Ramita que se pinta de atrás adelante; `y` crece hacia arriba."""

    def __init__(self, n):
        self.n, self.rgb, self.a = n, np.zeros((n, n, 3)), np.zeros((n, n))

    def paint(self, source, piece, base, angle, length, width, tone):
        n = self.n
        aspect = 2 * piece[2] / np.hypot(piece[1][0] - piece[0][0], piece[1][1] - piece[0][1])
        half = length * aspect * width / 2
        r = length + half
        x0, x1 = (int(np.clip((base[0] + s * r) * n, 0, n)) for s in (-1, 1))
        y0, y1 = (int(np.clip((1 - base[1] + s * r) * n, 0, n)) for s in (-1, 1))
        if x1 <= x0 or y1 <= y0:
            return
        y, x = np.mgrid[y0:y1, x0:x1]
        dx, dy = (x + 0.5) / n - base[0], 1 - (y + 0.5) / n - base[1]
        s, c = np.sin(angle), np.cos(angle)
        rgb, a = source.sample((dx * c - dy * s) / half, (dx * s + dy * c) / length, piece)
        cut = np.s_[y0:y1, x0:x1]
        a3 = a[..., None]
        self.rgb[cut] = self.rgb[cut] * (1 - a3) + rgb * tone * a3
        self.a[cut] = self.a[cut] * (1 - a) + a

    def stem(self, p, q, width, color):
        n = self.n
        y, x = np.mgrid[0:n, 0:n]
        at = np.stack([(x + 0.5) / n, 1 - (y + 0.5) / n], -1) - p
        d = np.subtract(q, p)
        t = np.clip(at @ d / (d @ d), 0, 1)
        dist = np.linalg.norm(at - t[..., None] * d, axis=-1)
        a = np.clip((width * (1 - 0.6 * t) - dist) * n + 0.5, 0, 1)
        self.rgb = self.rgb * (1 - a[..., None]) + np.array(color) * a[..., None]
        self.a = np.maximum(self.a, a)

    def rgba(self):
        """Los huecos llevan el color medio: sin cerco oscuro a lo lejos."""
        a = self.a[..., None]
        mean = self.rgb.reshape(-1, 3)[self.a.ravel() > 0.5].mean(0)
        rgb = np.where(a > 0.02, self.rgb / np.maximum(a, 0.02), mean)
        return np.concatenate([ph.to_srgb(rgb), a], -1)


def atlas(name, cells, tmp):
    top, bottom = np.concatenate(cells[:2], 1), np.concatenate(cells[2:], 1)
    ph.bc7(name, [np.concatenate([top, bottom], 0)], True, tmp)


def sprig(source, pieces, goal, rng, n, count, size, spread, stem, width=1.0, flowers=None):
    """Ramita de abajo arriba: tallos en abanico con hojas a los lados."""
    s, tint = Sheet(n), np.array(goal) / source.mean(pieces)
    stems = []
    for k in range(5):
        ang = (k - 2) * spread / 2 + rng.uniform(-0.1, 0.1)
        root = np.array([0.5 + (k - 2) * 0.05, 0.0])
        stems.append((root, ang, rng.uniform(0.62, 0.80) * (1 - 0.18 * abs(k - 2) / 2)))
    for root, ang, length in stems:
        s.stem(root, root + length * np.array([np.sin(ang), np.cos(ang)]), 0.006, stem)
    order = sorted((rng.uniform(0.12, 1.0), int(rng.integers(0, 5))) for _ in range(count))
    for i, (t, k) in enumerate(order):
        root, ang, length = stems[k]
        at = root + length * t * np.array([np.sin(ang), np.cos(ang)])
        side = rng.choice([-1, 1]) * (1.15 - 0.75 * t) + rng.normal(0, 0.2)
        depth = i / count
        tone = tint * (0.45 + 0.65 * depth) * rng.uniform(0.82, 1.18) * (1 + rng.normal(0, 0.05, 3))
        s.paint(source, pieces[rng.integers(len(pieces))], at, ang + side, size * rng.uniform(0.75, 1.15), width * rng.uniform(0.75, 1.1), tone)
    if flowers:
        color, amount, r = flowers
        tint = np.array(color) / source.mean(FLOR)
        for _ in range(amount):
            root, ang, length = stems[rng.integers(5)]
            t = rng.uniform(0.45, 1.05)
            at = root + length * t * np.array([np.sin(ang), np.cos(ang)]) + rng.normal(0, 0.035, 2)
            a = rng.uniform(0, 6.28)
            rr = r * rng.uniform(0.75, 1.2)
            base = at - rr / 2 * np.array([np.sin(a), np.cos(a)])
            s.paint(source, FLOR[rng.integers(2)], base, a, rr, rng.uniform(0.6, 1.0), tint * rng.uniform(0.7, 1.2))
    return s.rgba()


def ficus(tmp):
    src, rng = Source("periwinkle_plant", "opacity"), np.random.default_rng(5)
    tint = np.array([0.038, 0.072, 0.022]) / src.mean(VINCA[:3])
    cells = []
    for _ in range(4):
        s = Sheet(1024)
        twigs = [(k * 0.392 + rng.uniform(-0.15, 0.15), rng.uniform(0.22, 0.43)) for k in range(16)]
        for a, length in twigs:
            s.stem(np.array([0.5, 0.5]), 0.5 + length * np.array([np.sin(a), np.cos(a)]), 0.005, (0.07, 0.055, 0.035))
        for i in range(420):
            a, length = twigs[rng.integers(16)]
            t, depth = rng.uniform(0.1, 1.0), i / 420
            at = 0.5 + length * t * np.array([np.sin(a), np.cos(a)])
            tone = tint * (0.35 + 0.80 * depth) * rng.uniform(0.8, 1.25) * (1 + rng.normal(0, 0.05, 3))
            s.paint(src, VINCA[rng.integers(3)], at, a + rng.normal(0, 0.9), rng.uniform(0.065, 0.095), rng.uniform(0.7, 1.0), tone)
        cells.append(s.rgba())
    atlas("ficus_hojas_diff", cells, tmp)
    return [src.src]


def setos(tmp):
    green, silver = Source("periwinkle_plant", "opacity"), Source("shrub_02", "Alpha")
    rng = np.random.default_rng(8)
    atlas("seto_verde", [sprig(green, VINCA, (0.085, 0.165, 0.034), rng, 512, 125, 0.16, 0.80, (0.09, 0.08, 0.04)) for _ in range(4)], tmp)
    atlas("seto_plata", [sprig(silver, PLATA, (0.235, 0.290, 0.225), rng, 512, 135, 0.15, 0.85, (0.36, 0.36, 0.30), 1.5) for _ in range(4)], tmp)
    return [green.src, silver.src]


def flores(tmp):
    src, rng = Source("periwinkle_plant", "opacity"), np.random.default_rng(21)
    leaf = (0.075, 0.150, 0.032)
    cells = [sprig(src, VINCA, leaf, rng, 512, 80, 0.15, 0.85, (0.09, 0.07, 0.04), 1.0, (c, 34, 0.135)) for c in [(0.42, 0.035, 0.24)] * 2 + [(0.50, 0.022, 0.018)] * 2]
    atlas("flores", cells, tmp)
    return [src.src]


def hierba(tmp):
    src, rng = Source("grass_medium_01", "Alpha"), np.random.default_rng(2)
    tint, cells = np.array([0.16, 0.185, 0.070]) / src.mean(MATAS), []
    for _ in range(4):
        s = Sheet(512)
        for i in range(9):
            tone = tint * (0.55 + 0.6 * i / 9) * rng.uniform(0.85, 1.2)
            s.paint(src, MATAS[rng.integers(4)], (0.5 + rng.normal(0, 0.10), -0.01), rng.normal(0, 0.16), rng.uniform(0.62, 0.95), rng.uniform(0.42, 0.62), tone)
        cells.append(s.rgba())
    atlas("hierba", cells, tmp)
    return [src.src]


# ---------------------------------------------------------------- suelo y cortezas
def suelo(tmp):
    out = []
    for name, pid, goal, keep in [("platano", "bark_platanus", (0.27, 0.235, 0.175), 0.85), ("tierra", "park_dirt", (0.135, 0.092, 0.060), 0.75)]:
        p, src = ph.asset(pid, {"Diffuse": ("1k", "jpg"), "nor_gl": ("1k", "jpg"), "arm": ("1k", "jpg")})
        lin = ph.to_linear(ph.read_rgb(p["Diffuse"]))
        lum = (lin @ ph.LUM)[..., None]
        tex = keep * lin / lin.mean((0, 1)) + (1 - keep) * lum / lum.mean()
        arm = ph.read_rgb(p["arm"])
        arm[..., 2] = 0
        ph.bc7(f"{name}_albedo", [ph.to_srgb(tex * np.array(goal))], True, tmp)
        ph.bc7(f"{name}_nor", [ph.read_rgb(p["nor_gl"])], False, tmp)
        ph.bc7(f"{name}_arm", [arm], False, tmp)
        out.append(src)
    return out


def original(path):
    """Archivo tal como estaba en `REV`."""
    raw = subprocess.run(["git", "show", f"{REV}:{path}"], cwd=ROOT, capture_output=True, check=True).stdout
    return subprocess.run(["git", "lfs", "smudge"], cwd=ROOT, input=raw, capture_output=True, check=True).stdout


def decode_bc7(b, tmp):
    """Primer nivel de un KTX2 en BC7, pasando por DDS."""
    _, _, w, h, _, _, _, _, packed = struct.unpack("<9I", b[12:48])
    off, size, _ = struct.unpack("<3Q", b[80:104])
    data = b[off:off + size]
    if packed == 2:
        data = subprocess.run(["zstd", "-d", "-c"], input=data, capture_output=True, check=True).stdout
    head = b"DDS " + struct.pack("<7I", 124, 0x81007, h, w, len(data), 0, 1) + b"\0" * 44
    head += struct.pack("<2I4s5I", 32, 4, b"DX10", 0, 0, 0, 0, 0) + struct.pack("<5I", 0x1000, 0, 0, 0, 0) + struct.pack("<5I", 98, 3, 0, 1, 0)
    dds, png = tmp / "in.dds", tmp / "in.png"
    dds.write_bytes(head + data)
    subprocess.run(["magick", f"{dds}[0]", "-alpha", "off", str(png)], check=True)
    return ph.read_rgb(png)


def palmera(tmp):
    lin = ph.to_linear(decode_bc7(original("assets/vegetation/tex/palmera_diff.ktx2"), tmp))
    lum = (lin @ ph.LUM)[..., None]
    r, g, b = np.moveaxis(lin, -1, 0)
    # Dátiles: del naranja vivo a un ocre apagado.
    dates = np.clip((r / np.maximum(g, 1e-4) - 1.35) / 0.4, 0, 1) * np.clip((r / np.maximum(b, 1e-4) - 3.0) / 2.0, 0, 1)
    green = np.clip((g / np.maximum(r, 1e-4) - 1.15) / 0.4, 0, 1)
    out = lin * (1 - dates[..., None]) + lum * np.array([1.05, 0.62, 0.26]) * 0.75 * dates[..., None]
    # Palmas: verde grisáceo, menos esmeralda.
    out = out * (1 - green[..., None]) + (0.55 * lin + 0.45 * lum * np.array([0.95, 1.10, 0.55])) * np.array([1.15, 0.92, 0.70]) * green[..., None]
    ph.bc7("palmera_diff", [ph.to_srgb(out)], True, tmp)

    # Tronco: 0,5 m de ancho por 4 m de alto y vuelta. Cada hoja cortada deja
    # un muñón en rombo que pisa al de encima.
    p, src = ph.asset("palm_bark", {"Diffuse": ("1k", "jpg")})
    w, h, rng = 512, 2048, np.random.default_rng(31)
    bark = ph.to_linear(ph.read_rgb(p["Diffuse"])) @ ph.LUM
    bark = np.tile(bark / bark.mean(), (2, 1))[:h, :w]
    rows, cols = 36, 2
    y, x = np.mgrid[0:h, 0:w]
    # Nada va a escuadra: los rombos se deforman y cada uno tiene su tono.
    big, mid = ph.tile_noise(h, 9, rng), ph.tile_noise(h, 60, rng)
    warp = lambda im, k: (im[:, ::h // w] - 0.5) * k
    v = y / h * rows + warp(big, 1.1) + warp(mid, 0.45)
    height, shade = np.zeros((h, w)), np.ones((h, w))
    for shift in (0, 1):
        # Dos familias de rombos entrelazadas.
        row = np.floor((v + shift) / 2)
        fv = ((v + shift) / 2) % 1
        u = x / w * cols + 0.5 * shift + warp(big.T, 0.35) + warp(mid.T, 0.16)
        col = np.floor(u).astype(int) % cols
        fu = np.abs(u % 1 - 0.5) * 2
        seed = np.sin(row * 12.99 + col * 78.23 + shift * 37.7) * 43758.5
        jit = (seed - np.floor(seed))
        d = 1 - (fu + np.abs(fv - 0.5) * 2)
        inside = np.clip(d / 0.10, 0, 1)
        lip = np.clip(1 - fv, 0, 1)  # sobresale el borde de arriba
        height = np.maximum(height, inside * (0.35 + 0.65 * lip) * (0.75 + 0.25 * jit))
        shade = np.where(d > 0, (0.55 + 0.45 * lip) * (0.70 + 0.65 * jit), shade)
    crack = np.clip(1 - height * 3.0, 0, 1)
    fibre = ph.tile_noise(h, 512, rng)[:, ::h // w]
    tone = (0.30 + 0.70 * np.clip(bark, 0.3, 2.2) ** 1.6) * (0.72 + 0.56 * fibre) * shade * (1 - 0.62 * crack)
    tone *= 0.85 + 0.3 * np.interp(np.arange(h), np.linspace(0, h, 13), np.r_[(q := rng.random(12)), q[0]])[:, None]
    ph.bc7("palmera_tronco_diff", [ph.to_srgb(tone[..., None] * np.array([0.150, 0.112, 0.078]))], True, tmp)
    hm = height * 0.022 + bark * 0.004 + fibre * 0.003
    dx = (np.roll(hm, -1, 1) - np.roll(hm, 1, 1)) / (2 * 0.5 / w)
    dy = (np.roll(hm, -1, 0) - np.roll(hm, 1, 0)) / (2 * 4.0 / h)
    nor = np.stack([-dx, dy, np.ones_like(dx)], -1)
    nor /= np.linalg.norm(nor, axis=-1, keepdims=True)
    ph.bc7("palmera_tronco_nor", [nor * 0.5 + 0.5], False, tmp)

    # El modelo pasa a usar el relieve del tronco.
    glb = original("assets/vegetation/palmera.glb")
    size = struct.unpack("<I", glb[12:16])[0]
    doc, rest = json.loads(glb[20:20 + size]), glb[20 + size:]
    doc["images"].append({"name": "palmera_tronco_nor", "mimeType": "image/ktx2", "uri": "tex/palmera_tronco_nor.ktx2"})
    trunk = next(m for m in doc["materials"] if m["name"] == "palmera_tronco")
    sampler = doc["textures"][trunk["pbrMetallicRoughness"]["baseColorTexture"]["index"]].get("sampler", 0)
    doc["textures"].append({"source": len(doc["images"]) - 1, "sampler": sampler})
    trunk["normalTexture"] = {"index": len(doc["textures"]) - 1}
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    (VEG / "palmera.glb").write_bytes(b"glTF" + struct.pack("<2I", 2, 20 + len(text) + len(rest)) + struct.pack("<I4s", len(text), b"JSON") + text + rest)
    return [src]


STEPS = {f.__name__: f for f in (ficus, setos, flores, hierba, suelo, palmera)}


def main():
    names = sys.argv[1:] or list(STEPS)
    path = VEG / "manifiesto-hojas.json"
    doc = json.loads(path.read_text()) if path.exists() else {"script": "tools/vegetation/hojas.py", "license": "CC0-1.0", "steps": {}}
    for n in names:
        print(n)
        with tempfile.TemporaryDirectory() as tmp:
            doc["steps"][n] = {"sources": STEPS[n](Path(tmp))}
    doc["files"] = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(ph.OUT.glob("*.ktx2"))}
    path.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n")
    # Las láminas de import.py que se rehacen aquí cambian de ficha.
    main_path = VEG / "manifiesto.json"
    main_doc = json.loads(main_path.read_text())
    for t in main_doc["textures"]:
        f = VEG / t["file"]
        if f.name in ("ficus_hojas_diff.ktx2", "palmera_diff.ktx2", "palmera_tronco_diff.ktx2"):
            w, h = struct.unpack("<2I", f.read_bytes()[20:28])
            t.update(source="tools/vegetation/hojas.py", width=w, height=h, gpu_bytes=w * h * 4 // 3, bytes=f.stat().st_size)
    main_doc["texture_gpu_bytes_total"] = sum(t["gpu_bytes"] for t in main_doc["textures"])
    main_path.write_text(json.dumps(main_doc, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
