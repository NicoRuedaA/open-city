"""Casas en las que se entra y que se rompen: hace sus parcelas con la planta y los pisos del Catastro.

    python3 casas.py <heights.json.gz de murcia3d> <plantas.json> <monumentos.json> <ciudades/murcia> <quitar.json>

La planta y los pisos de cada parte son los del Catastro (INSPIRE BU, CC BY 4.0); el año se pide a su
servicio. Deja en quitar.json las casas que `exporta.ts` no tiene que dibujar: estas y las que pisan las
iglesias de Fedeparg. Necesita shapely, pyproj, httpx y lxml.
"""
import gzip, json, math, re, sys
from collections import defaultdict
from pathlib import Path
import httpx
from pyproj import Transformer
from shapely.geometry import Point, Polygon
from shapely.ops import unary_union

heights, data, known, city = json.load(gzip.open(sys.argv[1])), json.load(open(sys.argv[2])), json.load(open(sys.argv[3])), Path(sys.argv[4])
MX, MZ = data["move"]
# Referencia catastral, esquina de su parcela, tamaño, entrada, fachada, color y calle.
HOUSES = [
    ("4259314XH6045N", (272, 48), 32, "South", "balcones", "ocre", "Junto a la plaza del Cardenal Belluga"),
    ("4461107XH6046S", (352, -176), 32, "West", "balcones", "rosa", "Calle Trapería"),
    ("4059406XH6045N", (48, 64), 32, "East", "balcones", "crema", "Calle Madre de Dios"),
    ("4259320XH6045N", (208, 16), 32, "West", "moderna", "blanco", "Calle San Patricio"),
    ("4160806XH6046S", (64, -80), 32, "West", "balcones", "rosa", "Junto a la plaza de Santa Catalina"),
    ("4261803XH6046S", (176, -176), 32, "East", "moderna", "crema", "Junto a la plaza de Julián Romea"),
    ("4361904XH6046S", (320, -192), 32, "East", "balcones", "crema", "Calle Trapería"),
    ("4360602XH6046S", (320, -48), 32, "East", "balcones", "ocre", "Calle Trapería"),
    ("4461301XH6046S", (432, -224), 32, "East", "moderna", "blanco", "Calle Alejandro Séiquer"),
]
parts, allof = defaultdict(list), []
for key, floors, shapes in heights:
    for r in shapes:
        p = Polygon([(x + MX, MZ - y) for x, y in r[0]], [[(x + MX, MZ - y) for x, y in h] for h in r[1:]]).buffer(0)
        if floors > 0 and -20 < p.centroid.x < 532 and -276 < p.centroid.y < 276:
            ref, part = key.split(".")[-1].split("_")
            parts[ref].append((part, floors, p)); allof.append((ref, p))
# De la parcela al mundo: la entrada mira a −z y `facing` gira la casa entera.
LOCAL = {"North": lambda x, z: (x, z), "East": lambda x, z: (z, -x), "South": lambda x, z: (-x, -z), "West": lambda x, z: (-z, x)}
geo = Transformer.from_crs("EPSG:25830", "EPSG:4326", always_xy=True)
ox, oy = Transformer.from_crs("EPSG:4326", "EPSG:25830", always_xy=True).transform(-1.1285, 37.9838)
quitar, rows = [], defaultdict(list)


def year(ref):
    # Una petición por casa y una sola vez: la respuesta se guarda junto a los datos de murcia3d.
    saved = Path(sys.argv[1]).parent / f"catastro_{ref}.xml"
    if not saved.exists():
        r = httpx.get("https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx", params=dict(service="wfs", version="2", request="getfeature", STOREDQUERIE_ID="GetBuildingByParcel", refcat=ref, srsname="EPSG::25830"), timeout=40, follow_redirects=True)
        r.raise_for_status()
        saved.write_bytes(r.content)
    m = re.search(rb"<(?:[\w-]+:)?beginning>(\d{4})", saved.read_bytes())
    return int(m[1]) if m else None


