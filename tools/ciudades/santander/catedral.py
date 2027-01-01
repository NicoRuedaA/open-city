"""Los alrededores de la Catedral de Santander: la calle Somorrostro en cuesta, la plaza alta del Obispo
Eguino y Trecu con su muro, las escalinatas y la terraza de la cripta.

El relieve general tiene un punto cada 21 m y aquí se queda corto: de un lado a otro de la Catedral hay
10 m. Se usa el MDT05 del IGN, con un punto cada 5 m (catedral_mdt05.json), y las plantas de los muros y
de las escaleras se han medido sobre la ortofoto PNOA. Donde el terreno salta de golpe hay un muro; como
el suelo del juego no puede hacer un escalón, baja por detrás del muro y una losa lo tapa.

Las alturas de la calle, la plaza, el patio, el rellano, la boca del arco y la terraza salen del MDT05. Es más
suave que la realidad: no distingue cada peldaño ni el pie de los muros. Lo que no da, que es la cuesta de los
dos tramos de la escalinata y lo que mide cada peldaño, está estimado para que encaje entre esas alturas.
"""
import json, math
from pathlib import Path

import numpy as np
import shapely
from scipy.interpolate import griddata
from scipy.ndimage import map_coordinates
from shapely.geometry import LineString, Point, Polygon, box
from shapely.ops import unary_union

DATA = json.loads((Path(__file__).resolve().parent / "catedral_mdt05.json").read_text())
MDT = np.array(DATA["heights"])
STEP = DATA["step"]
AREA = box(186.0, 131.0, 303.0, 262.0)

# Eje de Somorrostro y de la calle que rodea la plaza por el oeste: x, z y altura (MDT05).
STREET = np.array([
    (292, 177.5, 0.0), (287, 177.5, 0.28), (282, 177.5, 0.72), (272, 177.5, 0.9), (262, 178, 1.31), (252, 178, 2.03), (242, 178, 2.87), (232, 178, 3.53), (222, 178.5, 4.16),
    (212, 180, 4.86), (202, 184, 5.82), (195, 189, 6.46), (190.8, 196, 7.15), (189.8, 203, 7.86), (191, 211, 8.25), (195, 217.5, 8.96), (199.5, 220, 9.6),
])
AXIS = LineString(STREET[:, :2])
RUN = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(STREET[:, :2], axis=0).T))])

# La plaza: un círculo con el muro alrededor, abierta al suroeste y hacia la torre. Su altura es la mediana de
# los 25 puntos del MDT05 que caen dentro (9,58). La calle acaba a esa misma altura; el MDT05 da ahí 9,20.
CENTER, RADIUS, PLAZA_Y = np.array([206.9, 205.0]), 12.5, 9.6
ARC = LineString([CENTER + RADIUS * np.array([math.cos(math.radians(t)), math.sin(math.radians(t))]) for t in range(134, 360, 4)])
PLAZA = unary_union([Point(CENTER).buffer(RADIUS, quad_segs=24), box(206.9, 204.5, 222.1, 222), Polygon([(206.9, 205), (198.2, 214.0), (198.5, 223), (206.9, 223)])])

# La escalinata: un primer tramo desde Somorrostro, un rellano y un segundo tramo que pasa por un arco
# bajo la torre y acaba en un patio, delante de la puerta del claustro. Arranca a la altura de la calle (3,90 en
# x = 226); el rellano (5,81 y 5,88) y el patio (mediana, 9,88) son del MDT05.
STAIR_X, STAIR_Z, STAIR_Y = (223.2, 229.2), (184.0, 188.0), (3.9, 5.85)
PATIO_Y, PATIO_X = 9.9, (221.9, 223.9)  # el patio y los peldaños que bajan de él a la plaza
# La torre: esquina noreste, hacia dónde va su cara norte y hacia dónde se entra. Medidas del modelo.
CORNER, ACROSS, INTO = np.array([228.4, 201.92]), np.array([-0.9813, 0.1925]), np.array([0.1925, 0.9813])
TOWER_W, TOWER_D = 9.4, 9.16
SOUTH = TOWER_D + 0.16  # la boca del patio, por delante de la cara sur
# El arco: del centro a la esquina, media anchura, arranque de la vuelta y altura del suelo en la boca (MDT05, 7,98).
ARCH_AT, ARCH_HALF, ARCH_SPRING, ARCH_FLOOR = 2.6, 1.7, 11.6, 8.0
MOUTH = CORNER + ACROSS * ARCH_AT
CLIMB = 0.35  # lo que sube el segundo tramo por metro

