"""Escribe el municipio de una ciudad para el juego (`ciudades/<ciudad>/territorio/`).

    python -I genera.py CIUDAD CARPETA_DATOS CARPETA_TRABAJO DESTINO [--repite] [--hilos N] [--solo x0,z0,x1,z1]

Antes: descarga.py, lee.py y mosaico.py. Mismos datos, mismo resultado. Cómo funciona: LEEME.md.
"""
import faulthandler
import os
import pickle
import signal
import struct
import sys
import time
import tomllib
from concurrent.futures import ProcessPoolExecutor
from multiprocessing import get_context
from pathlib import Path

# Ya hay un proceso por tesela: que el álgebra no abra más hilos.
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
os.environ.setdefault("OMP_NUM_THREADS", "1")

import numpy as np  # noqa: E402
import shapely  # noqa: E402
import zstandard  # noqa: E402
from scipy.ndimage import distance_transform_edt  # noqa: E402

sys.path.insert(0, str(Path(__file__).parent))
import alturas  # noqa: E402
import calles as vias  # noqa: E402
import campos  # noqa: E402
import casas as edif  # noqa: E402
import marco  # noqa: E402
import mosaico  # noqa: E402
import puentes  # noqa: E402
import relieve  # noqa: E402
import superficies as sup  # noqa: E402
import tesela  # noqa: E402

T = sup.TESELA
LA_PLAZA = marco.LA_PLAZA
# Los sitios con modelo propio que no son un edificio, en el juego.
SITIOS = [shapely.Polygon(marco.al_juego(np.array(p, float))) for p in marco.SITIOS]


def llano(p):
    """Una explanada: su contorno y el plano (a, b, c) que pasa por sus esquinas, a·x + b·z + c."""
    p = np.array(p, float)
    q = marco.al_juego(p[:, :2])
    return shapely.Polygon(q), None, np.linalg.lstsq(np.column_stack([q, np.ones(len(q))]), p[:, 2], rcond=None)[0]


LLANOS = [llano(p) for p in marco.LLANOS]
# Teselas por fichero, en cada sentido.
REGION = 8
# Paso del relieve lejano (m).
LEJOS = 32
HILOS = int(sys.argv[sys.argv.index("--hilos") + 1]) if "--hilos" in sys.argv else max(1, (os.cpu_count() or 4) - 2)
# Lo que puede subir el piso de una casa (m) para que la acera en cuesta no asome dentro: un escalón en la puerta.
ESCALON = 0.35
# Lo que tiene que subir una calle de barrio en 20 m para quedarse sin tráfico: un coche del juego no puede con ella.
SIN_COCHES = 0.30

E = {}  # lo que comparten los procesos


def dice(que, desde):
    print(f"{que} ({time.time() - desde:.0f} s)", flush=True)
    return time.time()


