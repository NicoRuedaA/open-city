"""Comprime las texturas que saca `corre.mjs` (BC7 con versiones pequeñas para lejos).

    python3 texturas.py <carpeta con los .png> <ciudades/murcia/models/tex>

Usa KTX-Software (OC_KTX_BIN, su carpeta bin/), igual que tools/materials.
"""
import os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

src, out = map(Path, sys.argv[1:])
ktx = str(Path(os.environ["OC_KTX_BIN"]) / "ktx")
out.mkdir(parents=True, exist_ok=True)


def one(png):
    name, space, _ = png.name.rsplit(".", 2)
    srgb = space == "srgb"
    with tempfile.TemporaryDirectory() as tmp:
        a, b = f"{tmp}/a.ktx2", f"{tmp}/b.ktx2"
        subprocess.run([ktx, "create", "--format", f"R8G8B8A8_{'SRGB' if srgb else 'UNORM'}", "--assign-tf", "srgb" if srgb else "linear", "--assign-primaries", "bt709", "--generate-mipmap", str(png), a], check=True)
        subprocess.run([ktx, "encode", "--codec", "uastc", "--uastc-quality", "2", a, b], check=True)
        subprocess.run([ktx, "transcode", "--target", "bc7", b, a], check=True)
        subprocess.run([ktx, "deflate", "--zstd", "18", a, str(out / f"{name}.ktx2")], check=True)
    return name


with ThreadPoolExecutor(6) as pool:
    print(len(list(pool.map(one, sorted(src.glob("*.png"))))), "texturas")
