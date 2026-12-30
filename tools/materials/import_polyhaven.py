#!/usr/bin/env python3
"""Materiales y cielo CC0 de la Plaça d'Espanya (docs/PLAN_PLAZA_REALISTA.md).

Descarga de Poly Haven (cache en .cache/polyhaven/), prepara y comprime a
assets/materials/polyhaven/:
- `caliza`: roca clara del pedestal del monumento.
- `losas`: losas grandes de pizarra a hiladas, montadas por código con una
  pizarra continua (cada losa toma un recorte y un tono distintos).
- `asfalto`: asfalto de calle con parches y rodadas suaves.
- `acera`: baldosa de 40 cm sobre un hormigón continuo.
- `pintura`, `bus`, `tactil`, `tapa`: marcas viales gastadas, pavimento táctil y
  tapa de registro; dibujo propio, sin fuente.
- `sillar`, `revoco`: sillería y piedra lisa de fachada, sin color.
- `persiana`, `barandilla`: dibujo propio, sin fuente.
- `agua_nor`: ondas de la lámina de agua; dibujo propio, sin fuente.
- `letras_*`: inscripción del monumento; dibujo propio con Noto Serif (OFL).
- `rotulo_*`: rótulos de locales y estaciones; dibujo propio con Noto (OFL).
- `cielo_*`: cielo con nubes girado para que su sol coincida con el del
  juego, y la luz que ese cielo da a la escena (difusa y reflejos). El sol se
  recorta: su luz ya la pone el `DirectionalLight`.
Escribe `manifiesto.json` con autores, licencia y SHA-256 de las fuentes.

Uso: python3 tools/materials/import_polyhaven.py [caliza losas asfalto marcas sillar persiana agua letras rotulos carteles autobus cielo]
Requiere red, numpy, ffmpeg y KTX-Software (OC_KTX_BIN o .cache/rocketbox/).
"""
import hashlib, json, os, subprocess, sys, tempfile, urllib.request
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "materials" / "polyhaven"
CACHE = ROOT / ".cache" / "polyhaven"
HEADERS = {"User-Agent": "CityAssetFetcher/1.0"}
# Hacia el sol del juego (`setup` en city_app/src/main.rs).
SUN = np.array([-250.0, 145.0, 215.0]) / np.linalg.norm([-250.0, 145.0, 215.0])
LUM = np.array([0.2126, 0.7152, 0.0722])


# ---------------------------------------------------------------- fuentes
def fetch(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=HEADERS), timeout=90) as r:
        return r.read()


def cached(path, url):
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(fetch(url))
    return path


def asset(pid, maps):
    """{mapa: ruta} y la ficha de procedencia. `maps`: {mapa: (res, ext)}."""
    d = CACHE / pid
    files = json.loads(cached(d / "files.json", f"https://api.polyhaven.com/files/{pid}").read_text())
    info = json.loads(cached(d / "info.json", f"https://api.polyhaven.com/info/{pid}").read_text())
    paths = {}
    for m, (res, ext) in maps.items():
        url = files[m][res][ext]["url"]
        paths[m] = cached(d / url.rsplit("/", 1)[1], url)
    return paths, {
        "polyhaven_id": pid, "url": f"https://polyhaven.com/a/{pid}", "license": "CC0",
        "authors": info.get("authors", {}),
        "source_sha256": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in paths.values()},
    }


# ---------------------------------------------------------------- imágenes
def read_rgb(path, size=None):
    """Imagen de 8 bits en [0, 1], tal cual (sin quitar la curva sRGB)."""
    vf = ["-vf", f"scale={size}:{size}:flags=area"] if size else []
    head = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=width,height", "-of", "csv=p=0", str(path)],
                          capture_output=True, text=True, check=True).stdout.strip().split(",")
    w, h = (size, size) if size else (int(head[0]), int(head[1]))
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), *vf, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(h, w, 3).astype(np.float32) / 255.0


def write_png(path, img):
    h, w, ch = img.shape
    raw = (np.clip(img, 0, 1) * 255 + 0.5).astype(np.uint8).tobytes()
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba" if ch == 4 else "rgb24", "-s", f"{w}x{h}", "-i", "-", str(path)],
                   input=raw, check=True)


def to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def ktx_dir():
    cands = [Path(os.environ["OC_KTX_BIN"])] if os.environ.get("OC_KTX_BIN") else []
    cands += sorted((ROOT / ".cache" / "rocketbox").glob("KTX-Software-*/bin"))
    for c in cands:
        if (c / "ktx").exists():
            return c
    raise SystemExit("sin ktx: instala KTX-Software o pasa OC_KTX_BIN")


def bc7(name, images, srgb, tmp):
    """Una imagen (o seis caras) a BC7 con mipmaps."""
    ktx = str(ktx_dir() / "ktx")
    pngs = []
    for i, im in enumerate(images):
        pngs.append(str(tmp / f"{name}{i}.png"))
        write_png(pngs[-1], im)
    a, b, out = tmp / f"{name}.a.ktx2", tmp / f"{name}.b.ktx2", OUT / f"{name}.ktx2"
    if images[0].shape[2] == 4:
        fmt = ["--format", "R8G8B8A8_SRGB", "--assign-tf", "srgb"]
    else:
        fmt = ["--format", "R8G8B8_SRGB", "--assign-tf", "srgb"] if srgb else ["--format", "R8G8B8_UNORM", "--assign-tf", "linear"]
    cube = ["--cubemap"] if len(images) == 6 else []
    subprocess.run([ktx, "create", *fmt, "--assign-primaries", "bt709", *cube, "--generate-mipmap",
                    "--encode", "uastc", "--uastc-quality", "1", *pngs, str(a)], check=True)
    subprocess.run([ktx, "transcode", "--target", "bc7", str(a), str(b)], check=True)
    subprocess.run([ktx, "deflate", "--zstd", "12", str(b), str(out)], check=True)
    print(f"  {out.name}: {out.stat().st_size / 1e6:.1f} MB")


