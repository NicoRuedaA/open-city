"""Paredes que paran a coches y personas, y los modelos de cada cuadrado.

    python3 choques.py <plantas.json> <salas.json> <ciudades/murcia> [monumentos.json]

Las paredes salen de las plantas del Catastro; las de fuentes, puestos, pretiles y barandillas, de las
que declara murcia3d. Escribe en scenery/ lo de las marcas «choques» y «modelos». Necesita shapely y pyproj.
"""
import json, math, sys
from pathlib import Path
from shapely.geometry import LineString, MultiPoint, Polygon, box
from shapely.ops import unary_union
from suelo import QUAY_Y, load

THICK, TALL = 0.5, 12.0
data, rooms, city = json.load(open(sys.argv[1])), json.load(open(sys.argv[2])), Path(sys.argv[3])
MX, MZ = data["move"]
SQUARES = [tuple(q) for q in data["squares"]]
n = lambda v: f"{v:.2f}".rstrip("0").rstrip(".") or "0"
row = lambda vs: "[" + ", ".join(n(v) for v in vs) + "]"
pairs = lambda r: [(r[i] + MX, r[i + 1] + MZ) for i in range(0, len(r), 2)]
parts = lambda g: [p for p in getattr(g, "geoms", [g]) if p.geom_type == "Polygon"]

# Iglesias de Fedeparg (murcia-3d, Unlicense): sustituyen a las casas del Catastro que pisan.
CHURCHES = {"ig_bartolome": "san_bartolome.glb", "ig_lorenzo": "san_lorenzo.glb"}
# Las que se quitan del modelo para ser parcela llevan sus propias paredes.
solid_houses = [b for b in data["buildings"] if b["h"] >= 2.2] + [b for b in data["quitadas"] if b["por"] != "parcela" and b["h"] >= 2.2]
mass = unary_union([Polygon(pairs(b["r"][0])).buffer(0) for b in solid_houses]).buffer(0.4, join_style="mitre").buffer(-0.4, join_style="mitre")
parcels = unary_union([Polygon(pairs(b["r"][0])).buffer(0) for b in data["quitadas"] if b["por"] == "parcela"])
mass = mass.difference(parcels.buffer(0.02)) if not parcels.is_empty else mass


GROUND = load(city)
up = lambda x, z: float(GROUND.at(x, z))


def piece(cx, cy, cz, w, h, d, yaw, at, base=None):
    """`cy` cuenta desde el suelo de ahí o, con `base`, desde esa altura."""
    cy += up(cx, cz) if base is None else base
    return f"        {{ center = {row((cx - at[0], cy, cz - at[1]))}, size = {row((w, h, d))}, yaw_deg = {yaw:.2f} }},"


def walls(q, at):
    x0, z0 = q[0] * 256, q[1] * 256
    edge = box(x0 - (8 if q[0] == 0 else 0), z0 - (8 if q[1] == -1 else 0), x0 + 256 + (8 if q[0] == 1 else 0), z0 + 256 + (8 if q[1] == 0 else 0))
    a, b, c, d = edge.bounds
    out = []
    for part in parts(mass.intersection(edge)):
        if part.area < 1:
            continue
        ring = list(Polygon(part.exterior).simplify(0.2).exterior.coords)
        if Polygon(ring).exterior.is_ccw:
            ring.reverse()
        for (ax, az), (bx, bz) in zip(ring, ring[1:]):
            long = math.hypot(bx - ax, bz - az)
            if long < 0.25 or any(abs(u - s) < 0.05 and abs(v - s) < 0.05 for u, v, ss in ((ax, bx, (a, c)), (az, bz, (b, d))) for s in ss):
                continue
            dx, dz = (bx - ax) / long, (bz - az) / long
            cx, cz = (ax + bx) / 2 + dz * -THICK / 2, (az + bz) / 2 - dx * -THICK / 2
            if not part.contains(Polygon([(cx - .05, cz), (cx, cz - .05), (cx + .05, cz)]).centroid):
                cx, cz = (ax + bx) - cx, (az + bz) - cz
            # Medio metro bajo tierra: en una cuesta, la pared sigue llegando al suelo.
            out.append(piece(cx, TALL / 2 - 0.25, cz, long, TALL + 0.5, THICK, math.degrees(math.atan2(-dz, dx)), at))
    return out


def short(a, b):
    """Un tramo largo, en trozos de menos de 4 m: cada uno, a la altura de su sitio."""
    k = max(1, math.ceil(math.dist(a, b) / 4))
    at = lambda i: (a[0] + (b[0] - a[0]) * i / k, a[1] + (b[1] - a[1]) * i / k)
    return [(at(i), at(i + 1)) for i in range(k)]


