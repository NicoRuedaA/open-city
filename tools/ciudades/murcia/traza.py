"""Calles, suelos, arbolado, mobiliario y paseos de los cuadrados (0,0), (0,-1) y (1,-1) de Murcia.

    python3 traza.py <plantas.json de corre.mjs> <ciudades/murcia>

Todas las medidas están tomadas sobre la ortofoto oficial (PNOA, IGN, CC BY 4.0) en EPSG:25830, la
misma cuadrícula que las plantas del Catastro (ver pnoa.py). Los nombres de las calles son los de
CartoCiudad (IGN, CC BY 4.0). El dibujo del suelo de Santo Domingo y Julián Romea es el de murcia3d
(`mapbuilder/santo_domingo.py`), medido también sobre PNOA. Necesita shapely.

Escribe streets/ y crowd/ enteros y, en scenery/, lo que va entre las marcas «traza».
"""
import json, math, sys
from pathlib import Path
from shapely.geometry import LineString, Point, Polygon, box
from shapely.ops import unary_union
from suelo import RIVERBED, WATER

data, city = json.load(open(sys.argv[1])), Path(sys.argv[2])
MX, MZ = data["move"]
houses = unary_union([Polygon([(r[i] + MX, r[i + 1] + MZ) for i in range(0, len(r), 2)]).buffer(0) for b in data["buildings"] + data["quitadas"] if b["h"] > 2.2 for r in b["r"][:1]]).buffer(0.05)
RECT = {(x, z): box(x * 256, z * 256, x * 256 + 256, z * 256 + 256) for x, z in ((0, 0), (0, -1), (1, -1))}

# --------------------------------------------------------------------- calzadas (bordillo a bordillo)
# Gran Vía Salzillo: z, bordillo oeste, bordillo este.
GRAN_VIA = [(-256, 96, 109.5), (-210, 97.8, 111.3), (-165, 99.5, 113), (-130, 103, 116.6), (-100, 106.8, 120.3), (-85, 109.3, 122.8), (-60, 114, 127.5), (-20, 119.5, 133), (0, 122.7, 136.3),
            (20, 125.3, 139), (62, 132, 145.8), (98, 137.3, 151.3), (118, 140.8, 154.3), (140, 143.5, 158)]
gran_via = Polygon([(w, z) for z, w, _ in GRAN_VIA] + [(142, 156), (140.5, 180), (139.5, 199.5), (139.5, 206), (158.5, 206), (158.5, 150)] + [(e, z) for z, _, e in reversed(GRAN_VIA)])
NORTH = [(0, 159), (10, 163), (30, 171.5), (47, 179), (57, 183.8), (70, 189.8), (84, 192.3), (104.5, 195.6), (112, 197), (128, 199.9), (136.5, 200.7), (139.5, 199.5), (158.5, 188), (169.5, 187), (176, 190.5), (182, 193.2), (190, 194.6), (200, 196), (212, 197.5), (230, 199.6), (256, 202.12)]
SOUTH = [(256, 215.93), (230, 212.7), (210, 210), (200, 208.7), (190, 207.3), (181, 206.6), (172, 207.4), (165.5, 209.2), (161.8, 212), (153.2, 213.5), (146, 211.5), (128, 211), (110, 208.5), (90, 205), (70, 201.5), (57, 199.5), (50, 198.8), (36, 201), (27, 207), (20, 211), (0, 211)]
avenue = Polygon(NORTH + SOUTH)
# Puente Viejo: barandillas de murcia3d (`puentes.ts`) y, entre ellas, aceras y calzada.
WEST, EAST = [(-280.96 + MX, 106.27 + MZ), (-270.46 + MX, 142.62 + MZ)], [(-267.72 + MX, 105.14 + MZ), (-257.48 + MX, 140.64 + MZ)]
across = lambda end, t: (WEST[end][0] + (EAST[end][0] - WEST[end][0]) * t, WEST[end][1] + (EAST[end][1] - WEST[end][1]) * t)
bridge_road = Polygon([(152, 210), (163, 210), (161.6, 214), across(0, .74), across(1, .74), across(1, .26), across(0, .26), (153.4, 216)])
tomas_maestre = Polygon([(157, 146), (163, 150.5), (168, 152.8), (199, 156), (213, 154.2), (228, 151), (229, 157), (220, 158), (205, 159.5), (192, 162), (186, 166.5), (172, 166.5), (169.5, 170), (169.5, 188), (157, 190)])
jara = Polygon([(144.5, 145.5), (122, 143.8), (104, 137.2), (92, 130.5), (80, 121), (62, 111), (46, 101), (30, 90), (14, 80), (0, 72.5), (0, 76.5), (8, 81), (24, 91), (38, 101), (47, 105.6), (60, 115), (76, 125.5), (90, 135), (103, 143.6), (114, 150.3), (137, 154.6), (143.5, 154.6)])
madre_w = Polygon([(134, 69), (110, 71.8), (92, 74.7), (79, 77), (79, 81.8), (84, 81.8), (104, 78.7), (122, 76), (136, 76)])
madre_e = Polygon([(145, 67.6), (146.9, 67.6), (148.6, 70.2), (151, 71.6), (188, 71.3), (205, 70), (230, 66.5), (240, 65.5), (240, 71), (222, 74.6), (205, 76.3), (188, 76.6), (150.8, 76.75), (149, 77.6), (148.2, 79.2), (146, 79.2)])
freneria = Polygon([(153, 121.8), (180, 122.3), (216, 123), (234, 121), (234, 124.6), (217, 126.2), (180, 125.4), (155, 125.3)])
banco_n = Polygon([(111, -164.6), (161.5, -166), (161.5, -159.3), (111, -158.3)])
banco_e = Polygon([(161.5, -214), (165, -214), (165, -176), (167.8, -160), (168.3, -126.8), (162.6, -126.8), (162.6, -160), (161.5, -166)])
banco_s = Polygon([(114, -134), (168.3, -134), (168.3, -126.9), (115, -126.9)])
ardavin = Polygon([(108, -247), (119, -244.3), (136, -236.3), (169, -220.5), (166, -216.5), (143, -227), (126, -237), (117, -239.5), (108, -239.5)])
manresa = Polygon([(98, -237), (87, -235.2), (70, -231.7), (57, -229), (57, -225.2), (70, -227.8), (88, -231.2), (98, -231.5)])
# Andrés Baquero y Alejandro Séiquer: a media distancia de las fachadas.
SEIQUER = [(454.1, -256), (454.8, -253), (463, -222), (469.1, -200), (480.8, -165), (490.1, -130), (497.6, -105), (505.6, -80), (509.4, -67.5), (511.9, -60)]
seiquer = LineString(SEIQUER).buffer(2.9, cap_style="flat", join_style="mitre")
road = unary_union([gran_via, avenue, bridge_road, tomas_maestre, jara, madre_w, madre_e, freneria, banco_n, banco_e, banco_s, ardavin, manresa, seiquer]).difference(houses.buffer(0.9))
ISLANDS = {"Isleta de la parada": [(158.7, 164.5), (161, 162.8), (163, 166), (163.4, 184.5), (158.7, 184.5)], "Isleta de Martínez Tornel": [(159.5, 193.8), (168, 193), (172, 195.2), (166, 197.2), (159.5, 197.6)],
           "Isleta del Plano norte": [(11, 175.3), (20, 174), (27, 178), (15, 178.2)], "Isleta del Plano": [(4, 185.8), (8, 184.8), (24, 187), (27, 189), (25, 190.4), (5, 188.4)], "Isleta del Plano sur": [(8, 200), (25, 199.5), (20, 203), (11, 202.4)]}