def rgba16f(name, levels, tmp):
    """Cubo de coma flotante; `levels[mip][cara]` = (n, n, 3)."""
    files = []
    for m, faces in enumerate(levels):
        for f, im in enumerate(faces):
            p = tmp / f"{name}_{m}_{f}.raw"
            p.write_bytes(np.concatenate([im, np.ones_like(im[..., :1])], -1).astype("<f2").tobytes())
            files.append(str(p))
    n, out = levels[0][0].shape[0], OUT / f"{name}.ktx2"
    subprocess.run([str(ktx_dir() / "ktx"), "create", "--raw", "--format", "R16G16B16A16_SFLOAT", "--assign-tf", "linear",
                    "--assign-primaries", "bt709", "--cubemap", "--width", str(n), "--height", str(n),
                    "--levels", str(len(levels)), "--zstd", "12", *files, str(out)], check=True)
    print(f"  {out.name}: {out.stat().st_size / 1e6:.1f} MB")


# ---------------------------------------------------------------- piedra
def caliza(tmp):
    p, src = asset("worn_rock_natural_01", {"Diffuse": ("2k", "jpg"), "nor_gl": ("2k", "jpg"), "arm": ("1k", "jpg")})
    lin = to_linear(read_rgb(p["Diffuse"]))
    # La fuente es arenisca amarilla; la caliza del monumento es rosada y
    # grisácea. Se conserva el dibujo y se cambia el color medio.
    lum = (lin @ LUM)[..., None]
    mean = lin.reshape(-1, 3).mean(0)
    goal = np.array([0.36, 0.285, 0.23])
    tex = 0.55 * lin / mean + 0.45 * lum / lum.mean()
    out = np.clip(tex, 0, None) ** 1.35 * goal  # más contraste: piedra vieja a la intemperie
    bc7("caliza_albedo", [to_srgb(out)], True, tmp)
    bc7("caliza_nor", [read_rgb(p["nor_gl"])], False, tmp)
    bc7("caliza_arm", [read_rgb(p["arm"])], False, tmp)
    return [src]


# ---------------------------------------------------------------- losas
LOSAS_M = 4.8  # lado de la textura en el suelo
ROW_M = 0.6


def losas(tmp):
    p, src = asset("slate_floor_03", {"Diffuse": ("2k", "jpg"), "nor_gl": ("2k", "jpg"), "arm": ("2k", "jpg")})
    dif, nor, arm = (read_rgb(p[k]) for k in ("Diffuse", "nor_gl", "arm"))
    n, rng = 2048, np.random.default_rng(1229)
    dif = to_linear(dif) @ LUM
    dif = dif / dif.mean()
    px = n / LOSAS_M
    alb, nrm = np.zeros((n, n, 3), np.float32), np.zeros((n, n, 3), np.float32)
    rgh, ao = np.zeros((n, n), np.float32), np.ones((n, n), np.float32)
    joint, bevel = 0.006 * px, 0.012 * px
    rows = round(LOSAS_M / ROW_M)
    for r in range(rows):
        y0, y1 = round(r * n / rows), round((r + 1) * n / rows)
        # Largos de 0,6 a 1,2 m que suman justo la textura.
        cuts = [0.0]
        while LOSAS_M - cuts[-1] > 1.8:
            cuts.append(cuts[-1] + rng.choice([0.6, 0.8, 0.9, 1.0, 1.2]))
        rest = LOSAS_M - cuts[-1]
        cuts += [cuts[-1] + rest / 2, LOSAS_M] if rest > 1.2 else [LOSAS_M]
        shift = rng.integers(0, n)
        for a, b in zip(cuts, cuts[1:]):
            x0, x1 = round(a * px), round(b * px)
            h, w = y1 - y0, x1 - x0
            sy, sx = rng.integers(0, dif.shape[0] - h), rng.integers(0, dif.shape[1] - w)
            cut = np.s_[sy:sy + h, sx:sx + w]
            xs = (np.arange(x0, x1) + shift) % n
            tone = np.array([0.070, 0.077, 0.083]) * rng.uniform(0.78, 1.24) * (1 + rng.uniform(-0.05, 0.05, 3))
            # Contraste de la pizarra rebajado: pisada y pulida.
            tex = 1 + (np.clip(dif[cut], 0.3, 2.0) - 1) * 0.40
            yy, xx = np.mgrid[0:h, 0:w]
            edge = np.minimum(np.minimum(yy, h - 1 - yy), np.minimum(xx, w - 1 - xx))
            in_joint = edge < joint / 2
            c = tone * tex[..., None]
            c[in_joint] = [0.035, 0.034, 0.032]
            g = (nor[cut] * 2 - 1) * [0.30, 0.30, 1.0]
            g[..., :2] += rng.uniform(-0.012, 0.012, 2)  # nunca del todo a nivel
            near = (edge < joint / 2 + bevel) & ~in_joint
            fall = np.stack([np.where(xx == edge, -1.0, 0) + np.where(w - 1 - xx == edge, 1.0, 0),
                             np.where(yy == edge, 1.0, 0) + np.where(h - 1 - yy == edge, -1.0, 0)], -1)
            g[..., :2] += fall * near[..., None] * 0.35
            g[in_joint] = [0, 0, 1]
            g /= np.linalg.norm(g, axis=-1, keepdims=True)
            alb[y0:y1, xs], nrm[y0:y1, xs] = c, g * 0.5 + 0.5
            ro = 0.42 + rng.uniform(-0.05, 0.07) + (arm[cut][..., 1] - arm[..., 1].mean()) * 0.5
            ro[in_joint] = 0.95
            rgh[y0:y1, xs] = np.clip(ro, 0.25, 1.0)
            ao[y0:y1, xs] = np.where(in_joint, 0.55, 1.0)
    bc7("losas_albedo", [to_srgb(alb)], True, tmp)
    bc7("losas_nor", [nrm], False, tmp)
    bc7("losas_arm", [np.stack([ao, rgh, np.zeros_like(ao)], -1)], False, tmp)
    return [src]


# ---------------------------------------------------------------- calles
def tile_noise(n, cells, rng):
    """Ruido suave en [0, 1] que casa consigo mismo."""
    g = rng.random((cells, cells))
    t = np.arange(n) * cells / n
    i, f = t.astype(int), t % 1
    f = f * f * (3 - 2 * f)
    j = (i + 1) % cells
    a = g[np.ix_(i, i)] * (1 - f) + g[np.ix_(i, j)] * f
    b = g[np.ix_(j, i)] * (1 - f) + g[np.ix_(j, j)] * f
    return a * (1 - f[:, None]) + b * f[:, None]


