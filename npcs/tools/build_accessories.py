"""Glasses and hats for faces, from free models.

    blender -b --factory-startup -P tools/build_accessories.py -- SOURCES OUT

SOURCES holds `ph/` (Poly Haven, glTF) and `mh/` (MakeHuman packs, unzipped);
see crates/face-core/data/LICENSE-ACCESSORIES.txt for the exact files.
Writes OUT/accessories.bin (shapes) and OUT/hats.png (cloth, a square for each
hat: slope in red and green, tone in blue).

Shapes are in meters: x to the left of the wearer, y up, z out of the face.
Glasses keep their own place; hats have the middle of their opening at zero.
"""

import math
import struct
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix

METAL, PLASTIC, TIP, PAD, LENS = range(5)
SIDE = 1024


def load(path, scale, weld=True):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if path.endswith(".obj"):
        bpy.ops.wm.obj_import(filepath=path)
    else:
        bpy.ops.import_scene.gltf(filepath=path)
    [thing] = [item for item in bpy.data.objects if item.type == "MESH"]
    thing.data.transform(thing.matrix_world)
    thing.matrix_world.identity()
    bpy.context.view_layer.objects.active = thing
    thing.select_set(True)
    mesh = thing.data
    # Blender has z up and the front at -y.
    turn = ((scale, 0, 0, 0), (0, 0, scale, 0), (0, -scale, 0, 0), (0, 0, 0, 1))
    mesh.transform(Matrix(turn))
    if not weld:
        return thing
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.remove_doubles(threshold=2e-6)
    bpy.ops.object.mode_set(mode="OBJECT")
    return thing


def modify(thing, kind, **settings):
    modifier = thing.modifiers.new(kind, kind)
    for name, value in settings.items():
        setattr(modifier, name, value)
    bpy.ops.object.modifier_apply(modifier=modifier.name)


def pieces(mesh):
    """Number of the connected piece of each polygon, and their bounds."""
    parent = list(range(len(mesh.vertices)))

    def find(item):
        while parent[item] != item:
            parent[item] = parent[parent[item]]
            item = parent[item]
        return item

    # Seams of the picture have a vertex for each side, in the same place.
    places = {}
    for vertex in mesh.vertices:
        place = tuple(round(value * 5e5) for value in vertex.co)
        parent[vertex.index] = places.setdefault(place, vertex.index)
    for polygon in mesh.polygons:
        first = find(polygon.vertices[0])
        for vertex in polygon.vertices:
            parent[find(vertex)] = first
    names, owner = {}, []
    for polygon in mesh.polygons:
        owner.append(names.setdefault(find(polygon.vertices[0]), len(names)))
    points = np.array([vertex.co for vertex in mesh.vertices])
    owner = np.array(owner)
    bounds = []
    for name in range(len(names)):
        members = {v for p in np.flatnonzero(owner == name) for v in mesh.polygons[p].vertices}
        bounds.append((points[list(members)].min(0), points[list(members)].max(0)))
    return owner, bounds


def triangles(thing, material, angle=35.0):
    """Corners with split normals, those of the model without an `angle`."""
    mesh = thing.data
    if angle:
        bpy.ops.object.shade_smooth_by_angle(angle=math.radians(angle))
    mesh.calc_loop_triangles()
    uvs = mesh.uv_layers.active.data
    normals = mesh.corner_normals
    seen, vertices, faces = {}, [], []
    for triangle in mesh.loop_triangles:
        kind = material[triangle.polygon_index]
        if kind is None:
            continue
        face = []
        for loop, vertex in zip(triangle.loops, triangle.vertices):
            position, normal = mesh.vertices[vertex].co, normals[loop].vector
            uv = uvs[loop].uv
            key = (vertex, kind, *(round(v * 60) for v in normal), *(round(v * 4096) for v in uv))
            if key not in seen:
                seen[key] = len(vertices)
                vertices.append((*position, *normal, *uv, kind))
            face.append(seen[key])
        faces.append(face)
    return np.array(vertices), np.array(faces)


