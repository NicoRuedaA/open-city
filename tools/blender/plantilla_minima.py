"""Plantilla mínima de Blender para parcelas de Open City (documento 06 §1, Fase 1).

Cubre: escala 1 unidad = 1 m, conversión de orientación al exportar y nomenclatura de nodos
(documento 04 §5). La plantilla completa (materiales PBR, jerarquía ampliada) es tarea de la Fase 2.

Uso (Blender 5.1 o superior, sin interfaz):
  crear la plantilla:
    blender -b --factory-startup --python plantilla_minima.py -- crear <ruta.blend>
  validar y exportar los 5 .glb de una parcela modelada sobre la plantilla:
    blender -b <parcela.blend> --python plantilla_minima.py -- exportar <carpeta_salida>

Convenciones (las mismas que tools/blender/pilot_build.py):
- Unidades métricas, escala 1,0: 1 unidad de Blender = 1 m.
- Blender Z arriba. La fachada principal se modela hacia Blender +Y; el exportador glTF (+Y arriba)
  la convierte en −Z, que es el frente de la parcela en el juego (documento 04 §2).
- Origen: centro de la huella, a cota base.
- Una colección por archivo .glb (documento 04 §3): exterior_lod0, exterior_lod1, exterior_lod2,
  interior, collision. LOD1 repite los nombres struct_<id>_mesh de LOD0; Blender les añade
  «.001» y el exportador se lo quita.
"""
import re
import sys

import bpy

COLLECTIONS = {
    "exterior_lod0": "exterior_lod0.glb",
    "exterior_lod1": "exterior_lod1.glb",
    "exterior_lod2": "exterior_lod2.glb",
    "interior": "interior.glb",
    "collision": "collision.glb",
}

# Nombres válidos por colección (documento 04 §5 y docs/DECISIONES_FASE1.md §2).
_STRUCT_MESH = r"struct_\d+_mesh"
_PORTAL_VIS = r"portal_\d+_(frame|leaf)"
PATTERNS = {
    "exterior_lod0": [_STRUCT_MESH, _PORTAL_VIS],
    "exterior_lod1": [_STRUCT_MESH, _PORTAL_VIS],
    "exterior_lod2": [r"lod2_proxy"],
    "interior": [_STRUCT_MESH, _PORTAL_VIS, r"room_vol_\d+_\d+", r"nav_link_\d+_[ab]"],
    "collision": [r"struct_\d+_col", r"struct_\d+_col_part\d+", r"static_col_\d+", r"portal_\d+_col"],
}


def base_name(name):
    return re.sub(r"\.\d{3}$", "", name)


