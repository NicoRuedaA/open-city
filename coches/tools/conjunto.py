"""Los vehículos que no son una sola caja con cuatro ruedas: con remolque, articulados, de orugas o gigantes.
Los hace `colecciones.py` a partir de `espana_grandes.csv`; aquí está lo que solo tienen ellos.

Cada trozo que gira es un coche completo más pequeño (`remolque1/`, `remolque2/`…, con sus mallas y su `coche.json`)
dentro de la carpeta del vehículo. Cómo se unen, dónde se apoya y por dónde corren sus orugas va en `conjunto.json`, y
los eslabones y los fuelles, en `conjunto.glb`. Quien no conozca esos archivos ve el vehículo sin lo que arrastra.

En `partes`, separado por espacios: `<pieza del modelo>:<tira|gira>:<grados>[:+|:<]`. Lo que se `tira` va
detrás de su enganche; lo que `gira` lo mueve el volante (una pala articulada) y lleva el color de la chapa, como lo que
acaba en `+`. Con `<`, la pieza es la de delante, la que lleva la cabina, y lo enganchado es el resto.
"""
import json
import math
import re
from pathlib import Path

RUEDA = re.compile(r"((C\d\d|01|CM19)_)?Rueda_.*|Neumatico_[ID]\d|Tambor_[ID]|Buje_\d[ID]|Eje_\d|Rodillo_.*")
# Los rodillos de una oruga no llegan al suelo.
TREN = re.compile(r"(Tren|Orientar|Banda|Bogie)_?.*")
ESLABON = re.compile(r"(Eslabon|Zapata)_([ID])_?(\d+)(_\d+)?")
FUELLE = re.compile(r"Articulación_(\d)_pliegue_(\d+)")
SUELO = 0.07
# Triángulos que se llevan entre todos los eslabones.
ESLABONES = 30000


def partes(row):
    out = []
    for p in row["partes"].split():
        node, how, most, *rest = p.split(":")
        out.append(dict(nodo=node, gira=how == "gira", tope=float(most), pintado="+" in rest or how == "gira", delante="<" in rest))
    return out


def retoca(glb, out, change):
    """El mismo `.glb` con su descripción cambiada por `change`; las mallas y las imágenes no se tocan."""
    raw = glb.read_bytes()
    size = int.from_bytes(raw[12:16], "little")
    doc = json.loads(raw[20:20 + size])
    change(doc)
    js = json.dumps(doc, ensure_ascii=False).encode()
    js += b" " * (-len(js) % 4)
    rest = raw[20 + size:]
    out.write_bytes(raw[:8] + (20 + len(js) + len(rest)).to_bytes(4, "little") + len(js).to_bytes(4, "little") + raw[16:20] + js + rest)
    return out


def prepara(glb, codes, out):
    """El mismo `.glb` sin el código delante de los nombres y sin nombres repetidos: Blender los cambia a su manera."""

    def plain(doc):
        for things in (doc["nodes"], doc["materials"]):
            seen = {}
            for t in things:
                n = re.sub(rf"^({'|'.join(codes)})_", "", t.get("name", "pieza"))
                seen[n] = seen.get(n, 0) + 1
                t["name"] = n if seen[n] == 1 else f"{n}_b{seen[n]}"

    return retoca(glb, out, plain)


