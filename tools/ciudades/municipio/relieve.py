"""El suelo con cuestas: del relieve real, una rejilla de 2 m por la que se conduce y se anda. Cada calle
es llana de acera a acera, sin cuestas imposibles, y cada casa tiene su suelo a una sola cota.

Es el método de tools/ciudades/santander/relieve.py (mínimos cuadrados), por teselas que se pisan para
que no haya escalón entre una y otra. Primero las calles; luego, el suelo de cada casa a la altura de la
suya, que ya no se mueve."""
import numpy as np
import shapely
from scipy import sparse
from scipy.sparse.linalg import spsolve

import marco
import mosaico

CELDA, N, M = 2.0, 128, 16
CUESTA_MAX = 0.16
# Lo que pesa que la calle quede a su altura de verdad: sin esto, en un pueblo en cuesta las casas tiran de ella.
CALLE_FIEL = 30.0
# Y lo que pesa que una casa quede a la altura de la calle de su puerta.
CASA_A_SU_CALLE = 40.0
# Hasta dónde entra una calle por debajo de las casas que dan a ella (m): lo justo para que la acera llegue llana a la pared con
# puntos cada 2 m. Lo demás de la casa va a la altura de la calle de su puerta, y el desnivel queda dentro.
TRAS_LA_PARED = 3.0


def recorte(suelo, tx, tz, margen=M):
    """Alturas reales de la tesela y su margen."""
    j0, i0 = int((tx * 256 - mosaico.X0) / CELDA) - margen, int((tz * 256 - mosaico.Z0) / CELDA) - margen
    n = N + 2 * margen + 1
    i, j = np.clip(np.arange(i0, i0 + n), 0, suelo.shape[0] - 1), np.clip(np.arange(j0, j0 + n), 0, suelo.shape[1] - 1)
    return np.asarray(suelo[np.ix_(i, j)], float)