def loose(q, at):
    """Lo que declara murcia3d: anillos cerrados, como cajas; barandillas, tramo a tramo."""
    out = []
    for w in data["walls"]:
        if SQUARES[w["q"]] != q:
            continue
        p = pairs(w["r"])
        # La pila del Puente Viejo («island») está en el agua: no llega a la acera.
        wet = w["kind"] == "island"
        if w["kind"] in ("room", "thing", "post", "island") and len(p) > 2:
            low, top = (-4.1, -0.5) if wet else (0, max(w["h"], 0.6))
            r = list(MultiPoint(p).minimum_rotated_rectangle.exterior.coords) if MultiPoint(p).convex_hull.area > 0.001 else None
            if not r:
                continue
            u, v = (r[1][0] - r[0][0], r[1][1] - r[0][1]), (r[2][0] - r[1][0], r[2][1] - r[1][1])
            c = Polygon(r).centroid
            out.append(piece(c.x, (low + top) / 2, c.y, max(.1, math.hypot(*u)), top - low, max(.1, math.hypot(*v)), math.degrees(math.atan2(-u[1], u[0])), at, QUAY_Y if wet else None))
        else:
            low, top = (-4.1, -0.5) if wet else (0, max(w["h"], 1.0))
            for (ax, az), (bx, bz) in (s for a, b in zip(p, p[1:]) for s in short(a, b)):
                long = math.hypot(bx - ax, bz - az)
                if long > 0.1:
                    out.append(piece((ax + bx) / 2, (low + top) / 2, (az + bz) / 2, long, top - low, 0.14, math.degrees(math.atan2(-(bz - az), bx - ax)), at, QUAY_Y if wet else None))
    return out


def bridge(at):
    """Barandillas del Puente Viejo, que en murcia3d van con el tablero."""
    out = []
    for (ax, az), (bx, bz) in (((-280.96, 106.27), (-270.46, 142.62)), ((-267.72, 105.14), (-257.48, 140.64))):
        for (ax, az), (bx, bz) in short((ax + MX, az + MZ), (bx + MX, bz + MZ)):
            out.append(piece((ax + bx) / 2, 0.6, (az + bz) / 2, math.dist((ax, az), (bx, bz)), 1.2, 0.2, math.degrees(math.atan2(-(bz - az), bx - ax)), at))
    return out


def swap(text, mark, body):
    head, rest = text.split(f"# >>> {mark}", 1)
    return f"{head}# >>> {mark} (tools/ciudades/murcia/choques.py)\n{body}# <<< {mark}{rest.split(f'# <<< {mark}', 1)[1]}"


churches = {}
if len(sys.argv) > 4:
    from pyproj import Transformer
    there = Transformer.from_crs("+proj=tmerc +lat_0=37.985 +lon_0=-1.140 +k=1 +x_0=0 +y_0=0 +ellps=GRS80 +units=m", "EPSG:25830", always_xy=True)
    ox, oy = Transformer.from_crs("EPSG:4326", "EPSG:25830", always_xy=True).transform(-1.1285, 37.9838)

    def game(x, y):
        e, m = there.transform(x, y)
        return e - ox + MX, -(m - oy) + MZ
    known = json.load(open(sys.argv[4]))
    for key, file in CHURCHES.items():
        x, y = known[key]["centro"]
        a, b = game(x, y), game(x + 100, y)
        churches[file] = (a, math.degrees(math.atan2(-(b[1] - a[1]), b[0] - a[0])))

for q in SQUARES:
    file, at = city / f"scenery/d{q[0]}_{q[1]}.toml", ((q[0] + .5) * 256, (q[1] + .5) * 256)
    text, w = file.read_text(), walls(q, at)
    model = f'kind = "model", file = "%s", at = {row(at)}, absolute = true'
    if q == (1, 0):
        text = swap(text, "choques", f'[[group.pieces]]\nkind = "model"\nfile = "casas_1_0.glb"\nat = {row(at)}\nabsolute = true\nsolid = [\n' + "\n".join(w) + "\n]\n")
    else:
        text = swap(text, "choques", f'[[group]]\nname = "Casas"\npieces = [\n    {{ {model % f"casas_{q[0]}_{q[1]}.glb"}, solid = [\n' + "\n".join(w) + "\n    ] },\n]\n")
        extra = loose(q, at) + (bridge(at) if q == (0, 0) else [])
        rows = [f'    {{ {model % f"plaza_{q[0]}_{q[1]}.glb"}, solid = [\n' + "\n".join(extra) + "\n    ] },"]
        rows += [f'    {{ kind = "model", file = "{f}", at = {row(c)}, yaw_deg = {yaw:.2f} }},' for f, (c, yaw) in churches.items() if (min(1, int(c[0] // 256)), int(c[1] // 256)) == q]
        if q == (0, 0):
            # La fuente de la plaza de las Flores: el agua y los chorros los mueve el juego.
            pool = [p for p in rooms["pools"] if max(p[0::3]) + MX < 100][0]
            pt = [(pool[i] + MX, pool[i + 1], pool[i + 2] + MZ) for i in range(0, len(pool), 3)]
            for level in sorted({round(p[1], 1) for p in pt}):
                hull = MultiPoint([(p[0], p[2]) for p in pt if abs(p[1] - level) < 0.06]).convex_hull
                if hull.geom_type == "Polygon" and hull.area > 0.5:
                    rows.append(f'    {{ kind = "water", corners = [{", ".join(row(c) for c in list(hull.exterior.coords)[:-1])}], y = {n(level)}, look = "fountain" }},')
            jets = [j for j in rooms["streams"] if j["x"] + MX < 100]
            rows.append('    { kind = "jets", streams = [\n' + ",\n".join("        " + row([j["x"] + MX, j["y"], j["z"] + MZ, j["vx"], j["vy"], j["vz"], j["end"]])[:-1] + f', {j["wide"]:.3f}, {j["more"]:.3f}]' for j in jets) + ",\n    ] },")
        text = swap(text, "modelos", '[[group]]\nname = "Plazas, puestos e iglesias"\npieces = [\n' + "\n".join(rows) + "\n]\n")
    file.write_text(text)
    print(q, len(w), "paredes de casas")
