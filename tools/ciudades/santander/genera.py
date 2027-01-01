"""Santander a partir del mapa abierto de Vuela Santander: escribe todo ciudades/santander menos
city.toml, crowd/ y el LEEME, que van a mano.

    python3 -I tools/ciudades/santander/genera.py <copia de vuela-santander-mapas> ciudades/santander

Necesita numpy, scipy, shapely, pyproj, tifffile, imagecodecs, mapbox_earcut, contourpy, etcpak,
zstandard y pillow. Cómo está pensado: LEEME.md, en esta carpeta.
"""
import json, math, sys, tomllib
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]  # con -I Python no mira en la carpeta del guion; glb.py es de todas

import contourpy
import mapbox_earcut as earcut
import numpy as np
import shapely
import tifffile
from PIL import Image, ImageDraw
from pyproj import Transformer
from scipy import ndimage
from shapely.geometry import LineString, MultiLineString, Point, Polygon, box
from shapely.ops import unary_union

import catedral
import interiores
from glb import Scene, erase, readable_colors, recut
from relieve import level
from texturas import FLOOR, borrow, write_all

SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
R = np.random.default_rng(1741)

# ------------------------------------------------------------------ medidas
# El (0, 0) del juego, en metros UTM 30N desde lon -3,80, lat 43,465 (x al este, z al sur).
TO_UTM = Transformer.from_crs(4326, 25830, always_xy=True)
ORIGIN = TO_UTM.transform(-3.80, 43.465)
SHIFT = (848.0, -256.0)
ZONES = [(0, 0), (1, 0), (2, 0)]
# Se anda por tres distritos y por el muelle del Centro Botín, que cae justo al sur.
EXTRA = box(436, 255, 640, 330)
ALT0 = 4.1  # altitud real del Paseo de Pereda: la cota 0 del juego
SEA = -3.6
QUAY = -0.4  # lo más bajo que está un muelle; el relieve, al lado del agua, se queda corto
CELL = 2.0  # lado de los cuadros del suelo con cuestas
TRIANGLES = ((0, 0), (0, 1), (1, 0)), ((1, 1), (1, 0), (0, 1))  # los dos de cada cuadro
STEEPEST = 0.14  # cuesta máxima de una calle con tráfico; el juego admite 0,20
SLOPES = (-48.0, -48.0, 816.0, 376.0)  # lo que abarca: la parte jugable y un poco alrededor


def world(lonlat):
    e, n = TO_UTM.transform(lonlat[0], lonlat[1])
    return e - ORIGIN[0] + SHIFT[0], -(n - ORIGIN[1]) + SHIFT[1]


def layer(name):
    return json.loads((SRC / f"data/{name}.geojson").read_text())["features"]


# El paso inferior se describe en city.toml, que es de donde lo lee el juego.
UNDER = tomllib.loads((OUT / "city.toml").read_text()).get("underpass", [])
WALL = 0.4  # grueso de sus muros (crates/city_proto/src/underpass.rs)
# Hasta dónde se anda junto a la rampa del oeste y la calle que sale de ella: metros a cada lado.
CORRIDOR, CORRIDOR_END = 15.0, (270.0, 348.6)


def ramps(more=0.0):
    """Planta de las rampas del paso inferior, de muro a muro y `more` metros más por cada lado."""
    out = []
    for u in UNDER:
        axis, (a, b) = [p[:2] for p in u["axis"]], u["covered"]
        out += [LineString(p).buffer(u["half_width"] + more, cap_style="flat", join_style="mitre") for p in (axis[:a + 1], axis[b:])]
    return unary_union(out)


def corridor():
    """La parte jugable que añade la boca oeste. Empieza tres tramos antes, para que toque lo demás."""
    return unary_union([LineString([p[:2] for p in u["axis"][u["covered"][1] - 3:]] + [CORRIDOR_END]).buffer(CORRIDOR, cap_style="flat", join_style="mitre") for u in UNDER])


def parts(g):
    """Polígonos sueltos de cualquier geometría."""
    if g.is_empty:
        return []
    if g.geom_type == "Polygon":
        return [g]
    return [p for q in getattr(g, "geoms", []) for p in parts(q)]


def lines_of(g):
    if g.is_empty:
        return []
    if g.geom_type in ("LineString", "LinearRing"):
        return [g]
    return [p for q in getattr(g, "geoms", []) for p in lines_of(q)]


# ------------------------------------------------------------------ relieve
class Raster:
    def __init__(self, name):
        with tifffile.TiffFile(SRC / f"terrain/{name}.tif") as t:
            self.a = t.asarray().astype(float)
            tags = t.pages[0].tags
            self.sx, self.sz = tags["ModelPixelScaleTag"].value[:2]
            e, n = tags["ModelTiepointTag"].value[3:5]
        self.x0 = e - ORIGIN[0] + SHIFT[0] + self.sx / 2
        self.z0 = -(n - ORIGIN[1]) + SHIFT[1] + self.sz / 2
        # Donde hay mar se alarga la orilla: así los muelles acaban a plomo y no en rampa.
        wet = self.a <= -1.0
        near = ndimage.distance_transform_edt(wet, return_distances=False, return_indices=True)
        self.dry = self.a[tuple(near)]
        self.wet = wet

    def at(self, x, z, dry=True):
        i, j = (np.asarray(z, float) - self.z0) / self.sz, (np.asarray(x, float) - self.x0) / self.sx
        a = ndimage.map_coordinates(self.dry if dry else self.a, [np.atleast_1d(i), np.atleast_1d(j)], order=1, mode="nearest")
        return a if np.ndim(i) else a[0]

    def box(self):
        h, w = self.a.shape
        return self.x0, self.z0, self.x0 + (w - 1) * self.sx, self.z0 + (h - 1) * self.sz


CITY, FAR = Raster("terrain_city"), Raster("terrain_horizon")


# -------------------------------------------------------------------- costa
def land():
    coast = [(f["properties"]["kind"], [world(c) for c in f["geometry"]["coordinates"]]) for f in layer("coast")]
    x0, z0, x1, z1 = CITY.box()
    frame = box(x0, z0, x1, z1)
    # Tierra según el relieve: vale donde el mapa no trae costa (playas y la otra orilla).
    h, w = CITY.a.shape
    gen = contourpy.contour_generator(CITY.x0 + np.arange(w) * CITY.sx, CITY.z0 + np.arange(h) * CITY.sz, CITY.a, fill_type="OuterOffset")
    rough = []
    for pts, off in zip(*gen.filled(0.0, 1e4)):
        rings = [pts[a:b] for a, b in zip(off, off[1:])]
        rough.append(Polygon(rings[0], rings[1:]).buffer(0))
    rough = unary_union(rough)
    # La costa de la ciudad, enlazando cada trozo con el que empieza más cerca.
    open_, closed = [], []
    for kind, p in coast:
        (closed if math.dist(p[0], p[-1]) < 1 else open_).append(p)
    m = lambda x, z: (x + SHIFT[0], z + SHIFT[1])
    start = min(open_, key=lambda p: math.dist(p[0], m(-1283, 2764)))
    open_.remove(start)
    chain, gaps = list(start), []
    while math.dist(chain[-1], m(-6157, -1525)) > 700:
        # De la Magdalena se sale por su punta, no por la playa de enfrente.
        nxt = min(open_, key=lambda p: math.dist(p[0], chain[-1]) + (400 if p[0][0] < chain[-1][0] and chain[-1][0] > m(2050, 0)[0] and chain[-1][1] > m(0, -300)[1] else 0))
        if math.dist(nxt[0], chain[-1]) > 2200:
            break
        gaps.append(LineString([chain[-1], nxt[0]]))
        open_.remove(nxt)
        chain += nxt
    main = Polygon(chain + [(x0 - 9, chain[-1][1]), (x0 - 9, z1 + 9), (chain[0][0], z1 + 9)]).buffer(0)
    traced = unary_union([LineString(p) for _, p in coast]).buffer(30)
    free = unary_union([g.buffer(260, cap_style="flat") for g in gaps if g.length > 60]).difference(traced)
    out = main.difference(free).union(rough.intersection(free))
    # La otra orilla y los islotes, con la costa del relieve, sin repetir la de la ciudad.
    other = [p for p in parts(rough.difference(main.buffer(90))) if p.area > 3000]
    isles = [Polygon(p).buffer(0) for p in closed if len(p) > 3 and not main.contains(Point(p[0]))]
    out = unary_union([out, *other, *isles]).intersection(frame).buffer(0.01)
    return unary_union([Polygon(p.exterior, [r for r in p.interiors if Polygon(r).area > 200]) for p in parts(out) if p.area > 150]), coast


LAND, COAST = land()
RECTS = {z: box(z[0] * 256, z[1] * 256, z[0] * 256 + 256, z[1] * 256 + 256) for z in ZONES}
PLAY = max(parts(unary_union([*RECTS.values(), EXTRA, corridor()]).intersection(LAND)), key=lambda p: p.area)
PLAY = Polygon(PLAY.exterior).simplify(0.05)
shapely.prepare(PLAY)


def raw(x, z):
    """Altura real del terreno en el juego, sin los hoyos que hace el agua junto a los muelles."""
    d = np.hypot(np.maximum(np.maximum(SLOPES[0] - x, x - SLOPES[2]), 0), np.maximum(np.maximum(SLOPES[1] - z, z - SLOPES[3]), 0))
    return np.maximum(CITY.at(x, z) - ALT0, QUAY - d * 0.05)


def ground(x, z):
    """Altura del suelo en el juego: el de relief.toml y, alrededor, el terreno real."""
    x, z = np.broadcast_arrays(np.asarray(x, float), np.asarray(z, float))
    y = np.array(GROUND.at(x, z))
    away = (x < SLOPES[0]) | (x > SLOPES[2]) | (z < SLOPES[1]) | (z > SLOPES[3])
    if away.any():
        y[away] = raw(x[away], z[away])
    return y


