"""De los edificios del Catastro a los volúmenes del juego: huellas limpias, plantas, estilo de fachada
y reparto en parcelas (una por módulo de 16 m, que es como las identifica el juego)."""
import zlib

import numpy as np
import shapely
from scipy import ndimage
from scipy.spatial import cKDTree
from shapely.geometry import Polygon

import marco

# Lado máximo (m) de un edificio en el que se entra. Los mayores son naves, hospitales y centros
# comerciales: se ven y se chocan, pero no se genera su interior.
LADO_MAX = 60.0
PALMA, BALCONES, MODERNA, NAVE, DE_PUEBLO = range(5)
SILLAR, CREMA, OCRE, ROSA, BLANCO, MAMPOSTERIA, MAMPOSTERIA_GRIS = range(7)
TONOS = {"sillar": SILLAR, "crema": CREMA, "ocre": OCRE, "rosa": ROSA, "blanco": BLANCO, "mamposteria": MAMPOSTERIA, "mamposteria_gris": MAMPOSTERIA_GRIS}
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


def de_pueblo(ref, nueva):
    muros = marco.MUROS["new" if nueva else "old"]
    return DE_PUEBLO, TONOS[muros[int(azar(ref, 2) * len(muros))]]


def estilo(ref, uso, ano, plantas, casco, comercial=False, planta=0.0):
    r = azar(ref, 1)
    if uso in ("industrial", "agriculture"):
        # En un pueblo, un almacén pequeño y las casas de una finca son de piedra, como las demás; lo otro, naves.
        if marco.PUEBLO and (1 < plantas <= 3 or plantas == 1 and planta < (350 if ano < 1975 else 160)):
            return de_pueblo(ref, False)
        return NAVE, (BLANCO, CREMA, OCRE)[int(r * 3)]
    # Tiendas de pueblo: las que constan, la mitad de las de `shopping` y alguna suelta en el casco.
    tienda = uso in ("retail", "office") or azar(ref, 3) < (0.5 if comercial else 0.06 if casco else 0.0)
    if marco.PUEBLO and plantas <= 3 and not tienda:
        return de_pueblo(ref, not casco and ano >= 1960)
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
    caja = shapely.box(*marco.PLAZA) if marco.PLAZA else shapely.Polygon()
    # Los que tienen modelo propio cuentan en todo (su suelo, sus vecinos, las tapias), pero no se levantan.
    aparte = set(marco.DATOS.get("own_models", ()))
    tiendas = shapely.union_all([shapely.Point(marco.al_juego(np.array([[e, n]], float))[0]).buffer(r) for e, n, r in marco.TIENDAS])
    trozos = {}
    for ref, plantas, g in datos["partes"]:
        trozos.setdefault(ref, []).append((plantas, g))
    salida = []
    for ref, c in datos["casas"].items():
        if not zona.intersects(c["g"]):
            continue
        # Con modelo propio, el contorno entero: a los cuerpos les puede faltar algo, como una torre.
        partes = trozos.get(ref) if ref not in aparte else None
        partes = partes or [(1, c["g"])]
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
            e, t = estilo(ref, c["uso"], c["ano"], alto, casco.intersects(u.centroid), tiendas.intersects(u.centroid), u.area)
            if ref in marco.VISTAS:
                e, t = DE_PUEBLO, TONOS[marco.VISTAS[ref]]
            salida.append({"ref": ref if k == 0 else f"{ref}.{k}", "uso": USOS.get(c["uso"], 0), "ano": c["ano"], "ruina": c["estado"] == "ruin",
                           "estilo": e, "tono": t, "vol": mios, "g": u, "alto": alto, "aparte": ref in aparte})
    return salida


