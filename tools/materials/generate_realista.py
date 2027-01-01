#!/usr/bin/env python3
"""Materiales realistas propios (CC0, Proyecto Open City), sin fotos ni red.

Cada superficie se calcula como un relieve en metros; de él salen el mapa de
relieve y la sombra de los huecos, y el color sigue a la forma (polvo en los
hoyos, cantos gastados, chorretones). Escribe en assets/materials/propios/:
- `escombro_*`: siete capas en una textura: yeso, hormigón, ladrillo, piedra,
  tierra, teja y tabla. El orden es el de `rubble::Surface`.
- `teja_*`: teja árabe. La pendiente sube hacia la derecha de la imagen.
- `mares_*`, `piedra_*`: sillería de marès y mampostería de Sóller.
- `mamposteria_*`: muro de pueblo, de piedra sin labrar y mortero; `mamposteria_vieja_*`, de piedra menuda y mortero
  comido.
- `enlosado_*`, `empedrado_*`: calles y plazas de pueblo, de losas o de cantos.
- `parque_*`, `tablas_*`, `veta_*` (chapa de mueble), `azulejo_*`, `hidraulica_*`, `pared_*`, `fachada_*`: interiores
  y enfoscado viejo de calle. Son de tono neutro: el color lo pone el juego
  (media lineal 0,8; ver `NEUTRAL`).
- `ladrillo_*`, `hormigon_*`: las mismas capas de los escombros, sueltas.
- `suelo_parque_*`: césped y tierra pisada, dos capas con su altura en el azul
  del arm. El orden es el de `lawn.wesl`.
- `lona_*`: lona de toldo, de tono neutro.
- `tienda_fondo`, `tienda_muestra`: lo que se ve tras los escaparates, una capa
  por rótulo (ver tiendas.py y `glass.wesl`).
- `suciedad_*`: hoja de 4×4 manchas de suelo con transparencia.

Uso: python3 tools/materials/generate_realista.py [escombro teja mares piedra mamposteria mamposteria_vieja suelos_de_pueblo
    suciedad interiores fachada parque lona tiendas]
Requiere numpy, ffmpeg y KTX-Software (ver import_polyhaven.py).
"""
import hashlib, json, subprocess, sys, tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import tiendas as shops
from import_polyhaven import ktx_dir, write_png

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "materials" / "propios"


# ------------------------------------------------------------ herramientas
def noise(n, lo, hi, seed, slope=1.0, stretch=(1.0, 1.0)):
    """Ruido que se repite sin costura, entre `lo` y `hi` ondas por textura.
    `stretch` alarga las manchas en (x, y). Media 0, desviación 1."""
    rng = np.random.default_rng(seed)
    f = np.fft.rfft2(rng.standard_normal((n, n)))
    fy = np.fft.fftfreq(n, 1 / n)[:, None] * stretch[1]
    fx = np.fft.rfftfreq(n, 1 / n)[None] * stretch[0]
    r = np.hypot(fx, fy)
    band = np.where(r > 0, 1 / np.maximum(r, 1e-6) ** slope, 0) * (1 - np.exp(-((r / lo) ** 4))) * np.exp(-((r / hi) ** 4))
    out = np.fft.irfft2(f * band, (n, n))
    return (out / out.std()).astype(np.float32)


def blur(a, sigma):
    n = a.shape[0]
    fy, fx = np.fft.fftfreq(n)[:, None], np.fft.rfftfreq(n)[None]
    return np.fft.irfft2(np.fft.rfft2(a) * np.exp(-2 * (np.pi * sigma) ** 2 * (fx**2 + fy**2)), a.shape).astype(np.float32)


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def grid(n):
    c = (np.arange(n, dtype=np.float32) + 0.5) / n
    return np.meshgrid(c, c)


def cells(x, y, gx, gy, seed):
    """Celdas irregulares: distancia al centro más próximo y al segundo (en
    celdas), vector al centro y un azar por celda. `x`, `y` en 0..1."""
    rng = np.random.default_rng(seed)
    jx, jy, rnd = rng.random((gy, gx)), rng.random((gy, gx)), rng.random((gy, gx))
    px, py = x * gx, y * gy
    ix, iy = np.floor(px).astype(int), np.floor(py).astype(int)
    f1, f2 = np.full(x.shape, 9.0, np.float32), np.full(x.shape, 9.0, np.float32)
    vx, vy, who = np.zeros_like(f1), np.zeros_like(f1), np.zeros_like(f1)
    for oy in (-1, 0, 1):
        for ox in (-1, 0, 1):
            cx, cy = (ix + ox) % gx, (iy + oy) % gy
            dx, dy = ix + ox + jx[cy, cx] - px, iy + oy + jy[cy, cx] - py
            d = np.hypot(dx, dy).astype(np.float32)
            near = d < f1
            f2 = np.where(near, f1, np.minimum(f2, d))
            f1 = np.where(near, d, f1)
            vx, vy, who = np.where(near, dx, vx), np.where(near, dy, vy), np.where(near, rnd[cy, cx], who)
    return f1, f2, vx, vy, who.astype(np.float32)


def rgb(*c):
    return np.array(c, np.float32)


def mix(a, b, t):
    return a + (b - a) * t[..., None]


def pick(palette, who):
    """Color de la paleta según el azar de cada pieza, con paso suave."""
    p = np.array(palette, np.float32)
    k = who * (len(p) - 1)
    i = np.minimum(k.astype(int), len(p) - 2)
    return p[i] + (p[i + 1] - p[i]) * (k - i)[..., None]


