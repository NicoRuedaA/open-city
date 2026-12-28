"""Casas en las que se entra. Por fuera no cambia nada: solo falta la hoja de una de las puertas de cristal
que ya estaban pintadas en los bajos. Detrás hay una tienda y, si cabe la escalera, el piso de encima.

El mapa no dice cómo son por dentro: el reparto y los muebles son inventados. Las ventanas de dentro caen
donde están pintadas las de fuera, y por ellas se ve la calle de verdad.

En cada casa se mide desde la esquina izquierda de la fachada, vista desde la calle: `s` hacia la derecha,
`t` hacia dentro."""
import math

import numpy as np
import shapely
from shapely.geometry import LineString, Polygon, box as rect
from shapely.ops import unary_union

WALL = 0.25  # grueso de la fachada y de los forjados
SHOP_TEX = 4.0  # alto del dibujo de los bajos (texturas.py)
DOOR = (2.0, 2.9, 0.08, 2.80)  # la puerta en cada hueco de 3 m: de x a x, de alto a alto
PANE = (0.45, 1.90, 0.50, 2.80)  # y su luna
SHUTTER = 2  # el hueco con la persiana echada
RUN = 1.32  # metros de escalera por metro que sube
HALF = 0.5  # media anchura de la escalera
FRONT = 0.9  # delante de la puerta, en la calle
WHITE, FRAME = (0.90, 0.89, 0.86), (0.24, 0.24, 0.24)
WOOD = [(0.46, 0.32, 0.20), (0.62, 0.47, 0.31), (0.30, 0.21, 0.15), (0.78, 0.74, 0.67)]
PAINT = [(0.86, 0.83, 0.76), (0.80, 0.84, 0.82), (0.88, 0.84, 0.80), (0.78, 0.80, 0.84), (0.87, 0.81, 0.70)]
GOODS = [(0.66, 0.16, 0.13), (0.15, 0.30, 0.46), (0.84, 0.68, 0.22), (0.20, 0.40, 0.27), (0.86, 0.84, 0.78), (0.43, 0.24, 0.40), (0.76, 0.42, 0.18), (0.13, 0.14, 0.17)]
MATERIALS = {
    "madera": {"tex": "tablas", "arm": "tablas", "nor": "tablas"},
    "baldosa": {"tex": "hidraulica", "arm": "hidraulica", "nor": "hidraulica"},
    "luz": {"color": (1.0, 0.95, 0.86), "glow": 5000.0},
}


def windows(style, i):
    """Hueco de ventana pintado en cada tramo de 3 m de los pisos (texturas.py): x, x, alto, alto."""
    if style == "ensanche":
        return 0.9, 2.1, 0.2, 2.65
    if style == "ladrillo":
        return (0.65, 2.35, 0.34, 2.54) if i % 2 else (0.65, 2.35, 1.05, 2.45)
    w = 1.3 if i % 2 else 1.7
    return 1.5 - w / 2, 1.5 + w / 2, 1.0, 2.4


