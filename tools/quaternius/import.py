#!/usr/bin/env python3
"""Descarga modelos de Quaternius (CC0) desde Poly Pizza y los deja en
assets/quaternius/ con manifiesto de procedencia y hashes.

Modelos (verificado en la ficha de Poly Pizza el 2026-12-20, todos
«Public Domain (CC0)», de 2021/2022, anteriores al cambio de licencia
QAL de Quaternius de 2026; el CC0 concedido es irrevocable):

- Rifle: «Assault Rifle» del Ultimate Guns Pack
  (https://poly.pizza/bundle/Ultimate-Guns-Pack-cpgUfI4t2F),
  modelo https://poly.pizza/m/fpLucho45C
- Pistola: «Pistol» del mismo pack, https://poly.pizza/m/J3i9KDQ3kt
- Lanzamisiles: el pack no trae lanzamisiles; «Rocket Launcher» suelto
  de Quaternius, https://poly.pizza/m/GCqUvqleqN. Se recolorea en el
  GLB (rojo -> verde oliva, anillos claros -> metal oscuro) porque el
  original es rojo de juguete; es la única modificación.

La descarga resuelve la URL del GLB desde la ficha del modelo (la misma
que usa su visor), con timeout y verificación SHA-256 contra el hash
fijado abajo: si la fuente cambia, el importador falla en vez de meter
otro binario en el repo. Uso: python3 tools/quaternius/import.py

Interior (2026-12-20): cocina y baño del Ultimate House Interior Pack
(https://quaternius.com/packs/ultimatehomeinterior.html, licencia CC0
en la ficha del pack; la descarga directa del pack es una carpeta de
Google Drive con la cuota excedida, así que se bajan las piezas sueltas
de Poly Pizza, cada una «Public Domain (CC0)» verificado en su ficha el
2026-12-20). Vienen a ~1,8x el tamaño real y con la porcelana gris
oscura: se normalizan a metros con Blender (tools/quaternius/
blender_process.py, nodos hi/lo como Poly Haven) y se recolorean a
porcelana clara y tonos apagados del interior del juego. Amueblan los
pisos tipo héroe de planta baja del frente (city_render::interior).
"""

import hashlib
import json
import re
import struct
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "quaternius"
CACHE = ROOT / ".cache" / "quaternius"
TIMEOUT_S = 30

MODELS = [
    {
        "name": "rifle",
        "file": "rifle.glb",
        "title": "Assault Rifle",
        "pack": "Ultimate Guns Pack",
        "poly_pizza_id": "fpLucho45C",
        "poly_pizza_url": "https://poly.pizza/m/fpLucho45C",
        "download_url": "https://static.poly.pizza/db2d564c-63b2-4316-a89e-0f7d7a2416c9.glb",
        "bundle_url": "https://poly.pizza/bundle/Ultimate-Guns-Pack-cpgUfI4t2F",
        "source_sha256": "34f9ea1e664444b024e29c3ad5e910912716b570fe803ce965df19c8ce6907a1",
        "tris": 1388,
        "modifications": "ninguna (bytes originales)",
    },
    {
        "name": "pistol",
        "file": "pistol.glb",
        "title": "Pistol",
        "pack": "Ultimate Guns Pack",
        "poly_pizza_id": "J3i9KDQ3kt",
        "poly_pizza_url": "https://poly.pizza/m/J3i9KDQ3kt",
        "download_url": "https://static.poly.pizza/f5a88c73-af97-49ca-8650-4bde579d2f80.glb",
        "bundle_url": "https://poly.pizza/bundle/Ultimate-Guns-Pack-cpgUfI4t2F",
        "source_sha256": "4622ab2909aa0f4e88b74a13f52f9e28183a6ff5fca5896fc7e98d44008f2148",
        "tris": 968,
        "modifications": "ninguna (bytes originales)",
    },
    {
        "name": "launcher",
        "file": "launcher.glb",
        "title": "Rocket Launcher",
        "pack": None,
        "poly_pizza_id": "GCqUvqleqN",
        "poly_pizza_url": "https://poly.pizza/m/GCqUvqleqN",
        "download_url": "https://static.poly.pizza/4b445cbf-38b6-43f3-afd6-32d88e8f074b.glb",
        "bundle_url": None,
        "source_sha256": "a72bedf2d0e5da57d71af7a7aea2e97123dbbce3bf26da2b375fd0abed0142e2",
        "tris": 1228,
        "modifications": "recoloreo de materiales en el GLB: Red -> verde oliva, Grey -> metal oscuro",
        "recolor": {
            # baseColorFactor es lineal; valores ~ sRGB(0.23,0.30,0.16) y sRGB(0.22,0.23,0.22)
            "Red": [0.043, 0.073, 0.022, 1.0],
            "Grey": [0.040, 0.045, 0.040, 1.0],
        },
    },
]


