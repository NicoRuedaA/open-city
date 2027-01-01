#!/usr/bin/env python3
"""Importa los modelos Meshy de Nico a assets/meshy/.

Fuente: GLB procesados (malla hi + lo diezmada, textura JPEG embebida,
origen en el suelo, metros) tal como salieron de la integración web.
Salida por modelo: `<nombre>.glb` limpio para Bevy con los dos nodos
`<nombre>-hi` y `<nombre>-lo` en la escena (el juego alterna visibilidad
por distancia, ver city_render::meshy) y textura externa
`tex/<nombre>_color.ktx2` en BC7+zstd, como Rocketbox. Genera también
`manifiesto.json` con procedencia, dimensiones y presupuestos medidos.

Uso:
    python3 tools/meshy/import.py <dir-con-los-glb-fuente> [--ktx-bin <dir>]

Ojo con el mapeo: los GLB fuente traen el UV en convención Blender
(origen abajo) sin voltear a glTF (origen arriba), así que la textura
salía espejada en vertical en los modelos; aquí se voltea V. Y el
LOD lo de tren, taxi, banco y reloj venía diezmado cruzando costuras
UV (área UV total 16-67x el atlas): si el área UV del lo supera 1,5,
se regenera diezmando el hi con Blender (decimate_lo.py).

La fuente trae las normales en un byte por eje, que Bevy no admite:
salen siempre en float32 (normales.py).

Requiere ffmpeg (JPEG -> PNG), toktx/ktx de KTX-Software (OC_KTX_BIN,
PATH o la caché del importador Rocketbox en .cache/rocketbox/) y
blender solo si hay que regenerar algún lo.
Licencia: modelos generados por Nico con Meshy, plan Pro con permiso
comercial confirmado por él el 2026-12-19 (ver assets/meshy/README.md).
No son CC0.
"""

import hashlib
import json
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from normales import a_float

MODELS = ["bus", "tren", "taxi", "marquesina", "banco", "farola", "reloj"]

# Presupuesto (budgets.toml): LOD0/LOD1 y textura residente por modelo.
MAX_HI_TRIS = 36_000
MAX_LO_TRIS = 12_000
MAX_TEXTURE_GPU_BYTES = 6_000_000


def parse_glb(path):
    buf = path.read_bytes()
    if buf[:4] != b"glTF":
        raise SystemExit(f"{path}: no es GLB")
    json_len = struct.unpack("<I", buf[12:16])[0]
    gltf = json.loads(buf[20 : 20 + json_len])
    bin_off = 20 + json_len + 8
    bin_len = struct.unpack("<I", buf[20 + json_len : 20 + json_len + 4])[0]
    return buf, gltf, buf[bin_off : bin_off + bin_len]


def mesh_stats(gltf, mesh_idx):
    tris = 0
    lo = [float("inf")] * 3
    hi = [float("-inf")] * 3
    for prim in gltf["meshes"][mesh_idx]["primitives"]:
        tris += gltf["accessors"][prim["indices"]]["count"] // 3
        acc = gltf["accessors"][prim["attributes"]["POSITION"]]
        for i in range(3):
            lo[i] = min(lo[i], acc["min"][i])
            hi[i] = max(hi[i], acc["max"][i])
    return tris, lo, hi

COMPONENT = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2),
             5125: ("I", 4), 5126: ("f", 4)}
TYPE_N = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def read_accessor(gltf, bin_chunk, idx):
    """Accessor como lista de tuplas (desnormalizando enteros)."""
    acc = gltf["accessors"][idx]
    view = gltf["bufferViews"][acc["bufferView"]]
    fmt, size = COMPONENT[acc["componentType"]]
    n = TYPE_N[acc["type"]]
    stride = view.get("byteStride", size * n)
    base = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    out = []
    for i in range(acc["count"]):
        vals = struct.unpack_from("<" + fmt * n, bin_chunk, base + i * stride)
        if acc.get("normalized"):
            div = {5120: 127, 5121: 255, 5122: 32767, 5123: 65535}[acc["componentType"]]
            vals = tuple(max(v / div, -1.0) for v in vals)
        out.append(vals)
    return out


def uv_area(gltf, bin_chunk, mesh_idx):
    """Área UV total de la malla: ~0,7-0,85 en un atlas sano, >>1 si el
    diezmado cruzó costuras y los triángulos barren la textura."""
    total = 0.0
    for prim in gltf["meshes"][mesh_idx]["primitives"]:
        uv = read_accessor(gltf, bin_chunk, prim["attributes"]["TEXCOORD_0"])
        idx = [t[0] for t in read_accessor(gltf, bin_chunk, prim["indices"])]
        for a, b, c in zip(idx[::3], idx[1::3], idx[2::3]):
            (x1, y1), (x2, y2), (x3, y3) = uv[a], uv[b], uv[c]
            total += abs((x2 - x1) * (y3 - y1) - (x3 - x1) * (y2 - y1)) / 2
    return total


