"""Pone la Catedral a su altura de verdad y cambia la cúpula de detrás de la fachada por su tambor octogonal.

    python3 catedral.py <ciudades/murcia>

Va después de `levanta.py`, una sola vez: el modelo queda marcado. Medido con `reconstructor/` sobre el modelo de
superficies de edificios del IGN (MDSnE 2,5 m, CC-BY 4.0 scne.es), con los cuerpos de `catedral.json`:

    cuerpo                 de verdad   murcia3d
    naves y crucero        22-23 m     24-26 m
    capilla de los Vélez   23 m        20 m
    cúpula de la fachada   33 m        26 m, y redonda

La forma del tambor (ojos de buey y hornacinas alternos, tejado azul, remate con cruz) se ha mirado en «La cathedrale
de murcie - panoramio (5)», de chisloup (CC BY 3.0, Wikimedia Commons). De la foto no se copia nada. Lo ancho sale de
la rejilla, así que puede fallar en un metro; los detalles son a ojo. Necesita numpy y shapely 2.1.
"""
import itertools
import json
import struct
import sys
from pathlib import Path

import numpy as np
import shapely
from shapely.geometry import Point, Polygon, box

# Metros del modelo: x al este, z al sur, y desde el suelo del juego (la Catedral pisa a -0,48).
GROUND = -0.48
FACADE = np.array([2.9, -18.3])  # punto del eje, 2 m por detrás de la fachada
AXIS = np.array([27.0, -11.0]) / np.hypot(27, 11)  # de la fachada al altar
SIDE = np.array([-AXIS[1], AXIS[0]])
# El tambor, en el centro de la cúpula que quita. En la rejilla cae 2-3 m más cerca de la plaza, pero la fachada del
# modelo es más gruesa que la de verdad y la atravesaría.
CENTRE = FACADE + AXIS * 5.0 + SIDE * 0.1
OLD_R, OLD_LOW = 6.2, 20.5  # lo que se quita de la cúpula de murcia3d: hasta dónde y desde qué alto
HALF, LIP, EIGHT, EAVE = 5.8, 6.0, 5.6, 5.9  # del centro a los lados: cuerpo, cornisa, ochavo y alero
TOWER = Polygon([(29, -53), (56, -53), (56, -85), (29, -85)])
VELEZ, VELEZ_R = np.array([76.7, -32.8]), 11.5
# De dónde a dónde se cambia el alto: (desde, tejado del modelo, tejado de verdad).
NAVES, CHAPEL = (14.0, 26.4, 23.5), (10.0, 20.5, 23.5)

STONE, PALE = (41487, 38325, 31782), (45500, 42800, 36500)
GLASS, IRON = (1611, 1881, 2242), (3773, 3567, 2386)
BLUES = ((3616, 5351, 10312), (3992, 5908, 11386), (5933, 8369, 14994), (5374, 7580, 13581))
WHITE = (40217, 41265, 41977)
METRES_PER_TILE = 2.0
SMOOTH, STONEWORK = 1, 0  # materiales del modelo: liso y sillar


def restretch(p, n, t, where, start, now, real):
    """Encoge o estira lo que pasa de `start`; por encima del tejado (pináculos) sube o baja entero."""
    y, k = p[:, 1].copy(), (real - start) / (now - start)
    inside = where & (y > start) & (y <= now)
    p[inside, 1] = start + (y[inside] - start) * k
    p[where & (y > now), 1] += real - now
    n[inside, 1] /= k
    n[inside] /= np.linalg.norm(n[inside], axis=1, keepdims=True)
    if t is not None:
        t[inside, 1] *= k
        t[inside, :3] /= np.maximum(np.linalg.norm(t[inside, :3], axis=1, keepdims=True), 1e-6)


