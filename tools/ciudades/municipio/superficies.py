"""De qué es el suelo en cada sitio: calzada, acera, patio, jardín, campo, bosque, playa... y lo que
va pintado encima. Las medidas de la pintura son las de la Norma 8.2-IC (marcas viales)."""
import mapbox_earcut
import numpy as np
import shapely
from shapely.geometry import Polygon

import calles as vias
import marco

TESELA = 256.0
(CALZADA, ACERA, LOSAS, BORDILLO, PATIO, JARDIN, EXPLANADA, GRAVA, LABRADO, PASTO, MATORRAL, BOSQUE, ARENA, ROCA, PISTA, VIA, PINTURA, AMARILLA, PISCINA, AGUA, RASTROJO, TIERRA_CLARA) = range(22)
# Las que van a la altura de la acera.
ALTAS = (ACERA, LOSAS, BORDILLO, PATIO, JARDIN, EXPLANADA)
ALTO_ACERA = 0.15

# Clases de la cobertura del suelo (SIOSE Alta Resolución, código CODIIGE) fuera de lo urbano.
COBERTURA = {
    114: JARDIN, 121: PATIO, 130: EXPLANADA, 140: PATIO, 150: PATIO, 161: GRAVA, 162: GRAVA, 163: EXPLANADA, 164: PASTO, 171: EXPLANADA, 172: GRAVA,
    210: LABRADO, 220: EXPLANADA, 231: LABRADO, 232: LABRADO, 233: LABRADO, 234: PASTO, 235: PASTO, 236: PASTO, 240: PASTO, 250: LABRADO, 260: PASTO,
    311: BOSQUE, 312: BOSQUE, 313: BOSQUE, 320: PASTO, 330: MATORRAL, 340: MATORRAL, 351: ARENA, 352: ROCA, 353: PASTO, 354: GRAVA,
    411: PASTO, 412: PASTO, 413: PASTO, 421: PASTO, 422: ROCA, 423: ROCA, 511: PASTO, 512: PISCINA, 513: PISCINA, 514: PISCINA, 515: AGUA, 516: AGUA,
}
# Y desde aquí, el suelo que se ha medido en la foto (campos.py).
MEDIDO = 1000
COBERTURA |= {MEDIDO + k: k for k in (LABRADO, RASTROJO, TIERRA_CLARA, PASTO)}


def solo(g):
    """Solo las superficies, válidas y sin restos."""
    if g is None or g.is_empty:
        return shapely.MultiPolygon()
    g = g if g.is_valid else shapely.make_valid(g)
    return shapely.MultiPolygon([p for p in shapely.get_parts(shapely.get_parts(g)) if p.geom_type == "Polygon" and p.area > 0.02])


def menos(a, b):
    return a if a.is_empty or b.is_empty else solo(shapely.difference(a, b, grid_size=0.005))


def junto(a, b):
    return solo(shapely.intersection(a, b, grid_size=0.005))


def une(lista):
    lista = [g for g in lista if g is not None and not g.is_empty]
    return solo(shapely.union_all(lista, grid_size=0.005)) if lista else shapely.MultiPolygon()


def cinta(c, mas=0.0):
    """La calzada de un tramo: del eje, `izq` a un lado y `der` al otro."""
    l = c.linea
    if abs(c.izq - c.der) < 0.05:
        return l.buffer(c.izq + mas, cap_style="round", quad_segs=4)
    # Con medidas distintas a cada lado: el eje se corre al medio.
    medio, corre = (c.izq + c.der) / 2, (c.der - c.izq) / 2
    d = l.offset_curve(corre, join_style="mitre", mitre_limit=2)  # con z al sur, la derecha es el lado positivo
    d = d if d.geom_type == "LineString" and d.length > 0.6 * l.length else l
    return d.buffer(medio + mas, cap_style="round", quad_segs=4)


def trocea(g, nivel=5, caja=None):
    """Parte una superficie enorme en trozos manejables."""
    if g.is_empty:
        return {}
    if caja is None:
        x0, z0, x1, z1 = g.bounds
        lado = TESELA * 2**nivel
        i0, j0 = int(np.floor(x0 / lado)), int(np.floor(z0 / lado))
        cajas = [(i * lado, j * lado, (i + 1) * lado, (j + 1) * lado) for i in range(i0, int(np.floor(x1 / lado)) + 1) for j in range(j0, int(np.floor(z1 / lado)) + 1)]
        return {k: v for c in cajas for k, v in trocea(g, nivel, c).items()}
    p = solo(shapely.intersection(g, shapely.box(*caja), grid_size=0.005))
    if p.is_empty:
        return {}
    if nivel == 0:
        return {(int(round(caja[0] / TESELA)), int(round(caja[1] / TESELA))): p}
    x0, z0, x1, z1 = caja
    xm, zm = (x0 + x1) / 2, (z0 + z1) / 2
    return {k: v for c in ((x0, z0, xm, zm), (xm, z0, x1, zm), (x0, zm, xm, z1), (xm, zm, x1, z1)) for k, v in trocea(p, nivel - 1, c).items()}


