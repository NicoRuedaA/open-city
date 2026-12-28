"""Coloca lo que saca `corre.mjs` además de las casas: fuentes, embarcadero, barcas y salas.

    python3 piezas.py <salas.json de corre.mjs> <ciudades/murcia/scenery/d1_0.toml>

Cambia en el .toml lo que hay entre las dos marcas «piezas». Los sitios de la Glorieta y del
embarcadero son los de murcia3d (`glorieta.ts`, `quay.ts`), medidos sobre la foto aérea.
"""
import json, math, sys
from pathlib import Path
from suelo import QUAY_Y, load

data = json.load(open(sys.argv[1]))
GROUND = load(Path(sys.argv[2]).parent.parent)
up = lambda x, z: float(GROUND.at(x, z))
MOVE = (434.0, 120.0)  # de murcia3d al juego
HOME = (384.0, 128.0)  # centro del distrito, origen de los modelos
out = []
n = lambda v: f"{v:.2f}".rstrip("0").rstrip(".") or "0"
row = lambda vs: "[" + ", ".join(n(v) for v in vs) + "]"


class Frame:
    """Ejes girados `a` radianes con el origen en (x, z)."""

    def __init__(self, x, z, a):
        self.x, self.z, self.a, self.c, self.s = x, z, a, math.cos(a), math.sin(a)

    def at(self, u, v):
        return self.x + self.c * u + self.s * v, self.z - self.s * u + self.c * v

    def box(self, u, v, low, top, w, d):
        """Caja de `low` a `top`, centrada en (u, v), en el mundo."""
        x, z = self.at(u, v)
        return x, (low + top) / 2, z, w, top - low, d, math.degrees(self.a)


def solid(boxes, origin):
    lines = []
    for x, y, z, w, h, d, yaw in boxes:
        turn = f", yaw_deg = {n(yaw)}" if abs(yaw) > 0.01 else ""
        lines.append(f"        {{ center = {row([x - origin[0], y - origin[1], z - origin[2]])}, size = {row([w, h, d])}{turn} }},")
    return "\n".join(lines)


def model(file, at, y, boxes, extra=""):
    out.append(f'    {{ kind = "model", file = "{file}", at = {row(at)}{f", y = {n(y)}" if y else ""}{extra}, solid = [\n{boxes}\n    ] }},')


def water(corners, y, look):
    out.append(f'    {{ kind = "water", corners = [{", ".join(row(c) for c in corners)}], y = {n(y)}, look = "{look}" }},')


def light(x, y, z, lumens, reach, extra=""):
    out.append(f'    {{ kind = "light", at = {row([x, z])}, y = {n(y)}, lumens = {lumens:.1f}, range = {n(reach)}{extra} }},')


solids = []
# --- la Glorieta
TURN = math.atan2(0.0842, 0.9964)
square = Frame(-151.6 + MOVE[0], 51.9 + MOVE[1], -TURN)
HALF, RIM = 1.05, 0.38
for u, v, long in ((-26.2, 17.1, 9.8), (22.4, 17.65, 9.1)):
    for s in (-1, 1):
        solids.append(square.box(u, v + s * (HALF + RIM / 2), 0, 0.68, 2 * long + 2 * RIM, RIM))
        solids.append(square.box(u + s * (long + RIM / 2), v, 0, 0.68, RIM, 2 * HALF))
    water([square.at(u + a * long, v + b * HALF) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], 0.5, "fountain")
FOUNTAIN, R = (-154.7 + MOVE[0], 69.3 + MOVE[1]), 2.95
for i in range(12):
    a = math.tau * i / 12
    solids.append((FOUNTAIN[0] + math.cos(a) * (R - 0.25), 0.33, FOUNTAIN[1] + math.sin(a) * (R - 0.25), 0.5, 0.66, 1.5, -math.degrees(a)))