def outline(points, faces, center, count=48):
    """Inner edge of a rim around `center`, seen from the front."""
    corners = points[faces][:, :, :2] - center[:2]
    result = []
    for step in range(count):
        angle = step / count * math.tau
        way = np.array([math.cos(angle), math.sin(angle)])
        across = corners @ np.array([-way[1], way[0]])
        along = corners @ way
        nearest = None
        for a, b in ((0, 1), (1, 2), (2, 0)):
            crossing = across[:, a] * across[:, b] < 0
            share = across[crossing, a] / (across[crossing, a] - across[crossing, b])
            far = along[crossing, a] + share * (along[crossing, b] - along[crossing, a])
            depth = points[faces[crossing][:, a], 2] + share * (
                points[faces[crossing][:, b], 2] - points[faces[crossing][:, a], 2]
            )
            good = far > 0.004
            if good.any():
                index = np.argmin(np.where(good, far, 9))
                if nearest is None or far[index] < nearest[0]:
                    nearest = (far[index], depth[index])
        result.append((center[0] + way[0] * nearest[0], center[1] + way[1] * nearest[0], nearest[1]))
    return np.array(result)


def glass(ring):
    """Thin lens inside `ring`."""
    center = ring.mean(0)
    center[2] += 0.0012
    vertices = [(*center, 0, 0, 1, 0.5, 0.5, LENS)]
    for point in ring:
        away = (point - center) * (1, 1, 0) / 0.09
        normal = np.array([away[0], away[1], 1.0])
        normal /= np.linalg.norm(normal)
        vertices.append((*point, *normal, 0, 0, LENS))
    count = len(ring)
    faces = [(0, 1 + i, 1 + (i + 1) % count) for i in range(count)]
    return np.array(vertices), np.array(faces)


def joined(parts):
    vertices, faces, base = [], [], 0
    for points, corners in parts:
        vertices.append(points)
        faces.append(corners + base)
        base += len(points)
    return np.concatenate(vertices), np.concatenate(faces)


def temples(vertices, hinge):
    """Where a temple starts, and where it bends down behind the ear."""
    outside = vertices[:, 0] > 0.6 * vertices[:, 0].max()
    side = vertices[outside & (vertices[:, 2] < hinge)]
    bins = np.arange(hinge, side[:, 2].min(), -0.004)
    middle = []
    for front, back in zip(bins, bins[1:]):
        part = side[(side[:, 2] <= front) & (side[:, 2] > back)]
        if len(part):
            middle.append(((part[:, :3].max(0) + part[:, :3].min(0)) / 2))
    middle = np.array(middle)
    # A few long triangles leave gaps: straight lines fill them.
    z = -np.linspace(-middle[0, 2], -middle[-1, 2], 60)
    line = np.stack([np.interp(-z, -middle[:, 2], middle[:, k]) for k in (0, 1)], 1)
    # Straight from the hinge on, then down.
    fit = np.polyfit(z[8:30], line[8:30, 1], 1)
    drop = np.polyval(fit, z) - line[:, 1]
    bent = np.flatnonzero((drop > 0.003) & (np.arange(len(z)) > 30))
    index = bent[0] if len(bent) else int(len(z) * 0.72)
    return [*line[0], hinge], [*line[index], z[index]]


