#!/usr/bin/env python3
"""Importa la estatua ecuestre remesheada de Nico a assets/meshy/estatua.glb.

La fuente es el FBX quad de Meshy (Bronze Monarch, remesh gratuito del
2026-12-20; plan Pro, permiso comercial confirmado por Nico el
2026-12-19, como el resto de sus modelos; no es CC0) más su albedo PNG
4096². Sustituye a la ecuestre anterior (34.000 tris hi, textura
1536²) con la misma altura (4,60 m), origen y orientación diagonal,
así que la colocación en plaza.rs no cambia. Pipeline como la estatua
a pie (import_laurel.py):

1. Blender (`estatua_blender.py`): escala a 4,599 m, origen en la base
   (y=0), gira 180° en planta (la fuente trae la cabeza hacia -X/+Z,
   al revés que la ecuestre anterior), diezma LOD1 ~8.000 / LOD2
   ~3.000 tris sin cruzar costuras
   UV. La malla fuente viene cerrada (sin aristas de borde ni
   conflictos de winding medidos al importar). El exportador glTF
   voltea V desde la convención Blender de la fuente Meshy.
2. GLB limpio para Bevy con nodos `estatua-hi` / `estatua-mid` /
   `estatua-lo` (city_render::meshy alterna por distancia), normal
   int8 y UV uint16 normalizados como el resto de modelos Meshy.
3. Albedo a 2048² KTX2/BC7+zstd externo (`tex/estatua_color.ktx2`).
   Normal/metallic-roughness de Meshy se descartan, igual que en los
   otros modelos (material escalar tipo estatua). La textura 2K deja
   el total residente en ~34,6 MB: el presupuesto total pasa de 33 a
   35 MB (PROVISIONAL, pendiente de aprobación de Nico; budgets.toml).
4. Entrada en `manifiesto.json` con hashes de la fuente.

Uso:
    python3 tools/meshy/import_estatua.py <estatua.fbx> <albedo.png>

Requiere blender, ffmpeg y toktx/ktx de KTX-Software (OC_KTX_BIN, PATH
o la caché del importador Rocketbox en .cache/rocketbox/).
"""

import hashlib
import json
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

NAME = "estatua"
LODS = ("hi", "mid", "lo")
TEXTURE_SIZE = 2048
MAX_TOTAL_TEXTURE_GPU_BYTES = 35_000_000  # PROVISIONAL (antes 33 MB)


def parse_glb(path):
    buf = path.read_bytes()
    if buf[:4] != b"glTF":
        raise SystemExit(f"{path}: no es GLB")
    json_len = struct.unpack("<I", buf[12:16])[0]
    gltf = json.loads(buf[20 : 20 + json_len])
    bin_off = 20 + json_len + 8
    bin_len = struct.unpack("<I", buf[20 + json_len : 20 + json_len + 4])[0]
    return gltf, buf[bin_off : bin_off + bin_len]


COMPONENT = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2),
             5125: ("I", 4), 5126: ("f", 4)}
TYPE_N = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def read_accessor(gltf, bin_chunk, idx):
    acc = gltf["accessors"][idx]
    view = gltf["bufferViews"][acc["bufferView"]]
    fmt, size = COMPONENT[acc["componentType"]]
    n = TYPE_N[acc["type"]]
    stride = view.get("byteStride", size * n)
    base = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    return [
        struct.unpack_from("<" + fmt * n, bin_chunk, base + i * stride)
        for i in range(acc["count"])
    ]


def read_lod(path):
    gltf, bin_chunk = parse_glb(path)
    prim = gltf["meshes"][0]["primitives"][0]
    pos = read_accessor(gltf, bin_chunk, prim["attributes"]["POSITION"])
    nor = read_accessor(gltf, bin_chunk, prim["attributes"]["NORMAL"])
    uv = read_accessor(gltf, bin_chunk, prim["attributes"]["TEXCOORD_0"])
    idx = [t[0] for t in read_accessor(gltf, bin_chunk, prim["indices"])]
    # Guarda de costuras UV, como validate (área total <= 1,5).
    area = 0.0
    for a, b, c in zip(idx[::3], idx[1::3], idx[2::3]):
        (x1, y1), (x2, y2), (x3, y3) = uv[a], uv[b], uv[c]
        area += abs((x2 - x1) * (y3 - y1) - (x3 - x1) * (y2 - y1)) / 2
    if area > 1.5:
        raise SystemExit(f"{path}: área UV {area:.2f} (costuras cruzadas)")
    return pos, nor, uv, idx, area