class Pile:
    """Triángulos sueltos de un material."""

    def __init__(self):
        self.p, self.n, self.c, self.uv, self.t = [], [], [], [], []

    def add(self, points, normal, colour, along=(1, 0, 0)):
        points, normal, along = (np.asarray(v, float) for v in (points, normal, along))
        if np.dot(np.cross(points[1] - points[0], points[2] - points[0]), normal) < 0:
            points = points[::-1]
        up = np.cross(normal, along)
        self.p += list(points)
        self.n += [normal] * 3
        self.c += [(*colour, 65535)] * 3
        self.uv += [(np.dot(q, along) / METRES_PER_TILE, -np.dot(q, up) / METRES_PER_TILE) for q in points]
        self.t += [(*along, 1.0)] * 3

    def quad(self, a, b, c, d, colour, out):
        """Cuatro esquinas seguidas; `out` dice hacia qué lado mira."""
        a, b, c, d = (np.asarray(v, float) for v in (a, b, c, d))
        n = np.cross(c - a, d - b)
        n /= np.linalg.norm(n)
        n = n if np.dot(n, out) > 0 else -n
        along = b - a
        along -= n * np.dot(along, n)
        along /= np.linalg.norm(along)
        self.add([a, b, c], n, colour, along)
        self.add([a, c, d], n, colour, along)


def place(a, b, y):
    """Del tambor (a hacia el altar, b hacia el sur) al modelo."""
    q = CENTRE + AXIS * a + SIDE * b
    return np.array([q[0], y, q[1]])


def ring(radius, turn=np.pi / 8, sides=8):
    """Esquinas de un polígono con `radius` del centro a sus lados."""
    r = radius / np.cos(np.pi / sides)
    return [(r * np.cos(turn + 2 * np.pi * k / sides), r * np.sin(turn + 2 * np.pi * k / sides)) for k in range(sides)]


def walls(pile, corners, low, high, colour, top=None):
    """Paredes por las esquinas; con `top`, se inclinan hasta ese otro contorno."""
    top = top or corners
    for k in range(len(corners)):
        (a0, b0), (a1, b1) = corners[k], corners[(k + 1) % len(corners)]
        (c0, d0), (c1, d1) = top[k], top[(k + 1) % len(corners)]
        out = place((a0 + a1) / 2, (b0 + b1) / 2, 0) - place(0, 0, 0)
        pile.quad(place(a0, b0, low), place(a1, b1, low), place(c1, d1, high), place(c0, d0, high), colour, out + [0, 1e-3, 0])


def flat(pile, inner, outer, y, colour, up):
    """Franja horizontal entre dos contornos con las mismas esquinas."""
    for k in range(len(inner)):
        j = (k + 1) % len(inner)
        pile.quad(place(*inner[k], y), place(*inner[j], y), place(*outer[j], y), place(*outer[k], y), colour, (0, up, 0))


def opening(stone, smooth, p0, p1, low, high, glazed):
    """Un lado del tambor con su hueco redondo (ojo de buey) o su hornacina."""
    p0, p1 = place(*p0, 0), place(*p1, 0)
    along = (p1 - p0) / np.linalg.norm(p1 - p0)
    width, middle = np.linalg.norm(p1 - p0), (p0 + p1) / 2
    out = middle - place(0, 0, 0)
    out /= np.linalg.norm(out)
    at = lambda u, v, deep=0.0: middle + along * u + [0, v, 0] - out * deep
    y = (low + high) / 2
    if glazed:
        hole, deep = Point(0, y).buffer(1.55, 10), 0.45
    else:
        hole, deep = Point(0, y + 0.35).buffer(1.3, 10).union(box(-1.3, y - 1.75, 1.3, y + 0.35)), 0.8
    face = box(-width / 2, low, width / 2, high).difference(hole)
    for shape, pile, inset, colour in ((face, stone, 0, STONE), (hole, smooth if glazed else stone, deep, GLASS if glazed else PALE)):
        for tri in shapely.constrained_delaunay_triangles(shape).geoms:
            pile.add([at(u, v, inset) for u, v in tri.exterior.coords[:3]], out, colour, along)
    edge = list(hole.exterior.coords)
    for (u0, v0), (u1, v1) in itertools.pairwise(edge):
        inward = at(0, y) - at((u0 + u1) / 2, (v0 + v1) / 2)
        stone.quad(at(u0, v0), at(u1, v1), at(u1, v1, deep), at(u0, v0, deep), PALE, inward)
    if glazed:
        for w, h in ((0.05, 1.55), (1.55, 0.05)):  # la cruz de la ventana
            smooth.quad(at(-w, y - h, deep - 0.06), at(w, y - h, deep - 0.06), at(w, y + h, deep - 0.06), at(-w, y + h, deep - 0.06), PALE, out)


