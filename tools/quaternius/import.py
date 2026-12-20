#!/usr/bin/env python3
"""Descarga las armas de Quaternius (CC0) desde Poly Pizza y las deja en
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
"""

import hashlib
import json
import re
import struct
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
    page = fetch(model["poly_pizza_url"]).decode("utf-8", "replace")
    match = re.search(r"https://static\.poly\.pizza/[a-f0-9-]+\.glb", page)
    if not match:
        sys.exit(f"sin URL de GLB en {model['poly_pizza_url']}")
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
    manifest = {
        "provenance": (
            "Armas de Quaternius con licencia CC0-1.0 (dominio público), "
            "descargadas de Poly Pizza con tools/quaternius/import.py. "
            "Licencia verificada en cada ficha el 2026-12-20 («Public Domain "
            "(CC0)», modelos de 2021/2022, anteriores al cambio a QAL de "
            "Quaternius en 2026; el CC0 concedido es irrevocable y permite "
            "redistribuir en este repo abierto). Atribución no obligatoria; "
            "queda registrada aquí y en CREDITS.md."
        ),
        "models": manifest_models,
    }
    (OUT / "manifiesto.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n"
    )
    print(f"manifiesto: {OUT / 'manifiesto.json'}")


if __name__ == "__main__":
    main()