def bumps(height, step):
    """Relieve a partir de alturas en metros (`step` = metros por píxel)."""
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * step)
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * step)
    v = np.stack([-dx, dy, np.ones_like(dx)], -1)
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def asfalto(tmp):
    # 8 m por vuelta: la fuente (4 m) dos veces, con variación grande encima
    # para que no se note la repetición en la avenida.
    p, a = asset("asphalt_04", {"Diffuse": ("2k", "jpg"), "nor_gl": ("2k", "jpg"), "arm": ("1k", "jpg")})
    n, rng = 2048, np.random.default_rng(71)
    twice = lambda im: np.tile(im, (2, 2, 1))
    lum = to_linear(twice(read_rgb(p["Diffuse"], n // 2))) @ LUM
    lum = (lum / lum.mean()) ** 1.25
    macro = 0.6 * tile_noise(n, 5, rng) + 0.4 * tile_noise(n, 13, rng)
    c = lum * (0.78 + 0.44 * macro)
    bc7("asfalto_albedo", [to_srgb(c[..., None] * np.array([0.078, 0.077, 0.076]))], True, tmp)
    bc7("asfalto_nor", [twice(read_rgb(p["nor_gl"], n // 2))], False, tmp)
    arm = twice(read_rgb(p["arm"], 512))
    arm[..., 1] = np.clip(0.80 + 0.15 * macro[::2, ::2], 0, 1)
    arm[..., 2] = 0
    bc7("asfalto_arm", [arm], False, tmp)
    # Acera: 8 x 8 baldosas de 40 cm.
    p, b = asset("concrete_floor_worn_001", {"Diffuse": ("2k", "jpg"), "nor_gl": ("2k", "jpg"), "arm": ("1k", "jpg")})
    lum = to_linear(read_rgb(p["Diffuse"], n)) @ LUM
    nor = read_rgb(p["nor_gl"], n) * 2 - 1
    t = np.arange(n) * 8 / n
    k, f = t.astype(int), t % 1
    d = np.minimum(f, 1 - f) * 0.4
    edge = np.minimum(d[:, None], d[None, :])
    tone = rng.uniform(0.86, 1.10, (8, 8))[np.ix_(k, k)]
    joint = np.clip(1 - edge / 0.005, 0, 1)
    grime = 0.86 + 0.28 * (0.5 * tile_noise(n, 4, rng) + 0.5 * tile_noise(n, 11, rng))
    c = 0.27 * (lum / lum.mean()) ** 0.9 * tone * grime * (1 - 0.6 * joint)
    nor = nor * np.array([0.6, 0.6, 1.0]) + bumps(-0.004 * joint, 3.2 / n) - np.array([0, 0, 1.0])
    nor /= np.linalg.norm(nor, axis=-1, keepdims=True)
    bc7("acera_albedo", [to_srgb(c[..., None] * np.array([1.0, 0.965, 0.92]))], True, tmp)
    bc7("acera_nor", [nor * 0.5 + 0.5], False, tmp)
    bc7("acera_arm", [np.stack([1 - 0.4 * joint, 0.70 + 0.2 * joint, np.zeros((n, n))], -1)[::2, ::2]], False, tmp)
    return [a, b]


def marcas(tmp):
    n, rng = 1024, np.random.default_rng(12)
    # Pintura: se pierde a manchas y en el grano, como en una calle con uso.
    wear = 0.5 * tile_noise(n, 9, rng) + 0.3 * tile_noise(n, 37, rng) + 0.2 * tile_noise(n, 150, rng)
    grain = tile_noise(n, 512, rng)
    alpha = np.clip((wear - 0.24) * 7 + (grain - 0.5) * 1.8, 0, 1)
    tone = 0.62 + 0.16 * tile_noise(n, 21, rng)
    white = np.repeat(to_srgb(tone)[..., None], 3, -1)
    bc7("pintura_albedo", [np.concatenate([white, alpha[..., None]], -1)], True, tmp)
    font = os.environ.get("OC_FUENTE_MARCAS", "/usr/share/fonts/noto/NotoSans-Bold.ttf")
    raw = subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "color=black:s=512x1024", "-frames:v", "1", "-vf",
                          f"drawtext=fontfile={font}:text=BUS:fontcolor=white:fontsize=236:x=(w-text_w)/2:y=(h-text_h)/2,"
                          "crop=512:230:0:397,scale=512:1024", "-f", "rawvideo", "-pix_fmt", "gray", "-"],
                         capture_output=True, check=True).stdout
    text = np.frombuffer(raw, np.uint8).reshape(1024, 512) / 255.0
    bc7("bus_albedo", [np.concatenate([white[:, :512], (text * alpha[:, :512])[..., None]], -1)], True, tmp)
    # Botones del pavimento táctil: 8 x 8 en una baldosa de 40 cm.
    m = 256
    t = (np.arange(m) + 0.5) * 8 / m % 1 - 0.5
    r = np.hypot(t[:, None], t[None, :])
    dome = np.clip((0.30 - r) / 0.10, 0, 1)
    rim = np.minimum(np.arange(m), m - 1 - np.arange(m))
    joint = np.clip(1 - np.minimum(rim[:, None], rim[None, :]) / 2.5, 0, 1)
    c = (0.62 + 0.22 * dome) * (1 - 0.5 * joint)
    bc7("tactil_albedo", [to_srgb(np.repeat(c[..., None], 3, -1))], True, tmp)
    bc7("tactil_nor", [bumps(0.004 * dome - 0.003 * joint, 0.4 / m) * 0.5 + 0.5], False, tmp)
    bc7("tactil_arm", [np.stack([1 - 0.4 * joint, np.full((m, m), 0.8), np.zeros((m, m))], -1)], False, tmp)
    # Tapa de registro redonda con dibujo antideslizante.
    q = 512
    u = (np.arange(q) + 0.5) / q * 2 - 1
    x, y = np.meshgrid(u, u)
    r = np.hypot(x, y)
    a, b = np.abs((x + y) * 7 % 1 - 0.5), np.abs((x - y) * 7 % 1 - 0.5)
    ribs = ((a < 0.17) | (b < 0.17)) & (r < 0.78)
    high = np.where(ribs | ((r > 0.84) & (r < 0.97)), 1.0, 0.0)
    c = 0.055 + 0.075 * high
    cover = np.concatenate([to_srgb(np.repeat(c[..., None], 3, -1)), (r < 0.98)[..., None].astype(float)], -1)
    bc7("tapa_albedo", [cover], True, tmp)
    bc7("tapa_nor", [bumps(0.004 * high, 0.7 / q) * 0.5 + 0.5], False, tmp)
    return []


# ---------------------------------------------------------------- fachada
def bricks(n, side_m, row_m, lengths, rng):
    """Aparejo a hiladas que casa consigo mismo: (id de pieza, distancia a la
    junta en metros, vector hacia la junta más cercana)."""
    px, rows = n / side_m, round(side_m / row_m)
    ids, edge, out = np.zeros((n, n), int), np.zeros((n, n)), np.zeros((n, n, 2))
    k = 0
    for r in range(rows):
        y0, y1 = round(r * n / rows), round((r + 1) * n / rows)
        cuts = [0.0]
        while side_m - cuts[-1] > max(lengths) * 1.5:
            cuts.append(cuts[-1] + rng.choice(lengths))
        rest = side_m - cuts[-1]
        cuts += [cuts[-1] + rest / 2, side_m] if rest > max(lengths) else [side_m]
        shift = rng.integers(0, n)
        for a, b in zip(cuts, cuts[1:]):
            h, w = y1 - y0, round(b * px) - round(a * px)
            yy, xx = np.mgrid[0:h, 0:w]
            d = np.stack([xx, w - 1 - xx, yy, h - 1 - yy])
            near = d.argmin(0)
            xs = (np.arange(w) + round(a * px) + shift) % n
            ids[y0:y1, xs], edge[y0:y1, xs] = k, d.min(0) / px
            out[y0:y1, xs] = np.array([[-1, 0], [1, 0], [0, 1], [0, -1]])[near]
            k += 1
    return ids, edge, out


def neutral(img, contrast=1.0):
    """Dibujo sin color, claro: el color lo pone el juego."""
    lum = to_linear(img) @ LUM
    return np.clip(0.72 * (lum / lum.mean()) ** contrast, 0, 1)


def sillar(tmp):
    p, src = asset("beige_wall_001", {"Diffuse": ("2k", "jpg"), "nor_gl": ("2k", "jpg"), "arm": ("2k", "jpg")})
    n, rng = 2048, np.random.default_rng(1902)
    dif, nor, arm = neutral(read_rgb(p["Diffuse"], n), 1.3), read_rgb(p["nor_gl"], n) * 2 - 1, read_rgb(p["arm"], n)
    ids, edge, out = bricks(n, 3.2, 0.40, [0.6, 0.8, 0.9], rng)
    tone = rng.uniform(0.90, 1.08, ids.max() + 1)[ids]
    joint = np.clip(1 - edge / 0.006, 0, 1)
    c = dif * tone * (1 - 0.38 * joint)
    warm = 1 + rng.uniform(-0.025, 0.025, (ids.max() + 1, 3))[ids]
    bevel = np.where((edge > 0.003) & (edge < 0.012), 0.45, 0.0)
    nor[..., :2] += out * bevel[..., None]
    nor /= np.linalg.norm(nor, axis=-1, keepdims=True)
    bc7("sillar_albedo", [to_srgb(c[..., None] * warm)], True, tmp)
    bc7("sillar_nor", [nor * 0.5 + 0.5], False, tmp)
    bc7("sillar_arm", [np.stack([1 - 0.35 * joint, np.clip(arm[..., 1], 0.6, 1), np.zeros((n, n))], -1)], False, tmp)
    # Molduras y losas: la misma piedra sin despiece.
    plain = neutral(read_rgb(p["Diffuse"], 1024), 1.3)[..., None].repeat(3, -1)
    a = read_rgb(p["arm"], 1024)
    a[..., 2] = 0
    bc7("revoco_albedo", [to_srgb(plain)], True, tmp)
    bc7("revoco_nor", [read_rgb(p["nor_gl"], 1024)], False, tmp)
    bc7("revoco_arm", [a], False, tmp)
    return [src]


def persiana(tmp):
    """Lamas de persiana mallorquina y barandilla de forja; dibujo propio."""
    n, rng = 512, np.random.default_rng(3)
    y = np.arange(n) / n * 16 % 1.0  # 16 lamas por metro
    tone = rng.uniform(0.88, 1.06, 16)[(np.arange(n) * 16 // n)]
    dark = np.where(y > 0.86, 0.22, 1.0) * (0.80 + 0.20 * (1 - y))
    c = np.repeat((0.72 * tone * dark)[:, None], n, 1) * (1 + rng.normal(0, 0.012, (1, n)))
    ny = np.where(y > 0.86, 0.0, np.where(y < 0.10, 0.6, -0.42))
    v = np.stack([np.zeros((n, n)), np.repeat(ny[:, None], n, 1), np.ones((n, n))], -1)
    v /= np.linalg.norm(v, axis=-1, keepdims=True)
    ao = np.repeat(np.where(y > 0.86, 0.35, 1.0)[:, None], n, 1)
    bc7("persiana_albedo", [to_srgb(np.repeat(c[..., None], 3, -1))], True, tmp)
    bc7("persiana_nor", [v * 0.5 + 0.5], False, tmp)
    bc7("persiana_arm", [np.stack([ao, np.full((n, n), 0.62), np.zeros((n, n))], -1)], False, tmp)
    # Barandilla: 1 m de ancho por el alto entero. Barrotes, pasamanos y una
    # voluta entre cada dos barrotes, como en la foto de la plaza.
    m = 1024
    yy, xx = np.mgrid[0:m, 0:m] / m
    cell = (xx * 8) % 1.0
    iron = (np.abs(cell - 0.5) < 0.055) | (yy < 0.045) | (np.abs(yy - 0.20) < 0.012) | (yy > 0.955)
    pair = (xx * 4) % 1.0
    for cy, r in [(0.36, 0.085), (0.74, 0.085)]:
        rad = np.hypot((pair - 0.5) / 4, yy - cy)
        iron |= np.abs(rad - r) < 0.009
        iron |= np.abs(rad - r * 0.45) < 0.008
    rgba = np.concatenate([np.full((m, m, 3), 0.8), iron[..., None].astype(float)], -1)
    bc7("barandilla_albedo", [rgba], True, tmp)
    return []


# ---------------------------------------------------------------- agua
def agua(tmp):
    n, rng = 512, np.random.default_rng(7)
    y, x = np.mgrid[0:n, 0:n] / n * 2 * np.pi
    dx, dy = np.zeros((n, n)), np.zeros((n, n))
    for _ in range(48):
        k = rng.integers(-14, 15, 2)
        m = np.hypot(*k)
        if m < 2:
            continue
        ph, amp = rng.uniform(0, 2 * np.pi), 1.0 / m ** 1.1
        s = np.cos(k[0] * x + k[1] * y + ph) * amp
        dx, dy = dx + s * k[0], dy + s * k[1]
    f = 0.035 / np.hypot(dx, dy).std()
    v = np.stack([-dx * f, dy * f, np.ones((n, n))], -1)
    v /= np.linalg.norm(v, axis=-1, keepdims=True)
    bc7("agua_nor", [v * 0.5 + 0.5], False, tmp)
    return []


# ---------------------------------------------------------------- letras
def letras(tmp):
    """Letras de metal del monumento, blancas con transparencia. Textos leídos
    en las fotos de docs/PLAZA_FASE0.md; de la última línea del sur solo se
    ve «CONQUIS», el resto es la lectura más probable."""
    font = os.environ.get("OC_FUENTE_LETRAS", "/usr/share/fonts/noto/NotoSerif-Black.ttf")
    w, h = 1280, 792  # 4,2 x 2,6 m
    for name, lines in {"letras_sur": [("MALLORCA", 150, 150), ("AL", 120, 330), ("CONQUISTADOR", 118, 560)],
                        "letras_norte": [("31", 140, 150), ("DICIEMBRE", 140, 390), ("1229", 140, 620)]}.items():
        vf = ",".join(f"drawtext=fontfile={font}:text='{t}':fontcolor=white:fontsize={s}:x=(w-text_w)/2:y={y}-text_h/2" for t, s, y in lines)
        raw = subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"color=black:s={w}x{h}", "-frames:v", "1", "-vf", vf,
                              "-f", "rawvideo", "-pix_fmt", "gray", "-"], capture_output=True, check=True).stdout
        a = np.frombuffer(raw, np.uint8).reshape(h, w, 1).astype(np.float32) / 255
        bc7(name, [np.concatenate([np.ones((h, w, 3), np.float32), a], -1)], True, tmp)
    return []


def rotulos(tmp):
    """Rótulos de locales y estaciones: fondo pintado con filete y letras.
    Dibujo propio con Noto (OFL); nombres genéricos de comercio, sin marcas."""
    base = "/usr/share/fonts/noto/"
    serif, sans, italic = base + "NotoSerif-Bold.ttf", base + "NotoSans-Bold.ttf", base + "NotoSerifDisplay-BoldItalic.ttf"
    if not Path(italic).exists():
        italic = base + "NotoSerifDisplay-Italic.ttf"
    cream, gold, white = "0xF1E7CF", "0xD9B66A", "0xF5F5F2"
    # nombre: (texto, letra, color de fondo, color de letra, ancho, alto)
    shops = [("Cafè de la Plaça", italic, "0x2A1B14", gold), ("FARMÀCIA", sans, "0x0E5A3A", white),
             ("Forn i Pastisseria", serif, "0x6B2A1C", cream), ("LLIBRERIA", serif, "0x1E3A2C", cream),
             ("Òptica", sans, "0x18324E", white), ("Flors", italic, "0x3C1E3A", cream),
             ("SABATERIA", sans, "0x22211F", gold), ("Queviures", serif, "0x7A1F1F", cream)]
    signs = {f"rotulo_{i}": (*x, 1024, 128) for i, x in enumerate(shops)}
    signs |= {"rotulo_cafe": ("Cafè", italic, "0x2A1B14", gold, 1024, 168), "rotulo_forn": ("Forn", serif, "0x1E3A2C", cream, 1024, 168),
              "rotulo_llibreria": ("Llibreria", serif, "0x18324E", cream, 1024, 168), "rotulo_xurreria": ("Xurreria", sans, "0x7A1F1F", cream, 1024, 168),
              "rotulo_terminus": ("HOSTAL TÉRMINUS", serif, "0x20201E", cream, 2048, 212),
              "rotulo_soller": ("ESTACIÓ DE SÓLLER", serif, "0x1C2B2A", cream, 2048, 168),
              "rotulo_intermodal": ("ESTACIÓ INTERMODAL", sans, "0x1B3F73", white, 2048, 260)}
    rng = np.random.default_rng(23)
    for name, (text, font, back, ink, w, h) in signs.items():
        t = max(4, h // 26)
        vf = (f"drawbox=x={2*t}:y={2*t}:w={w-4*t}:h={h-4*t}:color={ink}@0.75:t={t//2},"
              f"drawtext=fontfile={font}:text='{text}':fontcolor={ink}:fontsize={int(h*0.56)}:x=(w-text_w)/2:y=(h-max_glyph_a+max_glyph_d)/2-{h//40}")
        raw = subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"color={back}:s={w}x{h}", "-frames:v", "1", "-vf", vf,
                              "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True).stdout
        img = np.frombuffer(raw, np.uint8).reshape(h, w, 3).astype(np.float32) / 255
        # Polvo y agua: oscurece un poco hacia abajo, en vetas.
        streak = np.interp(np.arange(w), np.linspace(0, w, w // 24), rng.uniform(0, 1, w // 24))
        wear = 1 - 0.10 * streak[None, :] * np.linspace(0.2, 1, h)[:, None]
        bc7(name, [np.clip(img * wear[..., None], 0, 1)], True, tmp)
    return []


def letra(img, texts):
    """Escribe `texts` = (texto, letra, color, alto en px, x, y) sobre `img`."""
    h, w = img.shape[:2]
    vf = ",".join(f"drawtext=fontfile={f}:text='{t}':fontcolor={c}:fontsize={px}:x={x}:y={y}" for t, f, c, px, x, y in texts)
    raw = subprocess.run(["ffmpeg", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-i", "-", "-vf", vf,
                          "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], input=(np.clip(img, 0, 1) * 255).astype(np.uint8).tobytes(),
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(h, w, 3).astype(np.float32) / 255


def carteles(tmp):
    """Parada de bus: banda con el nombre, plano, horario y dos carteles.
    Dibujo propio con Noto (OFL): líneas, horas y lemas inventados."""
    base = "/usr/share/fonts/noto/"
    bold, sans, serif = base + "NotoSans-Bold.ttf", base + "NotoSans-Regular.ttf", base + "NotoSerif-Bold.ttf"
    rgb = lambda c: np.array([int(c[i:i + 2], 16) / 255 for i in (0, 2, 4)], np.float32)
    lines = ["D8343A", "2F6FB5", "3D9A50", "E08A1E", "7A4C9E"]

    def lienzo(w, h, color):
        return np.ones((h, w, 3), np.float32) * rgb(color)

    def trazo(img, pts, r, color):
        yy, xx = np.mgrid[0:img.shape[0], 0:img.shape[1]]
        d = np.full(img.shape[:2], 1e9)
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            vx, vy = x1 - x0, y1 - y0
            t = np.clip(((xx - x0) * vx + (yy - y0) * vy) / max(vx * vx + vy * vy, 1e-6), 0, 1)
            d = np.minimum(d, np.hypot(xx - x0 - t * vx, yy - y0 - t * vy))
        a = np.clip(r + 0.5 - d, 0, 1)[..., None]
        img[:] = img * (1 - a) + rgb(color) * a

    # Banda: nombre de la parada y cuadritos con las líneas, entre dos postes
    # de la marquesina (que tapan hacia los píxeles 316 y 1670).
    img = lienzo(2048, 128, "14204A")
    texts = [("Plaça d’Espanya", bold, "white", 78, 376, 18)]
    for i, c in enumerate(lines):
        img[24:104, 1050 + i * 112:1142 + i * 112] = rgb(c)
        texts.append((str((3, 5, 7, 12, 25)[i]), bold, "white", 50, f"{1096 + i * 112}-text_w/2", 34))
    bc7("rotulo_parada", [letra(img, texts)], True, tmp)

    # Plano esquemático de líneas.
    img = lienzo(640, 768, "F2F1EC")
    img[:92] = rgb("14204A")
    rng = np.random.default_rng(5)
    for _ in range(26):
        x, y = rng.uniform(20, 560), rng.uniform(110, 660)
        img[int(y):int(y + rng.uniform(20, 70)), int(x):int(x + rng.uniform(30, 110))] = rgb("E3E1D8")
    trazo(img, [(-10, 720), (180, 690), (420, 715), (660, 650)], 60, "BFD9E8")
    routes = [[(40, 160), (230, 300), (320, 400), (320, 560), (470, 660)], [(20, 420), (320, 400), (520, 300), (620, 180)],
              [(120, 640), (200, 500), (320, 400), (420, 200), (400, 110)], [(20, 260), (180, 380), (320, 400), (620, 470)],
              [(320, 400), (450, 480), (540, 600)]]
    for route, c in zip(routes, lines):
        trazo(img, route, 5, c)
        for (x0, y0), (x1, y1) in zip(route, route[1:]):
            for t in (0.33, 0.66):
                q = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
                trazo(img, [q, q], 7, "FFFFFF")
                trazo(img, [q, q], 3.5, c)
    trazo(img, [(320, 400), (320, 400)], 15, "14204A")
    trazo(img, [(320, 400), (320, 400)], 9, "FFFFFF")
    bc7("rotulo_mapa", [letra(img, [("Plànol de línies", bold, "white", 46, 28, 18), ("Sou aquí", bold, "0x14204A", 26, 344, 408)])], True, tmp)

    # Horario.
    img = lienzo(640, 768, "FBFBF8")
    img[:92] = rgb("14204A")
    texts = [("Horaris", bold, "white", 46, 28, 18)]
    for r in range(11):
        y = 116 + r * 56
        if r % 2 == 0:
            img[y:y + 56] = rgb("E9EDF3")
        c = lines[r % 5]
        img[y + 8:y + 48, 24:92] = rgb(c)
        texts.append((str((3, 5, 7, 12, 25)[r % 5]), bold, "white", 30, "58-text_w/2", y + 8))
        for k in range(5):
            texts.append((f"{6 + (r + k * 3) % 16}.{(7 * r + 13 * k) % 60:02d}", sans, "0x222222", 27, 130 + k * 100, y + 11))
    bc7("rotulo_horario", [letra(img, texts)], True, tmp)

    # Carteles de campaña genéricos.
    img = lienzo(640, 768, "1F8A8A")
    trazo(img, [(480, 230), (480, 230)], 105, "F6C945")
    trazo(img, [(-60, 640), (160, 560), (380, 620), (700, 540)], 90, "15606B")
    trazo(img, [(-60, 760), (300, 700), (700, 760)], 90, "0F4550")
    bc7("rotulo_cartel_a", [letra(img, [("Mou-te", serif, "white", 104, 40, 60), ("amb bus", serif, "white", 104, 40, 170), ("Menys cotxes, més plaça", bold, "white", 34, 40, 690)])], True, tmp)
    img = lienzo(640, 768, "F3E6CF")
    trazo(img, [(320, 400), (320, 400)], 170, "E4572E")
    trazo(img, [(270, 350), (270, 350)], 60, "F08A5D")
    trazo(img, [(330, 232), (380, 180), (450, 170)], 14, "3D7A3A")
    bc7("rotulo_cartel_b", [letra(img, [("Fruita de temporada", serif, "0x3B2A1A", 54, "(w-text_w)/2", 40), ("del camp al barri", serif, "0x3B2A1A", 40, "(w-text_w)/2", 660)])], True, tmp)
    # Tótem: cartel de arriba abajo con lo que hay alrededor de la plaza.
    img = lienzo(512, 1572, "F7F5EF")
    img[:428] = rgb("14204A")
    img[1308:1394] = rgb("1F8A8A")
    img[1394:] = rgb("14204A")
    img[36:146, 36:206] = rgb("F6C945")
    texts = [("BUS", bold, "0x14204A", 78, "121-text_w/2", 40), ("Plaça", serif, "white", 92, 36, 202), ("d’Espanya", serif, "white", 78, 36, 306)]
    for i, c in enumerate(lines):
        x, y = 236 + i % 3 * 84, 36 + i // 3 * 58
        img[y:y + 52, x:x + 76] = rgb(c)
        texts.append((str((3, 5, 7, 12, 25)[i]), bold, "white", 36, f"{x + 38}-text_w/2", y + 4))
    for i, (t, c) in enumerate([("Estació", "2F6FB5"), ("Mercat", "E08A1E"), ("Centre", "D8343A"), ("Parc", "3D9A50"), ("Platja", "7A4C9E")]):
        y = 488 + i * 160
        img[y:y + 100, 36:136] = rgb(c)
        q = [(62, y + 50), (110, y + 50), (92, y + 30), (110, y + 50), (92, y + 70)]
        trazo(img, q if i % 2 else [(172 - x, yy) for x, yy in q], 6, "FFFFFF")
        texts.append((t, bold, "0x222222", 62, 166, y + 8))
    texts.append(("Sou aquí", serif, "white", 62, 36, 1436))
    bc7("rotulo_totem", [letra(img, texts)], True, tmp)
    return []


def autobus(tmp):
    """Frontal del autobús: letrero luminoso de puntos y dibujo de la
    carrocería. Dibujo propio con Noto (OFL), sin marcas."""
    base = "/usr/share/fonts/noto/"
    bold = base + "NotoSans-Bold.ttf"
    rgb = lambda c: np.array([int(c[i:i + 2], 16) / 255 for i in (0, 2, 4)], np.float32)

    # Letrero: el texto a un píxel por diodo, y cada diodo un punto redondo.
    dots = letra(np.zeros((32, 170, 3), np.float32), [("25", bold, "white", 25, 14, "(h-text_h)/2"), ("Catedral", bold, "white", 23, 52, "(h-text_h)/2")])[..., 0] > 0.45
    k = 6
    yy, xx = np.mgrid[0:k, 0:k] - (k - 1) / 2
    dot = np.clip(k / 2 - np.hypot(xx, yy), 0, 1)
    glow = np.kron(dots, dot)[..., None] * rgb("FFA21A")
    off = np.kron(np.ones_like(dots), dot)[..., None] * rgb("16130F")
    img = np.zeros((196, 1024, 3), np.float32) + rgb("08090A")
    img[2:194, 2:1022] = np.maximum(img[2:194, 2:1022], np.maximum(glow, off))
    # El cristal negro sobresale un poco del letrero.
    img[:, :60] = img[:, -60:] = rgb("08090A")
    bc7("rotulo_bus_led", [img], True, tmp)

    # Frontal: dos flechas y el nombre del servicio sobre chapa blanca.
    h, w = 504, 1024
    img = np.ones((h, w, 3), np.float32) * rgb("E9EAEE")
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    for x0, c in ((70, "3FA648"), (300, "1F4FA0")):
        d = xx - x0 - np.abs(yy - 186) * 0.9
        a = np.clip(np.minimum(d, 150 - d) + 0.5, 0, 1) * np.clip(150 - np.abs(yy - 186) + 0.5, 0, 1)
        img = img * (1 - a[..., None]) + rgb(c) * a[..., None]
    img[372:468, 332:692] = rgb("1B1C1E")
    img[378:462, 338:686] = rgb("F4F4F2")
    img = letra(img, [("bus", bold, "0x1F4FA0", 170, 640, 26), ("Ciutat", bold, "0x3FA648", 84, 644, 212), ("0025 BUS", bold, "0x1B1C1E", 66, "(w-text_w)/2", 374)])
    bc7("rotulo_bus_frente", [img], True, tmp)
    return []


# ---------------------------------------------------------------- cielo
def cube_dirs(n):
    """Dirección de mundo de cada píxel, caras +X -X +Y -Y +Z -Z. Bevy lee el
    cubo con la Z cambiada de signo."""
    t = (np.arange(n) + 0.5) / n * 2 - 1
    u, v = np.meshgrid(t, t)
    o = np.ones_like(u)
    faces = [(o, -v, -u), (-o, -v, u), (u, o, v), (u, -o, -v), (u, -v, o), (-u, -v, -o)]
    d = np.stack([np.stack([x, y, -z], -1) for x, y, z in faces])
    return d / np.linalg.norm(d, axis=-1, keepdims=True)


def cube_weights(n):
    t = (np.arange(n) + 0.5) / n * 2 - 1
    u, v = np.meshgrid(t, t)
    return np.tile(((2 / n) ** 2 / (1 + u * u + v * v) ** 1.5)[None], (6, 1, 1))


def cielo(tmp):
    p, src = asset("table_mountain_1_puresky", {"hdri": ("4k", "hdr")})
    w, h = 4096, 2048
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(p["hdri"]), "-f", "rawvideo", "-pix_fmt", "gbrpf32le", "-"],
                         capture_output=True, check=True).stdout
    sky = np.frombuffer(raw, "<f4").reshape(3, h, w)[[2, 0, 1]].transpose(1, 2, 0)
    # Azimut del sol en la foto y giro para llevarlo al del juego.
    small = sky[:h // 2 // 8 * 8].reshape(h // 16, 8, w // 8, 8, 3).mean((1, 3)) @ LUM
    row, col = np.unravel_index(small.argmax(), small.shape)
    sun_u, sun_el = (col + 0.5) / (w // 8), 90 - (row + 0.5) / (h // 8) * 180
    turn = np.arctan2(SUN[0], -SUN[2]) / (2 * np.pi) + 0.5 - sun_u
    game_el = np.degrees(np.arcsin(SUN[1]))
    print(f"  sol de la foto a {sun_el:.0f} grados; el del juego, a {game_el:.0f}")

    def sample(d, box):
        img = sky if box == 1 else sky.reshape(h // box, box, w // box, box, 3).mean((1, 3))
        hh, ww, _ = img.shape
        u = (np.arctan2(d[..., 0], -d[..., 2]) / (2 * np.pi) + 0.5 - turn) % 1.0 * ww - 0.5
        # El sol de la foto está más bajo que el del juego: el cielo se estira
        # hacia arriba hasta que coinciden.
        el = np.interp(np.degrees(np.arcsin(np.clip(d[..., 1], -1, 1))), [-90, 0, game_el, 90], [-90, 0, sun_el, 90])
        v = np.clip((90 - el) / 180 * hh - 0.5, 0, hh - 1.001)
        x0, y0 = np.floor(u).astype(int), np.floor(v).astype(int)
        fx, fy = (u - x0)[..., None], (v - y0)[..., None]
        g = lambda yy, xx: img[yy, xx % ww]
        return (g(y0, x0) * (1 - fx) + g(y0, x0 + 1) * fx) * (1 - fy) + (g(y0 + 1, x0) * (1 - fx) + g(y0 + 1, x0 + 1) * fx) * fy

    # Fuente a baja resolución, sin sol, con la luz del cielo sobre un suelo
    # horizontal llevada a pi (radiancia media 1): la intensidad la pone el juego.
    n = 64
    d, wgt = cube_dirs(n), cube_weights(n)
    env = sample(d, 8)
    up = d[..., 1] > 0
    env = np.minimum(env, np.median((env @ LUM)[up]) * 6)
    unit = (env * (wgt * np.clip(d[..., 1], 0, 1))[..., None]).sum((0, 1, 2)) @ LUM / np.pi
    env = env / unit
    # Por debajo del horizonte, el suelo de la plaza: la mitad al sol. Una losa
    # clara (refleja un 35 %) con el sol bajo de la tarde da unas tres cuartas
    # partes del brillo medio del cielo. Es la luz rebotada que da calidez a
    # las paredes en sombra.
    ground = np.array([0.86, 0.72, 0.56])
    t = np.clip(0.5 - d[..., 1:2] / 0.08, 0, 1)
    env = env * (1 - t) + ground * t

    # Fondo visible: el valor 1 es `clip` veces la radiancia media.
    clip = 4.0
    big = cube_dirs(1024)
    faces = []

    def shoulder(v):
        """Lo más claro se comprime en vez de cortarse: cerca del sol quedan nubes y no una mancha blanca."""
        return np.where(v < 0.35, v, 0.35 + 0.6 * (1 - np.exp((0.35 - v) / 0.9)))

    haze = sample(np.stack([np.cos(np.linspace(0, 6.28, 64)), np.full(64, 0.02), np.sin(np.linspace(0, 6.28, 64))], -1), 8).mean(0) / unit
    for f in range(6):
        c = sample(big[f], 1) / unit
        k = np.clip(-big[f][..., 1:2] / 0.03 + 0.3, 0, 1)
        faces.append(to_srgb(shoulder((c * (1 - k) + haze * k) / clip)))
    bc7("cielo_fondo", faces, True, tmp)

    flat, fw, fd = env.reshape(-1, 3), wgt.reshape(-1), d.reshape(-1, 3)

    def convolve(dirs, kernel):
        out = np.zeros((*dirs.shape[:-1], 3), np.float32).reshape(-1, 3)
        q = dirs.reshape(-1, 3)
        for i in range(0, len(q), 1024):
            k = kernel(q[i:i + 1024] @ fd.T) * fw
            out[i:i + 1024] = k @ flat / k.sum(1, keepdims=True)
        return out.reshape(*dirs.shape[:-1], 3)

    rgba16f("cielo_difusa", [list(convolve(cube_dirs(16), lambda c: np.clip(c, 0, 1)))], tmp)
    mips, count = [], 6
    for m in range(count):
        dirs = cube_dirs(128 >> m)
        if m == 0:
            c = sample(dirs, 4) / unit
            k = np.clip(0.5 - dirs[..., 1:2] / 0.08, 0, 1)
            mips.append(list(np.minimum(c, 6.0) * (1 - k) + ground * k))
            continue
        a2 = (m / (count - 1)) ** 4  # rugosidad^4

        def ggx(c):
            nh2 = (1 + c) / 2  # vista = normal: el vector medio parte el ángulo
            return np.where(c > 0, c * a2 / (nh2 * (a2 - 1) + 1) ** 2, 0)
        mips.append(list(convolve(dirs, ggx)))
    rgba16f("cielo_reflejos", mips, tmp)
    return [src]


def main():
    jobs = {"caliza": caliza, "losas": losas, "asfalto": asfalto, "marcas": marcas, "sillar": sillar, "persiana": persiana, "agua": agua, "letras": letras, "rotulos": rotulos, "carteles": carteles, "autobus": autobus, "cielo": cielo}
    names = sys.argv[1:] or list(jobs)
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / "manifiesto.json"
    old = json.loads(path.read_text())["materials"] if path.exists() else {}
    for n in names:
        print(n)
        with tempfile.TemporaryDirectory() as t:
            old[n] = {"sources": jobs[n](Path(t))}
        old[n]["files"] = {f.name: hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(OUT.glob("*.ktx2"))
                           if f.name.split("_")[0] in {"sillar": ("sillar", "revoco"), "persiana": ("persiana", "barandilla"),
                                                   "asfalto": ("asfalto", "acera"), "marcas": ("pintura", "bus", "tactil", "tapa"), "rotulos": ("rotulo",), "carteles": ("rotulo",), "autobus": ("rotulo",)}.get(n, (n,))}
    path.write_text(json.dumps({
        "provenance": "Texturas y cielo de Poly Haven (https://polyhaven.com/license), CC0, preparados con "
                      "tools/materials/import_polyhaven.py. `agua` es dibujo propio, CC0.",
        "materials": dict(sorted(old.items())),
    }, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
