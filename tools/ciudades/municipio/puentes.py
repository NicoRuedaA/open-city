"""Puentes, pasos elevados y túneles.

El IGN da la altura de cada punto del eje de las calles. Donde dos se cruzan sin nudo y a distinta altura,
la de abajo se queda en el suelo y la de arriba pasa por un tablero:

- El relieve del IGN tapa el hueco (sigue la calle de arriba). Aquí se abre, con un talud a cada lado.
- El tramo de la calle de arriba que se queda sin suelo se separa del resto (`Calle.alto`): no allana el
  terreno ni se pinta en él, va en el tablero.
- Donde la de abajo va muy hondo no se abre nada: es un túnel, con sus dos bocas.
"""
import json
import struct
from dataclasses import replace

import numpy as np
import shapely
import shapely.ops
from scipy import ndimage
from scipy.cluster.hierarchy import fcluster, linkage

import lee
import marco
import mosaico

# Alto libre bajo el tablero, grueso del tablero y diferencia mínima para que sean dos alturas (m).
GALIBO = 4.4
# Metros en los que el tablero se amolda al suelo de la boca.
REPARTO = 10.0
CANTO = 0.7
SALTO = 3.0
# Más hondo que esto, túnel.
HONDO = 12.0
# Lo que sube el talud por metro, y lo que se apoya el tablero en tierra firme a cada punta.
TALUD = 1.5
APOYO = 3.0
CERCA = 60.0
# Acera o arcén del tablero a cada lado de la calzada, sin contarla.
BORDE = 1.0
# Alturas de relleno que trae el dato donde no la sabe.
RELLENO = (90.319, 1.458)


def perfiles(datos, capa):
    """{identificador: [(eje en el plano, metros desde el principio, altura)]}."""
    salida = {}
    # La primera zona es la del término; en una isla lejana no se buscan puentes.
    for o in json.loads((datos / f"{capa}_{next(iter(marco.ZONAS))}.geojson").read_text())["features"]:
        for g in shapely.get_parts(shapely.from_geojson(json.dumps(o["geometry"]))):
            c = shapely.get_coordinates(g, include_z=True)
            vale = np.isfinite(c[:, 2]) & ~np.isclose(c[:, 2], RELLENO[0]) & ~np.isclose(c[:, 2], RELLENO[1])
            if len(c) < 2 or vale.sum() < 2:
                continue
            xy = marco.al_juego(np.c_[lee.UTM.transform(c[:, 0], c[:, 1])])
            s = np.r_[0, np.cumsum(np.hypot(*np.diff(xy, axis=0).T))]
            salida.setdefault(o["id"], []).append((shapely.LineString(xy), s[vale], c[vale, 2]))
    return salida


def altura(h, p):
    u, v = (p[:, 0] - mosaico.X0) / 2, (p[:, 1] - mosaico.Z0) / 2
    j, i = np.clip(u.astype(int), 0, h.shape[1] - 2), np.clip(v.astype(int), 0, h.shape[0] - 2)
    a, b = u - j, v - i
    return (h[i, j] * (1 - a) + h[i, j + 1] * a) * (1 - b) + (h[i + 1, j] * (1 - a) + h[i + 1, j + 1] * a) * b


def normales(l, s):
    a = shapely.get_coordinates(shapely.line_interpolate_point(l, np.maximum(s - 1, 0)))
    b = shapely.get_coordinates(shapely.line_interpolate_point(l, np.minimum(s + 1, l.length)))
    t = b - a
    t /= np.maximum(np.hypot(t[:, 0], t[:, 1])[:, None], 1e-9)
    return np.c_[-t[:, 1], t[:, 0]]