class Room:
    """Una casa abierta. `wall` y `bay`: en qué pared y en qué escaparate de genera.py va la puerta."""

    def __init__(self, i, wall, bay, a, b, w, bays, sill, sign, low, step, style, first_bay):
        self.i, self.wall, self.bay, self.b, self.w, self.style = i, wall, bay, b, w, style
        self.e = (a - b) / w
        self.inn = np.array([self.e[1], -self.e[0]])
        self.yaw = math.atan2(-self.e[1], self.e[0])
        self.bays, self.wide, self.first_bay = bays, w / bays, first_bay
        self.sill, self.sign, self.low, self.step = sill, sign, low, step
        self.k = self.wide / 3.0
        self.h = (sign - sill) / SHOP_TEX
        s = self.wide * (bays - 1 - bay)
        self.door = (s + DOOR[0] * self.k, s + DOOR[1] * self.k, sill + DOOR[2] * self.h, sill + DOOR[3] * self.h)
        self.mid = (self.door[0] + self.door[1]) / 2
        self.floor = round(self.door[2], 3)
        rise = low - self.floor
        self.up = 3.2 < rise < 5.2 and step > 2.75
        self.s0 = self.s1 = self.deep = 0.0
        self.stairs = None

    # --- medidas
    def at(self, s, t):
        return self.b + self.e * s + self.inn * t

    def p(self, s, y, t):
        x, z = self.at(s, t)
        return np.array([x, y, z])

    def plot(self, s0, s1, t0, t1):
        return Polygon([self.at(s0, t0), self.at(s1, t0), self.at(s1, t1), self.at(s0, t1)])

    def try_stairs(self, s0, s1, deep):
        """Escalera pegada a una pared: en fondo, al lado contrario de la puerta, o a lo ancho del fondo."""
        if not self.up:
            return None
        run = (self.low - self.floor) * RUN
        for c, k in sorted(((s0 + HALF, 1.0), (s1 - HALF, -1.0)), key=lambda v: -abs(v[0] - self.mid)):
            f = WALL + 1.05
            if abs(c - self.mid) > 1.05 and f + run + 1.0 <= deep and s1 - s0 > 3.4:
                return {"foot": (c, f), "top": (c, f + run), "aisle": (c + k, f - 0.5), "landing": (c + k, f + run + 0.5), "open": (k, 0.0)}
        c = deep - HALF
        if s1 - s0 >= run + 2.0 and deep > WALL + 3.0:
            left = self.mid - s0 < s1 - self.mid
            f, k = (s0 + 1.0, 1.0) if left else (s1 - 1.0, -1.0)
            return {"foot": (f, c), "top": (f + k * run, c), "aisle": (f - k * 0.5, c - 1.0), "landing": (f + k * (run + 0.5), c - 1.0), "open": (0.0, -1.0)}
        return None

    def fit(self, poly, others):
        """La mejor planta que cabe detrás de la puerta. `others`: las demás casas que la tocan."""
        body = shapely.prepared.prep(poly.buffer(-0.12))
        skin = shapely.prepared.prep(poly.buffer(0.03))
        best = None
        for deep in np.arange(11.0, 3.9, -0.5):
            for wide in np.arange(11.0, 3.9, -0.5):
                if best and min(wide * deep, 80) + 40 <= best[0]:
                    continue
                for s0 in np.arange(max(0.3, self.door[1] + 0.35 - wide), min(self.door[0] - 0.35, self.w - 0.3 - wide) + 1e-6, 0.25):
                    s1 = s0 + wide
                    if not skin.contains(self.plot(s0, s1, 0.0, WALL)) or not body.contains(self.plot(s0, s1, WALL, deep)):
                        continue
                    stairs = self.try_stairs(s0, s1, deep)
                    score = min(wide * deep, 80) + (40 if stairs else 0) - abs((s0 + s1) / 2 - self.mid) * 0.2
                    if best is None or score > best[0]:
                        best = (score, s0, s1, deep, stairs)
        if best is None:
            return False
        _, self.s0, self.s1, self.deep, self.stairs = best
        self.score = best[0]
        # Grueso de los muros de los otros tres lados: medio metro, o hasta la cara de fuera de la casa.
        sides = lambda g: (self.plot(self.s0 - g, self.s0, 0.5, self.deep), self.plot(self.s1, self.s1 + g, 0.5, self.deep), self.plot(self.s0, self.s1, self.deep, self.deep + g))
        self.thick = [next((g for g in (0.5, 0.4, 0.3, 0.2) if skin.contains(sides(g)[k])), 0.12) for k in range(3)]
        return others.is_empty or others.intersection(self.plot(self.s0, self.s1, 0.05, self.deep)).area < 0.02

    # --- la puerta, en la fachada
    def cut_door(self, mesh, u):
        """El mismo escaparate, con un hueco donde estaba la hoja. Sin vértices de más en el borde, para que
        no se abran rayas con lo de al lado."""
        s = self.wide * (self.bays - 1 - self.bay)
        d0, d1, y0, y1 = self.door
        outer = [(s, self.sill), (s + self.wide, self.sill), (s + self.wide, self.sign), (s, self.sign)]
        inner = [(d0, y0), (d1, y0), (d1, y1), (d0, y1)]
        q = np.array(outer + inner)
        uv = np.column_stack([u + (q[:, 0] - s) / self.wide / 4, 1 - (q[:, 1] - self.sill) / (self.sign - self.sill)])
        index = [v for k in range(4) for v in (k, (k + 1) % 4, 4 + (k + 1) % 4, k, 4 + (k + 1) % 4, 4 + k)]
        mesh.add([self.p(a, y, 0.0) for a, y in q], (-self.inn[0], 0, -self.inn[1]), uv, (1, 1, 1), index)
        # La hoja, abierta hacia dentro, con el mismo dibujo por las dos caras.
        at = lambda y, t: self.p(d1 - 0.03, y, t)
        for k in (0.0, 0.03):
            c = [at(y0, 0.05), at(y0, 0.05 + d1 - d0), at(y1, 0.05 + d1 - d0), at(y1, 0.05)]
            c = [v - np.array([self.e[0], 0, self.e[1]]) * k for v in c]
            t = [uv[5], uv[4], uv[7], uv[6]]
            (c, t) = (c, t) if k else (c[::-1], t[::-1])
            mesh.quad(*c, (1, 1, 1), t)

    # --- lo que se ve siempre: paredes, suelos y techos
    def holes(self, storey):
        """Huecos de la fachada en cada piso: los que caben enteros en la sala."""
        out = []
        for m in range(self.bays):
            s, i = self.wide * m, (self.first_bay + (self.bays - 1 - m if storey == 0 else m)) % 4
            if storey == 0:
                kinds, y, k = ([] if i == SHUTTER else [PANE]), self.sill, self.h
                if self.bays - 1 - m == self.bay:
                    kinds = [PANE, DOOR]
            else:
                kinds, y, k = [windows(self.style, i)], self.low, self.step / 3.15
            for x0, x1, y0, y1 in kinds:
                h = (s + x0 * self.k, s + x1 * self.k, y + y0 * k, y + y1 * k)
                if h[0] > self.s0 + 0.06 and h[1] < self.s1 - 0.06:
                    out.append(h)
        return out

    def storeys(self):
        """Suelo y techo de cada piso."""
        if self.stairs:
            return [(self.floor, self.low - WALL), (self.low, self.low + min(self.step - 0.25, 2.9))]
        return [(self.floor, min(self.sign - 0.2, self.floor + 3.6))]

    def well(self):
        """Hueco de la escalera, en (s, t)."""
        if not self.stairs:
            return Polygon()
        f, t = np.array(self.stairs["foot"]), np.array(self.stairs["top"])
        return LineString([f, t]).buffer(HALF, cap_style="flat").intersection(rect(self.s0, 0, self.s1, self.deep))

    def panel(self, mesh, shape, place, n, col, triangulate, tile=None):
        for g in shapely.get_parts(shape):
            if g.area < 1e-4:
                continue
            v, t = triangulate(g)
            p = np.array([place(*q) for q in v])
            a, b, c = p[t[:, 0]], p[t[:, 1]], p[t[:, 2]]
            t = np.where(((np.cross(b - a, c - a) @ np.asarray(n)) < 0)[:, None], t[:, ::-1], t)
            mesh.add(p[t].reshape(-1, 3), n, (v / tile)[t].reshape(-1, 2) if tile else (0, 0), col, np.arange(t.size))

    def shell(self, mesh, triangulate, r):
        e, inn, up = np.array([self.e[0], 0, self.e[1]]), np.array([self.inn[0], 0, self.inn[1]]), np.array([0, 1.0, 0])
        s0, s1, deep, well = self.s0, self.s1, self.deep, self.well()
        do = lambda shape, place, n, col: self.panel(mesh, shape, place, n, col, triangulate)
        plan_ = rect(s0, WALL, s1, deep)
        for k, (y0, y1) in enumerate(self.storeys()):
            paint = PAINT[r.integers(len(PAINT))]
            holes = self.holes(k)
            # Los marcos llegan al suelo por la puerta: el hueco no puede tocar el borde.
            front = rect(s0, y0, s1, y1).difference(unary_union([rect(a, max(lo, y0 - 1), b, hi) for a, b, lo, hi in holes]))
            do(front, lambda s, y: self.p(s, y, WALL), inn, paint)
            for a, b, lo, hi in holes:
                for s, n in ((a, e), (b, -e)):
                    do(rect(0.0, lo, WALL, hi), lambda t, y, s=s: self.p(s, y, t), n, FRAME if k == 0 else WHITE)
                for y, n in ((lo, up), (hi, -up)):
                    do(rect(a, 0.0, b, WALL), lambda s, t, y=y: self.p(s, y, t), n, FRAME if k == 0 else WHITE)
            for s, n in ((s0, e), (s1, -e)):
                do(rect(WALL, y0, deep, y1), lambda t, y, s=s: self.p(s, y, t), n, paint)
            do(rect(s0, y0, s1, y1), lambda s, y: self.p(s, y, deep), -inn, tuple(np.array(paint) * 0.97))
            do(plan_.difference(well) if k else plan_, lambda s, t: self.p(s, y0, t), up, (0.55, 0.46, 0.37))
            last = k + 1 == len(self.storeys())
            do(plan_ if last else plan_.difference(well), lambda s, t: self.p(s, y1, t), -up, (0.93, 0.93, 0.91))
        if self.stairs:
            # Canto del forjado alrededor del hueco.
            q = np.asarray(well.exterior.coords)
            c = np.array(well.centroid.coords[0])
            for a, b in zip(q, q[1:]):
                d = np.array([-(b - a)[1], (b - a)[0]])
                d = d if d @ (c - a) > 0 else -d
                n = e * d[0] + inn * d[1]
                do(rect(0, self.low - WALL, 1, self.low), lambda u, y, a=a, b=b: self.p(a[0] + (b[0] - a[0]) * u, y, a[1] + (b[1] - a[1]) * u), n / np.linalg.norm(n), WHITE)

    # --- lo que para: cajas (centro, tamaño, giro, inclinación)
    def slab(self, shape, y0, y1):
        out = []
        for g in shapely.get_parts(shape):
            a, b, c, d = g.bounds
            if c - a > 0.02 and d - b > 0.02:
                x, z = self.at((a + c) / 2, (b + d) / 2)
                out.append(((x, (y0 + y1) / 2, z), (c - a, y1 - y0, d - b), math.degrees(self.yaw), 0.0))
        return out

    def around(self, hole):
        """La planta alrededor de un hueco, en rectángulos."""
        s0, s1, deep = self.s0, self.s1, self.deep
        if hole.is_empty:
            return [rect(s0, 0, s1, deep)]
        a, b, c, d = hole.bounds
        return [rect(s0, 0, s1, b), rect(s0, d, s1, deep), rect(s0, b, a, d), rect(c, b, s1, d)]

    def solids(self, base, tall):
        """`base` y `tall`: de dónde a dónde llegan las paredes."""
        s0, s1, deep = self.s0, self.s1, self.deep
        d0, d1, y0, y1 = self.door
        out = self.slab(rect(s0, 0, s1, deep), self.floor - 0.5, self.floor)
        for a, b, lo in ((s0, d0, base), (d1, s1, base), (d0, d1, y1)):
            out += self.slab(rect(a, 0, b, WALL), lo, tall)
        left, right, back = self.thick
        for g in (rect(s0 - left, 0, s0, deep), rect(s1, 0, s1 + right, deep), rect(s0 - left, deep, s1 + right, deep + back)):
            out += self.slab(g, base, tall)
        levels = self.storeys()
        out += self.slab(rect(s0, 0, s1, deep), levels[-1][1], levels[-1][1] + 0.3)
        if self.stairs:
            for g in self.around(self.well()):
                out += self.slab(g, self.low - WALL, self.low)
            f, t = np.array(self.stairs["foot"]), np.array(self.stairs["top"])
            side, d, rise = np.array(self.stairs["open"]), (t - f), self.low - self.floor
            run = np.linalg.norm(d)
            d = d / run
            w = d[0] * self.e + d[1] * self.inn
            yaw, tilt = math.degrees(math.atan2(-w[1], w[0])), math.atan2(rise, run)
            mid = self.p((f[0] + t[0]) / 2, self.floor + rise / 2, (f[1] + t[1]) / 2)
            n = np.array([-w[0] * math.sin(tilt), math.cos(tilt), -w[1] * math.sin(tilt)])
            out.append((mid - n * 0.15, (math.hypot(run, rise), 0.3, HALF * 2), yaw, math.degrees(tilt)))
            for k in range(1, 5):
                g = LineString([f + d * run * k / 5, f + d * run * (k + 1) / 5]).buffer(HALF, cap_style="flat")
                out += self.slab(g, self.floor, self.floor + rise * k / 5 - 0.1)
            for (a, ya), (b, yb), _ in self.rails():
                a3, b3 = self.p(a[0], ya + 0.5, a[1]), self.p(b[0], yb + 0.5, b[1])
                v = b3 - a3
                flat = math.hypot(v[0], v[2])
                # Inclinada, la caja se echa hacia atrás por arriba: se acorta para no cerrar el pie.
                out.append(((a3 + b3) / 2, (np.linalg.norm(v) - abs(v[1]) / np.linalg.norm(v), 1.0, 0.06), math.degrees(math.atan2(-v[2], v[0])), math.degrees(math.atan2(v[1], flat))))
        return out

    def rails(self):
        """Barandillas: por el lado abierto de la escalera, arriba junto al hueco y en su cabecera."""
        f, t, side = np.array(self.stairs["foot"]), np.array(self.stairs["top"]), np.array(self.stairs["open"]) * (HALF - 0.03)
        d = (t - f) / np.linalg.norm(t - f)
        slope = (self.low - self.floor) / np.linalg.norm(t - f)
        run = np.linalg.norm(t - f)
        at = lambda k: self.floor + slope * k
        # La de la escalera se para bajo el forjado; la de arriba empieza donde hay hueco.
        half = (self.low - WALL - 1.05 - self.floor) / slope
        return [
            ((f + d * 0.4 + side, at(0.4)), (f + d * half + side, at(half)), "cuesta"),
            ((f + side * 1.12, self.low), (t - d * 0.4 + side * 1.12, self.low), "llano"),
            ((f - side, self.low), (f + side, self.low), "llano"),
        ]

    # --- escalera y muebles, solo de cerca
    def furnish(self, scene, triangulate, r):
        cell = f"casa{self.i}"
        plain, lamp = scene.mesh(cell, "liso"), scene.mesh(cell, "luz")
        solids = []
        kind = ["libreria", "cafe", "ultramarinos", "ropa"][self.i % 4]
        s0, s1, deep = self.s0, self.s1, self.deep
        st = self.stairs
        for k, (y0, y1) in enumerate(self.storeys()):
            hole = self.well() if k else Polygon()
            up = (0, 1.0, 0)
            floor = scene.mesh(cell, "madera" if k or kind in ("libreria", "ropa") else "baldosa")
            self.panel(floor, rect(s0, WALL, s1, deep).difference(self.well()), lambda s, t: self.p(s, y0 + 0.012, t), up, (0.80, 0.62, 0.45) if k or kind in ("libreria", "ropa") else (0.88, 0.85, 0.80), triangulate, 1.6)
            c = [((s0 + s1) / 2, (deep + WALL) / 2)]
            if (s1 - s0) * deep > 45:
                c = [((s0 * 3 + s1) / 4, (deep + WALL) / 2), ((s0 + s1 * 3) / 4, (deep + WALL) / 2)]
            for s, t in c:
                if not hole.buffer(0.7).contains(shapely.Point(s, t)):
                    x, z = self.at(s, t)
                    lamp.box((x, y1 - 0.05, z), (0.9, 0.08, 0.22), (1, 1, 1), self.yaw, True)
            # Por donde se pasa no se pone nada.
            if k == 0:
                way = [(self.mid, 0.0), (self.mid, WALL + 0.7)] + ([st["aisle"], st["foot"]] if st else [(self.mid, WALL + 1.5)])
                busy = [LineString(way).buffer(0.62), self.well(), rect(self.door[1] - 0.1, 0, self.door[1] + 0.25, 1.3)]
            else:
                busy = [LineString([st["top"], st["landing"]]).buffer(0.75), hole.buffer(0.12)]
            f = Furnisher(self, plain, r, y0, y1, busy, solids)
            getattr(f, kind if k == 0 else "piso")()
        if st:
            self.draw_stairs(plain, r)
        return solids

    def draw_stairs(self, mesh, r):
        st, rise = self.stairs, self.low - self.floor
        f, t = np.array(st["foot"]), np.array(st["top"])
        wood = np.array(WOOD[r.integers(3)])
        n = round(rise / 0.185)
        for k in range(n):
            g = LineString([f + (t - f) * k / n, f + (t - f) * (k + 1) / n]).buffer(HALF - 0.01, cap_style="flat").bounds
            y = self.floor + rise * (k + 0.5) / n
            x, z = self.at((g[0] + g[2]) / 2, (g[1] + g[3]) / 2)
            size = (g[2] - g[0], g[3] - g[1])
            mesh.box((x, (self.floor + y - 0.04) / 2, z), (size[0], y - 0.04 - self.floor, size[1]), WHITE, self.yaw)
            mesh.box((x, y - 0.02, z), (size[0] + 0.02, 0.04, size[1] + 0.02), wood, self.yaw)
        for (a, ya), (b, yb), _ in self.rails():
            a3, b3 = self.p(a[0], ya, a[1]), self.p(b[0], yb, b[1])
            up = np.array([0, 1.0, 0])
            beam(mesh, a3 + up * 0.98, b3 + up * 0.98, 0.06, 0.05, wood)
            m = max(2, round(math.dist(a3, b3) / 0.16))
            for q in range(m + 1):
                c = a3 + (b3 - a3) * q / m
                mesh.box((c[0], c[1] + 0.48, c[2]), (0.025, 0.96, 0.025), (0.16, 0.16, 0.17), self.yaw)

    def toml(self, kind):
        c = lambda s, t: "[{:.2f}, {:.2f}]".format(*self.at(s, t))
        s0, s1, deep = self.s0, self.s1, self.deep
        text = f'\n[[room]]\nname = "{kind} {self.i}"\ncorners = [{c(s0, 0)}, {c(s1, 0)}, {c(s1, deep)}, {c(s0, deep)}]\n'
        text += f"floors = [{', '.join(f'{y:.3f}' for y, _ in self.storeys())}]\ndoor = [{c(self.mid, -FRONT)}, {c(self.mid, WALL + 0.7)}]\n"
        if self.stairs:
            st = self.stairs
            text += f"stairs = {{ aisle = {c(*st['aisle'])}, foot = {c(*st['foot'])}, top = {c(*st['top'])}, landing = {c(*st['landing'])}, half_width = {HALF} }}\n"
        return text


