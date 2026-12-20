#!/usr/bin/env python3
"""Importa muebles Poly Haven (CC0) a assets/polyhaven/.

Descarga la seleccion de la habitacion piloto desde la API de Poly Haven
(glTF 1k/2k, cache en .cache/polyhaven/), la procesa con Blender
(tools/polyhaven/blender_process.py: origen en el suelo, frente +Z, nodos
hi/lo diezmados) y extrae las texturas a KTX2/BC7 externas en tex/, como
Meshy/Rocketbox. Genera manifiesto.json con procedencia CC0, autores,
hashes SHA-256 de las fuentes, dimensiones, triangulos y presupuestos.

Uso:
    python3 tools/polyhaven/import.py [--only sofa,cama] [--ktx-bin <dir>]

Requiere red (api.polyhaven.com), blender, ffmpeg y toktx/ktx de
KTX-Software (OC_KTX_BIN, PATH o la cache .cache/rocketbox/).
Licencia de los modelos: CC0 (https://polyhaven.com/license); la
atribucion no es obligatoria pero queda registrada en el manifiesto.
"""

import hashlib
import json
import os
import struct
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

# nombre en el juego -> (id Poly Haven, resolucion descarga, hi_max, lo_max,
#                        diff_max_px, nor_max_px, colgar)
MODELS = {
    "sofa": ("sofa_03", "2k", 15_000, 3000, 2048, 1024, False),
    "mesa_baja": ("modern_coffee_table_01", "1k", 15_000, 1800, 1024, 1024, False),
    "mueble_tv": ("modern_wooden_cabinet", "2k", 12_000, 4_000, 2048, 1024, False),
    "tv": ("Television_01", "1k", 15_000, 900, 1024, 512, False),
    "estanteria": ("wooden_bookshelf_worn", "2k", 15_000, 4_000, 2048, 1024, False),
    "mesa_comedor": ("dining_table", "2k", 15_000, 700, 2048, 1024, False),
    "silla_comedor": ("dining_chair_02", "1k", 9_000, 3_000, 1024, 1024, False),
    "cama": ("GothicBed_01", "2k", 14_000, 4_000, 2048, 1024, False),
    "mesilla": ("ClassicNightstand_01", "1k", 15_000, 900, 1024, 512, False),
    "lampara_mesa": ("desk_lamp_arm_01", "1k", 15_000, 4_000, 1024, 1024, False),
    "sillon": ("modern_arm_chair_01", "2k", 15_000, 3000, 1024, 512, False),
    "lampara_techo": ("modern_ceiling_lamp_01", "1k", 15_000, 2000, 1024, 512, True),
    "mesa_auxiliar": ("side_table_01", "1k", 15_000, 1200, 1024, 512, False),
}
ARM_MAX_PX = 512
# Presupuesto PROVISIONAL (2026-12-20, pendiente de aprobacion de Nico):
# mueble de interior hi <= 15.000 tris, lo <= 4.000, texturas BC7 residentes
# <= 8 MB por modelo y <= 64 MB en total (solo residen los de la habitacion
# piloto; Rocketbox presupuesta ~216 MB). En budgets.toml y comprobacion 10.
MAX_HI_TRIS = 15_000
MAX_LO_TRIS = 4_000
MAX_TEXTURE_GPU_BYTES = 8_000_000
MAX_TOTAL_TEXTURE_GPU_BYTES = 64_000_000
HEADERS = {"User-Agent": "OpenCity/0.1 (importador Poly Haven CC0)"}


def fetch(url):
    req = urllib.request.Request(url, headers=HEADERS)
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read()


def download(pid, res, cache):
    """glTF + includes a la cache; devuelve (ruta_gltf, {rel: sha256}, info)."""
    d = cache / pid
    d.mkdir(parents=True, exist_ok=True)
    meta = json.loads(fetch(f"https://api.polyhaven.com/files/{pid}"))
    entry = meta["gltf"][res]["gltf"]
    files = {Path(entry["url"]).name: entry["url"]}
    for rel, inc in entry.get("include", {}).items():
        files[rel] = inc["url"]
    hashes = {}
    for rel, url in sorted(files.items()):
        dest = d / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        if not dest.exists():
            print(f"  descarga {pid}/{rel}")
            dest.write_bytes(fetch(url))
        hashes[rel] = hashlib.sha256(dest.read_bytes()).hexdigest()
    info_path = d / "info.json"
    if not info_path.exists():
        info_path.write_bytes(fetch(f"https://api.polyhaven.com/info/{pid}"))
    info = json.loads(info_path.read_text())
    return d / Path(entry["url"]).name, hashes, info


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


def parse_glb(path):
    buf = path.read_bytes()
    if buf[:4] != b"glTF":
        raise SystemExit(f"{path}: no es GLB")
    json_len = struct.unpack("<I", buf[12:16])[0]
    gltf = json.loads(buf[20:20 + json_len])
    bin_off = 20 + json_len + 8
    bin_len = struct.unpack("<I", buf[20 + json_len:20 + json_len + 4])[0]
    return gltf, buf[bin_off:bin_off + bin_len]