def globales(calles, dentro, casas, tableros=None):
    """Calzada de todo el término, espacio privado y paseos alrededor de cada manzana."""
    calles = [c for c in calles if not c.alto and not c.tunel]
    con = [c for c in calles if c.asfalto and (c.coches or not c.urbana)]
    calzada = shapely.union_all([cinta(c) for c in con])
    angostas = [c for c in calles if c.asfalto and c.urbana and not c.coches]
    if marco.PUEBLO:
        # En un pueblo, la calle estrecha también es de asfalto, con un hilo de acera; de piedra, solo las plazas.
        calzada = shapely.union(calzada, shapely.union_all([cinta(c, -min(0.9, max(0.0, (c.izq + c.der) / 2 - 1.3))) for c in angostas]))
        angostas = []
    # Una plaza de piedra no la pisa la calle de al lado, aunque el hueco entre casas dé para más.
    calzada = calzada.difference(vias.plazas())
    # Esquinas redondeadas: radio de 4 m en los cruces.
    calzada = calzada.buffer(4.0, quad_segs=4).buffer(-4.0, quad_segs=4)
    if tableros is not None:
        # Bajo un puente solo está la calle de abajo.
        calzada = calzada.difference(tableros)
    casa = shapely.union_all([c["g"] for c in casas])
    calzada = solo(calzada.difference(casa.buffer(0.9, join_style="mitre", mitre_limit=2)))
    calzada = shapely.simplify(calzada, 0.08)
    calzada = solo(calzada.difference(shapely.box(*marco.PLAZA)) if marco.PLAZA else calzada)
    estrechas = shapely.union_all([cinta(c, 1.0) for c in angostas])
    caminos = shapely.union_all([cinta(c) for c in calles if not c.asfalto])
    urbano = shapely.union_all([g for r, g in dentro if not marco.rustica(r)])
    # Lo que rodean las parcelas urbanas también es ciudad, aunque no sea parcela.
    ciudad = urbano.buffer(45, quad_segs=2).buffer(-42, quad_segs=2)
    return {"calzada": calzada, "estrechas": solo(shapely.union(estrechas, vias.plazas())), "caminos": solo(caminos), "urbano": solo(urbano), "ciudad": solo(ciudad), "casa": solo(casa)}


# A qué distancia de una tapia pasa un peatón (m).
JUNTO_A_TAPIA = 0.35


def paseos(g):
    """Vueltas a la manzana para los peatones: el borde de cada manzana, por aceras y calles peatonales."""
    ciudad = shapely.get_parts(g["ciudad"])
    # Corta también por calles peatonales estrechas dejando margen respecto a las fachadas y las tapias, para que los
    # cascos antiguos sin tráfico rodado tengan paseos alrededor de sus manzanas.
    vias_corte = g["calzada"]
    estr = g.get("estrechas")
    if estr is not None and not estr.is_empty:
        cortes_estr = menos(menos(estr, g["casa"].buffer(0.9, join_style="mitre", mitre_limit=2)), g["urbano"].buffer(0.9, join_style="mitre", mitre_limit=2))
        if not cortes_estr.is_empty:
            vias_corte = solo(shapely.union(vias_corte, cortes_estr))
    piezas = np.array(shapely.get_parts(vias_corte))
    arbol = shapely.STRtree(piezas)
    salida = []
    for trozo in ciudad:
        cerca = piezas[arbol.query(trozo, predicate="intersects")]
        if not len(cerca):
            continue
        for m in shapely.get_parts(solo(trozo.buffer(6).difference(shapely.union_all(cerca)))):
            if not 200 < m.area < 60000:
                continue
            salida.append(m)
    # La vuelta va lo más separada del bordillo que dejen las casas. Donde una parcela con tapia se acerca más, la rodea
    # por fuera, sin salirse de la acera.
    lista, fincas = (np.array(shapely.get_parts(g[c])) for c in ("casa", "urbano"))
    casa, finca = shapely.STRtree(lista), shapely.STRtree(fincas)
    libres = []
    for m in salida:
        k = casa.query(m, predicate="intersects")
        dentro = shapely.union_all(lista[k]) if len(k) else shapely.Polygon()
        cerrado = shapely.union_all([dentro, *fincas[finca.query(m, predicate="intersects")]]).intersection(m).buffer(JUNTO_A_TAPIA, quad_segs=2)
        acera = m.buffer(-0.25, quad_segs=2)
        for hacia in (1.6, 1.1, 0.7, 0.45, 0.25):
            libre = m.buffer(-hacia, quad_segs=2).union(cerrado).intersection(acera)
            anillos = [shapely.simplify(r.exterior, 0.15) for r in shapely.get_parts(libre) if r.geom_type == "Polygon" and r.area > 140]
            bien = [a for a in anillos if 45 < a.length < 900 and shapely.length(shapely.intersection(a, dentro)) < 0.008 * a.length]
            if bien:
                libres += bien
                break
    return libres