def flip_v(gltf, bin_chunk, mesh_idx):
    """V de Blender (origen abajo) a glTF (origen arriba), in situ sobre
    el UV uint16 normalizado de la fuente."""
    for prim in gltf["meshes"][mesh_idx]["primitives"]:
        acc = gltf["accessors"][prim["attributes"]["TEXCOORD_0"]]
        if acc["componentType"] != 5123 or not acc.get("normalized"):
            raise SystemExit("UV no uint16 normalizado: revisar flip_v")
        view = gltf["bufferViews"][acc["bufferView"]]
        stride = view.get("byteStride", 4)
        base = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        for i in range(acc["count"]):
            off = base + i * stride + 2
            v = struct.unpack_from("<H", bin_chunk, off)[0]
            struct.pack_into("<H", bin_chunk, off, 65535 - v)


def regenerate_lo(name, src, ratio, work):
    """Diezma el hi con Blender y devuelve (pos, normal, uv, indices)."""
    out = work / f"{name}-lo.glb"
    script = Path(__file__).resolve().parent / "decimate_lo.py"
    subprocess.run(
        ["blender", "-b", "--factory-startup", "-noaudio", "--python",
         str(script), "--", str(src), f"{ratio:.6f}", str(out)],
        check=True, capture_output=True, text=True,
    )
    _, gltf, bin_chunk = parse_glb(out)
    prim = gltf["meshes"][0]["primitives"][0]
    pos = read_accessor(gltf, bin_chunk, prim["attributes"]["POSITION"])
    nor = read_accessor(gltf, bin_chunk, prim["attributes"]["NORMAL"])
    uv = read_accessor(gltf, bin_chunk, prim["attributes"]["TEXCOORD_0"])
    idx = [t[0] for t in read_accessor(gltf, bin_chunk, prim["indices"])]
    return pos, nor, uv, idx


def rebuild_glb(gltf, bin_chunk, lo):
    """GLB nuevo: hi copiado tal cual de la fuente, lo regenerado
    con normal float32 y UV uint16 normalizado. Devuelve (gltf, bin)
    sin la imagen embebida."""
    pos, nor, uv, idx = lo
    chunks = []
    views = []
    accessors = []

    def add(data, acc):
        off = sum(len(c) for c in chunks)
        pad = (-off) % 4
        if pad:
            chunks.append(b"\x00" * pad)
            off += pad
        chunks.append(data)
        views.append({"buffer": 0, "byteOffset": off, "byteLength": len(data)})
        acc = dict(acc, bufferView=len(views) - 1)
        accessors.append(acc)
        return len(accessors) - 1

    def copy_accessor(idx_acc):
        acc = gltf["accessors"][idx_acc]
        view = gltf["bufferViews"][acc["bufferView"]]
        start = view.get("byteOffset", 0)
        data = bin_chunk[start : start + view["byteLength"]]
        new = {k: v for k, v in acc.items() if k != "bufferView"}
        return add(data, new)

    prim = gltf["meshes"][0]["primitives"][0]
    hi_attrs = {k: copy_accessor(v) for k, v in prim["attributes"].items()}
    hi_idx = copy_accessor(prim["indices"])

    def clamp(v, lo_, hi_):
        return max(lo_, min(hi_, v))

    lo_pos = add(
        b"".join(struct.pack("<3f", *p) for p in pos),
        {"componentType": 5126, "count": len(pos), "type": "VEC3",
         "min": [min(p[i] for p in pos) for i in range(3)],
         "max": [max(p[i] for p in pos) for i in range(3)]},
    )
    lo_nor = add(
        b"".join(struct.pack("<3f", *n) for n in nor),
        {"componentType": 5126, "count": len(nor), "type": "VEC3"},
    )
    lo_uv = add(
        b"".join(struct.pack("<2H", *(round(clamp(c, 0, 1) * 65535) for c in t))
                 for t in uv),
        {"componentType": 5123, "count": len(uv), "type": "VEC2",
         "normalized": True},
    )
    if len(pos) < 65535:
        lo_idx = add(b"".join(struct.pack("<H", i) for i in idx),
                     {"componentType": 5123, "count": len(idx), "type": "SCALAR"})
    else:
        lo_idx = add(b"".join(struct.pack("<I", i) for i in idx),
                     {"componentType": 5125, "count": len(idx), "type": "SCALAR"})
    material = prim.get("material")
    gltf = dict(gltf)
    gltf["accessors"] = accessors
    gltf["bufferViews"] = views
    gltf["meshes"] = [
        {"name": gltf["meshes"][0].get("name", "hi"),
         "primitives": [{"attributes": hi_attrs, "indices": hi_idx,
                         **({"material": material} if material is not None else {})}]},
        {"name": gltf["meshes"][1].get("name", "lo"),
         "primitives": [{"attributes": {"POSITION": lo_pos, "NORMAL": lo_nor,
                                        "TEXCOORD_0": lo_uv},
                         "indices": lo_idx,
                         **({"material": material} if material is not None else {})}]},
    ]
    return gltf, bytearray(b"".join(chunks))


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


