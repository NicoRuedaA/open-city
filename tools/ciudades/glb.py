"""Mallas con material y color por vértice, y su escritura en .glb (glTF 2.0 binario)."""
import json, struct
import numpy as np


class Mesh:
    """Triángulos sueltos de un material; cada llamada añade vértices propios."""

    def __init__(self):
        self.p, self.n, self.u, self.c, self.i, self.k = [], [], [], [], [], 0

    def add(self, pos, nor, uv, col, idx):
        pos = np.asarray(pos, np.float32).reshape(-1, 3)
        m = len(pos)
        self.p.append(pos)
        self.n.append(np.broadcast_to(np.asarray(nor, np.float32), (m, 3)))
        self.u.append(np.broadcast_to(np.asarray(uv, np.float32), (m, 2)))
        self.c.append(np.broadcast_to(np.asarray(col, np.float32), (m, 3)))
        self.i.append(np.asarray(idx, np.uint32).reshape(-1) + self.k)
        self.k += m

    def quad(self, a, b, c, d, col, uv=((0, 0), (1, 0), (1, 1), (0, 1))):
        """Cuatro esquinas en sentido antihorario vistas de frente."""
        a, b, c, d = (np.asarray(v, float) for v in (a, b, c, d))
        n = np.cross(b - a, d - a)
        n = n / max(np.linalg.norm(n), 1e-9)
        self.add([a, b, c, d], n, uv, col, [0, 1, 2, 0, 2, 3])

    def box(self, center, size, col, yaw=0.0, bottom=False):
        """Caja girada `yaw` radianes, como gira un modelo en el juego."""
        cx, cy, cz = center
        hx, hy, hz = (s / 2 for s in size)
        s, c = np.sin(yaw), np.cos(yaw)
        at = lambda x, y, z: (cx + x * c + z * s, cy + y, cz + z * c - x * s)
        v = [at(x, y, z) for y in (-hy, hy) for x, z in ((-hx, -hz), (hx, -hz), (hx, hz), (-hx, hz))]
        for a, b in ((0, 1), (1, 2), (2, 3), (3, 0)):
            self.quad(v[b], v[a], v[a + 4], v[b + 4], col)
        self.quad(v[7], v[6], v[5], v[4], col)
        if bottom:
            self.quad(v[0], v[1], v[2], v[3], col)


def readable_colors(src, dst):
    """Copia un modelo; si pinta con colores de tres decimales, que el juego no lee, los pasa a cuatro enteros."""
    b = src.read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    g, blob = json.loads(b[20:20 + n]), bytearray(b[28 + n:])
    todo = {p["attributes"]["COLOR_0"] for m in g["meshes"] for p in m["primitives"] if "COLOR_0" in p["attributes"]}
    todo = [g["accessors"][k] for k in sorted(todo) if g["accessors"][k]["componentType"] == 5126 and g["accessors"][k]["type"] == "VEC3"]
    if not todo:
        dst.write_bytes(b)
        return
    for a in todo:
        v = g["bufferViews"][a["bufferView"]]
        step, at = v.get("byteStride", 12), v.get("byteOffset", 0) + a.get("byteOffset", 0)
        c = np.array([np.frombuffer(blob, "<f4", 3, at + step * i) for i in range(a["count"])])
        c = np.column_stack([np.clip(c, 0, 1) * 65535 + 0.5, np.full(len(c), 65535)]).astype("<u2")
        blob.extend(b"\0" * (-len(blob) % 4))
        g["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": c.nbytes})
        blob.extend(c.tobytes())
        for k in ("min", "max", "byteOffset"):
            a.pop(k, None)
        a.update(bufferView=len(g["bufferViews"]) - 1, componentType=5123, type="VEC4", normalized=True)
    g["buffers"][0]["byteLength"] = len(blob)
    pack(dst, g, blob)