def drum():
    stone, smooth = Pile(), Pile()
    low, block, eaves, tip = (v + GROUND for v in (12.0, 24.0, 30.0, 33.2))
    square = [(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)]
    walls(stone, square, low, block, STONE)
    # Cornisa del cuerpo cuadrado, y las cuatro esquinas inclinadas que lo pasan a ocho lados.
    lip = [(a * LIP / HALF, b * LIP / HALF) for a, b in square]
    flat(stone, square, lip, block - 0.35, PALE, -1)
    walls(stone, lip, block - 0.35, block, PALE)
    eight = ring(EIGHT)
    for a, b in lip:
        near = sorted(eight, key=lambda q: np.hypot(q[0] - a, q[1] - b))[:2]
        corner, (q0, q1) = place(a, b, block), (place(*q, block + 1.1) for q in near)
        n = np.cross(q0 - corner, q1 - corner)
        n = n / np.linalg.norm(n) * np.sign(n[1])
        smooth.add([corner, q0, q1], n, PALE)
        for q, v in zip((q0, q1), near):
            # Lo que queda entre la esquina y el tambor, en vertical.
            base = place(*v, block)
            m = np.cross(base - corner, q - corner)
            outward = place(*v, 0) - place(0, 0, 0)
            m = m / np.linalg.norm(m) * (1 if np.dot(m, outward) > 0 else -1)
            stone.add([corner, base, q], m, STONE, (base - corner) / np.linalg.norm(base - corner))
    flat(stone, ring(EIGHT - 1), [tuple(np.clip((a * 3, b * 3), -LIP, LIP)) for a, b in ring(EIGHT - 1)], block, STONE, 1)
    for k in range(8):
        # Los lados rectos (hacia la fachada, el altar y las naves) llevan ventana; los de las esquinas, hornacina.
        opening(stone, smooth, eight[k], eight[(k + 1) % 8], block, eaves, glazed=k % 2 == 1)
    # Alero y tejado de tejas azules, con las limas blancas.
    eave = ring(EAVE)
    flat(stone, eight, eave, eaves - 0.3, PALE, -1)
    walls(stone, eave, eaves - 0.3, eaves, PALE)
    rows, columns = 16, 14
    point = lambda k, r, s: place(*((1 - r) * ((1 - s) * np.array(eave[k]) + s * np.array(eave[(k + 1) % 8])) + r * 0.05 * np.array(eave[k])), eaves + (tip - eaves) * r)
    for k in range(8):
        for i in range(rows):
            r0, r1 = i / rows, (i + 1) / rows
            for j in range(columns):
                s0, s1 = j / columns, (j + 1) / columns
                edge = min(s0, 1 - s1) * (1 - r0) * 4.9 < 0.12
                colour = WHITE if edge else BLUES[(i * 7 + j * 3 + k + i * j) % 4]
                smooth.quad(point(k, r0, s0), point(k, r0, s1), point(k, r1, s1), point(k, r1, s0), colour, (0, 1, 0))
    # Remate: pie, balaustre, bola y cruz.
    profile = ((0.75, 0.0), (0.75, 0.35), (0.5, 0.5), (0.5, 0.9), (0.18, 1.5), (0.14, 2.3), (0.36, 2.6), (0.42, 2.9), (0.3, 3.25), (0.05, 3.45))
    for (r0, y0), (r1, y1) in itertools.pairwise(profile):
        if y1 > y0:
            walls(smooth, ring(r0, 0), tip - 0.2 + y0, tip - 0.2 + y1, STONE, ring(r1, 0))
    top = tip + 3.2
    for a, b, y0, y1 in ((0.05, 0.05, top, top + 1.5), (0.05, 0.45, top + 0.85, top + 0.97)):
        bar = [(-a, -b), (a, -b), (a, b), (-a, b)]
        walls(smooth, bar, y0, y1, IRON)
    return {STONEWORK: stone, SMOOTH: smooth}


