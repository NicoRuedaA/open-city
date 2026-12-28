"""El suelo con cuestas de la parte jugable: del relieve real, una rejilla fina por la que se puede
conducir. La lee el juego (`relief.toml`) y la usa genera.py para apoyar casas y monumentos."""
import numpy as np
import shapely
from scipy import sparse
from scipy.sparse.linalg import spsolve


class Surface:
    """Igual que `Relief` en crates/city_proto/src/relief.rs: mismos triángulos, misma altura."""

    def __init__(self, x0, z0, cell, heights):
        self.x0, self.z0, self.cell, self.h = x0, z0, cell, heights
        rows, cols = heights.shape
        self.rect = shapely.box(x0, z0, x0 + (cols - 1) * cell, z0 + (rows - 1) * cell)
        shapely.prepare(self.rect)

    def at(self, x, z):
        rows, cols = self.h.shape
        u = np.clip((np.asarray(x, float) - self.x0) / self.cell, 0, cols - 1)
        v = np.clip((np.asarray(z, float) - self.z0) / self.cell, 0, rows - 1)
        j, i = np.minimum(u.astype(int), cols - 2), np.minimum(v.astype(int), rows - 2)
        u, v = u - j, v - i
        nw, ne, sw, se = self.h[i, j], self.h[i, j + 1], self.h[i + 1, j], self.h[i + 1, j + 1]
        return np.where(u + v <= 1, nw + (ne - nw) * u + (sw - nw) * v, se + (sw - se) * (1 - u) + (ne - se) * (1 - v))

    def write(self, path, head):
        # Tres decimales, sin ceros de más.
        rows = ",\n".join("    [" + ", ".join(f"{v:.3f}".rstrip("0") + ("0" if f"{v:.3f}".endswith("000") else "") for v in r) + "]" for r in self.h)
        path.write_text(f"{head}at = [{self.x0:.1f}, {self.z0:.1f}]\ncell = {self.cell:.1f}\nheights = [\n{rows},\n]\n")


def level(raw, box, cell, streets, pads, dry):
    """Superficie que sigue el relieve `raw(x, z)` y a la vez es suave, llana de acera a acera en cada
    calle y a su cota bajo cada monumento. En el borde de `box` es exactamente `raw`.

    streets: [(línea, media anchura con aceras, cuesta máxima o None)]; pads: [(polígono, altura, fuerza)],
    o en vez de la altura una función de (x, z) que devuelve las dos cosas punto a punto.
    dry: hasta dónde llega el suelo; más allá, el fondo del mar.
    """
    x0, z0, x1, z1 = box
    xs, zs = np.arange(x0, x1 + 0.1, cell), np.arange(z0, z1 + 0.1, cell)
    rows, cols = len(zs), len(xs)
    gx, gz = np.meshgrid(xs, zs)
    want = raw(gx.ravel(), gz.ravel())
    n = rows * cols
    index = np.arange(n).reshape(rows, cols)
    eqs, rhs = [], []

    def add(columns, values, right, weight):
        m = len(columns[0])
        weight = np.broadcast_to(weight, m)
        r = np.tile(np.arange(m), len(columns))
        v = np.concatenate([np.broadcast_to(a, m) * weight for a in values])
        eqs.append(sparse.csr_matrix((v, (r, np.concatenate(columns))), shape=(m, n)))
        rhs.append(np.broadcast_to(right, m) * weight)

    every = index.ravel()
    add([every], [1.0], want, 1.0)
    # Suave: sin cambios bruscos de cuesta.
    for a, b, c in ((index[:, :-2], index[:, 1:-1], index[:, 2:]), (index[:-2], index[1:-1], index[2:])):
        add([a.ravel(), b.ravel(), c.ravel()], [1.0, -2.0, 1.0], 0.0, 7.0)
    # Llano a lo ancho de las calles: en cada cuadro manda la más cercana.
    mid = shapely.points((gx[:-1, :-1] + cell / 2).ravel(), (gz[:-1, :-1] + cell / 2).ravel())
    nw, ne, sw, se = (a.ravel() for a in (index[:-1, :-1], index[:-1, 1:], index[1:, :-1], index[1:, 1:]))
    limited = []
    for line, half, steepest in streets:
        near = np.nonzero(shapely.dwithin(mid, line, half))[0]
        if not len(near):
            continue
        d = shapely.line_locate_point(line, mid[near])
        a, b = (shapely.get_coordinates(shapely.line_interpolate_point(line, np.clip(d + e, 0, line.length))) for e in (-3.0, 3.0))
        t = b - a
        t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-9)
        ox, oz = -t[:, 1] / 2, t[:, 0] / 2
        corners = [nw[near], ne[near], sw[near], se[near]]
        add(corners, [-ox - oz, ox - oz, -ox + oz, ox + oz], 0.0, 30.0)
        if steepest:
            tx, tz = t[:, 0] / (2 * cell), t[:, 1] / (2 * cell)
            limited.append((corners, [-tx - tz, tx - tz, -tx + tz, tx + tz], steepest))
    points = shapely.points(gx.ravel(), gz.ravel())
    for poly, height, force in pads:
        k = np.nonzero(shapely.intersects(poly, points))[0]
        if callable(height):
            height, force = height(gx.ravel()[k], gz.ravel()[k])
        add([k], [1.0], height, force)
    edge = np.unique(np.concatenate([index[0], index[-1], index[:, 0], index[:, -1]]))
    add([edge], [1.0], want[edge], 1e4)
    def solve():
        a, b = sparse.vstack(eqs).tocsr(), np.concatenate(rhs)
        return spsolve((a.T @ a).tocsc(), a.T @ b)

    h = solve()
    # Donde una calle con tráfico sale demasiado empinada se le pide la cuesta máxima, y se repite
    # hasta que todas cumplen.
    for _ in range(12):
        steep = False
        for corners, along, steepest in limited:
            g = sum(h[c] * k for c, k in zip(corners, along))
            over = np.nonzero(np.abs(g) > steepest)[0]
            if len(over):
                steep = True
                add([c[over] for c in corners], [k[over] for k in along], np.sign(g[over]) * steepest * 0.9, 60.0)
        if not steep:
            break
        h = solve()
    h[shapely.distance(points, dry) > 2.5 * cell] = -8.0
    return Surface(x0, z0, cell, np.round(h, 3).reshape(rows, cols) + 0.0)
