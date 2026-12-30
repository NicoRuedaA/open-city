"""Alto de verdad de las casas de Santander, medido con láser desde un avión por el IGN.

    python3 -I tools/ciudades/santander/alturas.py <copia de vuela-santander-mapas> <carpeta para las descargas>

El mapa abierto estima el alto por el número de plantas. Aquí se mira el modelo de superficies de edificios
(MDSnE, un punto cada 2,5 m; CC BY 4.0 scne.es) y se apunta en `alturas.json`, para cada casa que se ve
clara, cuánto levanta su tejado sobre la calle. `genera.py` lo usa en lugar de la estimación.
"""
import json, sys, urllib.request
from pathlib import Path

import numpy as np
import shapely
import tifffile
from pyproj import Transformer

TO_UTM = Transformer.from_crs(4326, 25830, always_xy=True)
SERVICE = "https://wcs-mds.idee.es/mds?service=WCS&version=2.0.1&request=GetCoverage&format=image/tiff&coverageId=mdsn_e025"
SIDE = 2000  # metros de cada trozo que se pide


def tile(folder, i, j):
    """Un trozo: alturas y su esquina noroeste."""
    path = folder / f"mdsne_{i}_{j}.tif"
    if not path.exists():
        box = f"&subset=x({i * SIDE},{(i + 1) * SIDE})&subset=y({j * SIDE},{(j + 1) * SIDE})"
        with urllib.request.urlopen(urllib.request.Request(SERVICE + box, headers={"User-Agent": "CityAssetFetcher/1.0"}), timeout=90) as r:
            data = r.read()
        if data[:2] not in (b"II", b"MM"):
            return None
        path.write_bytes(data)
    with tifffile.TiffFile(path) as t:
        page = t.pages[0]
        a, step, tie = page.asarray().astype(float), page.tags["ModelPixelScaleTag"].value[0], page.tags["ModelTiepointTag"].value
    a[(a < 0) | (a > 300)] = 0
    return a, tie[3], tie[4], step


def heights(folder, shapes):
    """Lo que levanta el tejado de cada planta, o None si no se ve claro."""
    tiles = {}
    for g in shapes:
        inside = g.buffer(-1.0) if g.area > 60 else g
        found = []
        x0, y0, x1, y1 = inside.bounds if not inside.is_empty else g.bounds
        for i in range(int(x0 // SIDE), int(x1 // SIDE) + 1):
            for j in range(int(y0 // SIDE), int(y1 // SIDE) + 1):
                if (i, j) not in tiles:
                    tiles[i, j] = tile(folder, i, j)
                if tiles[i, j] is None:
                    continue
                a, west, north, step = tiles[i, j]
                c = np.arange(max(0, int((x0 - west) / step)), min(a.shape[1], int((x1 - west) / step) + 1))
                r = np.arange(max(0, int((north - y1) / step)), min(a.shape[0], int((north - y0) / step) + 1))
                if len(c) and len(r):
                    x, y = np.meshgrid(west + (c + 0.5) * step, north - (r + 0.5) * step)
                    found.append(a[r[0]:r[-1] + 1, c[0]:c[-1] + 1][shapely.contains_xy(inside, x, y)])
        v = np.concatenate(found) if found else np.empty(0)
        roof = v[v >= 2.0]
        # Si buena parte de la planta está a ras de suelo, la casa ya no es la del mapa.
        yield round(float(np.median(roof)), 1) if len(roof) >= 6 and len(roof) >= 0.75 * len(v) else None


if __name__ == "__main__":
    source, folder = Path(sys.argv[1]), Path(sys.argv[2])
    folder.mkdir(parents=True, exist_ok=True)
    features = json.loads((source / "data/buildings.geojson").read_text())["features"]
    shapes = [shapely.transform(shapely.from_geojson(json.dumps(f["geometry"])), lambda c: np.column_stack(TO_UTM.transform(c[:, 0], c[:, 1]))).buffer(0) for f in features]
    out = {str(i): h for i, h in enumerate(heights(folder, shapes)) if h}
    (Path(__file__).resolve().parent / "alturas.json").write_text(json.dumps(out, separators=(",", ":")) + "\n")
    print(len(out), "casas medidas de", len(features))
