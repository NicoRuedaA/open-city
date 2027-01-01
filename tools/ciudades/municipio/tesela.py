"""Contenido de una tesela de 256 m y cómo se escribe (lo lee crates/city_proto/src/territory.rs)."""
import struct
import zlib

import numpy as np
import shapely
import shapely.ops
from scipy.ndimage import maximum_filter, uniform_filter

import marco
import mosaico
import superficies as sup
from superficies import TESELA, junto, menos, solo, une

FORMATO = 2
(FAROLA, BANCO, PAPELERA, CONTENEDOR, COCHE, SENAL_PASO, SENAL_CEDA, BOLARDO, MOTO) = range(9)
(PLATANO, PINO, PALMERA, FICUS, OLIVO, ENCINA, CIPRES) = range(7)
(TAPIA, PIEDRA_SECA, VALLA, TAPIA_PIEDRA, TAPIA_MARES) = range(5)


def suerte(*v):
    return (zlib.crc32(repr(v).encode()) & 0xFFFFFF) / 0x1000000


def suelos(t, g):
    """Reparte la tesela entre las superficies, sin que se pisen y sin dejar huecos. `t`: lo que cae
    en la tesela de cada capa global, más `cubierta` [(código, superficie)] y `parcelas` [(clase, superficie)]."""
    tx, tz = t["en"]
    caja = shapely.box(tx * TESELA, tz * TESELA, (tx + 1) * TESELA, (tz + 1) * TESELA)
    if t.get("plaza"):
        return caja, {}
    queda = solo(caja)
    capas = {}

    def pone(clase, s):
        nonlocal queda
        if s.is_empty or queda.is_empty:
            return
        s = junto(s, queda)
        if not s.is_empty:
            capas[clase] = une([capas[clase], s]) if clase in capas else s
            queda = menos(queda, s)

    calzada = t["calzada"]
    pone(sup.CALZADA, calzada)
    for clase, s in t["pistas"]:
        pone(clase, s)
    privado = t["urbano"]
    # Las dársenas quedan entre muelles que son ciudad: lo que es mar, mar.
    mar = une([p for c, p in t["cubierta"] if c in (515, 516)])
    if not mar.is_empty:
        pone(sup.AGUA, menos(mar, privado))
    # Los muelles son de hormigón y no tienen árboles: lo que asoma en el vuelo son grúas, barcos y contenedores.
    puerto = une(t["puertos"])
    if not puerto.is_empty:
        puerto = menos(puerto, une([p for c, p in t["cubierta"] if 511 <= c <= 523]))
    if not t["ciudad"].is_empty:
        publico = menos(junto(t["ciudad"], queda), privado)
        if not calzada.is_empty:
            pone(sup.BORDILLO, junto(publico, solo(calzada.buffer(0.18, quad_segs=2))))
        verde = une([p for c, p in t["cubierta"] if c == 114])
        if not verde.is_empty:
            borde = solo(calzada.buffer(2.6, quad_segs=2)) if not calzada.is_empty else calzada
            pone(sup.JARDIN, menos(junto(verde, publico), borde))
        pone(sup.LOSAS, menos(junto(t["estrechas"], publico), solo(calzada.buffer(2.5, quad_segs=2)) if not calzada.is_empty else calzada))
        pone(sup.ACERA, publico)
        pone(sup.PISTA, puerto)
        for clase, s in t["parcelas"]:
            if clase is not None:
                pone(clase, s)
        # Un parque o una finca con poco construido (Bellver, los hoteles de la playa): lo que diga la
        # ocupación del suelo del IGN, y si dice que es ciudad, solar.
        libres = [s for clase, s in t["parcelas"] if clase is None]
        if libres:
            libres = une(libres)
            pone(sup.TIERRA_CLARA, junto(junto(t["caminos"], t["claros"]), libres))
            pone(sup.GRAVA, junto(t["caminos"], libres))
            for codigo, s in t["cubierta"]:
                if codigo in sup.COBERTURA:
                    pone(sup.COBERTURA[codigo], junto(s, libres))
        pone(sup.PATIO, privado)
    pone(sup.PISTA, puerto)
    pone(sup.TIERRA_CLARA, junto(t["caminos"], t["claros"]))
    pone(sup.GRAVA, t["caminos"])
    for codigo, s in t["cubierta"]:
        pone(sup.COBERTURA.get(codigo, sup.PASTO), s)
    pone(sup.AGUA if t["mar"] else sup.PASTO, queda)
    # La pintura y las piscinas van encima.
    if t["piscinas"]:
        capas[sup.PISCINA] = une([junto(une(t["piscinas"]), caja), capas.get(sup.PISCINA)])
    if t["marcas"]:
        capas[sup.PINTURA] = junto(junto(une(t["marcas"]), caja), calzada)
    return caja, {k: v for k, v in capas.items() if not v.is_empty}