class Reparto:
    """De quién es cada pieza: de la parte que va delante (0) o de alguna de las otras, y si es rueda, eslabón o fuelle."""

    def __init__(self, bpy, parts):
        import numpy as np

        self.np, objs = np, bpy.data.objects
        self.parts = parts
        roots = {objs[p["nodo"]].name: i + 1 for i, p in enumerate(parts)}
        self.wheel, self.kind, self.owner = {}, {}, {}
        for ob in objs:
            chain = [ob]
            while chain[-1].parent:
                chain.append(chain[-1].parent)
            self.owner[ob.name] = next((roots[o.name] for o in chain if o.name in roots), 0)
            for o in chain:
                if ESLABON.fullmatch(o.name):
                    self.kind[ob.name] = ("eslabon", o.name)
                elif FUELLE.fullmatch(o.name):
                    self.kind[ob.name] = ("fuelle", o.name)
        if parts and parts[0]["delante"]:
            self.owner = {k: {0: 1, 1: 0}[v] for k, v in self.owner.items()}
        for i, p in enumerate(parts):
            root = objs[p["nodo"]]
            p["punto"] = list(root.matrix_world.translation)
            p["de"] = 0 if p["delante"] or not root.parent else self.owner[root.parent.name]
        self.box = {}
        for ob in objs:
            if ob.type == "MESH" and len(ob.data.polygons) and abs(ob.matrix_world.determinant()) > 1e-9:
                v = np.empty(len(ob.data.vertices) * 3, np.float32)
                ob.data.vertices.foreach_get("co", v)
                m = np.array(ob.matrix_world)
                v = v.reshape(-1, 3) @ m[:3, :3].T + m[:3, 3]
                up = ob
                while up:
                    lo, hi = self.box.get(up.name, (v.min(0), v.max(0)))
                    self.box[up.name] = np.minimum(lo, v.min(0)), np.maximum(hi, v.max(0))
                    up = up.parent
        # Las orugas que lleva encima otro vehículo no se mueven: son carrocería.
        tracks = {}
        for name in {k[1] for k in self.kind.values() if k[0] == "eslabon"}:
            if name in self.box:
                what, side, n, more = ESLABON.fullmatch(name).groups()
                tracks.setdefault((self.owner[name], what, side, more or ""), []).append((int(n), name))
        self.tracks = {k: [n for _, n in sorted(v)] for k, v in tracks.items() if min(self.box[n][0][2] for _, n in v) < SUELO}
        moving = {n for v in self.tracks.values() for n in v}
        self.kind = {k: v for k, v in self.kind.items() if v[0] == "fuelle" or v[1] in moving}
        on_track = {k[0] for k in self.tracks}
        for ob in objs:
            top, o = None, ob
            while o:
                if RUEDA.fullmatch(o.name) and o.name in self.box and "repuesto" not in o.name:
                    lo, hi = self.box[o.name]
                    tall, long = hi[2] - lo[2], hi[0] - lo[0]
                    rolls = o.name.startswith("Rodillo") and o.parent and TREN.fullmatch(o.parent.name) and (self.owner[o.name] in on_track or o.parent.name.startswith("Orientar"))
                    if tall > 0.12 and abs(long / tall - 1) < 0.08 and (rolls or lo[2] < SUELO):
                        top = o.name
                o = o.parent
            if top:
                self.wheel[ob.name] = top
        # Dos modelos de rueda por parte, como mucho: las que más bulto hacen. Las demás se quedan quietas.
        self.second = set()
        for part in range(len(parts) + 1):
            kinds = []
            for w in sorted({w for w in self.wheel.values() if self.owner[w] == part}):
                size = self.box[w][1] - self.box[w][0]
                for k in kinds:
                    if abs(size[2] / k[0][2] - 1) < 0.05 and abs(size[1] / k[0][1] - 1) < 0.25:
                        k[1].append(w)
                        break
                else:
                    kinds.append((size, [w]))
            kinds.sort(key=lambda k: -k[0][2] * len(k[1]))
            for _, names in kinds[2:]:
                self.wheel = {k: w for k, w in self.wheel.items() if w not in names}
            for _, names in kinds[1:2]:
                self.second |= set(names)

    def mine(self, name, part, pos):
        """Qué triángulos de una pieza son de esta parte; nada, si ninguno. Lo que está muy por delante de su enganche es
        del que tira, aunque el autor lo cuelgue del remolque: los faros de la góndola."""
        i = self.owner[name]
        if i and not self.parts[i - 1]["gira"] and part in (i, self.parts[i - 1]["de"]):
            ahead = (pos[..., 0] < self.parts[i - 1]["punto"][0] - 2.2).all(axis=1)
            return ahead if part != i else ~ahead
        return self.np.full(len(pos), i == part)

    def wheels(self, part):
        return sorted({w for w in self.wheel.values() if self.owner[w] == part})