# Cocina/baño del Ultimate House Interior Pack vía Poly Pizza (CC0 por
# ficha, verificado 2026-12-20). ancho_m: ancho real objetivo (la escala
# de autor es ~1,8x); yaw: giro previo en Blender (bañera: eje largo en Y).
INTERIOR = [
    {"name": "cocina_nevera", "file": "cocina_nevera.glb", "title": "Kitchen Fridge",
     "pack": "Ultimate House Interior Pack", "poly_pizza_id": "8sjRm8fnHh",
     "download_url": "https://static.poly.pizza/f4b6db1d-0eed-48b1-9a59-df879aaee393.glb",
     "source_sha256": "65437d539065381839fdfdff5ea10b7133d28e762e38ff1b6d7e3723f798e408",
     "ancho_m": 0.75, "yaw_deg": 0},
    {"name": "cocina_horno", "file": "cocina_horno.glb", "title": "Oven (Kitchen_Oven_Large)",
     "pack": "Ultimate House Interior Pack", "poly_pizza_id": "VNjPRwui7t",
     "download_url": "https://static.poly.pizza/9da28115-a156-414e-ab66-159052279eaf.glb",
     "source_sha256": "be6d232fd72e4b4177b86717a8fd638c627a122ab0aa1e5dade1132443c60b06",
     "ancho_m": 0.62, "yaw_deg": 0},
    {"name": "cocina_fregadero", "file": "cocina_fregadero.glb", "title": "Kitchen Sink",
     "pack": "Ultimate House Interior Pack", "poly_pizza_id": "VZCFQj3C7Q",
     "download_url": "https://static.poly.pizza/df5d73a4-4062-465c-8006-d7b691de66cf.glb",
     "source_sha256": "7111ce2dba2eb97d1fdd1c815b970d427b259bd41c73072bb9a2a73707adf8d3",
     "ancho_m": 0.62, "yaw_deg": 0},
    {"name": "bano_wc", "file": "bano_wc.glb", "title": "Toilet (Bathroom_Toilet)",
     "pack": "Ultimate House Interior Pack", "poly_pizza_id": "WAu50yGFVt",
     "download_url": "https://static.poly.pizza/e3c404e8-3149-49ca-92dc-a81d972b71b8.glb",
     "source_sha256": "c81348cadc00f84f8cd5df3db31e872280a6b969feb993f45b385ff491ead29b",
     "ancho_m": 0.42, "yaw_deg": 0},
    {"name": "bano_banera", "file": "bano_banera.glb", "title": "Bathtub (Bathroom_Bathtub)",
     "pack": "Ultimate House Interior Pack", "poly_pizza_id": "wrOzCX3k48",
     "download_url": "https://static.poly.pizza/916247c4-bc9f-4dcc-917e-a19f8cab760e.glb",
     "source_sha256": "13e504cacacbd003bc71615fa07212fcf87dfdf7ef8ff1be7ea7be0a1a810945",
     "ancho_m": 1.70, "yaw_deg": 90},
    {"name": "bano_lavabo", "file": "bano_lavabo.glb", "title": "Bathroom Sink",
     "pack": "Ultimate House Interior Pack", "poly_pizza_id": "OMCJDgMUui",
     "download_url": "https://static.poly.pizza/fe1011fc-a48c-4fab-8c96-a97a819a68cf.glb",
     "source_sha256": "e7ab87e3f6941b8893fc70b88a3ae5e778b47fc8e7851738ca789de074471323",
     "ancho_m": 0.60, "yaw_deg": 0},
    {"name": "bano_lavadora", "file": "bano_lavadora.glb", "title": "Washing Machine (Bathroom_WashingMachine)",
     "pack": "Ultimate House Interior Pack", "poly_pizza_id": "UFxsKNSl8W",
     "download_url": "https://static.poly.pizza/e6b5e36e-6541-47be-992e-9b3bf0196321.glb",
     "source_sha256": "2fe7f503be82369606da54e2428c57244c8690f3d03592403ad7a60d4610d13a",
     "ancho_m": 0.60, "yaw_deg": 0},
    {"name": "bano_toallero", "file": "bano_toallero.glb", "title": "Towel Rack (Bathroom_Towel)",
     "pack": "Ultimate House Interior Pack", "poly_pizza_id": "8R9fXwL11r",
     "download_url": "https://static.poly.pizza/1748df2d-c41a-4815-81ef-a25a3ee29cbe.glb",
     "source_sha256": "05feb7f40b486b88ddcc9d4702da5184e493fd7b3dd4dcb453695642eac739b5",
     "ancho_m": 0.55, "yaw_deg": 0},
]