def texture_to_ktx2(jpeg, out_path, ktx_bin, work):
    """JPEG -> PNG (ffmpeg) -> UASTC (toktx) -> BC7 -> zstd, como Rocketbox."""
    jpg = work / "color.jpg"
    png = work / "color.png"
    uastc = work / "color.uastc.ktx2"
    bc7 = work / "color.bc7.ktx2"
    jpg.write_bytes(jpeg)
    subprocess.run(
        ["ffmpeg", "-y", "-v", "error", "-i", str(jpg), str(png)], check=True
    )
    # Dimensiones desde la cabecera PNG (IHDR).
    head = png.read_bytes()[:24]
    width, height = struct.unpack(">II", head[16:24])
    subprocess.run(
        [
            str(ktx_bin / "toktx"), "--t2", "--encode", "uastc",
            "--uastc_quality", "2", "--genmipmap",
            "--assign_oetf", "srgb", "--assign_primaries", "srgb",
            str(uastc), str(png),
        ],
        check=True,
    )
    subprocess.run(
        [str(ktx_bin / "ktx"), "transcode", "--target", "bc7", str(uastc), str(bc7)],
        check=True,
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [str(ktx_bin / "ktx"), "deflate", "--zstd", "10", str(bc7), str(out_path)],
        check=True,
    )
    # BC7 = 1 byte/px con mips (x4/3), como en el manifiesto Rocketbox.
    gpu_bytes = int(width * height * 4 / 3)
    return width, height, gpu_bytes


