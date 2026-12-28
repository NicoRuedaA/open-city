"""Fachadas de Santander pintadas por programa: color, relieve y brillo, en .ktx2 (BC7).

Cada dibujo mide 12 m de ancho (cuatro huecos de 3 m) por 12,6 de alto (cuatro plantas), salvo los
bajos (12 × 4 m) y el mirador (3 × 3,15). Todo es inventado: ni fotos ni rótulos de verdad.
"""
import struct
import numpy as np
import etcpak, zstandard

FLOOR = 3.15


class Wall:
    def __init__(self, w, h, px, py, color, seed):
        self.w, self.h = w, h
        self.r = np.random.default_rng(seed)
        self.c = np.ones((py, px, 3)) * color
        self.z = np.zeros((py, px))
        self.rough = np.full((py, px), 0.88)
        self.x = (np.arange(px) + 0.5) / px * w
        self.y = h - (np.arange(py) + 0.5) / py * h
        noise = self.r.normal(0, 1, (py // 8, px // 8)).repeat(8, 0).repeat(8, 1)
        self.c *= 1 + 0.012 * noise[..., None] + 0.012 * self.r.normal(0, 1, (py, px, 1))

    def rect(self, x, y, w, h, color=None, z=None, rough=None):
        """Rectángulo desde la esquina de abajo a la izquierda, en metros."""
        s = np.s_[(self.y >= y) & (self.y < y + h)], np.s_[(self.x >= x) & (self.x < x + w)]
        g = np.ix_(*s)
        if color is not None:
            self.c[g] = np.asarray(color) * (1 + 0.01 * self.r.normal(0, 1, self.c[g].shape[:2] + (1,)))
        if z is not None:
            self.z[g] = z
        if rough is not None:
            self.rough[g] = rough

    def pane(self, x, y, w, h):
        """Cristal: refleja, y detrás hay visillo, persiana o casa oscura."""
        dark = np.array([0.10, 0.125, 0.15]) * self.r.uniform(0.7, 1.4)
        self.rect(x, y, w, h, dark, -0.10, 0.10)
        k = self.r.random()
        if k < 0.45:
            self.rect(x, y, w * self.r.uniform(0.25, 0.5), h, np.array([0.56, 0.55, 0.51]), -0.10, 0.25)
        elif k < 0.75:
            f = self.r.uniform(0.2, 0.7)
            self.rect(x, y + h * (1 - f), w, h * f, np.array([0.70, 0.69, 0.65]), -0.08, 0.6)

    def window(self, x, y, w, h, frame=(0.92, 0.92, 0.90), leaves=2, f=0.06):
        self.rect(x, y, w, h, frame, -0.06, 0.5)
        lw = (w - f) / leaves
        for i in range(leaves):
            self.pane(x + f + i * lw, y + f, lw - f, h - 2 * f)

    def rail(self, x, y, w, h=1.0, color=(0.10, 0.10, 0.11)):
        self.rect(x, y + h - 0.05, w, 0.05, color, 0.12, 0.5)
        self.rect(x, y + 0.06, w, 0.04, color, 0.12, 0.5)
        n = int(w / 0.13)
        for i in range(n + 1):
            self.rect(x + i * (w - 0.025) / n, y, 0.025, h, color, 0.12, 0.5)

    def shade(self, x, y, w, h, k):
        g = np.ix_((self.y >= y) & (self.y < y + h), (self.x >= x) & (self.x < x + w))
        self.c[g] *= k


def ensanche():
    t = Wall(12, 4 * FLOOR, 1024, 1024, (0.93, 0.92, 0.89), 1)
    for j in range(4):
        y = j * FLOOR
        t.rect(0, y - 0.0, 12, 0.16, (0.97, 0.96, 0.93), 0.05)
        for i in range(4):
            x = i * 3 + 0.9
            t.rect(x - 0.18, y + 0.16, 1.56, 2.72, (0.98, 0.97, 0.94), 0.05)
            t.window(x, y + 0.2, 1.2, 2.45)
            t.rect(x - 0.34, y + 0.10, 1.88, 0.14, (0.84, 0.83, 0.80), 0.16)
            t.shade(x - 0.34, y - 0.12, 1.88, 0.22, 0.72)
            t.rail(x - 0.32, y + 0.22, 1.84)
    return t


def ladrillo():
    t = Wall(12, 4 * FLOOR, 1024, 1024, (0.88, 0.80, 0.74), 2)
    row = np.floor(t.y / 0.07).astype(int)
    col = np.floor(t.x[None, :] / 0.25 + 0.5 * (row[:, None] % 2)).astype(int)
    t.c *= (0.90 + 0.16 * ((row[:, None] * 73 + col * 151) % 97) / 97)[..., None]
    t.c[(t.y % 0.07) < 0.012] *= 1.12
    for j in range(4):
        y = j * FLOOR
        t.rect(0, y, 12, 0.32, (0.90, 0.89, 0.86), 0.05)
        for i in range(4):
            if i % 2:
                x = i * 3 + 0.45
                t.rect(x, y + 0.32, 2.1, 2.45, (0.36, 0.35, 0.34), -0.25, 0.9)
                t.window(x + 0.2, y + 0.34, 1.7, 2.2, leaves=2)
                t.rect(x - 0.1, y + 0.1, 2.3, 1.15, (0.92, 0.91, 0.88), 0.18)
                t.shade(x - 0.1, y - 0.1, 2.3, 0.2, 0.7)
            else:
                t.window(i * 3 + 0.65, y + 1.05, 1.7, 1.4)
                t.rect(i * 3 + 0.55, y + 0.97, 1.9, 0.09, (0.86, 0.85, 0.82), 0.08)
    return t


def bloque():
    t = Wall(12, 4 * FLOOR, 1024, 1024, (0.94, 0.93, 0.91), 3)
    for j in range(4):
        y = j * FLOOR
        t.rect(0, y, 12, 0.10, (0.86, 0.85, 0.83), 0.02)
        for i in range(4):
            w = 1.3 if i % 2 else 1.7
            x = i * 3 + 1.5 - w / 2
            t.window(x, y + 1.0, w, 1.4, frame=(0.80, 0.80, 0.79) if i % 2 else (0.92, 0.92, 0.9))
            t.rect(x - 0.08, y + 0.92, w + 0.16, 0.08, (0.80, 0.79, 0.77), 0.07)
            t.shade(x, y + 0.6, w, 0.32, 0.95)
    return t


def mirador():
    t = Wall(3, FLOOR, 256, 256, (0.95, 0.95, 0.94), 4)
    t.rect(0, 0, 3, 0.75, (0.93, 0.93, 0.92), 0.0, 0.6)
    for i in range(4):
        t.rect(i * 0.75 + 0.1, 0.16, 0.55, 0.46, (0.88, 0.88, 0.87), -0.02, 0.6)
        t.rect(i * 0.75 + 0.05, 0.80, 0.65, 1.55, (0.10, 0.125, 0.15), -0.05, 0.08)
        t.rect(i * 0.75 + 0.05, 2.42, 0.65, 0.48, (0.12, 0.145, 0.17), -0.05, 0.08)
        if i % 2:
            t.rect(i * 0.75 + 0.05, 0.80, 0.3, 1.55, (0.50, 0.50, 0.47), -0.05, 0.2)
        t.rect(i * 0.75 + 0.36, 0.80, 0.03, 1.55, (0.95, 0.95, 0.94), 0.0, 0.5)
    return t


def bajos():
    t = Wall(12, 4.0, 1024, 512, (0.80, 0.78, 0.74), 5)
    signs = [(0.13, 0.24, 0.36), (0.42, 0.13, 0.12), (0.16, 0.30, 0.22), (0.82, 0.80, 0.74)]
    for i in range(4):
        x = i * 3
        t.rect(x, 0, 0.35, 4, (0.86, 0.84, 0.80), 0.10)
        t.rect(x + 0.35, 0, 2.65, 0.45, (0.42, 0.41, 0.40), 0.03, 0.7)
        t.rect(x + 0.35, 0.45, 2.65, 2.45, (0.24, 0.24, 0.24), -0.05, 0.4)
        if i == 2:
            t.rect(x + 0.35, 0, 2.65, 2.9, (0.55, 0.55, 0.54), -0.08, 0.7)
            for k in range(29):
                t.shade(x + 0.35, k * 0.1, 2.65, 0.03, 0.8)
        else:
            t.pane(x + 0.45, 0.5, 1.45, 2.3)
            t.pane(x + 2.0, 0.08, 0.9, 2.72)
        t.rect(x + 0.35, 2.95, 2.65, 0.6, signs[i], 0.06, 0.6)
        t.rect(x + 0.35, 3.55, 2.65, 0.08, (0.9, 0.89, 0.86), 0.12)
    t.rect(0, 3.7, 12, 0.3, (0.90, 0.88, 0.84), 0.14)
    return t


def mips(a):
    out = [a]
    while max(out[-1].shape[:2]) > 1:
        b = out[-1]
        if b.shape[0] > 1:
            b = (b[0::2] + b[1::2]) / 2
        if b.shape[1] > 1:
            b = (b[:, 0::2] + b[:, 1::2]) / 2
        out.append(b)
    return out


def ktx2(path, a, srgb):
    """`a`: alto × ancho × 3, de 0 a 1. BC7 con todos los tamaños, comprimido con zstd."""
    levels = []
    for m in mips((a ** 2.2) if srgb else a):
        m = np.clip(m, 0, 1) ** (1 / 2.2) if srgb else m
        h, w = m.shape[:2]
        m = np.pad(m, ((0, -h % 4), (0, -w % 4), (0, 0)), "edge")
        rgba = np.concatenate([m, np.ones(m.shape[:2] + (1,))], 2)
        raw = (np.clip(rgba, 0, 1) * 255 + 0.5).astype(np.uint8)
        levels.append(etcpak.compress_bc7(raw.tobytes(), m.shape[1], m.shape[0], None))
    save(path, levels, a.shape[1], a.shape[0], srgb)


def borrow(src, path):
    """Textura del proyecto a la mitad de tamaño y, si trae varias capas, solo la primera."""
    b = src.read_bytes()
    fmt, _, w, h, _, layers, _, n, _ = struct.unpack("<9I", b[12:48])
    levels = []
    for i in range(1, n):
        at, size, raw = struct.unpack("<3Q", b[80 + 24 * i:104 + 24 * i])
        level = zstandard.ZstdDecompressor().decompress(b[at:at + size], max_output_size=raw)
        levels.append(level[:raw // max(layers, 1)])
    save(path, levels, w // 2, h // 2, fmt == 146)


def save(path, levels, w, h, srgb):
    packed = [zstandard.ZstdCompressor(19).compress(l) for l in levels]
    # Descripción básica del formato (Khronos Data Format 1.3): BC7, bloques de 4 × 4.
    dfd = struct.pack("<I", 44) + struct.pack("<IHHBBBBBBBB8B", 0, 2, 40, 134, 1, 2 if srgb else 1, 0, 3, 3, 0, 0, *([0] * 8))
    dfd += struct.pack("<HBBBBBBII", 0, 127, 0, 0, 0, 0, 0, 0, 0xFFFFFFFF)
    n = len(levels)
    at_dfd = 80 + 24 * n
    end = at_dfd + len(dfd)
    index, blob = [None] * n, b""
    for i in reversed(range(n)):
        index[i] = (end + len(blob), len(packed[i]), len(levels[i]))
        blob += packed[i]
    head = b"\xabKTX 20\xbb\r\n\x1a\n" + struct.pack("<9I", 146 if srgb else 145, 1, w, h, 0, 0, 1, n, 2)
    head += struct.pack("<4I2Q", at_dfd, len(dfd), 0, 0, 0, 0)
    path.write_bytes(head + b"".join(struct.pack("<3Q", *x) for x in index) + dfd + blob)


def normal(t):
    """Relieve a mapa de normales, con la Y hacia arriba como en glTF."""
    k = t.z.shape[1] / t.w
    dx = (np.roll(t.z, -1, 1) - np.roll(t.z, 1, 1)) * k / 2
    dy = (np.roll(t.z, 1, 0) - np.roll(t.z, -1, 0)) * k / 2
    n = np.stack([-dx * 0.6, -dy * 0.6, np.ones_like(dx)], 2)
    return n / np.linalg.norm(n, axis=2, keepdims=True) / 2 + 0.5


def write_all(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for f in (ensanche, ladrillo, bloque, mirador, bajos):
        t = f()
        # Los huecos hundidos quedan algo en sombra en los bordes: se suaviza el corte de luz.
        ktx2(folder / f"{f.__name__}_albedo.ktx2", np.clip(t.c, 0, 1), True)
        ktx2(folder / f"{f.__name__}_nor.ktx2", normal(t), False)
        arm = np.stack([np.ones_like(t.rough), t.rough, np.zeros_like(t.rough)], 2)
        ktx2(folder / f"{f.__name__}_arm.ktx2", arm[::2, ::2], False)