def allana(want, tx, tz, calles, bases, puentes=None, bocas=()):
    """calles: [(línea, media anchura, con coches)]; bases: [(superficie que va a una sola cota, punto de la
    calle del que la toma o None, plano (a, b, c) que sigue en vez de ir a una cota, o None, y las paredes que dan a la
    calle, si las tiene: [(pared, eje de esa calle)])]; si dos se pisan, manda la primera;
    puentes: sitios cerca de los que el terreno puede dar un escalón, porque ahí lo tapa un tablero;
    bocas: por dónde se entra a los tableros (`puentes.bocas`): el suelo llega a su altura."""
    n = want.shape[0]
    x0, z0 = tx * 256 - M * CELDA, tz * 256 - M * CELDA
    xs = x0 + np.arange(n) * CELDA
    zs = z0 + np.arange(n) * CELDA
    gx, gz = np.meshgrid(xs, zs)
    idx = np.arange(n * n).reshape(n, n)
    filas, cols, vals, rhs, cuenta = [], [], [], [], 0

    def pon(columnas, valores, derecha, peso):
        nonlocal cuenta
        m = len(columnas[0])
        peso = np.broadcast_to(np.asarray(peso, float), m)
        for c, v in zip(columnas, valores):
            filas.append(np.arange(cuenta, cuenta + m))
            cols.append(c)
            vals.append(np.broadcast_to(v, m) * peso)
        rhs.append(np.broadcast_to(derecha, m) * peso)
        cuenta += m

    dueno = np.full(n * n, -1)
    if bases:
        # De quién es cada punto de la rejilla. Los de una explanada tienen ya su altura; los de una casa, la que salga.
        arbol = shapely.STRtree([b[0] for b in bases])
        p, cual = arbol.query(shapely.points(gx.ravel(), gz.ravel()), predicate="intersects")
        orden = np.argsort(-cual, kind="stable")
        dueno[p[orden]] = cual[orden]
        planos = np.array([b[2] if b[2] is not None else (np.nan,) * 3 for b in bases], float)
        y = (planos[dueno] * np.column_stack([gx.ravel(), gz.ravel(), np.ones(n * n)])).sum(1)
        fijos = np.nonzero((dueno >= 0) & np.isfinite(y))[0]
        if len(fijos):
            want = want.copy()
            want.ravel()[fijos] = y[fijos]
            pon([fijos], [1.0], y[fijos], 40.0)
            dueno[fijos] = -1

    obra = np.zeros((n, n), bool)
    if puentes is not None and len(puentes):
        for px, pz in puentes:
            obra |= np.hypot(gx - px, gz - pz) < 60
    pon([idx.ravel()], [1.0], want.ravel(), np.where(obra, 3.0, 1.0).ravel())
    for a, b, c in ((idx[:, :-2], idx[:, 1:-1], idx[:, 2:]), (idx[:-2], idx[1:-1], idx[2:])):
        a, b, c = a.ravel(), b.ravel(), c.ravel()
        h = want.ravel()
        quiebro = obra.ravel()[b] & (np.abs(h[a] - 2 * h[b] + h[c]) > 0.7)
        pon([a, b, c], [1.0, -2.0, 1.0], 0.0, np.where(quiebro, 0.15, 5.0))
    for q, d, media, y, sube in bocas:
        s, r = (gx - q[0]) * d[0] + (gz - q[1]) * d[1], (gz - q[1]) * d[0] - (gx - q[0]) * d[1]
        m = (s > -1.5) & (s < 4) & (np.abs(r) < media + 1.5)
        if m.any():
            pon([idx[m]], [1.0], y + sube * s[m], 80.0)
    limita = []
    if calles:
        medio = shapely.points((gx[:-1, :-1] + CELDA / 2).ravel(), (gz[:-1, :-1] + CELDA / 2).ravel())
        lineas = np.array([c[0] for c in calles])
        medias = np.array([c[1] for c in calles])
        arbol_calles = shapely.STRtree(lineas)
        (k, cual), d = arbol_calles.query_nearest(medio, max_distance=float(medias.max()), return_distance=True, all_matches=False)
        bien = d <= medias[cual]
        k, cual = k[bien], cual[bien]
        if len(k) and puentes is not None and len(puentes):
            # Donde una calle acaba en un puente, su asfalto no sigue por el aire.
            s = shapely.line_locate_point(lineas[cual], medio[k])
            corta = np.array([c[3] if len(c) > 3 else (False, False) for c in calles])[cual]
            bien = ~((corta[:, 0] & (s <= 1e-6)) | (corta[:, 1] & (s >= shapely.length(lineas[cual]) - 1e-6)))
            k, cual = k[bien], cual[bien]
        if len(k):
            l = lineas[cual]
            s = shapely.line_locate_point(l, medio[k])
            largo = shapely.length(l)
            a = shapely.get_coordinates(shapely.line_interpolate_point(l, np.maximum(s - 3, 0)))
            b = shapely.get_coordinates(shapely.line_interpolate_point(l, np.minimum(s + 3, largo)))
            t = b - a
            t /= np.maximum(np.hypot(t[:, 0], t[:, 1])[:, None], 1e-9)
            e = [q.ravel()[k] for q in (idx[:-1, :-1], idx[:-1, 1:], idx[1:, :-1], idx[1:, 1:])]
            ox, oz = -t[:, 1] / 2, t[:, 0] / 2
            pon(e, [-ox - oz, ox - oz, -ox + oz, ox + oz], 0.0, 30.0)
            pon(e, [0.25] * 4, sum(want.ravel()[q] for q in e) / 4, CALLE_FIEL)
            con = np.array([c[2] for c in calles])[cual]
            u, v = t[:, 0] / (2 * CELDA), t[:, 1] / (2 * CELDA)
            limita = [([q[con] for q in e], [(-u - v)[con], (u - v)[con], (-u + v)[con], (u + v)[con]])]
    sigue = None
    if bases:
        frente = np.array([b[1] if b[1] is not None else (np.nan, np.nan) for b in bases], float)
        suyo = np.nonzero(dueno >= 0)[0]
        q = (frente[dueno[suyo]] - [x0, z0]) / CELDA
        muros = [(n, m, e) for n, b in enumerate(bases) for f in b[3:] for m, e in f]
        if muros and len(suyo):
            # Por detrás de cada pared a la calle, el suelo sigue a esa calle y no a la de la puerta.
            de, muro, eje = (np.array(v) for v in zip(*muros))
            pts = shapely.points(gx.ravel()[suyo], gz.ravel()[suyo])
            i, k = shapely.STRtree(muro).query(pts, predicate="dwithin", distance=TRAS_LA_PARED)
            suya = de[k] == dueno[suyo[i]]
            i, k = i[suya], k[suya]
            # Si tiene dos cerca, la que más.
            orden = np.argsort(-shapely.distance(pts[i], muro[k]), kind="stable")
            i, k = i[orden], k[orden]
            pie = shapely.line_interpolate_point(eje[k], shapely.line_locate_point(eje[k], pts[i]))
            q[i] = (shapely.get_coordinates(pie) - [x0, z0]) / CELDA
        en = np.isfinite(q).all(1) & (q >= 0).all(1) & (q < n - 1).all(1)
        if en.any():
            sigue = suyo[en], q[en]
        dueno = dueno.reshape(n, n)
        for a, b, i, j in ((dueno[:, :-1], dueno[:, 1:], idx[:, :-1], idx[:, 1:]), (dueno[:-1], dueno[1:], idx[:-1], idx[1:])):
            igual = (a == b) & (a >= 0)
            if igual.any():
                pon([i[igual], j[igual]], [1.0, -1.0], 0.0, 14.0)
    borde = np.unique(np.concatenate([idx[0], idx[-1], idx[:, 0], idx[:, -1]]))
    pon([borde], [1.0], want.ravel()[borde], 50.0)

    def resuelve():
        a = sparse.csr_matrix((np.concatenate(vals), (np.concatenate(filas), np.concatenate(cols))), shape=(cuenta, n * n))
        return spsolve((a.T @ a).tocsc(), a.T @ np.concatenate(rhs), permc_spec="MMD_AT_PLUS_A")

    def sin_cuestas():
        h = resuelve()
        for _ in range(5):
            empinada = False
            for e, k in limita:
                g = sum(h[c] * v for c, v in zip(e, k))
                pasa = np.nonzero(np.abs(g) > CUESTA_MAX)[0]
                if len(pasa) > 3:
                    empinada = True
                    pon([c[pasa] for c in e], [v[pasa] for v in k], np.sign(g[pasa]) * CUESTA_MAX * 0.9, 60.0)
            if not empinada:
                break
            h = resuelve()
        return h

    h = sin_cuestas()
    if sigue is not None:
        cuales, q = sigue
        j, i = q[:, 0].astype(int), q[:, 1].astype(int)
        a, b, r = q[:, 0] - j, q[:, 1] - i, h.reshape(n, n)
        calle = (r[i, j] * (1 - a) + r[i, j + 1] * a) * (1 - b) + (r[i + 1, j] * (1 - a) + r[i + 1, j + 1] * a) * b
        pon([cuales], [1.0], calle, CASA_A_SU_CALLE)
        h = sin_cuestas()
    return h.reshape(n, n)


