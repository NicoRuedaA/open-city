"""Edificio piloto d0_0_m01_01: IFC con IfcOpenShell/Bonsai -> contrato .glb (documento 04 §3 y §5).

Ejecutar dentro de Blender 5.3 con la extensión Bonsai activa, con un archivo vacío o ya guardado:
bim.load_project REINICIA el archivo .blend abierto.

Variables de entrada:
  OUT_DIR  carpeta de la parcela (ciudades/ejemplo/parcels/d0_0_m01_01)
  IFC_PATH ruta donde escribir el IFC intermedio (no se versiona: se regenera con este script)

Salidas (documento 04 §3): exterior_lod0.glb, exterior_lod1.glb, exterior_lod2.glb, interior.glb, collision.glb.

Convenciones:
- Ejes: Blender Z arriba. El exportador glTF (+Y arriba) convierte Blender +Y en glTF −Z, así que la
  fachada (−Z local del juego, documento 04 §2) se modela hacia Blender +Y. Origen: centro de la huella.
- Un elemento IFC por nodo estructural de manifest.toml, con Name = "struct_<id>".
- Colisión (documento 04 §3, «primitivas convexas»): elemento con huecos -> cajas que excluyen los huecos;
  resto -> envolvente convexa. Si hay varias piezas, `struct_<id>_col` es un nodo vacío con hijos
  `struct_<id>_col_part<n>` (docs/DECISIONES_FASE1.md).
- Uso: residencial vivienda. Escalera (CTE DB-SUA 1 §4.2): huella 0,28 m, contrahuella 0,175 m
  (2C + H = 0,63 m), ancho 1,00 m (tabla 4.1). Altura libre de paso ≥ 2,20 m (CTE DB-SUA 2 §1.1).
  Puerta de acceso: paso libre 0,90 m (≥ 0,80 m, CTE DB-SUA, Anejo A, itinerario accesible).
"""
import re
import time

import bmesh
import bpy
import ifcopenshell
import ifcopenshell.api.aggregate
import ifcopenshell.api.context
import ifcopenshell.api.feature
import ifcopenshell.api.geometry as geom
import ifcopenshell.api.project
import ifcopenshell.api.root
import ifcopenshell.api.spatial
import ifcopenshell.api.unit
import ifcopenshell.geom
import numpy as np
from mathutils import Vector

# --- Parámetros (coinciden con crates/city_app/src/pilot.rs) ---------------------------------------
F = 24.0        # huella construida (m)
H = 3.5         # altura de planta (m)
SLAB_T = 0.3    # canto de forjado (m)
COL = 0.6       # lado de pilar (m)
WALL_T = 0.2    # espesor del muro de fachada (m)
WALL_Y = F / 2 - WALL_T  # cara interior del muro de fachada (Blender Y)
DOOR_W, DOOR_H = 1.0, 2.1  # hueco
JAMB = 0.05     # ancho de jamba / cabecero
LEAF_T = 0.04   # espesor de hoja
# Escalera
RISERS = 20
RISE = H / RISERS          # 0,175 m
GOING = 0.28
RUN = (RISERS - 1) * GOING  # 5,32 m
STAIR_W = 1.0
STAIR_X0, STAIR_Y0 = -8.0, -6.0  # arranque (Blender), sube hacia +X
WAIST = 0.2
HEADROOM = 2.2
STAIRWELL_X0 = STAIR_X0 + (H - SLAB_T - HEADROOM - RISE) / (RISE / GOING)  # primer punto con 2,20 m libres

t0 = time.perf_counter()
timings = {}


def M(x=0.0, y=0.0, z=0.0):
    m = np.eye(4)
    m[:3, 3] = (x, y, z)
    return m


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]


