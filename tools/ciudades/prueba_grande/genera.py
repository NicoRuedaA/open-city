#!/usr/bin/env python3
"""Ciudad de mentira, tan grande como se pida, para probar que el juego carga una ciudad por partes.

    python3 tools/ciudades/prueba_grande/genera.py <carpeta> [--ancho 10] [--alto 8] [--casas 62] [--semilla 1]
    OC_CIUDADES=<carpeta> OC_CIUDAD=prueba_grande cargo run --release -p city_app

Escribe `<carpeta>/prueba_grande`, que va fuera de `ciudades/`: ocupa cientos de megas. Con los mismos
números sale siempre igual. Solo usa Python, sin nada que instalar. Todo es inventado (CC0-1.0).

Cada distrito tiene dos calles por dos, unidas con las de al lado (`[[link]]`), un semáforo, casas con
sus huecos en un modelo propio con su textura, una casa en la que se entra, árboles, farolas, bancos y
gente. El suelo es una sola superficie con cuestas.
"""
import argparse, json, math, random, struct, zlib
from array import array
from pathlib import Path

SIDE = 256.0
AXES = (64.0, 192.0)          # ejes de las calles dentro del distrito
HALF = 5.0                    # media calzada
CELL, MARGIN = 2.0, 48.0      # cuadro del relieve y lo que sobra alrededor
ROOM = (102.0, 74.0, 114.0, 84.0)  # la casa en la que se entra


def height(x, z):
    """Altura del suelo: lomas suaves, sin llegar a un 9 % de cuesta."""
    return (9.0 * math.sin(x / 310.0) * math.cos(z / 270.0) + 5.0 * math.sin((x + 2 * z) / 370.0)
            + 1.2 * math.sin(x / 71.0 + 1.0) * math.sin(z / 83.0))


def leveled(x, z):
    """La misma, llana bajo la casa en la que se entra."""
    ox, oz = math.floor(x / SIDE) * SIDE, math.floor(z / SIDE) * SIDE
    x0, z0, x1, z1 = ROOM
    away = max(x0 + ox - x, x - x1 - ox, z0 + oz - z, z - z1 - oz)
    if away >= 14.0:
        return height(x, z)
    t = min(max((away - 3.0) / 11.0, 0.0), 1.0)
    t = t * t * (3 - 2 * t)
    return height(ox + (x0 + x1) / 2, oz + (z0 + z1) / 2) * (1 - t) + height(x, z) * t


class Mesh:
    """Caras de un material, con normal y UV en metros."""

    def __init__(self):
        self.pos, self.nor, self.uv, self.idx = array("f"), array("f"), array("f"), array("I")

    def quad(self, a, b, c, d, scale=8.0):
        u, v = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, d)]
        n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        size = math.hypot(*n) or 1.0
        w, h = math.hypot(*u) / scale, math.hypot(*v) / scale
        first = len(self.pos) // 3
        for p, t in zip((a, b, c, d), ((0, h), (w, h), (w, 0), (0, 0))):
            self.pos.extend(p)
            self.nor.extend(k / size for k in n)
            self.uv.extend(t)
        self.idx.extend(first + k for k in (0, 1, 2, 0, 2, 3))

    def box(self, x0, y0, z0, x1, y1, z1, bottom=False):
        self.quad((x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1))
        self.quad((x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0))
        self.quad((x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1))
        self.quad((x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0))
        self.quad((x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0))
        if bottom:
            self.quad((x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1))


def png(rng, size=1024):
    """Revoco sucio, distinto en cada distrito."""
    base = [rng.randint(150, 225) for _ in range(3)]
    grain = rng.randbytes(size * size)
    rows = bytearray()
    for y in range(size):
        rows.append(0)
        band = 10 if y % 128 < 6 else 0
        row = grain[y * size:(y + 1) * size]
        rows += bytes(k for g in row for k in (base[0] - band + (g >> 4), base[1] - band + (g >> 4), base[2] - band + (g >> 4)))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(rows), 1)) + chunk(b"IEND", b"")