def spectacles(path, scale, choose, hinge, faces=None, levels=0, lens="own", tips=None):
    thing = load(path, scale)
    if faces and len(thing.data.polygons) > faces:
        modify(thing, "DECIMATE", ratio=faces / len(thing.data.polygons))
    if levels:
        modify(thing, "BEVEL", width=0.0005, segments=2, limit_method="ANGLE")
        modify(thing, "SUBSURF", levels=levels, render_levels=levels)
    # The temples have to bend: no long faces.
    work = bmesh.new()
    work.from_mesh(thing.data)
    back = min(vertex.co.z for vertex in work.verts)
    for cut in np.arange(hinge - 0.004, back, -0.007):
        everything = [*work.verts, *work.edges, *work.faces]
        bmesh.ops.bisect_plane(work, geom=everything, plane_co=(0, 0, cut), plane_no=(0, 0, 1))
    work.to_mesh(thing.data)
    work.free()
    owner, bounds = pieces(thing.data)
    kinds = [choose(low, high) for low, high in bounds]
    material = [kinds[piece] for piece in owner]
    centers = [polygon.center.z for polygon in thing.data.polygons]
    if tips is not None:
        material = [
            TIP if kind in (METAL, PLASTIC) and z < tips else kind
            for kind, z in zip(material, centers)
        ]
    vertices, corners = triangles(thing, material)
    frame = vertices[:, 8] != LENS
    if lens == "made":
        front = corners[(vertices[corners, 2] > hinge).all(1)]
        half = np.abs(vertices[vertices[:, 2] > hinge][:, 0]).max()
        middle = vertices[vertices[:, 2] > hinge][:, 1]
        parts = [(vertices, corners)]
        for sign in (1, -1):
            center = np.array([sign * half * 0.53, (middle.max() + middle.min()) / 2])
            parts.append(glass(outline(vertices[:, :3], front, center)))
        vertices, corners = joined(parts)
        frame = vertices[:, 8] != LENS
    glasses = vertices[(vertices[:, 8] == LENS) & (vertices[:, 0] > 0)]
    low, high = glasses[:, :3].min(0), glasses[:, :3].max(0)
    start, bend = temples(vertices[frame], hinge)
    # Whole numbers of 1/100 mm only reach a few decimeters.
    away = np.array([0, *((low + high) / 2)[1:]])
    vertices[:, :3] -= away
    low, high, start, bend = (np.array(point) - away for point in (low, high, start, bend))
    numbers = [*((low + high) / 2), (high[0] - low[0]) / 2, (high[1] - low[1]) / 2, *start, *bend]
    print("GAFAS", path.split("/")[-1], len(vertices), len(corners), [round(float(n) * 1000, 1) for n in numbers])
    return numbers, vertices, corners