def erase(path, gone):
    """Quita de un modelo, ya copiado, los rótulos de marcas: los triángulos y también sus datos.

    `gone`: por cada material, `None` si se va entero, o la caja (mínimo, máximo), en metros del modelo,
    de la que se quitan sus triángulos. Si algo de la lista no aparece, se para.
    """
    b = path.read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    g, blob = json.loads(b[20:20 + n]), b[28 + n:]

    def read(k):
        a = g["accessors"][k]
        v = g["bufferViews"][a["bufferView"]]
        kind = np.dtype({5126: "<f4", 5125: "<u4", 5123: "<u2", 5121: "u1"}[a["componentType"]])
        size = {"VEC4": 4, "VEC3": 3, "VEC2": 2, "SCALAR": 1}[a["type"]]
        at, step = v.get("byteOffset", 0) + a.get("byteOffset", 0), v.get("byteStride") or kind.itemsize * size
        return np.ndarray((a["count"], size), kind, blob, at, (step, kind.itemsize)).copy()

    names, found = [m["name"] for m in g["materials"]], dict.fromkeys(gone, 0)
    out, views, acc, copied = bytearray(), [], [], {}

    def put(k, d=None):
        """Escribe los datos `d` con el formato del accesor `k`; sin `d`, los suyos, una sola vez."""
        if d is None and k in copied:
            return copied[k]
        old, whole = g["accessors"][k], d is None
        d = read(k) if whole else d
        out.extend(b"\0" * (-len(out) % 4))
        view = {"buffer": 0, "byteOffset": len(out), "byteLength": d.nbytes}
        views.append(view | {x: y for x, y in g["bufferViews"][old["bufferView"]].items() if x == "target"})
        out.extend(d.tobytes())
        a = {x: y for x, y in old.items() if x not in ("byteOffset", "min", "max")} | {"bufferView": len(views) - 1, "count": len(d)}
        acc.append(a | ({"min": d.min(0).tolist(), "max": d.max(0).tolist()} if "min" in old else {}))
        if whole:
            copied[k] = len(acc) - 1
        return len(acc) - 1

    for m in g["meshes"]:
        left = []
        for p in m["primitives"]:
            name, at, used = names[p["material"]], p["attributes"], None
            if name in gone:
                tri = read(p["indices"])
                q = read(at["POSITION"])[tri.reshape(-1, 3)]
                off = np.full(len(q), True) if gone[name] is None else ((q >= gone[name][0]) & (q <= gone[name][1])).all((1, 2))
                found[name] += int(off.sum())
                if off.all():
                    continue
                if off.any():
                    used, new = np.unique(tri.reshape(-1, 3)[~off], return_inverse=True)
            # Dos trozos pueden compartir la lista de índices: el que cambia estrena la suya.
            p["attributes"] = {x: put(k, None if used is None else read(k)[used]) for x, k in at.items()}
            p["indices"] = put(p["indices"], None if used is None else new.reshape(-1, 1).astype(tri.dtype))
            left.append(p)
        m["primitives"] = left
    if not all(found.values()):
        raise SystemExit(f"{path.name}: no están los rótulos que hay que quitar: {found}")
    kept = sorted({p["material"] for m in g["meshes"] for p in m["primitives"]})
    for p in (p for m in g["meshes"] for p in m["primitives"]):
        p["material"] = kept.index(p["material"])
    g |= {"materials": [g["materials"][k] for k in kept], "accessors": acc, "bufferViews": views, "buffers": [{"byteLength": len(out)}]}
    pack(path, g, out)
    print(f"{path.name}: rótulos fuera, {found}")


