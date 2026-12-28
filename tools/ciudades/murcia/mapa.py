"""Minimapa de Murcia: aceras y calzada de streets/, el río y los puentes de scenery/, y las casas de las plantas del Catastro.

    python3 mapa.py <plantas.json de corre.mjs> <ciudades/murcia>

Mismos colores que `crates/city_app/src/map_art.rs`. Necesita pillow y shapely.
"""
import json, math, sys, tomllib
from pathlib import Path
from PIL import Image, ImageDraw
from shapely.geometry import Polygon
from shapely.ops import unary_union

data, city = json.load(open(sys.argv[1])), Path(sys.argv[2])
X0, Z0, X1, Z1 = tomllib.load(open(city / "city.toml", "rb"))["map"]["area"]
K, SS = 4, 2  # píxeles por metro, y cuántas veces más grande se dibuja antes de reducir
ROAD, WALK, LAWN, ROOF, EDGE, WATER = (12, 12, 12), (146, 146, 146), (58, 104, 44), (244, 244, 238), (176, 176, 170), (74, 132, 168)
k, (W, H) = K * SS, (int(X1 - X0), int(Z1 - Z0))
img = Image.new("RGB", (W * k, H * k), ROAD)
d = ImageDraw.Draw(img)
at = lambda pts: [((x - X0) * k, (z - Z0) * k) for x, z in pts]
read = lambda folder: [tomllib.load(open(f, "rb")) for f in sorted((city / folder).glob("*.toml"))]

for b in (b for s in read("streets") for b in s["block"]):
    d.polygon(at([c[:2] for c in b["corners"]]), fill=WALK)
scenery = read("scenery")
pieces = [p for s in scenery for g in s["group"] for p in g["pieces"]]
for p in pieces:
    if p["kind"] == "floor" and p["finish"] == "soil":
        x0, z0, x1, z1 = p["area"]
        d.polygon(at([(x0, z0), (x1, z0), (x1, z1), (x0, z1)]), fill=LAWN)
    elif p["kind"] == "paving" and p["finish"] == "soil":
        d.polygon(at(p["corners"]), fill=LAWN)
for h in (h for s in scenery for h in s.get("hollow", [])):
    d.polygon(at(c[:2] for c in h["corners"]), fill=WATER)
# Tableros de los puentes: las tiras anchas a ras de calle.
for p in pieces:
    if p["kind"] == "strip" and p["width"] > 1 and abs(p.get("y", 0)) < 0.5:
        (x0, z0), (x1, z1), w = p["from"], p["to"], p["width"] / 2
        n = math.dist((x0, z0), (x1, z1)); u, v = (z0 - z1) / n * w, (x1 - x0) / n * w
        d.polygon(at([(x0 + u, z0 + v), (x1 + u, z1 + v), (x1 - u, z1 - v), (x0 - u, z0 - v)]), fill=ROAD if "asphalt" in p["finish"] else WALK)
for p in pieces:
    if p["kind"] == "water" and p["look"] == "fountain":
        d.polygon(at(p["corners"]), fill=WATER)
mx, mz = data["move"]
houses = unary_union([Polygon([(r[i] + mx, r[i + 1] + mz) for i in range(0, len(r), 2)]).buffer(0) for b in data["buildings"] + [q for q in data["quitadas"] if q["por"] == "parcela"] if b["h"] > 2.2 for r in b["r"][:1]])
for h in getattr(houses, "geoms", [houses]):
    d.polygon(at(h.exterior.coords), fill=EDGE)
    inner = h.buffer(-1)
    for q in getattr(inner, "geoms", [inner]):
        if q.area:
            d.polygon(at(q.exterior.coords), fill=ROOF)
img.resize((W * K, H * K), Image.LANCZOS).quantize(64, dither=Image.Dither.NONE).save(city / "mapa.png", optimize=True)