# Recoloreo del interior: la porcelana de autor es gris medio (baseColor
# lineal 0,36) y en la luz del juego se lee sucia; se pasa a porcelana
# clara y tonos apagados a juego con el interior procedural/Poly Haven.
# Valores lineales (~sRGB entre paréntesis).
INTERIOR_RECOLOR = {
    "White": [0.846, 0.827, 0.767, 1.0],       # porcelana (0.93, 0.92, 0.89)
    "Grey": [0.355, 0.380, 0.393, 1.0],        # gris claro (0.62, 0.64, 0.65)
    "Black": [0.022, 0.022, 0.025, 1.0],       # (0.16, 0.16, 0.17)
    "LightMetal": [0.264, 0.284, 0.304, 1.0],  # (0.55, 0.57, 0.58)
    "DarkMetal": [0.073, 0.078, 0.084, 1.0],   # (0.30, 0.31, 0.32)
    "Glass": [0.014, 0.019, 0.025, 1.0],       # cristal de horno oscuro
    "Kitchen": [0.148, 0.216, 0.166, 1.0],     # mueble salvia (0.42, 0.50, 0.44)
    "KitchenTop": [0.571, 0.510, 0.423, 1.0],  # encimera piedra (0.78, 0.74, 0.68)
    "Red": [0.355, 0.106, 0.064, 1.0],         # toalla terracota (0.62, 0.36, 0.28)
}


