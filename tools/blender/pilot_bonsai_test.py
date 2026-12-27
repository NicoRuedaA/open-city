"""Prueba de Bonsai/IfcOpenShell con el edificio piloto (docs/RECURSOS_REUTILIZABLES.md §7.3).

Se ejecuta dentro de Blender 5.3 con la extensión Bonsai activa. Pasos:
  1. Genera el IFC del piloto: un elemento IFC por nodo estructural de
     ciudades/ejemplo/parcels/d0_0_m01_01/manifest.toml, con las medidas de crates/city_app/src/pilot.rs.
  2. Lo carga con Bonsai en una escena nueva.
  3. Convierte los objetos al contrato de nombres del documento 04 §5 (copias, sin tocar el IFC).
  AVISO: el paso 2 reinicia el archivo .blend abierto.
  4. Exporta exterior_lod0.glb, collision.glb e interior.glb y mide triángulos y tiempos.

Ejes: Blender Z arriba. El exportador glTF (+Y arriba) convierte Blender +Y en glTF −Z, así que
la fachada (−Z local del juego, documento 04 §2) se modela hacia Blender +Y.
Variables de entrada: OUT_DIR (carpeta de salida).
"""
import time
import bpy
import numpy as np
import ifcopenshell
import ifcopenshell.api.aggregate
import ifcopenshell.api.context
import ifcopenshell.api.feature
import ifcopenshell.api.geometry as geom
import ifcopenshell.api.project
import ifcopenshell.api.root
import ifcopenshell.api.spatial
import ifcopenshell.api.unit

F = 24.0      # huella construida (m)
H = 3.5       # altura de planta (m)
SLAB_T = 0.3  # canto de forjado (m)
COL = 0.6     # lado de pilar (m)
WALL_T = 0.2  # espesor de muro de fachada (m)
DOOR_W, DOOR_H = 1.0, 2.1

t0 = time.perf_counter()
timings = {}


def M(x=0.0, y=0.0, z=0.0):
    m = np.eye(4)
    m[:3, 3] = (x, y, z)
    return m


f = ifcopenshell.api.project.create_file(version="IFC4")
project = ifcopenshell.api.root.create_entity(f, ifc_class="IfcProject", name="Open City piloto d0_0_m01_01")
# Sin argumentos assign_unit fija el milímetro; los perfiles creados a mano usan unidades del proyecto.
ifcopenshell.api.unit.assign_unit(f, length={"is_metric": True, "raw": "METERS"})
model = ifcopenshell.api.context.add_context(f, context_type="Model")
body = ifcopenshell.api.context.add_context(
    f, context_type="Model", context_identifier="Body", target_view="MODEL_VIEW", parent=model
)
site = ifcopenshell.api.root.create_entity(f, ifc_class="IfcSite", name="Parcela")
building = ifcopenshell.api.root.create_entity(f, ifc_class="IfcBuilding", name="Piloto")
ifcopenshell.api.aggregate.assign_object(f, products=[site], relating_object=project)
ifcopenshell.api.aggregate.assign_object(f, products=[building], relating_object=site)
storeys = []
for lvl in range(4):
    st = ifcopenshell.api.root.create_entity(f, ifc_class="IfcBuildingStorey", name=f"Nivel {lvl}")
    ifcopenshell.api.geometry.edit_object_placement(f, product=st, matrix=M(z=lvl * H))
    ifcopenshell.api.aggregate.assign_object(f, products=[st], relating_object=building)
    storeys.append(st)

square = [(-F / 2, -F / 2), (F / 2, -F / 2), (F / 2, F / 2), (-F / 2, F / 2), (-F / 2, -F / 2)]


def place(el, rep, matrix, storey):
    ifcopenshell.api.geometry.edit_object_placement(f, product=el, matrix=matrix)
    ifcopenshell.api.geometry.assign_representation(f, product=el, representation=rep)
    ifcopenshell.api.spatial.assign_container(f, products=[el], relating_structure=storey)


def slab(node_id, z_bottom, depth, storey):
    el = ifcopenshell.api.root.create_entity(f, ifc_class="IfcSlab", name=f"struct_{node_id}")
    el.Tag = str(node_id)
    place(el, geom.add_slab_representation(f, context=body, depth=depth, polyline=square), M(z=z_bottom), storey)