def parcelas(casas):
    """Reparte los edificios en módulos de 16 m, que es con lo que el juego los distingue; los que caen en el
    mismo los numera al leerlos. Devuelve {módulo: [índices]}; el módulo (0, 0) es el del origen del juego."""
    salida = {}
    for i, c in enumerate(casas):
        x0, z0, x1, z1 = c["g"].bounds
        c["entra"] = max(x1 - x0, z1 - z0) <= LADO_MAX and c["estilo"] != NAVE
        if c["entra"]:
            m = (int(((x0 + x1) / 2) // 16), int(((z0 + z1) / 2) // 16))
            salida.setdefault(m, []).append(i)
    return salida



# Lo que una calle puede quedar por debajo de otra (m) para que una casa que da a las dos tenga la puerta en ella.
MAS_BAJA = 0.8
# Con más que esto entre sus dos calles (m), la puerta va en la que diga su cubierta. Y en una ciudad, una pared deja de ser
# fachada si el piso le queda más arriba que esto.
UNA_PLANTA = 3.0
# Hasta qué hueco entre el eje y las parcelas se toma por acera de esa calle (m); si es más, es una plaza o un descampado.
ACERA_MAX = 16.0


def puertas(casas, calles, urbano, alto, cubierta):
    """Por dónde se entra a cada casa y qué paredes dan a la calle. Le pone `frentes`: [(pared, eje de su calle)], y
    `puerta`: (centro de su pared más larga a la calle, hacia fuera, el punto del eje que le queda enfrente) o None. Si da
    a dos calles a distinta altura, la puerta va en la de arriba, que es lo que se hace en los pueblos en cuesta. Con más
    de una planta entre las dos, en la que case con la cubierta medida (`desde_abajo`); si es la de abajo, no se entra en
    ella, porque la ladera le queda dentro. `alto(puntos)`, el relieve; `cubierta(casa, puntos)`, la cota de cubierta."""
    a, b, dueno = [], [], []
    for i, c in enumerate(casas):
        c["puerta"], c["frentes"], c["abajo"] = None, [], False
        for _, v in c["vol"]:
            a.append(v)
            b.append(np.roll(v, -1, 0))
            dueno.append(np.full(len(v), i))
    calles = [c for c in calles if c.asfalto and not c.alto and not c.tunel]
    if not a or not calles:
        return
    a, b, dueno = np.concatenate(a), np.concatenate(b), np.concatenate(dueno)
    largo = np.hypot(*(b - a).T)
    bien = largo > 2.0
    a, b, dueno, largo = a[bien], b[bien], dueno[bien], largo[bien]
    d = (b - a) / largo[:, None]
    # Antihorario en (x, z): fuera queda a la derecha.
    medio, fuera = (a + b) / 2, np.c_[d[:, 1], -d[:, 0]]
    if not urbano.is_empty:
        shapely.prepare(urbano)
        libre = ~shapely.contains_xy(urbano, *(medio + fuera * 3.0).T)
        a, b, dueno, largo, medio, fuera = (v[libre] for v in (a, b, dueno, largo, medio, fuera))
    if not len(a):
        return
    lineas = np.array([c.linea for c in calles])
    # Con más de 5 m de antepatio, la casa va con su terreno y no con la calle.
    hueco = np.array([c.libre for c in calles], float)
    llega = np.maximum(np.where(hueco < ACERA_MAX, hueco, 0.0), [[max(c.izq, c.der)] for c in calles]) + 5.0
    pts = shapely.points(medio)
    k, cual = shapely.STRtree(lineas).query(pts, predicate="dwithin", distance=float(llega.max()))
    lejos = shapely.distance(pts[k], lineas[cual])
    bien = lejos <= llega[cual].max(1)
    k, cual, lejos = k[bien], cual[bien], lejos[bien]
    s = shapely.line_locate_point(lineas[cual], pts[k])
    eje, antes, luego = (shapely.get_coordinates(shapely.line_interpolate_point(lineas[cual], np.clip(s + v, 0, shapely.length(lineas[cual])))) for v in (0, -1, 1))
    t, v = luego - antes, medio[k] - eje
    lado = (v[:, 1] * t[:, 0] - v[:, 0] * t[:, 1] > 0).astype(int)
    mira = -(v * fuera[k]).sum(1) > 0.7 * np.hypot(*v.T)
    # De las calles que tiene delante, la más cercana.
    bien = np.nonzero((lejos <= llega[cual, lado]) & mira)[0]
    bien = bien[np.lexsort((lejos[bien], k[bien]))]
    bien = bien[np.unique(k[bien], return_index=True)[1]]
    k, cual, eje = k[bien], cual[bien], eje[bien]
    if not len(k):
        return
    for m, e, i in zip(shapely.linestrings(np.stack([a[k], b[k]], 1)), lineas[cual], dueno[k]):
        casas[i]["frentes"].append((m, e))
    suelo, de, larga = alto(eje), dueno[k], largo[k] > 3.0
    arriba, abajo = np.full(len(casas), -np.inf), np.full(len(casas), np.inf)
    np.maximum.at(arriba, de[larga], suelo[larga])
    np.minimum.at(abajo, de[larga], suelo[larga])
    for i in np.nonzero(arriba - abajo > UNA_PLANTA)[0]:
        if desde_abajo(casas[i], abajo[i], arriba[i], cubierta):
            casas[i]["abajo"], casas[i]["entra"] = True, False
    por_abajo = np.array([c["abajo"] for c in casas])[de]
    vale = np.where(por_abajo, suelo < abajo[de] + MAS_BAJA, suelo > arriba[de] - MAS_BAJA)
    k, eje = k[vale], eje[vale]
    for j in np.argsort(largo[k], kind="stable"):
        casas[dueno[k[j]]]["puerta"] = (medio[k[j]], fuera[k[j]], eje[j])


def desde_abajo(c, abajo, arriba, cubierta):
    """¿Están contadas las plantas de una casa desde su calle de abajo? El Catastro no lo dice; la cubierta que midió el
    IGN, sí: la que sale desde una de las dos calles le queda más cerca."""
    baja, otra = metros_de_planta(c)
    pies, peso = [], []
    for n, a in c["vol"]:
        p = Polygon(a)
        x0, z0, x1, z1 = p.bounds
        gx, gz = np.meshgrid(np.arange(x0 + 1, x1, 2.0), np.arange(z0 + 1, z1, 2.0))
        m = shapely.contains_xy(p, gx, gz)
        y = cubierta(c, np.c_[gx[m], gz[m]])
        if p.area > 60 and len(y) and np.isfinite(y).mean() > 0.5:
            pies.append(float(np.nanmedian(y)) - baja - otra * (n - 1))
            peso.append(p.area)
    if not pies:
        return False
    orden = np.argsort(pies)
    pie = np.array(pies)[orden][np.searchsorted(np.cumsum(np.array(peso)[orden]), sum(peso) / 2)]
    return abs(pie - abajo) < abs(pie - arriba)


def metros_de_planta(c):
    """Alto de la planta baja y de las demás, como en `floor_heights` de city_procgen."""
    publico, viejo = c["uso"] == USOS["publicServices"], 0 < c["ano"] < 1940
    baja = 4.0 if publico or viejo or c["uso"] in (USOS["retail"], USOS["industrial"]) else 3.3
    return baja, 4.5 if publico else 3.4 if viejo else 3.1


def fallo_del_laser(casas, alto, cerca=60.0, minimo=5.0):
    """`(x, z) -> metros` que la capa de alturas del IGN da de más en un barrio. Alrededor de es Tres Creus, en Montuïri, todas
    las casas salen de 9 a 12 m más altas de lo que son, aunque el suelo está bien. Se nota en que les pasa a todas a la vez:
    con una sola, es que consta mal en el Catastro."""
    puntos, sobra = [], []
    for c in casas:
        baja, otra = metros_de_planta(c)
        n, p = max(((n, Polygon(a)) for n, a in c["vol"]), key=lambda v: v[1].area)
        if 40 < p.area < 400:
            q = p.representative_point()
            puntos.append((q.x, q.y))
            sobra.append(baja + otra * (n - 1))
    if not puntos:
        return lambda x, z: 0.0
    h = alto(np.array(puntos))
    hay = h > 0
    arbol, sobra = cKDTree(np.array(puntos)[hay]), (h - np.array(sobra))[hay]

    def de_mas(x, z):
        vecinas = sobra[arbol.query_ball_point((x, z), cerca)]
        m = float(np.median(vecinas)) if len(vecinas) >= 6 else 0.0
        return m if m >= minimo else 0.0

    return de_mas


def a_su_alto(casas, alto, de_mas):
    """Los edificios en los que no se entra y que miden bastante más de lo que dicen sus plantas (la Catedral
    consta con una y tiene 31 m) toman la altura que midió el IGN, por cuerpos: nave, torre, pabellón…
    `alto(puntos)` da los metros sobre el suelo, o 0 donde no hay dato; `de_mas`, `fallo_del_laser`. Devuelve cuántos cambian."""
    paso, cambian = 2.0, 0
    for c in casas:
        if c["entra"]:
            continue
        baja, otra = metros_de_planta(c)
        nuevo, tocado = [], False
        for n, a in c["vol"]:
            p = Polygon(a)
            x0, z0, x1, z1 = p.bounds
            if p.area < 150:
                nuevo.append((n, a))
                continue
            x, z = np.arange(x0 + paso / 2, x1 + paso, paso), np.arange(z0 + paso / 2, z1 + paso, paso)
            gx, gz = np.meshgrid(x, z)
            dentro = shapely.contains_xy(p, gx, gz)
            h = alto(np.c_[gx.ravel(), gz.ravel()]).reshape(gx.shape)
            h = np.maximum(h - de_mas(p.centroid.x, p.centroid.y), 0)
            hay = dentro & (h > 0)
            if hay.sum() < 0.35 * dentro.sum() or np.median(h[hay]) < baja + otra * (n - 1) + 5.0:
                nuevo.append((n, a))
                continue
            # Los huecos del vuelo, con lo que tengan más cerca.
            h = h[tuple(ndimage.distance_transform_edt(~hay, return_distances=False, return_indices=True))]
            h = ndimage.median_filter(h, 5, mode="nearest")
            plantas = lambda m: int(np.clip(1 + round((m - baja) / otra), 1, 28))  # noqa: E731
            suelo = float(np.percentile(h[dentro], 15))
            partes = [(plantas(suelo), p)]
            for corte in np.arange(suelo + 6.0, h[dentro].max() + 0.1, 6.0):
                # Cuerpos de más de 6 m de ancho que sobresalen del anterior.
                m = ndimage.binary_opening(np.pad(h >= corte - 1.5, 1), np.ones((3, 3)))[1:-1, 1:-1] & dentro
                if m.sum() * paso**2 < 36:
                    break
                q = shapely.union_all(shapely.box(gx[m] - paso / 2, gz[m] - paso / 2, gx[m] + paso / 2, gz[m] + paso / 2))
                q = shapely.simplify(q, 2.2).buffer(0)
                partes.append((plantas(float(np.median(h[m & (h < corte + 4.5)])) if (m & (h < corte + 4.5)).any() else corte), shapely.intersection(q, p)))
            v = [(k, b) for k, b, _ in volumenes([(k, t) for k, g in partes for t in shapely.get_parts(solo(g))])]
            nuevo += v or [(n, a)]
            tocado |= bool(v)
        if tocado:
            c["vol"], c["alto"] = nuevo, max(n for n, _ in nuevo)
            cambian += 1
    return cambian
