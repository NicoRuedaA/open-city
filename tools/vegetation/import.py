#!/usr/bin/env python3
"""Vegetación CC0 de la Plaça d'Espanya -> GLB hi/lo + texturas KTX2/BC7.

Fuente: la geometría ya procesada de la recreación web de la plaza
(`vegetacion.bin` cuantizado + texturas `veg-*`, licencias en
`assets/vegetation/README.md`): ficus escaneados Poly Haven
(island_tree_01/02/03, CC0) diezmados con copa de tarjetas de hojas
escaneadas, palmera datilera Mint (CC0) a resolución útil y topiaria
procedural con el atlas de hojas CC0. Este script la empaqueta en la
convención del proyecto (como Meshy/Poly Haven): un GLB por modelo con
nodos `<nombre>-hi`/`<nombre>-lo`, texturas externas KTX2/BC7 en
`tex/`, origen en el suelo, metros (la palmera va normalizada a 1 m de
alto y se escala al instanciar) y manifiesto con procedencia y hashes.

Después hay que pasar `tools/vegetation/hojas.py`, que rehace las hojas de los
ficus y el tronco y las palmas de la palmera.

Uso:
    python3 tools/vegetation/import.py --source <dir con vegetacion.bin y veg-*>

Requiere `ffmpeg` y `toktx`/`ktx` de KTX-Software (OC_KTX_BIN, PATH o la
caché del importador Rocketbox en `.cache/rocketbox/`).
"""

import argparse
import array
import hashlib
import json
import math
import os
import random
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

# Texturas compartidas: (archivo fuente, nombre salida, srgb, px máx).
TEXTURES = [
    ("veg-ficus-hojas.webp", "ficus_hojas_diff", True, 2048),
    ("veg-ramas.jpg", "ficus_ramas_diff", True, 1024),
    ("veg-ramas-nor.jpg", "ficus_ramas_nor", False, 512),
    ("veg-tronco0.jpg", "ficus_tronco0_diff", True, 1536),
    ("veg-tronco0-nor.jpg", "ficus_tronco0_nor", False, 768),
    ("veg-tronco1.jpg", "ficus_tronco1_diff", True, 1536),
    ("veg-tronco1-nor.jpg", "ficus_tronco1_nor", False, 768),
    ("veg-tronco2.jpg", "ficus_tronco2_diff", True, 1536),
    ("veg-tronco2-nor.jpg", "ficus_tronco2_nor", False, 768),
    ("veg-palmera.jpg", "palmera_diff", True, 1792),
    ("veg-palmera-nor.jpg", "palmera_nor", False, 1024),
    (None, "palmera_tronco_diff", True, 512),  # procedural, ver abajo
]