def glb(path, meshes, picture=None):
    """`meshes`: (malla, material). Los materiales con `textured` llevan la imagen."""
    blob, views, accessors, prims, materials = bytearray(), [], [], [], []

    def view(data):
        blob.extend(b"\0" * (-len(blob) % 4))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob.extend(data)
        return len(views) - 1

    for mesh, (color, rough, textured) in meshes:
        n = len(mesh.pos) // 3
        lo, hi = [min(mesh.pos[k::3]) for k in range(3)], [max(mesh.pos[k::3]) for k in range(3)]
        first = len(accessors)
        accessors += [
            {"bufferView": view(mesh.pos.tobytes()), "componentType": 5126, "count": n, "type": "VEC3", "min": lo, "max": hi},
            {"bufferView": view(mesh.nor.tobytes()), "componentType": 5126, "count": n, "type": "VEC3"},
            {"bufferView": view(mesh.uv.tobytes()), "componentType": 5126, "count": n, "type": "VEC2"},
            {"bufferView": view(mesh.idx.tobytes()), "componentType": 5125, "count": len(mesh.idx), "type": "SCALAR"},
        ]
        pbr = {"baseColorFactor": [*color, 1.0], "metallicFactor": 0.0, "roughnessFactor": rough}
        if textured and picture:
            pbr["baseColorTexture"] = {"index": 0}
        materials.append({"pbrMetallicRoughness": pbr})
        prims.append({"attributes": {"POSITION": first, "NORMAL": first + 1, "TEXCOORD_0": first + 2}, "indices": first + 3, "material": len(materials) - 1})
    doc = {"asset": {"version": "2.0", "generator": "prueba_grande"}, "scene": 0, "scenes": [{"nodes": list(range(len(prims)))}],
           "nodes": [{"mesh": k} for k in range(len(prims))], "meshes": [{"primitives": [p]} for p in prims], "materials": materials}
    if picture:
        doc |= {"images": [{"bufferView": view(picture), "mimeType": "image/png"}], "textures": [{"source": 0}]}
    blob.extend(b"\0" * (-len(blob) % 4))
    doc |= {"bufferViews": views, "accessors": accessors, "buffers": [{"byteLength": len(blob)}]}
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    path.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob)


def house(parts, rng, lot):
    """Casa con huecos rehundidos, cornisa y tejado. Devuelve su caja."""
    walls, dark, trim, roof = parts
    x0, z0, x1, z1 = lot
    grounds = [height(x, z) for x in (x0, x1) for z in (z0, z1)]
    y0, base = min(grounds) - 0.3, max(grounds)
    floors = rng.randint(2, 5)
    top = base + 0.6 + floors * 3.1
    for (ax, az), (bx, bz) in (((x0, z1), (x1, z1)), ((x1, z1), (x1, z0)), ((x1, z0), (x0, z0)), ((x0, z0), (x0, z1))):
        width = math.hypot(bx - ax, bz - az)
        dx, dz = (bx - ax) / width, (bz - az) / width
        at = lambda s, y, deep=0.0: (ax + dx * s + dz * deep * -1, y, az + dz * s + dx * deep)
        inward = -0.18
        walls.quad(at(0, y0), at(width, y0), at(width, base + 0.6), at(0, base + 0.6))
        bays = max(int(width / 2.6), 1)
        step = width / bays
        for f in range(floors):
            y = base + 0.6 + f * 3.1
            low, high = y + (0.1 if f == 0 else 0.7), y + 2.35
            walls.quad(at(0, y), at(width, y), at(width, low), at(0, low))
            walls.quad(at(0, high), at(width, high), at(width, y + 3.1), at(0, y + 3.1))
            for k in range(bays):
                a, b = (k + 0.5) * step - 0.55, (k + 0.5) * step + 0.55
                walls.quad(at(k * step, low), at(a, low), at(a, high), at(k * step, high))
                walls.quad(at(b, low), at((k + 1) * step, low), at((k + 1) * step, high), at(b, high))
                dark.quad(at(a, low, inward), at(b, low, inward), at(b, high, inward), at(a, high, inward))
                for p, q in ((a, a), (b, b)):
                    side = [at(p, low), at(q, low, inward), at(q, high, inward), at(p, high)]
                    trim.quad(*(side if p == a else side[::-1]))
                trim.quad(at(a, low), at(b, low), at(b, low, inward), at(a, low, inward))
                trim.quad(at(a, high, inward), at(b, high, inward), at(b, high), at(a, high))
    trim.box(x0 - 0.25, top, z0 - 0.25, x1 + 0.25, top + 0.25, z1 + 0.25, bottom=True)
    y, mx, mz = top + 0.25, (x0 + x1) / 2, (z0 + z1) / 2
    peak = (mx, y + min(x1 - x0, z1 - z0) * 0.25, mz)
    corners = [(x0, y, z1), (x1, y, z1), (x1, y, z0), (x0, y, z0)]
    for a, b in zip(corners, corners[1:] + corners[:1]):
        roof.quad(a, b, peak, peak)
    return (x0 + x1) / 2, (y0 + top) / 2, (z0 + z1) / 2, x1 - x0, top - y0, z1 - z0