# Las gradas de la plaza de Atarazanas: de la plaza a la calle, más altas al oeste.
TIERS_X, TIERS_Z, TIERS_Y, TIERS_CLIMB = (221.0, 268.0), 170.0, 0.45, 0.62
RISE = 0.17
SLAB = 5.7  # lo que ocupa hacia dentro la losa de un muro: dos cuadros del suelo en diagonal

# La terraza de la cripta, con su muro curvo, y los escalones que bajan de ella a la calle. Su altura es la
# mediana del MDT05 dentro (1,19).
TERRACE_Y = 1.2
TERRACE = Polygon([(261.2, 184.2), (264, 182.6), (268, 181.0), (274, 180.6), (281, 181.4), (286, 183.6), (290, 187.2), (292.3, 191.5), (292.3, 193.6), (288.6, 195.2), (261.2, 195.2)])
CURVE = LineString([(268, 181.0), (274, 180.6), (281, 181.4), (286, 183.6), (290, 187.2), (292.3, 191.5), (292.3, 193.6)])
DOWN_X, DOWN_Z = (288.8, 292.6), (193.6, 197.2)

STONE, PAVING, HEDGE = (0.86, 0.83, 0.76), (0.70, 0.67, 0.61), (0.17, 0.27, 0.10)
ASHLAR = (0.88, 0.93, 0.97)  # la textura ya trae el color
MATERIALS = {"piedra": {"tex": "piedra", "arm": "piedra", "nor": "piedra"}}


def along(x, z):
    """Altura de la calle a la altura del punto."""
    return np.interp(shapely.line_locate_point(AXIS, shapely.points(x, z)), RUN, STREET[:, 2])


def local(x, z):
    """Metros al oeste del centro del arco y metros hacia dentro de la torre."""
    dx, dz = np.asarray(x) - MOUTH[0], np.asarray(z) - MOUTH[1]
    return dx * ACROSS[0] + dz * ACROSS[1], dx * INTO[0] + dz * INTO[1]


def spot(across, into):
    return MOUTH + ACROSS * across + INTO * into


def stair(x, z):
    """Altura de los dos tramos y del rellano, a la altura del punto."""
    # Arranca un poco más tarde que los peldaños: entre punto y punto de la rejilla asomaría.
    foot = (STAIR_Y[1] - ARCH_FLOOR) / CLIMB
    upper = np.interp(local(x, z)[1], (foot + 0.6, foot + 2.6, (PATIO_Y - ARCH_FLOOR) / CLIMB), (STAIR_Y[1], STAIR_Y[1] + 2.6 * CLIMB, PATIO_Y))
    return np.where(np.asarray(z) > STAIR_Z[1] + 2, upper, np.interp(z, STAIR_Z, STAIR_Y))


def patio(x):
    return np.interp(x, PATIO_X, (PLAZA_Y, PATIO_Y))


def tier_top(x):
    return np.maximum(along(x, np.full(np.shape(x), 177.0)), TIERS_Y)


def tiers(x, z):
    return np.minimum(TIERS_Y + TIERS_CLIMB * np.maximum(z - TIERS_Z, 0), tier_top(x))


TOWER = Polygon([CORNER, CORNER + ACROSS * TOWER_W, CORNER + ACROSS * TOWER_W + INTO * TOWER_D, CORNER + INTO * TOWER_D])


def passage(more=0.0, start=-0.6, end=TOWER_D + 0.6):
    """Planta del paso bajo la torre."""
    w = ARCH_HALF + more
    return Polygon([spot(-w, start), spot(w, start), spot(w, end), spot(-w, end)])