slab(1, -0.5, 0.5, storeys[0])  # cimentación
door = None
for lvl in range(3):
    base = 100 * lvl
    z0 = lvl * H
    for k in range(4):
        sx = -1.0 if k % 2 == 0 else 1.0
        sz_game = -1.0 if k < 2 else 1.0
        p = F / 2 - COL / 2
        el = ifcopenshell.api.root.create_entity(f, ifc_class="IfcColumn", name=f"struct_{base + 10 + k}")
        el.Tag = str(base + 10 + k)
        prof = f.create_entity("IfcRectangleProfileDef", ProfileType="AREA", XDim=COL, YDim=COL)
        rep = geom.add_profile_representation(f, context=body, profile=prof, depth=H - SLAB_T)
        place(el, rep, M(sx * p, -sz_game * p, z0), storeys[lvl])
    # Muro de fachada (Blender +Y = −Z del juego).
    length = F - 1.2
    wall = ifcopenshell.api.root.create_entity(f, ifc_class="IfcWall", name=f"struct_{base + 20}")
    wall.Tag = str(base + 20)
    rep = geom.add_wall_representation(f, context=body, length=length, height=H - SLAB_T, thickness=WALL_T)
    place(wall, rep, M(-length / 2, F / 2 - 0.2, z0), storeys[lvl])
    if lvl == 0:
        opening = ifcopenshell.api.root.create_entity(f, ifc_class="IfcOpeningElement", name="hueco_portal_1")
        orep = geom.add_wall_representation(f, context=body, length=DOOR_W, height=DOOR_H, thickness=WALL_T * 3)
        ifcopenshell.api.geometry.edit_object_placement(f, product=opening, matrix=M(-DOOR_W / 2, F / 2 - 0.2 - WALL_T, 0.0))
        ifcopenshell.api.geometry.assign_representation(f, product=opening, representation=orep)
        ifcopenshell.api.feature.add_feature(f, feature=opening, element=wall)
        door = ifcopenshell.api.root.create_entity(f, ifc_class="IfcDoor", name="portal_1")
        door.Tag = "portal_1"
        drep = geom.add_door_representation(f, context=body, overall_height=DOOR_H, overall_width=DOOR_W, unit_scale=1.0)
        place(door, drep, M(-DOOR_W / 2, F / 2 - 0.2, 0.0), storeys[0])
        ifcopenshell.api.feature.add_filling(f, opening=opening, element=door)
    slab(100 * (lvl + 1), (lvl + 1) * H - SLAB_T, SLAB_T, storeys[lvl + 1])
    # Volumen de habitación de la planta (room_vol_<planta>_01).
    sp = ifcopenshell.api.root.create_entity(f, ifc_class="IfcSpace", name=f"room_vol_{lvl:02d}_01")
    inner = F - 2 * COL
    sq = [(-inner / 2, -inner / 2), (inner / 2, -inner / 2), (inner / 2, inner / 2), (-inner / 2, inner / 2), (-inner / 2, -inner / 2)]
    srep = geom.add_slab_representation(f, context=body, depth=H - SLAB_T, polyline=sq)
    ifcopenshell.api.geometry.edit_object_placement(f, product=sp, matrix=M(z=z0))
    ifcopenshell.api.geometry.assign_representation(f, product=sp, representation=srep)
    ifcopenshell.api.aggregate.assign_object(f, products=[sp], relating_object=storeys[lvl])

ifc_path = f"{OUT_DIR}/pilot.ifc"
f.write(ifc_path)
timings["generar_ifc_s"] = time.perf_counter() - t0

# 2. Cargar en Bonsai. ATENCIÓN: bim.load_project reinicia el archivo de Blender abierto
#    (se pierde la escena actual). Ejecutar solo con un archivo vacío o ya guardado.
t1 = time.perf_counter()
bpy.ops.bim.load_project(filepath=ifc_path)
scene = bpy.context.scene
timings["cargar_bonsai_s"] = time.perf_counter() - t1

# 3. Conversión al contrato (copias en colecciones de exportación).
t2 = time.perf_counter()
dg = bpy.context.evaluated_depsgraph_get()
cols = {}
for name in ("export_lod0", "export_collision", "export_interior"):
    c = bpy.data.collections.new(name)
    scene.collection.children.link(c)
    cols[name] = c
report = {"struct": [], "portal": [], "room": [], "sin_mapear": []}


def copy_as(src, new_name, coll):
    ev = src.evaluated_get(dg)
    me = bpy.data.meshes.new_from_object(ev)
    me.transform(src.matrix_world)
    o = bpy.data.objects.new(new_name, me)
    coll.objects.link(o)
    return o


for ob in list(scene.objects):
    if ob.type != "MESH":
        continue
    label = ob.name.split("/", 1)[-1]
    if label.startswith("struct_"):
        nid = label.split("_", 1)[1]
        copy_as(ob, f"struct_{nid}_mesh", cols["export_lod0"])
        copy_as(ob, f"struct_{nid}_col", cols["export_collision"])
        report["struct"].append(int(nid))
    elif label == "portal_1":
        copy_as(ob, "portal_1_leaf", cols["export_lod0"])
        copy_as(ob, "portal_1_col", cols["export_collision"])
        report["portal"].append(label)
    elif label.startswith("room_vol_"):
        copy_as(ob, label, cols["export_interior"])
        report["room"].append(label)
    else:
        report["sin_mapear"].append(ob.name)
timings["convertir_s"] = time.perf_counter() - t2


def tris(coll):
    n = 0
    for o in coll.objects:
        o.data.calc_loop_triangles()
        n += len(o.data.loop_triangles)
    return n


# 4. Exportar. El exportador glTF necesita un contexto de ventana con vista 3D.
t3 = time.perf_counter()
win = bpy.context.window_manager.windows[0]
area = next(a for a in win.screen.areas if a.type == "VIEW_3D")
out = {}
for coll, fname in (("export_lod0", "exterior_lod0.glb"), ("export_collision", "collision.glb"), ("export_interior", "interior.glb")):
    for o in scene.objects:
        o.select_set(False)
    for o in cols[coll].objects:
        o.select_set(True)
    path = f"{OUT_DIR}/{fname}"
    with bpy.context.temp_override(window=win, area=area, scene=scene, active_object=cols[coll].objects[0]):
        bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True, export_materials="NONE")
    out[fname] = {"objetos": len(cols[coll].objects), "triangulos": tris(cols[coll])}
timings["exportar_s"] = time.perf_counter() - t3
timings["total_s"] = time.perf_counter() - t0

report["struct"].sort()
result = {"ifc": ifc_path, "salidas": out, "mapeo": report, "tiempos": {k: round(v, 3) for k, v in timings.items()}}
