"""Pasa a coches del juego las colecciones «Coches 3D» (España 2000 e Históricos). Guía: `docs/COCHES.md`.

    OC_KTX_BIN=<KTX-Software>/bin python3 tools/coches/colecciones.py <carpeta descomprimida> \
        [--salida assets/coches] [--solo seat_ibiza renault_clio] [--a-la-vez 4]

Cada modelo trae puertas, motor y maletero de verdad (medio millón de triángulos). De ahí a `convierte.py`:
- se parte de su segundo nivel de detalle y se tira lo que no se ve desde fuera ni por las lunas;
- lo que queda se aligera hasta PRESUPUESTO, material a material, para no mezclar colores;
- se gira de frente a −X a frente a −Y y se nombran ruedas y materiales como pide `convierte.py`;
- la ficha sale de COCHES y el puesto de conducción, de los puntos que trae cada modelo.

Los que no dan la talla (`city_tools validate coches`) no se convierten: se dice por qué. Una carpeta que ya
existe no se toca, salvo con `--rehacer`. Son modelos de marcas reales de procedencia sin documentar: su
licencia es `privado` y no van en git.
"""
import json
import math
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
LARGO, ANCHO = (3.4, 5.2), (1.4, 2.4)
# Triángulos de cerca: por fuera, lo que se ve por las lunas, los bajos y una rueda.
PRESUPUESTO = dict(fuera=46000, dentro=17000, bajos=2000, rueda=4500)
# Del centro del asiento a la puerta (m).
CODO = 0.385
CALLE = ["blanco", "gris", "azul", "antracita"]
EPOCA = ["crema", "gris"]


def moderno(nombre, clase, frecuencia, *etiquetas):
    return dict(nombre=nombre, clase=clase, frecuencia=frecuencia, etiquetas=etiquetas, colores=CALLE)


def historico(nombre, clase, frecuencia, *etiquetas, colores=EPOCA):
    return dict(nombre=nombre, clase=clase, frecuencia=frecuencia, etiquetas=("viejo", "historico", *etiquetas), colores=colores)


