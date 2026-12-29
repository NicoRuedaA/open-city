"""Parte de `reconvierte.sh`: dentro de Blender, llama al conversor con lo apuntado de cada coche."""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import bpy  # noqa: E402
import convierte  # noqa: E402

blend, name, out = sys.argv[sys.argv.index("--") + 1:]
bpy.ops.wm.open_mainfile(filepath=blend)
if name in convierte.CARS:
    # Los remasterizados: el conversor los conoce por el nombre de sus piezas y los lee en `.glb`.
    cfg = {k: v for k, v in convierte.CARS[name].items() if k != "paint_src"} | {"src": "modelo.glb"}
    bpy.ops.export_scene.gltf(filepath=str(Path(out) / cfg["src"]), export_format="GLB", export_image_format="AUTO")
    convierte.convert(name, cfg, Path(out), Path(out))
else:
    known = json.loads((HERE / "reconvertir.json").read_text()).get(name, {})
    wheels = sum(o.type == "MESH" and len(o.data.polygons) > 0 and o.name.lower().startswith(convierte.RUEDAS) for o in bpy.data.objects)
    cfg = dict(
        own=True,
        scale=known.get("escala", 1.0),
        wheels=wheels or known.get("ruedas", 4),
        paint="tal cual" if known.get("rotulado", True) else None,
        atlas=known.get("atlas", 1024),
    ) | ({"floor": 0.0} if known.get("suelo") else {})
    convierte.convert(name, cfg, Path(blend), Path(out))