def write_glb(path, gltf, bin_chunk):
    json_bytes = json.dumps(gltf, separators=(",", ":")).encode()
    json_bytes += b" " * (-len(json_bytes) % 4)
    bin_padded = bin_chunk + b"\x00" * (-len(bin_chunk) % 4)
    total = 12 + 8 + len(json_bytes) + 8 + len(bin_padded)
    with open(path, "wb") as f:
        f.write(struct.pack("<III", 0x46546C67, 2, total))
        f.write(struct.pack("<II", len(json_bytes), 0x4E4F534A))
        f.write(json_bytes)
        f.write(struct.pack("<II", len(bin_padded), 0x004E4942))
        f.write(bin_padded)


def image_kinds(gltf):
    """Indice de imagen -> (kind, srgb) segun el slot de material que la usa."""
    kinds = {}

    def mark(tex_ref, kind, srgb, mat_name):
        if tex_ref is None:
            return
        source = gltf["textures"][tex_ref["index"]]["source"]
        kinds.setdefault(source, (kind, srgb, mat_name))

    for mat in gltf.get("materials", []):
        pbr = mat.get("pbrMetallicRoughness", {})
        name = mat.get("name", "")
        mark(pbr.get("baseColorTexture"), "diff", True, name)
        mark(pbr.get("metallicRoughnessTexture"), "arm", False, name)
        mark(mat.get("normalTexture"), "nor", False, name)
        mark(mat.get("occlusionTexture"), "arm", False, name)
        mark(mat.get("emissiveTexture"), "diff", True, name)
    return kinds


def texture_to_ktx2(data, mime, out_path, ktx_bin, work, max_px, srgb):
    """Imagen embebida -> PNG (ffmpeg, reescalada) -> UASTC -> BC7 -> zstd."""
    src = work / ("in.jpg" if "jpeg" in mime else "in.png")
    png = work / "in_resized.png"
    uastc = work / "tex.uastc.ktx2"
    bc7 = work / "tex.bc7.ktx2"
    src.write_bytes(data)
    subprocess.run(
        ["ffmpeg", "-y", "-v", "error", "-i", str(src),
         "-vf", f"scale='min({max_px},iw)':'min({max_px},ih)'", str(png)],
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
        [str(ktx_bin / "ktx"), "transcode", "--target", "bc7", str(uastc), str(bc7)],
        check=True,
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [str(ktx_bin / "ktx"), "deflate", "--zstd", "10", str(bc7), str(out_path)],
        check=True,
    )
    return width, height, int(width * height * 4 / 3)  # BC7 1 B/px + mips


def extract_textures(name, glb_path, out_dir, ktx_bin, diff_max, nor_max):
    """Sustituye las imagenes embebidas por KTX2 externas; devuelve la lista."""
    gltf, bin_chunk = parse_glb(glb_path)
    if gltf.get("extensionsRequired"):
        raise SystemExit(f"{name}: extensionsRequired {gltf['extensionsRequired']}")
    # El fleco del sofa con BLEND deja halo blanco en Bevy: MASK recorta.
    for mat in gltf.get("materials", []):
        if "fringe" in mat.get("name", ""):
            mat["alphaMode"] = "MASK"
            mat["alphaCutoff"] = 0.5
    kinds = image_kinds(gltf)
    max_px = {"diff": diff_max, "nor": nor_max, "arm": ARM_MAX_PX}
    textures = []
    used_names = {}
    image_views = set()
    for idx, img in enumerate(gltf.get("images", [])):
        kind, srgb, mat_name = kinds.get(idx, ("diff", True, ""))
        # El fleco del sofa duplica el atlas diffuse con alfa: a 512 px basta.
        cap = 512 if "fringe" in mat_name else max_px[kind]
        # Dos materiales (sillon: patas/cojin) comparten kind: sufijo por orden.
        n = used_names.get(kind, 0)
        used_names[kind] = n + 1
        suffix = "" if n == 0 else f"_{n + 1}"
        tex_name = f"{name}_{kind}{suffix}"
        view = gltf["bufferViews"][img["bufferView"]]
        image_views.add(img["bufferView"])
        off = view.get("byteOffset", 0)
        data = bin_chunk[off:off + view["byteLength"]]
        with tempfile.TemporaryDirectory() as tmp:
            w, h, gpu = texture_to_ktx2(
                data, img.get("mimeType", "image/png"),
                out_dir / "tex" / f"{tex_name}.ktx2", ktx_bin, Path(tmp),
                cap, srgb,
            )
        img.clear()
        img.update({"name": tex_name, "mimeType": "image/ktx2",
                    "uri": f"tex/{tex_name}.ktx2"})
        textures.append({
            "file": f"tex/{tex_name}.ktx2", "kind": kind,
            "bytes": (out_dir / "tex" / f"{tex_name}.ktx2").stat().st_size,
            "width": w, "height": h, "gpu_bytes": gpu,
        })
    # Reempaqueta el BIN sin las imagenes y remapea bufferViews.
    remap = {}
    new_bin = bytearray()
    new_views = []
    for i, view in enumerate(gltf["bufferViews"]):
        if i in image_views:
            continue
        remap[i] = len(new_views)
        off = view.get("byteOffset", 0)
        chunk = bin_chunk[off:off + view["byteLength"]]
        new_bin += b"\x00" * (-len(new_bin) % 4)
        view = dict(view, byteOffset=len(new_bin))
        new_bin += chunk
        new_views.append(view)
    gltf["bufferViews"] = new_views
    for acc in gltf.get("accessors", []):
        if "bufferView" in acc:
            acc["bufferView"] = remap[acc["bufferView"]]
    gltf["buffers"][0]["byteLength"] = len(new_bin)
    write_glb(glb_path, gltf, bytes(new_bin))
    return textures


