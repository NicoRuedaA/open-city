"""El suelo con cuestas de Murcia: de las alturas del IGN a `relief.toml`, con la misma herramienta que Santander.

    python3 suelo.py <mdt05.asc> <monumentos.json> <ciudades/murcia>

Las alturas son las del Modelo Digital del Terreno de 5 m (MDT05, IGN, CC BY 4.0). La altura 0 del juego son
42 m sobre el mar, la de casi todo el casco. Lee las calles y el río de `streets/` y `scenery/`.
Necesita numpy, scipy, shapely y pyproj.
"""
import json, sys, tomllib
from pathlib import Path
import numpy as np
import shapely
from scipy import ndimage, sparse
from scipy.sparse.linalg import spsolve
from shapely.geometry import LineString, Point, Polygon, box

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "santander"))
from relieve import Surface, level  # la misma cuenta para las dos ciudades

ZERO, CELL, PLAY, MARGIN = 42.0, 2.0, (0, -256, 512, 256), 64
STEEPEST = 0.08
MOVE = (434.0, 120.0)  # de murcia3d al juego
# El río del juego va 3,2 m por debajo del embarcadero, para que se pueda bajar andando: el de verdad, unos 6.
# `QUAY_Y` es la altura de la calle ahí; con ella suben el agua, el fondo y todo lo que hay en el río.
QUAY, QUAY_Y = Polygon([(266.5, 236.5), (271.8, 237.6), (270.6, 243.4), (265.2, 242.2)]), 1.3
WATER, RIVERBED = QUAY_Y - 3.2, QUAY_Y - 4.1


def load(city):
    """El suelo ya hecho, para apoyar en él lo demás."""
    t = tomllib.loads((Path(city) / "relief.toml").read_text())
    return Surface(*t["at"], t["cell"], np.array(t["heights"]))


def read(folder, city):
    return [tomllib.loads(f.read_text()) for f in sorted((city / folder).glob("*.toml"))]


def mdt(path):
    """Alturas del .asc, en metros sobre la cota 0, con la x y la z del juego."""
    from pyproj import Transformer
    text = Path(path).read_bytes().decode("latin1")
    lines = text[text.index("ncols"):].split("\n")
    h = {k: float(v) for k, v in (l.split() for l in lines[:5])}
    nc, nr, c = int(h["ncols"]), int(h["nrows"]), h["cellsize"]
    v = np.array(" ".join(lines[5:]).split("--wcs")[0].split()[:nc * nr], float).reshape(nr, nc)
    ox, oy = Transformer.from_crs("EPSG:4326", "EPSG:25830", always_xy=True).transform(-1.1285, 37.9838)
    xs = h["xllcorner"] + c / 2 + c * np.arange(nc) - ox + MOVE[0]
    zs = oy - (h["yllcorner"] + c * nr - c / 2 - c * np.arange(nr)) + MOVE[1]
    return v - ZERO, xs, zs


def banks(v, xs, zs, river):
    """Las alturas sin el cauce ni sus taludes: por encima del río, lo que hay entre una orilla y la otra.
    Tampoco los fosos sueltos (sótanos y obras). El modelo viene casi redondeado al metro: se busca lo más
    suave que cabe en ese redondeo."""
    v = ndimage.median_filter(v, 3)
    gx, gz = np.meshgrid(xs, zs)
    near = shapely.intersects(river.buffer(26), shapely.points(gx, gz))
    low = near & (v < 1.4) | shapely.intersects(river.buffer(4), shapely.points(gx, gz))
    low = ndimage.binary_dilation(low, iterations=1) & near
    low |= ndimage.binary_dilation(ndimage.grey_closing(np.where(low, 2.0, v), 9) - np.where(low, 2.0, v) > 1.2) & ~low
    # Suave en el hueco, fiel fuera.
    n, (rows, cols) = v.size, v.shape
    index = np.arange(n).reshape(rows, cols)
    eqs = [sparse.diags(np.where(low.ravel(), 0.0, 1.0))]
    for a, b in ((index[:, :-1], index[:, 1:]), (index[:-1], index[1:])):
        m = a.size
        eqs.append(sparse.csr_matrix((np.r_[np.full(m, 0.1), np.full(m, -0.1)], (np.r_[np.arange(m), np.arange(m)], np.r_[a.ravel(), b.ravel()])), shape=(m, n)))
    a = sparse.vstack(eqs).tocsr()
    v = spsolve((a.T @ a).tocsc(), a.T @ np.r_[np.where(low, 0, v).ravel(), np.zeros(a.shape[0] - n)]).reshape(rows, cols)
    h = v
    for _ in range(300):
        h = np.clip(ndimage.gaussian_filter(h, 2), v - 0.5, v + 0.5)
    return ndimage.gaussian_filter(h, 1.5)