# --- Crear ---------------------------------------------------------------------------------------
def crear(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.unit_settings.length_unit = "METERS"
    cols = {}
    for name in COLLECTIONS:
        c = bpy.data.collections.new(name)
        scene.collection.children.link(c)
        cols[name] = c

    def box(name, coll, size, loc, parent=None):
        me = bpy.data.meshes.new(name)
        sx, sy, sz = (s / 2 for s in size)
        v = [(x, y, z) for z in (-sz, sz) for y in (-sy, sy) for x in (-sx, sx)]
        f = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
        me.from_pydata(v, [], f)
        o = bpy.data.objects.new(name, me)
        o.location = loc
        o.parent = parent
        coll.objects.link(o)
        return o

    def empty(name, coll, loc, kind="PLAIN_AXES", size=0.3):
        o = bpy.data.objects.new(name, None)
        o.empty_display_type = kind
        o.empty_display_size = size
        o.location = loc
        coll.objects.link(o)
        return o

    # Ejemplo: losa (nodo 1) y muro de fachada (nodo 2) con una puerta (portal 1).
    for c in ("exterior_lod0", "exterior_lod1"):
        box("struct_1_mesh", cols[c], (8, 8, 0.3), (0, 0, 0.15))
        box("struct_2_mesh", cols[c], (8, 0.2, 3), (0, 3.9, 1.8))
    box("portal_1_frame", cols["exterior_lod0"], (1.1, 0.25, 2.15), (0, 4.1, 1.375))
    box("portal_1_leaf", cols["exterior_lod0"], (0.9, 0.04, 2.0), (0, 4.1, 1.3))
    box("lod2_proxy", cols["exterior_lod2"], (8, 8, 3.3), (0, 0, 1.65))
    box("room_vol_00_1", cols["interior"], (7.6, 7.6, 3.0), (0, 0, 1.8))
    empty("nav_link_1_a", cols["interior"], (0, 4.5, 0.3))
    empty("nav_link_1_b", cols["interior"], (0, 3.0, 0.3))
    box("struct_1_col", cols["collision"], (8, 8, 0.3), (0, 0, 0.15))
    box("struct_2_col", cols["collision"], (8, 0.2, 3), (0, 3.9, 1.8))
    box("portal_1_col", cols["collision"], (0.9, 0.1, 2.0), (0, 4.1, 1.3))
    # Ayuda visual (no se exporta): flecha hacia la fachada (Blender +Y = glTF −Z).
    guia = empty("GUIA_fachada_+Y", scene.collection, (0, 5.5, 0), "SINGLE_ARROW", 2.0)
    guia.rotation_euler = (-1.5708, 0, 0)
    bpy.ops.wm.save_as_mainfile(filepath=path)
    print(f"PLANTILLA {path}")


# --- Validar y exportar -------------------------------------------------------------------------
def validar():
    scene = bpy.context.scene
    errores = []
    if scene.unit_settings.system != "METRIC" or abs(scene.unit_settings.scale_length - 1.0) > 1e-6:
        errores.append("Unidades: se exige sistema métrico con escala 1,0")
    nombres = {}
    for cname, pats in PATTERNS.items():
        c = bpy.data.collections.get(cname)
        if c is None:
            errores.append(f"Falta la colección {cname}")
            continue
        nombres[cname] = set()
        for o in c.all_objects:
            n = base_name(o.name)
            nombres[cname].add(n)
            if not any(re.fullmatch(p, n) for p in pats):
                errores.append(f"{cname}: nombre no admitido «{o.name}»")
            if any(abs(s - 1.0) > 1e-6 for s in o.scale) and o.type == "MESH" and cname == "collision":
                errores.append(f"{cname}: «{o.name}» tiene escala ≠ 1 (aplíquela con Ctrl+A)")
    if errores:
        return errores
    ids = lambda c, suf: {int(m.group(1)) for n in nombres[c] if (m := re.fullmatch(rf"struct_(\d+)_{suf}", n))}
    vis = ids("exterior_lod0", "mesh") | ids("interior", "mesh")
    col = ids("collision", "col")
    if vis != col:
        errores.append(f"Regla 1: struct sin pareja; mallas {sorted(vis - col)}, colisionadores {sorted(col - vis)}")
    if ids("exterior_lod0", "mesh") != ids("exterior_lod1", "mesh"):
        errores.append("Regla 2: los struct_<id>_mesh de LOD1 no coinciden con los de LOD0")
    links = {n for n in nombres["interior"] if n.startswith("nav_link_")}
    for n in links:
        par = n[:-1] + ("b" if n.endswith("a") else "a")
        if par not in links:
            errores.append(f"«{n}» sin su pareja «{par}»")
    return errores


def exportar(out_dir):
    errores = validar()
    if errores:
        for e in errores:
            print(f"ERROR {e}")
        sys.exit(1)
    scene = bpy.context.scene
    for cname, fname in COLLECTIONS.items():
        c = bpy.data.collections[cname]
        for o in scene.objects:
            o.select_set(False)
        for o in c.all_objects:
            b = base_name(o.name)
            if o.name != b:
                o.rename(b, mode="ALWAYS")
            o.select_set(True)
        bpy.ops.export_scene.gltf(
            filepath=f"{out_dir}/{fname}",
            export_format="GLB",
            use_selection=True,
            export_yup=True,
            export_apply=True,
            export_materials="NONE",
            export_extras=False,
        )
        print(f"EXPORTADO {fname} ({len(c.all_objects)} nodos)")


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if len(args) == 2 and args[0] == "crear":
        crear(args[1])
    elif len(args) == 2 and args[0] == "exportar":
        exportar(args[1])
    else:
        print(__doc__)
        sys.exit(2)