def build_glb(lods):
    """GLB con los 3 LOD cuantizados como la fuente de los otros Meshy
    (normal int8, UV uint16, ambos normalizados) y textura externa."""
    chunks, views, accessors = [], [], []

    def add(data, acc):
        off = sum(len(c) for c in chunks)
        pad = (-off) % 4
        if pad:
            chunks.append(b"\x00" * pad)
            off += pad
        chunks.append(data)
        views.append({"buffer": 0, "byteOffset": off, "byteLength": len(data)})
        accessors.append(dict(acc, bufferView=len(views) - 1))
        return len(accessors) - 1

    def clamp(v, lo, hi):
        return max(lo, min(hi, v))

    meshes = []
    for lod, (pos, nor, uv, idx, _area) in zip(LODS, lods):
        a_pos = add(
            b"".join(struct.pack("<3f", *p) for p in pos),
            {"componentType": 5126, "count": len(pos), "type": "VEC3",
             "min": [min(p[i] for p in pos) for i in range(3)],
             "max": [max(p[i] for p in pos) for i in range(3)]},
        )
        a_nor = add(
            b"".join(struct.pack("<3b", *(round(clamp(c, -1, 1) * 127)
                                           for c in n)) for n in nor),
            {"componentType": 5120, "count": len(nor), "type": "VEC3",
             "normalized": True},
        )
        a_uv = add(
            b"".join(struct.pack("<2H", *(round(clamp(c, 0, 1) * 65535)
                                           for c in t)) for t in uv),
            {"componentType": 5123, "count": len(uv), "type": "VEC2",
             "normalized": True},
        )
        if len(pos) < 65535:
            a_idx = add(b"".join(struct.pack("<H", i) for i in idx),
                        {"componentType": 5123, "count": len(idx),
                         "type": "SCALAR"})
        else:
            a_idx = add(b"".join(struct.pack("<I", i) for i in idx),
                        {"componentType": 5125, "count": len(idx),
                         "type": "SCALAR"})
        meshes.append({
            "name": f"{NAME}-{lod}",
            "primitives": [{
                "attributes": {"POSITION": a_pos, "NORMAL": a_nor,
                               "TEXCOORD_0": a_uv},
                "indices": a_idx,
                "material": 0,
            }],
        })

    bin_chunk = b"".join(chunks)
    gltf = {
        "asset": {"version": "2.0", "generator": "tools/meshy/import_estatua.py"},
        "scene": 0,
        "scenes": [{"name": NAME, "nodes": [0, 1, 2]}],
        "nodes": [{"name": f"{NAME}-{lod}", "mesh": i}
                  for i, lod in enumerate(LODS)],
        "meshes": meshes,
        # Bronce con pátina, como la estatua a pie.
        "materials": [{
            "name": NAME,
            "pbrMetallicRoughness": {
                "baseColorFactor": [0.52, 0.60, 0.56, 1.0],  # bronce oscuro con pátina (foto)
                "baseColorTexture": {"index": 0},
                "roughnessFactor": 0.55,
                "metallicFactor": 0.35,
            },
            "doubleSided": True,
        }],
        "textures": [{"source": 0, "sampler": 0}],
        "images": [{
            "name": f"{NAME}_color",
            "mimeType": "image/ktx2",
            "uri": f"tex/{NAME}_color.ktx2",
        }],
        "samplers": [{"magFilter": 9729, "minFilter": 9987,
                      "wrapS": 10497, "wrapT": 10497}],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(bin_chunk)}],
    }
    json_bytes = json.dumps(gltf, separators=(",", ":")).encode()
    json_bytes += b" " * (-len(json_bytes) % 4)
    bin_padded = bin_chunk + b"\x00" * (-len(bin_chunk) % 4)
    total = 12 + 8 + len(json_bytes) + 8 + len(bin_padded)
    return (struct.pack("<III", 0x46546C67, 2, total)
            + struct.pack("<II", len(json_bytes), 0x4E4F534A) + json_bytes
            + struct.pack("<II", len(bin_padded), 0x004E4942) + bin_padded)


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


