"""Ortofoto PNOA (IGN, CC BY 4.0) de un rectángulo del juego, en la misma cuadrícula que las plantas (EPSG:25830).

    pnoa.py x0 z0 x1 z1 px salida.jpg
"""
import sys, httpx
from pyproj import Transformer
OX, OY = Transformer.from_crs("EPSG:4326", "EPSG:25830", always_xy=True).transform(-1.1285, 37.9838)
x0, z0, x1, z1 = map(float, sys.argv[1:5]); px = int(sys.argv[5])
box = f"{x0-434+OX:.2f},{OY-(z1-120):.2f},{x1-434+OX:.2f},{OY-(z0-120):.2f}"
r = httpx.get("https://www.ign.es/wms-inspire/pnoa-ma", params=dict(SERVICE="WMS", VERSION="1.3.0", REQUEST="GetMap", LAYERS="OI.OrthoimageCoverage", STYLES="", CRS="EPSG:25830", BBOX=box, WIDTH=px, HEIGHT=round(px * (z1 - z0) / (x1 - x0)), FORMAT="image/jpeg"), timeout=45, follow_redirects=True)
assert r.headers["content-type"].startswith("image"), r.text[:400]
open(sys.argv[6], "wb").write(r.content); print(sys.argv[6], len(r.content))
