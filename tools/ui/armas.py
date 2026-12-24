"""Fotos de lado de las armas para sus iconos. Blender, sin ventana:
blender -b --python tools/ui/armas.py -- assets/quaternius <carpeta de salida>"""
import math
import sys

import bpy
from mathutils import Matrix, Vector

src, out = sys.argv[sys.argv.index("--") + 1 :]
# Giro en el plano (grados) para que las largas quepan en el cuadro.
for name, turn in (("pistol", 12), ("rifle", 38), ("launcher", 38)):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=f"{src}/{name}.glb")
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    spin = Matrix.Rotation(math.radians(-turn), 4, "Y")
    for o in [o for o in bpy.data.objects if o.parent is None]:
        o.matrix_world = spin @ o.matrix_world
    bpy.context.view_layer.update()
    pts = [o.matrix_world @ v.co for o in meshes for v in o.data.vertices]
    lo = Vector([min(p[i] for p in pts) for i in range(3)])
    hi = Vector([max(p[i] for p in pts) for i in range(3)])
    mid = (lo + hi) / 2
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = max(hi.x - lo.x, hi.z - lo.z) * 1.02
    cam.location = (mid.x, lo.y - 5, mid.z)
    cam.rotation_euler = (math.radians(90), 0, 0)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 4
    sun.rotation_euler = (math.radians(50), math.radians(-25), 0)
    sc = bpy.context.scene
    for o in (cam, sun):
        sc.collection.objects.link(o)
    sc.world = bpy.data.worlds.new("w")
    sc.world.use_nodes = True
    sc.world.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
    sc.world.node_tree.nodes["Background"].inputs[1].default_value = 0.7
    sc.camera = cam
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 32
    sc.render.film_transparent = True
    sc.view_settings.view_transform = "Standard"
    sc.render.resolution_x = sc.render.resolution_y = 900
    sc.render.filepath = f"{out}/{name}.png"
    bpy.ops.render.render(write_still=True)
