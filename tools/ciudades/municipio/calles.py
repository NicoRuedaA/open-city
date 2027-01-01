"""Las calles: de los ejes del IGN y los huecos entre parcelas del Catastro salen la calzada, los
carriles y los cruces. El IGN no publica el ancho ni el sentido de circulación, así que:

- El ancho libre se mide hasta las parcelas a cada lado y se reparte en aceras y calzada.
- El sentido se toma del dibujo del eje solo donde está comprobado que coincide: calzadas separadas,
  ramales y glorietas (LEEME.md). Las demás calles son de doble sentido si caben dos coches.
"""
from dataclasses import dataclass, field

import numpy as np
import shapely

import marco

CARRIL = 3.2
APARCA = 2.1
# Ancho libre (m) por debajo del cual la calle es de plataforma única, sin acera ni coches.
ESTRECHA = 5.6
PASO = 6.0
ALCANCE = 32.0

SENTIDO_UNICO = {"dualCarriageway", "freeway", "slipRoad", "roundabout"}


@dataclass
class Calle:
    id: str
    linea: object
    forma: str
    asfalto: bool
    clase: str
    carriles: int  # por sentido
    doble: bool
    urbana: bool = False
    izq: float = 0.0  # del eje al bordillo de la izquierda y de la derecha
    der: float = 0.0
    libre: tuple = (0.0, 0.0)
    coches: bool = False
    velocidad: float = 8.3
    nudos: tuple = ()
    cota: np.ndarray = field(default=None)


def corta(v):
    return str(v).split("/")[-1] if v else ""