def import_model(name, spec, root, out_dir, ktx_bin):
    pid, res, hi_max, lo_max, diff_max, nor_max, hang = spec
    gltf_path, hashes, info = download(pid, res, root / ".cache" / "polyhaven")
    out_glb = out_dir / f"{name}.glb"
    out_glb.parent.mkdir(parents=True, exist_ok=True)
    proc = subprocess.run(
        ["blender", "-b", "--factory-startup", "-noaudio",
         "--python", str(root / "tools" / "polyhaven" / "blender_process.py"),
         "--", str(gltf_path), str(out_glb), name,
         str(hi_max), str(lo_max), "1" if hang else "0"],
        capture_output=True, text=True, timeout=600,
    )
    result = None
    for line in proc.stdout.splitlines():
        if line.startswith("RESULT "):
            result = json.loads(line[7:])
    if result is None:
        raise SystemExit(f"{name}: Blender fallo\n{proc.stdout[-2000:]}\n{proc.stderr[-2000:]}")
    if result["hi_tris"] > MAX_HI_TRIS or result["lo_tris"] > MAX_LO_TRIS:
        raise SystemExit(f"{name}: tris hi/lo {result['hi_tris']}/{result['lo_tris']} sobre presupuesto")
    textures = extract_textures(name, out_glb, out_dir, ktx_bin, diff_max, nor_max)
    gpu = sum(t["gpu_bytes"] for t in textures)
    if gpu > MAX_TEXTURE_GPU_BYTES:
        raise SystemExit(f"{name}: texturas GPU {gpu} sobre presupuesto")
    entry = {
        "name": name,
        "file": f"{name}.glb",
        "bytes": out_glb.stat().st_size,
        "polyhaven_id": pid,
        "polyhaven_url": f"https://polyhaven.com/a/{pid}",
        "authors": info.get("authors", {}),
        "license": "CC0",
        "source_resolution": res,
        "source_sha256": hashes,
        "dims_m": result["dims_m"],
        "origin": ("anclaje de techo (y=0, cuelga hacia -y), centrado en x/z"
                   if hang else "suelo (y=0), centrado en x/z, frente +Z"),
        "source_tris": result["source_tris"],
        "hi_tris": result["hi_tris"],
        "lo_tris": result["lo_tris"],
        "textures": textures,
        "texture_gpu_bytes": gpu,
    }
    print(f"{name} ({pid}): hi {result['hi_tris']} tris, lo {result['lo_tris']}, "
          f"dims {result['dims_m']}, tex GPU {gpu} B")
    return entry


def main():
    only = None
    args = sys.argv[1:]
    if "--only" in args:
        only = args[args.index("--only") + 1].split(",")
    root = Path(__file__).resolve().parents[2]
    out_dir = root / "assets" / "polyhaven"
    ktx_bin = ktx_bin_dir(root)
    names = only or list(MODELS)
    entries = []
    manifest_path = out_dir / "manifiesto.json"
    if only and manifest_path.exists():
        old = {e["name"]: e for e in json.loads(manifest_path.read_text())["models"]}
        entries = [old[n] for n in MODELS if n in old and n not in names]
    entries += [import_model(n, MODELS[n], root, out_dir, ktx_bin) for n in names]
    entries.sort(key=lambda e: list(MODELS).index(e["name"]))
    manifest = {
        "provenance": "Muebles de Poly Haven (https://polyhaven.com), licencia CC0 "
        "(https://polyhaven.com/license), descargados de su API y procesados con "
        "tools/polyhaven/import.py (Blender hi/lo + texturas KTX2/BC7). Atribucion "
        "por modelo en authors/polyhaven_url; no es obligatoria con CC0.",
        "budgets": {
            "max_hi_tris": MAX_HI_TRIS,
            "max_lo_tris": MAX_LO_TRIS,
            "max_texture_gpu_bytes": MAX_TEXTURE_GPU_BYTES,
            "max_total_texture_gpu_bytes": MAX_TOTAL_TEXTURE_GPU_BYTES,
        },
        "models": entries,
    }
    manifest_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
    total_gpu = sum(e["texture_gpu_bytes"] for e in entries)
    if total_gpu > MAX_TOTAL_TEXTURE_GPU_BYTES:
        raise SystemExit(f"texturas GPU totales {total_gpu} sobre presupuesto")
    print(f"manifiesto.json: {len(entries)} modelos, texturas GPU {total_gpu} bytes")


if __name__ == "__main__":
    main()