def tira(a, b, ancho):
    """Rectángulo de `a` a `b`."""
    d = b - a
    n = np.array([-d[1], d[0]]) / max(np.hypot(*d), 1e-9) * ancho / 2
    return Polygon([a - n, b - n, b + n, a + n])


def discontinua(l, trazo, hueco, ancho, desde=0.0, hasta=None):
    hasta = l.length if hasta is None else hasta
    s, salida = desde, []
    while s + trazo * 0.6 < hasta:
        t = shapely.ops.substring(l, s, min(s + trazo, hasta))
        if t.length > 0.5:
            salida.append(t.buffer(ancho / 2, cap_style="flat", join_style="mitre"))
        s += trazo + hueco
    return salida


def lateral(l, d):
    """Paralela al eje, `d` metros a la derecha de la marcha."""
    if abs(d) < 0.02:
        return l
    p = l.offset_curve(d, join_style="mitre", mitre_limit=2)
    return p if p.geom_type == "LineString" and p.length > 1 else None


def marcas(calles, sitios):
    """Pintura de cada tramo. Deja en cada calle dónde para el coche en cada punta (`para`) y qué
    puntas llevan paso de peatones."""
    grado = np.zeros(len(sitios), int)
    ancho = np.zeros(len(sitios))
    for c in calles:
        for n in c.nudos:
            if c.asfalto:
                grado[n] += 1
                ancho[n] = max(ancho[n], c.izq, c.der)
    todas, puestos = [], {}

    def cabe(p, franja):
        """Un paso encima de otro no se pinta, tampoco si solo se cruzan por una punta, en dos calles que se juntan de lado."""
        k = (int(p[0] // 16), int(p[1] // 16))
        cerca = [v for i in (-1, 0, 1) for j in (-1, 0, 1) for v in puestos.get((k[0] + i, k[1] + j), ())]
        if any(np.hypot(*(q - p)) < 6.5 or f.intersects(franja) for q, f in cerca):
            return False
        puestos.setdefault(k, []).append((p, franja))
        return True

    for c in calles:
        c.para, c.pasos = [0.0, 0.0], [False, False]
        # La de un puente va en su tablero, y la de un túnel la pinta el juego.
        c.pintura = blanca = []
        if not c.alto and not c.tunel:
            todas.append(blanca)
        if not c.asfalto or not c.coches:
            continue
        l, total = c.linea, c.linea.length
        corre = (c.der - c.izq) / 2
        eje = lateral(l, corre) or l
        for k, n in enumerate(c.nudos):
            if grado[n] < 3:
                continue
            base = ancho[n] + (1.2 if c.urbana else 0.6)
            lleva = c.urbana and c.forma not in ("slipRoad", "roundabout", "freeway") and total > 2 * base + 14
            if lleva:
                s = base + 2.0 if k == 0 else total - base - 2.0
                p, q = (np.array(l.interpolate(v).coords[0]) for v in (max(s - 2, 0), min(s + 2, total)))
                lleva = cabe((p + q) / 2, shapely.LineString([p, q]).buffer(min(c.izq, c.der), cap_style="flat"))
            c.pasos[k] = lleva
            c.para[k] = min(base + (5.4 if lleva else 0.4), total * 0.42)
            if lleva:
                # Bandas de 0,50 m cada 0,50 m, de 4 m de largo (M-4.3).
                s = base + 2.0 if k == 0 else total - base - 2.0
                p = np.array(l.interpolate(s).coords[0])
                q = np.array(l.interpolate(min(s + 0.5, total)).coords[0]) - np.array(l.interpolate(max(s - 0.5, 0)).coords[0])
                t = q / max(np.hypot(*q), 1e-9)
                r = np.array([-t[1], t[0]])
                for u in np.arange(-c.izq + 0.55, c.der - 0.4, 1.0):
                    m = p + r * u
                    blanca.append(tira(m - t * 2.0, m + t * 2.0, 0.5))
                # Línea de detención de 0,40 m (M-4.1), solo en los carriles que llegan.
                s = base + 5.0 if k == 0 else total - base - 5.0
                p = np.array(l.interpolate(s).coords[0])
                a, b = (-c.izq + 0.3, corre - 0.1) if k == 0 else (corre + 0.1, c.der - 0.3)
                if not c.doble:
                    a, b = -c.izq + 0.3, c.der - 0.3
                if (c.doble or k == 1) and b - a > 1:
                    blanca.append(tira(p + r * a, p + r * b, 0.4))
        d0, d1 = c.para[0], total - c.para[1]
        if d1 - d0 < 6 or c.forma == "roundabout":
            continue
        libre = c.izq + c.der
        if c.doble:
            if libre >= 5.5 and (c.clase or c.carriles > 1 or not c.urbana or libre > 9):
                # Eje: trazo de 2 m y hueco de 5,5 m (M-1.3); en carretera, 3,5 y 9 m (M-1.2).
                blanca += discontinua(eje, 2.0, 5.5, 0.10, d0, d1) if c.urbana else discontinua(eje, 3.5, 9.0, 0.10, d0, d1)
            for k in range(1, c.carriles):
                for lado in (-1, 1):
                    p = lateral(eje, lado * k * vias.CARRIL)
                    if p is not None:
                        blanca += discontinua(p, 2.0, 5.5, 0.10, d0, min(d1, p.length))
        else:
            for k in range(1, c.carriles):
                p = lateral(l, (k - c.carriles / 2) * vias.CARRIL)
                if p is not None:
                    blanca += discontinua(p, 3.5, 9.0, 0.10, d0, min(d1, p.length))
        if not c.urbana and (c.clase or not c.doble):
            # Borde de calzada continuo de 0,15 m (M-2.6).
            for lado in (-c.izq + 0.35, c.der - 0.35):
                p = lateral(l, lado)
                if p is not None and p.length > d0 + c.para[1] + 2:
                    blanca.append(shapely.ops.substring(p, d0, p.length - c.para[1]).buffer(0.075, cap_style="flat", join_style="mitre"))
        elif c.urbana and libre >= 9.5 and c.forma == "singleCarriageway":
            # Aparcamiento en línea (M-7.3).
            for lado in (-c.izq + vias.APARCA, c.der - vias.APARCA):
                p = lateral(l, lado)
                if p is not None:
                    blanca += discontinua(p, 1.0, 1.0, 0.10, d0 + 1, min(d1, p.length) - 1)
    return [p for l in todas for p in l if p.is_valid and not p.is_empty]


def triangula(g, x0, z0):
    """Triángulos de una superficie, relativos a la esquina de la tesela y en unidades de 5 mm."""
    puntos, orden, n = [], [], 0
    for p in shapely.get_parts(g):
        if p.geom_type != "Polygon" or p.area < 0.02:
            continue
        anillos = [np.asarray(r.coords)[:-1] for r in (p.exterior, *p.interiors)]
        v = np.concatenate(anillos)
        t = mapbox_earcut.triangulate_float64(v, np.cumsum([len(a) for a in anillos]).astype(np.uint32)).reshape(-1, 3)
        if not len(t):
            continue
        e = np.round((v - (x0, z0)) * 200).astype(np.int64)
        a, b, c = e[t[:, 0]], e[t[:, 1]], e[t[:, 2]]
        s = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
        t = np.where((s > 0)[:, None], t[:, [0, 2, 1]], t)[s != 0]  # mirando hacia arriba con z al sur
        puntos.append(np.clip(e, 0, 65535).astype(np.uint16))
        orden.append(t.astype(np.uint32) + n)
        n += len(v)
    if not puntos:
        return None
    return np.concatenate(puntos), np.concatenate(orden).ravel()


def cantos(alto, x0, z0):
    """Bordes de lo que va a la altura de la acera, menos los del borde de la tesela: ahí hay escalón."""
    salida = []
    for p in shapely.get_parts(alto):
        for r in (p.exterior, *p.interiors):
            v = np.asarray(r.coords)
            # Dentro queda a la izquierda visto con z al sur: se guarda siempre igual.
            if r is p.exterior:
                v = v if r.is_ccw else v[::-1]
            else:
                v = v[::-1] if r.is_ccw else v
            a, b = v[:-1] - (x0, z0), v[1:] - (x0, z0)
            borde = np.zeros(len(a), bool)
            for eje in (0, 1):
                for v0 in (0.0, TESELA):
                    borde |= (np.abs(a[:, eje] - v0) < 0.02) & (np.abs(b[:, eje] - v0) < 0.02)
            salida.append(np.c_[a, b][~borde])
    if not salida:
        return np.zeros((0, 4), np.uint16)
    s = np.concatenate(salida)
    s = s[np.hypot(s[:, 2] - s[:, 0], s[:, 3] - s[:, 1]) > 0.03]
    return np.clip(np.round(s * 200), 0, 65535).astype(np.uint16)