def noise(shape, cell, seed):
    """Smooth random values from 0 to 1 that repeat at the edges."""
    size = max(1, SIDE // cell)
    grid = np.random.default_rng(seed).random((size, size))
    at = np.arange(SIDE) / SIDE * size
    low = at.astype(int)
    share = at - low
    share = share * share * (3 - 2 * share)
    rows = grid[low % size] * (1 - share[:, None]) + grid[(low + 1) % size] * share[:, None]
    return rows[:, low % size] * (1 - share) + rows[:, (low + 1) % size] * share


def picture(path, channels=3):
    image = bpy.data.images.load(path)
    data = np.empty(SIDE * SIDE * 4, dtype=np.float32)
    image.colorspace_settings.name = "Non-Color"
    if image.size[0] != SIDE or image.size[1] != SIDE:
        image.scale(SIDE, SIDE)
    image.pixels.foreach_get(data)
    return data.reshape(SIDE, SIDE, 4)[:, :, :channels]


def places(vertices, faces):
    """Point of the hat on each pixel of its picture (v up), and which are used."""
    result = np.zeros((SIDE, SIDE, 3))
    used = np.zeros((SIDE, SIDE), dtype=bool)
    for corners in faces:
        uv = vertices[corners, 6:8] * SIDE
        low = np.maximum(np.floor(uv.min(0)).astype(int) - 1, 0)
        high = np.minimum(np.ceil(uv.max(0)).astype(int) + 2, SIDE)
        if (high <= low).any():
            continue
        x, y = np.meshgrid(np.arange(low[0], high[0]) + 0.5, np.arange(low[1], high[1]) + 0.5)
        (ax, ay), (bx, by), (cx, cy) = uv
        area = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(area) < 1e-9:
            continue
        a = ((by - cy) * (x - cx) + (cx - bx) * (y - cy)) / area
        b = ((cy - ay) * (x - cx) + (ax - cx) * (y - cy)) / area
        c = 1 - a - b
        inside = np.minimum(np.minimum(a, b), c) > -0.15
        point = a[..., None] * vertices[corners[0], :3] + b[..., None] * vertices[corners[1], :3]
        point += c[..., None] * vertices[corners[2], :3]
        region = np.s_[low[1] : high[1], low[0] : high[0]]
        result[region][inside] = point[inside]
        used[region] |= inside
    return result, used


def slopes(height, scale):
    """Red and green of a relief."""
    across = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * scale
    up = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * scale
    return np.stack([0.5 - across, 0.5 - up], 2)


def cap_cloth(vertices, faces, crown):
    """Twill with the seams of the six panels and the rows of the visor."""
    at, used = places(vertices, faces)
    x, y, z = at[..., 0], at[..., 1], at[..., 2]
    top = vertices[crown, 1].max()
    angle = np.arctan2(x, z)
    radius = np.hypot(x, z)
    third = math.pi / 3
    away = np.abs((angle + third / 2) % third - third / 2) * radius
    on_crown = (y > 0.004) & (radius < 0.12)
    row, column = np.mgrid[0:SIDE, 0:SIDE]
    twill = 0.5 + 0.5 * np.sin((row + column) * math.tau / 5.0)
    height = twill * 0.10 + noise(None, 4, 1) * 0.08
    tone = 0.93 + 0.07 * twill + 0.10 * (noise(None, 24, 2) - 0.5) + 0.08 * (noise(None, 6, 3) - 0.5)

    def line(distance, width):
        return np.exp(-((distance / width) ** 2))

    seam = line(away, 0.0007) * on_crown
    # Rows of stitches: dashes along a line.
    dash = 0.5 + 0.5 * np.sin(y / 0.0026 * math.tau)
    stitch = line(away - 0.0035, 0.0004) * on_crown * (dash > 0.3)
    height += -1.1 * seam + 0.6 * stitch
    tone *= (1 - 0.35 * seam) * (1 + 0.10 * stitch)
    holes = np.zeros_like(height)
    for index in range(6):
        middle = (index + 0.5) * third
        spot = np.array([math.sin(middle) * 0.045, 0, math.cos(middle) * 0.045])
        far = np.hypot(x - spot[0], z - spot[2])
        ring = line(far - 0.0036, 0.0010) * (y > top * 0.6)
        holes = np.maximum(holes, (far < 0.0026) * (y > top * 0.6))
        height += 1.0 * ring
    tone *= 1 - 0.75 * holes
    visor = (z > 0.06) & ~on_crown
    edge = np.hypot(x, (z - 0.055) * 1.0)
    for row_index in range(6):
        curve = line(np.abs(edge - (0.045 + row_index * 0.0085)), 0.0004) * visor
        dash = 0.5 + 0.5 * np.sin(np.arctan2(x, z - 0.055) * edge / 0.0026 * math.tau)
        height += 0.6 * curve * (dash > 0.3) - 0.25 * curve
        tone *= 1 - 0.10 * curve
    return np.dstack([np.clip(slopes(height, 0.35), 0, 1), np.clip(tone * 0.72, 0, 1)])


def photographed(colors, strength, normal=None):
    """Tone, and slopes from a relief picture or from the tone itself."""
    tone = colors @ np.array([0.2126, 0.7152, 0.0722])
    tone = tone / np.percentile(tone, 90) * 0.75
    if normal is None:
        normal = slopes(tone, strength)
    return np.dstack([np.clip(normal[..., :2], 0, 1), np.clip(tone, 0, 1)])


def hat(path, scale, opening, cloth, faces=None, levels=0, trim=None, level=False, brim=1.0, angle=60.0):
    """`opening` gives the bounds and height of the hole for the head."""
    thing = load(path, scale, weld=bool(angle))
    if level:
        # Its edge is lower at the back than at the front.
        points = np.array([vertex.co for vertex in thing.data.vertices])
        middle = (points.min(0) + points.max(0)) / 2
        angles = np.arctan2(points[:, 0] - middle[0], points[:, 2] - middle[2])
        edge = []
        for step in range(16):
            near = np.abs((angles - step * math.tau / 16 + math.pi) % math.tau - math.pi) < 0.3
            around = points[near]
            edge.append(around[around[:, 1].argmin()])
        edge = np.array(edge)
        slope = np.polyfit(edge[:, 2], edge[:, 1], 1)[0]
        print("borde", np.round(edge * 1000), round(slope, 3))
        thing.data.transform(Matrix.Rotation(math.atan(slope), 4, "X"))
    owner, bounds = pieces(thing.data)
    low, high, height = opening(bounds)
    shift = np.array([-(low[0] + high[0]) / 2, -height, -(low[2] + high[2]) / 2])
    if faces and len(thing.data.polygons) > faces:
        modify(thing, "DECIMATE", ratio=faces / len(thing.data.polygons))
    if levels:
        modify(thing, "SUBSURF", levels=levels, render_levels=levels)
    owner, bounds = pieces(thing.data)
    kinds = [int(trim is not None and trim(high - low)) for low, high in bounds]
    material = [kinds[piece] for piece in owner]
    vertices, corners = triangles(thing, material, angle)
    vertices[:, :3] += shift
    vertices[:, 6:8] %= 1.0000001
    # A brim that is `brim` times as wide.
    half = (high - low) / 2
    far = np.hypot(vertices[:, 0] / half[0], vertices[:, 2] / half[2])
    outside = (far > 1.05) & (vertices[:, 1] < 0.002) & (vertices[:, 8] == 0)
    closer = np.where(outside, (1.05 + (far - 1.05) * brim) / far, 1.0)
    vertices[:, 0] *= closer
    vertices[:, 2] *= closer
    # The ribbon stays clear of the crown when the hat takes the shape of a head.
    ring = vertices[:, 8] == 1
    vertices[ring, 0] *= 1 + 0.0014 / half[0]
    vertices[ring, 2] *= 1 + 0.0014 / half[2]
    low_brim = np.minimum(vertices[:, 1], 0)
    vertices[:, 1] += low_brim * (brim - 1)
    numbers = [(high[0] - low[0]) / 2, (high[2] - low[2]) / 2, vertices[:, 1].max()]
    print("GORRO", path.split("/")[-1], len(vertices), len(corners), [round(float(n) * 1000, 1) for n in numbers], "uv", vertices[:, 6:8].min(0), vertices[:, 6:8].max(0))
    return numbers, vertices, corners, cloth(vertices, corners)


def write(file, numbers, vertices, faces):
    numbers = [*numbers, *[0.0] * (11 - len(numbers))]
    assert len(vertices) < 65536, len(vertices)
    file.write(struct.pack("<11f2I", *numbers, len(vertices), len(faces)))
    file.write(np.round(vertices[:, :3] * 1e5).astype("<i2").tobytes())
    file.write(np.round(vertices[:, 3:6] * 127).astype("i1").tobytes())
    file.write(vertices[:, 8].astype("u1").tobytes())
    file.write(np.round(np.clip(vertices[:, 6:8], 0, 1) * 65535).astype("<u2").tobytes())
    file.write(faces.astype("<u2").tobytes())


def main():
    source, out = sys.argv[sys.argv.index("--") + 1 :]
    packs = source + "/mh/"

    def width(low, high):
        return high[0] - low[0]

    def round_metal(low, high):
        if width(low, high) > 0.1 or high[2] - low[2] > 0.1:
            return METAL
        if low[1] > -0.03 and width(low, high) > 0.03:
            return LENS
        return PAD if width(low, high) > 0.004 else METAL

    def aviator(low, high):
        if width(low, high) > 0.0505 and 0.03 < high[1] - low[1] < 0.0438:
            return LENS
        return PAD if 0.0041 < width(low, high) < 0.0043 and high[1] - low[1] > 0.009 else METAL

    def panto(low, high):
        return LENS if 0.05 < width(low, high) < 0.06 else PLASTIC

    def half_rim(low, high):
        if 0.050 < width(low, high) < 0.052:
            return LENS
        return PAD if width(low, high) < 0.0035 and high[1] - low[1] > 0.006 else METAL

    glasses = [
        spectacles(source + "/ph/round_spectacles/m.gltf", 1.0, round_metal, -0.006, tips=-0.1),
        spectacles(packs + "glasses02_ccby/clothes/elvs_ladies_sunglass1/ladies_sunglass1.obj", 0.1, aviator, 0.112, faces=6500, tips=0.055),
        spectacles(packs + "glasses02_ccby/clothes/punkduck_glasses_modern_form/glasses.obj", 0.1, panto, 0.134),
        spectacles(packs + "glasses01_cc0/clothes/spamrakuen_tbm_glasses_frames_01/TBM_Glasses_Frames_01.obj", 0.1, lambda low, high: PLASTIC, 0.139, levels=1, lens="made"),
        spectacles(packs + "glasses01_cc0/clothes/spamrakuen_sagerfrogs_glasses_03/Sagerfrog's_Glasses_03.obj", 0.1, half_rim, 0.130, tips=0.055),
    ]

    def largest(bounds):
        low, high = max(bounds, key=lambda b: np.prod(b[1] - b[0]))
        return low, high, low[1]

    def ribbon(bounds):
        """The band around the crown."""
        low, high = min(
            (b for b in bounds if b[1][0] - b[0][0] > 0.15 and b[1][1] - b[0][1] < 0.05),
            key=lambda b: b[1][0] - b[0][0],
        )
        return low, high, low[1]

    felt = packs + "hats03_cc-by/clothes/elvs_male_trilby_hat/"
    knit = packs + "hats03_cc-by/clothes/mindfront_knitted_hat_01/"
    canvas = source + "/ph/fishermans_hat/textures/fishermans_hat_"
    hats = [
        hat(packs + "hats01_cc0/clothes/toigo_maga_hat/maga_hat.obj", 0.1, largest, lambda v, f: cap_cloth(v, f, slice(None))),
        hat(knit + "knitted_hat_01.obj", 0.1, largest, lambda v, f: photographed(picture(knit + "Knitted_Hat_01.png"), 1.2, picture(knit + "Knitted_Hat_01_NRM.png")), levels=2, level=True),
        hat(source + "/ph/fishermans_hat/m.gltf", 1.0, ribbon, lambda v, f: photographed(picture(canvas + "diff_1k.jpg"), 1.0, picture(canvas + "nor_gl_1k.jpg")), trim=lambda size: size[0] < 0.19, brim=0.62, angle=None),
        hat(felt + "m_trilby_hat.obj", 0.1, ribbon, lambda v, f: photographed(picture(felt + "trilby_tex8.png"), 0.5, picture(felt + "trilby_normals.png")), faces=9000, trim=lambda size: size[1] < 0.036 and 0.15 < size[0] < 0.2),
    ]
    with open(out + "/accessories.bin", "wb") as file:
        file.write(struct.pack("<2I", len(glasses), len(hats)))
        for item in glasses:
            write(file, *item)
        for numbers, vertices, faces, _ in hats:
            write(file, numbers, vertices, faces)
    # Fewer steps, less to store.
    sheet = np.ones((SIDE * len(hats), SIDE, 4), dtype=np.float32)
    # Blender counts rows from below; the program, from above.
    for index, (*_, cloth) in enumerate(hats):
        sheet[(len(hats) - 1 - index) * SIDE :][:SIDE, :, :3] = np.round(cloth * 51) / 51
    image = bpy.data.images.new("hats", SIDE, SIDE * len(hats), alpha=False)
    image.colorspace_settings.name = "Non-Color"
    image.pixels.foreach_set(sheet.ravel())
    image.file_format = "PNG"
    image.filepath_raw = out + "/hats.png"
    image.save()


main()
