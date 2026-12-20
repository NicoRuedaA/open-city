"""Regenera el LOD lo de un modelo Meshy diezmando el hi con Blender.

Uso (lo invoca tools/meshy/import.py cuando el lo fuente trae el mapeo
UV roto, área UV total >> 1):
    blender -b --factory-startup -noaudio --python decimate_lo.py -- \
        <fuente.glb> <ratio> <salida.glb>

El Decimate COLLAPSE de Blender interpola el UV por isla y no cruza
costuras, a diferencia del diezmado que produjo los lo de tren, taxi,
banco y reloj (área UV 16-67x el atlas, textura en franjas).
"""
import sys

import bpy

src, ratio, out = sys.argv[-3], float(sys.argv[-2]), sys.argv[-1]
bpy.ops.object.select_all(action="SELECT")
bpy.ops.object.delete()
bpy.ops.import_scene.gltf(filepath=src)
objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
hi = next((o for o in objs if o.name.endswith("-hi")), objs[0])
for o in objs:
    if o is not hi:
        bpy.data.objects.remove(o, do_unlink=True)
mod = hi.modifiers.new("decimate", "DECIMATE")
mod.decimate_type = "COLLAPSE"
mod.ratio = ratio
mod.use_collapse_triangulate = True
bpy.context.view_layer.objects.active = hi
bpy.ops.object.modifier_apply(modifier=mod.name)
bpy.ops.export_scene.gltf(
    filepath=out, export_format="GLB", export_apply=True, export_materials="NONE"
)
print("DECIMATE_OK", sum(len(p.vertices) - 2 for p in hi.data.polygons))