# Carpeta de la colección (su comienzo) -> carpeta del juego y ficha. Los `colores` van detrás del suyo.
COCHES = {
    "T01": ("citroen_xsara", moderno("Citroën Xsara", "berlina", 7)),
    "T02": ("renault_megane", moderno("Renault Mégane", "berlina", 8)),
    "T03": ("seat_ibiza", moderno("SEAT Ibiza", "utilitario", 9)),
    "T04": ("peugeot_206", moderno("Peugeot 206", "utilitario", 8)),
    "T05": ("opel_astra", moderno("Opel Astra", "berlina", 7)),
    "T06": ("ford_focus", moderno("Ford Focus", "berlina", 8)),
    "T07": ("renault_clio", moderno("Renault Clio", "utilitario", 9)),
    "T08": ("peugeot_306_break", moderno("Peugeot 306 Break", "berlina", 5, "familiar")),
    "T09": ("opel_corsa", moderno("Opel Corsa", "utilitario", 8)),
    "T10": ("volkswagen_golf", moderno("Volkswagen Golf", "berlina", 8)),
    "T11": ("citroen_saxo", moderno("Citroën Saxo", "utilitario", 7)),
    "T12": ("seat_cordoba", moderno("SEAT Córdoba", "berlina", 6)),
    "T13": ("volkswagen_polo", moderno("Volkswagen Polo", "utilitario", 7)),
    "T14": ("peugeot_406", moderno("Peugeot 406", "berlina", 6, "familiar")),
    "T15": ("seat_leon", moderno("SEAT León", "berlina", 7)),
    "T16": ("fiat_punto", moderno("Fiat Punto", "utilitario", 7)),
    "T17": ("seat_toledo", moderno("SEAT Toledo", "berlina", 6, "familiar")),
    "T18": ("opel_vectra", moderno("Opel Vectra", "berlina", 6, "familiar")),
    "T19": ("renault_laguna", moderno("Renault Laguna", "berlina", 6, "familiar")),
    "T20": ("citroen_xantia", moderno("Citroën Xantia", "berlina", 6, "familiar")),
    "F01": ("citroen_berlingo", moderno("Citroën Berlingo", "todoterreno", 8, "familiar")),
    "F03": ("peugeot_partner", dict(moderno("Peugeot Partner", "todoterreno", 8, "trabajo"), colores=["gris"])),
    "F04A": ("citroen_c15_1986", dict(moderno("Citroën C15 de 1986", "todoterreno", 4, "trabajo", "viejo"), colores=["blanco"])),
    "F04": ("citroen_c15", dict(moderno("Citroën C15", "todoterreno", 7, "trabajo"), colores=[])),
    "01": ("seat_600", historico("SEAT 600 D", "utilitario", 2)),
    "02": ("renault_4l", historico("Renault 4L", "utilitario", 2)),
    "03": ("citroen_2cv", historico("Citroën 2 CV", "utilitario", 2)),
    "04": ("citroen_azu", historico("Citroën AZU de la panadería", "todoterreno", 1, "trabajo", colores=[])),
    "05": ("seat_850", historico("SEAT 850 Especial", "utilitario", 2)),
    "06": ("seat_124", historico("SEAT 124", "berlina", 2, "familiar")),
    "07": ("seat_1500_taxi", historico("SEAT 1500 taxi", "berlina", 1, "trabajo", colores=[])),
    "08": ("santana_88", historico("Land Rover Santana 88", "todoterreno", 2, "trabajo", colores=["crema"])),
    "09": ("seat_1430", historico("SEAT 1430", "berlina", 2, "familiar")),
    "10": ("renault_4cv", historico("Renault 4CV", "utilitario", 1)),
    "11": ("seat_1400", historico("SEAT 1400", "berlina", 1, "lujo", colores=["negro"])),
    "12": ("biscuter", historico("Biscúter 100", "utilitario", 1)),
    "13": ("bonet", historico("Triciclo Bonet", "utilitario", 1)),
    "14": ("clement", historico("Cuadriciclo Clément", "utilitario", 1)),
    "15": ("hispano_suiza", historico("Hispano-Suiza Alfonso XIII", "utilitario", 1, "lujo", colores=[])),
    "16": ("ford_t", historico("Ford T", "utilitario", 1, colores=[])),
    "17": ("renault_4_tl", historico("Renault 4 TL", "utilitario", 3)),
    "18": ("simca_1000", historico("Simca 1000", "utilitario", 2)),
    "19": ("citroen_dyane_6", historico("Citroën Dyane 6", "utilitario", 2)),
    "20": ("seat_127", historico("SEAT 127", "utilitario", 3)),
    "21": ("renault_5", historico("Renault 5", "utilitario", 3)),
    "22": ("seat_131", historico("SEAT 131", "berlina", 3, "familiar")),
}

PINTURA = ("Esmalte", "Interior_chapa")
VIDRIO = ("Cristal", "Vidrio_")
# Lo que alumbra. El espejo que hay detrás no: brillaría también de día.
FARO = ("Luz_cruce", "Luz_carretera", "Carretera")
# De noche van siempre encendidos: solo la luz de posición, no la de freno.
PILOTO = ("Posicion",)
CALCA = ("Grafica_", "Esfera_")
# El rótulo de la panadería, sobre chapa ondulada que lo tapa a trozos.
ONDULADO = "Grafica_Soler"


def ficha(cfg, src, seat):
    f = src["ficha"]
    seat = "\n".join(f"{k} = {json.dumps(v)}" for k, v in seat.items())
    colores = ["#" + f["pintura"], *cfg["colores"]]
    return f"""# Hecha por tools/coches/colecciones.py. Guía: docs/COCHES.md
nombre = {json.dumps(cfg["nombre"], ensure_ascii=False)}
conduce_como = "{cfg["clase"]}"
etiquetas = {json.dumps(list(cfg["etiquetas"]), ensure_ascii=False)}
frecuencia = {cfg["frecuencia"]}
colores = {json.dumps(colores)}
autor = "Sin documentar (colección «Coches 3D»)"
licencia = "privado"   # marca real y procedencia sin documentar: no se puede repartir
procedencia = {json.dumps(f"Colección «Coches 3D», {f['modelo']}, {f['anio']}", ensure_ascii=False)}

[conductor]
{seat}
"""


# --- Dentro de Blender: un coche.