def arboles(t, capas, vegetacion):
    """Un árbol en cada copa que midió el vuelo LiDAR del IGN, con su altura."""
    tx, tz = t["en"]
    m = 6
    j0, i0 = int((tx * TESELA - mosaico.X0) / 2) - m, int((tz * TESELA - mosaico.Z0) / 2) - m
    n = 128 + 2 * m
    i0c, j0c = max(i0, 0), max(j0, 0)
    v = np.zeros((n, n), np.uint8)
    r = np.asarray(vegetacion[i0c : i0 + n, j0c : j0 + n])
    v[i0c - i0 : i0c - i0 + r.shape[0], j0c - j0 : j0c - j0 + r.shape[1]] = r
    # Entre copas iguales gana una fija.
    ruido = np.random.default_rng((tx + 500) * 1000 + tz + 500).random((n, n)) * 0.9
    f = v + ruido
    bosque = capas.get(sup.BOSQUE)
    densa = bosque is not None and bosque.area > 0.3 * TESELA**2
    cerrado = np.zeros(v.shape, bool)
    if marco.CAMPOS:
        # Con la foto se sabe dónde el bosque es cerrado: allí las copas se tocan, sean o no la más alta de su sitio.
        cerrado = uniform_filter((v >= 3).astype(np.float32), 9) > 0.62
        f = np.where(cerrado, v * 0.3 + ruido * 2.5, f)
        densa = False
    cumbre = (v >= 3) & (f == maximum_filter(f, size=5 if densa else 3))
    grande = cumbre & (v >= 9) & ~cerrado
    cumbre &= ~((maximum_filter(np.where(grande, f, 0), size=5) > f) & ~grande & ~cerrado)
    i, j = np.nonzero(cumbre[m:-m, m:-m])
    if not len(i):
        return []
    x = tx * TESELA + j * 2 + 0.2 + 1.6 * ruido[m:-m, m:-m][i, j]
    z = tz * TESELA + i * 2 + 0.2 + 1.6 * np.roll(ruido, 3, 0)[m:-m, m:-m][i, j]
    alto = v[m:-m, m:-m][i, j]
    # Los del bosque cerrado se apuntan con la altura en negativo hasta decidir su especie.
    alto = np.where(cerrado[m:-m, m:-m][i, j], -alto.astype(int), alto.astype(int))
    p = shapely.points(x, z)
    casas_union = shapely.union_all(t["casas"]) if t["casas"] else None
    if casas_union is not None:
        fuera = ~shapely.dwithin(p, casas_union, 1.0)
        p, x, z, alto = p[fuera], x[fuera], z[fuera], alto[fuera]
    calle = capas.get(sup.CALZADA)
    if calle is not None and len(p):
        # Las copas que asoman a la calzada son de árboles de la acera.
        dentro = shapely.dwithin(p, calle, 0.7)
        firme = menos(solo(shapely.box(tx * TESELA, tz * TESELA, (tx + 1) * TESELA, (tz + 1) * TESELA)), solo(calle.buffer(0.95, quad_segs=2)))
        k = np.nonzero(dentro)[0]
        vale = ~dentro
        if len(k) and not firme.is_empty:
            cerca = shapely.get_coordinates(shapely.shortest_line(p[k], firme)).reshape(-1, 2, 2)[:, 1]
            d = np.hypot(cerca[:, 0] - x[k], cerca[:, 1] - z[k])
            x[k], z[k] = cerca[:, 0], cerca[:, 1]
            vale[k[d < 4.5]] = True
        p, x, z, alto = shapely.points(x, z)[vale], x[vale], z[vale], alto[vale]
    # Tras apartarlos de la calzada, se vuelve a comprobar que no caigan contra una fachada ni en callejones estrechos.
    if casas_union is not None and len(p):
        fuera = ~shapely.dwithin(p, casas_union, 1.1)
        p, x, z, alto = p[fuera], x[fuera], z[fuera], alto[fuera]
    clases = np.full(len(p), -1)
    for c, s in capas.items():
        if c not in (sup.PINTURA, sup.PISCINA) and len(p):
            clases[shapely.intersects(p, s)] = c
    if casas_union is not None and len(p):
        dist_casa = shapely.distance(p, casas_union)
        # En calles peatonales estrechas (< 6,8 m entre fachadas) los árboles bloquean el paso; solo caben en plazas anchas.
        cabe = np.ones(len(p), bool)
        cabe &= ~((clases == sup.LOSAS) & (dist_casa < 3.4))
        cabe &= ~(((clases == sup.ACERA) | (clases == sup.BORDILLO)) & (dist_casa < 1.8))
        p, x, z, alto, clases = p[cabe], x[cabe], z[cabe], alto[cabe], clases[cabe]
    coniferas = une([s for c, s in t["cubierta"] if c in (312, 313)])
    pinar = shapely.intersects(p, coniferas) if not coniferas.is_empty and len(p) else np.zeros(len(p), bool)
    salida, puestos = [], set()
    for k in range(len(p)):
        c, a, monte = clases[k], abs(float(alto[k])), alto[k] < 0
        if c in (sup.AGUA, sup.PISTA, sup.CALZADA, sup.VIA):
            continue
        celda = (int(x[k] / 2.2), int(z[k] / 2.2))
        if celda in puestos:
            continue
        puestos.add(celda)
        s = suerte(round(float(x[k]), 1), round(float(z[k]), 1))
        if c in (sup.ACERA, sup.LOSAS, sup.BORDILLO):
            e = PLATANO if s < 0.6 else FICUS if s < 0.85 else PALMERA
        elif c in (sup.PATIO, sup.JARDIN, sup.EXPLANADA):
            e = PINO if s < 0.35 and a > 6 else PALMERA if s < 0.55 else CIPRES if s < 0.65 else FICUS
        elif pinar[k] or a > 9:
            e = PINO
        elif monte:
            # Encinar y garriga: encinas, acebuches y algún pino.
            e = ENCINA if s < 0.68 else OLIVO if s < 0.84 else PINO
        elif c in (sup.LABRADO, sup.PASTO, sup.RASTROJO, sup.TIERRA_CLARA):
            e = OLIVO if a < 7 else PINO if s < 0.5 else ENCINA
        else:
            e = PINO if s < 0.7 else ENCINA
        salida.append((float(x[k]) - tx * TESELA, float(z[k]) - tz * TESELA, min(a, 25.0), e, int(s * 255)))
    return salida