road = road.difference(unary_union([Polygon(i) for i in ISLANDS.values()]))
# El Segura entre los pretiles, 3,2 m por debajo del embarcadero: ribera norte y, de vuelta, la sur.
RIVER = [(20, 250), (50, 241), (62, 240.6), (82, 236.6), (103, 233.2), (126, 230), (143.7, 228.4), across(0, 0.0), across(0, 1.0), (183.2, 224.8), (193.1, 225.2), (207, 226.2), (219.5, 228.6), (240, 234.2), (256, 234.3), (265.27, 236.69), (284.7, 241.43), (293, 243.9), (330, 254.2), (352, 259.2), (359, 257.4), (346, 304), (318, 298), (212, 270),
         across(1, 1.0), across(1, 0.0), (148.7, 264.4), (135.3, 266.6), (95, 273.8), (60, 280), (20, 286)]
RIVER[7] = (RIVER[7][0], RIVER[7][1] + 0.6); RIVER[8] = (RIVER[8][0], RIVER[8][1] + 0.6)
river = Polygon(RIVER)

# --------------------------------------------------------------------- red de coches
NODES = {
    (0, 0): {"plano": (36, 186), "plano-70": (70, 195.6), "jara": (98, 200.5), "plano-120": (120, 204.4), "martinez-tornel": (149.5, 207.26, True), "glorieta": (178, 200.5), "glorieta-212": (212, 204), "limite-rio": (256, 209.02),
             "gran-via-plaza": (151, 152), "gran-via-118": (147.5, 118), "madre-de-dios": (140.6, 74, True), "limite-gran-via": (129.5, 0), "madre-de-dios-176": (176, 74), "madre-de-dios-206": (206, 73.1), "madre-de-dios-fondo": (234, 69.1)},
    (0, -1): {"limite-gran-via": (129.5, 0), "gran-via-60": (120.7, -60), "gran-via-112": (112.1, -112), "gran-via-165": (106.2, -165), "gran-via-210": (104.5, -210), "gran-via-norte": (102.9, -252)},
    (1, -1): dict(zip(("baquero", "pinares", "seiquer-200", "seiquer-165", "seiquer-130", "seiquer-105", "seiquer-80", "cetina"), SEIQUER[1:-1])),
}
# La avenida del río y la Gran Vía siguen en el cuadrado de al lado: mismos carriles y, en city.toml, un [[link]] entre los dos nudos.
STREETS = {
    (0, 0): [("Plano de San Francisco y avenida Teniente Flomesta", ["plano", "plano-70", "jara", "plano-120", "martinez-tornel", "glorieta", "glorieta-212", "limite-rio"], [0, 3, 3, 3, 12, 3, 3, 3], [1.6, 4.2], 11),
             ("Gran Vía Salzillo", ["martinez-tornel", "gran-via-plaza", "gran-via-118", "madre-de-dios", "limite-gran-via"], [31, 3, 3, 9, 3], [1.8, 5.0], 11),
             # Con un carril por sentido, es la que deja pasar del carril interior de la Gran Vía al exterior.
             ("Calle Madre de Dios", ["madre-de-dios", "madre-de-dios-176", "madre-de-dios-206", "madre-de-dios-fondo"], [12, 3, 3, 0], [1.3], 7)],
    (0, -1): [("Gran Vía Salzillo, norte", ["limite-gran-via", "gran-via-60", "gran-via-112", "gran-via-165", "gran-via-210", "gran-via-norte"], [3, 3, 3, 3, 3, 0], [1.8, 5.0], 11)],
    (1, -1): [("Calles Andrés Baquero y Alejandro Séiquer", list(NODES[(1, -1)]), [0, 3, 3, 3, 3, 3, 3, 0], [1.45], 7)],
}
CROSSINGS = {(0, 0): [[132, 200.2, 136.6, 211.2], [201.5, 195.9, 206.6, 209.6], [140, 177, 158.7, 183.2], [133, 66.6, 148.2, 70.6], [48.5, 179.4, 53.5, 198.9]], (0, -1): [[119.2, -23.4, 133, -19.4], [97.8, -187.4, 112.4, -183], [95.6, -241.6, 110.2, -237.6], [112.6, -165.2, 119, -157.8], [115.6, -134.4, 121.5, -126.5]], (1, -1): []}
BUS = {(0, 0): [("Gran Vía Salzillo", 2, False, (154.7, 104))], (0, -1): [("Gran Vía Salzillo, norte", 0, False, (131.7, -46)), ("Gran Vía Salzillo, norte", 3, True, (96.3, -192))], (1, -1): []}

