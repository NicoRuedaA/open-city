"""Procesa la estatua ecuestre Bronze Monarch (Meshy, FBX remesh quad) para Open City.

Uso (lo invoca tools/meshy/import_estatua.py):
    blender -b --factory-startup -noaudio --python estatua_blender.py -- \
        <estatua.fbx> <dir-salida>

Salida: estatua-hi.glb / estatua-mid.glb / estatua-lo.glb (sin materiales)
con origen en la base (y=0 en glTF) y altura total 4,60 m, la misma
que la ecuestre anterior sobre el plinto. La fuente trae el caballo en
diagonal pero con la cabeza hacia -X/+Z en glTF, al revés que el
modelo que sustituye (+X/-Z): se gira 180° para que el giro de
colocación en plaza.rs no cambie (comprobado en captura: sin el
giro miraba al noreste en vez de al oeste-suroeste).
El exportador glTF de Blender voltea V a convención glTF; la fuente
Meshy trae UV en convención Blender (origen abajo), así que no hay que
voltear nada más.
"""
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

TARGET_HEIGHT = 4.599
# Tris objetivo LOD1/LOD2 (LOD0 es la malla fuente triangulada).
MID_TRIS = 8000
LO_TRIS = 3000

src, out_dir = sys.argv[-2], Path(sys.argv[-1])
out_dir.mkdir(parents=True, exist_ok=True)

bpy.ops.object.select_all(action="SELECT")
bpy.ops.object.delete()
bpy.ops.import_scene.fbx(filepath=src)
objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
print("ESTATUA objetos:", [(o.name, len(o.data.polygons)) for o in objs])
assert len(objs) == 1, f"se esperaba 1 malla, hay {len(objs)}"
obj = objs[0]
bpy.context.view_layer.objects.active = obj
obj.select_set(True)
# Transformación del importador aplicada a la malla (queda en coords
# Blender: Z arriba; el frente FBX +Z pasa a -Y, que el exportador
# glTF devuelve a +Z).
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)


def bbox(o):
    vs = [v.co for v in o.data.vertices]
    lo = Vector((min(v[i] for v in vs) for i in range(3)))
    hi = Vector((max(v[i] for v in vs) for i in range(3)))
    return lo, hi


lo, hi = bbox(obj)
print("ESTATUA bbox Blender min", tuple(round(v, 3) for v in lo),
      "max", tuple(round(v, 3) for v in hi),
      "dims", tuple(round(hi[i] - lo[i], 3) for i in range(3)))

# --- Limpieza barata: cerrar huecos y unificar winding ---------------
bm = bmesh.new()
bm.from_mesh(obj.data)
boundary = [e for e in bm.edges if len(e.link_faces) == 1]
print("ESTATUA aristas de borde:", len(boundary))
if boundary:
    res = bmesh.ops.holes_fill(bm, edges=boundary, sides=0)
    print("ESTATUA caras de relleno:", len(res["faces"]))
# Winding consistente hacia fuera (1 conflicto en la fuente).
bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
bm.to_mesh(obj.data)
bm.free()
obj.data.update()

# --- Escala y origen: base en z=0 (Blender), centro XZ en 0 -------
lo, hi = bbox(obj)
scale = TARGET_HEIGHT / (hi.z - lo.z)
cx, cy = (lo.x + hi.x) / 2, (lo.y + hi.y) / 2
for v in obj.data.vertices:
    # Giro de 180° en planta (x, y negados): ver cabecera.
    v.co = Vector((-(v.co.x - cx) * scale,
                   -(v.co.y - cy) * scale,
                   (v.co.z - lo.z) * scale))
obj.data.update()
lo, hi = bbox(obj)
print("ESTATUA escalado dims", tuple(round(hi[i] - lo[i], 3) for i in range(3)),
      "min", tuple(round(v, 3) for v in lo))


def export(o, name):
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    bpy.ops.export_scene.gltf(
        filepath=str(out_dir / f"{name}.glb"),
        export_format="GLB",
        export_apply=True,
        export_materials="NONE",
        use_selection=True,
    )
    tris = sum(len(p.vertices) - 2 for p in o.data.polygons)
    print(f"ESTATUA {name}: {tris} tris, {len(o.data.vertices)} verts")
    return tris


hi_tris = export(obj, "estatua-hi")

for name, target in (("estatua-mid", MID_TRIS), ("estatua-lo", LO_TRIS)):
    dup = obj.copy()
    dup.data = obj.data.copy()
    bpy.context.scene.collection.objects.link(dup)
    mod = dup.modifiers.new("decimate", "DECIMATE")
    mod.decimate_type = "COLLAPSE"
    mod.ratio = target / hi_tris
    mod.use_collapse_triangulate = True
    bpy.context.view_layer.objects.active = dup
    bpy.ops.object.modifier_apply(modifier=mod.name)
    export(dup, name)
    bpy.data.objects.remove(dup, do_unlink=True)

print("ESTATUA_OK")
