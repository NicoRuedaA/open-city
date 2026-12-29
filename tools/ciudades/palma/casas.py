"""De los edificios del Catastro a los volúmenes del juego: huellas limpias, plantas, estilo de fachada
y reparto en parcelas (una por módulo de 16 m, que es como las identifica el juego)."""
import zlib

import numpy as np
import shapely
from shapely.geometry import Polygon

import marco

# Lado máximo (m) de un edificio en el que se entra. Los mayores son naves, hospitales y centros
# comerciales: se ven y se chocan, pero no se genera su interior.
LADO_MAX = 60.0
PALMA, BALCONES, MODERNA, NAVE = range(4)
SILLAR, CREMA, OCRE, ROSA, BLANCO = range(5)
USOS = {"residential": 1, "agriculture": 2, "industrial": 3, "retail": 4, "office": 5, "publicServices": 6}


def azar(ref, k=0):
    """Número fijo de 0 a 1 para cada edificio."""
    return (zlib.crc32(f"{ref}/{k}".encode()) & 0xFFFFFF) / 0x1000000


def sin_agujeros(p, fondo=0):
    """Un polígono con patios, partido en trozos sin huecos por el centro del patio mayor."""
    if not p.interiors:
        return [p]
    huecos = [h for h in p.interiors if Polygon(h).area > 3.0]
    if not huecos or fondo > 5:
        return [Polygon(p.exterior)]
    p = Polygon(p.exterior, huecos)
    c = Polygon(max(huecos, key=lambda h: Polygon(h).area)).centroid
    x0, z0, x1, z1 = p.bounds
    corte = [shapely.box(x0 - 1, z0 - 1, c.x, z1 + 1), shapely.box(c.x, z0 - 1, x1 + 1, z1 + 1)]
    if x1 - x0 < z1 - z0:
        corte = [shapely.box(x0 - 1, z0 - 1, x1 + 1, c.y), shapely.box(x0 - 1, c.y, x1 + 1, z1 + 1)]
    return [t for m in corte for q in shapely.get_parts(shapely.intersection(p, m, grid_size=0.01)) if q.geom_type == "Polygon" for t in sin_agujeros(q, fondo + 1)]


def solo(g):
    """Solo las superficies, y válidas: las operaciones con rejilla dejan a veces líneas sueltas."""
    g = g if g.is_valid else shapely.make_valid(g)
    return shapely.MultiPolygon([p for p in shapely.get_parts(shapely.get_parts(g)) if p.geom_type == "Polygon" and p.area > 0.01])


def limpia(p):
    p = shapely.simplify(p, 0.2)
    c = np.round(shapely.get_coordinates(p.exterior)[:-1], 2)
    # Fuera los vértices repetidos y los que van en línea recta.
    for _ in range(2):
        a, b = np.roll(c, 1, 0), np.roll(c, -1, 0)
        cruz = np.abs((c[:, 0] - a[:, 0]) * (b[:, 1] - a[:, 1]) - (c[:, 1] - a[:, 1]) * (b[:, 0] - a[:, 0]))
        c = c[(cruz > 0.02 * np.maximum(np.hypot(*(b - a).T), 0.1)) & (np.hypot(*(c - a).T) > 0.05)]
        if len(c) < 3:
            return None
    q = Polygon(c)
    if not q.is_valid or q.area < 6.0:
        return None
    # Antihorario en (x, z), como lo lee el generador.
    return c if q.exterior.is_ccw else c[::-1]