def texture_to_ktx2(albedo_png, out_path, ktx_bin, work):
    """Albedo -> 2048² -> UASTC (toktx) -> BC7 -> zstd, como import.py."""
    png = work / "color.png"
    uastc = work / "color.uastc.ktx2"
    bc7 = work / "color.bc7.ktx2"
    subprocess.run(
        ["ffmpeg", "-y", "-v", "error", "-i", str(albedo_png),
         "-vf", f"scale={TEXTURE_SIZE}:{TEXTURE_SIZE}", str(png)],
        check=True,
    )
    subprocess.run(
        [str(ktx_bin / "toktx"), "--t2", "--encode", "uastc",
         "--uastc_quality", "2", "--genmipmap",
         "--assign_oetf", "srgb", "--assign_primaries", "srgb",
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
    gpu_bytes = int(TEXTURE_SIZE * TEXTURE_SIZE * 4 / 3)
    return TEXTURE_SIZE, TEXTURE_SIZE, gpu_bytes


def main():
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    fbx, albedo = Path(sys.argv[1]), Path(sys.argv[2])
    root = Path(__file__).resolve().parents[2]
    out_dir = root / "assets" / "meshy"
    ktx_bin = ktx_bin_dir(root)

    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        script = Path(__file__).resolve().parent / "estatua_blender.py"
        subprocess.run(
            ["blender", "-b", "--factory-startup", "-noaudio",
             "--python", str(script), "--", str(fbx), str(work)],
            check=True,
        )
        lods = [read_lod(work / f"{NAME}-{lod}.glb") for lod in LODS]
        width, height, gpu_bytes = texture_to_ktx2(
            albedo, out_dir / "tex" / f"{NAME}_color.ktx2", ktx_bin, work
        )

    glb = build_glb(lods)
    out = out_dir / f"{NAME}.glb"
    out.write_bytes(glb)

    pos = lods[0][0]
    dims = [round(max(p[i] for p in pos) - min(p[i] for p in pos), 3)
            for i in range(3)]
    entry = {
        "name": NAME,
        "file": f"{NAME}.glb",
        "bytes": len(glb),
        "source_sha256": hashlib.sha256(fbx.read_bytes()).hexdigest(),
        "source_albedo_sha256":
            hashlib.sha256(albedo.read_bytes()).hexdigest(),
        "dims_m": dims,
        "origin": "base (y=0), caballo en diagonal, cabeza hacia +X/-Z",
        "hi_tris": len(lods[0][3]) // 3,
        "mid_tris": len(lods[1][3]) // 3,
        "lo_tris": len(lods[2][3]) // 3,
        "texture": {
            "file": f"tex/{NAME}_color.ktx2",
            "bytes": (out_dir / "tex" / f"{NAME}_color.ktx2").stat().st_size,
            "width": width,
            "height": height,
            "gpu_bytes": gpu_bytes,
        },
    }
    manifest_path = out_dir / "manifiesto.json"
    manifest = json.loads(manifest_path.read_text())
    manifest["models"] = [m for m in manifest["models"]
                          if m["name"] != NAME] + [entry]
    manifest["budgets"]["max_total_texture_gpu_bytes"] = \
        MAX_TOTAL_TEXTURE_GPU_BYTES
    manifest_path.write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n"
    )
    total_gpu = sum(m["texture"]["gpu_bytes"] for m in manifest["models"])
    print(f"{NAME}: tris hi/mid/lo {entry['hi_tris']}/{entry['mid_tris']}/"
          f"{entry['lo_tris']}, dims {dims}, tex {width}x{height}, "
          f"área UV {[round(l[4], 3) for l in lods]}")
    print(f"manifiesto.json: {len(manifest['models'])} modelos, "
          f"texturas GPU {total_gpu} bytes "
          f"(presupuesto {MAX_TOTAL_TEXTURE_GPU_BYTES})")


if __name__ == "__main__":
    main()
