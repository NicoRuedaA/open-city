"""Procesa un modelo Poly Haven (glTF) a GLB hi/lo para Bevy.

Lo invoca tools/polyhaven/import.py con Blender en modo background:
    blender -b --factory-startup -noaudio --python blender_process.py -- \
        <entrada.gltf> <salida.glb> <nombre> <hi_max_tris> <lo_max_tris> <colgar 0/1>

Normaliza el modelo: origen en el suelo (y=0 en glTF; la lampara de techo
con colgar=1 deja el origen en el anclaje y cuelga hacia -y), centrado en
x/z, metros, frente hacia +Z en glTF (los modelos Poly Haven miran a -Y en
Blender y la exportacion Y-up lo convierte a +Z, como los Meshy de Nico).
Duplica la malla en dos nodos raiz `<nombre>-hi` y `<nombre>-lo`, diezmados
por colapso al presupuesto de triangulos (el juego alterna visibilidad por
distancia, city_render::meshy::lod_swap). Las texturas salen embebidas;
import.py las extrae a KTX2/BC7 externas.
"""
import bpy
import json
import sys
from mathutils import Vector

argv = sys.argv[sys.argv.index("--") + 1:]
src, dst, name = argv[0], argv[1], argv[2]
hi_max, lo_max, hang = int(argv[3]), int(argv[4]), argv[5] == "1"

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
for obj in list(bpy.context.scene.objects):
    if obj.type != "MESH":
        bpy.data.objects.remove(obj, do_unlink=True)
objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
# Transformaciones aplicadas: la geometria queda en coordenadas de mundo.
bpy.ops.object.select_all(action="SELECT")
bpy.context.view_layer.objects.active = objs[0]
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)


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
offset = Vector((-(lo.x + hi.x) / 2, -(lo.y + hi.y) / 2, -hi.z if hang else -lo.z))
for o in objs:
    o.location += offset
total = tris(objs)
dims = [round(hi.x - lo.x, 3), round(hi.z - lo.z, 3), round(hi.y - lo.y, 3)]  # glTF: x, alto, fondo


def make_lod(suffix, max_tris):
    ratio = min(1.0, max_tris / total) if total else 1.0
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


hi_objs = make_lod("hi", hi_max)
lo_objs = make_lod("lo", lo_max)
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
    "source_tris": total,
    "hi_tris": tris(hi_objs),
    "lo_tris": tris(lo_objs),
}))
