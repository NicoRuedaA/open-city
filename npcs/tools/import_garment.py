"""Turn a downloaded model into a garment that people can wear.

    blender -b --factory-startup --disable-autoexec --python-exit-code 1 \
        -P tools/import_garment.py -- garments/tailored-blazer ~/Downloads/models

The first argument is the folder of the garment, with its `garment.toml`; the
second one a .zip, an .fbx or a folder where the file that the sheet names is.
Writes `garment.glb` beside the sheet: a light mesh of real size, seen from the
front, with its textures inside. See `docs/prendas.md`.
"""

import json
import os
import struct
import sys
import tempfile
import time
import tomllib
import zipfile
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree


def say(text):
    print(f"[garment] {time.time() - START:5.1f} s  {text}", flush=True)


def find(source, wanted, work):
    """The FBX of a download."""
    source = Path(source).expanduser()
    if source.is_dir():
        found = sorted(
            path
            for path in source.rglob("*")
            if path.name.startswith(wanted) and path.suffix.lower() in (".zip", ".fbx")
        )
        if not found:
            sys.exit(f"nothing in {source} starts with {wanted}")
        source = found[0]
    if source.suffix.lower() == ".zip":
        with zipfile.ZipFile(source) as archive:
            for member in archive.infolist():
                if Path(member.filename).suffix.lower() in (".fbx", ".png"):
                    archive.extract(member, work)
        source = next(Path(work).rglob("*.fbx"))
    return source


def active(thing):
    bpy.ops.object.select_all(action="DESELECT")
    thing.select_set(True)
    bpy.context.view_layer.objects.active = thing


def points_of(thing):
    points = np.empty(len(thing.data.vertices) * 3)
    thing.data.vertices.foreach_get("co", points)
    return points.reshape(-1, 3)


def put(thing, points):
    thing.data.vertices.foreach_set("co", points.ravel())
    thing.data.update()


def load(path, sheet):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(path))
    meshes = [thing for thing in bpy.context.scene.objects if thing.type == "MESH"]
    active(meshes[0])
    for thing in meshes:
        thing.select_set(True)
    if len(meshes) > 1:
        bpy.ops.object.join()
    thing = bpy.context.view_layer.objects.active
    points = points_of(thing)
    matrix = np.array(thing.matrix_world)
    points = points @ matrix[:3, :3].T + matrix[:3, 3]
    for other in list(bpy.context.scene.objects):
        if other is not thing:
            bpy.data.objects.remove(other)
    thing.parent = None
    thing.matrix_world = Matrix.Identity(4)
    thing.modifiers.clear()
    thing.vertex_groups.clear()

    # Upright, looking at -Y, of its real size, on the ground and in the middle.
    x, y, z = (np.radians(angle) for angle in sheet.get("turn", [0, 0, 0]))
    turn = Matrix.Rotation(z, 3, "Z") @ Matrix.Rotation(y, 3, "Y") @ Matrix.Rotation(x, 3, "X")
    points = points @ np.array(turn).T
    size = points.max(0) - points.min(0)
    axis, wanted = next(
        (axis, sheet[name])
        for axis, name in ((2, "height"), (1, "depth"), (0, "width"))
        if name in sheet
    )
    points *= wanted / size[axis]
    middle = (points.max(0) + points.min(0)) / 2
    middle[2] = points[:, 2].min()
    put(thing, points - middle)
    say(f"{len(thing.data.polygons)} faces, {np.round(size * wanted / size[axis], 3)} m")
    return thing


def picture(path, color):
    image = bpy.data.images.load(str(path))
    image.colorspace_settings.name = "sRGB" if color else "Non-Color"
    return image


def material(thing, path):
    """Shows one of the textures at a time, for baking."""
    own = bpy.data.materials.new("source")
    own.use_nodes = True
    tree = own.node_tree
    tree.nodes.clear()
    output = tree.nodes.new("ShaderNodeOutputMaterial")
    stem = str(path.with_suffix(""))
    nodes = {}
    for name, ending in (
        ("color", ""),
        ("normal", "_normal"),
        ("roughness", "_roughness"),
        ("metallic", "_metallic"),
    ):
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = picture(f"{stem}{ending}.png", name == "color")
        nodes[name] = node
    glow = tree.nodes.new("ShaderNodeEmission")
    surface = tree.nodes.new("ShaderNodeBsdfDiffuse")
    relief = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(nodes["normal"].outputs[0], relief.inputs["Color"])
    tree.links.new(relief.outputs[0], surface.inputs["Normal"])

    def show(name):
        if name == "normal":
            tree.links.new(surface.outputs[0], output.inputs[0])
        else:
            tree.links.new(nodes[name].outputs[0], glow.inputs[0])
            tree.links.new(glow.outputs[0], output.inputs[0])

    thing.data.materials.clear()
    thing.data.materials.append(own)
    return show, nodes["color"].image