n = lambda v: f"{v:.2f}".rstrip("0").rstrip(".") or "0"
row = lambda vs: "[" + ", ".join(n(v) for v in vs) + "]"
pts = lambda ps: "[" + ", ".join(row(p) for p in ps) + "]"
parts = lambda g: [p for p in getattr(g, "geoms", [g]) if p.geom_type == "Polygon" and p.area > 0.05]


def ring(p, tol=0.05):
    r = list(p.simplify(tol).exterior.coords)[:-1]
    out = [q for i, q in enumerate(r) if math.dist(q, r[i - 1]) > 0.06]
    return out if Polygon(out).exterior.is_ccw else out[::-1]


def whole(p):
    """Parte un polígono con agujeros en trozos sin ellos."""
    if not p.interiors:
        return [p]
    x = p.interiors[0].centroid.x
    a, b, c, d = p.bounds
    return [w for half in (box(a - 1, b - 1, x, d + 1), box(x, b - 1, c + 1, d + 1)) for q in parts(p.intersection(half)) for w in whole(q)]


for key, rect in RECT.items():
    name = f"d{key[0]}_{key[1]}"
    walk = rect.difference(road)
    blocks = [(f"Manzana {i + 1}", ring(q)) for i, p in enumerate(sorted(parts(walk), key=lambda p: -p.area)) if p.area > 1.5 for q in whole(p)]
    out = [f"# Calles de Murcia (distrito {key[0]}, {key[1]}). Las escribe tools/ciudades/murcia/traza.py con medidas de la foto aérea oficial (PNOA, IGN);", "# los nombres son los de CartoCiudad (IGN). Un nudo que se llama igual en dos distritos es el mismo: por ahí pasan los coches.", ""]
    out.append(f"crossings = [{', '.join(row(c) for c in CROSSINGS[key])}]\n")
    for i, at in NODES[key].items():
        out.append(f'[[node]]\nid = "{i}"\nat = {row(at[:2])}' + ("\nlights = true" if len(at) > 2 else "") + "\n")
    for s, through, stop, lanes, speed in STREETS[key]:
        out.append(f'[[street]]\nname = "{s}"\nthrough = {json.dumps(through)}\nstop_before = {json.dumps([float(v) for v in stop])}\nlanes = {json.dumps([float(v) for v in lanes])}\nspeed = {speed:.1f}\n')
    for s, sec, back, at in BUS[key]:
        out.append(f'[[bus_stop]]\nstreet = "{s}"\nsection = {sec}\nbackwards = {str(back).lower()}\nat = {row(at)}\n')
    for b, corners in blocks:
        out.append(f'[[block]]\nname = "{b}"\ncorners = [{", ".join(row([*c, 0, 0]) for c in corners)}]\n')
    (city / "streets").mkdir(exist_ok=True)
    (city / f"streets/{name}.toml").write_text("\n".join(out))
    print(name, len(blocks), "manzanas")