def _rampa():
    """Peso de cada tesela: 0 en el borde de su margen, 1 a la misma distancia por dentro."""
    t = np.clip(np.minimum(np.arange(N + 2 * M + 1), np.arange(N + 2 * M + 1)[::-1]) / (2 * M), 0, 1)
    t = t * t * (3 - 2 * t)
    return np.outer(t, t)


PESO = _rampa()


def mezcla(trozos, tx, tz):
    """Alturas de la tesela a partir de la suya y las de alrededor."""
    suma, peso = np.zeros((N + 1, N + 1)), np.zeros((N + 1, N + 1))
    for dx in (-1, 0, 1):
        for dz in (-1, 0, 1):
            h = trozos.get((tx + dx, tz + dz))
            if h is None:
                continue
            # Parte de la vecina que cae en esta tesela.
            i0, j0 = M - dz * N, M - dx * N
            a0, a1 = max(0, -i0), min(N + 1, len(h) - i0)
            b0, b1 = max(0, -j0), min(N + 1, len(h) - j0)
            if a1 <= a0 or b1 <= b0:
                continue
            v, w = h[i0 + a0 : i0 + a1, j0 + b0 : j0 + b1], PESO[i0 + a0 : i0 + a1, j0 + b0 : j0 + b1]
            suma[a0:a1, b0:b1] += v * w
            peso[a0:a1, b0:b1] += w
    return suma / peso