# Materiales: nombre -> definición con texturas por nombre de salida.
# `clamp` = atlas de hojas (sin repetición); el resto repite (UV de tronco).
def materials_for(model):
    hojas = {
        "name": "ficus_hojas",
        "pbrMetallicRoughness": {
            "baseColorTexture": "ficus_hojas_diff",
            "metallicFactor": 0.0,
            "roughnessFactor": 0.92,
        },
        "alphaMode": "MASK",
        "alphaCutoff": 0.45,
        "doubleSided": True,
        "_clamp": ["ficus_hojas_diff"],
    }
    if model.startswith("ficus"):
        v = model[-1]
        return {
            "tronco": {
                "name": f"ficus_tronco{v}",
                "pbrMetallicRoughness": {
                    "baseColorTexture": f"ficus_tronco{v}_diff",
                    "metallicFactor": 0.0,
                    "roughnessFactor": 1.0,
                },
                "normalTexture": f"ficus_tronco{v}_nor",
            },
            "ramas": {
                "name": "ficus_ramas",
                "pbrMetallicRoughness": {
                    "baseColorTexture": "ficus_ramas_diff",
                    "metallicFactor": 0.0,
                    "roughnessFactor": 1.0,
                },
                "normalTexture": "ficus_ramas_nor",
            },
            "hojas": hojas,
        }
    if model == "palmera":
        return {
            "tronco": {
                "name": "palmera_tronco",
                "pbrMetallicRoughness": {
                    "baseColorTexture": "palmera_tronco_diff",
                    "metallicFactor": 0.0,
                    "roughnessFactor": 1.0,
                },
            },
            "frondas": {
                "name": "palmera_frondas",
                "pbrMetallicRoughness": {
                    "baseColorTexture": "palmera_diff",
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.94,
                },
                "normalTexture": "palmera_nor",
            },
        }
    # seto (topiaria): mismo atlas, teñido salvia claro como los setos
    # de la foto (no verde oscuro); el núcleo opaco tapa los huecos
    # entre tarjetas (sin papel ni agujeros).
    leaf = dict(hojas)
    leaf["name"] = "seto_hojas"
    leaf["pbrMetallicRoughness"] = dict(hojas["pbrMetallicRoughness"])
    leaf["pbrMetallicRoughness"]["baseColorFactor"] = [0.50, 0.66, 0.48, 1.0]
    leaf["pbrMetallicRoughness"]["roughnessFactor"] = 0.95
    core = {
        "name": "seto_nucleo",
        "pbrMetallicRoughness": {
            "baseColorTexture": "ficus_hojas_diff",
            "baseColorFactor": [0.36, 0.50, 0.38, 1.0],
            "metallicFactor": 0.0,
            "roughnessFactor": 1.0,
        },
        "_clamp": ["ficus_hojas_diff"],
    }
    return {"nucleo": core, "hojas": leaf}


# Modelos: nombre -> partes (geometría en el .bin por nivel, material).
# hi = LOD0 del .bin, lo = LOD1 (el LOD2 web queda fuera: con dos niveles
# el cambio a 60-75 m no se nota y el total lejano sigue bajo).
MODELS = {}
for v in range(3):
    MODELS[f"ficus{v}"] = [
        (f"ficus{v}Trunk", "tronco"),
        (f"ficus{v}Branch", "ramas"),
        (f"ficus{v}Leaf", "hojas"),
    ]
MODELS["palmera"] = [("palmTrunk", "tronco"), ("palmFrond", "frondas")]
for v in range(2):
    MODELS[f"seto{v}"] = [(f"topi{v}Core", "nucleo"), (f"topi{v}Leaf", "hojas")]

PROVENANCE = {
    "ficus": {
        "source": "Island Tree 01/02/03 (Poly Haven, escaneado)",
        "urls": [
            "https://polyhaven.com/a/island_tree_01",
            "https://polyhaven.com/a/island_tree_02",
            "https://polyhaven.com/a/island_tree_03",
        ],
        "license": "CC0-1.0",
        "processing": "tronco/ramas diezmados, copa reconstruida con tarjetas "
        "de racimos de hojas escaneadas (atlas diffuse+alpha del propio "
        "modelo), proporciones de ficus mallorquín; procesado previo en la "
        "recreación web de la plaza, aquí reempaquetado a GLB hi/lo",
    },
    "palmera": {
        "source": "Date Palm Tree (Mint)",
        "urls": ["https://mint.gg/free-3d-models/date-palm-tree"],
        "license": "CC0-1.0",
        "processing": "resolución útil completa en hi, tronco adelgazado y "
        "separado con textura procedural propia de anillos/cicatrices, "
        "normalizada a 1 m de alto",
    },
    "seto": {
        "source": "Topiaria procedural propia con atlas de hojas Poly Haven CC0",
        "urls": ["https://polyhaven.com/a/island_tree_01"],
        "license": "CC0-1.0",
        "processing": "núcleo de volumen opaco + tarjetas densas de hojas, "
        "teñido salvia claro como los setos de la foto",
    },
}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def ktx_bin_dir(root):
    candidates = []
    if os.environ.get("OC_KTX_BIN"):
        candidates.append(Path(os.environ["OC_KTX_BIN"]))
    cache = root / ".cache" / "rocketbox"
    if cache.is_dir():
        candidates += sorted(cache.glob("KTX-Software-*/bin"))
    for cand in candidates:
        if (cand / "toktx").exists() and (cand / "ktx").exists():
            return cand
    raise SystemExit("sin toktx/ktx: instala KTX-Software o pasa OC_KTX_BIN")