def under(a, b, step=1.0):
    """Suelo más bajo y más alto a lo largo de un tramo."""
    t = np.linspace(0, 1, max(2, int(math.dist(a, b) / step) + 1))
    y = ground(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
    return float(y.min()), float(y.max())


def unders(a, b, step=1.0):
    """Lo mismo que `under`, para muchos tramos de una vez."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    n = np.maximum(2, (np.hypot(*(b - a).T) / step).astype(int) + 1)
    first = np.cumsum(n) - n
    t = ((np.arange(n.sum()) - first.repeat(n)) / (n - 1).repeat(n))[:, None]
    y = ground(*(a.repeat(n, 0) + (b - a).repeat(n, 0) * t).T)
    return list(zip(np.minimum.reduceat(y, first).tolist(), np.maximum.reduceat(y, first).tolist()))


# --------------------------------------------------------------- materiales
MATERIALS = {
    "liso": {"rough": 0.9},
    "cubierta": {"rough": 0.95},
    "teja": {"tex": "teja", "nor": "teja", "rough": 0.9},
    "hierba": {"tex": "suelo_parque", "nor": "suelo_parque"},
    "metal": {"rough": 0.45},
    "suelo": {"rough": 1.0},
    "hoja": {"rough": 1.0},
    **catedral.MATERIALS,
    **interiores.MATERIALS,
}
for s in ("ensanche", "ladrillo", "bloque", "mirador", "bajos"):
    MATERIALS[s] = {"tex": s, "arm": s, "nor": s}
    MATERIALS[s + "_lejos"] = {"tex": s, "arm": s}
MATERIALS["teja_lejos"] = {"tex": "teja", "rough": 0.9}


# ----------------------------------------------------------------- edificios
# Lo que levanta cada casa sobre su calle, medido con láser (alturas.py). Las que no salen, según el mapa.
MEASURED = json.loads((HERE / "alturas.json").read_text())


class House:
    def __init__(self, item):
        i, f = item
        p = f["properties"]
        q = Polygon([world(c) for c in f["geometry"]["coordinates"][0]])
        q = q if q.is_valid else max(parts(q.buffer(0)), key=lambda g: g.area, default=Polygon())
        self.poly = shapely.geometry.polygon.orient(q, 1.0)
        self.base, self.top, self.ridge = p["base_alt_m"], p["top_alt_m"], p.get("ridge_alt_m")
        self.glazed = p["glazed_balconies"]
        real = MEASURED.get(str(i))
        if real and not self.poly.is_empty:
            # El pie del mapa va 2,5 m por debajo del suelo más bajo. Lo medido es el tejado a media
            # cuesta: el alero queda la mitad de lo que sube por debajo.
            rise = min(self.ridge - self.top, 0.6 * real) if self.ridge else 0.0
            street = float(np.median(CITY.at(*np.asarray(self.poly.exterior.segmentize(4).coords).T)))
            self.top = max(street, self.base + 2.5) + real - rise / 2
            self.ridge = self.top + rise if self.ridge else None

    def roof(self):
        """Altura del alero en el juego: la real, y como poco una planta sobre el suelo."""
        if not hasattr(self, "eave"):
            x, z = np.asarray(self.poly.exterior.segmentize(4).coords).T
            self.eave = max(self.top - ALT0, float(ground(x, z).max()) + 2.4)
        return self.eave


HOUSES = [h for h in map(House, enumerate(layer("buildings"))) if not h.poly.is_empty and h.poly.area > 4]
TREE = shapely.STRtree([h.poly for h in HOUSES])
TINTS = {
    "ensanche": [(0.96, 0.93, 0.84), (0.97, 0.96, 0.93), (0.95, 0.89, 0.74), (0.90, 0.90, 0.88), (0.96, 0.88, 0.80), (0.88, 0.90, 0.88)],
    "ladrillo": [(0.93, 0.66, 0.52), (0.88, 0.74, 0.60), (0.80, 0.58, 0.48), (0.97, 0.88, 0.74)],
    "bloque": [(0.97, 0.96, 0.93), (0.93, 0.89, 0.80), (0.86, 0.87, 0.88), (0.96, 0.91, 0.76), (0.90, 0.82, 0.74)],
}


def triangulate(poly):
    """Vértices y triángulos de un polígono con huecos."""
    rings = [np.asarray(r.coords)[:-1] for r in (poly.exterior, *poly.interiors)]
    v = np.concatenate(rings)
    return v, earcut.triangulate_float64(v, np.cumsum([len(r) for r in rings]).astype(np.uint32)).reshape(-1, 3)


def cap(mesh, poly, height, col, up=True, tile=None, cells=False):
    """Tapa horizontal, o con la altura que diga `height(vértices)`. `cells`: partida por los
    triángulos del suelo, para que lo siga sin atravesarlo."""
    if poly.is_empty or poly.area < 0.05:
        return
    v, t = on_cells(poly) if cells else triangulate(poly)
    if not len(t):
        return
    y = height(v) if callable(height) else np.full(len(v), height)
    p = np.column_stack([v[:, 0], y, v[:, 1]])
    a, b, c = p[t[:, 0]], p[t[:, 1]], p[t[:, 2]]
    n = np.cross(b - a, c - a)
    flip = (n[:, 1] > 0) != up
    t = np.where(flip[:, None], t[:, [0, 2, 1]], t)
    n = np.where(flip[:, None], -n, n)
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    pos, nor = p[t].reshape(-1, 3), n.repeat(3, 0)
    if tile is None:
        uv = (0, 0)
    else:
        # A lo largo de la cornisa y cuesta arriba, en metros.
        along = np.column_stack([nor[:, 2], -nor[:, 0]])
        size = np.linalg.norm(along, axis=1, keepdims=True)
        along = np.where(size > 1e-4, along / np.maximum(size, 1e-9), [1.0, 0.0])
        d = pos[:, [0, 2]]
        cross = d[:, 0] * -along[:, 1] + d[:, 1] * along[:, 0]
        uv = np.column_stack([(d * along).sum(1), cross / np.maximum(nor[:, 1], 0.3)]) / tile
    mesh.add(pos, nor, uv, col, np.arange(len(pos)))


SHOP = 4.0  # alto de los bajos con escaparate


def faces(i, detail):
    """Lo que hace falta saber de una casa antes de levantar sus paredes."""
    h = HOUSES[i]
    r = np.random.default_rng(i)
    poly = h.poly
    top = h.roof()
    height = h.top - h.base - 2.5
    style = "ensanche" if h.glazed else r.choice(["ensanche", "ladrillo", "bloque"], p=[0.45, 0.22, 0.33])
    tint = np.array(TINTS[style][r.integers(len(TINTS[style]))]) * r.uniform(0.94, 1.03)
    ring = np.asarray(poly.exterior.coords)
    seg = ring[1:] - ring[:-1]
    size = np.hypot(seg[:, 0], seg[:, 1])
    keep = size > 0.05
    ring_a, ring_b, seg, size = ring[:-1][keep], ring[1:][keep], seg[keep], size[keep]
    d = seg / size[:, None]
    out = np.column_stack([d[:, 1], -d[:, 0]])
    # ¿Hasta qué altura tapa cada pared la casa de al lado? Se mira en varios puntos: si alguno
    # queda libre, la pared se construye entera.
    spots = np.array([0.04, 0.25, 0.5, 0.75, 0.96])
    probe = ring_a[:, None] + (ring_b - ring_a)[:, None] * spots[None, :, None] + out[:, None] * 0.45
    beside = np.full(len(size) * len(spots), -99.0)
    who, other = TREE.query(shapely.points(probe.reshape(-1, 2)), predicate="within")
    for w, o in zip(who, other):
        if o != i:
            beside[w] = max(beside[w], HOUSES[o].roof())
    beside = beside.reshape(-1, len(spots)).min(1)
    shop = SHOP if detail and height > 7 else 0.0
    shift = r.integers(4) / 4
    # Las filas de ventanas van a la misma altura en toda la casa, contando desde la fachada que
    # tiene el suelo más alto; donde baja la calle caben más plantas.
    lands = unders(ring_a, ring_b)
    first = max(hi for _, hi in lands) + shop
    return SimpleNamespace(**{k: v for k, v in locals().items() if k in "h r poly top height style tint d shop shift first".split()}, walls=list(zip(ring_a, ring_b, size, out, beside, lands)))


def lowest(f, high):
    """Altura de la primera fila de ventanas de una pared que tiene el suelo a `high`."""
    return f.first - FLOOR * max(0, math.floor((f.first - high - f.shop) / FLOOR + 0.12))


def sills(f, a, b, w, low):
    """Escaparates de una pared: sus dos lados, el suelo que tienen delante (bajo y alto) y dónde acaban."""
    bays = max(1, round(w / 3.0))
    posts = a + (b - a) * np.arange(bays + 1)[:, None] / bays
    return [(posts[k], posts[k + 1], sill, hi, low if low - sill < f.shop + 0.35 else sill + f.shop) for k, (sill, hi) in enumerate(unders(posts[:-1], posts[1:]))]


def open_house(i, front_of):
    """La casa `i` con una puerta y su interior, si cabe en alguna de sus paredes. `front_of`: por dónde se
    puede llegar andando."""
    f = faces(i, True)
    best = None
    if not f.shop:
        return None
    others = unary_union([HOUSES[k].poly for k in TREE.query(f.poly) if k != i])
    for n, (a, b, w, out, side, (land, high)) in enumerate(f.walls):
        low = lowest(f, high)
        if side >= f.top - 0.4 or side > high + 2 or w < 2.6 or low > f.top - 1.5:
            continue
        step = (f.top - low) / max(1, round((f.top - low) / FLOOR))
        for k, (_, _, sill, hi, sign) in enumerate(sills(f, a, b, w, low)):
            # Con la acera en cuesta la puerta quedaría enterrada por un lado.
            if (round(f.shift * 4) + k) % 4 == interiores.SHUTTER or hi - sill > 0.14 or low - sign > 0.6:
                continue
            room = interiores.Room(i, n, k, a, b, w, max(1, round(w / 3.0)), sill, sign, low, step, f.style, round(f.shift * 4))
            if room.k < 0.8 or not front_of.contains(room.plot(room.mid - 0.8, room.mid + 0.8, -1.5, -0.05)):
                continue
            if room.fit(f.poly.intersection(PLAY.buffer(-0.6)), others) and (best is None or room.score > best.score):
                best = room
    return best


def build(scene, i, cell, near, detail, room=None):
    """Una casa. `near`: se pasa por delante; `detail`: lleva bajos y miradores; `room`: por dónde se entra."""
    f = faces(i, detail)
    h, r, poly, top, height, style, tint, d, shop, shift = f.h, f.r, f.poly, f.top, f.height, f.style, f.tint, f.d, f.shop, f.shift
    tail = "" if near else "_lejos"
    walls, plain = scene.mesh(cell, style + tail), scene.mesh(cell, "liso")
    for number, (a, b, w, n, side, (land, high)) in enumerate(f.walls):
        if side >= top - 0.4:
            continue
        wall = lambda m, y, z, uv, col, a=a, b=b: m.quad((b[0], y, b[1]), (a[0], y, a[1]), (a[0], z, a[1]), (b[0], z, b[1]), col, uv)
        foot = land - (0.6 if near else 2.5)
        if side > high + 2 or w < 1.6 or height < 3.2:
            wall(plain, max(foot, side - 1), top, ((0, 0),) * 4, tint * 0.93)
            continue
        bays = max(1, round(w / 3.0))
        u0, u1 = shift, shift + bays / 4
        low = lowest(f, high)
        if low > top - 1.5:
            wall(plain, foot, top, ((0, 0),) * 4, tint * 0.93)
            continue
        if shop:
            # Cada escaparate arranca del suelo que tiene delante; lo que falta hasta la primera
            # planta es pared lisa.
            for k, (p, q, sill, _, sign) in enumerate(sills(f, a, b, w, low)):
                u = shift + k / 4
                front = lambda m, y, z, uv, col, a=p, b=q: m.quad((b[0], y, b[1]), (a[0], y, a[1]), (a[0], z, a[1]), (b[0], z, b[1]), col, uv)
                if room and (room.wall, room.bay) == (number, k):
                    room.cut_door(scene.mesh(cell, "bajos" + tail), u)
                else:
                    front(scene.mesh(cell, "bajos" + tail), sill, sign, ((u, 1), (u + 0.25, 1), (u + 0.25, 0), (u, 0)), (1, 1, 1))
                if sign < low:
                    front(plain, sign, low, ((0, 0),) * 4, tint * 0.93)
                front(plain, foot, sill, ((0, 0),) * 4, (0.45, 0.44, 0.42))
        else:
            wall(plain, foot, low, ((0, 0),) * 4, (0.45, 0.44, 0.42))
        floors = max(1, round((top - low) / FLOOR))
        wall(walls, low, top, ((u0, 1), (u1, 1), (u1, 1 - floors / 4), (u0, 1 - floors / 4)), tint)
        if h.glazed and detail and w > 4.6 and floors > 1:
            # Miradores: galerías blancas de cristal, de la primera planta a la última.
            step = (top - low) / floors
            count = max(1, int((w - 1.0) // 5.2))
            for k in range(count):
                c = a + (b - a) * (k + 0.5) / count
                e = (b - a) / w * 1.5
                p, q = c - e, c + e
                po, qo = p + n * 0.95, q + n * 0.95
                lo, hi = low + 0.12, low + step * (floors - 1) - 0.1 if floors > 2 else top - 0.5
                rows = (hi - lo) / step
                g = scene.mesh(cell, "mirador" + tail)
                for s, t, u in ((po, qo, 1.0), (p, po, 0.31), (qo, q, 0.31)):
                    g.quad((t[0], lo, t[1]), (s[0], lo, s[1]), (s[0], hi, s[1]), (t[0], hi, t[1]), (1, 1, 1), ((0, 1), (u, 1), (u, 1 - rows), (0, 1 - rows)))
                lid = shapely.geometry.polygon.orient(Polygon([p, po, qo, q]), 1.0).buffer(0.08, join_style="mitre")
                cap(plain, lid, hi, (0.93, 0.93, 0.92))
                cap(plain, lid, lo, (0.80, 0.80, 0.79), up=False)
    eave = poly
    if near:
        # Cornisa.
        eave = shapely.geometry.polygon.orient(poly.buffer(0.38, join_style="mitre", mitre_limit=2.0), 1.0)
        eave = max(parts(eave), key=lambda g: g.area)
        ex = np.asarray(eave.exterior.coords)
        for a, b in zip(ex, ex[1:]):
            plain.quad((b[0], top - 0.32, b[1]), (a[0], top - 0.32, a[1]), (a[0], top, a[1]), (b[0], top, b[1]), (0.90, 0.89, 0.86))
        cap(plain, eave.difference(poly), top - 0.32, (0.72, 0.71, 0.69), up=False)
    rise = (h.ridge - h.top) if h.ridge else 0.0
    if rise > 0.4:
        # Tejado a cuatro aguas: el alero sube hasta un contorno metido hacia dentro.
        inset = min(rise / 0.42, 0.93 * shapely.maximum_inscribed_circle(eave).length)
        inner = eave.buffer(-inset, join_style="mitre")
        rise = min(rise, inset * 0.6)
        edge = shapely.boundary(eave)
        slope = lambda v: top + rise * np.clip(shapely.distance(edge, shapely.points(v)) / inset, 0, 1)
        warm = np.array((1.0, 0.94, 0.90)) * r.uniform(0.85, 1.05)
        roof = scene.mesh(cell, "teja" + tail)
        for q in parts(eave.difference(inner)):
            cap(roof, q, slope, warm, tile=3.6)
        for q in parts(inner):
            cap(roof, q, top + rise, warm, tile=3.6)
    else:
        grey = np.array([(0.55, 0.53, 0.50), (0.62, 0.42, 0.34), (0.46, 0.47, 0.48)][r.integers(3)])
        cap(scene.mesh(cell, "cubierta"), eave, top, grey)
        if detail and poly.area > 160:
            c = poly.representative_point()
            plain.box((c.x, top + 1.3, c.y), (3.6, 2.6, 3.0), tint * 0.9, yaw=math.atan2(-d[0][1], d[0][0]))


# ------------------------------------------------------- calles con tráfico
def plan(zone):
    return tomllib.loads((HERE / f"trazado/d{zone[0]}_{zone[1]}.toml").read_text())


# El Paseo de Pereda al este de la glorieta: media anchura entre bordillos, y la mediana con su principio
# más ancho, donde aún no hay aparcamiento. Metros a lo largo del eje y a su derecha.
DUAL, DUAL_HALF, DUAL_END = "Paseo de Pereda este", 16.9, 55.0
MEDIAN = [(20, -6.0), (41, -6.0), (43.5, -3.7), (83.4, -3.7), (83.4, 3.7), (42.5, 3.7), (40, 6.5), (20, 6.5)]
# Sus árboles, uno por copa de la ortofoto: los de OpenStreetMap no llenan la hilera.
ROW = [(687.5, 87.8), (695, 87.2), (702.5, 87.6), (709, 87.4), (716.5, 86.5), (724, 85.6), (731.5, 84.6), (739, 83.6)]


def dual(t):
    """Eje del Paseo hasta más allá del distrito y contorno de su mediana, si va por aquí."""
    s = next((s for s in t["street"] if s["name"] == DUAL), None)
    if s is None:
        return None, Polygon()
    a, b = (np.array(next(n["at"] for n in t["node"] if n["id"] == s["through"][k])) for k in (0, -1))
    d = (b - a) / math.dist(a, b)
    n = np.array([-d[1], d[0]])
    median = Polygon([a + d * x + n * y for x, y in MEDIAN]).difference(Point(a).buffer(22.8, quad_segs=16))
    return LineString([a, b + d * DUAL_END]), median.buffer(-1.2).buffer(1.2, quad_segs=6)


def half_of(t, s):
    """Media anchura de la calzada de una calle con varios carriles."""
    return t["avenue"]["half_width"] if s["name"] == t["avenue"]["street"] else DUAL_HALF


def carriageway():
    """Calzada: las calles con coches, las demás calles del mapa y las esquinas redondeadas."""
    shapes, corners, islets = [ramps(WALL)], [], []
    for z in ZONES:
        t = plan(z)
        # Glorietas: calzada de 22 m de radio y una isleta de 11,8 en medio, medidas en la ortofoto.
        for n in t["node"]:
            if "roundabout" in n:
                shapes.append(Point(n["at"]).buffer(22.0, quad_segs=16))
                islets.append(Point(n["at"]).buffer(11.8, quad_segs=16))
        axis, median = dual(t)
        islets.append(median)
        corners += [Point(n["at"]).buffer(27) for n in t["node"] if sum(n["id"] in s["through"] for s in t["street"]) > 1]
        at = {n["id"]: n["at"] for n in t["node"]}
        wide = t["avenue"]["street"]
        for s in t["street"]:
            line = LineString([at[i] for i in s["through"]])
            if s["name"] == wide:
                line = LineString(t["avenue"]["axis"])
                shapes.append(line.buffer(t["avenue"]["half_width"], cap_style="flat", join_style="mitre"))
            elif s["name"] == DUAL:
                shapes.append(axis.buffer(DUAL_HALF, cap_style="flat"))
            elif s.get("below"):
                # Solo del final de la rampa a la glorieta o a la calle siguiente.
                shapes += [LineString([at[s["through"][i]], at[s["through"][j]]]).intersection(Point(at[s["through"][i]]).buffer(12)).buffer(s["lanes"][-1] + 2.9, cap_style="flat") for i, j in ((0, 1), (-1, -2))]
                for i, j in ((0, 1), (-1, -2)):
                    # Y por delante, hasta dentro de la glorieta.
                    if any(n["id"] == s["through"][i] and "arm_of" in n for n in t["node"]):
                        (x0, y0), (x1, y1) = at[s["through"][i]], at[s["through"][j]]
                        k = 11.0 / math.hypot(x1 - x0, y1 - y0)
                        shapes.append(LineString([(x0, y0), (x0 - (x1 - x0) * k, y0 - (y1 - y0) * k)]).buffer(s["lanes"][-1] + 2.9, cap_style="flat"))
            elif len(s["lanes"]) > 1:
                # Sigue hasta la valla: en la realidad no acaba ahí.
                shapes += [line.buffer(s["lanes"][-1] + 2.9, cap_style="round"), LineString([line.coords[-1], CORRIDOR_END]).buffer(s["lanes"][-1] + 2.9, cap_style="square")]
            else:
                shapes.append(line.buffer(3.2, cap_style="round"))
                # La boca de la calle en la avenida, más ancha.
                for o in (o for o in t["street"] if o["name"] in (wide, DUAL)):
                    for i in set(s["through"]) & set(o["through"]):
                        shapes.append(line.intersection(Point(at[i]).buffer(10.5 + half_of(t, o))).buffer(6.0 if o["name"] == wide else 3.2, cap_style="flat"))
    solid = unary_union([h.poly for h in near_houses]).buffer(0.8)
    for f in layer("roads"):
        p = f["properties"]
        if p["class"] == "street":
            line = LineString([world(c) for c in f["geometry"]["coordinates"]])
            if line.intersects(PLAY):
                shapes.append(line.buffer(max(p["width_m"] / 2, 3.0), cap_style="round").difference(solid))
    shapes = unary_union(shapes)
    # Esquinas redondeadas, y más abiertas donde giran los coches.
    wide = shapes.buffer(9.0, quad_segs=6).buffer(-9.0, quad_segs=6).intersection(unary_union(corners))
    road = shapes.buffer(5.0, quad_segs=5).buffer(-5.0, quad_segs=5).union(wide).difference(solid)
    road = road.buffer(-0.4).buffer(0.4).difference(unary_union(islets))
    return road.intersection(PLAY.buffer(3))


near_houses = [h for h in HOUSES if h.poly.intersects(PLAY) and h.poly.intersection(PLAY).area > 6]
ROAD = carriageway()


def rows(points, digits=2):
    return ", ".join(f"[{x:.{digits}f}, {z:.{digits}f}]" for x, z in points)


def ring_of(poly):
    return list(poly.exterior.coords)[:-1]


def write_streets():
    walks = {}
    for z in ZONES:
        x0, _, x1, _ = RECTS[z].bounds
        area = PLAY.intersection(box(x0, -9, x1, 999))
        walk = area.difference(ROAD).simplify(0.04)
        blocks = [p for p in parts(walk) if p.area > 3]
        text = (HERE / f"trazado/d{z[0]}_{z[1]}.toml").read_text()
        text += "\n# --- Lo que sigue lo escribe tools/ciudades/santander/genera.py\n"
        text = text.replace("taxi = ", f"ground = [{', '.join('[' + rows(ring_of(p)) + ']' for p in parts(area))}]\n\ntaxi = ", 1)
        for i, p in enumerate(sorted(blocks, key=lambda p: -p.area)):
            if p.interiors:
                print(f"d{z}: la manzana {i} tiene {len(p.interiors)} huecos que se tapan")
            corners = ", ".join(f"[{x:.2f}, {y:.2f}, 0.0, 0.0]" for x, y in ring_of(p))
            text += f'\n[[block]]\nname = "Manzana {i + 1}"\ncorners = [{corners}]\n'
        walks[z] = unary_union([Polygon(p.exterior) for p in blocks])
        (OUT / f"streets/d{z[0]}_{z[1]}.toml").write_text(text)
    return walks


# -------------------------------------------------------------- monumentos
def flat_shape(path, lo=0.25, hi=2.3):
    """Planta de lo que hay en un modelo entre dos alturas: con eso se choca."""
    import struct
    b = path.read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    g, blob = json.loads(b[20:20 + n]), b[28 + n:]

    def read(k):
        a = g["accessors"][k]
        v = g["bufferViews"][a["bufferView"]]
        kind = {5126: "<f4", 5125: "<u4", 5123: "<u2", 5121: "u1"}[a["componentType"]]
        size = {"VEC3": 3, "SCALAR": 1}[a["type"]]
        at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        step = v.get("byteStride") or np.dtype(kind).itemsize * size
        raw = np.frombuffer(blob, "u1", step * (a["count"] - 1) + np.dtype(kind).itemsize * size, at)
        if step == np.dtype(kind).itemsize * size:
            return raw.view(kind).reshape(-1, size)
        return np.stack([raw[i * step:i * step + 4 * size].view(kind) for i in range(a["count"])])

    found = []
    for m in g["meshes"]:
        for p in m["primitives"]:
            v = read(p["attributes"]["POSITION"]).astype(float)
            t = read(p["indices"]).reshape(-1, 3) if "indices" in p else np.arange(len(v)).reshape(-1, 3)
            for tri in v[t]:
                if tri[:, 1].max() < lo or tri[:, 1].min() > hi:
                    continue
                # El triángulo, recortado a esas alturas.
                pts = []
                for a, b_ in zip(tri, np.roll(tri, -1, 0)):
                    if lo <= a[1] <= hi:
                        pts.append(a[[0, 2]])
                    for y in (lo, hi):
                        if (a[1] - y) * (b_[1] - y) < 0:
                            pts.append((a + (b_ - a) * (y - a[1]) / (b_[1] - a[1]))[[0, 2]])
                if len(pts) > 1:
                    found.append(shapely.convex_hull(shapely.multipoints(pts)))
    return unary_union([f.buffer(0.2) for f in found])


def wall_boxes(shape, tall, thick=0.5, least=0.35, coarse=0.25):
    """Cajas finas y giradas por dentro del contorno, simplificado hasta `coarse` metros."""
    out = []
    for p in parts(shape):
        if p.area < 0.15:
            continue
        rect = p.minimum_rotated_rectangle
        rings = [p.exterior, *[r for r in p.interiors if Polygon(r).area > 6]]
        if rect.area > 0 and p.area / rect.area > 0.8 and min(p.bounds[2] - p.bounds[0], p.bounds[3] - p.bounds[1]) < 2.5 and len(rings) == 1:
            c = np.asarray(rect.exterior.coords)
            u, v = c[1] - c[0], c[2] - c[1]
            m = c[:4].mean(0)
            out.append((m[0], m[1], np.hypot(*u), np.hypot(*v), tall, math.degrees(math.atan2(-u[1], u[0]))))
            continue
        body = shapely.prepared.prep(p)
        for ring in rings:
            q = np.asarray(ring.simplify(coarse).coords)
            for a, b in zip(q, q[1:]):
                w = math.dist(a, b)
                if w < least:
                    continue
                d = (b - a) / w
                n = np.array([-d[1], d[0]])
                m = (a + b) / 2
                if not body.contains(Point(m + n * 0.08)):
                    n = -n
                m = m + n * thick / 2
                out.append((m[0], m[1], w, thick, tall, math.degrees(math.atan2(-d[1], d[0]))))
    return out


def solid_text(boxes, grounded, sunk=1.0):
    """`grounded`: cada caja arranca del suelo que tiene debajo, y no `sunk` metros bajo el pie del modelo."""
    out = []
    for x, z, w, t, h, yaw in boxes:
        lo, hi = -sunk, 0.0
        if grounded:
            c, s = math.cos(math.radians(yaw)) * w / 2, -math.sin(math.radians(yaw)) * w / 2
            lo, hi = under((x - c, z - s), (x + c, z + s))
            lo -= 1.0
        out.append(f"    {{ center = [{x:.2f}, {(lo + hi + h) / 2:.2f}, {z:.2f}], size = [{w:.2f}, {hi + h - lo:.2f}, {t:.2f}], yaw_deg = {yaw:.1f} }},")
    return "\n".join(out)


def model(file, solid=(), at=(0.0, 0.0), y=0.0, yaw=0.0, more="", sunk=1.0):
    """Un modelo con su altura de verdad: `y` cuenta desde la cota 0, no desde el suelo."""
    text = f'\n[[group.pieces]]\nkind = "model"\nfile = "{file}"\nat = [{at[0]:.2f}, {at[1]:.2f}]\nabsolute = true\n'
    text += f"y = {y:.2f}\n" if abs(y) > 0.004 else ""
    text += f"yaw_deg = {yaw:.2f}\n" if yaw else ""
    text += more
    if solid:
        text += f"solid = [\n{solid_text(solid, at == (0.0, 0.0), sunk)}\n]\n"
    return text


# ------------------------------------------------------------------ cuestas
# Rótulos de marcas de verdad que traen los modelos: por material, enteros (`None`) o los de una caja.
# Las cajas de `gran_hotel_sardinero` y `estacion_ferrocarril` corresponden a sus modelos sin `_hi` (fondo).
BRANDS = {
    "banco_santander": {"Iron_Balcones": ((-7.0, 18.7, 11.0), (1.8, 19.6, 11.05))},
    "pctcan_bisalia": {"EMISSIVE_sign_ntt": None, "NTT_Azul_Canto": None},
    "estacion_ferrocarril": {"Paint_Adif": None},
    "gran_hotel_sardinero": {"Wall_Cal": ((10.2, 18.1, -17.2), (10.3, 19.4, 17.8))},
}


def footprints():
    """Planta de cada monumento del centro: en su modelo y en el mapa."""
    out = {}
    for f in layer("landmarks"):
        p = f["properties"]
        x, z = world(f["geometry"]["coordinates"])
        if PLAY.buffer(8).contains(Point(x, z)):
            # El pie de la Catedral está a distinta altura por cada lado: cuentan los dos pisos de abajo.
            shape = flat_shape(SRC / p["model"], -4.5 if p["id"] == CATHEDRAL else 0.25)
            a = math.radians(p["rotation_y_deg"])
            turn = [math.cos(a), math.sin(a), -math.sin(a), math.cos(a), x, z]
            out[p["id"]] = shape, shapely.affinity.affine_transform(shape, turn)
    return out


def slopes():
    """El suelo por el que se anda y se conduce, con las cuestas de verdad (relieve.py)."""
    area = box(*SLOPES).buffer(30)
    streets = []
    for z in ZONES:
        t = plan(z)
        at = {n["id"]: n["at"] for n in t["node"]}
        for s in t["street"]:
            if s.get("below"):
                continue
            axis = t["avenue"]["axis"] if s["name"] == t["avenue"]["street"] else [at[i] for i in s["through"]]
            streets.append((dual(t)[0] if s["name"] == DUAL else LineString(axis), half_of(t, s) + 4 if s["name"] in (t["avenue"]["street"], DUAL) else 7.0, STEEPEST))
    for f in layer("roads"):
        p = f["properties"]
        line = LineString([world(c) for c in f["geometry"]["coordinates"]])
        if p["class"] in ("avenue", "street", "lane") and line.intersects(area):
            streets.append((line, p["width_m"] / 2 + 2.0, None))
    # El llano de alrededor de cada monumento se para en la calzada: si no, la calle que acaba al pie
    # de la Catedral subiría de golpe a su altura.
    lanes = unary_union([line.buffer(half, cap_style="flat") for line, half, _ in streets])
    pads = []
    for f in layer("landmarks"):
        p = f["properties"]
        if p["id"] in FOOTPRINTS and p["id"] != CATHEDRAL:
            plan_ = FOOTPRINTS[p["id"]][1]
            pads.append((plan_.buffer(2.5).difference(lanes).union(plan_), p["base_alt_m"] - ALT0, 60.0))
    # Donde acaban las rampas del paso inferior, el suelo está a su altura.
    for u in UNDER:
        for (x, z, y), (x1, z1, _) in ((u["axis"][0], u["axis"][1]), (u["axis"][-1], u["axis"][-2])):
            w = math.dist((x, z), (x1, z1))
            d = np.array([x - x1, z - z1]) / w
            end = LineString([np.array([x, z]) - d * 9, np.array([x, z]) + d * 5]).buffer(u["half_width"] + 2, cap_style="flat")
            pads.append((end, y, 200.0))
    pads.append((catedral.AREA, SITE.level, None))
    return level(raw, SLOPES, CELL, streets, pads, LAND)


CATHEDRAL = "catedral_santander"
FOOTPRINTS = footprints()
SITE = catedral.Site(FOOTPRINTS[CATHEDRAL][1], unary_union([h.poly for h in near_houses if h.poly.intersects(catedral.AREA)] + [FOOTPRINTS["edificio_correos"][1].convex_hull]), CELL)
GROUND = slopes()


# ------------------------------------------------------------------- fondo
def terrain():
    s = Scene(MATERIALS)
    outside = LAND.difference(GROUND.rect).buffer(0)
    shapely.prepare(outside)
    h, w = CITY.a.shape
    # Cuánta ciudad hay alrededor de cada punto: asfalto y patios, o prado.
    town = np.zeros((h, w))
    for b in HOUSES:
        c = b.poly.centroid
        i, j = round((c.y - CITY.z0) / CITY.sz), round((c.x - CITY.x0) / CITY.sx)
        if 0 <= i < h and 0 <= j < w:
            town[i, j] += min(b.poly.area, 900)
    town = np.clip(ndimage.gaussian_filter(town, 2.2) / (CITY.sx * CITY.sz) * 4.5, 0, 1)
    rough = ndimage.gaussian_filter(R.normal(0, 1, (h, w)), 1.5) * 0.35

    def paint(x, z):
        i, j = (np.asarray(z) - CITY.z0) / CITY.sz, (np.asarray(x) - CITY.x0) / CITY.sx
        t = ndimage.map_coordinates(town, [i, j], order=1, mode="nearest")[:, None]
        n = ndimage.map_coordinates(rough, [i, j], order=1, mode="nearest")[:, None]
        alt = CITY.at(x, z)[:, None]
        green = np.array([0.33, 0.43, 0.20]) * (1 + n)
        sand = np.array([0.80, 0.72, 0.55])
        green = np.where(alt < 2.2, sand, green)
        return green * (1 - t) + np.array([0.50, 0.49, 0.46]) * t

    def slope(x, z, e=9.0):
        n = np.column_stack([ground(x - e, z) - ground(x + e, z), np.full(len(x), 2 * e), ground(x, z - e) - ground(x, z + e)])
        return n / np.linalg.norm(n, axis=1, keepdims=True)

    def grid(x, z, cell):
        """Cuadros de lados `x[1]-x[0]`, `z[1]-z[0]`: enteros donde caben y recortados en la orilla."""
        dx, dz = x[1] - x[0], z[1] - z[0]
        gx, gz = np.meshgrid(x[:-1], z[:-1])
        boxes = shapely.box(gx, gz, gx + dx, gz + dz)
        whole = shapely.contains_properly(outside, boxes)
        cut = shapely.intersects(outside, boxes) & ~whole
        for i, j in zip(*np.nonzero(whole | cut)):
            key = cell(gx[i, j], gz[i, j])
            if whole[i, j]:
                cells.setdefault(key, []).append((gx[i, j], gz[i, j], dx, dz))
            else:
                for p in parts(boxes[i, j].intersection(outside)):
                    if p.area > 0.2:
                        v, t = triangulate(p)
                        if len(t):
                            flat.setdefault(key, []).append((v, t))

    cells, flat = {}, {}
    key = lambda x, z: f"t{int(x // 512)}_{int(z // 512)}"
    xs, zs = CITY.x0 + np.arange(w) * CITY.sx, CITY.z0 + np.arange(h) * CITY.sz
    # Cerca de la parte que se anda, cuadros tres veces más pequeños.
    bx0, bz0, bx1, bz1 = PLAY.buffer(150).bounds
    j0, j1, i0, i1 = np.searchsorted(xs, bx0) - 1, np.searchsorted(xs, bx1), np.searchsorted(zs, bz0) - 1, np.searchsorted(zs, bz1)
    for a, b, c, d in ((0, i0, 0, w - 1), (i1, h - 1, 0, w - 1), (i0, i1, 0, j0), (i0, i1, j1, w - 1)):
        grid(xs[c:d + 1], zs[a:b + 1], key)
    fine = lambda v, n: np.linspace(v[0], v[-1], n * (len(v) - 1) + 1)
    grid(fine(xs[j0:j1 + 1], 3), fine(zs[i0:i1 + 1], 3), key)
    # Pegado a ella, los mismos triángulos que pisa el juego: así no hay escalón en el borde.
    around = LAND.intersection(GROUND.rect).difference(PLAY).buffer(0)
    shapely.prepare(around)
    gx, gz = (g.ravel() for g in np.meshgrid(np.arange(SLOPES[0], SLOPES[2], CELL), np.arange(SLOPES[1], SLOPES[3], CELL)))
    for corners in TRIANGLES:
        tri = np.stack([np.column_stack([gx + a * CELL, gz + b * CELL]) for a, b in corners], 1)
        shape = shapely.polygons(tri)
        whole = shapely.contains_properly(around, shape)
        cut = shapely.intersects(around, shape) & ~whole
        tile = tri[:, 0] // 512
        for at in np.unique(tile[whole], axis=0):
            mine = tri[whole & (tile == at).all(1)]
            flat.setdefault(key(*(at * 512)), []).append((mine.reshape(-1, 2), np.arange(3 * len(mine)).reshape(-1, 3)))
        for t, g in zip(tri[cut], shapely.intersection(shape[cut], around)):
            for p in parts(g):
                if p.area > 1e-3:
                    v, i = triangulate(p)
                    if len(i):
                        flat.setdefault(key(*t[0]), []).append((v, i))
    for k in cells.keys() | flat.keys():
        m = s.mesh(k, "suelo")
        if k in cells:
            q = np.array(cells[k])
            x = np.stack([q[:, 0], q[:, 0] + q[:, 2], q[:, 0] + q[:, 2], q[:, 0]], 1).ravel()
            z = np.stack([q[:, 1], q[:, 1], q[:, 1] + q[:, 3], q[:, 1] + q[:, 3]], 1).ravel()
            # Vértices compartidos: mucho menos que cargar.
            u, inv = np.unique(np.round(np.column_stack([x, z]), 2), axis=0, return_inverse=True)
            f = inv.reshape(-1, 4)
            x, z = u[:, 0], u[:, 1]
            m.add(np.column_stack([x, ground(x, z), z]), slope(x, z), (0, 0), paint(x, z), np.concatenate([f[:, [0, 3, 2]], f[:, [0, 2, 1]]]))
        for v, t in flat.get(k, []):
            x, z = v[:, 0], v[:, 1]
            y = ground(x, z)
            a, b, c = v[t[:, 0]], v[t[:, 1]], v[t[:, 2]]
            down = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]) > 0
            t = np.where(down[:, None], t[:, [0, 2, 1]], t)
            m.add(np.column_stack([x, y, z]), slope(x, z), (0, 0), paint(x, z), t)
    # Muelles y acantilados: la tierra baja a plomo hasta el fondo.
    quays = shapely.STRtree([LineString(p) for k, p in COAST if k == "quay"])
    for poly in parts(LAND):
        for ring in (poly.exterior, *poly.interiors):
            q = np.asarray(ring.simplify(0.1).segmentize(CELL if ring.intersects(GROUND.rect) else 14).coords)
            q = q if ring.is_ccw else q[::-1]
            if ring is not poly.exterior:
                q = q[::-1]
            y = ground(q[:, 0], q[:, 1])
            stone = shapely.distance(shapely.points((q[1:] + q[:-1]) / 2), shapely.union_all(quays.geometries)) < 4
            for a, b, ya, yb, st in zip(q, q[1:], y, y[1:], stone):
                if min(a[0], b[0]) < CITY.x0 + 1 or max(a[1], b[1]) > CITY.box()[3] - 1:
                    continue
                col = (0.62, 0.59, 0.53) if st else (0.40, 0.35, 0.28)
                s.mesh(key(*a), "suelo").quad((b[0], -8, b[1]), (a[0], -8, a[1]), (a[0], ya, a[1]), (b[0], yb, b[1]), col)
    # Falda bajo el borde de la parte jugable y donde cambia el tamaño de los cuadros, para que no se
    # vea una rendija.
    for line, step, lift in ((PLAY.exterior, 1.0, -0.01), *((g, CELL, -0.01) for g in lines_of(GROUND.rect.exterior.intersection(LAND)))):
        q = np.asarray(line.segmentize(step).coords)
        y = ground(q[:, 0], q[:, 1]) + lift
        for a, b, ya, yb in zip(q, q[1:], y, y[1:]):
            for (c, yc), (d, yd) in (((a, ya), (b, yb)), ((b, yb), (a, ya))):
                s.mesh("falda", "suelo").quad((d[0], yd - 1.5, d[1]), (c[0], yc - 1.5, c[1]), (c[0], yc, c[1]), (d[0], yd, d[1]), (0.5, 0.49, 0.46))
    # Más allá, el relieve grueso: la otra orilla de la bahía y Peña Cabarga.
    h, w = FAR.a.shape
    x, z = FAR.x0 + np.arange(w) * FAR.sx, FAR.z0 + np.arange(h) * FAR.sz
    gx, gz = np.meshgrid(x, z)
    alt = np.where(FAR.a <= 0.3, -9.0, FAR.a - ALT0)
    ny, nx = np.gradient(np.where(FAR.a <= 0.3, 0.0, FAR.a), FAR.sz, FAR.sx)
    nor = np.stack([-nx, np.ones_like(nx), -ny], 2)
    nor /= np.linalg.norm(nor, axis=2, keepdims=True)
    cx0, cz0, cx1, cz1 = CITY.box()
    # Bajo el relieve fino se hunde, para que no asome.
    under = (gx > cx0 + 130) & (gx < cx1 - 130) & (gz > cz0 + 130) & (gz < cz1 - 130)
    alt = np.where(under, np.minimum(alt - 60, -9), alt)
    col = np.array([0.31, 0.40, 0.21]) * (1 + ndimage.gaussian_filter(R.normal(0, 1, (h, w)), 1.2)[..., None] * 0.4)
    for a in range(0, h - 1, 28):
        for b in range(0, w - 1, 28):
            sl = np.s_[a:min(a + 29, h), b:min(b + 29, w)]
            y = alt[sl]
            if y.max() < -8:
                continue
            n, k = y.shape
            f = np.arange(n * k).reshape(n, k)
            c = np.stack([f[:-1, :-1], f[1:, :-1], f[1:, 1:], f[:-1, 1:]], -1).reshape(-1, 4)
            c = c[y.ravel()[c].max(1) > -8]
            s.mesh(f"h{a}_{b}", "suelo").add(np.column_stack([gx[sl].ravel(), y.ravel(), gz[sl].ravel()]), nor[sl].reshape(-1, 3), (0, 0), col[sl].reshape(-1, 3), np.concatenate([c[:, [0, 1, 2]], c[:, [0, 2, 3]]]))
    # Calles pintadas sobre las cuestas.
    for f in layer("roads"):
        p = f["properties"]
        line = LineString([world(c) for c in f["geometry"]["coordinates"]])
        reach = {"avenue": 3500, "street": 2200, "lane": 700, "pedestrian": 700, "promenade": 1500, "rail": 1500}.get(p["class"], 0)
        if line.distance(PLAY) > reach or reach == 0:
            continue
        col = {"pedestrian": (0.60, 0.58, 0.54), "promenade": (0.62, 0.60, 0.55), "rail": (0.36, 0.33, 0.30)}.get(p["class"], (0.21, 0.21, 0.22))
        for part in lines_of(line.difference(PLAY).intersection(LAND)):
            q = np.asarray(part.segmentize(3 if part.intersects(GROUND.rect) else 10).coords)
            if len(q) < 2 or part.length < 1:
                continue
            t = np.gradient(q, axis=0)
            t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-9)
            o = np.column_stack([-t[:, 1], t[:, 0]]) * p["width_m"] / 2
            l, r_ = q - o, q + o
            y = np.maximum.reduce([ground(v[:, 0], v[:, 1]) for v in (l, q, r_)]) + 0.22
            n = len(q)
            pos = np.concatenate([np.column_stack([l[:, 0], y, l[:, 1]]), np.column_stack([r_[:, 0], y, r_[:, 1]])])
            i = np.arange(n - 1)
            s.mesh(key(*q[0]), "cubierta").add(pos, (0, 1, 0), (0, 0), col, np.concatenate([np.column_stack([i, i + n, i + n + 1]), np.column_stack([i, i + n + 1, i + 1])]))
    s.write(OUT / "models/terreno.glb")


def far_trees(near):
    s = Scene(MATERIALS)
    t = (1 + 5 ** 0.5) / 2
    ico = np.array([(-1, t, 0), (1, t, 0), (-1, -t, 0), (1, -t, 0), (0, -1, t), (0, 1, t), (0, -1, -t), (0, 1, -t), (t, 0, -1), (t, 0, 1), (-t, 0, -1), (-t, 0, 1)]) / math.hypot(1, t)
    faces = np.array([(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)])
    shapes = {"broadleaf": (7.5, 2.9, 2.6, (0.25, 0.36, 0.14)), "pine": (9.0, 2.5, 3.2, (0.15, 0.25, 0.13)), "palm": (7.0, 1.9, 0.8, (0.30, 0.38, 0.17)), "bush": (1.0, 1.0, 0.9, (0.24, 0.34, 0.15))}
    for f in layer("trees"):
        x, z = world(f["geometry"]["coordinates"])
        if near.contains(Point(x, z)) or not LAND.contains(Point(x, z)):
            continue
        p = f["properties"]
        tall, r, ry, col = shapes[p["type"]]
        k = p["scale"] * R.uniform(0.85, 1.15)
        y = float(ground(x, z))
        cell = f"a{int(x // 384)}_{int(z // 384)}"
        v = ico * R.uniform(0.82, 1.18, (12, 1)) * np.array([r, ry, r]) * k + [x, y + (tall - ry * 0.6) * k, z]
        shade = np.clip(0.72 + 0.4 * ico[:, 1:2], 0.45, 1.1)
        s.mesh(cell, "hoja").add(v, ico, (0, 0), np.array(col) * shade * R.uniform(0.85, 1.2), faces)
        if p["type"] != "bush":
            m, hh = s.mesh(cell, "hoja"), (tall - ry) * k
            c = [(x + 0.22 * a, z + 0.22 * b) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            for a, b in zip(c, c[1:] + c[:1]):
                m.quad((b[0], y - 0.4, b[1]), (a[0], y - 0.4, a[1]), (a[0], y + hh, a[1]), (b[0], y + hh, b[1]), (0.33, 0.27, 0.20))
    s.write(OUT / "models/arboles_lejos.glb")


# ---------------------------------------------------------------- el centro
GARDEN = Polygon([(352, 132), (500, 114), (590, 105), (630, 110), (578, 160), (560, 200), (480, 228), (478, 268), (440, 280), (420, 240), (352, 250)])


def main():
    for d in ("models/monumentos", "models/tex", "streets", "scenery"):
        (OUT / d).mkdir(parents=True, exist_ok=True)
    write_all(OUT / "models/tex")
    for name in ("teja_[an][lo][br]", "suelo_parque_[an][lo][br]", "piedra_", "tablas_", "hidraulica_"):
        for f in (HERE.parents[2] / "assets/materials/propios").glob(f"{name}*.ktx2"):
            borrow(f, OUT / "models/tex" / f.name)
    walks = write_streets()
    walk = unary_union(list(walks.values()))
    zone_of = lambda x: min(max(int(x // 256), 0), 2)
    GROUND.write(OUT / "relief.toml", "# Altura del suelo de Santander (docs/CIUDADES.md, apartado 3). Escrito por\n# tools/ciudades/santander/genera.py a partir del MDT05 (CC-BY 4.0 scne.es): no se edita a mano.\n\n")
    text = {z: "# Escrito por tools/ciudades/santander/genera.py: no se edita a mano.\n# Datos de OpenStreetMap (ODbL): véase LEEME.md.\n" for z in ZONES}
    group = lambda name: f'\n[[group]]\nname = "{name}"\n'

    # Casas del centro, una carpeta de trozos por distrito.
    inside = {id(h) for h in near_houses}
    mass = unary_union([h.poly for h in near_houses]).buffer(0.4, join_style="mitre").buffer(-0.4, join_style="mitre")
    # En las que se puede, se entra.
    front_of = walk.difference(unary_union([ROAD, mass, *(on_map for _, on_map in FOOTPRINTS.values())])).intersection(PLAY.buffer(-0.5))
    shapely.prepare(front_of)
    rooms = {i: room for i, h in enumerate(HOUSES) if id(h) in inside and h.poly.area > 60 and PLAY.contains(h.poly.centroid) and (room := open_house(i, front_of))}
    # Las paredes de la sala las pone ella; aquí se quita también el medio metro de alrededor, que es lo
    # que tienen de grueso las demás.
    hollow = mass.difference(unary_union([q.plot(q.s0 - 0.5, q.s1 + 0.5, -0.3, q.deep + 0.5) for q in rooms.values()]))
    (OUT / "rooms.toml").write_text("# Casas en las que se entra (docs/CIUDADES.md, apartado 3). Escrito por\n# tools/ciudades/santander/genera.py: no se edita a mano. Lo de dentro es inventado.\n" + "".join(q.toml(interiores.KINDS[i % 4]) for i, q in rooms.items()))
    for z in ZONES:
        s = Scene(MATERIALS)
        mine = [i for i, h in enumerate(HOUSES) if id(h) in inside and zone_of(h.poly.centroid.x) == z[0]]
        for i in mine:
            c = HOUSES[i].poly.centroid
            cell = f"c{int(c.x // 86)}_{int(c.y // 86)}"
            build(s, i, cell, True, HOUSES[i].poly.area > 60, rooms.get(i))
            if i in rooms:
                rooms[i].shell(s.mesh(cell, "liso"), triangulate, np.random.default_rng(i + 7))
        s.write(OUT / f"models/casas_d{z[0]}.glb")
        solid = wall_boxes(unary_union([p for p in parts(hollow) if zone_of(p.centroid.x) == z[0]]), 14.0, coarse=0.05)
        text[z] += group("Casas") + model(f"casas_d{z[0]}.glb", solid)
        s, walls = Scene(MATERIALS), []
        for i in mine:
            if i in rooms:
                q = rooms[i]
                walls += q.solids(under(q.at(q.s0, q.deep), q.at(q.s1, q.deep))[0] - 1.5, float(ground(*q.at(q.mid, 0))) + 14.0) + q.furnish(s, triangulate, np.random.default_rng(i + 11))
        if walls:
            s.write(OUT / f"models/interiores_d{z[0]}.glb")
            lines = "".join(f"    {{ center = [{c[0]:.3f}, {c[1]:.3f}, {c[2]:.3f}], size = [{w[0]:.3f}, {w[1]:.3f}, {w[2]:.3f}], yaw_deg = {a:.2f}{f', tilt_deg = {k:.2f}' if k else ''} }},\n" for c, w, a, k in walls)
            text[z] += group("Interiores") + model(f"interiores_d{z[0]}.glb", more="hide_beyond = 40.0\n") + f"solid = [\n{lines}]\n"
        print(f"d{z}: {len(mine)} casas, {len(solid)} paredes que paran; se entra en {sum(i in rooms for i in mine)}, {sum(1 for i in mine if i in rooms and rooms[i].stairs)} con piso, {len(walls)} cajas")

    # Monumentos: los del centro, con todo el detalle y a su altura real.
    blocked, far = [], group("Monumentos lejanos")
    for f in layer("landmarks"):
        p = f["properties"]
        x, z = world(f["geometry"]["coordinates"])
        close = PLAY.buffer(8).contains(Point(x, z))
        src = SRC / (p.get("model_hi") if close and p.get("model_hi") else p["model"])
        yaw = p["rotation_y_deg"]
        if p["id"] == CATHEDRAL and close:
            c, s = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
            turn = np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]])
            foot = np.array([x, p["base_alt_m"] - ALT0, z])
            recut(src, OUT / "models/monumentos" / src.name, *catedral.open_tower(lambda v, way=False: turn @ (v if way else v - foot)))
        else:
            readable_colors(src, OUT / "models/monumentos" / src.name)
        if p["id"] in BRANDS:
            erase(OUT / "models/monumentos" / src.name, BRANDS[p["id"]])
        if not close:
            far += model(f"monumentos/{src.name}", at=(x, z), y=p["base_alt_m"] - ALT0, yaw=yaw, more="hide_beyond = 4500.0\n" + ("" if PLAY.distance(Point(x, z)) < 150 else "backdrop = true\n"))
            continue
        shape, on_map = FOOTPRINTS[p["id"]]
        if p["id"] == CATHEDRAL:
            q = np.asarray(catedral.passage().exterior.coords) - (x, z)
            shape = shape.difference(Polygon(np.column_stack([q[:, 0] * c - q[:, 1] * s, q[:, 0] * s + q[:, 1] * c])))
        solid = wall_boxes(shape, 9.0)
        blocked.append(on_map)
        # Las paredes que paran de la Catedral llegan hasta la calle de abajo.
        sunk = p["base_alt_m"] - ALT0 + 1.0 if p["id"] == CATHEDRAL else 1.0
        text[ZONES[zone_of(x)]] += group(p["name"]) + model(f"monumentos/{src.name}", solid, (x, z), p["base_alt_m"] - ALT0, yaw, sunk=sunk)
        print(f"{p['id']}: en ({x:.0f}, {z:.0f}), {len(solid)} cajas")
    blocked = unary_union(blocked)

    # Muros y escalinatas de alrededor de la Catedral.
    s = Scene(MATERIALS)
    boxes = SITE.build(s, ground, cap, parts)
    s.write(OUT / "models/catedral_alrededores.glb")
    lines = "".join(f"    {{ center = [{c[0]:.2f}, {c[1]:.2f}, {c[2]:.2f}], size = [{w[0]:.2f}, {w[1]:.2f}, {w[2]:.2f}], yaw_deg = {a:.1f} }},\n" for c, w, a in boxes)
    text[ZONES[0]] += group("Alrededores de la Catedral") + model("catedral_alrededores.glb") + f"solid = [\n{lines}]\n"

    # Césped de los jardines, entre los caminos del mapa.
    ways = unary_union([LineString([world(c) for c in f["geometry"]["coordinates"]]).buffer(1.7) for f in layer("roads") if f["properties"]["class"] in ("path", "pedestrian", "promenade", "cycleway", "steps")])
    lawn = GARDEN.intersection(walk).difference(unary_union([ways, ROAD.buffer(4), blocked.buffer(3.5), mass.buffer(2), PLAY.exterior.buffer(4)])).buffer(-0.8).buffer(0.8)
    s = Scene(MATERIALS)
    # La isleta de la glorieta, la mediana del Paseo y el talud de la Catedral también son de césped.
    ring = [Point(n["at"]).buffer(10.4) for z in ZONES for n in plan(z)["node"] if "roundabout" in n]
    ring += [dual(plan(z))[1].buffer(-0.45) for z in ZONES]
    for p in [*parts(lawn), *ring, *parts(SITE.slope())]:
        if p.area < 14:
            continue
        p = p.simplify(0.1)
        cell = f"j{int(p.centroid.x // 90)}_{int(p.centroid.y // 90)}"
        # Con los mismos triángulos que el suelo, para que no lo atraviese.
        cap(s.mesh(cell, "hierba"), p, lambda v: ground(v[:, 0], v[:, 1]) + 0.06, (1, 1, 1), tile=4.0, cells=True)
        rim = p.buffer(0.14)
        cap(s.mesh(cell, "liso"), rim.difference(p), lambda v: ground(v[:, 0], v[:, 1]) + 0.09, (0.70, 0.68, 0.64), cells=True)
        for ring in (shapely.geometry.polygon.orient(rim).exterior, *shapely.geometry.polygon.orient(rim).interiors):
            q = np.asarray(ring.segmentize(1.0).coords)
            y = ground(q[:, 0], q[:, 1])
            for a, b, ya, yb in zip(q, q[1:], y, y[1:]):
                s.mesh(cell, "liso").quad((b[0], yb - 0.1, b[1]), (a[0], ya - 0.1, a[1]), (a[0], ya + 0.09, a[1]), (b[0], yb + 0.09, b[1]), (0.70, 0.68, 0.64))

    # El borde: barandilla sobre el agua y vallas donde se cortan las calles. Con eso y una pared
    # que no se ve no se sale nadie.
    shore = PLAY.exterior.intersection(LAND.exterior.buffer(0.3) if LAND.geom_type == "Polygon" else unary_union([p.exterior for p in parts(LAND)]).buffer(0.3))
    dry = PLAY.exterior.difference(shore.buffer(0.5)).difference(unary_union([mass, blocked]).buffer(0.2))
    for line in lines_of(shapely.line_merge(shore) if shore.geom_type != "LineString" else shore):
        for a, b in pieces(line.difference(blocked.buffer(0.3)), 2.4, 0.35):
            m, w = (a + b) / 2, math.dist(a, b)
            yaw = math.atan2(-(b - a)[1], (b - a)[0])
            cell = f"b{int(m[0] // 128)}_{int(m[1] // 128)}"
            g = s.mesh(cell, "metal")
            base = float(ground(*m))
            for y, t in ((1.02, 0.07), (0.58, 0.04), (0.18, 0.04)):
                g.box((m[0], base + y, m[1]), (w, t, t), (0.90, 0.91, 0.91), yaw, True)
            g.box((a[0], float(ground(*a)) + 0.47, a[1]), (0.09, 1.14, 0.09), (0.88, 0.89, 0.89), yaw)
    for line in lines_of(dry):
        for k, (a, b) in enumerate(pieces(line, 2.0, 0.6)):
            m = (a + b) / 2
            yaw = math.atan2(-(b - a)[1], (b - a)[0])
            s.mesh(f"b{int(m[0] // 128)}_{int(m[1] // 128)}", "liso").box((m[0], float(ground(*m)) + 0.36, m[1]), (math.dist(a, b) - 0.06, 1.08, 0.42), (0.80, 0.16, 0.12) if k % 2 else (0.92, 0.92, 0.90), yaw)
    s.write(OUT / "models/jardines_y_borde.glb")
    q = np.asarray(PLAY.exterior.simplify(0.15).coords)
    fence = []
    for a, b in zip(q, q[1:]):
        if (w := math.dist(a, b)) > 0.05:
            fence.append(((a + b)[0] / 2, (a + b)[1] / 2, w + 0.4, 0.4, 12.0, math.degrees(math.atan2(-(b - a)[1], (b - a)[0]))))
    text[ZONES[1]] += group("Jardines, barandilla y vallas del borde") + model("jardines_y_borde.glb", fence)

    # Árboles del centro, con los del juego; lo que no cabe en la acera no se pone.
    busy = unary_union([mass.buffer(1.4), blocked.buffer(1.6), SITE.busy()])
    safe = walk.buffer(0).difference(busy)
    planted, planned = [], {z: [] for z in ZONES}
    lanes = ROAD.buffer(1.9)
    cross = unary_union([box(*c).buffer(2) for z in ZONES for c in plan(z).get("crossings", [])])
    row = [(x, z, {"type": "plane", "scale": 1.15}) for x, z in ROW]
    middle = unary_union([dual(plan(z))[1] for z in ZONES])
    for x, z, tree in row + [(*world(f["geometry"]["coordinates"]), f["properties"]) for f in layer("trees")]:
        p = Point(x, z)
        if middle.contains(p) and (x, z) not in ROW:
            continue
        if not PLAY.buffer(-1.5).contains(p) or not safe.contains(p) or lanes.contains(p) or cross.contains(p) or any(math.dist((x, z), t) < 2.6 for t in planted):
            continue
        planted.append((x, z))
        kind, k = tree["type"], tree["scale"]
        at = f"at = [{x:.2f}, {z:.2f}]"
        piece = {"palm": f'kind = "palm", {at}, height = {6.5 * k:.1f}', "bush": f'kind = "bush", {at}, variant = {len(planted) % 2}', "pine": f'kind = "ficus", {at}, variant = {len(planted) % 3}, scale = {min(k, 1.1):.2f}'}.get(kind, f'kind = "plane_tree", {at}, height = {7.0 * k:.1f}')
        planned[ZONES[zone_of(x)]].append(piece)
    for z in ZONES:
        text[z] += group("Árboles") + "pieces = [\n" + "".join(f"    {{ {p} }},\n" for p in planned[z]) + "]\n"
    # Farolas, bancos y papeleras.
    put = {z: [] for z in ZONES}
    spots = list(planted)

    def place(x, z, piece, gap):
        p = Point(x, z)
        if safe.contains(p) and PLAY.buffer(-2).contains(p) and not ROAD.buffer(1.8).contains(p) and not cross.contains(p) and all(math.dist((x, z), t) > gap for t in spots):
            spots.append((x, z))
            put[ZONES[zone_of(x)]].append(piece.format(at=f"at = [{x:.2f}, {z:.2f}]"))

    for z in ZONES:
        t = plan(z)
        cuts = unary_union([LineString([(c, -99), (c, 400)]).buffer(6) for c in t["avenue"]["crossings"]])
        both = [(LineString(t["avenue"]["axis"]), t["avenue"]["half_width"]), (dual(t)[0], DUAL_HALF)]
        for side, (axis, half) in ((side, a) for a in both if a[0] for side in (-1, 1)):
            kerb = axis.intersection(RECTS[z]).offset_curve(side * (half + 2.2))
            for d in np.arange(10, kerb.length, 30):
                c = kerb.interpolate(d)
                if not cuts.contains(c):
                    place(c.x, c.y, 'kind = "mast_lamp", {at}', 2.0)
                    e = kerb.interpolate(d + 5)
                    if not cuts.contains(e):
                        place(e.x, e.y, 'kind = "bin", {at}', 2.0)
    for f in layer("roads"):
        if f["properties"]["class"] != "path":
            continue
        line = LineString([world(c) for c in f["geometry"]["coordinates"]])
        for k, d in enumerate(np.arange(7, line.length - 4, 17)):
            a, b = line.interpolate(d), line.interpolate(d + 0.5)
            if not GARDEN.contains(a):
                continue
            t = np.array([b.x - a.x, b.y - a.y]) / max(math.dist((a.x, a.y), (b.x, b.y)), 1e-6)
            n = np.array([-t[1], t[0]]) * (1 if k % 2 else -1)
            x, z = np.array([a.x, a.y]) + n * 1.25
            place(x, z, f'kind = "bench", {{at}}, yaw_deg = {math.degrees(math.atan2(-n[0], -n[1])):.0f}.0' if k % 3 else 'kind = "lamp", {at}', 3.0)
    for z in ZONES:
        text[z] += group("Farolas, bancos y papeleras") + "pieces = [\n" + "".join(f"    {{ {p} }},\n" for p in put[z]) + "]\n"

    # Todo lo demás, de fondo.
    terrain()
    far_trees(PLAY.buffer(0.5))
    s = Scene(MATERIALS)
    for i, h in enumerate(HOUSES):
        if id(h) in inside:
            continue
        c = h.poly.centroid
        d = PLAY.distance(c)
        side = 192 if d < 700 else 512
        build(s, i, f"f{side}_{int(c.x // side)}_{int(c.y // side)}", False, d < 450)
    s.write(OUT / "models/casas_lejos.glb")
    text[ZONES[1]] += group("Fondo: relieve, casas y árboles") + model("terreno.glb", more="backdrop = true\n") + model("casas_lejos.glb", more="backdrop = true\nhide_beyond = 5000.0\n") + model("arboles_lejos.glb", more="backdrop = true\nhide_beyond = 1500.0\n") + far
    grime = "\n[grime]\narea = [{}, 2.0, {}, 254.0]\ndamp = 160\ngum = 240\ncracks = 80\nleaves = 90\n"
    for z in ZONES:
        head, rest = text[z].split("\n\n", 1)
        (OUT / f"scenery/d{z[0]}_{z[1]}.toml").write_text(head + "\n" + grime.format(z[0] * 256 + 2.0, z[0] * 256 + 254.0) + "\n" + rest)
    paint_map(walk, lawn, mass, blocked)


def on_cells(poly):
    """Un polígono partido por los triángulos del suelo: vértices y triángulos."""
    x0, z0, x1, z1 = poly.bounds
    shapely.prepare(poly)
    start = lambda v, o: o + math.floor((v - o) / CELL) * CELL
    gx, gz = (g.ravel() for g in np.meshgrid(np.arange(start(x0, SLOPES[0]), x1, CELL), np.arange(start(z0, SLOPES[1]), z1, CELL)))
    vs, ts, n = [np.empty((0, 2))], [np.empty((0, 3), int)], 0
    for corners in TRIANGLES:
        tri = np.stack([np.column_stack([gx + a * CELL, gz + b * CELL]) for a, b in corners], 1)
        shape = shapely.polygons(tri)
        whole = shapely.contains_properly(poly, shape)
        made = [(tri[whole].reshape(-1, 2), np.arange(3 * whole.sum()).reshape(-1, 3))]
        made += [triangulate(p) for g in shapely.intersection(shape[shapely.intersects(poly, shape) & ~whole], poly) for p in parts(g) if p.area > 1e-6]
        for v, t in made:
            vs.append(v)
            ts.append(t + n)
            n += len(v)
    return np.concatenate(vs), np.concatenate(ts)


def pieces(line, step, back):
    """Tramos rectos de `step` metros a lo largo de una línea, metidos `back` metros hacia dentro."""
    body = PLAY
    for part in lines_of(line):
        if part.length < 0.5:
            continue
        q = np.asarray(part.simplify(0.1).coords)
        for a, b in zip(q, q[1:]):
            w = math.dist(a, b)
            if w < 0.3:
                continue
            d = (b - a) / w
            n = np.array([-d[1], d[0]])
            if not body.contains(Point((a + b) / 2 + n * 0.1)):
                n = -n
            k = max(1, round(w / step))
            for i in range(k):
                yield a + (b - a) * i / k + n * back, a + (b - a) * (i + 1) / k + n * back


def paint_map(walk, lawn, mass, blocked):
    """Minimapa, con los colores de crates/city_app/src/map_art.rs."""
    x0, z0, x1, z1 = MAP
    k, ss = 3, 2
    img = Image.new("RGB", ((x1 - x0) * k * ss, (z1 - z0) * k * ss), (74, 132, 168))
    view = box(x0, z0, x1, z1)

    def fill(g, color):
        # Con máscara, para respetar los patios.
        mask = Image.new("1", img.size)
        d = ImageDraw.Draw(mask)
        for p in parts(g.intersection(view)):
            for i, r in enumerate((p.exterior, *p.interiors)):
                d.polygon([((x - x0) * k * ss, (z - z0) * k * ss) for x, z in r.coords], fill=int(i == 0))
        img.paste(color, (0, 0), mask)

    def houses(g):
        fill(g, (176, 176, 170))
        fill(g.buffer(-1), (244, 244, 238))

    fill(LAND, (112, 112, 108))
    streets = [LineString([world(c) for c in f["geometry"]["coordinates"]]).buffer(max(f["properties"]["width_m"], 5) / 2) for f in layer("roads") if f["properties"]["class"] in ("avenue", "street", "lane")]
    fill(unary_union(streets).intersection(LAND), (12, 12, 12))
    fill(PLAY, (12, 12, 12))
    fill(walk, (146, 146, 146))
    fill(lawn, (46, 118, 44))
    houses(unary_union([h.poly for h in HOUSES if h.poly.intersects(view)]))
    houses(blocked)
    img.resize(((x1 - x0) * k, (z1 - z0) * k), Image.LANCZOS).save(OUT / "mapa.png")


MAP = (-256, -256, 1024, 512)
main()