for seed, (ref, (x0, z0), size, facing, style, tone, place) in enumerate(HOUSES):
    dx, dz = x0 // 256, z0 // 256
    mx, mz = (x0 - dx * 256) // 16, (z0 - dz * 256) // 16
    c = (x0 + size / 2, z0 + size / 2)
    others = unary_union([p for r, p in allof if r != ref and p.distance(Point(c)) < 60]).buffer(0.6)
    lines, built = [], year(ref)
    mine = [q for q in sorted(parts[ref], key=lambda q: -q[2].area) if q[2].area > 7]
    for part, floors, p in mine:
        ring = list(Polygon(p.exterior).simplify(0.12).exterior.coords)[:-1]
        local = [LOCAL[facing](x - c[0], z - c[1]) for x, z in ring]
        if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(local, local[1:] + local[:1])) > 0:
            local.reverse(); ring.reverse()
        assert all(abs(v) <= size / 2 + 0.01 for q in local for v in q), (ref, local)
        edges = []
        for i, (a, b) in enumerate(zip(ring, ring[1:] + ring[:1])):
            long = math.dist(a, b)
            if long < 1.5:
                continue
            m, nn = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), ((b[1] - a[1]) / long, -(b[0] - a[0]) / long)
            for s in (1, -1):
                q = Point(m[0] + nn[0] * s * 0.9, m[1] + nn[1] * s * 0.9)
                if not p.contains(q) and not others.contains(q) and not any(o.buffer(0.3).contains(q) for k, f, o in mine if k != part and f >= floors):
                    edges.append(i)
        lines.append(f'[[source.buildings]]\nreference = "{ref}_{part}"\nfloors = {floors}\nuse = "1_residential"\nyear = {built or 1960}\npolygon = [{", ".join(f"[{x:.2f}, {z:.2f}]" for x, z in local)}]\nfacade = {{ style = "{style}", tone = "{tone}", edges = {edges} }}\n')
        q = p.representative_point(); quitar.append([round(q.x, 2), round(q.y, 2), "parcela"])
    lon, lat = geo.transform(c[0] - MX + ox, oy - (c[1] - MZ))
    name = f"d{dx}_{dz}_m{mx:02d}_{mz:02d}"
    folder = city / "parcels" / name; folder.mkdir(parents=True, exist_ok=True)
    note = "" if built else "# El Catastro no da el año de esta casa: 1960 es un valor de relleno.\n"
    (folder / "manifest.toml").write_text(f"""# Casa de Murcia en la que se entra. La escribe tools/ciudades/murcia/casas.py.
# Planta y pisos: Catastro INSPIRE BU, D. G. del Catastro (atribución, CC BY 4.0). Interior: city_procgen.
{note}district = [{dx}, {dz}]
module = [{mx}, {mz}]
size = "{size}x{size}"
facing = "{facing}"
authors = ["Proyecto Open City", "Dirección General del Catastro (datos de planta y pisos)"]
license = "CC-BY-4.0"
provenance = "Planta y pisos del Catastro INSPIRE BU (D. G. del Catastro), atribución CC BY 4.0; interior y fachada generados por city_procgen; sin datos OpenStreetMap"

[source]
kind = "imported"
seed = {4100 + seed * 37}
generator_version = 19
place = "{place}, Murcia"
origin_lon_lat = [{lon:.6f}, {lat:.6f}]
rotation_deg = 0.0

""" + "\n".join(lines))
    rows[(dx, dz)].append(f'[[parcel]]\nmodule = [{mx}, {mz}]\nsize = "{size}x{size}"\nstatus = "merged"\nholder = "Proyecto Open City"  # planta del Catastro\n')
    print(name, ref, "año", built, "partes", [(k, f, round(p.area)) for k, f, p in mine])
(city / "districts").mkdir(exist_ok=True)
flat = "    [" + ", ".join(["0.0"] * 17) + "],\n"
for (dx, dz), r in rows.items():
    (city / f"districts/d{dx}_{dz}.toml").write_text(f"# Casas en las que se entra del distrito ({dx}, {dz}) de Murcia. Lo escribe tools/ciudades/murcia/casas.py.\n\ndistrict = [{dx}, {dz}]\n\nheights = [\n{flat * 17}]\n\n" + "\n".join(r))

there = Transformer.from_crs("+proj=tmerc +lat_0=37.985 +lon_0=-1.140 +k=1 +x_0=0 +y_0=0 +ellps=GRS80 +units=m", "EPSG:25830", always_xy=True)
for key in ("ig_bartolome", "ig_lorenzo"):
    foot = Polygon([(e - ox + MX, oy - m + MZ) for e, m in (there.transform(*q) for q in known[key]["footprint"])]).buffer(0)
    gone = [p for _, p in allof if p.intersection(foot).area > 0.5 * p.area]
    quitar += [[round(p.representative_point().x, 2), round(p.representative_point().y, 2), "iglesia"] for p in gone]
    print(key, len(gone), "partes del Catastro que sustituye; tapa", round(unary_union(gone).intersection(foot).area / foot.area, 2))
json.dump(quitar, open(sys.argv[5], "w"))