def palm_trunk_png():
    """Textura procedural del tronco datilero (anillos y cicatrices
    romboidales), la misma receta que la recreación web. PNG 256x512
    escrito a mano para no depender de PIL."""
    w, h = 256, 512
    rnd = random.Random(31)
    px = bytearray(bytes((0x6E, 0x57, 0x3F)) * (w * h))

    def blend(x, y, rgb, a):
        x %= w
        if 0 <= y < h:
            i = (y * w + x) * 3
            for k in range(3):
                px[i + k] = int(px[i + k] * (1 - a) + rgb[k] * a)

    def ellipse(cx, cy, rx, ry, rot, rgb, a):
        cr, sr = math.cos(rot), math.sin(rot)
        r = max(rx, ry)
        for y in range(int(cy - r), int(cy + r) + 1):
            for x in range(int(cx - r), int(cx + r) + 1):
                dx, dy = x - cx, y - cy
                u = (dx * cr + dy * sr) / rx
                v = (-dx * sr + dy * cr) / ry
                if u * u + v * v <= 1.0:
                    blend(x, y, rgb, a)

    for _ in range(420):
        rgb = (84, 66, 44) if rnd.random() > 0.5 else (156, 130, 96)
        a = 0.12 + rnd.random() * (0.26 if rgb[0] == 84 else 0.20)
        pr = 14 + rnd.random() * 46
        ellipse(rnd.random() * w, rnd.random() * h, pr, pr * 0.55,
                rnd.random() * 3, rgb, a)
    for y in range(0, h, 32):
        for yy in range(y, y + 6):
            for x in range(w):
                blend(x, yy, (46, 34, 22), 0.22 + 0.3 * abs(math.sin(x * 0.11 + y)) * rnd.random())
        for yy in range(y + 6, y + 10):
            for x in range(w):
                blend(x, yy, (196, 168, 128), 0.22)
        for x in range(0, w, 32):
            cx = x + 16 + ((y // 32) % 2) * 16
            cy = y + 21
            for rgb, hw, hh, a in [
                ((70, 54, 36), 13, 10, 0.15 + rnd.random() * 0.45),
                ((182, 152, 112), 8, 6, 0.18 + rnd.random() * 0.25),
            ]:
                for yy in range(cy - hh, cy + hh + 1):
                    span = int(hw * (1 - abs(yy - cy) / hh))
                    for xx in range(cx - span, cx + span + 1):
                        blend(xx, yy, rgb, a)
    for _ in range(5200):
        x, y = int(rnd.random() * w), int(rnd.random() * h)
        v = int((rnd.random() - 0.5) * 0.2 * 255)
        i = (y * w + x) * 3
        for k in range(3):
            px[i + k] = max(0, min(255, px[i + k] + v))
    raw = b"".join(b"\x00" + bytes(px[y * w * 3:(y + 1) * w * 3])
                   for y in range(h))

    def chunk(tag, data):
        return (struct.pack(">I", len(data)) + tag + data
                + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF))

    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9))
            + chunk(b"IEND", b""))


FILTERS = {"palmera_diff": "eq=saturation=1.18:contrast=1.10:brightness=-0.05"}