def fetch(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(req, timeout=TIMEOUT_S) as resp:
        return resp.read()


def download(model: dict) -> bytes:
    cached = CACHE / f"{model['poly_pizza_id']}.glb"
    if cached.exists():
        data = cached.read_bytes()
        if hashlib.sha256(data).hexdigest() == model["source_sha256"]:
            return data
    url = model.get("poly_pizza_url") or f"https://poly.pizza/m/{model['poly_pizza_id']}"
    page = fetch(url).decode("utf-8", "replace")
    match = re.search(r"https://static\.poly\.pizza/[a-f0-9-]+\.glb", page)
    if not match:
        sys.exit(f"sin URL de GLB en {url}")
    model["download_url"] = match.group(0)
    data = fetch(match.group(0))
    digest = hashlib.sha256(data).hexdigest()
    if digest != model["source_sha256"]:
        sys.exit(
            f"hash distinto para {model['name']}: {digest} != {model['source_sha256']}; "
            "la fuente cambió, revisar licencia y modelo antes de actualizar el hash"
        )
    CACHE.mkdir(parents=True, exist_ok=True)
    cached.write_bytes(data)
    return data


def recolor_glb(data: bytes, recolor: dict) -> bytes:
    assert data[:4] == b"glTF", "no es un GLB"
    json_len = struct.unpack("<I", data[12:16])[0]
    gltf = json.loads(data[20 : 20 + json_len])
    rest = data[20 + json_len :]
    for material in gltf.get("materials", []):
        if material.get("name") in recolor:
            material["pbrMetallicRoughness"]["baseColorFactor"] = recolor[material["name"]]
    chunk = json.dumps(gltf, separators=(",", ":")).encode()
    chunk += b" " * (-len(chunk) % 4)
    total = 12 + 8 + len(chunk) + len(rest)
    return (
        b"glTF"
        + struct.pack("<II", 2, total)
        + struct.pack("<I", len(chunk))
        + b"JSON"
        + chunk
        + rest
    )


def import_interior(model: dict) -> dict:
    """Descarga, normaliza con Blender (hi/lo, metros) y recolorea."""
    data = download(model)
    src = CACHE / f"{model['poly_pizza_id']}.glb"
    out = OUT / model["file"]
    proc = subprocess.run(
        ["blender", "-b", "--factory-startup", "-noaudio",
         "--python", str(ROOT / "tools" / "quaternius" / "blender_process.py"),
         "--", str(src), str(out), model["name"],
         str(model["ancho_m"]), str(model["yaw_deg"])],
        capture_output=True, text=True, timeout=300,
    )
    result = None
    for line in proc.stdout.splitlines():
        if line.startswith("RESULT "):
            result = json.loads(line[7:])
    if result is None:
        sys.exit(f"{model['name']}: Blender falló\n{proc.stdout[-1500:]}\n{proc.stderr[-1500:]}")
    out.write_bytes(recolor_glb(out.read_bytes(), INTERIOR_RECOLOR))
    entry = {k: v for k, v in model.items() if k not in ("ancho_m", "yaw_deg")}
    entry.update(
        poly_pizza_url=f"https://poly.pizza/m/{model['poly_pizza_id']}",
        author="Quaternius",
        license="CC0-1.0",
        license_url="https://creativecommons.org/publicdomain/zero/1.0/",
        modifications=(
            "escala de autor (~1,8x) normalizada a metros, origen en el suelo, "
            "frente +Z, nodos hi/lo (lo diezmado al 45 %), recoloreo a porcelana "
            "clara y tonos apagados (INTERIOR_RECOLOR en el importador)"
        ),
        dims_m=result["dims_m"],
        source_tris=result["source_tris"],
        hi_tris=result["hi_tris"],
        lo_tris=result["lo_tris"],
        bytes=out.stat().st_size,
        sha256=hashlib.sha256(out.read_bytes()).hexdigest(),
    )
    print(f"{model['file']}: hi {result['hi_tris']} tris, lo {result['lo_tris']}, "
          f"dims {result['dims_m']}")
    return entry


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    manifest_models = []
    for model in MODELS:
        data = download(model)
        if "recolor" in model:
            data = recolor_glb(data, model.pop("recolor"))
        (OUT / model["file"]).write_bytes(data)
        entry = {k: v for k, v in model.items()}
        entry.update(
            author="Quaternius",
            license="CC0-1.0",
            license_url="https://creativecommons.org/publicdomain/zero/1.0/",
            bytes=len(data),
            sha256=hashlib.sha256(data).hexdigest(),
        )
        manifest_models.append(entry)
        print(f"{model['file']}: {len(data)} bytes sha256={entry['sha256'][:16]}...")
    manifest_models += [import_interior(m) for m in INTERIOR]
    manifest = {
        "provenance": (
            "Modelos de Quaternius con licencia CC0-1.0 (dominio público), "
            "descargados de Poly Pizza con tools/quaternius/import.py: las armas "
            "del Ultimate Guns Pack y la cocina/baño del Ultimate House Interior "
            "Pack (https://quaternius.com/packs/ultimatehomeinterior.html, CC0 en "
            "la ficha del pack; su descarga directa es una carpeta de Google "
            "Drive con la cuota excedida el 2026-12-20, por eso las piezas "
            "sueltas de Poly Pizza). Licencia verificada en cada ficha el "
            "2026-12-20 («Public Domain (CC0)», modelos anteriores al cambio a "
            "QAL de Quaternius en 2026; el CC0 concedido es irrevocable y "
            "permite redistribuir en este repo abierto). Atribución no "
            "obligatoria; queda registrada aquí y en CREDITS.md."
        ),
        "models": manifest_models,
    }
    (OUT / "manifiesto.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n"
    )
    print(f"manifiesto: {OUT / 'manifiesto.json'}")


if __name__ == "__main__":
    main()