class Via:
    """Una calle (o una vía de tren) con su altura cada metro."""

    def __init__(self, c, tramos, suelo):
        self.c, self.l = c, c.linea
        self.s = np.linspace(0, self.l.length, max(2, int(self.l.length) + 1))
        q = shapely.line_interpolate_point(self.l, self.s)
        self.p = shapely.get_coordinates(q)
        medio = q[len(q) // 2]
        l, cum, z = min(tramos, key=lambda t: t[0].distance(medio))
        self.z = np.interp(shapely.line_locate_point(l, q), cum, z)
        self.mdt = altura(suelo, self.p).astype(float)
        self.media = max(c.izq, c.der)
        # Lo que se separa el dato del relieve donde la calle va por el suelo.
        e = self.z - self.mdt
        cerca = np.abs(e) < 1.2
        self.z = self.z - (np.median(e[cerca]) if cerca.sum() > 5 else 0.0)
        self.cruces = []  # (metro, si va por arriba)

    def en(self, q):
        return float(np.interp(self.l.project(q), self.s, self.z))

    def abajo(self, s):
        """En cada metro, si manda un cruce en el que va por debajo."""
        if not self.cruces:
            return np.zeros(len(s), bool)
        d = np.abs(s[:, None] - np.array([k for k, _ in self.cruces]))
        return ~np.array([a for _, a in self.cruces])[d.argmin(1)]


def escalon(v, q):
    """Lo que da de sí el relieve en 4 m, siguiendo la vía cerca de `q`."""
    i = int(np.argmin(np.abs(v.s - v.l.project(q))))
    h = v.mdt[max(i - 28, 0) : i + 29]
    return np.abs(h[4:] - h[:-4]).max() if len(h) > 12 else 9.0


def corrige(a, b, q):
    """En unos pocos puentes el dato trae la altura de punta a punta, sin lo que sube entre medias. El relieve
    sí la tiene, porque sigue la calle de arriba: la que pasa por él sin escalones va por arriba, y la que da
    con dos, por abajo."""
    k = [int(np.argmin(np.abs(v.s - v.l.project(q)))) for v in (a, b)]
    if max(a.z[k[0]] - a.mdt[k[0]], b.z[k[1]] - b.mdt[k[1]]) > -1.5:
        return
    salto = [escalon(v, q) for v in (a, b)]
    arriba = int(salto[1] < salto[0])
    if min(salto) > 1.3 or max(salto) < 1.8:
        return
    v, i = (a, b)[arriba], k[arriba]
    hondo = v.mdt - v.z > 0.4
    i0 = i1 = i
    while i0 > 0 and hondo[i0 - 1]:
        i0 -= 1
    while i1 < len(v.s) - 1 and hondo[i1 + 1]:
        i1 += 1
    h = np.convolve(np.pad(v.mdt, 4, mode="edge"), np.ones(9) / 9, "valid")
    v.z[i0 : i1 + 1] = h[i0 : i1 + 1]


def escondido(a, b, q, nudo):
    """Pasos inferiores que el dato da casi a nivel: la de abajo trae la altura del tablero que la tapa. Se nota
    en el relieve, que a ella le pone una joroba y a la de arriba no. Le devuelve su altura. Solo se busca donde
    un cruce a nivel no puede ser: en las autovías."""
    if "tren" in (a.c.forma, b.c.forma) or a.c.forma == b.c.forma or not {"freeway", "dualCarriageway"} & {a.c.forma, b.c.forma}:
        return False
    pistas = [pista(v, q, nudo) for v in (a, b)]
    salto = [np.abs(h[4:] - h[:-4]).max() if len(h) > 24 else 9.0 for h in (np.array([v.mdt[i] for v, i in p]) for p, _ in pistas)]
    (p, k), v = pistas[int(salto[1] > salto[0])], (a, b)[int(salto[1] > salto[0])]
    if min(salto) > 1.3 or max(salto) < 1.8 or max(salto) == 9.0 or v.c.forma not in ("freeway", "dualCarriageway") and "freeway" not in (a.c.forma, b.c.forma):
        return False
    return baja(p, k)


def baja(p, k):
    """Quita a una calle de abajo la joroba que tiene en el metro `k` de su pista `p`."""
    # A cada lado, lo más bajo: ya fuera del tablero y sin llegar al siguiente.
    h = np.array([v.mdt[i] for v, i in p])
    if k < 12 or k + 12 >= len(h):
        return False
    i, j = int(np.argmin(h[: k - 9])), k + 10 + int(np.argmin(h[k + 10 :]))
    base = np.linspace(h[i], h[j], j - i + 1)
    if h[k] - base[k - i] < 1.8:
        return False
    for (o, m), y in zip(p[i : j + 1], base):
        o.z[m] = min(o.z[m], y)
    return True


def pegadas(casi, salida, vias, nudo):
    """Los carriles de salida pegados a una autovía que ya pasa por debajo de un puente, y que el dato da a la
    altura del puente: pasan por debajo también."""
    for i, j, q in casi:
        for r, arriba, abajo in salida[:]:
            if arriba not in (i, j) or q.distance(r) > 25:
                continue
            k = j if arriba == i else i
            if k == abajo or "tren" in (vias[k].c.forma, vias[abajo].c.forma):
                continue
            rumbo = [normales(v.l, np.array([v.l.project(p)]))[0] for v, p in ((vias[k], q), (vias[abajo], r))]
            if abs(rumbo[0] @ rumbo[1]) > 0.9 and escalon(vias[k], q) > 1.8 and baja(*pista(vias[k], q, nudo)):
                salida.append((q, arriba, k))
                break


def pista(v, q, nudo, largo=75):
    """Los puntos (vía, metro) de `v` alrededor de `q`, siguiendo de frente por la calle en la que continúa."""
    k = int(np.argmin(np.abs(v.s - v.l.project(q))))
    lados = []
    for paso in (-1, 1):
        o, i, lado = v, k, []
        while len(lado) < largo:
            if 0 <= i + paso < len(o.s):
                i += paso
                lado.append((o, i))
                continue
            rumbo = o.p[i] - o.p[max(0, min(len(o.p) - 1, i - 6 * paso))]
            mejor = None
            for w, e in nudo.get(tuple(np.round(o.p[i]).astype(int)), ()):
                if w is o or len(w.p) < 3 or w.c.forma != v.c.forma:
                    continue
                r = w.p[min(6, len(w.p) - 1)] - w.p[0] if e == 0 else w.p[max(-7, -len(w.p))] - w.p[-1]
                c = rumbo @ r / max(np.hypot(*rumbo) * np.hypot(*r), 1e-6)
                if c > 0.85 and (mejor is None or c > mejor[0]):
                    mejor = (c, w, e)
            if mejor is None:
                break
            _, o, e = mejor
            i, paso = e, 1 if e == 0 else -1
            lado.append((o, i))
        lados.append(lado)
    return lados[0][::-1] + [(v, k)] + lados[1], len(lados[0])


def endereza(v):
    """Lo mismo que `corrige`, en las calles que no cruzan ningún puente: si el dato las hunde y el relieve va
    seguido, vale el relieve. Con un escalón se dejan: son las que pasan por debajo."""
    for i, j in rachas((v.mdt - v.z > 1.0) & (v.mdt - v.z < HONDO)):
        h = v.mdt[max(i - 4, 0) : j + 5]
        if len(h) > 4 and j - i > 0.6 * len(v.s) and np.abs(h[4:] - h[:-4]).max() < 1.3:
            v.z[i : j + 1] = v.mdt[i : j + 1]


def viaducto(v):
    """Un viaducto largo que el dato da a ras de tierra: el relieve lo tiene casi entero, salvo algún hueco
    donde se le coló lo de debajo. Vale el relieve, con los huecos tapados."""
    hondo = v.mdt - v.z
    if len(v.s) < 150 or np.median(hondo) < 4 or hondo.max() > HONDO:
        return False
    h = ndimage.uniform_filter1d(ndimage.grey_closing(v.mdt, 45, mode="nearest"), 15, mode="nearest")
    v.z = np.where(hondo > 1.0, h, v.z) if hondo[[0, -1]].max() < 1.0 else h
    return True


def cruces(vias):
    """Puntos en los que una calle pasa por encima de otra: (punto, la de arriba, la de abajo)."""
    l = np.array([v.l for v in vias])
    a, b = shapely.STRtree(l).query(l, predicate="intersects")
    a, b = a[a < b], b[a < b]
    salida, raros, casi, nudo = [], [], [], {}
    for v in vias:
        for s in (0, len(v.p) - 1):
            nudo.setdefault(tuple(np.round(v.p[s]).astype(int)), []).append((v, s))
    for i, j, p in zip(a, b, shapely.intersection(l[a], l[b])):
        for q in shapely.get_parts(p):
            if q.geom_type != "Point" or any(min(l[k].project(q), l[k].length - l[k].project(q)) < 0.5 for k in (i, j)):
                continue
            corrige(vias[i], vias[j], q)
            zi, zj = vias[i].en(q), vias[j].en(q)
            if abs(zi - zj) < SALTO:
                if not escondido(vias[i], vias[j], q, nudo):
                    casi.append((i, j, q))
                    continue
                zi, zj = vias[i].en(q), vias[j].en(q)
            h = float(np.interp(l[i].project(q), vias[i].s, vias[i].mdt))
            arriba, abajo = (i, j) if zi > zj else (j, i)
            if max(zi, zj) - h > 20 or min(zi, zj) - h < -30 or max(zi, zj) - h < -4:
                raros.append((round(q.x), round(q.y), round(max(zi, zj) - h, 1), round(min(zi, zj) - h, 1), vias[arriba].c.id, vias[abajo].c.id))
                continue
            if vias[abajo].c.forma == "tren" and escalon(vias[abajo], q) < 1.3:
                continue  # el metro: va bajo tierra y no se ve
            salida.append((q, arriba, abajo))
    pegadas(casi, salida, vias, nudo)
    return salida, raros


def suave(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


class Obra:
    """Lo que hay que saber para el resto del mapa."""

    def __init__(self):
        self.sitios = np.zeros((0, 2))
        self.tuneles = []
        self.tableros = []
        self.informe = []


def tuneles(vias, x, obra):
    """Los cruces en los que la de abajo va muy honda: se marca el tramo de una boca a la otra."""
    quedan, hechas = [], {}
    for q, a, b in x:
        v = vias[b]
        k = int(np.argmin(np.abs(v.s - v.l.project(q))))
        if v.mdt[k] - v.z[k] < HONDO:
            quedan.append((q, a, b))
            continue
        if b in hechas:
            continue
        hondo = v.mdt - v.z
        i, j = k, k
        while i > 0 and hondo[i - 1] > 0.15:
            i -= 1
        while j < len(v.s) - 1 and hondo[j + 1] > 0.15:
            j += 1
        # El techo, donde cabe entero bajo tierra.
        c0, c1 = i, j
        while hondo[c0] < 6.2:
            c0 += 1
        while hondo[c1] < 6.2:
            c1 -= 1
        hechas[b] = (v.s[i], v.s[j], v.s[c0], v.s[c1])
        obra.informe.append(f"túnel de {v.s[j] - v.s[i]:.0f} m en ({q.x:.0f}, {q.y:.0f}), {hondo[k]:.0f} m bajo tierra")
    return quedan, hechas


def abre(vias, x, suelo, obra):
    """Abre el relieve bajo los puentes y dice qué tramos quedan en el aire: {vía: [(de, a)]}."""
    nudo = {}
    con = {k for _, a, b in x for k in (a, b)}
    for k, v in enumerate(vias):
        if k not in con:
            endereza(v)
        for s in (0, len(v.p) - 1):
            nudo.setdefault(tuple(np.round(v.p[s]).astype(int)), []).append((k, s))
    arbol = shapely.STRtree(np.array([v.l for v in vias]))
    for q, a, b in x:
        vias[a].cruces.append((vias[a].l.project(q), True))
        vias[b].cruces.append((vias[b].l.project(q), False))
    pts = np.array([(q.x, q.y) for q, _, _ in x])
    obra.sitios = pts
    grupo = fcluster(linkage(pts, "single"), 45, "distance") if len(pts) > 1 else np.ones(len(pts), int)
    original = suelo.copy()
    aire, grupos = {}, []
    # A qué altura se ha dejado cada calle de abajo, metro a metro.
    nivel = [np.where(v.abajo(v.s), np.minimum(v.z, v.mdt), v.z) for v in vias]
    for g in np.unique(grupo):
        suyos = [c for c, k in zip(x, grupo) if k == g]
        nube = shapely.MultiPoint([c[0] for c in suyos])
        cerca = [int(k) for k in arbol.query(nube, predicate="dwithin", distance=CERCA)]
        arriba = {a for _, a, _ in suyos}
        # Lo que hay que bajar la calle de abajo para que quepa un autobús.
        falta = [(c[2], c[0], max(0.0, GALIBO + CANTO - (vias[c[1]].en(c[0]) - vias[c[2]].en(c[0])))) for c in suyos]
        bajas = [k for k in cerca if any(not alto for _, alto in vias[k].cruces)]
        # También las que siguen a las de abajo, si salen de ellas a su altura: por qué punta.
        siguen = {}
        for k in list(bajas):
            for s in (0, len(vias[k].p) - 1):
                if not vias[k].abajo(vias[k].s[[s]])[0]:
                    continue
                for o, t in nudo.get(tuple(np.round(vias[k].p[s]).astype(int)), ()):
                    if o not in bajas and not vias[o].cruces and abs(vias[o].z[t] - vias[k].z[s]) < 1:
                        bajas.append(o)
                        siguen[o] = (t, k)
        sx, sy, sm = [], [], []
        for k in bajas:
            v = vias[k]
            d = shapely.distance(nube, shapely.points(v.p))
            m = d < CERCA
            if v.cruces:
                # Cada una abre los cruces por los que pasa ella, no los de al lado.
                suyos_b = [c[0] for c in suyos if c[2] == k]
                m &= v.abajo(v.s) & (shapely.distance(shapely.MultiPoint(suyos_b), shapely.points(v.p)) < CERCA) if suyos_b else False
            if k in siguen:
                # Solo lo que sigue al nudo: la otra punta puede subir hasta la calle de arriba.
                m = np.logical_and.accumulate(m) if siguen[k][0] == 0 else np.logical_and.accumulate(m[::-1])[::-1]
            if not m.any():
                continue
            y = v.z[m].copy()
            # Cada una, por sus propios cruces; la que solo sigue, por los de la calle a la que sigue.
            y -= np.max([np.zeros(m.sum())] + [f * suave((CERCA - np.hypot(v.p[m, 0] - q.x, v.p[m, 1] - q.y)) / (CERCA - 12)) for b, q, f in falta if b == (siguen[k][1] if k in siguen else k)], axis=0)
            nivel[k][m] = np.minimum(nivel[k][m], y)
            sx.append(v.p[m]), sy.append(y), sm.append(np.full(m.sum(), v.media + 1.2))
        sx, sy, sm = np.concatenate(sx), np.concatenate(sy), np.concatenate(sm)
        x0, z0, x1, z1 = nube.buffer(CERCA).bounds
        i0, j0 = int((z0 - mosaico.Z0) / 2), int((x0 - mosaico.X0) / 2)
        i1, j1 = int((z1 - mosaico.Z0) / 2) + 1, int((x1 - mosaico.X0) / 2) + 1
        gx, gz = np.meshgrid(mosaico.X0 + np.arange(j0, j1) * 2, mosaico.Z0 + np.arange(i0, i1) * 2)
        n = np.c_[gx.ravel(), gz.ravel()].astype(float)
        techo, dentro = np.full(len(n), np.inf), np.zeros(len(n), bool)
        for a in range(0, len(n), 4000):
            d = np.hypot(n[a : a + 4000, None, 0] - sx[:, 0], n[a : a + 4000, None, 1] - sx[:, 1]) - sm
            techo[a : a + 4000] = (sy + TALUD * np.maximum(d, 0)).min(1)
            dentro[a : a + 4000] = (d <= 0).any(1)
        # Fuera del puente manda el relieve de verdad, con sus muros y sus taludes.
        bajo = np.zeros(len(n), bool)
        for k in arriba:
            v = vias[k]
            m = (shapely.distance(nube, shapely.points(v.p)) < CERCA) & ~v.abajo(v.s)
            if m.sum() > 1:
                bajo |= shapely.dwithin(shapely.points(n), shapely.LineString(v.p[m]), v.media + 6)
        antes = suelo[i0:i1, j0:j1].copy()
        h = antes.ravel()
        nuevo = np.where(bajo | dentro, np.minimum(h, techo), h).reshape(antes.shape)
        suelo[i0:i1, j0:j1] = nuevo
        grupos.append((nube, cerca, arriba, bajas))
    # Con todo abierto: lo que abre un puente puede dejar en el aire el arranque del de al lado.
    for nube, cerca, arriba, bajas in grupos:
        for k in cerca:
            v = vias[k]
            d = shapely.distance(nube, shapely.points(v.p))
            m = d < CERCA
            if k in bajas and not v.cruces or not m.any():
                continue
            r = normales(v.l, v.s)
            hueco, minimo = np.zeros(len(v.s)), np.full(len(v.s), np.inf)
            for lado in (-1, -0.5, 0, 0.5, 1):
                p = v.p + r * lado * (v.media + BORDE)
                ahora = altura(suelo, p)
                hueco = np.maximum(hueco, altura(original, p) - ahora)
                minimo = np.minimum(minimo, ahora)
            sube = np.zeros(len(v.s), bool)
            if k in arriba:
                sube = (v.z - v.mdt > 1.2) & (d < 45)
            # También la que va por debajo de una puede quedar en el aire sobre otra: en un nudo de tres pisos.
            m &= ((hueco > 0.5) & (nivel[k] - minimo > 0.8)) | sube
            tramo = aire.setdefault(k, [])
            for i, j in rachas(m):
                # Un hueco de nada junto al talud no es un puente.
                if (nivel[k] - minimo)[i : j + 1].max() > 2.0:
                    tramo.append([v.s[i] - APOYO, v.s[j] + APOYO])
    for k in aire:
        vias[k].z = nivel[k]
    # Lo que se sale de una calle sigue por las que nacen donde ella acaba.
    for k in list(aire):
        v = vias[k]
        for t in aire[k]:
            for s, sobra in ((0, -t[0]), (len(v.p) - 1, t[1] - v.l.length)):
                if sobra <= 0:
                    continue
                for o, e in nudo.get(tuple(np.round(v.p[s]).astype(int)), ()):
                    if o != k and abs(vias[o].z[e] - v.z[s]) < 1.5:
                        largo = vias[o].l.length
                        aire.setdefault(o, []).append([0.0, max(sobra, 1.0)] if e == 0 else [largo - max(sobra, 1.0), largo])
    aire = {k: junta(t, vias[k].l.length) for k, t in aire.items() if t}
    # Donde se juntan dos tableros manda el que cruza por encima; el otro solo asoma.
    for k, tramos in aire.items():
        v = vias[k]
        for s in (0, len(v.p) - 1):
            for o, e in nudo.get(tuple(np.round(v.p[s]).astype(int)), ()):
                d = vias[o].z[e] - v.z[s]
                if o in aire and o in con and k not in con and 0.3 < abs(d) < 3.5:
                    v.z += d * suave(1 - np.abs(v.s - v.s[s]) / 20)
    # El tablero acaba a la altura del suelo que lo espera, aunque el dato diga un metro más o menos.
    for k, tramos in aire.items():
        v = vias[k]
        for a, b in tramos:
            p = shapely.get_coordinates(shapely.line_interpolate_point(v.l, [a, b]))
            y, antes = altura(suelo, p), altura(original, p)
            e = np.where((np.abs(y - antes) < 0.3) & (np.abs(y - np.interp([a, b], v.s, v.z)) < 3.0), y - np.interp([a, b], v.s, v.z), 0.0)
            m = (v.s >= a - 1) & (v.s <= b + 1)
            v.z[m] += np.interp(v.s[m], [a, b], e)
    return aire


def bocas(obra):
    """Por dónde se entra a cada puente desde el suelo: punto, dirección hacia fuera, media anchura, altura
    del tablero ahí y lo que sube por metro hacia fuera."""
    puntas = {}
    for c in obra.altas:
        for k in (0, -1):
            puntas.setdefault(tuple(np.round(c.linea.coords[k], 1)), []).append(c)
    salida = []
    for c in obra.altas:
        for k, s, dentro in ((0, 0.0, 3.0), (-1, c.linea.length, c.linea.length - 3.0)):
            q = np.array(c.linea.coords[k])
            if c.linea.length < 4 or len(puntas[tuple(np.round(q, 1))]) > 1:
                continue
            fuera = q - shapely.get_coordinates(c.linea.interpolate(dentro))[0]
            s0 = c.via.l.project(shapely.Point(c.linea.coords[0]))
            y, y_dentro = np.interp([s0 + s, s0 + dentro], c.via.s, c.via.z)
            salida.append((q, fuera / max(np.hypot(*fuera), 1e-9), max(c.izq, c.der), float(y), float(np.clip((y - y_dentro) / 3, -0.12, 0.12))))
    return salida


def asienta(obra, h):
    """Baja el suelo que asoma por encima de un tablero. En las bocas no: ahí van a la misma altura."""
    entradas = bocas(obra)
    juntas = shapely.STRtree(np.array([shapely.LineString([q - (-d[1] * a, d[0] * a), q + (-d[1] * a, d[0] * a)]) for q, d, a, _, _ in entradas]))
    for c in obra.altas:
        x0, z0, x1, z1 = c.placa.bounds
        i0, i1, j0, j1 = int((z0 - mosaico.Z0) / 2), int((z1 - mosaico.Z0) / 2) + 2, int((x0 - mosaico.X0) / 2), int((x1 - mosaico.X0) / 2) + 2
        gx, gz = np.meshgrid(mosaico.X0 + np.arange(j0, j1) * 2.0, mosaico.Z0 + np.arange(i0, i1) * 2.0)
        p = shapely.points(gx.ravel(), gz.ravel())
        dentro = shapely.dwithin(p, c.placa, 0.6)
        lejos = np.full(len(p), np.inf)
        (k, _), d = juntas.query_nearest(p, return_distance=True, all_matches=False)
        lejos[k] = d
        s = shapely.line_locate_point(c.linea, p) + c.via.l.project(shapely.Point(c.linea.coords[0]))
        techo = np.interp(s, c.via.s, c.via.z) - np.clip(lejos * 0.12, 0.02, 0.45)
        trozo = h[i0:i1, j0:j1]
        h[i0:i1, j0:j1] = np.where(dentro.reshape(trozo.shape), np.minimum(trozo, techo.reshape(trozo.shape)), trozo)


def rachas(m):
    b = np.r_[False, m, False]
    return list(zip(np.flatnonzero(b[1:] & ~b[:-1]), np.flatnonzero(~b[1:] & b[:-1]) - 1))


def junta(tramos, largo):
    """Une los tramos que casi se tocan; un resto muy corto de calle no merece quedarse suelto."""
    salida = []
    for a, b in sorted(tramos):
        a, b = (0.0 if a < 4 else a), (largo if b > largo - 4 else b)
        if salida and a < salida[-1][1] + 8:
            salida[-1][1] = max(salida[-1][1], b)
        else:
            salida.append([a, b])
    return salida


def parte(c, cortes):
    """Los trozos de una calle: [(calle, si es de los elegidos)]."""
    salida, s = [], 0.0
    for a, b in [*cortes, (c.linea.length, c.linea.length)]:
        for u, w, alto in ((s, a, False), (a, b, True)):
            if w - u > 0.05:
                l = shapely.ops.substring(c.linea, u, w)
                salida.append((replace(c, id=f"{c.id}~{len(salida)}", linea=l), alto))
        s = b
    return salida


def aplica(calles, trenes, ign, suelo):
    """Busca los puentes y los túneles, abre `suelo` y parte las calles. `trenes`: vías al aire, como calles."""
    obra = Obra()
    alturas_de = {**perfiles(ign, "roadlink"), **perfiles(ign, "railwaylink")}
    vias = []
    for c in [*calles, *trenes]:
        c.alto = c.bajo = c.tunel = False
        t = alturas_de.get(c.id.split("/")[0])
        if t and (c.asfalto or c.forma == "tren") and c.linea.length > 1:
            vias.append(Via(c, t, suelo))
    obra.informe += [f"viaducto rehecho: {v.c.id}" for v in vias if viaducto(v)]
    x, raros = cruces(vias)
    obra.informe += [f"cruce sin arreglo claro en {r}" for r in raros]
    x, hondas = tuneles(vias, x, obra)
    aire = abre(vias, x, suelo, obra)
    cambia = {}
    for k, v in enumerate(vias):
        if k in aire:
            trozos = parte(v.c, aire[k])
        elif k in hondas:
            trozos = parte(v.c, [hondas[k][:2]])
        else:
            continue
        for c, elegido in trozos:
            c.bajo, c.alto, c.tunel = False, elegido and k in aire, elegido and k in hondas
            if elegido:
                c.via = v
        cambia[id(v.c)] = [c for c, _ in trozos]
        if k in hondas:
            obra.tuneles.append((next(c for c, e in trozos if e), v, hondas[k]))
    nuevas = [t for c in calles for t in cambia.get(id(c), [c])]
    via_tren = [t for c in trenes for t in cambia.get(id(c), [c])]
    # Las vías que se dibujan en el suelo: ni las del metro ni las que van por un tablero.
    obra.vias = []
    for v in vias:
        if v.c.forma == "tren":
            suelto = v.z - v.mdt > -2.5
            for s, _ in v.cruces:
                suelto |= np.abs(v.s - s) < 40
            for a, b in aire.get(vias.index(v), ()):
                suelto &= ~((v.s > a) & (v.s < b))
            obra.vias += [shapely.LineString(v.p[i : j + 1]) for i, j in rachas(suelto) if j - i > 5]
    altas = [c for c in nuevas + via_tren if c.alto]
    # El firme de cada tablero y, alrededor, su acera o su arcén.
    for c in altas:
        c.firme = franja(c, 0.0)
        c.placa = franja(c, BORDE if not c.urbana else 1.8)
    if altas:
        arbol = shapely.STRtree(np.array([c.placa for c in altas]))
        for c in altas:
            encima = [altas[j] for j in arbol.query(c.linea, predicate="crosses")]
            c.bajo = any(t.linea.crosses(c.linea) and t.via.en(q := t.linea.intersection(c.linea).centroid) > c.via.en(q) + 2 for t in encima if t is not c)
        for c in nuevas:
            if not c.alto and c.asfalto and len(arbol.query(c.linea, predicate="crosses")):
                # Tocar la punta de su propio tablero no es pasar por debajo.
                toca = [altas[j] for j in arbol.query(c.linea, predicate="crosses")]
                c.bajo = any(shapely.intersection(c.linea, t.placa).length > 2 and c.linea.distance(t.linea) > 1e-6 or c.linea.crosses(t.linea) for t in toca)
            c.bajo |= c.tunel
    obra.altas = altas
    return nuevas, via_tren, obra


def franja(c, mas):
    """Banda de una calle de punta a punta, sin pasarse de ellas."""
    l = c.linea
    corre = (c.der - c.izq) / 2
    d = l.offset_curve(corre, join_style="mitre", mitre_limit=2) if abs(corre) > 0.05 else l
    d = d if d.geom_type == "LineString" and d.length > 0.6 * l.length else l
    return d.buffer((c.izq + c.der) / 2 + mas, cap_style="flat", join_style="round", quad_segs=4)


def quita(calles, altas):
    """Lo que hay que quitar de las superficies del suelo: donde solo está el tablero."""
    if not altas:
        return shapely.MultiPolygon()
    return shapely.union_all([c.placa for c in altas], grid_size=0.005).difference(shapely.union_all([franja(c, 0.0) for c in calles if c.bajo] or [shapely.Polygon()]))


def grupos(altas):
    """Junta en un tablero los tramos que se tocan a la misma altura."""
    dueno = list(range(len(altas)))

    def raiz(i):
        while dueno[i] != i:
            i = dueno[i]
        return i

    placas = np.array([c.placa for c in altas])
    for i, j in zip(*shapely.STRtree(placas).query(placas, predicate="intersects")):
        if i < j:
            comun = shapely.intersection(placas[i], placas[j])
            q = comun.representative_point() if not comun.is_empty else altas[i].linea.interpolate(0)
            if abs(altas[i].via.en(q) - altas[j].via.en(q)) < 1.2:
                dueno[raiz(i)] = raiz(j)
    salida = {}
    for i, c in enumerate(altas):
        salida.setdefault(raiz(i), []).append(c)
    return list(salida.values())


def muestras(suyas):
    """Puntos con altura de los ejes del tablero y de los primeros metros a los que llega."""
    p, y = [], []
    for c in suyas:
        v = c.via
        a, b = sorted((v.l.project(shapely.Point(c.linea.coords[0])), v.l.project(shapely.Point(c.linea.coords[-1]))))
        m = (v.s >= a - 10) & (v.s <= b + 10)
        p.append(v.p[m]), y.append(v.z[m])
    return np.concatenate(p), np.concatenate(y)


def plano(p, y, q):
    """Altura en `q` siguiendo la pendiente de los puntos `p` de alrededor."""
    salida = np.zeros(len(q))
    for a in range(0, len(q), 500):
        d = q[a : a + 500, None] - p[None]
        w = np.exp(-(d**2).sum(-1) / (2 * 3.5**2)) + 1e-9 * np.exp(-np.sqrt((d**2).sum(-1)) / 30)
        w /= w.sum(1, keepdims=True)
        c = (w[..., None] * p).sum(1)
        m = (w * y).sum(1)
        e = p[None] - c[:, None]
        # Sin puntos hacia un lado, la pendiente hacia ese lado es cero.
        g = np.einsum("nk,nki,nkj->nij", w, e, e) + np.eye(2) * 0.6
        r = np.einsum("nk,nki,nk->ni", w, e, y - m[:, None])
        k = np.linalg.solve(g, r[..., None])[..., 0]
        salida[a : a + 500] = m + (k * (q[a : a + 500] - c)).sum(-1)
    return salida


def malla(g, y_de):
    """Triángulos de una superficie, con su altura. Lo menos alargados que se pueda: uno que fuera de punta
    a punta del puente cortaría la curva del tablero."""
    puntos, orden, n = [], [], 0
    for p in shapely.get_parts(g):
        if p.geom_type != "Polygon" or p.area < 0.02:
            continue
        a = [np.asarray(r.coords)[:-1] for r in (p.exterior, *p.interiors)]
        v = np.concatenate(a)
        cual = {tuple(q): i for i, q in enumerate(v)}
        t = np.array([[cual[tuple(q)] for q in np.asarray(k.exterior.coords)[:3]] for k in shapely.get_parts(shapely.constrained_delaunay_triangles(p))])
        e, f, h = v[t[:, 0]], v[t[:, 1]], v[t[:, 2]]
        s = (f[:, 0] - e[:, 0]) * (h[:, 1] - e[:, 1]) - (f[:, 1] - e[:, 1]) * (h[:, 0] - e[:, 0])
        t = np.where((s > 0)[:, None], t[:, [0, 2, 1]], t)[np.abs(s) > 1e-6]
        puntos.append(v), orden.append(t.astype(np.uint32) + n)
        n += len(v)
    if not puntos:
        return np.zeros((0, 3)), np.zeros((0, 3), np.uint32)
    v = np.concatenate(puntos)
    return np.c_[v[:, 0], y_de(v), v[:, 1]], np.concatenate(orden)


def tableros(obra, calles, suelo):
    """Los tableros con sus alturas, cuando ya está hecho el relieve jugable `suelo`: firme, borde, pintura,
    pretiles y pilas."""
    salida = []
    if not obra.altas:
        return salida
    bajas = [c for c in calles if c.bajo and not c.tunel]
    debajo = shapely.union_all([franja(c, 0.6) for c in bajas]) if bajas else shapely.Polygon()
    puntas = {}
    for c in obra.altas:
        for q in (c.linea.coords[0], c.linea.coords[-1]):
            puntas.setdefault(tuple(np.round(q, 1)), []).append(c)
    for suyas in grupos(obra.altas):
        p, y = muestras(suyas)
        firme = shapely.union_all([c.firme for c in suyas], grid_size=0.005)
        placa = shapely.union_all([c.placa for c in suyas], grid_size=0.005)
        # En los codos entre dos tramos, sin muescas.
        placa = placa.buffer(1.0, join_style="mitre").buffer(-1.0, join_style="mitre")
        firme = firme.buffer(1.0, join_style="mitre").buffer(-1.0, join_style="mitre").intersection(placa)
        placa, firme = (shapely.simplify(shapely.set_precision(g, 0.01), 0.02) for g in (placa, firme))
        # Las bocas: donde el tablero se apoya y la calle sigue por el suelo.
        bocas = []
        for c in suyas:
            for k, s in ((0, 0.0), (-1, c.linea.length)):
                if len(puntas[tuple(np.round(c.linea.coords[k], 1))]) > 1:
                    continue
                q = np.array(c.linea.coords[k])
                r = normales(c.linea, np.array([s]))[0]
                l = shapely.LineString([q - r * (c.izq + 3), q + r * (c.der + 3)])
                bocas.append(l.intersection(c.placa.buffer(0.05)))
        boca = shapely.union_all(bocas) if bocas else shapely.LineString()

        def alto(v):
            h = plano(p, y, v)
            if boca.is_empty:
                return h
            # Lo que le falta al tablero en el punto de la boca que le queda más cerca, repartido hacia dentro.
            q = shapely.points(v)
            borde = shapely.get_coordinates(shapely.line_interpolate_point(shapely.shortest_line(q, boca), 1.0, normalized=True))
            return h + suave(1 - shapely.distance(q, boca) / REPARTO) * (altura(suelo, borde) + 0.015 - plano(p, y, borde))

        firme_, placa_ = shapely.segmentize(firme, 3.0), shapely.segmentize(placa, 3.0)
        borde = placa_.difference(firme_)
        pinta = [g for c in suyas for g in getattr(c, "pintura", ())]
        capas = [malla(firme_, alto), malla(borde, alto), malla(shapely.segmentize(shapely.union_all(pinta).intersection(firme), 3.0), alto) if pinta else malla(shapely.MultiPolygon(), alto)]
        pretil, estribo = [], []
        # Donde una calle sale del tablero por un lado y fuera está el suelo a su altura, tampoco hay pretil.
        salen = [franja(c, -0.3) for c in calles if c.coches and c.asfalto and not c.tunel and c.linea.distance(placa) < 12]
        salen = shapely.union_all(salen) if salen else shapely.Polygon()
        for g in shapely.get_parts(placa_):
            for r in (g.exterior, *g.interiors):
                v = np.asarray(r.coords)
                fuera = r.is_ccw == (r is g.exterior)
                v = v if fuera else v[::-1]
                h = alto(v)
                medio = shapely.points((v[:-1] + v[1:]) / 2)
                en_boca = shapely.distance(medio, boca) < 0.3 if not boca.is_empty else np.zeros(len(medio), bool)
                if not salen.is_empty:
                    d = np.diff(v, axis=0)
                    afuera = (v[:-1] + v[1:]) / 2 + np.c_[d[:, 1], -d[:, 0]] / np.maximum(np.hypot(*d.T), 1e-6)[:, None] * 0.8
                    en_boca |= shapely.contains(salen, medio) & (np.abs(altura(suelo, afuera) - (h[:-1] + h[1:]) / 2) < 0.6)
                for i in range(len(v) - 1):
                    (estribo if en_boca[i] else pretil).append((v[i, 0], h[i], v[i, 1], v[i + 1, 0], h[i + 1], v[i + 1, 1]))
        pilas = []
        for c in suyas:
            s = np.arange(5.0, c.linea.length - 5.0, 0.5)
            if not len(s):
                continue
            q = shapely.line_interpolate_point(c.linea, s)
            v = shapely.get_coordinates(q)
            hueco = alto(v) - altura(suelo, v)
            vale = (shapely.distance(q, debajo) > 0.7) & (hueco > 3.0)
            ultimo = -99.0
            for i, j in rachas(vale):
                k = (i + j) // 2
                if s[k] - ultimo > 9 and (s[j] - s[i] < 30):
                    pilas.append((*v[k], altura(suelo, v[[k]])[0] - 1.0, alto(v[[k]])[0] - CANTO, *normales(c.linea, s[[k]])[0], (c.izq + c.der) / 2 * 0.7))
                    ultimo = s[k]
        salida.append({"tren": all(c.forma == "tren" for c in suyas), "capas": capas, "pretil": pretil, "estribo": estribo, "pilas": pilas, "firme": firme, "placa": placa})
    return salida


def escribe(lista):
    s = [struct.pack("<BfI", 1, CANTO, len(lista))]
    for t in lista:
        s.append(struct.pack("<B", t["tren"]))
        for v, f in t["capas"]:
            s.append(struct.pack("<II", len(v), len(f)) + v.astype("<f4").tobytes() + f.astype("<u4").tobytes())
        for n in ("pretil", "estribo"):
            s.append(struct.pack("<I", len(t[n])) + np.asarray(t[n], "<f4").tobytes())
        s.append(struct.pack("<I", len(t["pilas"])) + np.asarray(t["pilas"], "<f4").tobytes())
    return b"".join(s)


def pasos(obra, suelo):
    """Los túneles, como los pasos inferiores hechos a mano (`city_proto::underpass`), para `tuneles.toml`."""
    s = ["# Túneles del municipio. Los escribe tools/ciudades/municipio/genera.py: no se edita a mano.\n"]
    for n, (c, v, (a, b, c0, c1)) in enumerate(obra.tuneles):
        corre, medio = (c.der - c.izq) / 2, (c.izq + c.der) / 2 + 1.2

        def tapado(m):
            """¿Cabe el techo (5,2 m de paso y 0,3 de losa) bajo el terreno, a todo lo ancho?"""
            lado = np.array([-1.0, -0.5, 0.0, 0.5, 1.0])[:, None] * medio + corre
            q = shapely.get_coordinates(shapely.line_interpolate_point(v.l, m)) + normales(v.l, np.array([m])) * lado
            return altura(suelo, q).min() > np.interp(m, v.s, v.z) + 5.7

        while not tapado(c0):
            c0 += 0.5
        while not tapado(c1):
            c1 -= 0.5
        corte = np.unique(np.round(np.r_[a, np.linspace(c0, c1, max(2, int((c1 - c0) / 16) + 1)), b], 2))
        q = shapely.get_coordinates(shapely.line_interpolate_point(v.l, corte))
        q = q + normales(v.l, corte) * corre
        y = np.interp(corte, v.s, v.z)
        y[[0, -1]] = altura(suelo, q[[0, -1]])
        eje = ", ".join(f"[{x:.2f}, {z:.2f}, {h:.2f}]" for (x, z), h in zip(q, y))
        s.append(f'\n[[underpass]]\nname = "túnel {n + 1}"\naxis = [{eje}]\nhalf_width = {medio:.2f}\nwalkway = 0.8\ncovered = [1, {len(corte) - 2}]\nclearance = 5.2\n')
    return "".join(s)