def volumenes(partes):
    """Une los trozos de igual altura y quita los que son demasiado pequeños."""
    por = {}
    for plantas, g in partes:
        if plantas > 0:
            por.setdefault(min(plantas, 28), []).append(g)
    salida, tapado = [], None
    for plantas in sorted(por, reverse=True):
        u = shapely.union_all([g.buffer(0.06, join_style="mitre") for g in por[plantas]], grid_size=0.01).buffer(-0.06, join_style="mitre")
        if tapado is not None:
            u = solo(shapely.difference(solo(u), solo(tapado), grid_size=0.01))
        # Sin astillas: nada más estrecho que 1,4 m.
        u = u.buffer(-0.7, join_style="mitre").buffer(0.7, join_style="mitre", mitre_limit=2)
        tapado = u if tapado is None else solo(shapely.union(solo(tapado), solo(u), grid_size=0.01))
        for p in shapely.get_parts(u):
            if p.geom_type == "Polygon" and p.area > 6:
                salida += [(plantas, t) for t in sin_agujeros(p)]
    return [(n, c, Polygon(c)) for n, p in salida if (c := limpia(p)) is not None]


def estilo(ref, uso, ano, plantas, casco):
    r = azar(ref, 1)
    if uso in ("industrial", "agriculture"):
        return NAVE, (BLANCO, CREMA, OCRE)[int(r * 3)]
    if casco:
        s = PALMA if ano < 1950 and plantas >= 3 and r < 0.7 else BALCONES
        return s, (SILLAR, SILLAR, OCRE, CREMA, ROSA)[int(azar(ref, 2) * 5)]
    if ano >= 1960 or (ano == 0 and plantas > 3):
        return MODERNA, (BLANCO, CREMA, BLANCO, CREMA, OCRE, ROSA)[int(azar(ref, 2) * 6)]
    if ano < 1930 and plantas >= 4:
        return PALMA, (SILLAR, CREMA, OCRE)[int(azar(ref, 2) * 3)]
    return BALCONES, (CREMA, BLANCO, OCRE, SILLAR, ROSA)[int(azar(ref, 2) * 5)]


def todas(datos, zona, casco):
    """Lista de edificios: ref, uso, año, estilo, tono y volúmenes en coordenadas del juego."""
    shapely.prepare(zona)
    shapely.prepare(casco)
    caja = shapely.box(*marco.PLAZA)
    trozos = {}
    for ref, plantas, g in datos["partes"]:
        trozos.setdefault(ref, []).append((plantas, g))
    salida = []
    for ref, c in datos["casas"].items():
        if not zona.intersects(c["g"]):
            continue
        partes = trozos.get(ref) or [(1, c["g"])]
        if caja.intersects(c["g"]):
            partes = [(n, g.difference(caja.buffer(0.3, join_style="mitre"))) for n, g in partes]
        v = volumenes(partes)
        if not v:
            continue
        # Un edificio con cuerpos sueltos (una urbanización) son varios.
        grupos = shapely.get_parts(shapely.union_all([p.buffer(0.3) for _, _, p in v]))
        for k, u in enumerate(sorted(grupos, key=lambda g: -g.area)):
            mios = [(n, a) for n, a, p in v if u.intersects(p.representative_point())]
            if not mios or u.area < 14:
                continue
            alto = max(n for n, _ in mios)
            e, t = estilo(ref, c["uso"], c["ano"], alto, casco.intersects(u.centroid))
            salida.append({"ref": ref if k == 0 else f"{ref}.{k}", "uso": USOS.get(c["uso"], 0), "ano": c["ano"], "ruina": c["estado"] == "ruin",
                           "estilo": e, "tono": t, "vol": mios, "g": u, "alto": alto})
    return salida


def parcelas(casas):
    """Reparte los edificios en módulos de 16 m: los que caen en el mismo van juntos. Devuelve
    {módulo: [índices]}; el módulo (0, 0) es el del origen del juego."""
    salida = {}
    for i, c in enumerate(casas):
        x0, z0, x1, z1 = c["g"].bounds
        c["entra"] = max(x1 - x0, z1 - z0) <= LADO_MAX and c["estilo"] != NAVE
        if c["entra"]:
            m = (int(((x0 + x1) / 2) // 16), int(((z0 + z1) / 2) // 16))
            salida.setdefault(m, []).append(i)
    return salida
