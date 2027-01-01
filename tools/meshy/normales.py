#!/usr/bin/env python3
"""Pasa a float32 las normales de un GLB que vengan en otro formato.

Bevy no admite las normales de un byte por eje (`VEC3` `BYTE`, las que
escribe meshoptimizer): avisa con «Unsupported vertex attribute format»,
las descarta y pone normales planas, con muchos más vértices. Solo cambia
las normales; malla, UV, material e índices quedan igual.

Lo usa `import.py`. Suelto, arregla modelos ya importados y apunta su
tamaño nuevo en `manifiesto.json`; si ya están bien, no los toca:

    python3 tools/meshy/normales.py assets/meshy/*.glb
"""

import json
import struct
import sys
from pathlib import Path

FLOAT = 5126
# componentType -> (letra de struct, bytes, divisor), de la especificación glTF 2.0.
ENTEROS = {5120: ("b", 1, 127), 5122: ("h", 2, 32767)}


def a_float(gltf, bin_chunk):
    """(gltf, bin) con todas las normales en float32."""
    normales = {
        prim["attributes"]["NORMAL"]
        for mesh in gltf["meshes"]
        for prim in mesh["primitives"]
        if "NORMAL" in prim["attributes"]
    }
    cambiar = {i for i in normales if gltf["accessors"][i]["componentType"] != FLOAT}
    if not cambiar:
        return gltf, bin_chunk
    gltf = json.loads(json.dumps(gltf))
    nuevas = {}
    for i in cambiar:
        acc = gltf["accessors"][i]
        v = acc["bufferView"]
        if sum(a.get("bufferView") == v for a in gltf["accessors"]) > 1:
            raise SystemExit("las normales comparten bufferView con otros datos: no se pueden cambiar solas")
        view = gltf["bufferViews"][v]
        letra, size, div = ENTEROS[acc["componentType"]]
        stride = view.pop("byteStride", size * 3)
        base = view.get("byteOffset", 0) + acc.pop("byteOffset", 0)
        nuevas[v] = b"".join(
            struct.pack("<3f", *(max(c / div, -1.0) for c in struct.unpack_from(f"<3{letra}", bin_chunk, base + k * stride)))
            for k in range(acc["count"])
        )
        acc["componentType"] = FLOAT
        acc.pop("normalized", None)
    out = bytearray()
    for v, view in enumerate(gltf["bufferViews"]):
        start = view.get("byteOffset", 0)
        data = nuevas.get(v, bin_chunk[start : start + view["byteLength"]])
        out += b"\0" * (-len(out) % 4)
        view["byteOffset"], view["byteLength"] = len(out), len(data)
        out += data
    gltf["buffers"] = [{**gltf["buffers"][0], "byteLength": len(out)}]
    return gltf, out


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    for path in map(Path, sys.argv[1:]):
        buf = path.read_bytes()
        if buf[:4] != b"glTF":
            raise SystemExit(f"{path}: no es GLB")
        n = struct.unpack("<I", buf[12:16])[0]
        gltf, bin_chunk = json.loads(buf[20 : 20 + n]), buf[28 + n :]
        nuevo, out = a_float(gltf, bin_chunk)
        if nuevo is gltf:
            print(f"{path.name}: ya estaba bien")
            continue
        js = json.dumps(nuevo, separators=(",", ":")).encode()
        js += b" " * (-len(js) % 4)
        out += b"\0" * (-len(out) % 4)
        path.write_bytes(
            struct.pack("<IIIII", 0x46546C67, 2, 28 + len(js) + len(out), len(js), 0x4E4F534A)
            + js + struct.pack("<II", len(out), 0x004E4942) + out
        )
        lista = path.parent / "manifiesto.json"
        if lista.exists():
            doc = json.loads(lista.read_text(encoding="utf-8"))
            for m in doc["models"]:
                if m["file"] == path.name:
                    m["bytes"] = path.stat().st_size
            lista.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"{path.name}: {len(buf)} -> {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