# --- 1. IFC ----------------------------------------------------------------------------------------
f = ifcopenshell.api.project.create_file(version="IFC4")
project = ifcopenshell.api.root.create_entity(f, ifc_class="IfcProject", name="Open City piloto d0_0_m01_01")
ifcopenshell.api.unit.assign_unit(f, length={"is_metric": True, "raw": "METERS"})
model = ifcopenshell.api.context.add_context(f, context_type="Model")
body = ifcopenshell.api.context.add_context(f, context_type="Model", context_identifier="Body", target_view="MODEL_VIEW", parent=model)
site = ifcopenshell.api.root.create_entity(f, ifc_class="IfcSite", name="Parcela")
building = ifcopenshell.api.root.create_entity(f, ifc_class="IfcBuilding", name="Piloto (residencial vivienda)")
ifcopenshell.api.aggregate.assign_object(f, products=[site], relating_object=project)
ifcopenshell.api.aggregate.assign_object(f, products=[building], relating_object=site)
storeys = []
for lvl in range(4):
    st = ifcopenshell.api.root.create_entity(f, ifc_class="IfcBuildingStorey", name=f"Nivel {lvl}")
    ifcopenshell.api.geometry.edit_object_placement(f, product=st, matrix=M(z=lvl * H))
    ifcopenshell.api.aggregate.assign_object(f, products=[st], relating_object=building)
    storeys.append(st)


def element(ifc_class, name, rep, matrix, storey):
    el = ifcopenshell.api.root.create_entity(f, ifc_class=ifc_class, name=name)
    ifcopenshell.api.geometry.edit_object_placement(f, product=el, matrix=matrix)
    ifcopenshell.api.geometry.assign_representation(f, product=el, representation=rep)
    ifcopenshell.api.spatial.assign_container(f, products=[el], relating_structure=storey)
    return el


def box_rep(sx, sy, sz):
    """Prisma sx × sy × sz con origen en su esquina de mínimos."""
    return geom.add_slab_representation(f, context=body, depth=sz, polyline=rect(0, 0, sx, sy))


def opening_in(host, x0, y0, z0, sx, sy, sz, name):
    op = ifcopenshell.api.root.create_entity(f, ifc_class="IfcOpeningElement", name=name)
    ifcopenshell.api.geometry.edit_object_placement(f, product=op, matrix=M(x0, y0, z0))
    ifcopenshell.api.geometry.assign_representation(f, product=op, representation=box_rep(sx, sy, sz))
    ifcopenshell.api.feature.add_feature(f, feature=op, element=host)
    return op


def stair_rep():
    """Tramo recto: perfil en X-Z (peldaños + losa de zanca) extruido WIDTH en Y."""
    prof = [(0.0, 0.0)]
    for i in range(RISERS - 1):
        prof += [(i * GOING, (i + 1) * RISE), ((i + 1) * GOING, (i + 1) * RISE)]
    prof.append((RUN, H))  # última contrahuella: llega a la cota del forjado superior
    slope = RISE / GOING
    prof += [(RUN, slope * RUN - WAIST), (WAIST / slope, 0.0)]
    n = len(prof)
    verts = [(x, 0.0, z) for x, z in prof] + [(x, STAIR_W, z) for x, z in prof]
    faces = [list(range(n))[::-1], list(range(n, 2 * n))]
    faces += [[i, (i + 1) % n, n + (i + 1) % n, n + i] for i in range(n)]
    return geom.add_mesh_representation(f, context=body, vertices=[verts], faces=[faces])


def slab(node_id, z_bottom, depth, storey):
    return element("IfcSlab", f"struct_{node_id}", box_rep(F, F, depth), M(-F / 2, -F / 2, z_bottom), storey)