def import_model(name, src_dir, out_dir, ktx_bin):
    src = src_dir / f"{name}.glb"
    buf, gltf, bin_chunk = parse_glb(src)
    if gltf.get("extensionsRequired"):
        raise SystemExit(f"{name}: extensionsRequired {gltf['extensionsRequired']}")
    if len(gltf["meshes"]) != 2 or len(gltf["images"]) != 1:
        raise SystemExit(f"{name}: se esperaban mallas hi/lo y 1 textura")
    hi_tris, lo_min, hi_max = mesh_stats(gltf, 0)
    lo_tris, _, _ = mesh_stats(gltf, 1)
    if hi_tris > MAX_HI_TRIS or lo_tris > MAX_LO_TRIS:
        raise SystemExit(f"{name}: tris hi/lo {hi_tris}/{lo_tris} sobre presupuesto")
    # JPEG embebido antes de tocar buffers (la regeneración los rehace).
    img_view_idx = gltf["images"][0]["bufferView"]
    img_view = gltf["bufferViews"][img_view_idx]
    img_off = img_view.get("byteOffset", 0)
    jpeg = bytes(bin_chunk[img_off : img_off + img_view["byteLength"]])
    bin_chunk = bytearray(bin_chunk)
    rebuilt = False
    lo_area = uv_area(gltf, bin_chunk, 1)
    if lo_area > 1.5:
        print(f"{name}: lo con área UV {lo_area:.1f} (costuras cruzadas), "
              "regenerando desde hi con Blender")
        with tempfile.TemporaryDirectory() as tmp:
            lo = regenerate_lo(name, src, lo_tris / hi_tris, Path(tmp))
        gltf, bin_chunk = rebuild_glb(gltf, bin_chunk, lo)
        rebuilt = True
        lo_tris = len(lo[3]) // 3
        if lo_tris > MAX_LO_TRIS:
            raise SystemExit(f"{name}: lo regenerado {lo_tris} tris sobre presupuesto")
        lo_area = uv_area(gltf, bin_chunk, 1)
        print(f"{name}: lo regenerado {lo_tris} tris, área UV {lo_area:.3f}")
    # La fuente trae V en convención Blender; a glTF se voltea.
    flip_v(gltf, bin_chunk, 0)
    flip_v(gltf, bin_chunk, 1)

    # Textura embebida -> KTX2 externa; se recorta el BIN.
    with tempfile.TemporaryDirectory() as tmp:
        width, height, gpu_bytes = texture_to_ktx2(
            jpeg, out_dir / "tex" / f"{name}_color.ktx2", ktx_bin, Path(tmp)
        )
    if gpu_bytes > MAX_TEXTURE_GPU_BYTES:
        raise SystemExit(f"{name}: textura GPU {gpu_bytes} sobre presupuesto")

    if not rebuilt:
        del gltf["bufferViews"][img_view_idx]
        bin_chunk = bin_chunk[:img_off]
    gltf["buffers"] = [{"byteLength": len(bin_chunk)}]
    gltf, bin_chunk = a_float(gltf, bin_chunk)
    gltf["images"] = [
        {
            "name": f"{name}_color",
            "mimeType": "image/ktx2",
            "uri": f"tex/{name}_color.ktx2",
        }
    ]
    # Los dos LOD como nodos de la escena; el juego muestra uno u otro.
    gltf["nodes"] = [
        {"name": f"{name}-hi", "mesh": 0},
        {"name": f"{name}-lo", "mesh": 1},
    ]
    gltf["scenes"] = [{"name": name, "nodes": [0, 1]}]
    gltf["scene"] = 0

    json_bytes = json.dumps(gltf, separators=(",", ":")).encode()
    json_bytes += b" " * (-len(json_bytes) % 4)
    bin_padded = bin_chunk + b"\x00" * (-len(bin_chunk) % 4)
    total = 12 + 8 + len(json_bytes) + 8 + len(bin_padded)
    out = out_dir / f"{name}.glb"
    with open(out, "wb") as f:
        f.write(struct.pack("<III", 0x46546C67, 2, total))
        f.write(struct.pack("<II", len(json_bytes), 0x4E4F534A))
        f.write(json_bytes)
        f.write(struct.pack("<II", len(bin_padded), 0x004E4942))
        f.write(bin_padded)

    dims = [round(hi_max[i] - lo_min[i], 3) for i in range(3)]
    entry = {
        "name": name,
        "file": f"{name}.glb",
        "bytes": out.stat().st_size,
        "source_sha256": hashlib.sha256(buf).hexdigest(),
        "dims_m": dims,
        "origin": "suelo (y=0), eje largo en X, frente +X en vehículos",
        "hi_tris": hi_tris,
        "lo_tris": lo_tris,
        "texture": {
            "file": f"tex/{name}_color.ktx2",
            "bytes": (out_dir / "tex" / f"{name}_color.ktx2").stat().st_size,
            "width": width,
            "height": height,
            "gpu_bytes": gpu_bytes,
        },
    }
    print(f"{name}: hi {hi_tris} tris, lo {lo_tris}, dims {dims}, tex {width}x{height}")
    return entry


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    src_dir = Path(sys.argv[1])
    root = Path(__file__).resolve().parents[2]
    out_dir = root / "assets" / "meshy"
    out_dir.mkdir(parents=True, exist_ok=True)
    ktx_bin = ktx_bin_dir(root)
    entries = [import_model(name, src_dir, out_dir, ktx_bin) for name in MODELS]
    # Las dos estatuas se importan aparte (import_estatua.py e
    # import_laurel.py, fuente FBX remesh quad); se conservan sus
    # entradas para no perderlas al regenerar los otros 7.
    manifest_path = out_dir / "manifiesto.json"
    if manifest_path.exists():
        old = json.loads(manifest_path.read_text())
        entries += [m for m in old.get("models", [])
                    if m["name"] not in MODELS]
    manifest = {
        "provenance": "Modelos generados por Nico con Meshy (plan Pro, permiso "
        "comercial confirmado por él el 2026-12-19); procesados a GLB hi/lo "
        "con textura y reimportados con tools/meshy/import.py. No son CC0.",
        "budgets": {
            "max_hi_tris": MAX_HI_TRIS,
            "max_lo_tris": MAX_LO_TRIS,
            "max_texture_gpu_bytes": MAX_TEXTURE_GPU_BYTES,
            "max_total_texture_gpu_bytes": 35_000_000,  # PROVISIONAL (estatuas 2K)
        },
        "models": entries,
    }
    (out_dir / "manifiesto.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n"
    )
    total_gpu = sum(e["texture"]["gpu_bytes"] for e in entries)
    print(f"manifiesto.json: {len(entries)} modelos, texturas GPU {total_gpu} bytes")


if __name__ == "__main__":
    main()
