"""Sube los modelos de `exporta.ts`, hechos sobre un suelo llano, al terreno de relief.toml.

    python3 levanta.py <carpeta con los .glb> <ciudades/murcia>

Cada vértice sube lo que el suelo de debajo: las casas siguen la cuesta de su calle (en Murcia, casi nada) y no
quedan huecos entre ellas ni bajo sus muros. Lo que está en el río sube entero, como el agua, y lo que une la
calle con el río (los arcos del puente, el embarcadero) se estira entre los dos. Necesita numpy y shapely.
"""
import json, shutil, struct, sys
from pathlib import Path
import numpy as np
from suelo import QUAY_Y, load

HOME = {"catedral.glb": (384, 128), "barcas.glb": (384, 128)}
WET, DRY = -2.9, -0.5  # hasta dónde todo es río y desde dónde todo es calle
SUNK = 0.15  # lo que se entierran los muros: entre sus esquinas la calle puede hacer un poco de panza


def lift(x, y, z, ground):
    wet = np.clip((DRY - y) / (DRY - WET), 0, 1)
    return y + ground.at(x, z) * (1 - wet) + QUAY_Y * wet


def raise_model(src, dst, origin, ground):
    data = bytearray(src.read_bytes())
    size = struct.unpack("<I", data[12:16])[0]
    doc, start = json.loads(data[20:20 + size]), 28 + size
    for i in {p["attributes"]["POSITION"] for m in doc["meshes"] for p in m["primitives"]}:
        a = doc["accessors"][i]
        view = doc["bufferViews"][a["bufferView"]]
        assert a["componentType"] == 5126 and "byteStride" not in view
        p = np.frombuffer(data, "<f4", a["count"] * 3, start + view["byteOffset"] + a.get("byteOffset", 0)).reshape(-1, 3)
        low = np.abs(p[:, 1]) < 0.03
        p[:, 1] = p[:, 1] + QUAY_Y if src.name == "barcas.glb" else lift(p[:, 0] + origin[0], p[:, 1].astype(float), p[:, 2] + origin[1], ground)
        if src.name.startswith("casas_"):
            p[:, 1] -= np.where(low, SUNK, 0)
        a["min"], a["max"] = p.min(0).tolist(), p.max(0).tolist()
    text = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
    text += b" " * (-len(text) % 4)
    body = bytes(data[20 + size:])
    dst.write_bytes(struct.pack("<III", 0x46546C67, 2, 20 + len(text) + len(body)) + struct.pack("<II", len(text), 0x4E4F534A) + text + body)


if __name__ == "__main__":
    source, city = Path(sys.argv[1]), Path(sys.argv[2])
    ground = load(city)
    for f in sorted(source.glob("*.glb")):
        to = city / "models" / f.name
        if f.name.startswith(("casas_", "plaza_")):
            x, z = (int(v) for v in f.stem.split("_")[1:])
            raise_model(f, to, ((x + 0.5) * 256, (z + 0.5) * 256), ground)
        elif f.name in HOME:
            raise_model(f, to, HOME[f.name], ground)
        else:
            shutil.copy(f, to)  # las iglesias y las salas se apoyan enteras en su sitio