def build(asc, monuments, city):
    v, xs, zs = mdt(asc)
    streets_, scenery = read("streets", city), read("scenery", city)
    river = shapely.union_all([Polygon(h["corners"]) for s in scenery for h in s.get("hollow", [])])
    smooth = banks(v, xs, zs, river)
    x0, z0, x1, z1 = PLAY
    area = box(*PLAY)

    def raw(x, z):
        i, j = (np.asarray(z) - zs[0]) / (zs[1] - zs[0]), (np.asarray(x) - xs[0]) / (xs[1] - xs[0])
        h = ndimage.map_coordinates(smooth, [i, j], order=1, mode="nearest")
        # Fuera de los cuatro cuadrados baja hasta la llanura del horizonte.
        out = np.hypot(np.maximum(np.maximum(x0 - x, x - x1), 0), np.maximum(np.maximum(z0 - z, z - z1), 0))
        t = np.clip((out - 10) / (MARGIN - 12), 0, 1)
        return h * (1 - t * t * (3 - 2 * t))

    streets = []
    for s in streets_:
        at = {n["id"]: n["at"] for n in s["node"]}
        for w in s["street"]:
            streets.append((LineString([at[i] for i in w["through"]]), max(w["lanes"]) + 5.0, STEEPEST))
    # Al Puente Viejo se entra a nivel y se cruza sin escalones.
    streets.append((LineString([(158, 206), (160.4, 227), (170.9, 261.8), (173, 270)]), 7.6, STEEPEST))
    pads = flats(monuments, city)
    first = level(raw, (x0 - MARGIN, z0 - MARGIN, x1 + MARGIN, z1 + MARGIN), CELL, streets, [], area.buffer(1e4))
    # Cada llano, a la altura media que ya tiene su sitio.
    gx, gz = np.meshgrid(first.x0 + CELL * np.arange(first.h.shape[1]), first.z0 + CELL * np.arange(first.h.shape[0]))
    grid = shapely.points(gx.ravel(), gz.ravel())
    levels = []
    for p in pads:
        q = p.buffer(CELL * 1.45, join_style="mitre")
        inside = shapely.intersects(q, grid)
        levels.append((q, QUAY_Y if p is QUAY else float(first.h.ravel()[inside].mean()), 60.0))
    return level(raw, (x0 - MARGIN, z0 - MARGIN, x1 + MARGIN, z1 + MARGIN), CELL, streets, levels, area.buffer(1e4)), river, levels


def flats(monuments, city):
    """Lo que tiene que estar a nivel: las casas en las que se entra, los templos, las fuentes, el ático y
    el embarcadero."""
    out = []
    for f in sorted((city / "parcels").glob("*/manifest.toml")):
        m = tomllib.loads(f.read_text())
        x, z = (m["district"][k] * 256 + m["module"][k] * 16 for k in (0, 1))
        side = int(m["size"].split("x")[0])
        out.append(box(x, z, x + side, z + side))
    out.append(Polygon([(372, 45), (472, 45), (472, 136), (372, 136)]))  # la Catedral
    out += [monuments[k] for k in ("ig_bartolome", "ig_lorenzo")]
    a = Point(279.3, 189.3).buffer(5)  # la fuente redonda de la Glorieta y sus dos estanques
    out += [a, box(244, 184, 266, 190), box(293, 188.5, 313.5, 194), Point(222.3, 183.7).buffer(3.4), Point(232.4, 183.4).buffer(1.6), Point(273, 194.1).buffer(1.2)]
    out += [Point(415.1, 39.8).buffer(2.6), Point(420.4, 145).buffer(2), Point(333.9, 195.6).buffer(2.6)]
    out += [box(283, 108, 301, 125), QUAY]
    return out


def temples(monuments):
    from pyproj import Transformer
    there = Transformer.from_crs("+proj=tmerc +lat_0=37.985 +lon_0=-1.140 +k=1 +x_0=0 +y_0=0 +ellps=GRS80 +units=m", "EPSG:25830", always_xy=True)
    ox, oy = Transformer.from_crs("EPSG:4326", "EPSG:25830", always_xy=True).transform(-1.1285, 37.9838)
    known = json.load(open(monuments))
    return {k: Polygon([(e - ox + MOVE[0], oy - n + MOVE[1]) for e, n in (there.transform(*q) for q in known[k]["footprint"])]).buffer(0) for k in ("ig_bartolome", "ig_lorenzo")}


if __name__ == "__main__":
    asc, monuments, city = sys.argv[1], sys.argv[2], Path(sys.argv[3])
    ground, river, levels = build(asc, temples(monuments), city)
    ground.write(city / "relief.toml", "# Altura del suelo de Murcia (docs/CIUDADES.md, apartado 3). Escrito por\n# tools/ciudades/murcia/suelo.py a partir del MDT05 (CC-BY 4.0 scne.es): no se edita a mano.\n# La altura 0 son 42 m sobre el nivel del mar.\n\n")
    q = QUAY.centroid
    print("embarcadero a", round(float(ground.at(q.x, q.y)), 2), "llanos", [round(l[1], 2) for l in levels])