def one(folder, name, out, work):
    import bpy
    import numpy as np
    from mathutils import Matrix, Vector
    from mathutils.bvhtree import BVHTree

    import convierte as cv

    src = json.loads((folder / "Ficha.json").read_text())
    glb = next(folder.glob("*_LOD1.glb"))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(glb))
    bpy.context.view_layer.update()
    head = glb.read_bytes()
    doc = json.loads(head[20:20 + int.from_bytes(head[12:16], "little")])

    def mean(texture):
        img = bpy.data.images[doc["images"][doc["textures"][texture["index"]]["source"]]["name"]]
        return img, cv.pixels(img, (32, 32)).reshape(-1, 4)

    looks = {}
    for m in doc["materials"]:
        pbr = m.get("pbrMetallicRoughness", {})
        rgba, metal, rough = np.array(pbr.get("baseColorFactor", [1, 1, 1, 1.0])), pbr.get("metallicFactor", 1.0), pbr.get("roughnessFactor", 1.0)
        img = None
        if "baseColorTexture" in pbr:
            img, px = mean(pbr["baseColorTexture"])
            rgba[:3] *= cv.linear(px[:, :3]).mean(axis=0)
        if "metallicRoughnessTexture" in pbr:
            px = mean(pbr["metallicRoughnessTexture"])[1]
            rough, metal = rough * float(px[:, 1].mean()), metal * float(px[:, 2].mean())
        looks[m["name"]] = dict(rgba=rgba, metal=metal, rough=rough, img=img if m["name"].startswith(CALCA) else None)

    enamel = looks["Esmalte"]["rgba"][:3]

    def kind_of(material, front):
        if material.startswith(PINTURA) or (material == "Techo" and np.abs(looks[material]["rgba"][:3] - enamel).max() < 0.03):
            return "pintura"
        if material.startswith(VIDRIO):
            return "vidrio"
        if material.startswith(CALCA) and looks[material]["img"]:
            return "calca"
        if material.startswith(FARO) and front:
            return "faro"
        if material.startswith(PILOTO) and not front:
            return "piloto"
        return "resto"

    def wheel_of(ob):
        while ob:
            if ob.name in ("Rueda_DI", "Rueda_DD", "Rueda_TI", "Rueda_TD"):
                return ob.name
            ob = ob.parent
        return None

    # Todo en una lista de triángulos: sitio, normal, UV y material, por rueda o carrocería.
    soup = {}
    for ob in bpy.data.objects:
        if ob.type != "MESH" or not len(ob.data.polygons):
            continue
        pos, nor, uv, mats = cv.corners(ob, ob.data, Matrix.Identity(4))
        names = np.array([s.material.name for s in ob.material_slots])
        soup.setdefault(wheel_of(ob) or "carroceria", []).append((pos, nor, uv, names[mats]))
    soup = {k: tuple(np.concatenate(a) for a in zip(*v)) for k, v in soup.items()}

    def tree(tris):
        return BVHTree.FromPolygons(tris.reshape(-1, 3).tolist(), np.arange(len(tris) * 3).reshape(-1, 3).tolist())

    def fan(elevations, around):
        return [Vector((math.cos(e) * math.cos(a), math.cos(e) * math.sin(a), math.sin(e)))
                for e in map(math.radians, elevations) for a in (2 * math.pi * i / around for i in range(around))]

    above, below = fan([-6, 8, 25, 50], 16) + [Vector((0, 0, 1))], fan([-35], 6) + [Vector((0, 0, -1))]

    def seen(pos, blockers, dirs, chosen, both):
        """Qué triángulos ve alguien desde `dirs`: 1 por delante, −1 solo por detrás, 0 nada."""
        out = np.zeros(len(pos), np.int8)
        normal = np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0])
        size = np.linalg.norm(normal, axis=1)
        mid = pos.mean(axis=1)
        for i in np.flatnonzero(chosen & (size > 1e-10)):
            n = Vector(normal[i] / size[i])
            # Los grandes pueden asomar solo por una punta.
            spots = [mid[i]] if size[i] < 2e-3 else [mid[i], *(mid[i] * 0.3 + pos[i] * 0.7)]
            for side in (1, -1) if both else (1,):
                for p in spots:
                    at = Vector(p) + n * (side * 4e-4)
                    if any(d.dot(n) * side > 0.05 and blockers.ray_cast(at, d)[0] is None for d in dirs):
                        out[i] = side
                        break
                if out[i]:
                    break
        return out

    def with_neighbours(part, sight):
        """Suma los triángulos pegados a uno visto y casi en su mismo plano: sin ellos, los bordes finos salen a dientes."""
        pos, mat = part[0], np.unique(part[3], return_inverse=True)[1]
        corner = np.unique(np.round(pos.reshape(-1, 3), 4), axis=0, return_inverse=True)[1].reshape(-1, 3)
        normal = np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0])
        normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-12)
        edges = np.sort(np.concatenate([corner[:, [0, 1]], corner[:, [1, 2]], corner[:, [2, 0]]]), axis=1)
        owner, order = np.tile(np.arange(len(pos)), 3), np.lexsort((edges[:, 1], edges[:, 0]))
        same = (edges[order][1:] == edges[order][:-1]).all(axis=1)
        a, b = owner[order][1:][same], owner[order][:-1][same]
        flat = (np.einsum("ij,ij->i", normal[a], normal[b]) > 0.8) & (mat[a] == mat[b])
        a, b = a[flat], b[flat]
        out = sight.copy()
        for _ in range(2):
            before = out.copy()
            for x, y in ((a, b), (b, a)):
                new = (before[x] == 0) & (before[y] != 0)
                out[x[new]] = before[y[new]]
        return out

    def turned(part, sight):
        """Se queda con lo visto y da la vuelta a lo que solo se ve por detrás."""
        pos, nor, uv, mat = (a[sight != 0].copy() for a in part)
        back = sight[sight != 0] < 0
        pos[back], nor[back], uv[back] = pos[back][:, ::-1], -nor[back][:, ::-1], uv[back][:, ::-1]
        return pos, nor, uv, mat

    def lighten(part, budget):
        """Aligera material a material; los dibujos y las piezas mínimas se quedan enteros."""
        pos, _, uv, mat = part
        ratio = min(1.0, budget / max(len(pos), 1))
        out = []
        for m in np.unique(mat):
            sel = mat == m
            one = tuple(a[sel] for a in part[:3])
            if ratio < 0.98 and sel.sum() > 60 and not m.startswith((*CALCA, *FARO, "Reflector")):
                one = cv.simplify(one, ratio)
            out.append((*one, np.full(len(one[0]), m)))
        return tuple(np.concatenate(a) for a in zip(*out))

    body = soup["carroceria"]
    glass = np.char.startswith(body[3], VIDRIO[0]) | np.char.startswith(body[3], VIDRIO[1])
    solid, whole = tree(body[0][~glass]), tree(body[0])
    every = np.ones(len(glass), bool)
    # De las lunas, solo la cara de fuera; lo demás, según se vea a la intemperie, por las lunas o por debajo.
    outside = seen(body[0], whole, above, every, False)
    outside[~glass & (outside == 0)] = seen(body[0], whole, above, ~glass & (outside == 0), True)[~glass & (outside == 0)]
    outside = with_neighbours(body, outside)
    outside[body[3] == ONDULADO] = 1
    inside = seen(body[0], solid, above, ~glass & (outside == 0), True)
    inside = np.where(outside != 0, 0, with_neighbours(body, inside)).astype(np.int8)
    under = seen(body[0], whole, below, ~glass & (outside == 0) & (inside == 0), False)
    parts = [lighten(turned(body, s), PRESUPUESTO[k]) for k, s in (("fuera", outside), ("dentro", inside), ("bajos", under))]
    shell = tuple(np.concatenate(a) for a in zip(*parts))
    wheels = {}
    for k, w in soup.items():
        if k != "carroceria":
            wheels[k] = lighten(turned(w, seen(w[0], tree(w[0]), above + below, np.ones(len(w[0]), bool), True)), PRESUPUESTO["rueda"]) if k == "Rueda_DD" else w
    print(f"## {name}: de {len(body[0])} triángulos se ven {(outside != 0).sum()} por fuera, {(inside != 0).sum()} por las lunas y {(under != 0).sum()} por debajo; quedan {[len(p[0]) for p in parts]} y {len(wheels['Rueda_DD'][0])} de rueda")

    # Escena limpia, de frente a −Y y centrada a lo largo, con los nombres de `convierte.py`.
    middle = (shell[0][..., 0].min() + shell[0][..., 0].max()) / 2
    axle = np.mean([(w[0][..., 0].min() + w[0][..., 0].max()) / 2 for w in wheels.values()])
    turn = np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1]], float)
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    made = {}

    def material(kind, m):
        if (kind, m) in made:
            return made[kind, m]
        look, mat = looks[m], bpy.data.materials.new(f"{kind}_{m}")
        mat.use_nodes = True
        node = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        node.inputs["Base Color"].default_value = (*look["rgba"][:3], 1)
        node.inputs["Alpha"].default_value = look["rgba"][3]
        node.inputs["Metallic"].default_value, node.inputs["Roughness"].default_value = look["metal"], look["rough"]
        if kind == "calca":
            mat.node_tree.nodes.new("ShaderNodeTexImage").image = look["img"]
        made[kind, m] = mat
        return mat

    def build(label, part):
        pos, nor, uv, mat = part
        kinds = [kind_of(m, x < axle) for m, x in zip(mat, pos[..., 0].mean(axis=1))]
        keys = sorted(set(zip(kinds, mat)))
        me = bpy.data.meshes.new(label)
        # Letreros y matrículas, 3 mm por fuera: la chapa aligerada ya no pasa justo por debajo.
        lift = np.where(mat == ONDULADO, 0.016, np.where(np.array(kinds) == "calca", 0.003, 0.0))
        at = (pos + nor * lift[:, None, None]).reshape(-1, 3) - [middle, 0, 0]
        me.from_pydata((at @ turn.T).tolist(), [], np.arange(len(at)).reshape(-1, 3).tolist())
        for k in keys:
            me.materials.append(material(*k))
        index = {k: i for i, k in enumerate(keys)}
        me.polygons.foreach_set("material_index", [index[k] for k in zip(kinds, mat)])
        me.uv_layers.new().data.foreach_set("uv", uv.astype(np.float32).ravel())
        me.normals_split_custom_set((nor.reshape(-1, 3) @ turn.T).tolist())
        ob = bpy.data.objects.new(label, me)
        bpy.context.scene.collection.objects.link(ob)

    build("carroceria", shell)
    for k, w in wheels.items():
        build(k.lower(), w)
    work.mkdir(parents=True, exist_ok=True)
    blend = work / f"{name}.blend"
    bpy.ops.wm.save_as_mainfile(filepath=str(blend), copy=True)

    # El puesto de conducción, de los puntos del modelo a los ejes del juego.
    points = {k: v["centro"] for part in ("mecanismos", "anclajes") for k, v in src.get(part, {}).items()}
    points.update({p["nombre"]: p["posicion"] for p in src.get("pivotes", [])})
    axes = {p["nombre"]: p.get("eje") for p in src.get("pivotes", [])}
    axes.update({k: v.get("eje") for k, v in src.get("mecanismos", {}).items()})
    game = lambda p: [round(float(p[1]), 3), round(float(p[2]) + cv.GROUND_Y, 3), round(float(p[0] - middle), 3)]
    hip = next(points[k] for k in ("Pelvis_DI", "Conductor") if k in points)
    ax, ay = axes["Volante"][0], axes["Volante"][1]
    rim = wheel_size(glb_bounds(doc, "Volante_partes"))
    foot = points.get("Pie_Freno")
    if foot is None:
        pedal = glb_bounds(doc, "Pedal_freno_partes")
        # Los pedales de los históricos cuelgan de su punto de giro: el pie va en la punta.
        foot = [points["Pedal_freno"][0] + pedal[1][0] + 0.03, 0, points["Pedal_freno"][2] + pedal[0][1] + 0.04] if pedal else [hip[0] - 0.62, 0, hip[2] - 0.28]
    # En los estrechos, algo hacia el centro: si no, el codo atraviesa la puerta.
    side = 1 if hip[1] > 0 else -1
    gaps = [d for up in (0.2, 0.3) for d in [solid.ray_cast(Vector((hip[0] + 0.02, hip[1], hip[2] + up)), Vector((0, side, 0)))[3]] if d]
    hip = [hip[0], hip[1] - side * min(max(CODO - min(gaps, default=CODO), 0), 0.12), hip[2]]
    top = solid.ray_cast(Vector((hip[0] + 0.12, hip[1], hip[2] + 0.45)), Vector((0, 0, 1)))[0]
    print(f"## {name}: del asiento a la puerta, {[round(g, 2) for g in gaps]} m")
    seat = dict(
        cadera=game(hip),
        espalda=0.22,
        techo=round((top.z if top else hip[2] + 1.2) + cv.GROUND_Y - 0.015, 3),
        volante=game(points["Volante"]),
        radio_volante=round(rim, 3),
        subida_volante=[0.0, round(abs(ax) * rim, 3), round(-abs(ay) * rim, 3)],
        pedales=[game(foot)[1], game(foot)[2]],
    )
    dest = out / name
    dest.mkdir(parents=True, exist_ok=True)
    (dest / "ficha.toml").write_text(ficha(next(c for n, c in COCHES.values() if n == name), src, seat))
    cv.convert(name, dict(own=True, scale=1.0, paint=None, atlas=1024), blend, out)