def dado(center, mat):
    """Un cubo de 3 cm."""
    import numpy as np

    c = np.array([[x, y, z] for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]) * 0.015
    faces = np.array([(0, 1, 3), (0, 3, 2), (4, 6, 7), (4, 7, 5), (0, 4, 5), (0, 5, 1), (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (1, 7, 3)])
    pos = c[faces] + np.array(center)
    nor = np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0])
    nor /= np.linalg.norm(nor, axis=1, keepdims=True)
    return pos, np.repeat(nor[:, None], 3, axis=1), np.zeros((12, 3, 2)), np.full(12, mat)


def color(looks, mat):
    import numpy as np

    return np.repeat(np.array([[*looks[m]["rgba"][:3], 1.0] for m in mat]), 3, axis=0)


def turned(pos):
    """De los ejes de Blender (de frente a −X) a los del juego (de frente a −Z)."""
    return pos[..., [1, 2, 0]]


def orugas(split, soup, looks, lighten, objs):
    """Cada oruga: la malla de un eslabón y el sitio y la inclinación de todos, en orden de marcha."""
    import numpy as np

    out, total = [], sum(map(len, split.tracks.values()))
    for (part, *_), names in split.tracks.items():
        low = min(names, key=lambda n: (split.box[n][0][2], abs(split.box[n][0][0])))
        at = {n: np.array(objs[n].matrix_world.translation) for n in names}
        base = np.array(objs[low].matrix_world.to_3x3().normalized())
        pos, nor, uv, mat = lighten(soup[low], max(24, ESLABONES // total))
        spots = []
        for n in names:
            r = np.array(objs[n].matrix_world.to_3x3().normalized()) @ base.T
            spots.append([*turned(at[n]), math.atan2(-r[2, 0], r[0, 0])])
        # Por el suelo, hacia atrás: es lo que hace una oruga al avanzar.
        i = names.index(low)
        if spots[(i + 1) % len(spots)][2] < spots[i][2]:
            spots.reverse()
        step = [math.dist(a[:3], b[:3]) for a, b in zip(spots, spots[1:] + spots[:1])]
        if max(step) > 2.2 * float(np.median(step)):
            print(f"## ojo: la oruga de {names[0]} salta {max(step):.2f} m, y lo normal son {np.median(step):.2f}")
        out.append(dict(parte=part, malla=(turned(pos - at[low]), turned(nor), uv), color=color(looks, mat), sitios=spots,
                        caja=(np.min([split.box[n][0] for n in names], 0), np.max([split.box[n][1] for n in names], 0))))
    return out


def fuelles(split, soup, looks):
    """Los anillos de goma entre dos cajas de un autobús: uno, y a cuánto va cada uno de los demás."""
    rings, out = {}, []
    for name in {k[1] for k in split.kind.values() if k[0] == "fuelle"}:
        joint, n = map(int, FUELLE.fullmatch(name).groups())
        rings.setdefault(joint, []).append((n, name))
    for joint, names in rings.items():
        names = [n for _, n in sorted(names)]
        part = next(i for i, p in enumerate(split.parts) if p["nodo"] == f"Articulación_{joint}")
        hinge = split.parts[part]["punto"]
        pos, nor, uv, mat = soup[names[0]]
        first = split.box[names[0]][0][0]
        out.append(dict(remolque=part, malla=(turned(pos - hinge), turned(nor), uv), color=color(looks, mat), sitios=[round(float(split.box[n][0][0] - first), 4) for n in names]))
    return out


def escribe(dest, row, parts, pieces, store, cv):
    """`conjunto.json` y `conjunto.glb`. En `pieces`, lo que ha dado cada parte: centro, ruedas y caja de la chapa."""
    import numpy as np

    def game(p, of):
        return [round(float(p[1] - of["lado"]), 4), round(float(p[2]) + cv.GROUND_Y, 4), round(float(p[0] - of["medio"]), 4)]

    main, glb, doc = pieces[0], cv.Glb(), {}
    fixed = [0, *(i + 1 for i, p in enumerate(parts) if p["gira"] and p["de"] == 0)]
    if row["clase"] == "camion":
        wheels = [w for i in fixed for w in pieces[i]["ruedas"]]
        tracks = [t["caja"] for t in store["orugas"] if t["parte"] in fixed]
        lo, hi = (f([pieces[i]["caja"][k] for i in fixed], axis=0) for k, f in enumerate((np.min, np.max)))
        spots = [((a + b) / 2, (b - a)) for a, b in wheels]
        if tracks:
            a, b = np.min([t[0] for t in tracks], 0), np.max([t[1] for t in tracks], 0)
            long = (b[0] - a[0]) * 0.36
            mid = (a[0] + b[0]) / 2
            front, rear, width, outer, radius = mid - long, mid + long, (b[1] - a[1]) - (tracks[0][1][1] - tracks[0][0][1]), b[1] - a[1], 0.4
        elif wheels:
            xs = np.array([s[0][0] for s in spots])
            half = (xs.min() + xs.max()) / 2
            front, rear = xs[xs <= half].mean(), xs[xs > half].mean() if (xs > half).any() else xs.mean()
            side = np.array([abs(s[0][1] - main["lado"]) for s in spots])
            outer = 2 * max(abs(s[0][1] - main["lado"]) + s[1][1] / 2 for s in spots)
            # Una pata sola en el centro o un rodillo de lado a lado: se apoya en todo su ancho.
            width = 2 * side.max() if side.max() > 0.3 else outer * 0.7
            radius = float(np.mean([s[1][2] for s in spots])) / 2
        else:
            front, rear = lo[0] + 0.15 * (hi[0] - lo[0]), hi[0] - 0.15 * (hi[0] - lo[0])
            outer = hi[1] - lo[1]
            width, radius = outer * 0.8, 0.35
        if rear - front < 0.6:
            mid, half = (front + rear) / 2, max(0.3, 0.15 * (hi[0] - lo[0]))
            front, rear = mid - half, mid + half
        width_box = min(outer + 0.1, hi[1] - lo[1])
        floor = 0.42 if radius < 0.65 else 0.7 * radius
        doc["masa_kg"] = float(row["kg"])
        doc["apoyos"] = dict(via=round(float(width), 3), delante=game([front, 0, 0], main)[2], detras=game([rear, 0, 0], main)[2], radio=round(min(max(radius, 0.25), 1.6), 3))
        doc["caja"] = dict(ancho=round(float(width_box), 3), alto=round(float(hi[2]), 3), delante=game(lo + 0.04, main)[2], detras=game(hi - 0.04, main)[2], suelo=round(float(floor), 3))
    doc["remolques"] = [dict(carpeta=f"remolque{i + 1}", de=p["de"], enganche=game(p["punto"], pieces[p["de"]]), aqui=game(p["punto"], pieces[i + 1]),
                             gira=p["gira"], tope=p["tope"], pintado=p["pintado"]) for i, p in enumerate(parts)]
    doc["orugas"], doc["fuelles"] = [], []
    for t in store["orugas"]:
        of = pieces[t["parte"]]
        glb.mesh(f"eslabon{len(glb.meshes)}", t["malla"], t["color"])
        spots = [[round(float(v), 4) for v in (x - of["lado"], y + cv.GROUND_Y, z - of["medio"], a)] for x, y, z, a in t["sitios"]]
        doc["orugas"].append(dict(malla=len(glb.meshes) - 1, parte=t["parte"], sitios=spots))
    for f in store["fuelles"]:
        glb.mesh(f"fuelle{len(glb.meshes)}", f["malla"], f["color"])
        doc["fuelles"].append(dict(malla=len(glb.meshes) - 1, remolque=f["remolque"], sitios=f["sitios"]))
    doc = {k: v for k, v in doc.items() if v != []}
    if not doc:
        return
    if glb.meshes:
        glb.save(Path(dest) / "conjunto.glb")
    lines = json.dumps(doc, ensure_ascii=False, indent=1)
    # Cada sitio, en un renglón.
    lines = re.sub(r"\[\s+(-?[\d.e-]+(?:,\s+-?[\d.e-]+)*)\s+\]", lambda m: "[" + re.sub(r"\s+", " ", m[1]) + "]", lines)
    (Path(dest) / "conjunto.json").write_text(lines + "\n")
    print(f"## conjunto: {len(parts)} partes, orugas de {[len(t['sitios']) for t in store['orugas']]} eslabones y {[len(t['malla'][0]) for t in store['orugas']]} triángulos, {len(store['fuelles'])} fuelles, caja {doc.get('caja')}, apoyos {doc.get('apoyos')}")