def decimate(thing, count):
    faces = sum(len(polygon.vertices) - 2 for polygon in thing.data.polygons)
    if faces <= count:
        return
    modifier = thing.modifiers.new("less", "DECIMATE")
    modifier.ratio = count / faces
    active(thing)
    bpy.ops.object.modifier_apply(modifier=modifier.name)


def faces_of(thing):
    thing.data.calc_loop_triangles()
    count = len(thing.data.polygons)
    middles, normals = np.empty(count * 3), np.empty(count * 3)
    thing.data.polygons.foreach_get("center", middles)
    thing.data.polygons.foreach_get("normal", normals)
    return middles.reshape(-1, 3), normals.reshape(-1, 3)


def drop(thing, gone):
    """Delete faces, and the points that only they used."""
    import bmesh

    mesh = bmesh.new()
    mesh.from_mesh(thing.data)
    mesh.faces.ensure_lookup_table()
    bmesh.ops.delete(mesh, geom=[mesh.faces[k] for k in np.flatnonzero(gone)], context="FACES")
    mesh.to_mesh(thing.data)
    mesh.free()


def beside(thing):
    """Pairs of faces that share an edge."""
    sides = {}
    pairs = []
    for polygon in thing.data.polygons:
        for edge in polygon.edge_keys:
            other = sides.setdefault(edge, polygon.index)
            if other != polygon.index:
                pairs.append((other, polygon.index))
    return np.array(pairs).reshape(-1, 2)


def touching(thing):
    """Pairs of faces that share a place, also over the cuts of the texture."""
    places = np.round(points_of(thing), 5)
    _, same = np.unique(places, axis=0, return_inverse=True)
    same = same.ravel()
    first = {}
    pairs = []
    for polygon in thing.data.polygons:
        for v in polygon.vertices:
            other = first.setdefault(same[v], polygon.index)
            if other != polygon.index:
                pairs.append((other, polygon.index))
    return np.array(pairs).reshape(-1, 2)


def seen(thing, rays=40):
    """How much (0 to 1) of what a face looks at is open sky."""
    middles, normals = faces_of(thing)
    tree = BVHTree.FromPolygons(
        [vertex.co for vertex in thing.data.vertices],
        [polygon.vertices for polygon in thing.data.polygons],
    )
    k = np.arange(rays) + 0.5
    high, turn = 1 - 2 * k / rays, np.pi * (1 + 5**0.5) * k
    wide = np.sqrt(1 - high * high)
    ways = np.stack([wide * np.cos(turn), wide * np.sin(turn), high], 1)
    result = np.zeros(len(middles))
    for face, (middle, normal) in enumerate(zip(middles, normals)):
        facing = ways @ normal
        total = 0.0
        start = Vector(middle + normal * 0.0008)
        for way, share in zip(ways[facing > 0.05], facing[facing > 0.05]):
            if tree.ray_cast(start, Vector(way), 3.0)[0] is None:
                result[face] += share
            total += share
        result[face] /= max(total, 1e-9)
    return result


def smooth(values, pairs, times):
    count = np.maximum(np.bincount(pairs.ravel(), minlength=len(values)), 1)
    for _ in range(times):
        total = np.zeros(len(values))
        np.add.at(total, pairs[:, 0], values[pairs[:, 1]])
        np.add.at(total, pairs[:, 1], values[pairs[:, 0]])
        values = (values + total / count) / 2
    return values


def bits(gone, pairs, areas, least):
    """Small loose bits of what stays go as well."""
    label = np.arange(len(gone))
    kept = pairs[~gone[pairs[:, 0]] & ~gone[pairs[:, 1]]]
    while True:
        low = np.minimum(label[kept[:, 0]], label[kept[:, 1]])
        new = label.copy()
        np.minimum.at(new, kept[:, 0], low)
        np.minimum.at(new, kept[:, 1], low)
        new = new[new]
        if (new == label).all():
            break
        label = new
    size = np.bincount(label, weights=areas, minlength=len(gone))
    return gone | (size[label] < least)