def recut(src, dst, gone, made):
    """Copia un modelo sin lo que cae dentro de los volúmenes `gone` y con las caras `made`.

    Un volumen es una lista de (punto, normal hacia fuera); una cara, (material, esquinas, normal, tono).
    """
    b = src.read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    g, blob = json.loads(b[20:20 + n]), b[28 + n:]

    def read(k):
        a = g["accessors"][k]
        v = g["bufferViews"][a["bufferView"]]
        kind = np.dtype({5126: "<f4", 5125: "<u4", 5123: "<u2", 5121: "u1"}[a["componentType"]])
        size = {"VEC4": 4, "VEC3": 3, "SCALAR": 1}[a["type"]]
        row = kind.itemsize * size
        at, step = v.get("byteOffset", 0) + a.get("byteOffset", 0), v.get("byteStride") or row
        raw = np.frombuffer(blob, "u1", step * (a["count"] - 1) + row, at)
        x = np.stack([raw[k:k + a["count"] * step:step] for k in range(row)], 1).tobytes()
        x = np.frombuffer(x, kind).reshape(-1, size).astype(float)
        return x / np.iinfo(kind).max if a.get("normalized") else x

    def clip(poly, p, n, keep):
        """La parte de `poly` a un lado del plano; cada esquina lleva detrás su normal y su color."""
        d = (poly[:, :3] - p) @ n * keep
        out = []
        for i in range(len(poly)):
            j = (i + 1) % len(poly)
            if d[i] >= 0:
                out.append(poly[i])
            if (d[i] > 0) != (d[j] > 0) and d[i] != d[j]:
                out.append(poly[i] + (poly[j] - poly[i]) * (d[i] / (d[i] - d[j])))
        return np.array(out) if len(out) > 2 else None

    views, acc, out = [], [], bytearray()

    def put(a, kind, comp, target, **extra):
        out.extend(b"\0" * (-len(out) % 4))
        views.append({"buffer": 0, "byteOffset": len(out), "byteLength": a.nbytes, "target": target})
        out.extend(a.tobytes())
        acc.append({"bufferView": len(views) - 1, "componentType": comp, "count": len(a), "type": kind, **extra})
        return len(acc) - 1

    def corners(at):
        return np.hstack([read(at["POSITION"]), read(at["NORMAL"]), read(at["COLOR_0"])[:, :3] if "COLOR_0" in at else np.ones((g["accessors"][at["POSITION"]]["count"], 3))])

    def everything(material):
        return np.vstack([corners(at) for k, at in original if k == material])

    original = [(p["material"], p["attributes"]) for m in g["meshes"] for p in m["primitives"]]
    done = set()
    for m in g["meshes"]:
        for p in m["primitives"]:
            at = p["attributes"]
            v = corners(at)
            polys = list(v[read(p["indices"]).astype(int).reshape(-1, 3)])
            for planes in gone:
                left = []
                for q in polys:
                    if any(((q[:, :3] - o) @ n >= -1e-6).all() for o, n in planes):
                        left.append(q)
                        continue
                    for o, n in planes:
                        far = clip(q, o, n, 1)
                        if far is not None:
                            left.append(far)
                        q = clip(q, o, n, -1)
                        if q is None:
                            break
                polys = left
            k = p["material"]
            if k not in done and "COLOR_0" in at:
                # Lo nuevo, con el color de lo que tiene más cerca mirando al mismo lado.
                old = everything(k)
                for m_, c, n, tone in made:
                    if m_ == k:
                        same = old[old[:, 3:6] @ n > 0.95]
                        same = same if len(same) else old
                        near = same[np.linalg.norm(same[:, None, :3] - c.mean(0), axis=2).ravel().argsort()[:6], 6:].mean(0)
                        polys.append(np.hstack([c, np.broadcast_to(n, c.shape), np.broadcast_to(near * tone, c.shape)]))
                done.add(k)
            idx, base = [], 0
            for q in polys:
                idx += [(base, base + i, base + i + 1) for i in range(1, len(q) - 1)]
                base += len(q)
            v = np.vstack(polys)
            p["attributes"] = {"POSITION": put(v[:, :3].astype("<f4"), "VEC3", 5126, 34962, min=v[:, :3].min(0).tolist(), max=v[:, :3].max(0).tolist()), "NORMAL": put(v[:, 3:6].astype("<f4"), "VEC3", 5126, 34962)}
            if "COLOR_0" in at:
                p["attributes"]["COLOR_0"] = put(np.column_stack([np.clip(v[:, 6:], 0, 1) * 65535 + 0.5, np.full(len(v), 65535)]).astype("<u2"), "VEC4", 5123, 34962, normalized=True)
            p["indices"] = put(np.array(idx, "<u4").ravel(), "SCALAR", 5125, 34963)
    g |= {"bufferViews": views, "accessors": acc, "buffers": [{"byteLength": len(out)}]}
    pack(dst, g, out)


def pack(path, g, blob):
    head = json.dumps(g, ensure_ascii=False, separators=(",", ":")).encode()
    head += b" " * (-len(head) % 4)
    blob.extend(b"\0" * (-len(blob) % 4))
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(head) + len(blob)))
        f.write(struct.pack("<I4s", len(head), b"JSON") + head)
        f.write(struct.pack("<I4s", len(blob), b"BIN\0") + blob)


