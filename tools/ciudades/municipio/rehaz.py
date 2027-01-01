#!/usr/bin/env python3
"""Rehace el municipio de una ciudad entera, de los datos oficiales al juego:

    python3 tools/ciudades/municipio/rehaz.py CIUDAD [--hilos N]

Deja los datos y el trabajo en `~/.cache/open-city-CIUDAD` y no vuelve a bajar lo que ya está. La primera vez
prepara allí mismo un Python con lo que hace falta. Qué hace cada paso: LEEME.md.
"""
import os
import subprocess
import sys
import time
import tomllib
from pathlib import Path

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parents[2]
PAQUETES = "numpy scipy shapely pyproj tifffile imagecodecs mapbox_earcut lxml pillow zstandard".split()


def python(cache):
    """El Python con las librerías, en la carpeta de trabajo."""
    exe = cache / "venv/bin/python"
    if not exe.exists():
        subprocess.run([sys.executable, "-m", "venv", cache / "venv"], check=True)
        subprocess.run([exe, "-m", "pip", "install", "--quiet", *PAQUETES], check=True)
    return exe


def main():
    if len(sys.argv) < 2 or not (AQUI.parent / sys.argv[1] / "datos.toml").is_file():
        listas = sorted(p.parent.name for p in AQUI.parent.glob("*/datos.toml"))
        raise SystemExit(f"rehaz.py CIUDAD [--hilos N]   ciudades: {', '.join(listas)}")
    ciudad, resto = sys.argv[1], sys.argv[2:]
    cache = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache")) / f"open-city-{ciudad}"
    datos, trabajo, destino = cache / "datos", cache / "trabajo", RAIZ / "ciudades" / ciudad
    trabajo.mkdir(parents=True, exist_ok=True)
    exe = python(cache)
    propios = tomllib.loads((AQUI.parent / ciudad / "datos.toml").read_text()).get("own_programs", [])
    pasos = [
        ["descarga.py", ciudad, datos],
        ["lee.py", ciudad, datos, trabajo / "datos.pickle"],
        ["mosaico.py", ciudad, datos, trabajo],
        ["genera.py", ciudad, datos, trabajo, destino, *resto],
        ["horizonte.py", ciudad, datos, destino],
        *([AQUI.parent / ciudad / p, destino] for p in propios),
    ]
    for programa, *cosas in pasos:
        antes = time.time()
        print(f"== {Path(programa).name}", flush=True)
        subprocess.run([exe, "-I", AQUI / programa, *cosas], check=True)
        print(f"== {Path(programa).name}: {time.time() - antes:.0f} s", flush=True)
    print(f"Hecho. Falta comprobarla: cargo comprobar {ciudad}")


if __name__ == "__main__":
    main()