def colors_at(thing, image, layer):
    """Color of the texture in the middle of every face."""
    width, height = image.size
    pixels = np.empty(width * height * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(height, width, 4)
    places = np.empty(len(thing.data.loops) * 2, dtype=np.float32)
    layer.data.foreach_get("uv", places)
    places = places.reshape(-1, 2)
    starts = np.empty(len(thing.data.polygons), dtype=np.int32)
    thing.data.polygons.foreach_get("loop_start", starts)
    middle = (places[starts] + places[starts + 1] + places[starts + 2]) / 3
    column = np.clip((middle[:, 0] % 1 * width).astype(int), 0, width - 1)
    row = np.clip((middle[:, 1] % 1 * height).astype(int), 0, height - 1)
    return pixels[row, column, :3]


def removed(thing, rules, image):
    """Faces that the sheet wants gone: `inside` a box (m), and of a color."""
    middles, _ = faces_of(thing)
    gone = np.zeros(len(middles), dtype=bool)
    colors = None
    for rule in rules:
        low = np.array([-np.inf if v == "-" else v for v in rule.get("from", ["-"] * 3)], float)
        high = np.array([np.inf if v == "-" else v for v in rule.get("to", ["-"] * 3)], float)
        # Across, up and ahead, as in the program.
        place = np.stack([middles[:, 0], middles[:, 2], -middles[:, 1]], 1)
        if rule.get("both_sides"):
            place[:, 0] = np.abs(place[:, 0])
        own = ((place >= low) & (place <= high)).all(1)
        if "color" in rule or "not_color" in rule:
            if colors is None:
                colors = colors_at(thing, image, thing.data.uv_layers.active)
            wanted = rule.get("color") or rule.get("not_color")
            wanted = [wanted] if isinstance(wanted, str) else wanted
            wanted = np.array([[int(w[k : k + 2], 16) / 255 for k in (1, 3, 5)] for w in wanted])
            away = np.linalg.norm(colors[:, None] - wanted, axis=2).min(1)
            near = away < rule.get("near", 0.2)
            own &= near if "color" in rule else ~near
        gone |= own
    return gone


def bake(low, high, show, size, reach):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 4
    scene.cycles.use_denoising = False
    settings = scene.render.bake
    settings.use_selected_to_active = True
    settings.cage_extrusion = reach
    settings.max_ray_distance = reach * 3
    settings.margin = 8
    own = bpy.data.materials.new("target")
    own.use_nodes = True
    node = own.node_tree.nodes.new("ShaderNodeTexImage")
    own.node_tree.nodes.active = node
    low.data.materials.clear()
    low.data.materials.append(own)
    active(low)
    high.select_set(True)
    bpy.context.view_layer.objects.active = low
    result = {}
    for name in ("color", "normal", "roughness", "metallic"):
        image = bpy.data.images.new(name, size, size, float_buffer=False)
        image.colorspace_settings.name = "sRGB" if name == "color" else "Non-Color"
        node.image = image
        show(name)
        bpy.ops.object.bake(type="NORMAL" if name == "normal" else "EMIT")
        pixels = np.empty(size * size * 4, dtype=np.float32)
        image.pixels.foreach_get(pixels)
        result[name] = pixels.reshape(size, size, 4)[:, :, :3]
        say(f"baked {name}")
    # No place without a picture: from afar triangles go across the cuts.
    good = result["normal"].sum(2) > 0.1
    return {name: filled(pixels, good) for name, pixels in result.items()}


def filled(pixels, good):
    """Colors for what has none, from those that are next to it."""
    # Averages of what is good, from the largest squares that have to be asked.
    levels = [(np.where(good[:, :, None], pixels, 0), good.astype(np.float32))]
    while levels[-1][1].shape[0] > 1:
        color, share = levels[-1]
        four = lambda a: a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]
        total = four(share)
        levels.append((four(color * share[:, :, None]) / np.maximum(total, 1e-6)[:, :, None],
                       np.minimum(total, 1.0)))
    below = levels[-1][0]
    for color, share in reversed(levels[:-1]):
        below = below.repeat(2, 0).repeat(2, 1)
        below = np.where(share[:, :, None] > 0, color, below)
    return np.where(good[:, :, None], pixels, below)