def beam(mesh, a, b, w, h, col):
    """Barra de `a` a `b`, aunque suba."""
    d = (b - a) / np.linalg.norm(b - a)
    side = np.cross((0, 1.0, 0), d)
    side = side / np.linalg.norm(side)
    up = np.cross(d, side)
    c, x, y, z = (a + b) / 2, (b - a) / 2, up * h / 2, side * w / 2
    for n, u, v in ((x, y, z), (y, z, x), (z, x, y)):
        mesh.quad(c + n - u - v, c + n + u - v, c + n + u + v, c + n - u + v, col)
        mesh.quad(c - n - u - v, c - n - u + v, c - n + u + v, c - n + u - v, col)


class Furnisher:
    """Pone muebles en un piso: pegados a una pared o sueltos, donde no estorben."""

    def __init__(self, room, mesh, r, y0, y1, busy, solids):
        self.room, self.mesh, self.r, self.y, self.high, self.busy, self.solids = room, mesh, r, y0, y1 - y0, busy, solids
        self.wood = np.array(WOOD[r.integers(len(WOOD))])

    def pick(self, colors):
        c = np.array(colors[self.r.integers(len(colors))])
        return (c * 0.72 + c.mean() * 0.28) * self.r.uniform(0.75, 1.0)

    def put(self, w, d, h, draw, walls="FBLR", gap=0.0, solid=True):
        """Un mueble de `w` de frente y `d` de fondo. `draw` recibe una función que pone cajas: a lo ancho,
        desde la pared y en alto. Devuelve si cabía."""
        q, r = self.room, self.r
        s0, s1, t0, t1 = q.s0 + 0.02, q.s1 - 0.02, WALL + 0.02, q.deep - 0.02
        sides = {"B": ((s0, t1), (1, 0), (0, -1), s1 - s0), "F": ((s0, t0), (1, 0), (0, 1), s1 - s0), "L": ((s0, t0), (0, 1), (1, 0), t1 - t0), "R": ((s1, t0), (0, 1), (-1, 0), t1 - t0)}
        spots = []
        if walls == "M":
            for _ in range(60):
                turn = r.random() < 0.5
                a, b = (w, d) if turn else (d, w)
                if s1 - s0 > a + 0.8 and t1 - t0 > b + 0.8:
                    o = (r.uniform(s0 + 0.4, s1 - 0.4 - a), r.uniform(t0 + 0.6, t1 - 0.2 - b))
                    spots.append((o, (1, 0), (0, 1)) if turn else (o, (0, 1), (1, 0)))
        else:
            for name in r.permutation(list(walls)):
                o, x, z, long = sides[name]
                for a in r.permutation(np.arange(0.0, max(0.0, long - w) + 0.01, 0.2)):
                    spots.append(((o[0] + x[0] * a, o[1] + x[1] * a), x, z))
        for o, x, z in spots:
            at = lambda a, b: (o[0] + x[0] * a + z[0] * b, o[1] + x[1] * a + z[1] * b)
            spot = LineString([at(0, 0), at(w, d)]).envelope
            if any(spot.buffer(gap, join_style="mitre").intersects(b) for b in self.busy):
                continue

            def cube(x0, x1, z0, z1, y0, y1, col):
                (a, b), (c, e) = at(x0, z0), at(x1, z1)
                px, pz = q.at((a + c) / 2, (b + e) / 2)
                self.mesh.box((px, self.y + (y0 + y1) / 2, pz), (abs(c - a), y1 - y0, abs(e - b)), np.clip(col, 0, 1), q.yaw, y0 > 0.3)

            draw(cube)
            if solid:
                self.busy.append(spot)
                self.solids.extend(q.slab(spot, self.y, self.y + h))
            return True
        return False

    # --- piezas
    def shelf(self, goods, w=1.6, h=2.1, walls="BLR"):
        r, wood = self.r, self.wood

        def draw(cube):
            cube(0, w, 0, 0.03, 0, h, wood * 0.8)
            for x in (0, w - 0.03):
                cube(x, x + 0.03, 0, 0.34, 0, h, wood)
            for y in np.linspace(0.08, h - 0.03, 6):
                cube(0.03, w - 0.03, 0.03, 0.34, y, y + 0.03, wood)
                if y > h - 0.1:
                    continue
                x = 0.06
                while x < w - 0.3:
                    b = r.uniform(0.10, 0.30)
                    if r.random() < 0.88:
                        cube(x, x + b - 0.01, 0.06, r.uniform(0.22, 0.32), y + 0.03, y + r.uniform(0.18, 0.33), self.pick(goods))
                    x += b
        return self.put(w, 0.36, h, draw, walls)

    def counter(self, w=1.7, walls="BLR"):
        """Mostrador con sitio detrás para quien atiende."""
        def draw(cube):
            cube(0, w, 0.85, 1.40, 0, 1.0, self.wood)
            cube(-0.04, w + 0.04, 0.82, 1.45, 1.0, 1.05, (0.85, 0.84, 0.81))
            cube(0.2, 0.55, 1.0, 1.3, 1.05, 1.18, (0.12, 0.12, 0.13))
            cube(0.22, 0.53, 1.02, 1.06, 1.18, 1.42, (0.10, 0.12, 0.15))
            cube(0, w, 0, 0.30, 1.35, 1.40, self.wood)
            x = 0.05
            while x < w - 0.15:
                b = self.r.uniform(0.08, 0.13)
                cube(x, x + b - 0.02, 0.05, 0.18, 1.40, 1.40 + self.r.uniform(0.2, 0.34), self.pick(GOODS))
                x += b
        return self.put(w, 1.45, 1.05, draw, walls, 0.15)

    def table(self, w=0.8, d=0.8, seats=2):
        top, seat = self.wood, self.pick(GOODS)
        full = d + 1.1

        def draw(cube):
            z = 0.55
            cube(0, w, z, z + d, 0.72, 0.76, top)
            for x in (0.04, w - 0.09):
                for q in (z + 0.04, z + d - 0.09):
                    cube(x, x + 0.05, q, q + 0.05, 0, 0.72, top * 0.7)
            for k in range(seats):
                x = w * (k // 2 + 0.5) / math.ceil(seats / 2) - 0.2
                near = k % 2 == 0
                q = 0.08 if near else full - 0.48
                cube(x, x + 0.4, q, q + 0.4, 0.42, 0.46, seat)
                back = q if near else q + 0.36
                cube(x, x + 0.4, back, back + 0.04, 0.46, 0.9, seat)
                for a in (0.02, 0.34):
                    for b in (0.02, 0.34):
                        cube(x + a, x + a + 0.04, q + b, q + b + 0.04, 0, 0.42, (0.2, 0.2, 0.2))
            cube(w / 2 - 0.05, w / 2 + 0.05, z + d / 2 - 0.05, z + d / 2 + 0.05, 0.76, 0.86, self.pick(GOODS))
        return self.put(w, full, 0.9, draw, "M", 0.35)

    def display(self, colors):
        """Mesa baja con género a la vista."""
        def draw(cube):
            cube(0, 1.5, 0, 0.8, 0, 0.7, self.wood)
            for i in range(5):
                for j in range(3):
                    if self.r.random() < 0.85:
                        x, z = 0.05 + i * 0.29, 0.05 + j * 0.25
                        cube(x, x + 0.24, z, z + 0.2, 0.7, 0.7 + self.r.uniform(0.04, 0.2), self.pick(colors))
        return self.put(1.5, 0.8, 0.9, draw, "M", 0.45)

    def rack(self):
        """Perchero con ropa."""
        def draw(cube):
            for x in (0.03, 1.43):
                cube(x, x + 0.03, 0.24, 0.27, 0, 1.5, (0.7, 0.7, 0.7))
                cube(x, x + 0.03, 0.02, 0.5, 0, 0.03, (0.7, 0.7, 0.7))
            cube(0.03, 1.46, 0.24, 0.27, 1.5, 1.53, (0.7, 0.7, 0.7))
            x = 0.12
            while x < 1.36:
                cube(x, x + 0.045, 0.04, 0.47, self.r.uniform(0.45, 0.8), 1.47, self.pick(GOODS))
                x += self.r.uniform(0.06, 0.11)
        return self.put(1.5, 0.52, 1.5, draw, "M" if self.r.random() < 0.4 else "BLR", 0.3)

    def plant(self):
        def draw(cube):
            cube(0.08, 0.36, 0.08, 0.36, 0, 0.34, (0.62, 0.38, 0.27))
            for a, b, y, h in ((0.0, 0.3, 0.4, 0.35), (0.12, 0.42, 0.62, 0.3), (0.05, 0.36, 0.85, 0.28)):
                cube(a, a + 0.3, b - 0.28, b, y, y + h, (0.16, 0.30 + a * 0.4, 0.12))
        return self.put(0.44, 0.44, 1.1, draw)

    # --- repartos
    def libreria(self):
        self.counter()
        for _ in range(7):
            self.shelf(GOODS)
        for _ in range(3):
            self.display(GOODS)
        self.plant()

    def cafe(self):
        self.counter(2.4) or self.counter(1.6)
        for _ in range(6):
            self.table(seats=2)
        self.shelf([(0.30, 0.42, 0.22), (0.45, 0.24, 0.12), (0.75, 0.72, 0.62)], 1.2)
        self.plant()

    def ultramarinos(self):
        self.counter()
        fruit = [(0.80, 0.18, 0.12), (0.90, 0.55, 0.12), (0.85, 0.76, 0.22), (0.35, 0.55, 0.18), (0.50, 0.24, 0.32)]
        for _ in range(5):
            self.shelf(GOODS)
        for _ in range(4):
            self.display(fruit)

    def ropa(self):
        self.counter(1.4)
        for _ in range(5):
            self.rack()
        self.shelf([(0.86, 0.84, 0.80), (0.24, 0.30, 0.42), (0.55, 0.50, 0.44)])
        self.display([(0.86, 0.84, 0.80), (0.24, 0.30, 0.42), (0.60, 0.22, 0.20)])
        self.plant()

    def piso(self):
        cloth, metal = self.pick(GOODS[1:7]) * 0.5 + 0.35, (0.82, 0.82, 0.81)

        def kitchen(cube):
            cube(0, 2.4, 0, 0.6, 0, 0.88, (0.88, 0.88, 0.86))
            cube(0, 2.4, 0, 0.62, 0.88, 0.92, (0.30, 0.30, 0.31))
            cube(0.2, 0.75, 0.1, 0.5, 0.92, 0.93, (0.05, 0.05, 0.06))
            cube(1.2, 1.75, 0.12, 0.5, 0.92, 0.94, metal)
            cube(0, 1.8, 0, 0.34, 1.45, 2.1, (0.88, 0.88, 0.86))
            for x in (0.6, 1.2, 1.8):
                cube(x - 0.005, x + 0.005, 0.6, 0.605, 0.05, 0.86, (0.4, 0.4, 0.4))

        def fridge(cube):
            cube(0, 0.62, 0, 0.64, 0, 1.85, metal)
            cube(0.05, 0.08, 0.64, 0.67, 0.9, 1.5, (0.3, 0.3, 0.3))

        def bed(cube):
            cube(0, 1.5, 0, 0.06, 0, 1.0, self.wood)
            cube(0, 1.5, 0.06, 2.05, 0.05, 0.3, self.wood)
            cube(0.02, 1.48, 0.08, 2.03, 0.3, 0.5, (0.93, 0.92, 0.89))
            cube(0, 1.5, 0.7, 2.06, 0.32, 0.55, cloth)
            for x in (0.1, 0.8):
                cube(x, x + 0.6, 0.12, 0.5, 0.5, 0.62, (0.96, 0.95, 0.93))

        def sofa(cube):
            cube(0, 2.0, 0, 0.85, 0.08, 0.42, cloth)
            cube(0, 2.0, 0, 0.22, 0.42, 0.85, cloth * 0.95)
            for x in (0, 1.82):
                cube(x, x + 0.18, 0, 0.85, 0.42, 0.6, cloth * 0.95)
            cube(0.3, 0.7, 0.22, 0.34, 0.45, 0.8, self.pick(GOODS))

        def telly(cube):
            cube(0, 1.6, 0, 0.4, 0, 0.45, self.wood)
            cube(0.25, 1.35, 0.12, 0.17, 0.5, 1.12, (0.03, 0.03, 0.04))
            cube(0.7, 0.9, 0.1, 0.2, 0.45, 0.5, (0.1, 0.1, 0.1))

        def wardrobe(cube):
            cube(0, 1.5, 0, 0.6, 0, 2.15, self.wood)
            for x in (0.5, 1.0):
                cube(x - 0.005, x + 0.005, 0.6, 0.605, 0.05, 2.1, self.wood * 0.5)

        self.put(2.4, 0.62, 0.92, kitchen, "BLR")
        self.put(0.62, 0.66, 1.85, fridge, "BLR")
        self.put(1.5, 2.06, 0.55, bed, "BLR", 0.1)
        self.put(2.0, 0.85, 0.85, sofa, "BLRF", 0.1)
        self.put(1.6, 0.4, 0.5, telly, "BLRF", 0.1)
        self.put(1.5, 0.6, 2.15, wardrobe, "BLR")
        self.table(1.2, 0.8, 4)
        self.shelf(GOODS, 1.0, 1.8)
        self.plant()
        low, c = 0.02, self.pick(GOODS) * 0.6 + 0.25
        self.put(2.0, 1.4, 0.0, lambda cube: cube(0, 2.0, 0, 1.4, 0.013, low, c), "M", 0.0, solid=False)


KINDS = ["Librería", "Café", "Ultramarinos", "Tienda de ropa"]