def texture_to_ktx2(src_path, out_path, ktx_bin, work, max_px, srgb, vf_extra=None):
    """Imagen -> PNG (ffmpeg, reescalada) -> UASTC -> BC7 -> zstd, como
    tools/polyhaven/import.py."""
    png = work / "in_resized.png"
    uastc = work / "tex.uastc.ktx2"
    bc7 = work / "tex.bc7.ktx2"
    subprocess.run(
        ["ffmpeg", "-y", "-v", "error", "-i", str(src_path),
         "-vf", f"scale='min({max_px},iw)':'min({max_px},ih)'"
         + (f",{vf_extra}" if vf_extra else ""), str(png)],
        check=True,
    )
    head = png.read_bytes()[:24]
    width, height = struct.unpack(">II", head[16:24])
    oetf = "srgb" if srgb else "linear"
    primaries = "srgb" if srgb else "bt709"
    subprocess.run(
        [str(ktx_bin / "toktx"), "--t2", "--encode", "uastc",
         "--uastc_quality", "2", "--genmipmap",
         "--assign_oetf", oetf, "--assign_primaries", primaries,
         str(uastc), str(png)],
        check=True,
    )
    subprocess.run(
        [str(ktx_bin / "ktx"), "transcode", "--target", "bc7",
         str(uastc), str(bc7)],
        check=True,
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [str(ktx_bin / "ktx"), "deflate", "--zstd", "10",
         str(bc7), str(out_path)],
        check=True,
    )
    return width, height, int(width * height * 4 / 3)  # BC7 1 B/px + mips


class Bin:
    """vegetacion.bin: cabecera JSON + geometrías cuantizadas."""

    def __init__(self, path):
        self.data = path.read_bytes()
        hlen = struct.unpack("<I", self.data[:4])[0]
        self.header = json.loads(self.data[4:4 + hlen])
        self.base = 4 + hlen

    def geom(self, name):
        h = self.header["geoms"][name]
        buf, base, n = self.data, self.base, h["verts"]
        qp = array.array("H")
        qp.frombytes(buf[base + h["pos"]:base + h["pos"] + n * 6])
        qn = array.array("b")
        qn.frombytes(buf[base + h["nor"]:base + h["nor"] + n * 3])
        qu = array.array("H")
        qu.frombytes(buf[base + h["uv"]:base + h["uv"] + n * 4])
        pos = array.array("f", [0.0]) * (n * 3)
        nor = array.array("f", [0.0]) * (n * 3)
        uv = array.array("f", [0.0]) * (n * 2)
        for i in range(n):
            for k in range(3):
                pos[i * 3 + k] = h["mn"][k] + qp[i * 3 + k] * h["scale"][k]
                nor[i * 3 + k] = qn[i * 3 + k] / 127.0
            uv[i * 2] = h["umn"][0] + qu[i * 2] * h["uscale"][0]
            uv[i * 2 + 1] = h["umn"][1] + qu[i * 2 + 1] * h["uscale"][1]
        col = None
        if "col" in h:
            qc = buf[base + h["col"]:base + h["col"] + n * 3]
            col = array.array("f", [c / 255.0 for c in qc])
        if h.get("idx16"):
            idx = array.array("H")
            idx.frombytes(buf[base + h["idx"]:base + h["idx"] + h["tris"] * 6])
            idx = array.array("I", idx)
        else:
            idx = array.array("I")
            idx.frombytes(buf[base + h["idx"]:base + h["idx"] + h["tris"] * 12])
        if sys.byteorder == "big":  # pragma: no cover
            for a in (pos, nor, uv, idx):
                a.byteswap()
        return {"pos": pos, "nor": nor, "uv": uv, "col": col, "idx": idx,
                "verts": n, "tris": h["tris"]}


