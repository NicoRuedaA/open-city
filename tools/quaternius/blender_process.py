"""Procesa un modelo de interior Quaternius (GLB de Poly Pizza) a GLB hi/lo.

Lo invoca tools/quaternius/import.py con Blender en modo background:
    blender -b --factory-startup -noaudio --python blender_process.py -- \
        <entrada.glb> <salida.glb> <nombre> <ancho_objetivo_m> <giro_z_grados>

Los modelos del Ultimate House Interior Pack vienen a escala de autor
(~1,8x el tamaño real: la nevera mide 3,3 m) con el frente hacia -Y en
Blender. Se normalizan como los Poly Haven: metros reales (escala
uniforme hasta el ancho objetivo), origen en el suelo centrado en x/z,
frente hacia +Z en glTF, y dos nodos raiz `<nombre>-hi` / `<nombre>-lo`
(lo diezmado al 45 %; el juego alterna por distancia, city_render::meshy).
El giro Z previo sirve para la bañera, cuyo eje largo viene en Y.
El recoloreo de materiales lo hace import.py sobre el GLB resultante.
"""
import bpy
import json
import math
import sys
from mathutils import Vector

argv = sys.argv[sys.argv.index("--") + 1:]
src, dst, name = argv[0], argv[1], argv[2]
target_w, yaw_deg = float(argv[3]), float(argv[4])

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
for obj in list(bpy.context.scene.objects):
    if obj.type != "MESH":
        bpy.data.objects.remove(obj, do_unlink=True)
objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
bpy.ops.object.select_all(action="SELECT")
bpy.context.view_layer.objects.active = objs[0]
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
if yaw_deg:
    for o in objs:
        o.rotation_mode = "XYZ"  # el import glTF deja cuaternión: el euler se ignoraría
        o.rotation_euler.z = math.radians(yaw_deg)
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=False)
    bpy.context.view_layer.update()


def bbox(objects):
    lo = Vector((1e9,) * 3)
    hi = Vector((-1e9,) * 3)
    for o in objects:
        for c in o.bound_box:
            w = o.matrix_world @ Vector(c)
            lo = Vector(map(min, lo, w))
            hi = Vector(map(max, hi, w))
    return lo, hi


def tris(objects):
    return sum(len(p.vertices) - 2 for o in objects for p in o.data.polygons)


lo, hi = bbox(objs)
scale = target_w / max(hi.x - lo.x, 1e-6)
for o in objs:
    o.scale = (scale, scale, scale)
bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
bpy.context.view_layer.update()
lo, hi = bbox(objs)
offset = Vector((-(lo.x + hi.x) / 2, -(lo.y + hi.y) / 2, -lo.z))
for o in objs:
    o.location += offset
total = tris(objs)
dims = [round(hi.x - lo.x, 3), round(hi.z - lo.z, 3), round(hi.y - lo.y, 3)]


def make_lod(suffix, ratio):
    root = bpy.data.objects.new(f"{name}-{suffix}", None)
    bpy.context.scene.collection.objects.link(root)
    copies = []
    for o in objs:
        copy = o.copy()
        copy.data = o.data.copy()
        copy.name = f"{name}_{suffix}_{o.name}"[:60]
        bpy.context.scene.collection.objects.link(copy)
        copy.parent = root
        if ratio < 1.0:
            mod = copy.modifiers.new("decimate", "DECIMATE")
            mod.decimate_type = "COLLAPSE"
            mod.ratio = ratio
            mod.use_collapse_triangulate = True
            deps = bpy.context.evaluated_depsgraph_get()
            evaluated = copy.evaluated_get(deps)
            copy.data = bpy.data.meshes.new_from_object(evaluated, depsgraph=deps)
            copy.modifiers.clear()
        copies.append(copy)
    return copies


hi_objs = make_lod("hi", 1.0)
lo_objs = make_lod("lo", 0.45)
for o in objs:
    bpy.data.objects.remove(o, do_unlink=True)

bpy.ops.object.select_all(action="SELECT")
bpy.ops.export_scene.gltf(
    filepath=dst,
    export_format="GLB",
    export_apply=True,
    export_yup=True,
    export_materials="EXPORT",
    export_image_format="AUTO",
)
print("RESULT " + json.dumps({
    "dims_m": dims,
    "scale": round(scale, 4),
    "source_tris": total,
    "hi_tris": tris(hi_objs),
    "lo_tris": tris(lo_objs),
}))