# --------------------------------------------------------------------- suelos
open_ = unary_union(list(RECT.values())).difference(road.buffer(0.35)).difference(houses).difference(river.buffer(0.5))
flip = lambda ps: Polygon([(x + MX, MZ - y) for x, y in ps]).buffer(0)
SQUARE = unary_union([flip(p) for p in ([(-104, 354), (-113, 400), (-113, 409.5), (-10, 409.5), (-10, 370.5), (-28, 364), (-85, 343.5)], [(-104.5, 353), (-95, 318), (-83, 318), (-84, 345)], [(-104, 350), (-92, 346), (-92, 360), (-104, 358), (-156.5, 354), (-156.5, 341)], [(-97, 320), (-97, 312), (-52, 316.5), (-50, 324)])])
ROMEA = flip([(-240, 312), (-238, 336), (-237, 362), (-156.5, 362), (-156.5, 317), (-175, 314), (-196, 318), (-232, 326), (-234.5, 312)])
SIDES = unary_union([flip(p) for p in ([(-229, 357), (-229, 376), (-214, 376), (-215.5, 357)], [(-178.5, 357), (-177, 376), (-163, 376), (-163, 357)])])
NODE, STEP, EDGE = (-214.6 + MX, MZ - 338.6), 17.6, (-197.3 + MX, MZ - 391.7)
TRAPERIA = LineString([(342, -204), (343.5, -199), (353, -160), (361, -122), (365, -100), (369, -82), (374, -60), (381.5, -30), (390, 0)]).buffer(5.5, cap_style="flat")
PLATERIA = LineString([(256, -92), (283, -101), (300, -105), (322, -112), (357, -121), (364, -123)]).buffer(5, cap_style="flat")
BARTOLOME = Polygon([(284, -60), (312, -68), (343, -68), (343, -50), (300, -44), (299, -33), (288, -33)])
CATALINA, FLORES = Polygon([(30, -27), (54, -25), (77, -21), (81, -8), (71, 8), (30, 9)]), Polygon([(5, 9), (30, 9), (41, 9), (46, 47), (36, 52), (8, 62), (0, 50), (0, 20)])
SAN_PEDRO, PROMENADE = Polygon([(0, 55), (10, 60), (17, 77), (0, 71)]), Polygon([(50, 199.5), (57, 200.2), (120, 212), (139, 212.3), (139, 217.5), (120, 219), (60, 222), (44, 222), (22, 214), (28, 208)])
BED = Polygon([(59, 201.4), (90, 206.7), (119.5, 211.6), (119.5, 213.2), (60, 209.6)])
GARDEN = Polygon([(171, 169.4), (187, 168.2), (193, 164.6), (206, 162), (219, 160.6), (222.5, 168), (221.5, 181), (189, 181.5), (186, 190), (178, 189.4), (171, 186.4)])
GARDEN_TILE = Polygon([(189, 181.8), (222, 181.4), (222, 191), (203, 191), (202, 187.6), (189, 187)])
FORECOURT = box(113.5, -157.8, 129, -134.5)
ISABEL = Polygon([(50, -178), (90, -178), (98.5, -172), (99, -132), (106, -92.5), (50, -89)])
LAWNS = [box(66, -171, 78.5, -136), box(66, -124, 72.5, -98), box(90, -170, 96.5, -132)]
floors, taken = [], Polygon()


def lay(finish, shape, top=0.012):
    global taken
    g = shape.intersection(open_).difference(taken)
    for p in parts(g):
        if p.area > 0.4:
            floors.extend((finish, w, top) for w in whole(p.simplify(0.04)))
    taken = taken.union(shape.buffer(0.001))


ground = open_.intersection(ROMEA)
lines = [LineString([(NODE[0] + k * STEP - 60, NODE[1] - 60 * w), (NODE[0] + k * STEP + 60, NODE[1] + 60 * w)]).buffer(0.2, cap_style="flat") for k in range(-8, 9) for w in (1, -1)]
arc = Point(EDGE).buffer(50, 64).difference(Point(EDGE).buffer(48.85, 64)).intersection(box(205, -235, 269, -210))
lay("white", unary_union([*lines, arc]).intersection(ground))
lay("stone", ROMEA)
lay("dark_tile", SIDES)
lay("slate", TRAPERIA.union(PLATERIA))
lay("tile", SQUARE)
lay("stone", BARTOLOME); lay("stone", CATALINA); lay("slate", FLORES); lay("stone", SAN_PEDRO)
lay("soil", BED); lay("stone", PROMENADE); lay("soil", GARDEN); lay("tile", GARDEN_TILE); lay("stone", FORECOURT)
for l in LAWNS:
    lay("soil", l)
lay("soil", box(225, 180.5, 235, 188))
lay("stone", ISABEL)

# --------------------------------------------------------------------- lo que hay encima
free = open_.buffer(-0.35)
# Lo alto pide 1,6 m de bordillo (`Piece::rooted`).
wide = free.intersection(unary_union(list(RECT.values())).difference(road.buffer(1.66)).difference(river.buffer(1.66)))
TALL = ("ficus", "plane_tree", "palm", "mast_lamp", "planter")
things = []
add = lambda at, text: things.append((at, text))


def settle(kind, x, z):
    room = wide if kind in TALL else free
    if room.contains(Point(x, z)):
        return x, z
    for k in range(1, 13):
        for a in range(24):
            q = x + k * 0.25 * math.cos(a * math.pi / 12), z + k * 0.25 * math.sin(a * math.pi / 12)
            if room.contains(Point(q)):
                return q