def lots(rng, wanted):
    """Solares a lo largo de las calles, sin la casa en la que se entra."""
    out = []
    spans = ((0.0, 59.0), (69.0, 187.0), (197.0, 256.0))
    for bx0, bx1 in spans:
        for bz0, bz1 in spans:
            for edge, on_street in (((bx0, bx1, bz0 + 4, 1), bz0 > 0), ((bx0, bx1, bz1 - 4, -1), bz1 < SIDE)):
                a, b, z, way = edge
                x = a + (4 if a > 0 else 0.5)
                end = b - (4 if b < SIDE else 0.5)
                while on_street and x + 8 < end:
                    w = min(rng.uniform(9, 14), end - x)
                    if end - x - w < 8:
                        w = end - x
                    lot = (x, min(z, z + way * 11), x + w, max(z, z + way * 11))
                    x += w
                    if not (lot[0] < ROOM[2] + 3 and lot[2] > ROOM[0] - 3 and lot[1] < ROOM[3] + 3 and lot[3] > ROOM[1] - 6):
                        out.append(lot)
            for edge, on_street in (((bz0, bz1, bx0 + 4, 1), bx0 > 0), ((bz0, bz1, bx1 - 4, -1), bx1 < SIDE)):
                a, b, x, way = edge
                z = a + 16
                while on_street and z + 9 < b - 16:
                    w = min(rng.uniform(9, 14), b - 16 - z)
                    lot = (min(x, x + way * 11), z, max(x, x + way * 11), z + w)
                    z += w
                    out.append(lot)
    rng.shuffle(out)
    return out[:wanted]


def num(v):
    return f"{v:.2f}"


def solid(center, size, yaw=0.0):
    return f"    {{ center = [{', '.join(map(num, center))}], size = [{', '.join(map(num, size))}], yaw_deg = {yaw} }},"