def _punto(l, s):
    a, b = l.interpolate(max(s - 0.6, 0)), l.interpolate(min(s + 0.6, l.length))
    p = l.interpolate(s)
    t = np.array([b.x - a.x, b.y - a.y])
    return np.array([p.x, p.y]), t / max(np.hypot(*t), 1e-9)


def faroles(calles, casas):
    """Faroles de pared en las calles urbanas sin sitio para una farola: uno cada 22 m, alternando de lado, en la fachada
    que haya. `casas`: las que se levantan, con su huella y sus plantas."""
    huellas = [c["g"] for c in casas]
    arbol, salida = shapely.STRtree(huellas), []
    for c in calles:
        if not c.asfalto or not c.urbana or c.alto or c.tunel or c.forma in ("slipRoad", "roundabout", "freeway"):
            continue
        if c.coches and max(c.libre[0] - c.izq, c.libre[1] - c.der) > 0.9:
            continue
        l, total = c.linea, c.linea.length
        n = int(total // 22) or (total > 12)
        for k in range(int(n)):
            for lado, corre in ((a * (-1) ** k, b) for a in (1, -1) for b in (0, 3, -3)):
                p, t = _punto(l, min(max((k + 0.5) * total / n + corre, 0.5), total - 0.5))
                r = np.array([-t[1], t[0]]) * lado
                rayo = shapely.LineString([p, p + r * 7])
                cerca = [(shapely.Point(p).distance(shapely.intersection(rayo, huellas[i])), i) for i in arbol.query(rayo, "intersects")]
                if not cerca or min(cerca)[0] < 1.2:
                    continue
                d, i = min(cerca)
                q = p + r * d
                # En una fachada de dos plantas o más que vaya a lo largo de la calle, lejos de la esquina.
                aro = np.array(shapely.get_parts(huellas[i])[0].exterior.coords)
                a, b = aro[:-1], aro[1:]
                largo = np.hypot(*(b - a).T)
                u = (b - a) / np.maximum(largo, 1e-6)[:, None]
                s = ((q - a) * u).sum(1)
                lejos = np.where((s > 0.6) & (s < largo - 0.6), np.hypot(*(q - a - u * s[:, None]).T), 9)
                m = int(np.argmin(lejos))
                if lejos[m] > 0.05 or abs(u[m] @ t) < 0.9 or max(v[0] for v in casas[i]["vol"]) < 2:
                    continue
                fuera = np.array([-u[m][1], u[m][0]])
                fuera = fuera if fuera @ r < 0 else -fuera
                salida.append((FAROLA, *(q + fuera * 0.02), np.arctan2(fuera[1], fuera[0]), 1))
                break
    return salida


def mobiliario(calles):
    """Farolas, coches aparcados, contenedores, bancos, papeleras, bolardos y señales: (tipo, x, z, rumbo, variante)."""
    salida = []
    for c in calles:
        if not c.asfalto or not c.urbana or c.alto or c.tunel:
            continue
        l, total = c.linea, c.linea.length
        libre = c.izq + c.der
        if not c.coches:
            # Calles peatonales de plataforma única: papeleras arrimadas a una fachada, sin cerrar el paso.
            if libre >= 4.2 and total > 24:
                n = max(1, int(total // 38))
                for k in range(n):
                    s = (k + 0.5) * total / n
                    p, t = _punto(l, s)
                    r = np.array([-t[1], t[0]])
                    lado = 1 if (k + int(suerte(c.id, "p") * 2)) % 2 else -1
                    borde = max((c.der if lado > 0 else c.izq) - 0.55, 1.4)
                    q = p + r * lado * borde
                    salida.append((PAPELERA, *q, np.arctan2(-r[1] * lado, -r[0] * lado), 0))
            continue
        d0, d1 = c.para[0] + 0.8, total - c.para[1] - 0.8
        huecos = c.libre[0] - c.izq, c.libre[1] - c.der
        # Una farola cada 28 m, a los dos lados si la calle es ancha y si no alternando.
        n = max(1, int(total // 28))
        for k in range(n):
            s = (k + 0.5) * total / n
            p, t = _punto(l, s)
            r = np.array([-t[1], t[0]])
            for lado in (-1, 1) if libre > 11 else ((-1, 1)[(k + int(suerte(c.id) * 2)) % 2],):
                if huecos[lado > 0] > 0.9:
                    q = p + r * lado * ((c.der if lado > 0 else c.izq) + 0.55)
                    salida.append((FAROLA, *q, np.arctan2(-r[1] * lado, -r[0] * lado), 0))
        for k, pasa in enumerate(c.pasos):
            if pasa and (c.clase or libre > 8.5) and huecos[k] > 0.8:
                s_paso = c.para[0] + 0.4 if k == 0 else total - c.para[1] - 0.4
                p, t = _punto(l, s_paso)
                r = np.array([-t[1], t[0]]) * (1 if k else -1)
                q = p + r * ((c.der if k else c.izq) + 0.45)
                salida.append((SENAL_PASO, *q, np.arctan2(-t[1], -t[0]) if k else np.arctan2(t[1], t[0]), 0))
                # Papelera junto a algunos pasos de peatones, donde hay acera.
                if huecos[k] > 1.25 and suerte(c.id, k, "pap") < 0.55:
                    s_pap = min(max(s_paso + (2.4 if k == 0 else -2.4), 1.0), total - 1.0)
                    p2, t2 = _punto(l, s_pap)
                    r2 = np.array([-t2[1], t2[0]]) * (1 if k else -1)
                    q2 = p2 + r2 * ((c.der if k else c.izq) + 0.55)
                    salida.append((PAPELERA, *q2, np.arctan2(-r2[1], -r2[0]), 0))
        c.aparca = [False, False]
        if c.forma in ("singleCarriageway", "") and libre >= 7.0:
            # Con menos de 9,2 m solo cabe una fila.
            filas = (1,) if libre < 9.2 else (-1, 1)
            for lado in filas:
                c.aparca[lado > 0] = True
                s, i = d0 + 2.7, 0
                cubos = suerte(c.id, lado, "cubos")
                while s < d1 - 2.7:
                    p, t = _punto(l, s)
                    r = np.array([-t[1], t[0]])
                    q = p + r * lado * ((c.der if lado > 0 else c.izq) - 1.02)
                    rumbo = np.arctan2(t[1] * lado, t[0] * lado)
                    u = suerte(c.id, lado, i)
                    if cubos < 0.35 and i == int(cubos * 20):
                        for m in (-1.5, 0.0, 1.5):
                            salida.append((CONTENEDOR, *(q + t * m), rumbo, int(m / 1.5) + 1))
                    elif u < 0.68:
                        salida.append((COCHE, *(q + t * (u - 0.34) * 0.8), rumbo, int(suerte(c.id, lado, i, "v") * 255)))
                    elif u < 0.76:
                        for m in (-1.4, 0.0, 1.4):
                            salida.append((MOTO, *(q + t * m), rumbo + 1.2, int(suerte(c.id, i, m) * 255)))
                    s += 5.5
                    i += 1
        # Bancos, papeleras y bolardos según el ancho de cada acera.
        for lado in (-1, 1):
            h = huecos[lado > 0]
            borde = c.der if lado > 0 else c.izq
            if h > 2.1 and total > 24:
                n = max(1, int(total // 34))
                for k in range(n):
                    s = (k + 0.35) * total / n
                    if s < d0 + 1.5 or s > d1 - 1.5:
                        continue
                    p, t = _punto(l, s)
                    r = np.array([-t[1], t[0]])
                    q = p + r * lado * (borde + 0.78)
                    rumbo = np.arctan2(-r[1] * lado, -r[0] * lado)
                    salida.append((BANCO if (k + (lado > 0)) % 2 == 0 else PAPELERA, *q, rumbo, 0))
            elif h > 1.55 and total > 26:
                s = total * 0.5
                if d0 + 1.5 < s < d1 - 1.5:
                    p, t = _punto(l, s)
                    r = np.array([-t[1], t[0]])
                    q = p + r * lado * (borde + 0.55)
                    salida.append((PAPELERA, *q, np.arctan2(-r[1] * lado, -r[0] * lado), 0))
            elif 0.95 <= h <= 1.85 and libre < 8.5 and total > 20 and not c.aparca[lado > 0] and suerte(c.id, lado, "bol") < 0.38:
                # Bolardos de fundición en aceras estrechas de casco antiguo (protegen del tráfico sin aparcamiento).
                s = d0 + 2.4
                while s < d1 - 2.4:
                    p, t = _punto(l, s)
                    r = np.array([-t[1], t[0]])
                    q = p + r * lado * (borde + 0.28)
                    salida.append((BOLARDO, *q, 0.0, 0))
                    s += 2.8
    return salida


# Lo menos que se separa una tapia del bordillo (m).
TRAS_EL_BORDILLO = 0.45


def muros(t, capas, caja):
    """Tapias de las parcelas urbanas donde no hay casa, y paredes de piedra seca junto a los caminos."""
    salida = []
    borde = caja.boundary.buffer(0.05)

    def pone(lineas, tipo, alto):
        for l in shapely.get_parts(shapely.line_merge(lineas) if lineas.geom_type == "MultiLineString" else lineas):
            if l.geom_type != "LineString" or l.length < 1.2:
                continue
            if tipo == TAPIA and marco.PUEBLO:
                # En un pueblo, las tapias son de piedra sin labrar, de bloques de marès o revocadas.
                r = suerte(*np.round(l.coords[0], 0))
                tipo_ = TAPIA_PIEDRA if r < 0.45 else TAPIA_MARES if r < 0.68 else TAPIA
            else:
                tipo_ = tipo
            v = np.asarray(shapely.simplify(l, 0.12).coords) - (t["en"][0] * TESELA, t["en"][1] * TESELA)
            for a, b in zip(v[:-1], v[1:]):
                if np.hypot(*(b - a)) > 0.25:
                    salida.append((tipo_, alto, *a, *b))

    if not t["urbano"].is_empty:
        finca = junto(t["urbano"], caja)
        if not t["calzada"].is_empty:
            # Donde la calzada se mete en una parcela, la tapia se echa atrás y deja pasar.
            finca = finca.difference(t["calzada"].buffer(TRAS_EL_BORDILLO, quad_segs=2))
        l = finca.boundary.difference(borde)
        quita = [shapely.union_all(t["casas"]).buffer(0.5)] if t["casas"] else []
        if t["portales"]:
            quita.append(shapely.union_all(shapely.buffer(shapely.points(np.array(t["portales"])), 1.9)))
        if quita:
            l = l.difference(shapely.union_all(quita))
        jardin = capas.get(sup.JARDIN)
        if jardin is not None:
            cerca = jardin.buffer(0.3)
            pone(l.intersection(cerca), TAPIA, 1.6)
            l = l.difference(cerca)
        nave = capas.get(sup.EXPLANADA)
        if nave is not None:
            pone(l.intersection(nave.buffer(0.3)), VALLA, 2.0)
            l = l.difference(nave.buffer(0.3))
        pone(l, TAPIA, 2.1)
    if t["rusticas"]:
        via = une([t["calzada"], t["caminos"]])
        if not via.is_empty:
            l = shapely.union_all([g.boundary for r, g in t["rusticas"] if suerte(r) < 0.6]).intersection(caja)
            l = l.intersection(via.buffer(9)).difference(via.buffer(0.6)).difference(borde)
            if t["casas"]:
                l = l.difference(shapely.union_all(t["casas"]).buffer(0.6))
            # Una carretera es una parcela rústica también donde cruza el pueblo: allí no la cierra ninguna pared.
            if not t["ciudad"].is_empty:
                l = l.difference(t["ciudad"])
            pone(shapely.set_precision(l, 0.05), PIEDRA_SECA, 1.0)
    return salida


def alturas(h):
    """Alturas en centímetros, cada una como diferencia con la anterior, y los bytes separados."""
    c = np.round(h * 100).astype(np.int64)
    base = int(c.min())
    u = (c - base).ravel()
    d = np.diff(u, prepend=0).astype(np.uint16)
    return struct.pack("<i", base) + (d & 0xFF).astype(np.uint8).tobytes() + (d >> 8).astype(np.uint8).tobytes()


# Suelos que acaban a pico en el agua: todos menos la arena.
FIRMES = [k for k in range(22) if k not in (sup.ARENA, sup.AGUA, sup.PISCINA, sup.PINTURA, sup.AMARILLA)]


def rejilla(x0, z0, paso, h, clase):
    """Un relieve para verlo de lejos (`lejos.zst` y `horizonte.zst`): alturas en decímetros y de qué es el suelo."""
    d = np.diff(np.round(h * 10).astype(np.int64).ravel(), prepend=0).astype(np.uint16)
    f, c = h.shape
    return struct.pack("<BffHHH", 1, x0, z0, paso, c, f) + (d & 255).astype(np.uint8).tobytes() + (d >> 8).astype(np.uint8).tobytes() + clase.tobytes()


def firme(capas):
    return shapely.union_all([capas[k] for k in FIRMES if k in capas])


def muelles(capas, x0, z0):
    """Cantos en los que la tierra firme da al agua, con la tierra al mismo lado que en los bordillos."""
    agua = capas.get(sup.AGUA)
    if agua is None:
        return np.zeros((0, 4), np.uint16)
    k = sup.cantos(solo(firme(capas)), x0, z0)
    medio = (k[:, :2].astype(float) + k[:, 2:]) / 400 + (x0, z0)
    return k[shapely.dwithin(shapely.points(medio), agua, 0.05)]


def escribe(t, capas, casas, arbolado, cosas, paredes, vueltas):
    x0, z0 = t["en"][0] * TESELA, t["en"][1] * TESELA
    s = [struct.pack("<B", FORMATO)]
    mallas = [(c, m) for c, g in sorted(capas.items()) if c != sup.AGUA and (m := sup.triangula(g, x0, z0)) is not None]
    s.append(struct.pack("<BB", len(mallas), sup.AGUA in capas))
    for c, (v, i) in mallas:
        s.append(struct.pack("<BII", c, len(v), len(i)))
        s.append(v.T.tobytes() + i.astype("<u2" if len(v) < 65536 else "<u4").tobytes())
    alto = une([capas[c] for c in sup.ALTAS if c in capas])
    k = sup.cantos(alto, x0, z0)
    s.append(struct.pack("<I", len(k)) + k.tobytes())
    s.append(struct.pack("<H", len(casas)))
    for c in casas:
        ref = c["ref"].encode()
        s.append(struct.pack("<B", len(ref)) + ref)
        s.append(struct.pack("<BHBBBhhfB", c["uso"], c["ano"], c["estilo"], c["tono"], c["entra"] + 2 * c["ruina"], *c["modulo"], c["base"], len(c["vol"])))
        for (plantas, a), da in zip(c["vol"], c["da"]):
            s.append(struct.pack("<BB", plantas, len(a)) + np.round((a - (x0, z0)) * 100).astype("<i4").tobytes() + bytes(da))
    s.append(struct.pack("<H", len(arbolado)))
    s += [struct.pack("<HHBBB", int(x * 200), int(z * 200), int(a * 10), e, r) for x, z, a, e, r in arbolado]
    s.append(struct.pack("<H", len(cosas)))
    s += [struct.pack("<BHHBB", c, int((x - x0) * 200), int((z - z0) * 200), int(round(r / (2 * np.pi) * 256)) % 256, v) for c, x, z, r, v in cosas]
    s.append(struct.pack("<H", len(paredes)))
    s += [struct.pack("<BBHHHH", c, int(a * 10), *(min(65535, max(0, int(round(q * 200)))) for q in p)) for c, a, *p in paredes]
    s.append(struct.pack("<H", len(vueltas)))
    for l in vueltas:
        v = np.asarray(l.coords)[:-1]
        s.append(struct.pack("<H", len(v)) + np.round((v - (x0, z0)) * 100).astype("<i4").tobytes())
    k = muelles(capas, x0, z0)
    s.append(struct.pack("<H", len(k)) + k.tobytes())
    return b"".join(s)