def lee(ign, zona):
    """Tramos dentro del término, uno por trozo recto o curvo entre cruces. Los que siguen fuera se cortan
    donde acaba el mapa: el borde de la última tesela."""
    x0, z0, x1, z1 = (np.array(zona.bounds) // 256).astype(int)
    cuadros = np.array([shapely.box(i * 256, j * 256, i * 256 + 256, j * 256 + 256) for i in range(x0, x1 + 1) for j in range(z0, z1 + 1)])
    mapa = shapely.union_all(cuadros[shapely.intersects(zona, cuadros)])
    shapely.prepare(zona)
    shapely.prepare(mapa)
    salida = []
    for i, p, g in ign["roadlink"]:
        if not zona.intersects(g):
            continue
        g = shapely.force_2d(g)
        for k, linea in enumerate(shapely.get_parts(g if mapa.contains(g) else shapely.intersection(g, mapa))):
            linea = shapely.simplify(linea, 0.15)
            if linea.geom_type != "LineString" or linea.length < 0.5:
                continue
            forma = corta(p["formofway_href"])
            unico = forma in SENTIDO_UNICO
            n = int(p["numberoflanes"] or 1)
            asfalto = p["surfacecategory"] == "paved" and forma not in ("tractorRoad", "bicycleRoad")
            c = Calle(f"{i}/{k}", linea, forma, asfalto, corta(p["functionalclass"]), max(1, n if unico else (n + 1) // 2), not unico)
            salida.append(c)
    return salida


def plazas():
    """Las plazas y calles de piedra de la ciudad (`squares`), en el juego."""
    return shapely.union_all([shapely.Polygon(marco.al_juego(np.array(p, float))) for p in marco.PLAZAS]) if marco.PLAZAS else shapely.Polygon()


def privadas(datos):
    """Parcelas que cierran la calle: las urbanas con algo construido o con portal, y las rústicas.
    Las demás (jardines y aparcamientos bajo la avenida) son espacio público."""
    casas, duras = {}, plazas()
    for ref, plantas, g in datos["partes"]:
        if plantas > 0:
            casas[ref] = casas.get(ref, 0.0) + g.area
    con_portal = {p[3] for p in datos["portales"]}
    dentro, fuera = [], []
    for ref, g in datos["parcelas"]:
        rustica = marco.rustica(ref)
        hecho = casas.get(ref, 0.0)
        largo = g.minimum_rotated_rectangle
        lados = shapely.get_coordinates(largo)
        a, b = np.hypot(*(lados[1] - lados[0])), np.hypot(*(lados[2] - lados[1]))
        tira = max(a, b) > 5 * min(a, b) and g.area > 1500
        publica = not rustica and hecho < 0.12 * g.area and (ref not in con_portal or tira or duras.contains(g.representative_point()))
        (fuera if publica else dentro).append((ref, g))
    return dentro, fuera


def mide(calles, solidas):
    """Distancia libre a cada lado del eje, hasta la primera parcela."""
    arbol = shapely.STRtree(solidas)
    rayos, de, lado = [], [], []
    for k, c in enumerate(calles):
        n = max(1, int(c.linea.length // PASO))
        s = (np.arange(n) + 0.5) * c.linea.length / n
        p = shapely.get_coordinates(shapely.line_interpolate_point(c.linea, s))
        a = shapely.get_coordinates(shapely.line_interpolate_point(c.linea, np.maximum(s - 1.5, 0)))
        b = shapely.get_coordinates(shapely.line_interpolate_point(c.linea, np.minimum(s + 1.5, c.linea.length)))
        t = b - a
        t /= np.maximum(np.hypot(t[:, 0], t[:, 1])[:, None], 1e-9)
        # x este, z sur: la derecha de quien avanza es (-dz, dx).
        r = np.c_[-t[:, 1], t[:, 0]]
        for signo in (-1, 1):
            q = p + r * signo * ALCANCE
            rayos.append(np.stack([p, q], 1))
            de.append(np.full(n, k))
            lado.append(np.full(n, signo))
    rayos, de, lado = np.concatenate(rayos), np.concatenate(de), np.concatenate(lado)
    lineas = shapely.linestrings(rayos)
    puntos = shapely.points(rayos[:, 0])
    d = np.full(len(lineas), ALCANCE)
    i, j = arbol.query(lineas, predicate="intersects")
    corte = shapely.distance(puntos[i], shapely.intersection(lineas[i], np.asarray(solidas)[j]))
    np.minimum.at(d, i, corte)
    orden = np.lexsort((d, lado, de))
    de, lado, d = de[orden], lado[orden], d[orden]
    inicio = np.searchsorted(de * 2 + (lado > 0), np.arange(len(calles) * 2))
    fin = np.append(inicio[1:], len(d))
    libre = np.array([d[a + (b - a) * 3 // 10] if b > a else ALCANCE for a, b in zip(inicio, fin)])
    return libre.reshape(-1, 2)


def reparte(c, libre, urbana):
    """Calzada y aceras según el ancho libre (izquierda, derecha)."""
    c.urbana, c.libre = urbana, tuple(libre)
    izq, der = libre
    ancho = izq + der
    n = c.carriles * (2 if c.doble else 1)
    if not c.asfalto:
        c.izq = c.der = min(1.6, max(0.9, ancho / 2))
        return
    if not urbana:
        medio = n * CARRIL / 2 + (0.9 if c.forma in ("freeway", "dualCarriageway") else 0.3)
        if c.forma == "" or (n <= 2 and c.clase == ""):
            medio = min(medio, max(1.7, ancho / 2 + 0.2))
        c.izq = c.der = medio
        c.coches = medio >= 2.4 or not c.doble
        c.velocidad = {"freeway": 25.0, "dualCarriageway": 20.0}.get(c.forma, 13.9 if c.clase else 9.0)
        return
    if ancho < ESTRECHA and c.doble:
        # Plataforma única: de fachada a fachada.
        c.izq, c.der, c.coches, c.velocidad = max(izq, 0.8), max(der, 0.8), False, 5.0
        return
    acera = float(np.interp(ancho, [5.6, 7.0, 10.0, 14.0, 20.0, 30.0], [0.8, 1.2, 1.7, 2.4, 3.2, 4.5]))
    if c.forma in ("freeway", "slipRoad"):
        acera = 0.0
    tope = n * CARRIL + (0.6 if not c.doble else 0.0)
    if c.forma == "singleCarriageway" or c.forma == "":
        tope += 2 * APARCA
    elif c.forma == "dualCarriageway":
        tope += APARCA
    if c.doble:
        # Centrada en el hueco: el eje no siempre va por medio.
        c.izq = min(max(izq - acera, 1.2), tope / 2 + 1.0)
        c.der = min(max(der - acera, 1.2), tope / 2 + 1.0)
        sobra = c.izq + c.der - tope
        if sobra > 0:
            c.izq, c.der = c.izq - sobra / 2, c.der - sobra / 2
    else:
        medio = n * CARRIL / 2
        c.izq = min(medio + 0.4, max(izq - 0.3, 1.5))
        c.der = min(tope - medio, max(der - acera, 1.5))
    c.coches = c.izq + c.der >= (4.8 if c.doble else 2.8)
    c.velocidad = {"freeway": 22.0, "dualCarriageway": 13.9, "slipRoad": 11.0, "roundabout": 7.0}.get(c.forma, 11.0 if c.clase or c.carriles > 1 else 8.3)


def nudos(calles, tol=0.6):
    """Une los extremos que coinciden. Devuelve la posición de cada nudo."""
    fin = np.array([[c.linea.coords[0], c.linea.coords[-1]] for c in calles]).reshape(-1, 2)
    rejilla, sitio, quien = {}, [], np.zeros(len(fin), int)
    for i, p in enumerate(fin):
        k = tuple(np.floor(p / tol).astype(int))
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                j = rejilla.get((k[0] + dx, k[1] + dz))
                if j is not None and np.hypot(*(sitio[j] - p)) < tol:
                    quien[i] = j
                    break
            else:
                continue
            break
        else:
            quien[i] = rejilla[k] = len(sitio)
            sitio.append(p)
    for i, c in enumerate(calles):
        c.nudos = (int(quien[2 * i]), int(quien[2 * i + 1]))
    return np.array(sitio)


def empalma(l):
    """Lleva la punta que toca la plaza a donde sigue la calle dibujada a mano."""
    for de, a in marco.EMPALMES:
        for punta in (0.0, l.length):
            p = np.array(l.interpolate(punta).coords[0])
            if np.hypot(*(p - de)) > 1.5:
                continue
            largo = min(marco.EMPALME, l.length)
            d = np.linspace(0, largo, 9)
            v = np.array([l.interpolate(abs(punta - s)).coords[0] for s in d])
            u = 1 - d / largo
            v += (np.array(a) - p) * (u * u * (3 - 2 * u))[:, None]
            resto = shapely.get_coordinates(shapely.ops.substring(l, *((largo, l.length) if punta == 0 else (l.length - largo, 0))))
            v = np.concatenate([v, resto[1:]]) if l.length - largo > 0.5 else v
            l = shapely.LineString(v if punta == 0 else v[::-1])
    return l


def quita_plaza(calles):
    """Corta lo que entra en la plaza dibujada a mano, si la hay."""
    if marco.PLAZA is None:
        return calles
    caja = shapely.box(*marco.PLAZA).buffer(0.0)
    fuera = []
    for c in calles:
        if not c.linea.intersects(caja):
            fuera.append(c)
            continue
        for k, t in enumerate(shapely.get_parts(c.linea.difference(caja))):
            if t.geom_type == "LineString" and t.length > 1:
                t = empalma(t)
                fuera.append(Calle(f"{c.id}.{k}", t, c.forma, c.asfalto, c.clase, c.carriles, c.doble))
    return fuera


def todas(datos, zona, puentes=None):
    ign = datos["ign"]
    calles = quita_plaza(lee(ign, zona))
    dentro, publicas = privadas(datos)
    urbanas = [g for r, g in dentro if not marco.rustica(r)]
    # Es calle de pueblo o ciudad si tiene parcelas urbanas cerca a los dos lados o casas a uno.
    arbol = shapely.STRtree(urbanas)
    lineas = np.array([c.linea for c in calles])
    medio = shapely.line_interpolate_point(lineas, 0.5, normalized=True)
    cerca = np.zeros(len(calles))
    i, j = arbol.query(lineas, predicate="dwithin", distance=18.0)
    toca = shapely.length(shapely.intersection(lineas[i], shapely.buffer(np.array(urbanas)[j], 18.0, quad_segs=2)))
    np.add.at(cerca, i, toca)
    largo = shapely.length(lineas)
    urbana = cerca > 0.55 * largo
    libre = mide(calles, [g for _, g in dentro])
    for c, l, u in zip(calles, libre, urbana):
        reparte(c, l, bool(u) and c.forma != "freeway")
    duras = plazas()
    for c, m in zip(calles, medio):
        if c.urbana and duras.contains(m):
            c.coches, c.velocidad = False, 5.0
    if puentes:
        # Lo que pasa por un tablero o por un túnel es otro tramo.
        calles = puentes(calles)
        medio = shapely.line_interpolate_point(np.array([c.linea for c in calles]), 0.5, normalized=True)
    sitios = nudos(calles)
    return calles, sitios, dentro, publicas, medio