slab(1, -0.5, 0.5, storeys[0])  # cimentación
for lvl in range(3):
    base, z0 = 100 * lvl, lvl * H
    for k in range(4):
        sx = -1.0 if k % 2 == 0 else 1.0
        sz_game = -1.0 if k < 2 else 1.0
        p = F / 2 - COL / 2
        prof = f.create_entity("IfcRectangleProfileDef", ProfileType="AREA", XDim=COL, YDim=COL)
        rep = geom.add_profile_representation(f, context=body, profile=prof, depth=H - SLAB_T)
        element("IfcColumn", f"struct_{base + 10 + k}", rep, M(sx * p, -sz_game * p, z0), storeys[lvl])
    length = F - 1.2
    wall = element("IfcWall", f"struct_{base + 20}", box_rep(length, WALL_T, H - SLAB_T), M(-length / 2, WALL_Y, z0), storeys[lvl])
    if lvl == 0:
        op = opening_in(wall, -DOOR_W / 2, WALL_Y - 0.05, 0.0, DOOR_W, WALL_T + 0.1, DOOR_H, "hueco_portal_1")
        # Marco: dos jambas y cabecero, en un elemento propio (portal_<uid>_frame).
        frame_items = []
        for x0, y0, z0_, sx_, sy_, sz_ in (
            (-DOOR_W / 2, 0, 0, JAMB, WALL_T, DOOR_H - JAMB),
            (DOOR_W / 2 - JAMB, 0, 0, JAMB, WALL_T, DOOR_H - JAMB),
            (-DOOR_W / 2, 0, DOOR_H - JAMB, DOOR_W, WALL_T, JAMB),
        ):
            pts = [(x0, y0, z0_), (x0 + sx_, y0, z0_), (x0 + sx_, y0 + sy_, z0_), (x0, y0 + sy_, z0_)]
            pts += [(x, y, z + sz_) for x, y, z in pts]
            fc = [[3, 2, 1, 0], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]]
            frame_items.append((pts, fc))
        frame_rep = geom.add_mesh_representation(f, context=body, vertices=[v for v, _ in frame_items], faces=[c for _, c in frame_items])
        element("IfcMember", "portal_1_frame", frame_rep, M(0, WALL_Y, 0), storeys[0])
        leaf_w = DOOR_W - 2 * JAMB
        leaf = element("IfcDoor", "portal_1_leaf", box_rep(leaf_w, LEAF_T, DOOR_H - JAMB), M(-leaf_w / 2, WALL_Y + (WALL_T - LEAF_T) / 2, 0), storeys[0])
        ifcopenshell.api.feature.add_filling(f, opening=op, element=leaf)
    top = slab(100 * (lvl + 1), (lvl + 1) * H - SLAB_T, SLAB_T, storeys[lvl + 1])
    if lvl < 2:  # tramo de escalera de esta planta y su hueco en el forjado superior
        element("IfcStairFlight", f"struct_{base + 30}", stair_rep(), M(STAIR_X0, STAIR_Y0, z0), storeys[lvl])
        opening_in(top, STAIRWELL_X0, STAIR_Y0 - 0.1, (lvl + 1) * H - SLAB_T - 0.05, STAIR_X0 + RUN - STAIRWELL_X0, STAIR_W + 0.2, SLAB_T + 0.1, f"hueco_escalera_{lvl}")
    inner = F - 2 * COL
    sp = ifcopenshell.api.root.create_entity(f, ifc_class="IfcSpace", name=f"room_vol_{lvl:02d}_{lvl + 1:02d}")  # <id> único en la parcela (DECISIONES_FASE1 §2.16)
    ifcopenshell.api.geometry.edit_object_placement(f, product=sp, matrix=M(-inner / 2, -inner / 2, z0))
    ifcopenshell.api.geometry.assign_representation(f, product=sp, representation=box_rep(inner, inner, H - SLAB_T))
    ifcopenshell.api.aggregate.assign_object(f, products=[sp], relating_object=storeys[lvl])

f.write(IFC_PATH)
timings["ifc_s"] = time.perf_counter() - t0

# --- 2. Carga en Bonsai (reinicia el archivo abierto) -----------------------------------------------
t1 = time.perf_counter()
bpy.ops.bim.load_project(filepath=IFC_PATH)
scene = bpy.context.scene
timings["bonsai_s"] = time.perf_counter() - t1

# --- 3. Conversión al contrato ---------------------------------------------------------------------
t2 = time.perf_counter()
dg = bpy.context.evaluated_depsgraph_get()
cols = {}
for name in ("lod0", "lod1", "lod2", "interior", "collision"):
    c = bpy.data.collections.new(f"export_{name}")
    scene.collection.children.link(c)
    cols[name] = c

settings = ifcopenshell.geom.settings()
settings.set("use-world-coords", True)


def opening_boxes(ifc_el):
    boxes = []
    for rel in getattr(ifc_el, "HasOpenings", []) or []:
        sh = ifcopenshell.geom.create_shape(settings, rel.RelatedOpeningElement)
        v = np.array(sh.geometry.verts).reshape(-1, 3)
        boxes.append((v.min(0), v.max(0)))
    return boxes


def world_mesh(src):
    me = bpy.data.meshes.new_from_object(src.evaluated_get(dg))
    me.transform(src.matrix_world)
    return me