def build_glb(name, parts, mats, veg):
    """GLB con nodos <name>-hi/<name>-lo, una primitiva por parte y
    texturas externas tex/<tex>.ktx2 compartidas entre modelos."""
    bin_chunk = bytearray()
    views, accessors, meshes = [], [], []
    images, textures, tex_index = [], [], {}
    clamp = set()
    for m in mats.values():
        clamp.update(m.pop("_clamp", []))

    def add_view(data, target=None):
        while len(bin_chunk) % 4:
            bin_chunk.append(0)
        views.append({"buffer": 0, "byteOffset": len(bin_chunk),
                      "byteLength": len(data),
                      **({"target": target} if target else {})})
        bin_chunk.extend(data)
        return len(views) - 1

    def add_accessor(view, comp, count, typ, mn=None, mx=None):
        acc = {"bufferView": view, "componentType": comp,
               "count": count, "type": typ}
        if mn is not None:
            acc["min"], acc["max"] = mn, mx
        accessors.append(acc)
        return len(accessors) - 1

    def texture_ref(tex_name):
        if tex_name not in tex_index:
            images.append({"name": tex_name, "mimeType": "image/ktx2",
                           "uri": f"tex/{tex_name}.ktx2"})
            textures.append({"source": len(images) - 1,
                             "sampler": 1 if tex_name in clamp else 0})
            tex_index[tex_name] = len(textures) - 1
        return {"index": tex_index[tex_name]}

    mat_list, mat_index = [], {}
    for key, m in mats.items():
        m = json.loads(json.dumps(m))
        pbr = m["pbrMetallicRoughness"]
        pbr["baseColorTexture"] = texture_ref(pbr["baseColorTexture"])
        if "normalTexture" in m:
            m["normalTexture"] = texture_ref(m["normalTexture"])
        mat_index[key] = len(mat_list)
        mat_list.append(m)

    tris = {}
    bbox = None
    for level, suffix in [(0, "hi"), (1, "lo")]:
        prims = []
        tris[suffix] = 0
        for geom_name, mat_key in parts:
            g = veg.geom(f"{geom_name}{level}")
            tris[suffix] += g["tris"]
            pos = g["pos"]
            mn = [min(pos[k::3]) for k in range(3)]
            mx = [max(pos[k::3]) for k in range(3)]
            if suffix == "hi":
                bbox = (mn, mx) if bbox is None else (
                    [min(a, b) for a, b in zip(bbox[0], mn)],
                    [max(a, b) for a, b in zip(bbox[1], mx)])
            attrs = {
                "POSITION": add_accessor(
                    add_view(pos.tobytes(), 34962), 5126, g["verts"],
                    "VEC3", mn, mx),
                "NORMAL": add_accessor(
                    add_view(g["nor"].tobytes(), 34962), 5126, g["verts"],
                    "VEC3"),
                "TEXCOORD_0": add_accessor(
                    add_view(g["uv"].tobytes(), 34962), 5126, g["verts"],
                    "VEC2"),
            }
            if g["col"] is not None:
                col = g["col"]
                if geom_name.startswith("palmFrond"):
                    # El corazón de la copa sale pálido del atlas (banda
                    # blanca sobre el tronco): teñirlo a marrón de tronco
                    # por posición (eje central bajo la corona).
                    col = array.array("f", col)
                    for i in range(g["verts"]):
                        x, y, z = pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]
                        if y < 0.86 and x * x + z * z < 0.085 ** 2:
                            col[i * 3] *= 0.52
                            col[i * 3 + 1] *= 0.42
                            col[i * 3 + 2] *= 0.33
                attrs["COLOR_0"] = add_accessor(
                    add_view(col.tobytes(), 34962), 5126, g["verts"],
                    "VEC3")
            prims.append({
                "attributes": attrs,
                "indices": add_accessor(
                    add_view(g["idx"].tobytes(), 34963), 5125,
                    len(g["idx"]), "SCALAR"),
                "material": mat_index[mat_key],
            })
        meshes.append({"name": f"{name}-{suffix}", "primitives": prims})

    gltf = {
        "asset": {"version": "2.0", "generator": "tools/vegetation/import.py"},
        "scene": 0,
        "scenes": [{"nodes": [0, 1]}],
        "nodes": [{"name": f"{name}-hi", "mesh": 0},
                  {"name": f"{name}-lo", "mesh": 1}],
        "meshes": meshes,
        "materials": mat_list,
        "textures": textures,
        "images": images,
        "samplers": [
            {"magFilter": 9729, "minFilter": 9987,
             "wrapS": 10497, "wrapT": 10497},
            {"magFilter": 9729, "minFilter": 9987,
             "wrapS": 33071, "wrapT": 33071},
        ],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(bin_chunk)}],
    }
    json_bytes = json.dumps(gltf, separators=(",", ":")).encode()
    json_bytes += b" " * (-len(json_bytes) % 4)
    bin_padded = bytes(bin_chunk) + b"\x00" * (-len(bin_chunk) % 4)
    total = 12 + 8 + len(json_bytes) + 8 + len(bin_padded)
    glb = (struct.pack("<III", 0x46546C67, 2, total)
           + struct.pack("<II", len(json_bytes), 0x4E4F534A) + json_bytes
           + struct.pack("<II", len(bin_padded), 0x004E4942) + bin_padded)
    dims = [round(bbox[1][k] - bbox[0][k], 3) for k in range(3)]
    return glb, tris, dims, [round(v, 3) for v in bbox[0]]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--source", required=True,
                    help="directorio con vegetacion.bin y texturas veg-*")
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[2]))
    args = ap.parse_args()
    root, source = Path(args.root), Path(args.source)
    out_dir = root / "assets" / "vegetation"
    out_dir.mkdir(parents=True, exist_ok=True)
    ktx_bin = ktx_bin_dir(root)
    veg = Bin(source / "vegetacion.bin")

    source_hashes = {"vegetacion.bin": sha256(veg.data)}
    tex_entries = []
    total_gpu = 0
    for src_name, out_name, srgb, max_px in TEXTURES:
        with tempfile.TemporaryDirectory() as tmp:
            if src_name is None:
                src = Path(tmp) / "palmera_tronco.png"
                src.write_bytes(palm_trunk_png())
                source_hashes["palmera_tronco (procedural)"] = sha256(
                    src.read_bytes())
            else:
                src = source / src_name
                source_hashes[src_name] = sha256(src.read_bytes())
            w, h, gpu = texture_to_ktx2(
                src, out_dir / "tex" / f"{out_name}.ktx2", ktx_bin,
                Path(tmp), max_px, srgb, FILTERS.get(out_name))
        total_gpu += gpu
        tex_entries.append({
            "file": f"tex/{out_name}.ktx2", "source": src_name or "procedural",
            "width": w, "height": h, "gpu_bytes": gpu,
            "bytes": (out_dir / "tex" / f"{out_name}.ktx2").stat().st_size,
        })
        print(f"tex {out_name}: {w}x{h}")

    models = []
    for name, parts in MODELS.items():
        glb, tris, dims, mn = build_glb(name, parts, materials_for(name), veg)
        (out_dir / f"{name}.glb").write_bytes(glb)
        family = ("ficus" if name.startswith("ficus")
                  else "palmera" if name == "palmera" else "seto")
        models.append({
            "name": name, "file": f"{name}.glb", "bytes": len(glb),
            "sha256": sha256(glb), **PROVENANCE[family],
            "dims_m": dims, "bbox_min_m": mn,
            "hi_tris": tris["hi"], "lo_tris": tris["lo"],
        })
        print(f"{name}: hi {tris['hi']} tris, lo {tris['lo']} tris, "
              f"dims {dims}")

    manifest = {
        "provenance": "Vegetación CC0 de la Plaça d'Espanya: ficus Poly "
        "Haven island_tree_01/02/03, palmera Mint date-palm-tree y "
        "topiaria procedural con atlas CC0; geometría procesada en la "
        "recreación web de la plaza (vegetacion.bin) y reempaquetada con "
        "tools/vegetation/import.py a GLB hi/lo + KTX2/BC7. Atribución no "
        "obligatoria con CC0; queda registrada por modelo.",
        "budgets": {
            "nota": "presupuesto propio de vegetación (héroe a pie de "
            "plaza, pocas instancias y LOD por distancia); no el de "
            "muebles Poly Haven",
            "max_hi_tris": 20000,
            "max_lo_tris": 9000,
            "max_total_texture_gpu_bytes": 32000000,
        },
        "source_sha256": source_hashes,
        "texture_gpu_bytes_total": total_gpu,
        "textures": tex_entries,
        "models": models,
    }
    (out_dir / "manifiesto.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
    print(f"texturas GPU total: {total_gpu / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