water([(FOUNTAIN[0] + math.cos(math.tau * i / 28) * 2.46, FOUNTAIN[1] + math.sin(math.tau * i / 28) * 2.46) for i in range(28)], 0.45, "fountain")
flame, pole, globe, low = [(x + MOVE[0], z + MOVE[1]) for x, z in ((-153.7, 65.95), (-161, 74.1), (-201.6, 63.4), (-212.7, 63.6))]
solids += [(flame[0], 1.2, flame[1], 1.05, 2.4, 1.05, -math.degrees(TURN)), (pole[0], 0.42, pole[1], 1.35, 0.85, 1.35, 0), (pole[0], 7, pole[1], 0.2, 14, 0.2, 0), (globe[0], 1.2, globe[1], 2, 2.4, 2, 0)]
wall = Frame(*low, -TURN - 0.02)
solids += [wall.box(0, 0, 0, 1.35, 0.6, 4.6), wall.box(0, -2.75, 0, 3, 1.1, 1.1), wall.box(0, 2.75, 0, 3, 1.1, 1.1), wall.box(1.85, 0, 0, 0.5, 0.24, 4.4), wall.box(0.95, -2.1, 0, 0.5, 1.6, 0.22), wall.box(0.95, 2.1, 0, 0.5, 1.6, 0.22)]
water([wall.at(u, v) for u, v in ((0.25, -2), (1.75, -2), (1.75, 2), (0.25, 2))], 0.4, "fountain")
out.append(f'    {{ kind = "flag", at = {row((pole[0] + 0.06, pole[1]))}, y = 14, size = [2.7, 1.8], yaw_deg = 20, stripes = [[[0.7, 0.05, 0.09], 0.25], [[0.92, 0.62, 0.08], 0.5], [[0.7, 0.05, 0.09], 0.25]] }},')
# Cardenal Belluga, la fuente de los Apóstoles y la cruz: de antes.
solids += [(HOME[0] + x, y, HOME[1] + z, w, h, d, 0) for x, y, z, w, h, d in ((31.1, 1.5, -88.2, 3.2, 3, 3.2), (36.4, 0.4, 17, 2.3, 0.8, 2.3), (-50.1, 2.2, 67.6, 3.2, 4.4, 3.2))]

# En la calle, cada cosa desde su suelo; en el río y el embarcadero, todo a la vez.
solids = [(x, y + up(x, z), z, *more) for x, y, z, *more in solids]
street = len(solids)

# --- el embarcadero: plataforma, escalera, tarima flotante y peldaños bajo el agua para salir
LEVEL = -3.2
TOP, BANK, OUTER, HEAD, FIRST, LAST, STEPS = LEVEL + 0.38, -2.23, -0.7, -8.65, -7.05, -3.0, 16
TREAD, RISE, DEEP = (LAST - FIRST) / (STEPS - 1), -TOP / STEPS, -4.6
quay = Frame(-157.6 + MOVE[0], 121.7 + MOVE[1], -0.239)
mid, wide = (BANK + OUTER) / 2, OUTER - BANK
solids.append(quay.box((HEAD + FIRST) / 2, mid, DEEP, 0, FIRST - HEAD, wide))
for i in range(STEPS - 1):
    solids.append(quay.box(FIRST + (i + 0.5) * TREAD, mid, DEEP, -RISE * (i + 1), TREAD, wide))
    solids.append(quay.box(FIRST + (i + 0.5) * TREAD, OUTER - 0.05, -RISE * (i + 1), -RISE * (i + 1) + 1, TREAD, 0.06))
solids += [quay.box(0, 0, DEEP, TOP, 6.04, 4.54), quay.box((HEAD + FIRST) / 2, OUTER - 0.05, 0, 1, FIRST - HEAD, 0.06), quay.box(HEAD + 0.05, mid, 0, 1, 0.06, wide), quay.box((FIRST + LAST) / 2, BANK - 0.06, 0, 1, LAST - FIRST + 0.1, 0.06)]
for i, top in enumerate((-3.0, -3.28, -3.56, -3.84)):
    solids.append(quay.box(-3.33 - 0.62 * i, 1.05, DEEP, top, 0.62, 2.1))
# La sardina y su cola.
solids += [(-189.1 + MOVE[0], -2.9, 136.1 + MOVE[1], 8.9, 3.4, 2.4, 0), (-173.1 + MOVE[0], -3, 139.8 + MOVE[1], 6.8, 2.6, 0.9, -31.7)]
solids[street:] = [(x, y + QUAY_Y, z, *more) for x, y, z, *more in solids[street:]]
model("plaza_1_0.glb", HOME, 0, solid(solids, (HOME[0], 0, HOME[1])), ", absolute = true")
boats = [Frame(*quay.at(u, v), -0.239 + t).box(0, 0, LEVEL - 0.3, LEVEL + 0.35, 1.25, 3.5) for u, v, t in ((-2.2, 4.4, 0.05), (-0.6, 4.5, -0.06), (1, 4.4, 0.03), (2.6, 4.5, 0.1), (3.78, 0.4, 0.02))]
boats.append(Frame(-108.9 + MOVE[0], 177.6 + MOVE[1], 2.35).box(0, 0, LEVEL - 0.4, LEVEL + 0.62, 2.5, 7.6))
model("barcas.glb", HOME, 0, solid(boats, (HOME[0], -QUAY_Y, HOME[1])), ", absolute = true, bob = 0.025")