def link(name, data, coll, parent=None):
    o = bpy.data.objects.new(name, data)
    coll.objects.link(o)
    if parent is not None:
        o.parent = parent
    return o


def box_mesh(name, lo, hi):
    me = bpy.data.meshes.new(name)
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co = Vector([lo[i] + (v.co[i] + 0.5) * (hi[i] - lo[i]) for i in range(3)])
    bm.to_mesh(me)
    bm.free()
    return me


def hull_mesh(name, me_src):
    bm = bmesh.new()
    bm.from_mesh(me_src)
    res = bmesh.ops.convex_hull(bm, input=bm.verts)
    bmesh.ops.delete(bm, geom=res["geom_interior"] + res["geom_unused"], context="VERTS")
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    return me


def box_minus(lo, hi, holes):
    """Cajas alineadas que cubren [lo, hi] menos los huecos (todas convexas)."""
    cuts = [sorted({lo[a], hi[a], *[min(max(h[0][a], lo[a]), hi[a]) for h in holes], *[min(max(h[1][a], lo[a]), hi[a]) for h in holes]}) for a in range(3)]

    def solid(c):
        return not any(all(h[0][a] - 1e-6 <= c[a] <= h[1][a] + 1e-6 for a in range(3)) for h in holes)

    boxes = []
    for k in range(len(cuts[2]) - 1):
        for j in range(len(cuts[1]) - 1):
            run = None
            for i in range(len(cuts[0]) - 1):
                c = [(cuts[0][i] + cuts[0][i + 1]) / 2, (cuts[1][j] + cuts[1][j + 1]) / 2, (cuts[2][k] + cuts[2][k + 1]) / 2]
                if solid(c):
                    run = [cuts[0][i] if run is None else run[0], cuts[0][i + 1]]
                elif run:
                    boxes.append(((run[0], cuts[1][j], cuts[2][k]), (run[1], cuts[1][j + 1], cuts[2][k + 1])))
                    run = None
            if run:
                boxes.append(((run[0], cuts[1][j], cuts[2][k]), (run[1], cuts[1][j + 1], cuts[2][k + 1])))
    # Fusión en Y y en Z de cajas con las mismas extensiones en los otros ejes.
    for axis in (1, 2):
        merged = True
        while merged:
            merged = False
            for a in range(len(boxes)):
                for b in range(len(boxes)):
                    if a == b:
                        continue
                    A, B = boxes[a], boxes[b]
                    others = [x for x in range(3) if x != axis]
                    if all(abs(A[0][x] - B[0][x]) < 1e-6 and abs(A[1][x] - B[1][x]) < 1e-6 for x in others) and abs(A[1][axis] - B[0][axis]) < 1e-6:
                        lo2 = list(A[0]); hi2 = list(A[1]); hi2[axis] = B[1][axis]
                        boxes[a] = (tuple(lo2), tuple(hi2))
                        del boxes[b]
                        merged = True
                        break
                if merged:
                    break
    return boxes


def collider(name, src_obj, ifc_el, coll):
    me = world_mesh(src_obj)
    holes = opening_boxes(ifc_el) if ifc_el is not None else []
    if holes:
        v = np.array([x.co[:] for x in me.vertices])
        parts = [box_mesh(f"{name}_part{i}", lo, hi) for i, (lo, hi) in enumerate(box_minus(v.min(0), v.max(0), holes))]
    else:
        parts = [hull_mesh(name, me)]
    if len(parts) == 1:
        return link(name, parts[0], coll), 1
    parent = link(name, None, coll)
    for i, p in enumerate(parts):
        link(f"{name}_part{i}", p, coll, parent)
    return parent, len(parts)