class Scene:
    """Mallas por (trozo, material). Cada trozo del mapa es un nodo: así se esconde lo que no se ve."""

    def __init__(self, materials):
        self.materials, self.meshes = materials, {}

    def mesh(self, cell, material):
        return self.meshes.setdefault((cell, material), Mesh())

    def write(self, path):
        used = sorted({m for (_, m), mesh in self.meshes.items() if mesh.k})
        images, textures, mats = [], [], []

        def texture(name):
            uri = f"tex/{name}.ktx2"
            if uri not in images:
                images.append(uri)
                textures.append({"source": len(images) - 1, "sampler": 0})
            return {"index": images.index(uri)}

        for name in used:
            m = self.materials[name]
            pbr = {"baseColorFactor": [*m.get("color", (1, 1, 1)), 1], "roughnessFactor": m.get("rough", 1.0), "metallicFactor": m.get("metal", 0.0)}
            out = {"name": name, "pbrMetallicRoughness": pbr, "doubleSided": m.get("double", False)}
            if "tex" in m:
                pbr["baseColorTexture"] = texture(m["tex"] + "_albedo")
            if "arm" in m:
                pbr["metallicRoughnessTexture"] = texture(m["arm"] + "_arm")
                pbr["roughnessFactor"] = pbr["metallicFactor"] = 1.0
            if "nor" in m:
                out["normalTexture"] = texture(m["nor"] + "_nor")
            if "glow" in m:
                out["emissiveFactor"] = list(m.get("color", (1, 1, 1)))
                out["extensions"] = {"KHR_materials_emissive_strength": {"emissiveStrength": m["glow"]}}
            mats.append(out)
        blob, views, acc, meshes, nodes = bytearray(), [], [], [], []

        def put(a, kind, comp, target, **extra):
            while len(blob) % 4:
                blob.append(0)
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": a.nbytes, "target": target})
            blob.extend(a.tobytes())
            acc.append({"bufferView": len(views) - 1, "componentType": comp, "count": len(a), "type": kind, **extra})
            return len(acc) - 1

        tris = 0
        for (cell, material), mesh in sorted(self.meshes.items(), key=lambda kv: str(kv[0])):
            if not mesh.k:
                continue
            p, n, u, c, i = (np.concatenate(x) for x in (mesh.p, mesh.n, mesh.u, mesh.c, mesh.i))
            # Los colores se escriben a mano en sRGB; glTF los quiere lineales.
            lin = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
            rgba = np.concatenate([np.clip(lin * 65535 + 0.5, 0, 65535), np.full((len(c), 1), 65535.0)], 1).astype(np.uint16)
            attr = {
                "POSITION": put(p.astype(np.float32), "VEC3", 5126, 34962, min=p.min(0).tolist(), max=p.max(0).tolist()),
                "NORMAL": put(n.astype(np.float32), "VEC3", 5126, 34962),
                "COLOR_0": put(rgba, "VEC4", 5123, 34962, normalized=True),
            }
            if "tex" in self.materials[material]:
                attr["TEXCOORD_0"] = put(u.astype(np.float32), "VEC2", 5126, 34962)
            small = len(p) < 65535
            idx = put(i.astype(np.uint16 if small else np.uint32), "SCALAR", 5123 if small else 5125, 34963)
            # Un trozo que diga su tamaño («remates@pequeno») lo lleva al final, que es donde lo mira el juego.
            name = f"{material} {cell}" if "@" in str(cell) else f"{cell} {material}"
            meshes.append({"name": name, "primitives": [{"attributes": attr, "indices": idx, "material": used.index(material)}]})
            nodes.append({"name": name, "mesh": len(meshes) - 1})
            tris += len(i) // 3
        g = {"asset": {"version": "2.0", "generator": "Open City tools/ciudades/santander"}, "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}], "nodes": nodes, "meshes": meshes, "materials": mats, "accessors": acc, "bufferViews": views, "buffers": [{"byteLength": len(blob)}]}
        if any("extensions" in m for m in mats):
            g["extensionsUsed"] = ["KHR_materials_emissive_strength"]
        if images:
            g |= {"images": [{"uri": i} for i in images], "textures": textures, "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]}
        pack(path, g, blob)
        print(f"{path.name}: {len(nodes)} trozos, {tris} triángulos, {path.stat().st_size / 1e6:.1f} MB")