def put(kind, x, z, extra=""):
    at = settle(kind, x, z)
    if at:
        add(at, f'{{ kind = "{kind}", at = {row(at)}{extra} }}')
    else:
        print("  sin sitio:", kind, round(x, 1), round(z, 1))



# Árboles, uno a uno, sobre la foto: x, z y radio de copa. La especie es la de las fotos de la zona en murcia3d cuando la dice, y si no, la más parecida de las tres que tiene el juego.
FICUS = [(178, 173, 10), (203, 170, 12), (213, 174, 8), (184, 185.5, 5), (189, 214, 8.5), (212, 216, 8), (252, 219, 6.5), (15, 224, 8), (26, 225, 8.5), (36, 227, 8.5), (47, 229, 8.5), (58, 228.5, 8.5), (69, 227, 9), (80, 225, 9), (90, 225, 8), (102, 223, 5), (111, 220.5, 5), (118, 219.5, 4), (33, 206, 7), (43, 206, 5.5), (12, 243, 9), (71, 206.5, 4), (81, 208, 4.5)]
PLANES = [(239, 219, 6), (94.6, -207, 3.6), (94.4, -199, 3.6), (94.6, -191, 3.6), (96.2, -174, 5), (97, -164, 5), (97.4, -154, 5), (97.6, -144, 5), (98.6, -134, 5), (100, -123, 5), (102.4, -113, 5.5), (104, -103, 5), (208, -247, 5), (212, -235, 5), (206, -240, 4.5), (264, -243, 5), (262, -233, 4.5), (266, -251, 5), (56, -172, 4), (84.5, -176, 3.5), (63, -103, 4.5), (56, -130, 4), (73, -122, 4), (54, -21, 5), (62, -14, 4.5), (72, -17, 5), (75, -9, 4), (60, 2, 4), (68, 1.5, 4), (341, -239.5, 5.5), (376, -252, 5), (383, -247, 5), (374, -241, 3)]
SMALL = [(x, z, 2.1) for x in (68.5, 75.6) for z in (-163, -151, -141)] + [(213, -207.6, 1.3), (216.5, -207, 1.3), (223, -206, 1.3), (226.5, -205.4, 1.3), (230, -205, 1.3), (233, -204.6, 1.3), (236, -204.4, 1.3)]
PALMS = [(161, 181.5, 9), (174, 187.4, 10), (208.5, 165, 11), (50, 208.6, 8), (53, 208.4, 7.5), (68, 206.4, 6), (78, 207.6, 6.5), (88, 208.8, 6), (99, 210.4, 6), (108, 211.8, 6)]
for i, (x, z, r) in enumerate(FICUS):
    put("ficus", x, z, f", variant = {i % 3}, scale = {n(min(2.3, r / 4.8))}")
for i, (x, z, r) in enumerate(SMALL):
    put("ficus", x, z, f", variant = {i % 3}, scale = {n(min(2.3, r / 4.8))}")
for i, (x, z, r) in enumerate(PLANES):
    put("plane_tree", x, z, f", height = {n(max(5, r * 2.3))}")
for x, z, h in PALMS:
    put("palm", x, z, f", height = {n(h)}")
OAK = {1: "palm", 2: "plane_tree", 13: "plane_tree", 9: "ficus", 0: "ficus", 10: "ficus", 7: "ficus"}
for x, z, kind, size, tall in data.get("planted", []):
    x, z = x + MX, z + MZ
    if kind in OAK and any(r.contains(Point(x, z)) for r in RECT.values()) and all(math.dist((x, z), t[0]) > 2.5 for t in things):
        k = OAK[kind]
        put(k, x, z, f", height = {n(7 * size * tall)}" if k != "ficus" else f", scale = {n({9: 1.0, 0: .3, 10: .28, 7: .3}[kind] * size)}")

def mid(v, guess, across_x=True):
    """Hueco libre entre fachadas que contiene `guess`: principio y fin."""
    line = LineString([(guess - 40, v), (guess + 40, v)] if across_x else [(v, guess - 40), (v, guess + 40)]).difference(houses)
    for g in getattr(line, "geoms", [line]):
        a, b = sorted(c[0 if across_x else 1] for c in (g.coords[0], g.coords[-1]))
        if a <= guess <= b:
            return a, b


# Farolas altas en las calles con coches y bajas en lo peatonal; bancos, papeleras y bolardos.
def along(line, step, start=0.0):
    l = LineString(line)
    s = start
    while s < l.length:
        p, q = l.interpolate(s), l.interpolate(min(s + 0.5, l.length))
        yield p.x, p.y, math.atan2(q.y - p.y, q.x - p.x)
        s += step


for side, off, start in ((1, -1.8, 9), (2, 1.8, 23)):
    for x, z, _ in along([(g[side] + off, g[0]) for g in GRAN_VIA], 28, start):
        # La que caería en la boca de Madre de Dios va en la esquina.
        put("mast_lamp", *((151, 69.3) if side == 2 and 70 < z < 78 else (x, z)))
for line, start in (([(x, z - 1.8) for x, z in NORTH[4:11]], 10), ([(x, z + 1.8) for x, z in SOUTH[10:18][::-1]], 24), ([(x, z - 1.8) for x, z in NORTH[14:]], 8), ([(x, z + 1.8) for x, z in SOUTH[:6]], 12)):
    for x, z, _ in along(line, 28, start):
        put("mast_lamp", x, z)