def only_colors(image, wanted, near=40 / 255):
    """Leave only some colors on a texture: whatever has another one, such as an
    emblem, gets those around it."""
    width, height = image.size
    pixels = np.empty(width * height * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(height, width, 4)
    away = np.full((height, width), 9.0, dtype=np.float32)
    for name in wanted:
        color = np.array([int(name[k : k + 2], 16) / 255 for k in (1, 3, 5)], dtype=np.float32)
        away = np.minimum(away, np.linalg.norm(pixels[:, :, :3] - color, axis=2))
    good = away < near
    # Edges are a mixture of both sides.
    for axis in (0, 1):
        for step in (1, -1, 3, -3):
            good &= np.roll(good, step, axis)
    pixels[:, :, :3] = filled(pixels[:, :, :3], good)
    image.pixels.foreach_set(pixels.ravel())
    image.update()
    say(f"{1 - good.mean():.0%} of the texture had other colors")


def pair(thing):
    """The other shoe, as in a mirror. This one goes on the left foot."""
    wide = points_of(thing)
    put(thing, wide - [wide[:, 0].min() - 0.02, 0, 0])
    modifier = thing.modifiers.new("pair", "MIRROR")
    modifier.use_axis = (True, False, False)
    modifier.use_mirror_merge = False
    active(thing)
    bpy.ops.object.modifier_apply(modifier=modifier.name)


def even(thing, size):
    """One closed surface with an even mesh instead of thousands of loose bits."""
    modifier = thing.modifiers.new("even", "REMESH")
    modifier.mode = "VOXEL"
    modifier.voxel_size = size
    active(thing)
    bpy.ops.object.modifier_apply(modifier=modifier.name)


def split(thing, rules):
    """Cut sleeves off the trunk where a model has both in one piece, along a line
    on the front, and close both sides with cloth."""
    import bmesh

    mesh = bmesh.new()
    mesh.from_mesh(thing.data)
    for rule in rules:
        (x0, z0), (x1, z1) = rule["from"], rule["to"]
        for side in (1, -1):
            start = Vector((side * x0, 0, z0))
            along = Vector((side * x1, 0, z1)) - start
            out = Vector((-along.z, 0, along.x)).normalized() * side
            inside = lambda v: 0 <= (v.co - start).dot(along) <= along.dot(along)
            near = [
                face
                for face in mesh.faces
                if any(inside(v) and abs((v.co - start).dot(out)) < 0.05 for v in face.verts)
            ]
            parts = {part for face in near for part in (face, *face.edges, *face.verts)}
            cut = bmesh.ops.bisect_plane(
                mesh, geom=list(parts), dist=1e-6, plane_co=start, plane_no=out
            )["geom_cut"]
            cut = [
                edge
                for edge in cut
                if isinstance(edge, bmesh.types.BMEdge)
                and len(edge.link_faces) == 2
                and all(inside(v) for v in edge.verts)
            ]
            bmesh.ops.split_edges(mesh, edges=cut)
            open_edges = [
                edge
                for edge in mesh.edges
                if len(edge.link_faces) == 1
                and all(inside(v) and abs((v.co - start).dot(out)) < 1e-5 for v in edge.verts)
            ]
            walls = 0
            for own in (1, -1):
                ways = {}
                for edge in open_edges:
                    face = edge.link_faces[0]
                    if (face.calc_center_median() - start).dot(out) * own > 0:
                        loop = edge.link_loops[0]
                        # Against the way of the face on the other side.
                        ways[loop.link_loop_next.vert] = loop.vert
                shift = out * own * 0.004
                moved = set()
                firsts = sorted(set(ways) - set(ways.values()), key=lambda v: v.co.z) or []
                while ways:
                    first = firsts.pop() if firsts else next(iter(ways))
                    if first not in ways:
                        continue
                    ring = [first]
                    while ring[-1] in ways:
                        following = ways.pop(ring[-1])
                        if following is first:
                            break
                        ring.append(following)
                    if len(ring) > 2:
                        try:
                            wall = mesh.faces.new(ring)
                        except ValueError:
                            continue
                        wall.material_index = 1
                        walls += 1
                        bmesh.ops.triangulate(mesh, faces=[wall])
                        moved.update(ring[1:-1])
                for v in moved:
                    v.co += shift
            say(f"{len(cut)} edges cut, {walls} walls")
    mesh.to_mesh(thing.data)
    mesh.free()


def plain_walls(thing):
    """Walls between sleeve and trunk have no picture: they get the color of the
    cloth next to them."""
    layer = thing.data.uv_layers.active.data
    place = {}
    walls = []
    for polygon in thing.data.polygons:
        if polygon.material_index == 1:
            walls.append(polygon)
        else:
            middle = np.mean([layer[k].uv[:] for k in polygon.loop_indices], axis=0)
            for v in polygon.vertices:
                place.setdefault(v, middle)
    some = next(iter(place.values()))
    for polygon in walls:
        own = next((place[v] for v in polygon.vertices if v in place), some)
        for k in polygon.loop_indices:
            layer[k].uv = own


def halved(pixels):
    side = pixels.shape[0] // 2
    return pixels.reshape(side, 2, side, 2, -1).mean((1, 3))


def jpeg(pixels, quality, work):
    side = pixels.shape[0]
    image = bpy.data.images.new("out", side, side)
    image.colorspace_settings.name = "Non-Color"
    full = np.ones((side, side, 4), dtype=np.float32)
    full[:, :, :3] = np.clip(pixels, 0, 1)
    image.pixels.foreach_set(full.ravel())
    path = os.path.join(work, "out.jpg")
    settings = bpy.context.scene.render.image_settings
    settings.file_format = "JPEG"
    settings.color_mode = "RGB"
    settings.quality = quality
    image.file_format = "JPEG"
    image.save(filepath=path, quality=quality)
    return Path(path).read_bytes()


def write(path, thing, sheets):
    """A plain glTF: looks at +Z, up is +Y, in meters."""
    mesh = thing.data
    mesh.calc_loop_triangles()
    places = np.empty(len(mesh.loops) * 2, dtype=np.float32)
    mesh.uv_layers.active.data.foreach_get("uv", places)
    places = places.reshape(-1, 2)
    normals = np.empty(len(mesh.loops) * 3, dtype=np.float32)
    mesh.corner_normals.foreach_get("vector", normals)
    normals = normals.reshape(-1, 3)
    points = points_of(thing).astype(np.float32)
    corners = np.empty(len(mesh.loop_triangles) * 3, dtype=np.int32)
    mesh.loop_triangles.foreach_get("loops", corners)
    owner = np.empty(len(mesh.loops), dtype=np.int32)
    mesh.loops.foreach_get("vertex_index", owner)
    # One vertex for each point and place on the texture.
    keys = np.column_stack([owner[corners], np.round(places[corners] * 65535).astype(np.int64)])
    _, first, indices = np.unique(keys, axis=0, return_index=True, return_inverse=True)
    own = corners[first]
    turned = lambda v: np.stack([v[:, 0], v[:, 2], -v[:, 1]], 1).astype("<f4")
    place = places[own].copy()
    place[:, 1] = 1 - place[:, 1]
    position = turned(points[owner[own]])
    blocks = [
        (position, 34962),
        (turned(normals[own]), 34962),
        (place.astype("<f4"), 34962),
        (indices.astype("<u4").ravel(), 34963),
    ]
    data = b""
    views = []
    for block, target in blocks:
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": block.nbytes, "target": target})
        data += block.tobytes()
    for sheet in sheets:
        data += b"\0" * (-len(data) % 4)
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(sheet)})
        data += sheet
    data += b"\0" * (-len(data) % 4)
    count = len(own)
    vector = lambda view, kind: {"bufferView": view, "componentType": 5126, "count": count, "type": kind}
    document = {
        "asset": {"version": "2.0", "generator": "import_garment.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": path.parent.name, "mesh": 0}],
        "meshes": [
            {
                "primitives": [
                    {
                        "attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2},
                        "indices": 3,
                        "material": 0,
                    }
                ]
            }
        ],
        "materials": [
            {
                "doubleSided": True,
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": 0},
                    "metallicRoughnessTexture": {"index": 2},
                },
                "normalTexture": {"index": 1},
            }
        ],
        "textures": [{"source": k} for k in range(3)],
        "images": [
            {"name": name, "bufferView": 4 + k, "mimeType": "image/jpeg"}
            for k, name in enumerate(("color", "normal", "surface"))
        ],
        "accessors": [
            vector(0, "VEC3") | {"min": position.min(0).tolist(), "max": position.max(0).tolist()},
            vector(1, "VEC3"),
            vector(2, "VEC2"),
            {"bufferView": 3, "componentType": 5125, "count": len(indices.ravel()), "type": "SCALAR"},
        ],
        "bufferViews": views,
        "buffers": [{"byteLength": len(data)}],
    }
    text = json.dumps(document, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    total = 12 + 8 + len(text) + 8 + len(data)
    with open(path, "wb") as file:
        file.write(struct.pack("<4sII", b"glTF", 2, total))
        file.write(struct.pack("<I4s", len(text), b"JSON") + text)
        file.write(struct.pack("<I4s", len(data), b"BIN\0") + data)
    say(f"{path}: {len(corners) // 3} triangles, {count} vertices, {total / 1e6:.2f} MB")


def main():
    folder, source = (Path(argument) for argument in sys.argv[sys.argv.index("--") + 1 :][:2])
    sheet = tomllib.loads((folder / "garment.toml").read_text())["model"]
    with tempfile.TemporaryDirectory(prefix="garment-") as work:
        path = find(source, sheet["file"], work)
        high = load(path, sheet)
        show, image = material(high, path)
        gone = removed(high, sheet.get("remove", []), image)
        if "colors" in sheet:
            only_colors(image, sheet["colors"])
        if gone.any():
            say(f"{gone.sum()} faces removed")
            # Nor scraps that only hung from it.
            active(high)
            areas = np.empty(len(gone))
            high.data.polygons.foreach_get("area", areas)
            if len(gone) < 100_000:
                gone = bits(gone, touching(high), areas, areas.sum() * 0.004)
            drop(high, gone)
            # What is left, in the middle and on the ground.
            points = points_of(high)
            middle = (points.max(0) + points.min(0)) / 2
            middle[2] = points[:, 2].min()
            put(high, points - middle)
        low = high.copy()
        low.data = high.data.copy()
        bpy.context.scene.collection.objects.link(low)
        active(low)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.remove_doubles(threshold=1e-5)
        bpy.ops.object.mode_set(mode="OBJECT")
        while low.data.uv_layers:
            low.data.uv_layers.remove(low.data.uv_layers[0])
        if "voxel" in sheet:
            even(low, sheet["voxel"])
        wanted = sheet.get("triangles", 6000)
        decimate(low, max(wanted * 3, 16000))
        say(f"{len(low.data.polygons)} faces are left")
        low.data.materials.append(bpy.data.materials.new("wall"))
        split(low, sheet.get("split", []))
        # Linings that nobody can see.
        hidden = sheet.get("hidden", 0.1)
        if hidden > 0:
            pairs = beside(low)
            areas = np.empty(len(low.data.polygons))
            low.data.polygons.foreach_get("area", areas)
            gone = smooth(seen(low), pairs, 3) < hidden
            gone = ~bits(~gone, pairs, areas, areas.sum() * 0.002)
            gone = bits(gone, pairs, areas, areas.sum() * 0.002)
            which = np.empty(len(gone), dtype=np.int32)
            low.data.polygons.foreach_get("material_index", which)
            gone &= which == 0
            say(f"{gone.mean():.0%} of the faces are inside")
            drop(low, gone)
        decimate(low, wanted)
        for polygon in low.data.polygons:
            polygon.use_smooth = True
        active(low)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=np.radians(66), island_margin=0.004, area_weight=0.5)
        bpy.ops.object.mode_set(mode="OBJECT")
        plain_walls(low)
        size = sheet.get("texture", 1024)
        baked = bake(low, high, show, size * 2, sheet.get("reach", 0.004))
        color = halved(baked["color"])
        normal = halved(baked["normal"])
        rough, metal = (halved(baked[name])[:, :, 0] for name in ("roughness", "metallic"))
        surface = np.stack([np.ones_like(rough), rough, metal], 2)
        sheets = [
            jpeg(color, 88, work),
            jpeg(normal, 88, work),
            jpeg(halved(surface), 85, work),
        ]
        if sheet.get("pair"):
            pair(low)
        write(folder / "garment.glb", low, sheets)


START = time.time()
main()
