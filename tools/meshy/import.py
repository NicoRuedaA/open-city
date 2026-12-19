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

Requiere ffmpeg (JPEG -> PNG) y toktx/ktx de KTX-Software (OC_KTX_BIN,
PATH o la caché del importador Rocketbox en .cache/rocketbox/).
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

MODELS = ["bus", "tren", "taxi", "marquesina", "banco", "farola", "reloj", "estatua"]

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

    # Textura embebida (último bufferView) -> KTX2 externa; se recorta el BIN.
    img_view_idx = gltf["images"][0]["bufferView"]
    img_view = gltf["bufferViews"][img_view_idx]
    img_off = img_view.get("byteOffset", 0)
    jpeg = bin_chunk[img_off : img_off + img_view["byteLength"]]
    with tempfile.TemporaryDirectory() as tmp:
        width, height, gpu_bytes = texture_to_ktx2(
            jpeg, out_dir / "tex" / f"{name}_color.ktx2", ktx_bin, Path(tmp)
        )
    if gpu_bytes > MAX_TEXTURE_GPU_BYTES:
        raise SystemExit(f"{name}: textura GPU {gpu_bytes} sobre presupuesto")

    del gltf["bufferViews"][img_view_idx]
    bin_chunk = bin_chunk[:img_off]
    gltf["buffers"][0]["byteLength"] = len(bin_chunk)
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
    manifest = {
        "provenance": "Modelos generados por Nico con Meshy (plan Pro, permiso "
        "comercial confirmado por él el 2026-12-19); procesados a GLB hi/lo "
        "con textura y reimportados con tools/meshy/import.py. No son CC0.",
        "budgets": {
            "max_hi_tris": MAX_HI_TRIS,
            "max_lo_tris": MAX_LO_TRIS,
            "max_texture_gpu_bytes": MAX_TEXTURE_GPU_BYTES,
            "max_total_texture_gpu_bytes": 32_000_000,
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