LAMPS = [*[(mid(z, x)[0] + 0.5, z) for x, z in ((347, -184), (353.6, -150), (362, -112), (372, -70), (383, -26))], *[(x, z) for x, z in ((292, -100.5), (330, -111.5), (300, -48.5), (322, -55), (212, -214), (228, -212), (246, -231), (300, -232.5), (346, -232), (362, -238), (420, -207.5), (440, -213.5), (418, -160), (424, -133), (60, -128), (60, -150), (62, -166), (72, -130), (80, -110), (44, -14), (58, -7), (24, 20), (34, 33), (24, 44), (6, 57), (80, 100), (200, -170), (242, -172), (198, -140), (244, -130), (196, -200), (174, -90), (205, -60), (216, 20), (247, 90), (232, 60), (196, 188.5), (214, 188.5), (70, 214.5), (100, 215.5), (125, 215.5), (96, -150))]]
for x, z in LAMPS:
    put("lamp", x, z)
BENCHES = [(61.5, -160, 90), (61.5, -148, 90), (61.5, -118, 90), (61.5, -110, 90), (80, -128, 0), (50, -10, 0), (56, -4, 0), (66, -6, 90), (208, -221.5, 45), (262, -224, 0), (240, -228, 0), (350, -236, 20), (366, -244, 20), (290, -54, -15), (312, -52, -15), (66, 213, 5), (82, 214.2, 5), (98, 215, 5), (112, 216, 5), (132, 215.4, 0), (192, 184.5, 0), (206, 184.5, 0), (218, 186.5, 0)]
for x, z, a in BENCHES:
    put("bench", x, z, f", yaw_deg = {n(a)}" if a else "")
for x, z in ((63, -155), (63, -114), (53, -7), (210, -224), (264, -226), (352, -233), (302, -51.5), (74, 213.6), (106, 215.6), (199, 184.5), (345, -178), (366, -92), (138, 110), (147.5, 60), (113, -56), (133.5, -40), (95.2, -224), (113, -196)):
    put("bin", x, z)
