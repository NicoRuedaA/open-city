"""Añade la nube en el sistema local de la malla y guarda una copia de revisión."""

import csv
import sys
from pathlib import Path

import bpy

folder = Path(sys.argv[sys.argv.index('--') + 1]).resolve()
target = folder / 'revision.blend'
if not bpy.data.filepath or Path(bpy.data.filepath).resolve() == target:
    raise ValueError('Abre el .blend del modelo original antes de añadir la nube.')
collection = bpy.data.collections.new('LiDAR · referencia')
bpy.context.scene.collection.children.link(collection)
collection.hide_render = True
groups = {'Suelo': [], 'Vegetación': [], 'Edificios': []}
with (folder / 'puntos.csv').open() as source:
    for row in csv.DictReader(source):
        name = {'2': 'Suelo', '6': 'Edificios'}.get(row['clase'], 'Vegetación')
        groups[name].append(tuple(float(row[k]) for k in 'xyz'))
bpy.ops.object.select_all(action='DESELECT')
for name, vertices in groups.items():
    if not vertices:
        continue
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], [])
    mesh.update()
    obj = bpy.data.objects.new('LiDAR · ' + name, mesh)
    obj.show_in_front = True
    collection.objects.link(obj)
    if name == 'Edificios':
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
    print(name, len(vertices))
bpy.ops.wm.save_as_mainfile(filepath=str(target), copy=True)