def en_teselas(cosas, geoms):
    """{tesela: [cosas que la tocan]}."""
    salida = {}
    b = shapely.bounds(np.asarray(geoms, dtype=object))
    for c, (x0, z0, x1, z1) in zip(cosas, b):
        if np.isnan(x0):
            continue
        for i in range(int(x0 // T), int(x1 // T) + 1):
            for j in range(int(z0 // T), int(z1 // T) + 1):
                salida.setdefault((i, j), []).append(c)
    return salida


def patio(ref, g, suyas):
    """De qué es el suelo de una parcela urbana alrededor de la casa."""
    if not suyas:
        return sup.PASTO
    ocupa = sum(c["g"].area for c in suyas) / g.area
    if g.area > 4000 and ocupa < 0.25:
        return None  # un parque o una finca con algo construido: vale la ocupación del suelo del IGN
    alto, uso = max(c["alto"] for c in suyas), max(suyas, key=lambda c: c["g"].area)["uso"]
    if any(c["estilo"] == edif.NAVE for c in suyas) or uso == edif.USOS["retail"] and g.area > 2000:
        return sup.EXPLANADA
    if uso == edif.USOS["residential"] and ocupa < (0.62 if alto <= 3 else 0.5):
        return sup.JARDIN
    return sup.PATIO


def prepara(datos, ign_dir, trabajo):
    t = time.time()
    zona = datos["ign"]["termino"]
    casco = shapely.union_all([shapely.Polygon(marco.al_juego(np.array(c, float))) for c in marco.CASCO]) if marco.CASCO else shapely.Polygon()
    # El relieve con los puentes abiertos: el del IGN los tapa.
    suelo = np.load(trabajo / "suelo.npy")
    trenes = [vias.Calle(f"{i}/{k}", shapely.simplify(l, 0.15), "tren", False, "", 1, False, izq=1.9, der=1.9)
              for i, _, g in datos["ign"].get("railwaylink", ()) if zona.intersects(g) for k, l in enumerate(shapely.get_parts(shapely.force_2d(g)))]
    obra = None

    def abre(calles):
        nonlocal obra
        nuevas, via_tren, obra = puentes.aplica(calles, trenes, ign_dir, suelo)
        obra.trenes = via_tren
        return nuevas

    c, sitios, dentro, _, _ = vias.todas(datos, zona, abre)
    np.save(trabajo / "abierto.npy", suelo)
    print("\n".join(obra.informe), flush=True)
    t = dice(f"calles: {len(c)}; tramos por el aire: {len(obra.altas)}, túneles: {len(obra.tuneles)}", t)
    k = edif.todas(datos, zona, casco)
    modulos = edif.parcelas(k)
    medido = lambda q: alturas.alto(E["raster"], "edi", q)
    de_mas = edif.fallo_del_laser(k, medido)
    altos = edif.a_su_alto(k, medido, de_mas)
    t = dice(f"edificios: {len(k)}, parcelas: {len(modulos)}, con la altura medida: {altos}", t)
    g = sup.globales(c, dentro, k, puentes.quita(c + obra.trenes, obra.altas))
    # Lo que un modelo propio ocupa de una plaza es plaza, aunque el Catastro lo dé por patio de su parcela.
    duras = vias.plazas()
    g["urbano"] = sup.menos(g["urbano"], shapely.intersection(shapely.union_all(SITIOS), duras))
    marcas = sup.marcas(c, sitios)
    # La vuelta a la manzana no baja por el talud de un puente.
    placas = shapely.union_all([a.placa for a in obra.altas]) if obra.altas else shapely.Polygon()
    vueltas = sup.paseos(g | {"calzada": sup.solo(shapely.union(g["calzada"], placas))})
    cosas = tesela.mobiliario(c)
    cosas = limpia_mobiliario(cosas, g["calzada"], g["casa"], marcas) + tesela.faroles(c, [q for q in k if not q["aparte"]])
    t = dice(f"superficies; marcas: {len(marcas)}, paseos: {len(vueltas)}, mobiliario: {len(cosas)}", t)
    # Cada casa, a su tesela: la de su módulo.
    for m, lista in modulos.items():
        for i in lista:
            k[i]["modulo"] = m
    for q in k:
        if "modulo" not in q:
            x0, z0, x1, z1 = q["g"].bounds
            q["modulo"] = (int((x0 + x1) / 2 // 16), int((z0 + z1) / 2 // 16))
    # Y a la altura de su calle: cada una con su suelo a una cota, la de delante de su puerta.
    def tejado(q, p):
        h = medido(p)
        return np.where(h > 0, alturas_en(p, suelo) + np.maximum(h - de_mas(q["g"].centroid.x, q["g"].centroid.y), 0), np.nan)

    edif.puertas(k, c, g["urbano"], lambda p: alturas_en(p, suelo), tejado)
    del suelo
    explanadas = shapely.union_all([q[0] for q in LLANOS])
    bases = LLANOS + [(q["g"], q["puerta"] and q["puerta"][2], None, q["frentes"]) for q in k if not explanadas.contains(q["g"].centroid)]
    dice(f"casas con puerta a la calle: {sum(b[1] is not None for b in bases)}; a la de abajo, por su cubierta: {sum(q['abajo'] for q in k)}", t)
    por_ref = {}
    for q in k:
        por_ref.setdefault(q["ref"].split(".")[0], []).append(q)
    ign = datos["ign"]
    pistas = [(sup.PISTA, g_) for n in ("runwayarea", "taxiwayarea", "apronarea") for _, _, g_ in ign.get(n, ())]
    puertos = [g_ for _, _, g_ in ign.get("portarea", ())]
    pistas += [(sup.VIA, l.buffer(1.7, cap_style="flat")) for l in obra.vias]
    cubierta = [(int(str(p["landcoverobservation_class"]).split("/")[-1]), g_ if g_.is_valid else shapely.make_valid(g_)) for _, p, g_ in ign.get("landcoverunit", ())]
    if marco.SUELOS:
        # El primero que cubre un sitio manda.
        nuestros = [(s["code"], shapely.Polygon(marco.al_juego(np.array(s["outline"], float)))) for s in marco.SUELOS]
        todos = shapely.union_all([g_ for _, g_ in nuestros])
        cubierta = nuestros + [(n, sup.menos(g_, todos) if todos.intersects(g_) else g_) for n, g_ in cubierta]
        # También en lo público de un pueblo, que si no sale con losas de acera.
        g["ciudad"] = sup.menos(g["ciudad"], sup.menos(todos, g["urbano"]))
    if not duras.is_empty:
        # Lo verde de una plaza de piedra son sus árboles, no un prado.
        cubierta = [(n, sup.menos(g_, duras) if n == 114 and duras.intersects(g_) else g_) for n, g_ in cubierta]
    parcelas = [(patio(r, g_, por_ref.get(r, [])), g_, por_ref.get(r, [])) for r, g_ in dentro if not marco.rustica(r)]
    if marco.CAMPOS:
        foto = campos.Foto(trabajo)
        cubierta = campos.fincas(cubierta, foto)
        parcelas = [(campos.patio(q, g_, suyas, foto), g_, suyas) for q, g_, suyas in parcelas]
        claros = campos.caminos(c, foto)
        g["claros"] = sup.solo(shapely.union_all(claros))
        t = dice(f"recintos con el suelo medido en la foto: {sum(n >= sup.MEDIDO for n, _ in cubierta)}; caminos claros: {len(claros)}", t)
    parcelas = [q[:2] for q in parcelas]
    E.update(
        zona=zona, calles=c, sitios=sitios, casas=k, bases=bases, obra=obra, puentes=obra.sitios,
        t_tableros=en_teselas([a.placa for a in obra.altas], [a.placa for a in obra.altas]),
        puntas={tuple(np.round(q, 1)) for a in obra.altas for q in (a.linea.coords[0], a.linea.coords[-1])},
        capas={n: sup.trocea(g.get(n, shapely.Polygon())) for n in ("calzada", "estrechas", "caminos", "claros", "urbano", "ciudad")},
        t_calles=en_teselas(c, [q.linea.buffer(12) for q in c]),
        t_bases=en_teselas(bases, [b[0].buffer(34) for b in bases]),
        t_huellas=en_teselas(k, [q["g"].buffer(3) for q in k]),
        t_marcas=en_teselas(marcas, marcas),
        t_cubierta=en_teselas(cubierta, [q[1] for q in cubierta]),
        t_parcelas=en_teselas(parcelas, [q[1] for q in parcelas]),
        t_rusticas=en_teselas([q for q in dentro if marco.rustica(q[0])], [q[1] for q in dentro if marco.rustica(q[0])]),
        t_pistas=en_teselas(pistas, [q[1] for q in pistas]),
        t_puertos=en_teselas(puertos, puertos),
        t_piscinas=en_teselas([q[1] for q in datos["piscinas"]], [q[1] for q in datos["piscinas"]]),
    )
    E["t_casas"], E["t_cosas"], E["t_vueltas"], E["t_portales"] = {}, {}, {}, {}
    for q in (q for q in k if not q["aparte"]):
        E["t_casas"].setdefault((q["modulo"][0] // 16, q["modulo"][1] // 16), []).append(q)
    for q in cosas:
        E["t_cosas"].setdefault((int(q[1] // T), int(q[2] // T)), []).append(q)
    for q in vueltas:
        E["t_vueltas"].setdefault(tuple((np.array(q.coords[0]) // T).astype(int).tolist()), []).append(q)
    for q in datos["portales"]:
        E["t_portales"].setdefault((int(q[0][0] // T), int(q[0][1] // T)), []).append(q[0])
    x0, z0, x1, z1 = zona.bounds
    todas = [(i, j) for i in range(int(x0 // T), int(x1 // T) + 1) for j in range(int(z0 // T), int(z1 // T) + 1)]
    toca = shapely.intersects(zona, shapely.box([i * T for i, _ in todas], [j * T for _, j in todas], [i * T + T for i, _ in todas], [j * T + T for _, j in todas]))
    dice("reparto en teselas", t)
    return [q for q, s in zip(todas, toca) if s]


def plaza(ciudad):
    """Calles y parcelas de la plaza dibujada a mano, si la hay: su suelo también sigue el relieve."""
    if not LA_PLAZA:
        return [], []
    nombre = "d{}_{}".format(*LA_PLAZA)
    mapa = tomllib.loads((ciudad / f"streets/{nombre}.toml").read_text())
    nudo = {n["id"]: n["at"] for n in mapa["node"]}
    lineas = [(shapely.LineString([nudo[i] for i in c["through"]]), 9.0, True) for c in mapa["street"]]
    bases = []
    for f in sorted((ciudad / "parcels").glob(f"{nombre}_*/manifest.toml")):
        m = tomllib.loads(f.read_text())
        lado = int(m["size"].split("x")[0])
        x, z = marco.PLAZA[0] + 16 * m["module"][0], marco.PLAZA[1] + 16 * m["module"][1]
        bases.append((shapely.box(x - 1, z - 1, x + lado + 1, z + lado + 1), None, None))
    return lineas, bases


def uno(q):
    """Primera pasada: el suelo de una tesela con su margen."""
    real = relieve.recorte(E["suelo"], *q)
    cerca = {id(c): c for a in (-1, 0, 1) for b in (-1, 0, 1) for c in E["t_calles"].get((q[0] + a, q[1] + b), ())}
    cs = [(c.linea, max(c.izq, c.der) + (2.5 if c.urbana else 0.5), c.coches, [tuple(np.round(p, 1)) in E["puntas"] for p in (c.linea.coords[0], c.linea.coords[-1])])
          for c in cerca.values() if c.asfalto and not c.alto and not c.tunel]
    bs = E["t_bases"].get(q, [])
    if LA_PLAZA and abs(q[0] - LA_PLAZA[0]) <= 1 and abs(q[1] - LA_PLAZA[1]) <= 1:
        cs, bs = cs + E["plaza"][0], bs + E["plaza"][1]
    if not cs and not bs:
        return q, real.astype(np.float32)
    centro = np.array(q) * T + T / 2
    obras = [p for p in E["puentes"] if np.abs(p - centro).max() < T / 2 + 100]
    bocas = [b for b in E["bocas"] if np.abs(b[0] - centro).max() < T / 2 + 40]
    return q, relieve.allana(real, *q, cs, bs, obras, bocas).astype(np.float32)


def alturas_en(p, h=None):
    """Altura del suelo jugable, o de otro relieve, en unos puntos (lineal entre los de la rejilla)."""
    h = E["jugable"] if h is None else h
    u, v = (p[:, 0] - mosaico.X0) / 2, (p[:, 1] - mosaico.Z0) / 2
    j, i = np.clip(u.astype(int), 0, h.shape[1] - 2), np.clip(v.astype(int), 0, h.shape[0] - 2)
    a, b = u - j, v - i
    return (h[i, j] * (1 - a) + h[i, j + 1] * a) * (1 - b) + (h[i + 1, j] * (1 - a) + h[i + 1, j + 1] * a) * b


def limpia_mobiliario(cosas, calzada, casas, marcas):
    """Quita mobiliario de acera que cae en un cruce o dentro de una casa, y vehículos sobre un paso de peatones."""
    if not cosas:
        return []
    acera = {tesela.FAROLA, tesela.BANCO, tesela.PAPELERA, tesela.BOLARDO, tesela.SENAL_PASO}
    pts = shapely.points([(c[1], c[2]) for c in cosas])
    # Preparadas de antemano: en Palma son 3 segundos en vez de 7 minutos.
    shapely.prepare([calzada, casas])
    en_calzada = shapely.dwithin(calzada, pts, 0.20)
    en_casa = shapely.dwithin(casas, pts, 0.40)
    pasos = shapely.union_all([m for m in marcas if m.area > 1.2]) if marcas else shapely.Polygon()
    shapely.prepare(pasos)
    en_paso = shapely.dwithin(pasos, pts, 0.5)
    salida, puestos = [], {}
    for k, c in enumerate(cosas):
        tipo, x, z = c[0], c[1], c[2]
        if en_casa[k]:
            continue
        if tipo in acera:
            if en_calzada[k]:
                continue
            # Evita amontonar farolas o bancos de dos calles que se cruzan.
            min_d = 0.65 if tipo == tesela.BOLARDO else 1.25
            celda = (int(x // 2), int(z // 2))
            choca = any(
                (x - ox) ** 2 + (z - oz) ** 2 < min_d * min_d
                for i in (-1, 0, 1)
                for j in (-1, 0, 1)
                for ox, oz in puestos.get((celda[0] + i, celda[1] + j), ())
            )
            if choca:
                continue
            puestos.setdefault(celda, []).append((x, z))
        else:
            if en_paso[k]:
                continue
            if tipo == tesela.CONTENEDOR and not en_calzada[k]:
                continue
        salida.append(c)
    return salida


def cotas(lista):
    """Cota del piso bajo de cada casa: la de la acera de delante de su puerta, y nunca por debajo de su suelo, salvo si da a
    la ladera por detrás. Donde la acera en cuesta asomaría dentro, sube hasta un escalón."""
    for c in lista:
        g = c["g"]
        x0, z0, x1, z1 = g.bounds
        gx, gz = np.meshgrid(np.arange(np.floor(x0 / 2) * 2, x1 + 2, 2.0), np.arange(np.floor(z0 / 2) * 2, z1 + 2, 2.0))
        m = shapely.contains_xy(g, gx, gz)
        p = np.c_[gx[m], gz[m]] if m.any() else np.array([[(x0 + x1) / 2, (z0 + z1) / 2]])
        h = alturas_en(p)
        suelo, puerta = float(np.percentile(h, 75)), None
        if c["puerta"] is not None:
            puerta = float(alturas_en((c["puerta"][0] + c["puerta"][1])[None])[0])
            suelo = puerta if c["abajo"] else max(puerta, suelo - 0.12)
        c["suelo"] = suelo
        # Si su puerta queda a ras de calle, las otras calles a las que dé, más bajas, son la parte de atrás.
        c["entra_arriba"] = puerta is not None and suelo - puerta < edif.MAS_BAJA
        if c["entra"]:
            dentro = shapely.contains_xy(g.buffer(-1.0), *p.T)
            if dentro.any():
                suelo = max(suelo, min(float(h[dentro].max()) - sup.ALTO_ACERA, suelo + ESCALON))
        c["base"] = suelo + sup.ALTO_ACERA


def aristas(lista, cerca, urbano):
    """Qué da cada pared: 0 a otro edificio igual de alto, 1 al aire, 2 a la calle."""
    vol = [(n, shapely.Polygon(a)) for c in cerca for n, a in c["vol"]]
    arbol = shapely.STRtree([p for _, p in vol])
    plantas = np.array([n for n, _ in vol])
    for c in lista:
        c["da"] = []
        for n, a in c["vol"]:
            b = np.roll(a, -1, 0)
            d = b - a
            largo = np.maximum(np.hypot(d[:, 0], d[:, 1]), 1e-9)[:, None]
            # Antihorario en (x, z): fuera queda a la derecha.
            fuera = np.c_[d[:, 1], -d[:, 0]] / largo
            medio = (a + b) / 2
            i, j = arbol.query(shapely.points(medio + fuera * 0.45), predicate="intersects")
            tapa = np.zeros(len(a), bool)
            tapa[i[plantas[j] >= n]] = True
            calle = ~shapely.contains_xy(urbano, *(medio + fuera * 3.0).T) if not urbano.is_empty else np.ones(len(a), bool)
            da = np.where(tapa, 0, np.where(calle, 2, 1)).astype(np.uint8)
            # Por una pared que da a una calle bastante más baja que el piso no se entra: es la de detrás. En una ciudad, una
            # manzana da a todas sus calles, y solo deja de ser fachada si el piso le queda una planta por encima.
            hondo = c["suelo"] - alturas_en(medio + fuera * 2.5) > (edif.MAS_BAJA if marco.PUEBLO else edif.UNA_PLANTA)
            c["da"].append(np.where((da == 2) & hondo & c["entra_arriba"], 1, da).tolist())


def dos(q):
    """Segunda pasada: todo lo que hay en la tesela."""
    vacia = shapely.MultiPolygon()
    j, i = int((q[0] * T - mosaico.X0) / 2), int((q[1] * T - mosaico.Z0) / 2)
    h = np.array(E["jugable"][i : i + 129, j : j + 129], float)
    es_plaza = q == LA_PLAZA
    t = {n: E["capas"][n].get(q, vacia) for n in ("calzada", "estrechas", "caminos", "claros", "urbano", "ciudad")}
    t.update(en=q, plaza=es_plaza, mar=float(np.median(h)) < 0.3)
    for n in ("cubierta", "parcelas", "rusticas", "pistas", "puertos", "piscinas", "marcas", "portales"):
        t[n] = E["t_" + n].get(q, [])
    caja = shapely.box(q[0] * T, q[1] * T, q[0] * T + T, q[1] * T + T)
    huellas = E["t_huellas"].get(q, [])
    t["casas"] = [c["g"] for c in huellas]
    caja, capas = tesela.suelos(t, None)
    lista = E["t_casas"].get(q, [])
    if lista:
        cotas(lista)
        cerca = {id(c): c for c in huellas + lista}
        for c in lista:
            for v in ((-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)):
                x0, z0, x1, z1 = c["g"].bounds
                if x0 < q[0] * T + 1 or z0 < q[1] * T + 1 or x1 > q[0] * T + T - 1 or z1 > q[1] * T + T - 1:
                    cerca.update({id(o): o for o in E["t_huellas"].get((q[0] + v[0], q[1] + v[1]), [])})
        alrededor = [E["capas"]["urbano"].get((q[0] + a, q[1] + b), vacia) for a in (-1, 0, 1) for b in (-1, 0, 1)]
        aristas(lista, list(cerca.values()), shapely.union_all(alrededor))
    agua, orilla = capas.get(sup.AGUA), None
    if agua is not None:
        gx, gz = np.meshgrid(q[0] * T + np.arange(129) * 2, q[1] * T + np.arange(129) * 2)
        firme = tesela.firme(capas)
        orilla = [shapely.contains_xy(g, gx, gz) if not g.is_empty else np.zeros(gx.shape, bool) for g in (agua.buffer(0.05), firme, firme.buffer(2.9, quad_segs=2))]
    if es_plaza:
        arbolado, cosas, paredes = [], [], []
    else:
        arbolado = tesela.arboles(t, capas, E["vegetacion"])
        cosas = [c for c in E["t_cosas"].get(q, [])]
        paredes = tesela.muros(t, capas, caja)
        aparte = [c["g"] for c in huellas if c["aparte"]]
        if aparte:
            # El láser toma por copas el borde de una torre alta.
            aparte = shapely.union_all(aparte)
            pie, torre = aparte.buffer(5), aparte.buffer(12)
            arbolado = [a for a in arbolado if not shapely.contains_xy(torre if a[2] > 14 else pie, a[0] + q[0] * T, a[1] + q[1] * T)]
        nuestro = [s for s in SITIOS if s.intersects(caja)]
        if nuestro:
            nuestro = shapely.union_all(nuestro)
            x, z = q[0] * T, q[1] * T
            arbolado = [a for a in arbolado if not shapely.contains_xy(nuestro, a[0] + x, a[1] + z)]
            cosas = [c for c in cosas if not shapely.contains_xy(nuestro, c[1], c[2])]
            paredes = [p for p in paredes if not nuestro.intersects(shapely.LineString([(p[2] + x, p[3] + z), (p[4] + x, p[5] + z)]))]
        encima = E["t_tableros"].get(q)
        if encima:
            # Nada que asome por un tablero.
            encima = shapely.union_all(encima).buffer(1.2)
            x, z = q[0] * T, q[1] * T
            arbolado = [a for a in arbolado if not shapely.contains_xy(encima, a[0] + x, a[1] + z)]
            cosas = [c for c in cosas if not shapely.contains_xy(encima, c[1], c[2])]
            paredes = [p for p in paredes if not encima.intersects(shapely.LineString([(p[2] + x, p[3] + z), (p[4] + x, p[5] + z)]))]
    if marco.SECANO and sup.JARDIN in capas:
        capas[sup.PASTO] = sup.une([capas.pop(sup.JARDIN), capas.get(sup.PASTO)])
    crudo = tesela.escribe(t, capas, lista, arbolado, cosas, paredes, E["t_vueltas"].get(q, []))
    cuenta = np.array([len(lista), len(arbolado), len(cosas), len(paredes)])
    return q, zstandard.ZstdCompressor(level=17).compress(crudo), len(crudo), cuenta, orilla


def costa(h, hechas):
    """El fondo junto a la orilla. Al lado de un muelle o de una calle el suelo no baja: el canto lo pone el
    juego y lo de tierra acaba a su altura. En playas y rocas baja poco a poco."""
    agua, firme, pegado = (np.zeros(h.shape, bool) for _ in range(3))
    suyas = [q for q in hechas if q[4] is not None]
    trozo = lambda q, m=0: tuple(slice(max(int((q[k] * T - o) / 2) - m, 0), int((q[k] * T - o) / 2) + 129 + m) for k, o in ((1, mosaico.Z0), (0, mosaico.X0)))
    for q in suyas:
        for todo, suyo in zip((agua, firme, pegado), q[4]):
            todo[trozo(q[0])] |= suyo
    agua &= ~firme
    sale = h.copy()
    for q in suyas:
        s = trozo(q[0], 8)
        a, f = agua[s], firme[s]
        if not a.any():
            continue
        v = h[s]
        lejos_tierra = distance_transform_edt(a) * 2
        nuevo = np.minimum(v, -np.minimum(0.4 + 0.35 * lejos_tierra, 2.2))
        if f.any():
            d, (i, j) = distance_transform_edt(~f, return_indices=True)
            junto = pegado[s] | (d * 2 < 2.9)
            nuevo = np.where(junto, np.where(d * 2 < 9, v[i, j], np.maximum(v, 0.6)), nuevo)
        dentro = trozo(q[0])
        k = tuple(slice(b.start - c.start, b.stop - c.start) for b, c in zip(dentro, s))
        sale[dentro] = np.where(agua[dentro], nuevo[k], h[dentro])
    return sale


def cuesta(c):
    """Lo más que sube una calle en 20 m, o en toda ella si es más corta."""
    largo = c.linea.length
    s = np.linspace(0, largo, max(2, int(largo // 2) + 1))
    h = alturas_en(shapely.get_coordinates(shapely.line_interpolate_point(c.linea, s)))
    k = min(len(s) - 1, max(1, round(20 / s[1])))
    return np.abs(h[k:] - h[:-k]).max() / s[k] if largo > 6 else 0.0


def viario(calles, sitios):
    """Los tramos por los que circulan coches, para el tráfico. Por las calles de barrio más empinadas no van."""
    con = [c for c in calles if c.asfalto and c.coches and (c.clase or c.alto or c.tunel or c.forma != "singleCarriageway" or cuesta(c) < SIN_COCHES)]
    usados = sorted({n for c in con for n in c.nudos})
    nuevo = {n: i for i, n in enumerate(usados)}
    llegan = {}
    for c in con:
        for n in c.nudos:
            llegan.setdefault(n, []).append(c)
    # Semáforo donde una avenida o calle principal corta a otra calle.
    luz = {n for n, l in llegan.items() if len(l) >= 3 and all(c.urbana for c in l) and any(c.forma == "dualCarriageway" for c in l) and any(c.forma == "singleCarriageway" for c in l) and not any(c.forma in ("roundabout", "slipRoad") for c in l)}
    s = [struct.pack("<BI", 2, len(usados))]
    s += [struct.pack("<ffB", *sitios[n], n in luz) for n in usados]
    s.append(struct.pack("<I", len(con)))
    for c in con:
        libre = c.izq + c.der
        aparca = getattr(c, "aparca", [False, False])
        izq, der = -c.izq + 2.1 * aparca[0], c.der - 2.1 * aparca[1]
        if c.doble:
            # Media calzada por sentido.
            medio = (izq + der) / 2
            ancho = (der - izq) / 2 / c.carriles
            ida = [medio + ancho * (k + 0.5) for k in range(c.carriles)]
            vuelta = [-(medio - ancho * (k + 0.5)) for k in range(c.carriles)]
        else:
            ancho = min(3.5, (der - izq) / c.carriles)
            centro = min(0.0, der - ancho * c.carriles / 2)
            ida, vuelta = [centro + ancho * (k - (c.carriles - 1) / 2) for k in range(c.carriles)], []
        v = np.asarray(shapely.simplify(c.linea, 0.3).coords)
        s.append(struct.pack("<IIBBBfffff", nuevo[c.nudos[0]], nuevo[c.nudos[1]], len(ida), len(vuelta), c.urbana + 2 * c.bajo, c.velocidad, c.para[0], c.para[1], c.izq, c.der))
        s.append(struct.pack(f"<{len(ida) + len(vuelta)}f", *ida, *vuelta))
        s.append(struct.pack("<H", len(v)) + v.astype("<f4").tobytes())
    return b"".join(s), len(con), len(usados), len(luz)


def lejos():
    """El relieve de todo lo que se ve, cada 32 m, con la clase de suelo de cada sitio."""
    h = E["jugable"][:: LEJOS // 2, :: LEJOS // 2]
    f, c = h.shape
    x, z = mosaico.X0 + np.arange(c) * LEJOS, mosaico.Z0 + np.arange(f) * LEJOS
    clase = np.full((f, c), sup.PASTO, np.uint8)
    clase[h < 0.3] = sup.AGUA
    gx, gz = np.meshgrid(x, z)
    p = shapely.points(gx.ravel(), gz.ravel())
    g = list({id(q): q for l in E["t_cubierta"].values() for q in l}.values())
    if g:
        # El árbol es el de los puntos: así cada recinto se prepara una sola vez.
        i, j = shapely.STRtree(p).query([q[1] for q in g], predicate="contains")
        clase.ravel()[j] = [sup.COBERTURA.get(g[k][0], sup.PASTO if g[k][0] > 200 else sup.PATIO) for k in i]
    return tesela.rejilla(x[0], z[0], LEJOS, h, clase)


def main():
    faulthandler.register(signal.SIGUSR1)
    datos_dir, trabajo, ciudad = (Path(a) for a in sys.argv[2:5])
    repite = "--repite" in sys.argv
    solo = tuple(int(v) for v in sys.argv[sys.argv.index("--solo") + 1].split(",")) if "--solo" in sys.argv else None
    destino = ciudad / "territorio"
    destino.mkdir(exist_ok=True)
    t = time.time()
    # Con --repite se aprovechan la preparación y el relieve de la vez anterior (para probar cambios de dibujo).
    guardado = trabajo / "preparado.pickle"
    if repite and guardado.exists():
        with guardado.open("rb") as f:
            lista, hecho = pickle.load(f)
        E.update(hecho)
    else:
        with (trabajo / "datos.pickle").open("rb") as f:
            datos = pickle.load(f)
        E["raster"] = datos_dir / "raster"
        lista = prepara(datos, datos_dir / "ign" if (datos_dir / "ign").is_dir() else datos_dir, trabajo)
        del datos
        with guardado.open("wb") as f:
            pickle.dump((lista, E), f, protocol=5)
    if solo:
        lista = [q for q in lista if solo[0] <= q[0] < solo[2] and solo[1] <= q[1] < solo[3]]
    E["plaza"] = plaza(ciudad)
    E["suelo"] = np.load(trabajo / "abierto.npy", mmap_mode="r")
    E["bocas"] = puentes.bocas(E["obra"])
    E["vegetacion"] = np.load(trabajo / "vegetacion.npy", mmap_mode="r")
    varios = get_context("fork")
    t = time.time()
    relieve_hecho = trabajo / "jugable.npy"
    if repite and relieve_hecho.exists():
        h = np.load(relieve_hecho)
    else:
        with ProcessPoolExecutor(HILOS, mp_context=varios) as p:
            trozos = dict(p.map(uno, lista, chunksize=8))
        h = np.array(E["suelo"], np.float32)
        for q in lista:
            i, j = int((q[1] * T - mosaico.Z0) / 2), int((q[0] * T - mosaico.X0) / 2)
            h[i : i + 129, j : j + 129] = np.round(relieve.mezcla(trozos, *q), 2)
        del trozos
        puentes.asienta(E["obra"], h)
        if not solo:
            np.save(relieve_hecho, h)
    E["jugable"] = h
    t = dice(f"relieve de {len(lista)} teselas", t)
    with ProcessPoolExecutor(HILOS, mp_context=varios) as p:
        hechas = list(p.map(dos, lista, chunksize=4))
    cuenta = sum(q[3] for q in hechas)
    t = dice(f"teselas: {sum(q[2] for q in hechas) / 1e6:.0f} MB, comprimidas {sum(len(q[1]) for q in hechas) / 1e6:.0f} MB; casas, árboles, mobiliario y tapias: {cuenta.tolist()}", t)
    fondo = costa(h, hechas)
    for f in [*destino.glob("r_*.pal"), *destino.glob("a_*.zst")]:
        f.unlink()
    regiones = {}
    for q in hechas:
        regiones.setdefault((q[0][0] // REGION, q[0][1] // REGION), []).append((q[0], q[1], tesela.alturas(np.array(fondo[int((q[0][1] * T - mosaico.Z0) / 2) :, int((q[0][0] * T - mosaico.X0) / 2) :][:129, :129], float))))
    for r, suyas in sorted(regiones.items()):
        suyas.sort()
        cabeza, sitio = [b"PALM", struct.pack("<H", len(suyas))], 6 + 12 * len(suyas)
        for (x, z), b, _ in suyas:
            cabeza.append(struct.pack("<hhII", x, z, sitio, len(b)))
            sitio += len(b)
        (destino / f"r_{r[0]}_{r[1]}.pal").write_bytes(b"".join(cabeza + [b for _, b, _ in suyas]))
        # Las alturas van aparte: el juego las carga todas al empezar.
        juntas = b"".join(struct.pack("<hh", *q) + a for q, _, a in suyas)
        (destino / f"a_{r[0]}_{r[1]}.zst").write_bytes(zstandard.ZstdCompressor(level=17).compress(juntas))
    red, n, nudos, luces = viario(E["calles"], E["sitios"])
    comprime = zstandard.ZstdCompressor(level=17).compress
    (destino / "viario.zst").write_bytes(comprime(red))
    (destino / "lejos.zst").write_bytes(comprime(lejos()))
    tableros = puentes.tableros(E["obra"], E["calles"] + E["obra"].trenes, h)
    (destino / "puentes.zst").write_bytes(comprime(puentes.escribe(tableros)))
    (destino / "tuneles.toml").write_text(puentes.pasos(E["obra"], h))
    print(f"tableros: {len(tableros)}, pilas: {sum(len(q['pilas']) for q in tableros)}, túneles: {len(E['obra'].tuneles)}", flush=True)
    print(f"viario: {n} tramos, {nudos} nudos, {luces} con semáforo", flush=True)
    if not LA_PLAZA:
        dice(f"escrito en {destino}", t)
        return
    i, j = int((LA_PLAZA[1] * T - mosaico.Z0) / 2), int((LA_PLAZA[0] * T - mosaico.X0) / 2)
    filas = ",\n".join("    [" + ", ".join(f"{v:.2f}" for v in f) + "]" for f in h[i : i + 129, j : j + 129])
    (destino / "relief.toml").write_text(
        f"# Altura del suelo de {marco.NOMBRE_PLAZA} (docs/CIUDADES.md, apartado 3). Escrito por\n"
        "# tools/ciudades/municipio/genera.py a partir del MDT de 2 m del IGN (CC BY 4.0 scne.es): no se edita a mano.\n"
        "# El resto del municipio lleva el suyo en territorio/.\n\n"
        f"at = [{LA_PLAZA[0] * T:.1f}, {LA_PLAZA[1] * T:.1f}]\ncell = 2.0\nheights = [\n{filas},\n]\n")
    dice(f"escrito en {destino}", t)


if __name__ == "__main__":
    main()