def district(root, i, j, wide, tall, args):
    rng = random.Random(args.semilla * 1_000_003 + i * 1009 + j)
    ox, oz = i * SIDE, j * SIDE
    name = f"d{i}_{j}"

    # Calles.
    t = [f"taxi = [{ox + 128}, {oz + 66.5}]"] if (i, j) == (args.desde[0] + wide // 2, args.desde[1] + tall // 2) else []
    zebra = [(a + s, b - HALF, a + s + 3, b + HALF) if along else (b - HALF, a + s, b + HALF, a + s + 3) for a in AXES for b in AXES for along in (0, 1) for s in (-10.5, 7.5)]
    t.append("crossings = [" + ", ".join(f"[{ox + x0}, {oz + z0}, {ox + x1}, {oz + z1}]" for x0, z0, x1, z1 in zebra) + "]")
    node = lambda id, x, z, more="": t.append(f'\n[[node]]\nid = "{id}"\nat = [{ox + x}, {oz + z}]{more}')
    for k, a in enumerate(AXES):
        for m, b in enumerate(AXES):
            node(f"c{k}{m}", a, b, "\nlights = true" if (k, m) == (0, 0) else "")
        node(f"o{k}", 4.0, a)
        node(f"e{k}", 252.0, a)
        node(f"n{k}", a, 4.0)
        node(f"s{k}", a, 252.0)
    for k in range(2):
        for label, through in ((f"Este {k}", [f"o{k}", f"c0{k}", f"c1{k}", f"e{k}"]), (f"Sur {k}", [f"n{k}", f"c{k}0", f"c{k}1", f"s{k}"])):
            t.append(f'\n[[street]]\nname = "{label}"\nthrough = {json.dumps(through)}\nstop_before = [0.0, 13.0, 13.0, 0.0]\nlanes = [2.5]\nspeed = 9.0')
    line = j == args.desde[1] + tall // 2
    if line:
        t.append(f'\n[[bus_stop]]\nname = "Ida {i}"\nstreet = "Este 1"\nsection = 1\nat = [{ox + 128}, {oz + 197}]')
        t.append(f'\n[[bus_stop]]\nname = "Vuelta {i}"\nstreet = "Este 1"\nsection = 1\nbackwards = true\nat = [{ox + 128}, {oz + 187}]')
    spans = ((0.0, 59.0), (69.0, 187.0), (197.0, 256.0))
    for x0, x1 in spans:
        for z0, z1 in spans:
            near = lambda x, z: 4.0 if 0 < x < SIDE and 0 < z < SIDE else 0.0
            corners = [[ox + x, oz + z, near(x, z), near(x, z)] for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))]
            t.append(f'\n[[block]]\nname = "Manzana {x0:.0f}-{z0:.0f}"\ncorners = {json.dumps(corners)}')
    (root / "streets" / f"{name}.toml").write_text("\n".join(t) + "\n")

    # Casas, en un modelo con las alturas ya puestas.
    parts = [Mesh() for _ in range(4)]
    solids = [solid(b[:3], b[3:]) for b in (house(parts, rng, (l[0] + ox, l[1] + oz, l[2] + ox, l[3] + oz)) for l in lots(rng, args.casas))]
    looks = [((1.0, 1.0, 1.0), 0.95, True), ((0.05, 0.07, 0.09), 0.15, False), ((0.80, 0.77, 0.70), 0.8, False), ((0.45, 0.24, 0.17), 0.9, False)]
    # La casa en la que se entra: suelo, cuatro paredes con su puerta al norte y techo.
    x0, z0, x1, z1 = (v + o for v, o in zip(ROOM, (ox, oz, ox, oz)))
    y = height((x0 + x1) / 2, (z0 + z1) / 2)
    door = (x0 + x1) / 2
    pieces = [(x0, y - 0.3, z0, x1, y + 0.02, z1), (x0, y + 3, z0, x1, y + 3.3, z1), (x0, y, z1 - 0.3, x1, y + 3, z1), (x0, y, z0, x0 + 0.3, y + 3, z1),
              (x1 - 0.3, y, z0, x1, y + 3, z1), (x0, y, z0, door - 0.8, y + 3, z0 + 0.3), (door + 0.8, y, z0, x1, y + 3, z0 + 0.3), (door - 0.8, y + 2.3, z0, door + 0.8, y + 3, z0 + 0.3)]
    for a, b, c, d, e, f in pieces:
        parts[0].box(a, b, c, d, e, f, bottom=True)
        solids.append(solid(((a + d) / 2, (b + e) / 2, (c + f) / 2), (d - a, e - b, f - c)))
    glb(root / "models" / f"casas_{name}.glb", list(zip(parts, looks)), None if args.sin_textura else png(rng))
    room = (f'[[room]]\nname = "Casa {i}-{j}"\ncorners = [[{x0}, {z0}], [{x1}, {z0}], [{x1}, {z1}], [{x0}, {z1}]]\n'
            f"floors = [{y + 0.02:.3f}]\ndoor = [[{door}, {z0 - 1.2}], [{door}, {z0 + 1.2}]]\n")

    # Lo colocado encima.
    s = [f"[grime]\narea = [{ox + 2}, {oz + 2}, {ox + 254}, {oz + 254}]\ndamp = 60\ngum = 90\ncracks = 40\nleaves = 40",
         f'\n[[group]]\nname = "Casas"\n\n[[group.pieces]]\nkind = "model"\nfile = "casas_{name}.glb"\nat = [0.0, 0.0]\nabsolute = true\nsolid = [', *solids, "]",
         '\n[[group]]\nname = "Mobiliario"\npieces = [']
    piece = lambda kind, x, z, more="": s.append(f'    {{ kind = "{kind}", at = [{num(ox + x)}, {num(oz + z)}]{more} }},')
    for a in AXES:
        for k in (24.0, 40.0, 90.0, 122.0, 154.0, 170.0, 216.0, 238.0):
            piece("plane_tree", k, a - 6.8, f", height = {rng.uniform(7, 10):.1f}")
            piece("lamp" if k in (40.0, 122.0, 216.0) else "bench", k + 6, a + 6.6, "" if k in (40.0, 122.0, 216.0) else ", yaw_deg = 180.0")
        piece("bin", 100.0, a + 6.4)
    s.append("]")
    (root / "scenery" / f"{name}.toml").write_text("\n".join(s) + "\n")

    # Gente: alrededor de la manzana del medio, por la acera.
    ring = [[ox + 70.6, oz + 70.6], [ox + 185.4, oz + 70.6], [ox + 185.4, oz + 185.4], [ox + 70.6, oz + 185.4]]
    (root / "crowd" / f"{name}.toml").write_text(f'[[route]]\nname = "Vuelta a la manzana {i}-{j}"\nwalkers = {args.gente}\npoints = {json.dumps(ring)}\n')
    return room


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("carpeta", type=Path)
    p.add_argument("--ancho", type=int, default=10, help="distritos de oeste a este")
    p.add_argument("--alto", type=int, default=8, help="distritos de norte a sur")
    p.add_argument("--desde", type=int, nargs=2, default=(0, 0), metavar=("X", "Z"), help="primer distrito, para alejarla del origen")
    p.add_argument("--casas", type=int, default=62, help="casas por distrito, como mucho")
    p.add_argument("--coches", type=int, default=10)
    p.add_argument("--gente", type=int, default=8)
    p.add_argument("--semilla", type=int, default=1)
    p.add_argument("--cuadro", type=float, default=CELL, help="lado de cada cuadro del relieve (m)")
    p.add_argument("--sin-textura", action="store_true", help="casas de un color, para ciudades enormes")
    args = p.parse_args()
    root, wide, tall = args.carpeta / "prueba_grande", args.ancho, args.alto
    for d in ("streets", "scenery", "crowd", "models", "districts"):
        (root / d).mkdir(parents=True, exist_ok=True)
        for old in (root / d).iterdir():
            old.unlink()
    (di0, dj0), span = args.desde, lambda first, n: range(first, first + n)
    across, down = span(di0, wide), span(dj0, tall)
    rooms = [district(root, i, j, wide, tall, args) for j in down for i in across]
    (root / "rooms.toml").write_text("\n".join(rooms))
    cols, rows = (int((n * SIDE + 2 * MARGIN) / args.cuadro) + 1 for n in (wide, tall))
    with open(root / "relief.toml", "w") as f:
        west, north = di0 * SIDE - MARGIN, dj0 * SIDE - MARGIN
        f.write(f"at = [{west}, {north}]\ncell = {args.cuadro}\nheights = [\n")
        for r in range(rows):
            f.write("    [" + ", ".join(f"{leveled(west + c * args.cuadro, north + r * args.cuadro):.3f}" for c in range(cols)) + "],\n")
        f.write("]\n")
    cx, cz = (di0 + wide // 2) * SIDE, (dj0 + tall // 2) * SIDE
    c = [f"""# Escrito por tools/ciudades/prueba_grande/genera.py: no se edita a mano.
format = 1
name = "Prueba grande"
description = "Ciudad de mentira de {wide} × {tall} distritos, para probar la carga por partes."
authors = ["Proyecto Open City"]
license = "CC0-1.0"
provenance = "Inventada por un programa"

[start]
at = [{cx + 100.0}, {cz + 71.0}]
look_at = [{cx + 180.0}, {cz + 71.0}]

[car]
at = [{cx + 110.0}, {cz + 66.5}]
towards = [{cx + 90.0}, {cz + 66.5}]

[shops]
garage = [{cx + 140.0}, {cz + 71.0}]
guns = [{cx + 160.0}, {cz + 71.0}]

[jobs]
delivery = [{cx + 150.0}, {cz + 71.0}]
survive = [{cx + 130.0}, {cz + 71.0}]"""]
    for j in down:
        for i in across:
            c.append(f'\n[[district]]\nat = [{i}, {j}]\nkind = "free"\ncars = {args.coches}')
    for j in down:
        for i in across:
            for k in range(2):
                for di, dj, a, b in ((1, 0, "e", "o"), (0, 1, "s", "n")):
                    if i + di in across and j + dj in down:
                        c.append(f'\n[[link]]\nfrom = {{ district = [{i}, {j}], node = "{a}{k}" }}\nto = {{ district = [{i + di}, {j + dj}], node = "{b}{k}" }}')
    stops = [f"Ida {i}" for i in across] + [f"Vuelta {i}" for i in reversed(across)]
    c.append(f'\n[[bus_line]]\nname = "Larga"\nbuses = {max(wide // 3, 1)}\nstops = {json.dumps(stops, ensure_ascii=False)}')
    (root / "city.toml").write_text("\n".join(c) + "\n")
    print(f"{root}: {wide * tall} distritos, relieve de {cols} × {rows}")


if __name__ == "__main__":
    main()
