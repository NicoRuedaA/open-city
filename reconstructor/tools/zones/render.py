"""Escena de estudio a partir de una ficha de zona, sin modificar los GLB."""

import argparse
import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector


def blender(xyz):
    x, y, z = xyz
    return Vector((x, -z, y))


def load(folder, item, lod):
    path = (folder / item[lod]).resolve()
    if not path.is_relative_to(folder) or path.suffix != '.glb':
        raise ValueError('Usa un GLB local de la zona')
    bpy.ops.import_scene.gltf(filepath=str(path))
    pivot = bpy.data.objects.new(path.stem, None)
    bpy.context.collection.objects.link(pivot)
    for obj in bpy.context.selected_objects:
        if not obj.parent:
            obj.parent = pivot
    pivot.location = blender(item['at'])
    pivot.rotation_euler.z = item['yaw']


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('zona', type=Path)
    parser.add_argument('vista')
    parser.add_argument('--lod1', action='store_true')
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1 :])
    spec = json.loads(args.zona.read_text())
    eye, target, fov = spec['views'][args.vista]
    lod = 'lod1' if args.lod1 else 'file'
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for item in spec['models']:
        load(args.zona.resolve().parent, item, lod)
    scene = bpy.context.scene
    bpy.ops.object.camera_add(location=blender(eye))
    scene.camera = camera = bpy.context.object
    camera.rotation_euler = (blender(target) - blender(eye)).to_track_quat('-Z', 'Y').to_euler()
    camera.data.sensor_fit = 'VERTICAL'
    camera.data.lens = camera.data.sensor_height / (2 * math.tan(math.radians(fov) / 2))
    scene.world = bpy.data.worlds.new('Estudio')
    if not scene.world.node_tree:
        scene.world.use_nodes = True
    sky = scene.world.node_tree.nodes.get('Background')
    sky.inputs['Color'].default_value = (0.58, 0.76, 0.93, 1)
    sky.inputs['Strength'].default_value = 0.88
    bpy.ops.object.light_add(type='SUN')
    sun = bpy.context.object
    sun.rotation_euler = Vector((0.75, 0.48, -1)).to_track_quat('-Z', 'Y').to_euler()
    sun.data.energy = 3.2
    sun.data.angle = 0.12
    sun.data.color = (1, 0.89, 0.73)
    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.samples = 8
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 3
    scene.view_settings.look = 'AgX - Medium High Contrast'
    scene.render.resolution_x, scene.render.resolution_y = spec.get('resolution', {}).get(
        args.vista, [1280, 900]
    )
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = 'WEBP'
    scene.render.image_settings.quality = 92
    out = Path(__file__).resolve().parents[2] / 'data' / 'estudio'
    suffix = '-lod1' if args.lod1 else ''
    name = f'{spec["id"]}-{args.vista}{suffix}'
    if Path(name).name != name:
        raise ValueError('Nombre de salida no válido')
    out.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(out / (name + '.webp'))
    bpy.ops.render.render(write_still=True)


if __name__ == '__main__':
    main()