# --- chorros: los de la Glorieta por un lado y el de la sardina por otro
for name, mine in (("Glorieta", lambda j: j["y"] > 0), ("sardina", lambda j: j["y"] < 0)):
    # El juego los cuenta desde el suelo; el de la sardina va con el agua.
    off = lambda j: QUAY_Y - up(j["x"] + MOVE[0], j["z"] + MOVE[1]) if j["y"] < 0 else 0
    rows = [row([j["x"] + MOVE[0], j["y"] + off(j), j["z"] + MOVE[1], j["vx"], j["vy"], j["vz"], j["end"] + off(j)])[:-1] + f', {j["wide"]:.3f}, {j["more"]:.3f}]' for j in data["streams"] if mine(j) and j["x"] + MOVE[0] > 200]
    out.append(f'    # {name}\n    {{ kind = "jets", streams = [\n        ' + ",\n        ".join(rows) + ",\n    ] },")


# --- salas
def room(plan, thick, ceiling, floor):
    """Paredes, suelo y techo de una sala, en sus ejes."""
    ring = plan["walls"][0]["r"]
    pts, tall, boxes = [(ring[i], ring[i + 1]) for i in range(0, len(ring), 2)], plan["walls"][0]["h"], []
    turn = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1]))
    for (ax, az), (bx, bz) in zip(pts, pts[1:] + pts[:1]):
        long = math.hypot(bx - ax, bz - az)
        dx, dz = (bx - ax) / long, (bz - az) / long
        s = thick / 2 if turn > 0 else -thick / 2
        boxes.append(((ax + bx) / 2 + dz * s, tall / 2, (az + bz) / 2 - dx * s, long + thick, tall, thick, math.degrees(math.atan2(-dz, dx))))
    for w in plan["walls"][1:]:
        r = w["r"]
        boxes.append(((r[0] + r[2]) / 2, w["h"] / 2, (r[1] + r[5]) / 2, r[2] - r[0], w["h"], r[5] - r[1], 0))
    for (x0, z0, x1, z1), y in ((floor, -0.25), (ceiling, tall + 0.25)):
        boxes.append(((x0 + x1) / 2, y, (z0 + z1) / 2, x1 - x0 + 0.6, 0.5, z1 - z0 + 0.6, 0))
    return "\n".join(l for l in solid(boxes, (0, 0, 0)).split("\n"))


# La nave no cabe en la planta de la torre y la fachada: va 200 m por encima, donde no se ve.
NAVE, UP = (392.0, 112.0), 200.0
model("sala_catedral.glb", NAVE, UP, room(data["catedral"], 0.6, (-12, -26, 12, 26), (-12, -26, 12, 26)))
for z in (-8, 2, 12):
    light(NAVE[0], UP + 7.6, NAVE[1] + z, 900000, 26, ", always = true")
light(NAVE[0], UP + 4, NAVE[1] - 18, 500000, 18, ", always = true")
# El piso, de ático en una azotea de verdad: la terraza da al sur, a la Glorieta y al río.
FLAT, FLOOR, YAW = (292.0, 116.0), 24.0, 190.0
model("sala_piso.glb", FLAT, FLOOR, room(data["piso"], 0.12, (-4.5, -5, 8.2, 5), (-4.5, -7.9, 8.2, 5)), f", yaw_deg = {n(YAW)}")
flat = Frame(*FLAT, math.radians(YAW))
for u, v, y, lm in ((0, 1.3, 2.1, 160000), (-3.6, -3.9, 1.7, 60000), (6.3, 3.3, 2.3, 90000)):
    x, z = flat.at(u, v)
    light(x, FLOOR + y, z, lm, 9, ", always = true")
a, b = flat.at(-4.62, -1.45), flat.at(8.3, -1.45)
out.append(f'    {{ kind = "strip", from = {row(a)}, to = {row(b)}, width = 13.1, y = {n(FLOOR - 0.52)}, height = 1, finish = "sandstone" }},')

# --- focos de la fachada de la Catedral
for x, z, tx, ty, tz, lm in ((362, 104, 384, 10, 108, 5e6), (366, 124, 385, 12, 114, 5e6), (359, 113, 386, 24, 111, 7e6), (372, 78, 392, 40, 86, 9e6), (372, 78, 392, 70, 88, 9e6)):
    light(x, 1.0, z, lm, 90, f", towards = {row((tx, ty, tz))}, angle_deg = 55, color = [1, 0.8, 0.55]")

text = open(sys.argv[2]).read()
a, b = "# >>> piezas", "# <<< piezas"
head, rest = text.split(a)
open(sys.argv[2], "w").write(f"{head}{a} (tools/ciudades/murcia/piezas.py)\npieces = [\n" + "\n".join(out) + f"\n]\n{b}{rest.split(b)[1]}")
start = data["piso"]["start"]
print("piso, al entrar:", [round(v, 2) for v in flat.at(*start)], "mira a", [round(v, 2) for v in flat.at(start[0], start[1] - 5)])
print("nave, al entrar:", [NAVE[0] + data["catedral"]["start"][0], NAVE[1] + data["catedral"]["start"][1]])