for a, b, k in (((144.8, 144.4), (144.8, 145.2), 1), ((147.6, 70.6), (147.6, 71), 1), ((337.6, -201), (348.6, -201.8), 5), ((359.6, -119.2), (365, -121), 3), ((229.8, 150.6), (229.8, 157), 4), ((240.8, 65.6), (240.8, 71), 4), ((234.8, 121), (234.8, 124.6), 3)):
    for i in range(k):
        t = i / max(1, k - 1)
        put("bollard", a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
# Terrazas: donde la foto las enseña (Julián Romea, Santo Domingo, Santa Isabel, San Bartolomé).
for x0, z0, nx, nz, d, a in ((241.5, -212, 3, 3, 2.9, 0), (251.5, -212, 3, 3, 2.9, 0), (201, -230, 3, 2, 2.8, 0), (354, -241, 4, 2, 2.9, 20), (52.5, -99, 2, 3, 2.8, 0), (318, -59.5, 4, 1, 3, 0), (40, -11, 3, 2, 2.8, 0)):
    for i in range(nx):
        for j in range(nz):
            put("terrace", x0 + i * d, z0 + j * d, f", yaw_deg = {n(a + 45 * ((i + j) % 2))}, umbrella = true")
put("bus_shelter", 160.9, 174, ", yaw_deg = 90")
for x, z, a in ((154.7, 104, 90), (131.7, -46, 90), (96.3, -192, -90)):
    put("bus_shelter", x, z, f", yaw_deg = {a}")
# Pérgolas de Santa Isabel: postes y vigas blancas.
fixed = []
for x0, x1, z0, z1 in ((81, 88, -168, -133), (85, 91.6, -124, -96)):
    k = round((z1 - z0) / 5)
    for i in range(k + 1):
        z = z0 + (z1 - z0) * i / k
        fixed.append(((x0, z), f'{{ kind = "block", center = [{n((x0 + x1) / 2)}, 3.35, {n(z)}], size = [{n(x1 - x0 + .6)}, 0.18, 0.14], finish = "white" }}'))
        for x in (x0, x1):
            fixed.append(((x, z), f'{{ kind = "block", center = [{n(x)}, 1.63, {n(z)}], size = [0.16, 3.26, 0.16], finish = "white" }}'))
    for j in range(5):
        x = x0 + (x1 - x0) * j / 4
        fixed.append(((x, z0), f'{{ kind = "block", center = [{n(x)}, 3.5, {n((z0 + z1) / 2)}], size = [0.12, 0.12, {n(z1 - z0 + .6)}], finish = "white" }}'))
# Setos y matas de los jardines; el sitio de cada mata sale de sus coordenadas, siempre el mismo.
green = []


def bushes(shape, step):
    a, b, c, d = shape.bounds
    room = shape.buffer(-0.5).intersection(free).difference(unary_union([Point(at).buffer(1.5) for at, _ in things]))
    for i in range(int((c - a) / step) + 1):
        for j in range(int((d - b) / step) + 1):
            h = math.sin(i * 12.99 + j * 78.23 + a) * 43758.5
            x, z = a + (i + 0.5 * (j % 2) + 0.35 * (h % 1)) * step, b + (j + 0.35 * (h * 7 % 1)) * step
            if room.contains(Point(x, z)):
                green.append(((x, z), f'{{ kind = "bush", at = {row((x, z))}, variant = {int(h * 3) % 2}, yaw_deg = {int(h % 360)} }}'))


def hedge(a, b, width, height, species="dark"):
    if free.contains(LineString([a, b]).buffer(width / 2)):
        green.append((a, f'{{ kind = "hedge", from = {row(a)}, to = {row(b)}, width = {n(width)}, height = {n(height)}, species = "{species}" }}'))
    else:
        print("  sin sitio: seto", a, b)


bushes(GARDEN, 2.9); bushes(BED, 2.2); bushes(box(225, 180.5, 235, 188), 1.7)
for l in LAWNS:
    bushes(l, 2.4)
hedge((214, 194.4), (223, 195.2), 3, 1.2); hedge((224.6, 195.4), (232.6, 196), 3, 1.2)
for x0, z0, x1, z1 in (l.bounds for l in LAWNS[:2]):
    for a, b in (((x0, z0), (x1, z0)), ((x1, z0), (x1, z1)), ((x1, z1), (x0, z1)), ((x0, z1), (x0, z0))):
        hedge(a, b, 0.5, 0.6, "green")
# Tablero del Puente Viejo: calzada y dos aceras, sobre los arcos de murcia3d.
deck = []
for t0, t1, top, finish in ((0.0, 0.26, 0.0, "pavement"), (0.26, 0.74, -0.06, "asphalt"), (0.74, 1.0, 0.0, "pavement")):
    a, b, wide = across(0, (t0 + t1) / 2), across(1, (t0 + t1) / 2), math.dist(across(0, t0), across(0, t1))
    d = (b[0] - a[0]) / math.dist(a, b), (b[1] - a[1]) / math.dist(a, b)
    a, b = (a[0] - d[0] * 0.2, a[1] - d[1] * 0.2), (b[0] + d[0] * 1.2, b[1] + d[1] * 1.2)
    deck.append(f'{{ kind = "strip", from = {row(a)}, to = {row(b)}, width = {n(wide + 0.02)}, y = {n(top - 0.175)}, height = 0.35, finish = "{finish}" }}')

# Juntas de dilatación: tapan el canto del hueco donde empieza y acaba el tablero.
for end, sign in ((0, 1), (1, -1)):
    a, b = across(end, 0.24), across(end, 0.76)
    a, b = (a[0], a[1] + (0.6 if end == 0 else 0)), (b[0], b[1] + (0.6 if end == 0 else 0))
    deck.append(f'{{ kind = "strip", from = {row(a)}, to = {row(b)}, width = 0.4, y = -0.02, height = 0.06, finish = "iron" }}')

for key, rect in RECT.items():
    name = f"d{key[0]}_{key[1]}"
    mine = lambda p: rect.contains(Point(p)) or (rect.distance(Point(p)) < 0.01 and key == (0, 0))
    groups = [("Suelos", [f'{{ kind = "paving", corners = {pts(ring(w.intersection(rect) if w.intersection(rect).geom_type == "Polygon" else w, 0.03))}, top = {t}, thickness = 0.05, finish = "{f}" }}' for f, w0, t in floors for w in parts(w0.intersection(rect)) if w.area > 0.4]),
              ("Árboles, farolas y bancos", [t for at, t in things if mine(at)]), ("Setos y matas", [t for at, t in green if mine(at)]), ("Pérgolas", [t for at, t in fixed if mine(at)])]
    head = f"# Lo que hay colocado en el distrito {key[0]}, {key[1]} de Murcia. Lo de entre marcas lo escriben los programas de\n# tools/ciudades/murcia: traza.py, choques.py y monta.py.\n"
    if key == (0, 0):
        groups.append(("Tablero del Puente Viejo", deck))
        # Donde murcia3d no tiene balaustrada, un pretil: del río no se sale si no es por el embarcadero.
        edge = [(85, 234.7), (62, 239.3), (50, 239.7), (20, 248.5), (19.7, 286.3), (60, 280.6), (95, 275.2)], [(219.5, 227), (240, 234)], [(212, 270), (across(1, 1.0)[0] + 0.3, across(1, 1.0)[1] + 0.2)]
        wall = [f'{{ kind = "strip", from = {row(a)}, to = {row(b)}, width = 0.45, y = 0.5, height = 1, finish = "sandstone" }}' for e in edge for a, b in zip(e, e[1:])]
        groups.append(("Río", [f'{{ kind = "water", corners = {pts(RIVER)}, y = {n(WATER)}, look = "river" }}', *wall]))
        head += f'\n# El Segura, 3,2 m por debajo del embarcadero, con un solo hueco para los dos cuadrados.\n[[hollow]]\ncorners = {pts(RIVER)}\nfloor = {n(RIVERBED)}\nwall = "sandstone"\n'
    body = "\n".join(f'[[group]]\nname = "{g}"\npieces = [\n' + "".join(f"    {p},\n" for p in ps) + "]\n" for g, ps in groups if ps)
    (city / "scenery").mkdir(exist_ok=True)
    (city / f"scenery/{name}.toml").write_text(f"{head}\n# >>> traza (tools/ciudades/murcia/traza.py)\n{body}# <<< traza\n\n# >>> choques\n# <<< choques\n\n# >>> modelos\n# <<< modelos\n")
    print(name, {g: len(p) for g, p in groups})

# --------------------------------------------------------------------- gente
def loop(ps, half=0.75):
    """Ida y vuelta por los dos lados de una línea."""
    l = LineString(ps)
    a, b = l.parallel_offset(half, "left"), l.parallel_offset(half, "right")
    a, b = list(a.coords), list(b.coords)
    return a + (b if math.dist(a[-1], b[0]) < math.dist(a[-1], b[-1]) else b[::-1])


def kerb(z, side):
    for (z0, w0, e0), (z1, w1, e1) in zip(GRAN_VIA, GRAN_VIA[1:]):
        if z0 <= z <= z1:
            t = (z - z0) / (z1 - z0)
            return w0 + (w1 - w0) * t if side < 0 else e0 + (e1 - e0) * t


pavement = lambda z0, z1, side: loop([(kerb(z, side) + side * 1.65, z) for z in [z0 + (z1 - z0) * k / 6 for k in range(7)]], 0.65)


def middle(ps, half, step=4):
    """Por el centro de una calle peatonal: a media distancia de las fachadas, sin entrar en las bocacalles."""
    l, out = LineString(ps), []
    for k in range(int(l.length / step) + 1):
        x, z = l.interpolate(k * step).coords[0]
        a, b = mid(z, x) or (x, x)
        out.append(((max(a, x - 3.1) + min(b, x + 3.1)) / 2, z))
    return loop(LineString(out).simplify(0.15).coords, half)


ROUTES = {
    (0, 0): [("Gran Vía, poniente, norte", 5, pavement(4, 64, -1)), ("Gran Vía, poniente, sur", 5, pavement(85, 128, -1)), ("Gran Vía, levante, norte", 5, pavement(4, 66, 1)), ("Gran Vía, levante, sur", 4, pavement(82, 118, 1)),
             ("Martínez Tornel", 8, [(190, 184.6), (204, 185), (220, 186), (221.6, 178), (223.6, 165), (223.6, 178), (222.6, 188.6), (204, 189.6), (192, 185.8)]), ("Paseo del Malecón al puente", 8, [(48, 212), (62, 212), (100, 214.6), (136, 214.4), (136, 216.4), (100, 217), (62, 214.6), (48, 214)]), ("Plaza de las Flores", 6, [(30, 12), (34, 26), (38, 40), (41, 52), (39, 52), (35, 40), (32, 26), (28, 14)])],
    (0, -1): [("Santa Isabel", 9, [(58, -168), (63, -150), (63, -128), (60, -112), (56, -96), (58, -112), (61, -128), (61, -150), (56, -166)]), ("Plaza de Julián Romea", 10, [(214, -230), (232, -232), (250, -230), (250, -219), (236, -215), (220, -213), (212, -218)]), ("Gran Vía norte, levante", 9, pavement(-205, -6, 1)), ("Gran Vía norte, poniente", 9, pavement(-205, -6, -1)), ("Santa Catalina", 7, [(48, -16), (64, -20), (70, -8), (56, -2), (44, -3)])],
    (1, -1): [("Trapería", 14, middle([(344, -200), (347.2, -184), (351.5, -160), (353.6, -150), (360, -124), (365.6, -100), (369.6, -82), (372.5, -70), (375, -60), (377.9, -48), (383, -30), (385.4, -14), (388.9, -3)], 0.6)), ("Santo Domingo", 9, [(336, -228), (346, -232), (362, -240), (372, -246), (356, -246), (342, -246), (334, -240)]),
              ("Platería", 6, loop([(259, -92.4), (270, -95.4), (283, -99.4), (292, -101.4), (300, -103.4), (311, -106.4), (322, -110.2), (333, -113.5), (345, -117.1), (354, -119.7)], 0.7)), ("San Bartolomé", 5, [(290, -48), (312, -54), (332, -60), (312, -55.4), (290, -49.6)])],
}
walkable = unary_union(list(RECT.values()) + [box(256, 0, 512, 256)]).difference(houses)
for key, routes in ROUTES.items():
    out = [f"# Por dónde pasea la gente (distrito {key[0]}, {key[1]}). Lo escribe tools/ciudades/murcia/traza.py.\n"]
    for r, walkers, ps in routes:
        dry = road.difference(unary_union([box(*c) for c in CROSSINGS[key]]))
        bad = [(round(p[0], 1), round(p[1], 1)) for p, q in zip(ps, ps[1:] + ps[:1]) if not walkable.contains(LineString([p, q])) or dry.intersects(LineString([p, q]).buffer(0.2))]
        if bad:
            print("  paseo que pisa casa o calzada:", r, bad)
        out.append(f'[[route]]\nname = "{r}"\nwalkers = {walkers}\npoints = {pts(ps)}\n')
    (city / "crowd").mkdir(exist_ok=True)
    (city / f"crowd/d{key[0]}_{key[1]}.toml").write_text("\n".join(out))
