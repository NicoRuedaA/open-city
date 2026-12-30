"""Alto de verdad de las casas de Murcia, medido con láser desde un avión por el IGN.

    python3 alturas.py <heights.json.gz de murcia3d> <plantas.json> <carpeta para las descargas> <salida.json.gz>

murcia3d calcula el alto con las plantas del Catastro (3,1 m por planta y 1 más), que no cuenta entreplantas,
bajos altos ni áticos. Aquí se mira el modelo de superficies de edificios (MDSnE, un punto cada 2,5 m;
CC BY 4.0 scne.es) y se escribe el mismo fichero con las plantas que caben en el alto medido. Se usa en el
paso 1 del LEEME en lugar del original. Las nueve casas en las que se entra siguen con las del Catastro.
"""
import gzip, json, sys, urllib.request
from pathlib import Path

import numpy as np
import shapely
import tifffile
from pyproj import Transformer
from shapely import affinity
from shapely.geometry import Polygon, box
from shapely.ops import unary_union

SERVICE = "https://wcs-mds.idee.es/mds?service=WCS&version=2.0.1&request=GetCoverage&format=image/tiff&coverageId=mdsn_e025"
OX, OY = Transformer.from_crs(4326, 25830, always_xy=True).transform(-1.1285, 37.9838)
AREA = (-1000.0, -1000.0, 700.0, 700.0)  # x al este y z al sur, en metros de murcia3d: los cuatro cuadrados y su fondo
STOREY, REST = 3.1, 1.0


def raster(folder):
    path = folder / "mdsne_murcia.tif"
    if not path.exists():
        x0, z0, x1, z1 = AREA
        url = f"{SERVICE}&subset=x({x0 + OX:.1f},{x1 + OX:.1f})&subset=y({OY - z1:.1f},{OY - z0:.1f})"
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "CityAssetFetcher/1.0"}), timeout=90) as r:
            data = r.read()
        assert data[:2] in (b"II", b"MM"), data[:300]
        path.write_bytes(data)
    with tifffile.TiffFile(path) as t:
        page = t.pages[0]
        a, step, tie = page.asarray().astype(float), page.tags["ModelPixelScaleTag"].value[0], page.tags["ModelTiepointTag"].value
    a[(a < 0) | (a > 300)] = 0
    return a, tie[3] - OX, OY - tie[4], step


if __name__ == "__main__":
    rows = json.load(gzip.open(sys.argv[1], "rt"))
    keep = unary_union([Polygon(np.reshape(b["r"][0], (-1, 2))).buffer(0) for b in json.load(open(sys.argv[2]))["quitadas"]])
    folder = Path(sys.argv[3])
    folder.mkdir(parents=True, exist_ok=True)
    a, west, north, step = raster(folder)
    frame = box(*AREA)
    seen = changed = 0
    for row in rows:
        # Este fichero cuenta la segunda medida hacia el norte; el resto de murcia3d, hacia el sur.
        shape = affinity.scale(unary_union([Polygon(r[0], r[1:]).buffer(0) for r in row[2]]), 1, -1, origin=(0, 0))
        if row[1] < 1 or shape.area < 40 or not frame.contains(shape) or shape.representative_point().within(keep):
            continue
        # Solo el centro del tejado, a más de un punto del borde: en los patios y las partes estrechas se
        # cuela el alto de la casa de al lado.
        inside = shape.buffer(-2.5)
        if inside.is_empty:
            continue
        x0, z0, x1, z1 = inside.bounds
        c, r = np.arange(int((x0 - west) / step), int((x1 - west) / step) + 1), np.arange(int((z0 - north) / step), int((z1 - north) / step) + 1)
        x, z = np.meshgrid(west + (c + 0.5) * step, north + (r + 0.5) * step)
        v = a[r[0]:r[-1] + 1, c[0]:c[-1] + 1][shapely.contains_xy(inside, x, z)]
        roof = v[v >= 2.0]
        if len(roof) < 6 or len(roof) < 0.75 * len(v) or np.ptp(np.percentile(roof, [20, 80])) > STOREY:
            continue
        seen += 1
        floors = max(1, round((float(np.median(roof)) - REST) / STOREY))
        if floors != row[1]:
            changed += 1
            row[1] = floors
    with gzip.open(sys.argv[4], "wt") as f:
        json.dump(rows, f, separators=(",", ":"))
    print(seen, "partes de casa medidas;", changed, "con otras plantas")