class Site:
    """`mass`: planta de la Catedral; `houses`: la de las demás casas de alrededor."""

    def __init__(self, mass, houses, cell):
        self.cell = cell
        self.mass = shapely.union_all([mass.convex_hull.buffer(-1.0).intersection(mass.buffer(14)), mass])
        self.houses = houses
        rows, cols = MDT.shape
        x, z = (g.ravel() for g in np.meshgrid(DATA["x0"] + np.arange(cols) * STEP, DATA["z0"] + np.arange(rows) * STEP))
        spoilt = shapely.union_all([self.mass.buffer(1.5), PLAZA.buffer(3), houses.buffer(0.5)])
        good = ~shapely.intersects(spoilt, shapely.points(x, z))
        self.nodes, self.values = np.column_stack([x, z])[good], MDT.ravel()[good]

    def open_ground(self, x, z):
        """El MDT05 lejos de los edificios: pegado a ellos mezcla lo de arriba con lo de abajo."""
        p = np.column_stack([x, z])
        h = griddata(self.nodes, self.values, p, "linear")
        return np.where(np.isnan(h), griddata(self.nodes, self.values, p, "nearest"), h)

    def outside(self, x, z):
        """Altura de lo que hay al pie de los muros."""
        h = np.where(shapely.line_locate_point(AXIS, shapely.points(x, z)) > 12, along(x, z), self.open_ground(x, z))
        return np.where((x > 213) & (x < 229) & (z > STAIR_Z[0]) & (z < 205), stair(x, z), h)

    def level(self, x, z):
        """Altura que se pide en cada punto de la rejilla y con qué fuerza."""
        p = shapely.points(x, z)
        h, f = self.open_ground(x, z), np.full(len(x), 25.0)

        def put(mask, value, force):
            h[mask], f[mask] = value[mask] if np.ndim(value) else value, force

        street = along(x, z)
        put(shapely.dwithin(AXIS, p, 9.0) & ((z >= 174) | (x < TIERS_X[0])), street, 60.0)
        put(shapely.dwithin(AXIS, p, 4.6) | shapely.intersects(box(229, 174, 262, 186), p), street, 120.0)
        put((x >= TIERS_X[0]) & (x <= TIERS_X[1]) & (z >= 158) & (z < TIERS_Z), np.minimum(h, TIERS_Y), 60.0)
        put((x >= TIERS_X[0]) & (x <= TIERS_X[1]) & (z >= TIERS_Z) & (z <= 176), tiers(x, z), 120.0)
        put(shapely.intersects(self.houses, p), h.copy(), 4.0)
        # Bajo la Catedral no se ve: que baje de un lado al otro sin asomar.
        rows = map_coordinates(MDT, [(z - DATA["z0"]) / STEP, (x - DATA["x0"]) / STEP], order=1, mode="nearest")
        put(shapely.intersects(self.mass.buffer(-1.5), p), rows, 4.0)
        put((x >= 213) & (x <= 230) & (z >= STAIR_Z[0]) & (z <= 205), stair(x, z), 150.0)
        for shape, y, wall in ((TERRACE, TERRACE_Y, CURVE), (PLAZA, PLAZA_Y, ARC)):
            inside = shapely.intersects(shape.buffer(1e-6), p)
            put(inside, y, 200.0)
            # Un punto cuyos triángulos cruzan el muro se queda abajo: el salto queda por dentro.
            c = self.cell
            around = shapely.polygons(np.stack([np.column_stack([x + a * c, z + b * c]) for a, b in ((-1, 0), (-1, 1), (0, 1), (1, 0), (1, -1), (0, -1))], 1))
            foot = wall.offset_curve(self.side(wall, shape) * -1.5)
            at = shapely.get_coordinates(shapely.line_interpolate_point(foot, shapely.line_locate_point(foot, p)))
            put(inside & shapely.intersects(around, wall), np.minimum(self.outside(at[:, 0], at[:, 1]), y), 200.0)
        put((x > PATIO_X[0]) & (x <= 230) & (z >= 211) & (z <= 219), patio(x), 200.0)
        # Bajo la torre manda la escalera, y un poco más a cada lado: por ahí el suelo va dentro del muro.
        put(shapely.intersects(passage(2.9, 0.0, TOWER_D + 0.6), p), stair(x, z), 200.0)
        x0, x1 = DOWN_X
        put((x >= x0 - 1) & (x <= x1 + 1) & (z > DOWN_Z[0] + 0.1) & (z <= DOWN_Z[1]), TERRACE_Y * (1 - (z - DOWN_Z[0]) / (DOWN_Z[1] - DOWN_Z[0])), 120.0)
        return h, f

    @staticmethod
    def side(wall, shape):
        """1 si el lado izquierdo de `offset_curve` cae dentro de `shape`."""
        return 1 if shape.contains(wall.offset_curve(1.0).interpolate(0.5, normalized=True)) else -1

    @staticmethod
    def slope():
        """El talud plantado entre la escalinata y el muro de la plaza."""
        return box(206, 183, STAIR_X[0] - 0.6, 192.5).difference(unary_union([Point(CENTER).buffer(RADIUS + 0.4), AXIS.buffer(5.0)])).buffer(-0.5).buffer(0.5)

    def busy(self):
        """Donde no se planta ni se pone nada."""
        return shapely.union_all([
            Point(CENTER).buffer(RADIUS + 0.6).difference(Point(CENTER).buffer(6.5)), Point(CENTER).buffer(3.5), CURVE.buffer(6), box(STAIR_X[0] - 1, STAIR_Z[0] - 2, 229, 219),
            box(213, 193.5, 229, 205), box(TIERS_X[0], TIERS_Z - 1, TIERS_X[1], 177), box(DOWN_X[0] - 1, DOWN_Z[0], DOWN_X[1] + 1, DOWN_Z[1] + 1),
        ])

    def build(self, scene, ground, cap, parts):
        """Muros, losas, peldaños, seto y fuente. Devuelve las cajas con las que se choca:
        centro, medidas y giro en grados."""
        self.ground, self.solid = ground, []
        stone, flat, leaf = scene.mesh("catedral", "piedra"), scene.mesh("catedral", "liso"), scene.mesh("catedral", "hoja")
        for shape, y, wall in ((TERRACE, TERRACE_Y, CURVE), (PLAZA, PLAZA_Y, ARC)):
            self.wall(stone, flat, wall, self.side(wall, shape), y)
            for p in parts(shape.intersection(wall.buffer(SLAB, cap_style="flat"))):
                cap(flat, p, y + 0.015, PAVING)
        # Primer tramo, con un bordillo que lo separa del talud plantado.
        n = round((STAIR_Y[1] - STAIR_Y[0]) / RISE)
        self.flight(flat, STAIR_X, STAIR_Z, STAIR_Y, n)
        for k in range(0, n, 3):
            z = STAIR_Z[0] + (k + 1.5) / n * (STAIR_Z[1] - STAIR_Z[0])
            y = STAIR_Y[0] + min(k + 3, n) / n * (STAIR_Y[1] - STAIR_Y[0])
            self.block(flat, (STAIR_X[0] - 0.15, y - 0.35, z), (0.4, 1.7, 3 / n * (STAIR_Z[1] - STAIR_Z[0])), STONE)
        self.flight(flat, DOWN_X, (DOWN_Z[1], DOWN_Z[0]), (0.0, TERRACE_Y), round(TERRACE_Y / RISE))
        self.climb(flat, cap, parts)
        self.arch_walls()
        self.fan(flat, cap)
        # Seto dentro del muro, con huecos, y la fuente del centro.
        for t in range(146, 330, 8):
            if (t // 8) % 4 == 3:
                continue
            a = math.radians(t + 4)
            at = CENTER + (RADIUS - 1.4) * np.array([math.cos(a), math.sin(a)])
            self.block(leaf, (at[0], PLAZA_Y + 0.42, at[1]), (1.55, 0.86, 1.1), HEDGE, math.pi / 2 - a)
        ring = lambda r: Point(CENTER).buffer(r, quad_segs=6)
        cap(flat, ring(1.75).difference(ring(1.45)), PLAZA_Y + 0.55, STONE)
        cap(flat, ring(1.45), PLAZA_Y + 0.42, (0.22, 0.34, 0.36))
        q = np.asarray(ring(1.75).exterior.coords)
        for a, b in zip(q, q[1:]):
            self.face(flat, a, b, (PLAZA_Y - 0.1,) * 2, (PLAZA_Y + 0.55,) * 2, (a + b) / 2 - CENTER, STONE)
        flat.box((CENTER[0], PLAZA_Y + 0.9, CENTER[1]), (0.45, 1.4, 0.45), STONE)
        self.solid.append(((CENTER[0], PLAZA_Y + 0.2, CENTER[1]), (2.7, 0.8, 2.7), 0.0))
        return self.solid

    def block(self, mesh, center, size, color, yaw=0.0):
        """Caja que se ve y con la que se choca."""
        mesh.box(center, size, color, yaw)
        self.solid.append((center, size, math.degrees(yaw)))

    @staticmethod
    def face(mesh, a, b, low, high, out, color, tile=None):
        """Pared vertical de `a` a `b` que se ve desde el lado `out`."""
        if (b[1] - a[1]) * -out[0] + (b[0] - a[0]) * out[1] < 0:
            a, b, low, high = b, a, low[::-1], high[::-1]
        w = math.dist(a, b)
        uv = ((0, 0), (1, 0), (1, 1), (0, 1)) if tile is None else tuple((u / tile, -y / tile) for u, y in ((0, low[0]), (w, low[1]), (w, high[1]), (0, high[0])))
        mesh.quad((a[0], low[0], a[1]), (b[0], low[1], b[1]), (b[0], high[1], b[1]), (a[0], high[0], a[1]), color, uv)

    def wall(self, stone, flat, line, side, top, parapet=0.95, thick=0.45, slab=SLAB):
        """Muro de contención: la cara de fuera va por `line`, con pretil y albardilla. Por dentro, una
        losa maciza tapa el sitio por donde baja el suelo."""
        q = np.asarray(line.segmentize(1.7).coords)
        for a, b in zip(q, q[1:]):
            w = math.dist(a, b)
            d = (b - a) / w
            # `offset_curve` cuenta como izquierda la de los ejes de siempre: (-dz, dx).
            n = np.array([-d[1], d[0]]) * side
            m, yaw = (a + b) / 2, math.atan2(-d[1], d[0])
            foot = [float(self.ground(*(p - n * 0.4))) - 0.6 for p in (a, b)]
            high = top + parapet
            self.face(stone, a, b, foot, (high, high), -n, ASHLAR, 3.0)
            self.face(stone, a + n * thick, b + n * thick, (top - 0.1,) * 2, (high,) * 2, n, ASHLAR, 3.0)
            c = m + n * thick / 2
            flat.box((c[0], high + 0.05, c[1]), (w + 0.06, 0.12, thick + 0.16), STONE, yaw, True)
            low = min(foot)
            self.solid.append(((c[0], (low + high) / 2, c[1]), (w + 0.1, high - low, thick), math.degrees(yaw)))
            c = m + n * slab / 2
            self.solid.append(((c[0], (low + top) / 2, c[1]), (w, top - low, slab), math.degrees(yaw)))

    def climb(self, mesh, cap, parts):
        """El segundo tramo, paralelo a la cara de la torre: ancho por fuera y como el arco por dentro.
        Y los peldaños que bajan del patio a la plaza."""
        yard = box(212, 193, 228.8, 205).difference(unary_union([Point(CENTER).buffer(RADIUS + 0.02), TOWER]))
        whole = unary_union([yard, passage(0.0, -0.1, TOWER_D)])
        first = (STAIR_Y[1] - ARCH_FLOOR) / CLIMB
        n = round((PATIO_Y - STAIR_Y[1]) / RISE)
        tread, rise = (PATIO_Y - STAIR_Y[1]) / CLIMB / n, (PATIO_Y - STAIR_Y[1]) / n
        for k in range(n + 1):
            s, y = first + k * tread, STAIR_Y[1] + min(k + 1, n) * rise + 0.02
            strip = Polygon([spot(-9, s), spot(12, s), spot(12, s + tread), spot(-9, s + tread)]) if k < n else passage(0.0, s, TOWER_D)
            tone = PAVING if k % 2 else tuple(c * 0.96 for c in PAVING)
            for p in parts(whole.intersection(strip)):
                cap(mesh, p, y, tone)
            if k < n:
                edge = whole.intersection(LineString([spot(-9, s + 0.001), spot(12, s + 0.001)]))
                for g in getattr(edge, "geoms", [edge]):
                    if g.length > 0.05:
                        a, b = np.asarray(g.coords)[[0, -1]]
                        self.face(mesh, a, b, (y - rise - 0.25,) * 2, (y,) * 2, -INTO, tone)
        x0, x1 = PATIO_X
        n = round((PATIO_Y - PLAZA_Y) / RISE)
        for k in range(n):
            x, y = x0 + (k + 0.5) / n * (x1 - x0), PLAZA_Y + (k + 1) / n * (PATIO_Y - PLAZA_Y) + 0.02
            mesh.box((x, y - 0.25, 215.8), ((x1 - x0) / n, 0.5, 6.2), PAVING if k % 2 else tuple(c * 0.96 for c in PAVING))

    def arch_walls(self):
        """Las dos paredes del paso, para no meterse dentro de la torre."""
        for side in (-1, 1):
            c = spot(side * (ARCH_HALF + 0.25), TOWER_D / 2)
            self.solid.append(((c[0], 9.5, c[1]), (TOWER_D, 9.0, 0.5), math.degrees(math.atan2(-INTO[1], INTO[0]))))

    def flight(self, mesh, xs, zs, ys, n):
        """Peldaños dibujados sobre la cuesta: se sube por el suelo, no por ellos."""
        x, w = sum(xs) / 2, xs[1] - xs[0]
        for k in range(n):
            z = zs[0] + (k + 0.5) / n * (zs[1] - zs[0])
            y = ys[0] + (k + 1) / n * (ys[1] - ys[0]) + 0.02
            mesh.box((x, y - 0.25, z), (w, 0.5, abs(zs[1] - zs[0]) / n), PAVING if k % 2 else tuple(c * 0.96 for c in PAVING))

    def fan(self, mesh, cap):
        """Las gradas de Atarazanas: cada una acaba donde la calle llega a su altura."""
        xs = np.arange(TIERS_X[0], TIERS_X[1] + 0.1, 1.0)
        top = tier_top(xs)
        front = lambda y: TIERS_Z + (np.minimum(y, top) - TIERS_Y) / TIERS_CLIMB
        for k in range(int((top.max() - TIERS_Y) / RISE) + 1):
            y = TIERS_Y + k * RISE
            on = top > y + 0.01
            if on.sum() < 2:
                break
            z0, z1, x = front(y)[on], front(y + RISE)[on], xs[on]
            shape = Polygon([*zip(x, z0), *zip(x[::-1], z1[::-1] + 1e-3)]).buffer(0)
            tone = PAVING if k % 2 else tuple(c * 0.96 for c in PAVING)
            cap(mesh, shape, lambda v: np.minimum(y + RISE, np.interp(v[:, 0], xs, top)) + 0.04, tone)
            high = np.minimum(y + RISE, top[on]) + 0.04
            for i in range(len(x) - 1):
                self.face(mesh, np.array([x[i], z0[i]]), np.array([x[i + 1], z0[i + 1]]), (y - 0.15,) * 2, (high[i], high[i + 1]), np.array([0.0, -1.0]), tone)


# ------------------------------------------------------------------ el arco de la torre
SILLERIA, LABRADA, PUERTA = 2, 0, 3  # materiales del modelo


def arch(more=0.0, steps=16):
    """Media vuelta del arco, de este a oeste: metros al oeste del centro y altura."""
    r = ARCH_HALF + more
    return [(-r * math.cos(math.pi * k / steps), ARCH_SPRING + r * math.sin(math.pi * k / steps)) for k in range(steps + 1)]


def open_tower(place):
    """Lo que se quita y lo que se pone en el modelo de la Catedral para que se pase bajo la torre: en el
    original hay un pórtico ciego en medio de la cara norte. `place` pasa del mundo al modelo."""
    def volume(outline, s0, s1):
        """Prisma con esa sección (oeste, altura) y de `s0` a `s1` hacia dentro: puntos y normales."""
        planes = []
        for (a, ya), (b, yb) in zip(outline, outline[1:] + outline[:1]):
            planes.append((np.array([*spot(a, 0), ya]), np.array([*(ACROSS * (yb - ya)), a - b])))
        planes += [(np.array([*spot(0, s0), 0]), np.array([*-INTO, 0])), (np.array([*spot(0, s1), 0]), np.array([*INTO, 0]))]
        middle = np.array([*spot(np.mean([p[0] for p in outline]), (s0 + s1) / 2), np.mean([p[1] for p in outline])])
        out = []
        for p, n in planes:
            n = n / np.linalg.norm(n)
            out.append((p, n if np.dot(middle - p, n) < 0 else -n))
        # De (x, z, altura) a (x, altura, z), y al modelo.
        return [(place(np.array([p[0], p[2], p[1]])), place(np.array([n[0], n[2], n[1]]), True)) for p, n in out]

    blind = (2.45 - ARCH_AT, 6.95 - ARCH_AT, 4.0, 12.75)  # el pórtico ciego
    w0, w1, y0, y1 = blind
    hole = [(-ARCH_HALF, y0)] + arch() + [(ARCH_HALF, y0)]
    gone = [volume([(w0, y0), (w1, y0), (w1, y1), (w0, y1)], -0.2, 1.6), volume(hole, -0.4, TOWER_D + 0.3)]

    made = []

    def quad(material, a, b, c, d, look, tone=1.0):
        """Cuatro esquinas (oeste, dentro, altura) que se ven desde `look` (mismas medidas)."""
        q = [np.array([*spot(t, s), y])[[0, 2, 1]] for t, s, y in (a, b, c, d)]
        n = np.cross(q[1] - q[0], q[2] - q[0])
        o = look[0] * ACROSS + look[1] * INTO
        if np.dot(n, [o[0], look[2], o[1]]) < 0:
            q, n = q[::-1], -n
        made.append((material, np.array([place(v) for v in q]), place(n / np.linalg.norm(n), True), tone))

    face, north, south = 0.03, (0, -1, 0), (0, 1, 0)
    # El lienzo que tapa el hueco del pórtico, menos el arco.
    top = dict((round(t, 6), y) for t, y in arch())
    cuts = sorted({w0, *[t for t in top if w0 < t < w1], ARCH_HALF, w1})
    over = lambda t: ARCH_SPRING + math.sqrt(max(ARCH_HALF**2 - t * t, 0)) if abs(t) < ARCH_HALF - 1e-6 else ARCH_SPRING
    for a, b in zip(cuts, cuts[1:]):
        ya, yb = (over(a), over(b)) if b <= ARCH_HALF + 1e-6 else (y0, y0)
        quad(SILLERIA, (a, face, ya), (b, face, yb), (b, face, y1), (a, face, y1), north)
    # Por dentro: las dos paredes y la bóveda.
    line = [(-ARCH_HALF, y0)] + arch() + [(ARCH_HALF, y0)]
    for (a, ya), (b, yb) in zip(line, line[1:]):
        m = (-(a + b) / 2, 0, ARCH_SPRING - (ya + yb) / 2) if max(ya, yb) > ARCH_SPRING + 1e-6 else (-a, 0, 0)
        quad(SILLERIA, (a, -0.05, ya), (b, -0.05, yb), (b, SOUTH, yb), (a, SOUTH, ya), m, 0.92)
    # Las dovelas, en las dos bocas.
    rim = [(-ARCH_HALF - 0.45, y0)] + arch(0.45) + [(ARCH_HALF + 0.45, y0)]
    for s, look in ((-0.05, north), (SOUTH, south)):
        for (a, ya), (b, yb), (c, yc), (d, yd) in zip(line, line[1:], rim[1:], rim):
            quad(LABRADA, (a, s, ya), (b, s, yb), (c, s, yc), (d, s, yd), look)

    # A la salida, del paso a la pared de la nave, que empieza un poco más allá.
    a, b = spot(-ARCH_HALF, SOUTH - 0.3), np.array([229.08, 212.4])
    q = [np.array([p[0], y, p[1]]) for p, y in ((a, PATIO_Y - 0.4), (b, PATIO_Y - 0.4), (b, 14.0), (a, 14.0))]
    n = np.cross(q[1] - q[0], q[2] - q[0])
    q, n = (q[::-1], -n) if n[0] > 0 else (q, n)
    made.append((SILLERIA, np.array([place(v) for v in q]), place(n / np.linalg.norm(n), True), 1.0))

    # La puerta del claustro, enfrente de la salida.
    def flat(material, points, z, tone=1.0):
        q = [np.array([x, y, z]) for x, y in points]
        n = np.cross(q[1] - q[0], q[2] - q[0])
        if n[2] > 0:
            q = q[::-1]
        made.append((material, np.array([place(v) for v in q]), place(np.array([0.0, 0.0, -1.0]), True), tone))

    def pointed(half, spring, apex, n=6):
        """Arco apuntado: del arranque oeste a la punta y al arranque este."""
        left = [(-half * (1 - k / n), spring + (apex - spring) * math.sin(math.pi / 2 * k / n)) for k in range(n + 1)]
        return left + [(-x, y) for x, y in left[-2::-1]]

    x, floor = 227.7, PATIO_Y - 0.3
    inner, outer = pointed(0.8, 12.1, 13.2), pointed(1.15, 12.1, 13.65)
    for (a, ya), (b, yb) in zip(inner, inner[1:]):
        flat(PUERTA, [(x + a, floor), (x + b, floor), (x + b, yb), (x + a, ya)], 215.62)
    inner, outer = [(-0.8, floor)] + inner + [(0.8, floor)], [(-1.15, floor)] + outer + [(1.15, floor)]
    for a, b, c, d in zip(inner, inner[1:], outer[1:], outer):
        flat(LABRADA, [(x + p, y) for p, y in (a, b, c, d)], 215.58)
    return gone, made
