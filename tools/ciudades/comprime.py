"""Comprime con zstd los modelos de una ciudad, sin cambiarles el nombre: el juego los abre al leerlos.

    python3 comprime.py <ciudades/burgo_de_osma> [--abre]

Va sobre los .glb de models/ y de sus carpetas, y arboles.bin; lo que ya está comprimido se salta. --abre los deja como estaban, por
ejemplo para mirarlos en Blender o con pesa.py. Necesita el paquete zstandard de Python (o Python 3.14).
"""
import os, sys
from concurrent.futures import ThreadPoolExecutor
MARCA = b"\x28\xb5\x2f\xfd"
try:
    from compression import zstd
    aprieta, afloja = lambda b: zstd.compress(b, 19), zstd.decompress
except ImportError:
    import zstandard
    aprieta, afloja = lambda b: zstandard.ZstdCompressor(level=19).compress(b), lambda b: zstandard.ZstdDecompressor().decompress(b)


def lee(f):
    "Los bytes de un fichero, abierto si venía comprimido."
    with open(f, "rb") as h: b = h.read()
    return afloja(b) if b[:4] == MARCA else b


def uno(f, abre):
    with open(f, "rb") as h: b = h.read()
    ya = b[:4] == MARCA; o = b if ya != abre else afloja(b) if abre else aprieta(b)
    if o is not b:
        with open(f + ".nuevo", "wb") as h: h.write(o)
        os.replace(f + ".nuevo", f)      # nunca a medias
    return len(b), len(o)


def carpeta(d, abre=False):
    F = [f"{d}/{f}" for f in sorted(os.listdir(d)) if f.endswith(".glb") or f == "arboles.bin"]
    with ThreadPoolExecutor(os.cpu_count()) as ex: R = list(ex.map(lambda f: uno(f, abre), F))
    return sum(a for a, _ in R), sum(b for _, b in R)


if __name__ == "__main__":
    a, b = map(sum, zip(*(carpeta(d, "--abre" in sys.argv) for d, _, _ in os.walk(sys.argv[1] + "/models")))); print(f"{a / 1e6:.0f} MB → {b / 1e6:.0f} MB")