def main(city):
    path = city / "models" / "catedral.glb"
    data = path.read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    doc, body = json.loads(data[20:20 + size]), bytearray(data[28 + size:])
    if doc["asset"].get("extras", {}).get("medida"):
        sys.exit("Esta Catedral ya está corregida. Para repetirlo, antes levanta.py.")

    def view(i, width):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        assert a["componentType"] == 5126 and "byteStride" not in v
        return np.frombuffer(body, "<f4", a["count"] * width, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, width)

    done, removed = set(), 0
    prims = [p for m in doc["meshes"] for p in m["primitives"]]
    for prim in prims:
        a = doc["accessors"][prim["indices"]]
        assert a["componentType"] == 5125
        start = doc["bufferViews"][a["bufferView"]].get("byteOffset", 0) + a.get("byteOffset", 0)
        index = np.frombuffer(body, "<u4", a["count"], start).reshape(-1, 3)
        middle = view(prim["attributes"]["POSITION"], 3)[index].mean(1)
        plan = middle[:, [0, 2]]
        old = (np.hypot(*(plan - CENTRE).T) < OLD_R) & (middle[:, 1] > OLD_LOW) & ((plan - FACADE) @ AXIS > -0.9)
        # Los triángulos que sobran se quedan en un punto: así no se mueve nada del archivo.
        index[old] = index[old][:, :1]
        removed += old.sum()
    print("cúpula vieja:", removed, "triángulos menos")
    for prim in prims:
        at = prim["attributes"]
        if at["POSITION"] in done:
            continue
        done.add(at["POSITION"])
        p, n, t = view(at["POSITION"], 3), view(at["NORMAL"], 3), view(at["TANGENT"], 4) if "TANGENT" in at else None
        flat_ = p[:, [0, 2]].astype(float)
        along, across = (flat_ - FACADE) @ AXIS, np.abs((flat_ - FACADE) @ SIDE)
        chapel = np.hypot(*(flat_ - VELEZ).T) < VELEZ_R
        # La fachada y sus dos cupulitas se quedan como están, igual que la torre.
        front = (along < 0) | ((along < 9) & (across > 13))
        naves = ~chapel & ~front & ~shapely.contains_xy(TOWER, *flat_.T)
        restretch(p, n, t, naves, *(v + GROUND for v in NAVES))
        restretch(p, n, t, chapel, *(v + GROUND for v in CHAPEL))
        doc["accessors"][at["POSITION"]].update(min=p.min(0).tolist(), max=p.max(0).tolist())

    added = bytearray()

    def store(values, kind, code, dtype, **more):
        added.extend(b"\0" * (-(len(body) + len(added)) % 4))
        raw = np.asarray(values, dtype).tobytes()
        doc["bufferViews"].append({"buffer": 0, "byteOffset": len(body) + len(added), "byteLength": len(raw), "target": 34963 if kind == "SCALAR" else 34962})
        added.extend(raw)
        doc["accessors"].append({"bufferView": len(doc["bufferViews"]) - 1, "componentType": code, "count": len(values), "type": kind, **more})
        return len(doc["accessors"]) - 1

    for material, pile in drum().items():
        p = np.asarray(pile.p, "<f4")
        attributes = {
            "POSITION": store(p, "VEC3", 5126, "<f4", min=p.min(0).tolist(), max=p.max(0).tolist()),
            "NORMAL": store(pile.n, "VEC3", 5126, "<f4"),
            "COLOR_0": store(pile.c, "VEC4", 5123, "<u2", normalized=True),
        }
        if material == STONEWORK:
            attributes |= {"TEXCOORD_0": store(pile.uv, "VEC2", 5126, "<f4"), "TANGENT": store(pile.t, "VEC4", 5126, "<f4")}
        doc["meshes"][0]["primitives"].append({"attributes": attributes, "indices": store(np.arange(len(p)), "SCALAR", 5125, "<u4"), "material": material})
        print("tambor:", len(p) // 3, "triángulos de", doc["materials"][material]["name"])
    body = bytes(body + added)
    doc["buffers"][0]["byteLength"] = len(body)
    doc["asset"].setdefault("extras", {})["medida"] = "MDSnE 2,5 m, CC-BY 4.0 scne.es"
    text = json.dumps(doc, separators=(",", ":"), ensure_ascii=False).encode()
    text += b" " * (-len(text) % 4)
    body += b"\0" * (-len(body) % 4)
    path.write_bytes(struct.pack("<III", 0x46546C67, 2, 28 + len(text) + len(body)) + struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(body), 0x004E4942) + body)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