def glb_bounds(doc, name):
    """Caja de una pieza en sus propios ejes (Y arriba), o nada si no está."""
    node = next((n for n in doc["nodes"] if n.get("name") == name and "mesh" in n), None)
    if node is None:
        return None
    acc = [doc["accessors"][p["attributes"]["POSITION"]] for p in doc["meshes"][node["mesh"]]["primitives"]]
    return [min(a["min"][i] for a in acc) for i in range(3)], [max(a["max"][i] for a in acc) for i in range(3)]


def wheel_size(box):
    """Radio al centro del aro: el volante mide lo mismo de lado a lado gire como gire."""
    return (box[1][2] - box[0][2]) / 2 - 0.012


# --- Fuera de Blender: todos.


def main():
    import argparse

    cli = argparse.ArgumentParser(prog="colecciones.py")
    cli.add_argument("coleccion", type=Path)
    cli.add_argument("--salida", type=Path, default=Path("assets/coches"))
    cli.add_argument("--solo", nargs="*", default=[])
    cli.add_argument("--a-la-vez", type=int, default=4)
    cli.add_argument("--trabajo", type=Path, default=Path(".cache/coches-colecciones"))
    cli.add_argument("--rehacer", action="store_true", help="vuelve a hacer los que ya están, con su ficha")
    a = cli.parse_args()
    jobs = []
    for file in sorted(a.coleccion.rglob("Ficha.json")):
        key = file.parent.name.split("_")[0]
        if key not in COCHES or (a.solo and COCHES[key][0] not in a.solo):
            continue
        name, size = COCHES[key][0], json.loads(file.read_text())["ficha"]
        wrong = [f"{size[k]} m de {k}" for k, (lo, hi) in (("largo", LARGO), ("ancho", ANCHO)) if not lo <= size[k] <= hi]
        if wrong:
            print(f"-- {name}: aparte, mide {' y '.join(wrong)}")
        elif (a.salida / name).exists() and not a.rehacer:
            print(f"-- {name}: ya está, no se toca")
        else:
            jobs.append((file.parent, name))
    a.trabajo.mkdir(parents=True, exist_ok=True)

    def run(job):
        folder, name = job
        cmd = ["blender", "-b", "--factory-startup", "--python-exit-code", "1", "--python", __file__, "--", "--uno",
               str(folder.resolve()), name, str(a.salida.resolve()), str(a.trabajo.resolve())]
        done = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env={**os.environ, "OMP_NUM_THREADS": "2"})
        (a.trabajo / f"{name}.log").write_text(done.stdout)
        lines = [l for l in done.stdout.splitlines() if l.startswith("##")]
        print("\n".join(lines) if done.returncode == 0 else f"!! {name}: ha fallado, mira {a.trabajo / name}.log", flush=True)
        return done.returncode == 0

    with ThreadPoolExecutor(a.a_la_vez) as pool:
        ok = list(pool.map(run, jobs))
    print(f"Hechos {sum(ok)} de {len(jobs)}")
    sys.exit(0 if all(ok) else 1)


if __name__ == "__main__":
    if "--uno" in sys.argv:
        sys.path.insert(0, str(HERE))
        folder, name, out, work = sys.argv[sys.argv.index("--uno") + 1:]
        one(Path(folder), name, Path(out), Path(work))
    else:
        main()