def normal_map(h, tile_m):
    """Relieve en metros a mapa de relieve (verde hacia arriba)."""
    k = h.shape[0] / tile_m / 2
    dx, dy = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * k, (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * k
    v = np.stack([-dx, dy, np.ones_like(h)], -1)
    return v / np.linalg.norm(v, axis=-1, keepdims=True) * 0.5 + 0.5


def hollow(h, tile_m, sizes=(0.004, 0.012, 0.035)):
    """Cuánto hundido está cada punto respecto a lo que le rodea, 0..1."""
    px = h.shape[0] / tile_m
    return np.clip(sum(np.clip((blur(h, s * px) - h) / (s * 0.9), 0, 1) for s in sizes) / 1.6, 0, 1)


def finish(color, h, rough, tile_m, ao=0.75):
    occ = 1 - ao * hollow(h, tile_m)
    arm = np.stack([occ, np.clip(rough, 0, 1), np.zeros_like(h)], -1)
    return np.clip(color, 0, 1), normal_map(h, tile_m), arm


def save(name, layers, tmp, arm_half=True):
    """`layers`: lista de (color, relieve, arm). Varias capas, una textura."""
    for k, (suffix, srgb) in enumerate([("albedo", True), ("nor", False), ("arm", False)]):
        images = [l[k] for l in layers]
        if suffix == "arm" and arm_half:
            images = [(i[::2, ::2] + i[1::2, ::2] + i[::2, 1::2] + i[1::2, 1::2]) / 4 for i in images]
        bc7(f"{name}_{suffix}", images, srgb, tmp)


def bc7(name, images, srgb, tmp):
    ktx, pngs = str(ktx_dir() / "ktx"), []
    for i, im in enumerate(images):
        pngs.append(str(tmp / f"{name}{i}.png"))
        write_png(pngs[-1], im)
    a, b, out = tmp / "a.ktx2", tmp / "b.ktx2", OUT / f"{name}.ktx2"
    ch = "R8G8B8A8" if images[0].shape[2] == 4 else "R8G8B8"
    layers = ["--layers", str(len(images))] if len(images) > 1 else []
    subprocess.run([ktx, "create", "--format", f"{ch}_{'SRGB' if srgb else 'UNORM'}", "--assign-tf", "srgb" if srgb else "linear",
                    "--assign-primaries", "bt709", *layers, "--generate-mipmap", "--encode", "uastc", "--uastc-quality", "1", *pngs, str(a)], check=True)
    subprocess.run([ktx, "transcode", "--target", "bc7", str(a), str(b)], check=True)
    subprocess.run([ktx, "deflate", "--zstd", "12", str(b), str(out)], check=True)
    print(f"  {out.name}: {out.stat().st_size / 1e6:.1f} MB")


# ------------------------------------------------------------ escombros
RUBBLE_M = 1.4


def yeso(n):
    """Enlucido pintado: casi liso, con picotazos, fisuras y desconchones."""
    x, y = grid(n)
    fine, mid, big = noise(n, 60, 400, 1, 0.6), noise(n, 8, 60, 2), noise(n, 2, 8, 3)
    wx, wy = x + 0.012 * mid, y + 0.012 * noise(n, 8, 60, 4)
    f1, f2, *_ = cells(wx % 1, wy % 1, 5, 5, 5)
    crack = step(0.030, 0.006, (f2 - f1) + 0.02 * np.clip(big, 0, 3))
    peel = step(1.25, 1.45, noise(n, 3, 50, 6, 1.5) + 0.05 * fine)
    pits = step(2.0, 2.6, noise(n, 60, 160, 7, 0.0))
    h = 0.0004 * mid + 0.00015 * fine - 0.0035 * peel - 0.003 * crack - 0.003 * pits
    c = rgb(0.86, 0.85, 0.83) * (1 + 0.025 * big + 0.02 * mid + 0.012 * fine)[..., None]
    c = mix(c, rgb(0.70, 0.67, 0.62) * (1 + 0.05 * fine)[..., None], peel)
    c = mix(c, rgb(0.42, 0.39, 0.36), np.clip(0.75 * crack + 0.6 * pits, 0, 1))
    return finish(c, h, 0.82 + 0.10 * peel + 0.03 * mid, RUBBLE_M)


def hormigon(n):
    """Rotura de hormigón: piedras de río en pasta gris, unas partidas, otras
    enteras y otras que han dejado su hueco."""
    x, y = grid(n)
    fine, mid, big = noise(n, 90, 480, 11, 0.4), noise(n, 10, 90, 12), noise(n, 2, 14, 13, 1.4)
    h = 0.0055 * big + 0.0016 * mid + 0.00035 * fine
    c = rgb(0.56, 0.545, 0.52) * (1 + 0.05 * big + 0.05 * mid + 0.07 * fine)[..., None]
    rough = np.full_like(h, 0.93)
    stones = [(0.40, 0.38, 0.36), (0.62, 0.58, 0.51), (0.50, 0.45, 0.39), (0.70, 0.67, 0.62), (0.45, 0.46, 0.47), (0.58, 0.47, 0.37)]
    for g, seed, keep, bump in [(95, 14, 0.50, 0.0012), (46, 15, 0.50, 0.0032), (24, 16, 0.50, 0.0065)]:
        wx, wy = (x + 0.05 / g * noise(n, g, 2.5 * g, seed + 40)) % 1, (y + 0.05 / g * noise(n, g, 2.5 * g, seed + 50)) % 1
        f1, f2, vx, vy, who = cells(wx, wy, g, g, seed)
        kind = (who * 97) % 1
        size = 0.26 + 0.22 * ((who * 31) % 1)
        inside = step(size, size - 0.07, f1) * (who < keep) * step(0.0, 0.08, f2 - f1)
        dome = np.sqrt(np.clip(1 - (f1 / size) ** 2, 0, 1))
        # Huella, piedra partida (plana, brillante) o canto entero.
        hole, split = kind < 0.24, kind > 0.62
        shape = np.where(hole, -1.1 * dome, np.where(split, 0.35 + 0.5 * vx, dome))
        h = h * (1 - 0.5 * inside) + bump * shape * inside
        tone = pick(stones, (who * 53) % 1) * (1 + 0.10 * mid + 0.05 * fine)[..., None]
        c = mix(c, np.where(hole[..., None], c * 0.80, tone), inside)
        rough = np.where(inside > 0.5, np.where(split, 0.62, np.where(hole, 0.95, 0.80)), rough)
        rim = inside * (1 - step(0.02, 0.12, size - f1))
        c = mix(c, rgb(0.66, 0.65, 0.62), 0.45 * rim)
    dust = step(0.10, 0.6, hollow(h, RUBBLE_M))
    c = mix(c, rgb(0.33, 0.315, 0.30), 0.42 * dust)
    return finish(c, h, rough, RUBBLE_M, 0.85)


def ladrillo(n):
    """Fábrica rota de ladrillo hueco: unas piezas de canto con sus huecos,
    otras macizas y partidas, y mortero entre medias."""
    x, y = grid(n)
    fine, mid, big = noise(n, 90, 480, 21, 0.4), noise(n, 10, 90, 22), noise(n, 2, 14, 23, 1.4)
    rows, cols = 16, 6
    yy = y * rows + 0.05 * mid + 0.04 * big
    row = np.floor(yy).astype(int) % rows
    xx = x * cols + 0.5 * (row % 2) + 0.012 * noise(n, 10, 90, 24)
    col = np.floor(xx).astype(int) % cols
    r = np.random.default_rng(25).random((4, rows, cols)).astype(np.float32)
    who, kind, gone, lift = (r[i][row, col] for i in range(4))
    w_m, h_m = RUBBLE_M / cols, RUBBLE_M / rows
    fu, fv = xx % 1, yy % 1
    ex, ey = np.minimum(fu, 1 - fu) * w_m, np.minimum(fv, 1 - fv) * h_m
    rag = 0.0022 * mid + 0.0010 * fine
    d = np.minimum(ex, ey) - 0.0055 + rag
    # Cantos comidos: los rincones se pierden más.
    d = np.minimum(d, np.hypot(ex, ey) - 0.012 + 2.5 * rag)
    brick = step(0.0, 0.0035, d)
    clay = pick([(0.50, 0.25, 0.17), (0.63, 0.34, 0.22), (0.70, 0.41, 0.28), (0.58, 0.29, 0.18), (0.74, 0.49, 0.35)], who)
    clay = clay * (1 + 0.07 * mid + 0.06 * fine)[..., None]
    # Vetas y piedrecillas de la arcilla cocida.
    clay = mix(clay, rgb(0.84, 0.70, 0.57), 0.6 * step(1.9, 2.5, noise(n, 60, 200, 26, 0.0)))
    clay = mix(clay, rgb(0.26, 0.16, 0.13), 0.6 * step(2.0, 2.6, noise(n, 60, 200, 27, 0.0)))
    mortar = rgb(0.60, 0.575, 0.53) * (1 + 0.05 * mid + 0.09 * fine)[..., None]
    c = mix(mortar, clay, brick)
    h = -0.004 + 0.0012 * mid + 0.0005 * fine + brick * (0.004 + 0.006 * (lift - 0.5) + 0.0022 * big)
    # Huecos del ladrillo visto de testa: dos filas de cuatro.
    hu, hv = (fu * 4) % 1, (fv * 2) % 1
    cell = np.minimum(np.minimum(hu, 1 - hu) * w_m / 4, np.minimum(hv, 1 - hv) * h_m / 2) - 0.0042 + 0.12 * rag
    hole = step(0.0, 0.0022, cell) * brick * (kind < 0.20)
    h -= 0.020 * hole
    c = mix(c, rgb(0.17, 0.095, 0.07), 0.80 * hole)
    # Piezas arrancadas: queda la cama de mortero con su huella.
    lost = brick * (gone < 0.13)
    h -= 0.013 * lost
    c = mix(c, mortar * 0.80, 0.85 * lost)
    # Mortero pegado y polvo.
    smear = step(0.9, 1.7, noise(n, 5, 90, 28, 1.3)) * (1 - hole)
    h += 0.0018 * smear
    c = mix(c, mortar * 1.04, 0.70 * smear)
    c = mix(c, rgb(0.74, 0.67, 0.60), 0.10 + 0.07 * np.clip(big, -1, 2))
    return finish(c, h, 0.90 + 0.03 * mid, RUBBLE_M, 0.9)


def roca(n):
    """Rotura de piedra caliza: facetas a golpes, vetas y grano. Tono neutro."""
    x, y = grid(n)
    fine, mid, big = noise(n, 90, 480, 31, 0.4), noise(n, 8, 90, 32, 1.2), noise(n, 2, 12, 33, 1.4)
    h = np.zeros_like(x)
    tone = np.zeros_like(x)
    for g, seed, amp in [(5, 34, 0.020), (13, 35, 0.007), (34, 36, 0.0022)]:
        wx, wy = (x + 0.12 / g * noise(n, g, 3 * g, seed + 20)) % 1, (y + 0.12 / g * noise(n, g, 3 * g, seed + 30)) % 1
        f1, f2, vx, vy, who = cells(wx, wy, g, g, seed)
        a = who * 2 * np.pi * 7
        # Cada faceta es un plano inclinado hacia un lado al azar.
        h += amp * (0.8 * (np.cos(a) * vx + np.sin(a) * vy) * step(0, 0.22, f2 - f1) + 0.5 * f1)
        tone += (who - 0.5) * 0.10
    h += 0.0012 * mid + 0.0004 * fine
    vein = step(0.10, 0.02, np.abs(noise(n, 2, 20, 37, 1.7)))
    c = rgb(0.76, 0.745, 0.72) * (1 + tone + 0.05 * mid + 0.055 * fine + 0.03 * big)[..., None]
    c = mix(c, rgb(0.90, 0.88, 0.84), 0.5 * vein)
    c = mix(c, rgb(0.60, 0.50, 0.38), 0.30 * step(0.6, 1.8, noise(n, 3, 40, 38, 1.4)))
    c = mix(c, rgb(0.40, 0.37, 0.34), 0.45 * step(0.12, 0.7, hollow(h, RUBBLE_M)))
    return finish(c, h, 0.86 - 0.12 * vein, RUBBLE_M, 0.8)


def tierra(n):
    """Tierra removida: terrones, chinas y raicillas. Tono neutro."""
    x, y = grid(n)
    fine, mid, big = noise(n, 90, 480, 41, 0.3), noise(n, 10, 90, 42, 0.8), noise(n, 2, 12, 43, 1.3)
    h = 0.006 * big + 0.003 * mid + 0.0008 * fine
    c = rgb(0.60, 0.52, 0.43) * (1 + 0.08 * big + 0.09 * mid + 0.09 * fine)[..., None]
    for g, seed, keep, bump in [(80, 44, 0.8, 0.0025), (36, 45, 0.55, 0.006), (18, 46, 0.35, 0.010)]:
        wx, wy = (x + 0.16 / g * noise(n, g, 6 * g, seed + 20)) % 1, (y + 0.16 / g * noise(n, g, 6 * g, seed + 30)) % 1
        f1, f2, _, _, who = cells(wx, wy, g, g, seed)
        size = 0.30 + 0.25 * ((who * 31) % 1)
        inside = step(size, size - 0.12, f1) * (who < keep)
        h += bump * np.sqrt(np.clip(1 - (f1 / size) ** 2, 0, 1)) * inside
        stone = ((who * 97) % 1 < 0.14)[..., None]
        c = np.where(stone & (inside > 0.5)[..., None], rgb(0.74, 0.71, 0.66) * (1 + 0.05 * fine)[..., None], c * (1 + 0.16 * (((who * 53) % 1) - 0.5) * inside)[..., None])
    root = step(0.045, 0.015, np.abs(noise(n, 4, 24, 47, 1.0))) * step(0.5, 1.2, noise(n, 3, 10, 48))
    h += 0.003 * root
    c = mix(c, rgb(0.36, 0.26, 0.18), 0.7 * root)
    c = mix(c, rgb(0.27, 0.21, 0.16), 0.55 * step(0.12, 0.7, hollow(h, RUBBLE_M)))
    return finish(c, h, 0.97 - 0.02 * mid, RUBBLE_M, 0.85)


def escombro(tmp):
    save("escombro", [f(1024) for f in (yeso, hormigon, ladrillo, roca, tierra)] + [tejado(1024, RUBBLE_M, 6, 4), madera(1024, RUBBLE_M, 10)], tmp, arm_half=False)


# ------------------------------------------------------------ teja
def tejado(n=2048, tile_m=3.6, cols=16, rows=10):
    """Teja árabe vieja: canal y cobija, solape, tonos mezclados y líquenes."""
    x, y = grid(n)
    fine, mid, big = noise(n, 200, 950, 51, 0.4), noise(n, 20, 200, 52), noise(n, 3, 20, 53, 1.2)
    rng = np.random.default_rng(54)
    shift, turn = rng.normal(0, 0.035, (2, rows, cols)), rng.normal(0, 0.030, (2, rows, cols))
    who = rng.random((2, rows, cols)).astype(np.float32)
    lift = rng.normal(0, 0.0025, (2, rows, cols))
    col = np.floor(x * cols).astype(int)
    fu = x * cols - col

    def layer(k, center, half, col):
        """Una hilada: `v` baja por la pendiente, 1 en el borde visto."""
        slip = shift[k][:, col[0]].mean(0)[None, :]
        yy = y * rows + slip + 0.5 * k + 0.012 * mid
        row = np.floor(yy).astype(int) % rows
        v = yy - np.floor(yy)
        c = center + turn[k][row, col] * (v - 0.5)
        return row, v, (fu - c) / half(v)

    # Canal: cóncava, ocupa el hueco entre cobijas.
    ccol = (col + (fu > 0.5)) % cols
    row, v, _ = layer(1, 0.0, lambda v: 0.5, ccol)
    u = np.where(fu > 0.5, fu - 1, fu) / 0.36
    h_can = -0.050 + 0.040 * np.clip(u, -1, 1) ** 2 + 0.016 * v + lift[1][row, ccol]
    w_can, v_can = who[1][row, ccol], v
    # Cobija: convexa, más ancha abajo.
    row, v, u = layer(0, 0.5, lambda v: 0.335 + 0.045 * v, col)
    arch = np.sqrt(np.clip(1 - u**2, 0, 1))
    h_cob = -0.030 + 0.062 * arch + 0.018 * v + lift[0][row, col]
    over = step(1.0, 0.985, np.abs(u)) * (h_cob > h_can)
    h = np.where(over > 0.5, h_cob, h_can)
    piece, vv = np.where(over > 0.5, who[0][row, col], w_can), np.where(over > 0.5, v, v_can)
    # Desportillado del borde visto.
    chip = (vv > 0.955 - 0.03 * np.clip(noise(n, 30, 200, 55), 0, 3)) & (((piece * 41) % 1) < 0.35)
    h = h - 0.010 * chip + 0.0009 * mid + 0.00025 * fine + 0.0010 * big
    clay = pick([(0.50, 0.33, 0.25), (0.64, 0.44, 0.33), (0.72, 0.55, 0.42), (0.58, 0.39, 0.29), (0.76, 0.63, 0.50), (0.55, 0.42, 0.34), (0.67, 0.48, 0.36)], piece)
    c = clay * (1 + 0.05 * mid + 0.05 * fine + 0.05 * big)[..., None]
    # Manchas de cochura a lo largo de cada pieza.
    c = mix(c, c * rgb(0.72, 0.66, 0.62), 0.5 * step(0.4, 1.8, noise(n, 6, 60, 56, 1.0, (1.0, 0.35))))
    # Hollín y musgo donde se queda el agua; líquen en lo alto.
    wet = np.clip(1.15 * (over < 0.5) * step(0.9, 0.0, np.abs(np.where(fu > 0.5, fu - 1, fu)) / 0.36) + 0.5 * step(0.10, 0.6, hollow(h, tile_m, (0.006, 0.02))), 0, 1)
    c = mix(c, rgb(0.23, 0.20, 0.17), wet * np.clip(0.42 + 0.16 * mid + 0.12 * big, 0, 0.8))
    c = mix(c, rgb(0.30, 0.31, 0.19), wet * 0.5 * step(0.7, 1.6, noise(n, 5, 80, 57, 1.1)))
    lichen = step(2.05, 2.35, noise(n, 30, 160, 58, 0.5) + 0.35 * big)
    c = mix(c, rgb(0.72, 0.71, 0.63) * (1 + 0.08 * fine)[..., None], 0.75 * lichen)
    c = mix(c, rgb(0.72, 0.52, 0.20), 0.7 * step(2.6, 2.9, noise(n, 40, 200, 59, 0.5) + 0.3 * big))
    # Canto de barro limpio en el borde visto.
    c = mix(c, clay * 0.82, 0.7 * chip.astype(np.float32))
    h, c, rough = (np.rot90(a, -1).copy() for a in (h.astype(np.float32), c, 0.86 + 0.06 * lichen + 0.03 * mid))
    return finish(c, h, rough, tile_m, 0.95)


def teja(tmp):
    save("teja", [tejado()], tmp)


# ------------------------------------------------------------ sillería
def courses(n, tile_m, heights, widths, wobble, seed):
    """Hiladas con piezas de ancho desigual. `heights`: (mín, máx) o fijo;
    `widths` igual. Devuelve distancia a la junta, azares por pieza y posición."""
    rng = np.random.default_rng(seed)

    def cuts(total, lo, hi):
        k = max(2, round(total / ((lo + hi) / 2)))
        w = rng.uniform(lo, hi, k)
        return np.concatenate([[0], np.cumsum(w / w.sum())])

    x, y = grid(n)
    x = (x + wobble / tile_m * noise(n, 6, 60, seed + 1)) % 1
    y = (y + wobble / tile_m * noise(n, 6, 60, seed + 2)) % 1
    ys = cuts(tile_m, *heights)
    row = np.clip(np.searchsorted(ys, y, side="right") - 1, 0, len(ys) - 2)
    ey = np.minimum(y - ys[row], ys[row + 1] - y) * tile_m
    fv = (y - ys[row]) / (ys[row + 1] - ys[row])
    ex, who, fu = np.zeros_like(x), np.zeros((4,) + x.shape, np.float32), np.zeros_like(x)
    for r in range(len(ys) - 1):
        m = row == r
        xs = cuts(tile_m, *widths)
        xr = (x[m] + rng.random()) % 1
        i = np.clip(np.searchsorted(xs, xr, side="right") - 1, 0, len(xs) - 2)
        ex[m] = np.minimum(xr - xs[i], xs[i + 1] - xr) * tile_m
        fu[m] = (xr - xs[i]) / (xs[i + 1] - xs[i])
        who[:, m] = rng.random((4, len(xs) - 1))[:, i]
    return ex, ey, who, fu, fv


def rounded(ex, ey, r):
    """Distancia al borde con las esquinas redondeadas."""
    return np.where((ex < r) & (ey < r), r - np.hypot(np.maximum(r - ex, 0), np.maximum(r - ey, 0)), np.minimum(ex, ey))


def on_wall(a):
    """Las cajas del juego empiezan la textura por abajo: se guarda boca abajo."""
    return a[::-1].copy()


def mares(tmp, n=2048, tile_m=3.2):
    """Marès: arenisca dorada, porosa, con capas y cantos comidos."""
    fine, mid, big = noise(n, 200, 950, 61, 0.4), noise(n, 20, 200, 62), noise(n, 2, 16, 63, 1.3)
    ex, ey, who, fu, fv = courses(n, tile_m, (0.395, 0.405), (0.66, 0.92), 0.0012, 64)
    layers = noise(n, 20, 300, 65, 0.9, (0.10, 1.0))
    soft = step(0.45, 0.95, who[1] + 0.12 * big)
    pores = step(1.7, 2.5, noise(n, 130, 420, 66, 0.1) + 0.35 * mid + 0.7 * soft)
    caves = step(1.5, 2.3, noise(n, 14, 90, 67, 0.9, (0.55, 1.0)) + 0.9 * soft - 0.4)
    d = rounded(ex, ey, 0.014) - 0.0035 + 0.0016 * mid + 0.0025 * np.clip(big, -1, 1) * soft
    face = step(0.0, 0.009, d)
    h = -0.005 + face * (0.005 + 0.004 * (who[2] - 0.5)) + face * (0.0010 * layers * (0.5 + soft) - 0.0022 * pores - 0.0075 * caves) + 0.0006 * mid + 0.00025 * fine
    stone = pick([(0.83, 0.70, 0.49), (0.78, 0.63, 0.42), (0.88, 0.77, 0.58), (0.74, 0.60, 0.42), (0.85, 0.72, 0.52), (0.80, 0.69, 0.53)], who[0])
    c = stone * (1 + 0.035 * layers + 0.03 * mid + 0.045 * fine + 0.04 * big)[..., None]
    c = mix(c, rgb(0.90, 0.82, 0.67), 0.35 * step(0.5, 2.0, noise(n, 6, 60, 68)))
    c = mix(c, rgb(0.52, 0.39, 0.25), np.clip(0.50 * pores + 0.45 * caves, 0, 1))
    c = mix(rgb(0.80, 0.74, 0.62) * (1 + 0.04 * mid + 0.06 * fine)[..., None], c, face)
    # Agua sucia que baja y se queda bajo las juntas.
    run = step(0.7, 2.2, noise(n, 5, 70, 69, 0.8, (1.0, 0.10)) + 0.3 * big)
    c = mix(c, rgb(0.42, 0.37, 0.30), 0.30 * run)
    c = mix(c, rgb(0.36, 0.30, 0.23), 0.55 * step(0.15, 0.7, hollow(h, tile_m)))
    maps = finish(on_wall(c), on_wall(h.astype(np.float32)), on_wall(0.92 + 0.02 * mid), tile_m, 0.8)
    save("mares", [maps], tmp)


def piedra(tmp, n=2048, tile_m=3.0):
    """Mampostería concertada de Sóller: caras a golpe de maza y junta honda."""
    fine, mid, big = noise(n, 200, 950, 71, 0.4), noise(n, 20, 200, 72), noise(n, 2, 16, 73, 1.3)
    ex, ey, who, fu, fv = courses(n, tile_m, (0.20, 0.34), (0.26, 0.62), 0.0045, 74)
    d = rounded(ex, ey, 0.030) - 0.0065 + 0.0022 * mid
    face = step(0.0, 0.010, d)
    pillow = np.sqrt(np.clip(d / 0.055, 0, 1))
    x, y = grid(n)
    chisel = np.zeros_like(x)
    for g, seed, amp in [(26, 75, 0.0075), (64, 76, 0.0026)]:
        wx, wy = (x + 0.12 / g * noise(n, g, 3 * g, seed + 20)) % 1, (y + 0.12 / g * noise(n, g, 3 * g, seed + 30)) % 1
        f1, f2, vx, vy, w = cells(wx, wy, g, g, seed)
        a = w * 44
        chisel += amp * (0.9 * (np.cos(a) * vx + np.sin(a) * vy) * step(0, 0.25, f2 - f1) + 0.4 * f1)
    tilt = (who[2] - 0.5) * (fu - 0.5) + (who[3] - 0.5) * (fv - 0.5)
    h = -0.012 + 0.0012 * mid + 0.0006 * fine + face * (0.004 + 0.012 * pillow + 0.9 * chisel + 0.010 * (who[1] - 0.5) + 0.014 * tilt)
    stone = pick([(0.66, 0.60, 0.51), (0.58, 0.53, 0.46), (0.74, 0.67, 0.56), (0.62, 0.58, 0.53), (0.69, 0.58, 0.44), (0.54, 0.51, 0.47), (0.71, 0.65, 0.57)], who[0])
    c = stone * (1 + 0.05 * mid + 0.055 * fine + 0.05 * big)[..., None]
    c = mix(c, rgb(0.84, 0.80, 0.73), 0.45 * step(0.12, 0.03, np.abs(noise(n, 5, 50, 77, 1.6))) * (who[3] < 0.45))
    c = mix(c, rgb(0.62, 0.44, 0.27), 0.42 * step(0.8, 1.9, noise(n, 6, 60, 78, 1.2)))
    mortar = rgb(0.68, 0.635, 0.56) * (1 + 0.05 * mid + 0.09 * fine)[..., None]
    c = mix(mortar, c, face)
    c = mix(c, rgb(0.60, 0.60, 0.54), 0.6 * face * step(1.9, 2.3, noise(n, 40, 200, 79, 0.5) + 0.4 * big))
    run = step(0.9, 2.3, noise(n, 5, 70, 80, 0.8, (1.0, 0.10)) + 0.3 * big)
    c = mix(c, rgb(0.33, 0.30, 0.26), 0.28 * run)
    c = mix(c, rgb(0.27, 0.24, 0.20), 0.50 * step(0.15, 0.8, hollow(h, tile_m)))
    maps = finish(on_wall(c), on_wall(h.astype(np.float32)), on_wall(0.90 + 0.02 * mid), tile_m, 0.9)
    save("piedra", [maps], tmp)


def mamposteria(tmp, n=2048, tile_m=3.0):
    """Mampostería de pueblo: piedras sin labrar, grandes y pequeñas, tomadas con mucho mortero del mismo color."""
    fine, mid, big = noise(n, 200, 950, 161, 0.4), noise(n, 20, 200, 162), noise(n, 2, 14, 163, 1.3)
    x, y = grid(n)
    wx, wy = x + 0.0050 * noise(n, 8, 60, 164, 1.2), y + 0.0050 * noise(n, 8, 60, 165, 1.2)
    # Las piedras grandes, algo más anchas que altas; donde no hay, piedras pequeñas.
    a1, a2, ax, ay, aw = cells(wx % 1, wy % 1, 13, 17, 166)
    b1, b2, bx, by, bw = cells((wx + 0.31) % 1, (wy + 0.17) % 1, 27, 33, 167)
    mayor = aw < 0.62
    da, db = (a2 - a1) * 0.5 * tile_m / 15, (b2 - b1) * 0.5 * tile_m / 30
    d = np.where(mayor, da, np.minimum(db, da))
    who, other = np.where(mayor, aw / 0.62, bw), np.where(mayor, (aw * 37.0) % 1, (bw * 53.0) % 1)
    vx, vy, size = np.where(mayor, ax, bx), np.where(mayor, ay, by), np.where(mayor, 0.034, 0.017)
    # El mortero llega más o menos arriba: unas piedras asoman enteras y de otras solo se ve la cara.
    joint = 0.0062 + 0.0045 * step(-0.6, 1.4, big + 0.5 * noise(n, 6, 30, 168))
    d = d - joint + 0.0022 * mid
    face = step(0.0, 0.008, d)
    pillow = np.sqrt(np.clip(d / size, 0, 1))
    angle = other * 44
    facet = (np.cos(angle) * vx + np.sin(angle) * vy) * np.where(mayor, 1.0, 0.5)
    h = -0.004 + 0.0011 * mid + 0.0005 * fine + face * (0.003 + 0.012 * pillow * (0.6 + 0.8 * other) + 0.007 * facet)
    stone = pick([(0.74, 0.62, 0.45), (0.82, 0.72, 0.56), (0.66, 0.55, 0.41), (0.88, 0.80, 0.66), (0.71, 0.60, 0.46), (0.78, 0.66, 0.47), (0.62, 0.56, 0.47), (0.85, 0.76, 0.61)], who)
    c = stone * (1 + 0.05 * mid + 0.05 * fine + 0.04 * big + 0.10 * (other - 0.5))[..., None]
    c = mix(c, rgb(0.92, 0.87, 0.77), 0.45 * face * step(1.0, 2.2, noise(n, 14, 120, 169, 0.8)))
    mortar = rgb(0.755, 0.66, 0.51) * (1 + 0.05 * mid + 0.07 * fine + 0.05 * big)[..., None]
    c = mix(mortar, c, face)
    c = mix(c, rgb(0.56, 0.54, 0.47), 0.5 * face * step(2.0, 2.5, noise(n, 40, 200, 170, 0.5) + 0.35 * big))
    run = step(0.9, 2.4, noise(n, 6, 90, 171, 0.8, (1.0, 7.0)) + 0.3 * big)
    c = mix(c, rgb(0.42, 0.36, 0.28), 0.26 * run)
    c = mix(c, rgb(0.40, 0.31, 0.21), 0.50 * step(0.15, 0.8, hollow(h, tile_m)))
    c = mix(c, rgb(0.95, 0.90, 0.82), np.full_like(h, 0.15))
    save("mamposteria", [finish(on_wall(c), on_wall(h.astype(np.float32)), on_wall(0.93 + 0.02 * mid), tile_m, 0.85)], tmp)


def mamposteria_vieja(tmp, n=2048, tile_m=3.0):
    """Muro viejo de iglesia o de molino: piedras claras y menudas que asoman de un mortero más oscuro, comido por la
    lluvia."""
    fine, mid, big = noise(n, 200, 950, 201, 0.4), noise(n, 20, 200, 202), noise(n, 2, 14, 203, 1.3)
    x, y = grid(n)
    wx, wy = x + 0.0034 * noise(n, 9, 60, 204, 1.6), y + 0.0026 * noise(n, 9, 60, 205, 1.6)
    # Tres tamaños, todos más anchos que altos: donde no hay una piedra grande, las hay medianas, y si no, ripio.
    d, who, other = np.full_like(x, -1.0), np.zeros_like(x), np.zeros_like(x)
    vx, vy, size = np.zeros_like(x), np.zeros_like(x), np.full_like(x, 0.012)
    libre = np.ones(x.shape, bool)
    for gx, gy, seed, hay, junta, bulto in ((10, 19, 206, 0.46, 0.011, 0.034), (19, 32, 207, 0.62, 0.008, 0.022), (42, 66, 208, 0.72, 0.004, 0.011)):
        f1, f2, ax, ay, aw = cells((wx + seed * 0.137) % 1, (wy + seed * 0.071) % 1, gx, gy, seed)
        borde = (f2 - f1) * 0.5 * tile_m / (0.5 * (gx + gy)) - junta * (0.7 + 0.8 * ((aw * 29.0) % 1))
        es = libre & (aw < hay)
        d, who, other = np.where(es, borde, d), np.where(es, aw / hay, who), np.where(es, (aw * 41.0) % 1, other)
        vx, vy, size = np.where(es, ax, vx), np.where(es, ay, vy), np.where(es, bulto, size)
        libre &= ~(es & (borde > -junta * 0.5))
    d = d + 0.0010 * mid
    face = step(-0.001, 0.007, d)
    pillow = np.sqrt(np.clip(d / size, 0, 1))
    angle = other * 44
    facet = np.cos(angle) * vx + np.sin(angle) * vy
    # El mortero: grano grueso y hoyos.
    grano, hoyo = noise(n, 90, 420, 209, 0.3), step(1.25, 2.3, noise(n, 40, 190, 210, 0.6) + 0.35 * big)
    h = -0.0045 + 0.0022 * mid + 0.0010 * grano - 0.010 * hoyo
    h = h * (1 - face) + face * (0.002 + size * 0.55 * pillow * (0.7 + 0.6 * other) + 0.008 * facet * np.minimum(size / 0.022, 1) + 0.0008 * mid + 0.0005 * fine)
    stone = pick([(0.80, 0.72, 0.56), (0.70, 0.61, 0.45), (0.87, 0.81, 0.67), (0.75, 0.64, 0.45), (0.68, 0.605, 0.47), (0.83, 0.76, 0.61), (0.64, 0.585, 0.485), (0.90, 0.85, 0.73), (0.74, 0.655, 0.50)], who)
    c = stone * (1 + 0.05 * mid + 0.05 * fine + 0.03 * big + 0.10 * (other - 0.5))[..., None]
    c = mix(c, rgb(0.93, 0.89, 0.80), 0.40 * step(0.8, 2.0, noise(n, 14, 120, 211, 0.8)))
    mortar = rgb(0.690, 0.585, 0.440) * (1 + 0.07 * mid + 0.13 * grano + 0.07 * big)[..., None]
    mortar = mix(mortar, rgb(0.80, 0.72, 0.58), 0.55 * step(1.1, 2.0, noise(n, 60, 260, 212, 0.4)))
    mortar = mix(mortar, rgb(0.34, 0.27, 0.19), 0.75 * hoyo)
    c = mix(mortar, c, face)
    c = mix(c, rgb(0.44, 0.42, 0.36), 0.45 * step(1.7, 2.5, noise(n, 30, 160, 213, 0.6) + 0.45 * big))
    run = step(0.9, 2.4, noise(n, 6, 90, 214, 0.8, (1.0, 7.0)) + 0.3 * big)
    c = mix(c, rgb(0.36, 0.31, 0.24), 0.22 * run)
    c = mix(c, rgb(0.33, 0.26, 0.185), 0.55 * step(0.16, 0.85, hollow(h, tile_m)))
    save("mamposteria_vieja", [finish(on_wall(c), on_wall(h.astype(np.float32)), on_wall(0.93 + 0.02 * mid), tile_m, 0.9)], tmp)


def suelos_de_pueblo(tmp, n=2048):
    """Los dos suelos de piedra de un pueblo: `enlosado`, losas claras en hiladas rectas, y `empedrado`, cantos
    menudos tomados con mortero."""
    tile_m = 4.0
    fine, mid, big = noise(n, 200, 950, 181, 0.4), noise(n, 20, 200, 182), noise(n, 2, 16, 183, 1.3)
    ex, ey, who, fu, fv = courses(n, tile_m, (0.38, 0.52), (0.50, 1.05), 0.0016, 184)
    d = rounded(ex, ey, 0.012) - 0.0035 + 0.0010 * mid
    face = step(0.0, 0.006, d)
    tilt = (who[2] - 0.5) * (fu - 0.5) + (who[3] - 0.5) * (fv - 0.5)
    chips = step(1.6, 2.4, noise(n, 60, 300, 185, 0.4) + 0.4 * mid)
    h = -0.004 + face * (0.004 + 0.0030 * tilt + 0.0012 * (who[1] - 0.5)) + 0.00055 * mid + 0.0002 * fine - 0.0012 * chips * face
    stone = pick([(0.72, 0.66, 0.56), (0.66, 0.60, 0.51), (0.77, 0.71, 0.61), (0.62, 0.575, 0.50), (0.74, 0.665, 0.545), (0.69, 0.645, 0.575)], who[0])
    c = stone * (1 + 0.035 * mid + 0.035 * fine + 0.045 * big)[..., None]
    # El paso las aclara por el centro; en los bordes se queda lo sucio.
    c = mix(c, rgb(0.83, 0.785, 0.70), 0.30 * step(0.03, 0.18, np.minimum(ex, ey)) * step(-0.6, 1.2, big))
    c = mix(c, rgb(0.43, 0.395, 0.34), 0.34 * step(0.7, 2.0, noise(n, 5, 70, 186, 0.9)))
    c = mix(rgb(0.50, 0.455, 0.385) * (1 + 0.05 * mid + 0.07 * fine)[..., None], c, face)
    c = mix(c, rgb(0.34, 0.30, 0.25), 0.45 * step(0.15, 0.7, hollow(h, tile_m)))
    save("enlosado", [finish(c, h.astype(np.float32), 0.86 + 0.03 * mid - 0.05 * step(0.0, 1.5, big), tile_m, 0.8)], tmp)

    tile_m = 2.4
    x, y = grid(n)
    fine, mid, big = noise(n, 200, 950, 191, 0.4), noise(n, 20, 200, 192), noise(n, 2, 16, 193, 1.3)
    f1, f2, vx, vy, who = cells(x, y, 27, 27, 194)
    d = (f2 - f1) * 0.5 * tile_m / 27 - 0.0045 + 0.0008 * mid
    face = step(0.0, 0.007, d)
    dome = np.sqrt(np.clip(d / 0.030, 0, 1))
    h = -0.004 + 0.0008 * mid + 0.0003 * fine + face * (0.002 + 0.0085 * dome + 0.004 * ((who * 31) % 1 - 0.5))
    stone = pick([(0.80, 0.745, 0.655), (0.73, 0.68, 0.595), (0.86, 0.81, 0.72), (0.69, 0.65, 0.585), (0.82, 0.745, 0.63), (0.765, 0.725, 0.665)], who)
    c = stone * (1 + 0.05 * mid + 0.045 * fine + 0.05 * big)[..., None]
    c = mix(rgb(0.66, 0.60, 0.51) * (1 + 0.05 * mid + 0.09 * fine)[..., None], c, face)
    c = mix(c, rgb(0.42, 0.41, 0.31), 0.30 * (1 - face) * step(0.4, 1.6, noise(n, 6, 60, 195)))
    c = mix(c, rgb(0.40, 0.35, 0.28), 0.45 * step(0.12, 0.7, hollow(h, tile_m)))
    save("empedrado", [finish(c, h.astype(np.float32), 0.90 + 0.03 * mid - 0.06 * face, tile_m, 0.85)], tmp)


# ------------------------------------------------------------ interiores
NEUTRAL = 0.80


def neutral(c):
    """Lleva la media lineal a `NEUTRAL`: así el tinte del juego sale exacto."""
    lin = np.where(c <= 0.04045, c / 12.92, ((np.clip(c, 0, None) + 0.055) / 1.055) ** 2.4)
    lin = lin / lin.mean((0, 1)) * NEUTRAL
    # Lo que pasaría de blanco se comprime, y se vuelve a ajustar la media.
    lin = np.where(lin > 0.9, 0.9 + 0.1 * np.tanh((lin - 0.9) / 0.1), lin)
    lin = np.clip(lin * NEUTRAL / lin.mean((0, 1)), 0, 1)
    return np.where(lin <= 0.0031308, lin * 12.92, 1.055 * lin ** (1 / 2.4) - 0.055).astype(np.float32)


def planks(n, tile_m, rows, lengths, seed):
    """Tablas a lo largo de x: distancia al canto, azares por tabla y veta."""
    rng = np.random.default_rng(seed)
    x, y = grid(n)
    row = np.floor(y * rows).astype(int)
    fy = y * rows - row
    ey = np.minimum(fy, 1 - fy) * tile_m / rows
    ex, who = np.zeros_like(x), np.zeros((3,) + x.shape, np.float32)
    for r in range(rows):
        k = rng.integers(*lengths)
        w = rng.uniform(0.7, 1.3, k)
        cuts = np.concatenate([[0], np.cumsum(w / w.sum())])
        m = row == r
        xr = (x[m] + rng.random()) % 1
        i = np.clip(np.searchsorted(cuts, xr, side="right") - 1, 0, k - 1)
        ex[m] = np.minimum(xr - cuts[i], cuts[i + 1] - xr) * tile_m
        who[:, m] = rng.random((3, k))[:, i]
    # Veta: ondas a lo ancho, muy estiradas y deformadas; cada tabla, la suya.
    warp = noise(n, 2, 30, seed + 1, 1.2, (4.0, 1.0))
    # Con una sola hoja, vetas enteras: así no se nota dónde se repite.
    phase = (fy + who[0] * 9) * (5 + 5 * who[1] if rows > 1 else 12) + 0.55 * warp
    ring = 0.5 + 0.5 * np.sin(phase * 2 * np.pi)
    pore = noise(n, 60, 450, seed + 2, 0.3, (14.0, 1.0))
    return ex, ey, who, ring**2, pore


def madera(n=1024, tile_m=1.2, rows=8, upright=False, joints=True):
    """Tablas de pino con nudos y juntas abiertas. `upright`: de pie."""
    ex, ey, who, ring, pore = planks(n, tile_m, rows, (1, 3), 91)
    fine, big = noise(n, 90, 450, 94, 0.4), noise(n, 2, 14, 95, 1.2)
    x, y = grid(n)
    f1, _, _, _, k = cells(x, y, 6, rows, 96)
    knot = step(0.16, 0.05, f1 * (0.7 + 0.6 * k)) * (k < 0.22) * joints
    d = np.minimum(ex, ey)
    gap = step(0.0032, 0.0008, d) * joints
    c = pick([(0.80, 0.74, 0.68), (0.90, 0.86, 0.80), (0.70, 0.64, 0.58), (0.86, 0.78, 0.68)], who[2])
    c = c * (1 - (0.20 if joints else 0.10) * ring - 0.07 * np.clip(pore, 0, 3) + 0.02 * fine + 0.04 * big)[..., None]
    c = mix(c, rgb(0.34, 0.25, 0.18), 0.75 * knot)
    c = mix(c, rgb(0.14, 0.11, 0.09), 0.88 * gap)
    h = 0.0005 * (1 - ring) - 0.00022 * np.clip(pore, 0, 3) + 0.0012 * (who[1] - 0.5) - 0.0045 * gap
    if not joints:
        # Chapa de mueble: ni escalones entre hojas ni nudos hondos.
        h = 0.0002 * (1 - ring) - 0.0001 * np.clip(pore, 0, 3)
    rough = (0.66 if joints else 0.50) + 0.10 * ring + 0.03 * big
    if upright:
        c, h, rough = c.transpose(1, 0, 2), h.T, rough.T
    c, nor, arm = finish(c, h, rough, tile_m, 0.9)
    return neutral(c), nor, arm


def parque(n=1024, tile_m=2.0):
    """Tarima de roble barnizada, con el paso marcado."""
    ex, ey, who, ring, pore = planks(n, tile_m, 20, (2, 5), 101)
    fine, big = noise(n, 90, 450, 104, 0.4), noise(n, 2, 12, 105, 1.3)
    gap = step(0.0022, 0.0006, np.minimum(ex, ey))
    c = pick([(0.78, 0.70, 0.62), (0.92, 0.86, 0.78), (0.70, 0.61, 0.52), (0.85, 0.79, 0.72), (0.80, 0.69, 0.57)], who[2])
    c = c * (1 - 0.15 * ring - 0.06 * np.clip(pore, 0, 3) + 0.015 * fine + 0.05 * big)[..., None]
    scratch = step(2.1, 2.9, noise(n, 30, 300, 106, 0.4, (9.0, 1.0)))
    c = mix(c, rgb(0.93, 0.90, 0.86), 0.35 * scratch)
    c = mix(c, rgb(0.16, 0.12, 0.09), 0.85 * gap)
    h = 0.0006 * (who[1] - 0.5) - 0.0001 * np.clip(pore, 0, 3) - 0.0018 * gap - 0.0001 * scratch
    c, nor, arm = finish(c, h, 0.56 + 0.10 * ring + 0.06 * np.clip(big, -1, 2) + 0.2 * scratch, tile_m, 0.7)
    return neutral(c), nor, arm


def azulejo(n=1024, tile_m=2.4, k=16):
    """Azulejo blanco de 15 cm, algo abombado, con junta sucia y alguno roto."""
    x, y = grid(n)
    fine, mid, big = noise(n, 90, 450, 111, 0.4), noise(n, 8, 60, 112), noise(n, 2, 12, 113, 1.3)
    rng = np.random.default_rng(114)
    who = rng.random((3, k, k)).astype(np.float32)
    i, j = np.floor(x * k).astype(int), np.floor(y * k).astype(int)
    fx, fy = x * k - i, y * k - j
    a, b, c3 = (w[j, i] for w in who)
    d = rounded(np.minimum(fx, 1 - fx) * tile_m / k, np.minimum(fy, 1 - fy) * tile_m / k, 0.004) - 0.0013
    face = step(0.0, 0.0022, d)
    f1, f2, *_ = cells((x + 0.002 * mid) % 1, (y + 0.002 * mid) % 1, 26, 26, 115)
    broken = step(0.05, 0.01, f2 - f1) * (c3 < 0.025) * face
    c = rgb(0.93, 0.935, 0.92) * (1 + 0.05 * (a - 0.5) + 0.012 * mid)[..., None]
    grout = rgb(0.62, 0.59, 0.54) * (1 + 0.10 * big + 0.06 * fine)[..., None]
    c = mix(mix(grout, c, face), rgb(0.36, 0.33, 0.30), 0.85 * broken)
    c = mix(c, rgb(0.66, 0.60, 0.50), 0.22 * step(0.8, 2.2, big + 0.4 * mid))
    h = -0.0016 + face * 0.0016 + 0.0004 * np.sqrt(np.clip(d / 0.02, 0, 1)) + 0.0011 * ((b - 0.5) * (fx - 0.5) + (c3 - 0.5) * (fy - 0.5)) + 0.00006 * mid - 0.0010 * broken
    c, nor, arm = finish(c, h, np.where(face > 0.5, 0.13 + 0.04 * np.clip(big, 0, 2), 0.88), tile_m, 0.7)
    return neutral(c), nor, arm


def hidraulica(n=1024, tile_m=1.6, k=8):
    """Baldosa hidráulica de 20 cm: estrella de ocho puntas y cenefa."""
    x, y = grid(n)
    fine, mid, big = noise(n, 90, 450, 121, 0.4), noise(n, 8, 60, 122), noise(n, 2, 12, 123, 1.3)
    rng = np.random.default_rng(124)
    who = rng.random((3, k, k)).astype(np.float32)
    i, j = np.floor(x * k).astype(int), np.floor(y * k).astype(int)
    # Dibujo de cuatro en cuatro piezas, con el pulso de la plantilla.
    px, py = x * k + 0.006 * mid, y * k + 0.006 * noise(n, 8, 60, 125)
    u, v = np.abs((px / 2) % 1 - 0.5) * 2, np.abs((py / 2) % 1 - 0.5) * 2
    big_s, small = np.maximum(u, v), (u + v) / np.sqrt(2)
    star = np.minimum(big_s, small)
    corner = np.hypot(1 - u, 1 - v)
    paint = lambda edge, val: step(edge + 0.012, edge - 0.012, val)
    cream, rust, slate, sand = rgb(0.90, 0.86, 0.78), rgb(0.66, 0.36, 0.27), rgb(0.33, 0.38, 0.41), rgb(0.80, 0.69, 0.52)
    c = np.broadcast_to(cream, x.shape + (3,)).copy()
    c = mix(c, slate, paint(0.66, star))
    c = mix(c, cream, paint(0.59, star))
    c = mix(c, rust, paint(0.47, star))
    c = mix(c, sand, paint(0.24, np.hypot(u, v)))
    c = mix(c, slate, paint(0.09, np.hypot(u, v)))
    c = mix(c, slate, paint(0.40, corner))
    c = mix(c, sand, paint(0.31, corner))
    c = mix(c, rust, paint(0.15, corner))
    c = c * (1 + 0.10 * (who[0][j, i] - 0.5) + 0.05 * mid + 0.05 * fine + 0.03 * big)[..., None]
    # El roce aclara y borra el dibujo por zonas.
    c = mix(c, rgb(0.78, 0.74, 0.68), np.clip(0.16 + 0.12 * big + 0.10 * mid, 0, 0.5))
    fx, fy = x * k - i, y * k - j
    d = np.minimum(np.minimum(fx, 1 - fx), np.minimum(fy, 1 - fy)) * tile_m / k
    gap = step(0.0020, 0.0008, d + 0.0002 * mid)
    c = mix(c, rgb(0.36, 0.33, 0.29), 0.8 * gap)
    h = 0.0007 * (who[1][j, i] - 0.5) - 0.0014 * gap + 0.00005 * mid + 0.00003 * fine
    c, nor, arm = finish(c, h, 0.46 + 0.07 * np.clip(big, -1, 2) + 0.35 * gap, tile_m, 0.6)
    return neutral(c), nor, arm


def pared(n=1024, tile_m=4.0):
    """Pared pintada a rodillo, con fisuras, roces y cercos de humedad."""
    x, y = grid(n)
    fine, mid, big = noise(n, 110, 480, 131, 0.2), noise(n, 10, 90, 132), noise(n, 1.5, 9, 133, 1.4)
    f1, f2, *_ = cells((x + 0.030 * noise(n, 2, 9, 130, 1.5) + 0.0012 * mid) % 1, (y + 0.030 * noise(n, 2, 9, 134, 1.5)) % 1, 3, 3, 135)
    crack = step(0.008, 0.001, f2 - f1) * step(0.3, 1.2, noise(n, 2, 8, 136))
    chip = step(2.9, 3.1, noise(n, 6, 70, 137, 1.2) + 0.5 * step(0.05, 0.0, f2 - f1))
    ring = noise(n, 1.5, 14, 138, 1.6)
    damp = 0.5 * step(1.0, 2.2, ring) + 0.25 * step(0.30, 0.0, np.abs(ring - 1.15))
    c = rgb(0.92, 0.915, 0.90) * (1 + 0.014 * fine + 0.012 * mid + 0.028 * big)[..., None]
    c = mix(c, rgb(0.74, 0.66, 0.53), 0.30 * damp)
    c = mix(c, rgb(0.55, 0.52, 0.48), 0.20 * step(1.7, 2.8, noise(n, 5, 120, 139, 0.7, (4.0, 1.0))))
    c = mix(c, rgb(0.72, 0.69, 0.64), 0.85 * chip)
    c = mix(c, rgb(0.40, 0.37, 0.34), 0.45 * crack)
    h = 0.00025 * fine + 0.0005 * mid + 0.0008 * big - 0.0014 * chip - 0.0016 * crack
    c, nor, arm = finish(c, h, 0.88 + 0.06 * chip, tile_m, 0.6)
    return neutral(c), nor, arm


def interiores(tmp):
    for name, layer in [("parque", parque), ("tablas", lambda: madera(upright=True)), ("veta", lambda: madera(rows=1, upright=True, joints=False)), ("azulejo", azulejo), ("hidraulica", hidraulica), ("pared", pared)]:
        save(name, [layer()], tmp)
    for name, layer in [("ladrillo", ladrillo), ("hormigon", hormigon)]:
        c, nor, arm = layer(1024)
        save(name, [(neutral(c), nor, arm)], tmp)


def fachada(tmp, n=2048, tile_m=6.0):
    """Enfoscado de calle con años: churretes, humedad, remiendos y fisuras."""
    x, y = grid(n)
    fine, mid, big = noise(n, 200, 950, 141, 0.3), noise(n, 20, 200, 142), noise(n, 2, 14, 143, 1.4)
    f1, f2, *_ = cells((x + 0.022 * noise(n, 2, 12, 144, 1.5) + 0.0008 * mid) % 1, (y + 0.022 * noise(n, 2, 12, 145, 1.5)) % 1, 4, 4, 146)
    crack = step(0.0060, 0.001, f2 - f1) * step(0.5, 1.3, noise(n, 2, 9, 147))
    # Churretes: finos dentro de manchas anchas, siempre en vertical.
    wide, thin = noise(n, 3, 40, 148, 0.9, (1.0, 6.0)), noise(n, 20, 260, 149, 0.5, (1.0, 24.0))
    run = step(0.7, 2.9, wide + 0.45 * thin)
    pale = step(1.0, 2.6, noise(n, 4, 60, 150, 0.9, (1.0, 8.0)) + 0.4 * thin)
    patch = step(1.55, 1.62, noise(n, 1.5, 8, 151, 1.6))
    peel = step(3.0, 3.12, noise(n, 5, 90, 152, 1.3) + 0.35 * np.clip(big, 0, 2))
    c = rgb(0.92, 0.915, 0.90) * (1 + 0.030 * fine + 0.022 * mid + 0.035 * big)[..., None]
    c = mix(c, rgb(0.86, 0.85, 0.83), 0.45 * patch)
    c = mix(c, rgb(0.97, 0.96, 0.94), 0.40 * pale)
    c = mix(c, rgb(0.50, 0.47, 0.42), 0.26 * run)
    c = mix(c, rgb(0.76, 0.73, 0.68), 0.80 * peel)
    c = mix(c, rgb(0.34, 0.31, 0.28), 0.65 * crack)
    h = 0.0006 * fine + 0.0010 * mid + 0.0010 * big + 0.0012 * patch - 0.0030 * peel - 0.0030 * crack
    c, nor, arm = finish(c, h, 0.90 + 0.03 * mid, tile_m, 0.6)
    save("fachada", [(neutral(c), nor, arm)], tmp)


# ------------------------------------------------------------ parque y toldos
PARK_M = 2.4


def scatter_blades(n, tile_m, h, color, palette, count, length, width, seed, lift, lean=1.0):
    """Pinta briznas sueltas, de la más baja a la más alta, sobre `h` y `color`."""
    rng = np.random.default_rng(seed)
    px = n / tile_m
    L, w = rng.uniform(*length, count), rng.uniform(*width, count)
    a, bend = rng.random(count) * 2 * np.pi, rng.normal(0, 0.7, count)
    x, y, top = rng.random(count) * n, rng.random(count) * n, rng.uniform(0.45, 1.0, count) * lift
    tone = pick(palette, rng.random(count).astype(np.float32)) * rng.normal(1, 0.10, (count, 1)).astype(np.float32)
    along = np.linspace(0, 1, int(length[1] * px * 1.3) + 2, dtype=np.float32)
    across = np.linspace(-1, 1, max(3, int(width[1] * px * 1.6) + 1), dtype=np.float32)
    order = np.argsort(top)
    for part in np.array_split(order, max(1, count // 6000)):
        t, s = along[None, :, None], across[None, None, :]
        ang = a[part, None, None] + bend[part, None, None] * t
        r, half = L[part, None, None] * px * t * lean, w[part, None, None] * px / 2 * np.sqrt(np.clip(1 - t, 0, 1))
        ix = np.floor(x[part, None, None] + r * np.cos(ang) - s * half * np.sin(ang)).astype(np.int64) % n
        iy = np.floor(y[part, None, None] + r * np.sin(ang) + s * half * np.cos(ang)).astype(np.int64) % n
        z = (top[part, None, None] * (0.25 + 0.75 * np.sin(np.clip(t * 1.9, 0, np.pi / 2)))).astype(np.float32) * (1 - 0.18 * s * s)
        z = np.broadcast_to(z, ix.shape)
        c = tone[part][:, None, None, :] * (0.50 + 0.62 * t[..., None]) * (1 - 0.12 * np.abs(s[..., None]) + 0.06 * s[..., None])
        c = np.broadcast_to(c, (*ix.shape, 3))
        flat, z, c = (iy * n + ix).ravel(), z.ravel(), c.reshape(-1, 3)
        up = np.argsort(z, kind="stable")
        flat, z, c = flat[up], z[up], c[up]
        win = z > h.ravel()[flat]
        h.reshape(-1)[flat[win]] = z[win]
        color.reshape(-1, 3)[flat[win]] = c[win]


def with_height(layer, h):
    """La altura viaja en el azul del arm: decide quién asoma en las mezclas."""
    c, nor, arm = layer
    arm[..., 2] = np.clip(h, 0, 1)
    return c, nor, arm


def cesped(n=2048):
    """Césped segado visto desde arriba, brizna a brizna."""
    fine, mid, big = noise(n, 200, 900, 161, 0.3), noise(n, 12, 120, 162), noise(n, 1.5, 7, 163, 1.3)
    h = np.zeros((n, n), np.float32) + 0.002
    c = rgb(0.20, 0.17, 0.11) * (1 + 0.12 * fine + 0.10 * mid)[..., None]
    green = [(0.24, 0.31, 0.11), (0.33, 0.42, 0.16), (0.40, 0.49, 0.20), (0.47, 0.53, 0.25), (0.52, 0.54, 0.29)]
    straw = [(0.55, 0.47, 0.28), (0.68, 0.60, 0.38), (0.62, 0.56, 0.32)]
    scatter_blades(n, PARK_M, h, c, straw, 9000, (0.02, 0.05), (0.0020, 0.0035), 164, 0.012)
    scatter_blades(n, PARK_M, h, c, green, 95000, (0.022, 0.050), (0.0026, 0.0050), 165, 0.030)
    scatter_blades(n, PARK_M, h, c, straw, 3500, (0.02, 0.045), (0.0018, 0.0030), 166, 0.031)
    c = c * (1 + 0.07 * big + 0.05 * mid)[..., None]
    c = mix(c, c * rgb(1.12, 1.02, 0.80), 0.5 * step(0.0, 1.8, big))
    deep = hollow(h, PARK_M, (0.004, 0.012))
    c = mix(c, c * 0.45, 0.7 * deep)
    out = finish(c, blur(h, 0.8) * 0.55, 0.80 + 0.12 * deep, PARK_M, 0.8)
    return with_height(out, h / 0.031)


def tierra_parque(n=2048):
    """Tierra pisada de parque: polvo, chinas, huellas borradas y pajas."""
    x, y = grid(n)
    fine, mid, big = noise(n, 200, 900, 171, 0.3), noise(n, 14, 140, 172, 0.9), noise(n, 1.5, 9, 173, 1.4)
    h = 0.0035 * big + 0.0016 * mid + 0.0004 * fine
    c = rgb(0.56, 0.46, 0.34) * (1 + 0.045 * fine + 0.05 * mid)[..., None]
    c = mix(c, rgb(0.67, 0.58, 0.45), 0.55 * step(-0.2, 1.8, big + 0.35 * mid))
    c = mix(c, rgb(0.40, 0.31, 0.22), 0.50 * step(0.3, 2.0, -big + 0.35 * mid))
    for g, seed, keep, bump in [(150, 174, 0.40, 0.0016), (70, 175, 0.16, 0.0036), (30, 176, 0.07, 0.0075)]:
        wx, wy = (x + 0.045 / g * noise(n, g, 5 * g, seed + 20)) % 1, (y + 0.045 / g * noise(n, g, 5 * g, seed + 30)) % 1
        f1, _, _, _, who = cells(wx, wy, g, g, seed)
        size = 0.18 + 0.22 * ((who * 31) % 1)
        inside = step(size, size - 0.07, f1) * (who < keep)
        h += bump * np.sqrt(np.clip(1 - (f1 / size) ** 2, 0, 1)) * inside
        tone = pick([(0.50, 0.44, 0.36), (0.66, 0.60, 0.51), (0.76, 0.71, 0.62), (0.58, 0.47, 0.35)], (who * 97) % 1) * (1 + 0.05 * fine)[..., None]
        c = mix(c, tone, 0.85 * inside)
    level = np.clip(0.45 + h / 0.022, 0, 1)
    blades = np.zeros_like(h)
    straw = [(0.45, 0.36, 0.22), (0.64, 0.55, 0.36), (0.42, 0.43, 0.20)]
    scatter_blades(n, PARK_M, blades, c, straw, 1500, (0.015, 0.045), (0.0014, 0.0026), 177, 0.004)
    h = h + 0.5 * blades
    c = mix(c, rgb(0.27, 0.20, 0.14), 0.45 * step(0.15, 0.8, hollow(h, PARK_M)))
    return with_height(finish(c, h, 0.95 - 0.02 * mid, PARK_M, 0.8), level)


def parque_suelo(tmp):
    save("suelo_parque", [cesped(), tierra_parque()], tmp)


def lona(tmp, n=1024, tile_m=1.6):
    """Lona de toldo: trama, costuras, arrugas y chorretones de lluvia."""
    x, y = grid(n)
    fine, mid, big = noise(n, 120, 480, 181, 0.2), noise(n, 8, 90, 182), noise(n, 1.5, 8, 183, 1.4)
    k = 2 * np.pi * 256
    weave = 0.5 * np.sin(x * k) * np.cos(y * k)
    fold = noise(n, 2, 22, 184, 1.5, (1.0, 4.0))
    seam = np.abs(((x * 2 + 0.25) % 1) - 0.5) * tile_m / 2
    ridge, stitch = step(0.011, 0.008, seam), step(0.0022, 0.0008, np.abs(seam - 0.0075)) * (np.sin(y * 2 * np.pi * 160) > -0.3)
    run = step(0.8, 2.8, noise(n, 5, 60, 185, 0.8, (1.0, 9.0)) + 0.3 * mid)
    c = rgb(0.90, 0.90, 0.89) * (1 + 0.035 * weave + 0.018 * fine + 0.020 * mid + 0.035 * big)[..., None]
    c = mix(c, rgb(0.62, 0.59, 0.53), 0.26 * run + 0.18 * step(0.4, 2.2, big))
    c = mix(c, c * 0.86, 0.6 * ridge)
    c = mix(c, rgb(0.97, 0.96, 0.92), 0.5 * stitch)
    h = 0.00016 * weave + 0.0022 * fold + 0.0003 * mid + 0.0009 * ridge - 0.0004 * stitch
    c, nor, arm = finish(c, h, 0.86 + 0.03 * mid, tile_m, 0.5)
    save("lona", [(neutral(c), nor, arm)], tmp)


def tiendas(tmp):
    """Ocho tiendas tras el cristal: pared del fondo y género expuesto."""
    bc7("tienda_fondo", [shops.fondo(k).astype(np.float32) for k in range(8)], True, tmp)
    bc7("tienda_muestra", [shops.muestra(k) for k in range(8)], True, tmp)


# ------------------------------------------------------------ suciedad
def suciedad(tmp, n=512):
    """Hoja de 4×4 manchas. Por filas: aceite, grietas, chicles y goteos,
    hojas secas y roderas. Los bordes de cada celda quedan transparentes."""
    x, y = grid(n)
    px, py = x * 2 - 1, y * 2 - 1
    out = np.zeros((4 * n, 4 * n, 4), np.float32)
    rough = np.full((4 * n, 4 * n), 0.92, np.float32)
    fade = step(0.98, 0.80, np.maximum(np.abs(px), np.abs(py)))

    def put(r, k, color, alpha, rg):
        s = np.s_[r * n:(r + 1) * n, k * n:(k + 1) * n]
        out[s] = np.concatenate([np.broadcast_to(color, (n, n, 3)), np.clip(alpha * fade, 0, 1)[..., None]], -1)
        rough[s] = rg

    for k in range(4):
        s = 200 + 20 * k
        warp, fine, rng = noise(n, 2, 30, s, 1.4), noise(n, 30, 200, s + 1, 0.6), np.random.default_rng(s)
        # Aceite: un charco viejo y gotas alrededor.
        r = np.hypot(px * (1.0 + 0.3 * rng.random()), py * (1.0 + 0.3 * rng.random())) + 0.10 * warp
        a = 0.74 * step(0.62, 0.22, r) + 0.30 * step(0.80, 0.70, r) * step(0.52, 0.66, r)
        for _ in range(26):
            t, q, size = rng.random() * 6.28, rng.normal(0.55, 0.18), rng.uniform(0.010, 0.05)
            a = np.maximum(a, 0.6 * step(size, size * 0.5, np.hypot(px - q * np.cos(t), py - q * np.sin(t)) + 0.012 * warp))
        put(0, k, rgb(0.045, 0.042, 0.040), a * (0.85 + 0.12 * fine), 0.85)
        # Grietas: caminos al azar que se bifurcan.
        crack = np.full((n, n), 99.0, np.float32)
        todo = [(np.array([-0.85, rng.uniform(-0.4, 0.4)]), rng.normal(0, 0.3), 0.0062, 0)]
        while todo:
            p, ang, w, depth = todo.pop()
            for _ in range(60 if depth == 0 else 22):
                ang += rng.normal(0, 0.34) - 0.10 * ang * (depth == 0)
                q = p + 0.032 * np.array([np.cos(ang), np.sin(ang)])
                ab = q - p
                t = np.clip(((px - p[0]) * ab[0] + (py - p[1]) * ab[1]) / (ab @ ab), 0, 1)
                crack = np.minimum(crack, np.hypot(px - p[0] - t * ab[0], py - p[1] - t * ab[1]) / w)
                if depth < 2 and rng.random() < 0.10:
                    todo.append((q, ang + rng.choice([-1, 1]) * rng.uniform(0.6, 1.2), w * 0.7, depth + 1))
                p, w = q, max(w * 0.985, 0.0022)
        put(1, k, rgb(0.07, 0.065, 0.06), 0.90 * step(1.3, 0.5, crack + 0.25 * fine) + 0.16 * step(7, 1, crack), 0.95)
        # Chicles pisados (0, 1) y goteo de humedad (2, 3).
        a = np.zeros((n, n), np.float32)
        if k < 2:
            for _ in range(34):
                cx, cy, size = *rng.uniform(-0.88, 0.88, 2), rng.uniform(0.010, 0.024)
                a = np.maximum(a, rng.uniform(0.60, 0.92) * step(size, size * 0.75, np.hypot((px - cx) * rng.uniform(0.8, 1.2), py - cy) + 0.004 * warp))
            put(2, k, rgb(0.13, 0.125, 0.12), a, 0.75)
        else:
            blot = noise(n, 1.5, 24, s + 5, 1.5)
            r = np.hypot(px, py) + 0.16 * blot
            a = 0.48 * step(0.85, 0.35, r) + 0.20 * step(0.90, 0.80, r) * step(0.70, 0.84, r)
            put(2, k, rgb(0.17, 0.155, 0.135), a * (0.9 + 0.2 * warp), 0.80)
        # Hojas secas (0-2).
        if k < 3:
            col, a = np.tile(rgb(0.4, 0.3, 0.2), (n, n, 1)), np.zeros((n, n), np.float32)
            for _ in range(46 - 8 * k):
                cx, cy = np.clip(rng.normal(0, 0.42, 2), -0.88, 0.88)
                t, L = rng.random() * 6.28, rng.uniform(0.050, 0.085)
                u, v = ((px - cx) * np.cos(t) + (py - cy) * np.sin(t)) / L, (-(px - cx) * np.sin(t) + (py - cy) * np.cos(t)) / L
                v = v - 0.18 * u * u
                m = step(1.0, 0.88, np.abs(v) / np.maximum(0.44 * (1 - u * u), 1e-3)) * (np.abs(u) < 1)
                m = np.maximum(m, (np.abs(v) < 0.035) & (u > -1.45) & (u < 0))
                tone = pick([(0.46, 0.31, 0.15), (0.58, 0.44, 0.20), (0.36, 0.23, 0.13), (0.42, 0.42, 0.20)], np.full((1, 1), rng.random()))[0, 0]
                vein = step(0.07, 0.02, np.abs(v)) + 0.5 * step(0.9, 1.0, np.abs(np.sin(u * 14 + np.abs(v) * 9)))
                leaf = tone * (0.92 + 0.10 * fine + 0.22 * vein - 0.20 * (v > 0))[..., None]
                near = step(0.5, 0.0, np.hypot(u * 0.5, v - 0.25) - 0.35) * 0.30 * (1 - a)
                col = np.where((near > a)[..., None], rgb(0.05, 0.045, 0.04), col)
                a = np.maximum(a, near)
                col, a = mix(col, leaf, m), np.maximum(a, m)
            put(3, k, col, a, 0.85)
        else:
            # Rodera de frenazo, a lo largo de x.
            tread = 0.7 + 0.3 * (np.sin(py * 95) > -0.2)
            a = 0.5 * step(0.30, 0.24, np.abs(py + 0.02 * warp)) * step(-0.95, -0.1, px) * step(0.98, 0.7, px) * tread
            put(3, k, rgb(0.05, 0.05, 0.05), a * np.clip(0.75 + 0.30 * fine + 0.2 * warp, 0, 1.2), 0.7)
    out[..., :3] = np.clip(out[..., :3], 0, 1)
    bc7("suciedad_albedo", [out], True, tmp)
    bc7("suciedad_arm", [np.stack([np.ones_like(rough), rough, np.zeros_like(rough)], -1)[::4, ::4]], False, tmp)


def main():
    jobs = {"escombro": escombro, "teja": teja, "mares": mares, "piedra": piedra, "mamposteria": mamposteria, "mamposteria_vieja": mamposteria_vieja, "suelos_de_pueblo": suelos_de_pueblo, "suciedad": suciedad, "interiores": interiores, "fachada": fachada, "parque": parque_suelo, "lona": lona, "tiendas": tiendas}
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[1:] or list(jobs):
        print(name)
        with tempfile.TemporaryDirectory() as t:
            jobs[name](Path(t))
    (OUT / "manifiesto.json").write_text(json.dumps({
        "provenance": "Texturas propias del Proyecto Open City, CC0-1.0, calculadas por tools/materials/generate_realista.py sin fotos ni material de terceros.",
        "files": {f.name: hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(OUT.glob("*.ktx2"))},
    }, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