report = {"struct": [], "portal": [], "room": [], "sin_mapear": [], "piezas_colision": {}}
bbox_lo, bbox_hi = np.full(3, 1e9), np.full(3, -1e9)
for ob in list(scene.objects):
    if ob.type != "MESH" or ob.users_collection[0].name.startswith("export_"):
        continue
    label = ob.name.split("/", 1)[-1]
    ifc_el = f.by_id(ob.BIMObjectProperties.ifc_definition_id) if ob.BIMObjectProperties.ifc_definition_id else None
    if label.startswith("struct_"):
        nid = int(label.split("_", 1)[1])
        is_interior = ifc_el is not None and ifc_el.is_a("IfcStairFlight")
        targets = ["interior"] if is_interior else ["lod0", "lod1"]
        for t in targets:
            o = link(f"struct_{nid}_mesh", world_mesh(ob), cols[t])
            if t == "lod0":
                v = np.array([x.co[:] for x in o.data.vertices])
                bbox_lo, bbox_hi = np.minimum(bbox_lo, v.min(0)), np.maximum(bbox_hi, v.max(0))
        _, n = collider(f"struct_{nid}_col", ob, ifc_el, cols["collision"])
        report["piezas_colision"][nid] = n
        report["struct"].append(nid)
    elif label.startswith("portal_"):
        me = world_mesh(ob)
        if label.endswith("_leaf"):
            # Pivote de la hoja en la bisagra (lado −X del hueco), a cota 0.
            v = np.array([x.co[:] for x in me.vertices])
            hinge = Vector((v[:, 0].min(), (v[:, 1].min() + v[:, 1].max()) / 2, 0.0))
            me.transform(__import__("mathutils").Matrix.Translation(-hinge))
            o = link(label, me, cols["lod0"])
            o.location = hinge
            uid = label.split("_")[1]
            collider(f"portal_{uid}_col", ob, None, cols["collision"])
        else:
            link(label, me, cols["lod0"])
        report["portal"].append(label)
    elif label.startswith("room_vol_"):
        link(label, world_mesh(ob), cols["interior"])
        report["room"].append(label)
    else:
        report["sin_mapear"].append(ob.name)

# Enlaces de navegación de las escaleras (nav_link_<id>_a/_b, documento 04 §5).
for i, lvl in enumerate(range(2), start=1):
    a = link(f"nav_link_{i}_a", None, cols["interior"])
    a.location = (STAIR_X0 - 0.5, STAIR_Y0 + STAIR_W / 2, lvl * H)
    b = link(f"nav_link_{i}_b", None, cols["interior"])
    b.location = (STAIR_X0 + RUN + 0.5, STAIR_Y0 + STAIR_W / 2, (lvl + 1) * H)
# LOD2: caja proxy de la envolvente (documento 04 §1).
link("lod2_proxy", box_mesh("lod2_proxy", bbox_lo, bbox_hi), cols["lod2"])
timings["convertir_s"] = time.perf_counter() - t2


# --- 4. Exportación --------------------------------------------------------------------------------
def tris(coll):
    n = 0
    for o in coll.all_objects:
        if o.type == "MESH":
            o.data.calc_loop_triangles()
            n += len(o.data.loop_triangles)
    return n


t3 = time.perf_counter()
win = bpy.context.window_manager.windows[0]
area = next(a for a in win.screen.areas if a.type == "VIEW_3D")
files = {}
for key, fname in (("lod0", "exterior_lod0.glb"), ("lod1", "exterior_lod1.glb"), ("lod2", "exterior_lod2.glb"), ("interior", "interior.glb"), ("collision", "collision.glb")):
    for o in scene.objects:
        o.select_set(False)
    for o in cols[key].all_objects:
        # Blender exige nombres únicos: LOD0 y LOD1 comparten nombres (struct_<id>_mesh), así que antes
        # de exportar cada colección se le devuelven los nombres exactos (el otro objeto recibe el sufijo).
        base = re.sub(r"\.\d{3}$", "", o.name)
        if o.name != base:
            o.rename(base, mode="ALWAYS")
        o.select_set(True)
    with bpy.context.temp_override(window=win, area=area, scene=scene, active_object=cols[key].all_objects[0]):
        bpy.ops.export_scene.gltf(filepath=f"{OUT_DIR}/{fname}", export_format="GLB", use_selection=True, export_yup=True, export_apply=True, export_materials="NONE", export_extras=False)
    files[fname] = {"nodos": len(cols[key].all_objects), "triangulos": tris(cols[key])}
timings["exportar_s"] = time.perf_counter() - t3
timings["total_s"] = time.perf_counter() - t0
report["struct"].sort()
result = {"salidas": files, "mapeo": report, "tiempos": {k: round(v, 3) for k, v in timings.items()}}
