"""El polideportivo: el pabellón, el campo de fútbol, las pistas y la piscina.

El Catastro no da ninguno de sus edificios. Medido sobre la foto aérea del IGN: las plantas, el campo, las pistas, la piscina
y el alto del pabellón y de los focos, por su sombra. Visto en una foto: la cubierta blanca inclinada con su pico, los muros
claros, las rendijas y la fachada de cristal oscuro. A ojo: las gradas, los vestuarios y el bar. Sin letreros.
`s` va del campo de labor a la carretera; `t`, del campo de fútbol al aparcamiento. El centro, el del campo.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

import planta
from obra import Obra, casa, manto, paredes, rect

CLARO = (0.90, 0.85, 0.76)
BLANCO = (0.86, 0.87, 0.87)
OSCURO = (0.10, 0.11, 0.12)
CESPED = (0.105, 0.17, 0.075)
CEMENTO = (0.56, 0.55, 0.52)
CLARISIMO = (0.70, 0.70, 0.68)
ASFALTO = (0.27, 0.27, 0.275)
AZUL = (0.10, 0.25, 0.46)
VERDE = (0.18, 0.31, 0.20)
BARRO = (0.50, 0.26, 0.19)
LINEA = (0.92, 0.92, 0.90)
ALZA = 0.08


def en(i, j):
    """De un punto de la foto aérea (330 m de lado en 1100 puntos, desde (−870, 480)) a los ejes del campo."""
    (x, z), q = planta.sitio("esports")[0], math.radians(planta.sitio("esports")[1])
    x, z = -870 + i * 0.3 - x, 480 + j * 0.3 - z
    return x * math.cos(q) + z * math.sin(q), -x * math.sin(q) + z * math.cos(q)


def zona(*puntos):
    return Polygon([en(*p) for p in puntos])


def raya(o, suelo, puntos, ancho=0.10, color=LINEA, alza=ALZA + 0.035):
    for a, b in zip(puntos[:-1], puntos[1:]):
        manto(o, "rayas@grande", "pintura", shapely.LineString([a, b]).buffer(ancho / 2, cap_style="square"), suelo, alza, color, 4.0, 0.0)


def marco(s0, s1, t0, t1):
    return [(s0, t0), (s1, t0), (s1, t1), (s0, t1), (s0, t0)]


def arco_(s, t, r, a, b, n=16):
    return [(s + r * math.cos(q), t + r * math.sin(q)) for q in np.linspace(math.radians(a), math.radians(b), n)]


def poste(o, s, t, y0, y1, r=0.05, color=(0.80, 0.81, 0.80), que="postes@grande"):
    o.barra(que, "pintura", (s, t, y0), (s, t, y1), r * 2, color)


def valla(o, puntos, suelo, alto, paso=3.0, color=(0.80, 0.81, 0.80), medio=True):
    """Valla de tubo: postes, pasamanos y una barra a media altura."""
    for a, b in zip(puntos[:-1], puntos[1:]):
        a, b = np.array(a, float), np.array(b, float)
        n = max(1, round(np.hypot(*(b - a)) / paso))
        v = [a + (b - a) * k / n for k in range(n + 1)]
        y = [suelo(*p) for p in v]
        for k in range(n + 1):
            poste(o, *v[k], y[k] - 0.2, y[k] + alto, 0.03, color, "vallas@grande")
        for k in range(n):
            for h in (1.0, 0.5) if medio else (1.0,):
                o.barra("vallas@grande", "pintura", (*v[k], y[k] + alto * h), (*v[k + 1], y[k + 1] + alto * h), 0.045, color)


def pabellon(o, suelo):
    """Una nave de cubierta inclinada: el pico, en la esquina de la entrada."""
    s0, s1, t0, t1 = -49.5, -0.2, 55.6, 91.6
    y0 = max(suelo(s, t) for s in (s0, s1) for t in (t0, t1))
    alto = lambda s, t: y0 + 7.9 - 0.045 * (s + 25) + 0.030 * (t - 74)  # noqa: E731
    cubierta = [(-52.0, 54.8), (1.2, 54.6), (1.4, 92.4), (-46.5, 93.0), (-55.5, 90.6)]
    arriba = [(*p, alto(*p) + 0.55) for p in cubierta]
    abajo = [(*p, alto(*p)) for p in cubierta]
    centro = np.mean(cubierta, axis=0)
    o.cara("cubierta", "pintura", arriba, (0, 0, 1), BLANCO)
    o.cara("cubierta", "pintura", abajo, (0, 0, -1), (0.74, 0.74, 0.72))
    for k in range(5):
        a, b = k, (k + 1) % 5
        fuera = (np.array(cubierta[a]) + cubierta[b]) / 2 - centro
        o.cara("cubierta", "pintura", [abajo[a], abajo[b], arriba[b], arriba[a]], (*fuera, 0), (0.80, 0.81, 0.81))
    # Las juntas de la chapa.
    for s in np.arange(-48, 0, 4.0):
        o.barra("cubierta@grande", "pintura", (s, 55.0, alto(s, 55.0) + 0.57), (s, 92.0, alto(s, 92.0) + 0.57), 0.10, (0.72, 0.73, 0.73), 0.05)
    planta_ = rect(s0, s1, t0, t1)
    for w in paredes(o, planta_):
        m = w.largo / 2
        a, b = w.p(-m, 0)[:2], w.p(m, 0)[:2]
        perfil = [(-m, y0 - 1.2), (m, y0 - 1.2), (m, alto(*b)), (-m, alto(*a))]
        if w.n[0] < -0.5:
            # La entrada: el cristal, inclinado hacia fuera, con sus costillas; a un lado, un paño de muro con la puerta.
            corte = w.de(s0, 64.0)
            signo = 1 if w.de(s0, 91.6) > corte else -1
            lejos = signo * m
            muro = sorted(((-signo * m, 0), (corte, 0)))
            u0, u1 = muro[0][0], muro[1][0]
            puerta = w.ventana((u0 + u1) / 2, y0 + 0.05, y0 + 2.3, 1.9, 0.25)
            w.muro("muros", 0, 0, [puerta], CLARO, "revoco", perfil=[(u0, y0 - 1.2), (u1, y0 - 1.2), (u1, alto(*w.p(u1, 0)[:2])), (u0, alto(*w.p(u0, 0)[:2]))])
            v0, v1 = sorted((corte, lejos))
            p0, p1 = w.p(v0, 0)[:2], w.p(v1, 0)[:2]
            sale = 2.4
            pie0, pie1 = (*p0, y0 - 0.1), (*p1, y0 - 0.1)
            alto0, alto1 = np.add(p0, w.n * sale), np.add(p1, w.n * sale)
            o.cara("cristal", "vidrio", [pie0, pie1, (*alto1, alto(*alto1)), (*alto0, alto(*alto0))], (*w.n, -0.2), (0.13, 0.15, 0.17))
            for u in np.linspace(v0, v1, 19):
                p = np.array(w.p(u, 0)[:2])
                q = p + w.n * (sale + 0.12)
                o.barra("cristal", "pintura", (*(p + w.n * 0.12), y0 - 0.1), (*q, alto(*q)), 0.10, OSCURO, 0.28)
            for h in (0.36, 0.70):
                a_, b_ = (np.array((*p, 0)) * (1 - h) + np.array((*q, 0)) * h for p, q in ((p0, alto0), (p1, alto1)))
                a_[2], b_[2] = y0 + h * (alto(*alto0) - y0), y0 + h * (alto(*alto1) - y0)
                o.barra("cristal", "pintura", a_, b_, 0.10, OSCURO)
            for c, d in ((p0, alto0), (p1, alto1)):
                o.cara("muros", "revoco", [(*c, y0 - 1), (*d, alto(*d)), (*c, alto(*c))], (*((np.array(c) - (p0 + np.array(p1)) / 2)), 0), CLARO)
                o.cara("muros", "revoco", [(*c, y0 - 1), (*d, alto(*d)), (*c, alto(*c))], (*(((p0 + np.array(p1)) / 2 - c)), 0), CLARO)
            continue
        huecos = []
        if w.n[1] > 0.5:
            huecos = [w.ventana(w.de(s, t1), y0 + 2.2, alto(s, t1) - 1.4, 0.55, 0.30) for s in (-40, -36, -32, -28, -24)] + [w.ventana(w.de(-8.0, t1), y0 + 0.05, y0 + 2.4, 2.2, 0.2)]
        elif w.n[0] > 0.5:
            huecos = [w.ventana(u, y0 + 4.2, y0 + 5.2, 3.4, 0.2) for u in (-12, -4, 4, 12)]
        w.muro("muros", 0, 0, huecos, CLARO, "revoco", perfil=perfil)
        w.bloque("muros", -m, m, y0 - 1.2, y0 + 0.5, 0.05, (0.62, 0.58, 0.52))
    o.choca(s0, s1, t0, t1, y0 + 8.0, y0 - 1)
    return y0


def campo(o, suelo):
    manto(o, "suelos", "hormigon", zona((548, 262), (748, 128), (941, 437), (738, 568)), suelo, ALZA, CESPED, 3.0, 0.0)
    # Franjas de otro verde, como se ven desde arriba.
    for k in range(-5, 5, 2):
        manto(o, "suelos", "hormigon", rect(k * 9.8, (k + 1) * 9.8, -30, 30), suelo, ALZA + 0.02, tuple(np.array(CESPED) * 1.14), 3.3, 0.0)
    a, b = 49.0, 30.0
    raya(o, suelo, marco(-a, a, -b, b))
    raya(o, suelo, [(0, -b), (0, b)])
    raya(o, suelo, arco_(0, 0, 9.15, 0, 360, 36))
    for q in (-1, 1):
        raya(o, suelo, [(q * a, -20.15), (q * (a - 16.5), -20.15), (q * (a - 16.5), 20.15), (q * a, 20.15)])
        raya(o, suelo, [(q * a, -9.15), (q * (a - 5.5), -9.15), (q * (a - 5.5), 9.15), (q * a, 9.15)])
        raya(o, suelo, arco_(q * (a - 11), 0, 9.15, 127 if q > 0 else -53, 233 if q > 0 else 53, 10))
        y = suelo(q * a, 0) + ALZA
        blanco = (0.93, 0.93, 0.92)
        for t in (-3.66, 3.66):
            poste(o, q * a, t, y - 0.1, y + 2.44, 0.06, blanco, "porterias@grande")
            o.barra("porterias@grande", "pintura", (q * a, t, y + 2.44), (q * (a + 1.6), t, y + 1.9), 0.05, blanco)
            o.barra("porterias@grande", "pintura", (q * (a + 1.6), t, y + 1.9), (q * (a + 1.9), t, y), 0.05, blanco)
            o.choca(q * a - 0.08, q * a + 0.08, t - 0.08, t + 0.08, y + 2.4, y)
        o.barra("porterias@grande", "pintura", (q * a, -3.72, y + 2.44), (q * a, 3.72, y + 2.44), 0.12, blanco)
        # La red de detrás: postes altos con dos cables.
        for t in np.arange(-18, 19, 6.0):
            poste(o, q * 53.4, t, suelo(q * 53.4, t) - 0.3, suelo(q * 53.4, t) + 5.2, 0.05, (0.45, 0.47, 0.46))
        for h in (2.6, 5.15):
            o.barra("vallas@mediano", "pintura", (q * 53.4, -18, suelo(q * 53.4, 0) + h), (q * 53.4, 18, suelo(q * 53.4, 0) + h), 0.03, (0.45, 0.47, 0.46))
    valla(o, marco(-51.6, 51.6, -32.2, 32.2), suelo, 1.05)
    for linea in ([(-51.6, -32.2), (51.6, -32.2)], [(-51.6, 32.2), (51.6, 32.2)]):
        for k in range(26):
            s = -51.6 + (k + 0.5) * 103.2 / 26
            o.choca(s - 2, s + 2, linea[0][1] - 0.06, linea[0][1] + 0.06, suelo(s, linea[0][1]) + 1.05, suelo(s, linea[0][1]) - 0.3)
    # Los focos, de 18 m.
    for p in ((578, 325), (690, 502), (787, 192), (897, 362)):
        s, t = en(*p)
        y = suelo(s, t)
        o.torno("focos", "pintura", (s, t), [(0.24, y - 0.3), (0.10, y + 18.0), (0.0, y + 18.0)], (0.62, 0.64, 0.64), 10)
        mira = -1 if t > 0 else 1
        for h in (17.2, 17.9):
            o.barra("focos", "pintura", (s - 1.5, t, y + h), (s + 1.5, t, y + h), 0.08, (0.50, 0.52, 0.52))
            for k in range(4):
                c = s - 1.2 + k * 0.8
                o.prisma("focos@grande", rect(c - 0.26, c + 0.26, t + mira * 0.10 - 0.12, t + mira * 0.10 + 0.12), y + h - 0.45, y + h - 0.02, (0.30, 0.31, 0.32), "pintura", base=True)
        o.choca(s - 0.25, s + 0.25, t - 0.25, t + 0.25, y + 18, y - 0.3)


def pista(o, suelo, puntos, color, fondo, tenis=True):
    """Una pista pintada, con sus rayas y su red. `puntos`, sus cuatro esquinas en la foto aérea."""
    v = np.array([en(*p) for p in puntos])
    s0, s1, t0, t1 = (*np.sort(v[:, 0])[[0, -1]], *np.sort(v[:, 1])[[0, -1]])
    s0, s1, t0, t1 = s0 + 0.4, s1 - 0.4, t0 + 0.4, t1 - 0.4
    if fondo:
        manto(o, "suelos", "hormigon", rect(s0 - 3, s1 + 3, t0 - 2.4, t1 + 2.4), suelo, ALZA + 0.02, fondo, 4.0, 0.0)
    manto(o, "suelos", "hormigon", rect(s0, s1, t0, t1), suelo, ALZA + 0.035, color, 4.0, 0.0)
    a, m = ALZA + 0.055, (s0 + s1) / 2
    raya(o, suelo, marco(s0 + 0.1, s1 - 0.1, t0 + 0.1, t1 - 0.1), 0.08, alza=a)
    c = (t0 + t1) / 2
    if tenis:
        for t in (t0 + 1.4, t1 - 1.4):
            raya(o, suelo, [(s0 + 0.1, t), (s1 - 0.1, t)], 0.08, alza=a)
    for s in (m - 6.4, m + 6.4):
        raya(o, suelo, [(s, t0 + 1.4), (s, t1 - 1.4)], 0.08, alza=a)
    raya(o, suelo, [(m - 6.4, c), (m + 6.4, c)], 0.08, alza=a)
    y = suelo(m, c) + ALZA
    for t in (t0 - 0.3, t1 + 0.3):
        poste(o, m, t, y - 0.2, y + 1.07, 0.05, OSCURO)
    o.cara("redes@grande", "pintura", [(m, t0 - 0.3, y + 0.10), (m, t1 + 0.3, y + 0.10), (m, t1 + 0.3, y + 0.95), (m, t0 - 0.3, y + 0.95)], (1, 0, 0), (0.07, 0.08, 0.08))
    o.cara("redes@grande", "pintura", [(m, t0 - 0.3, y + 0.10), (m, t1 + 0.3, y + 0.10), (m, t1 + 0.3, y + 0.95), (m, t0 - 0.3, y + 0.95)], (-1, 0, 0), (0.07, 0.08, 0.08))
    o.barra("redes@grande", "pintura", (m, t0 - 0.3, y + 0.98), (m, t1 + 0.3, y + 0.98), 0.07, LINEA)
    o.choca(m - 0.08, m + 0.08, t0 - 0.3, t1 + 0.3, y + 1.0, y - 0.2)
    return s0, s1, t0, t1


def pistas(o, suelo):
    # Al nordeste del campo, tres azules en una franja verde; al noroeste, la de tenis verde y la de baloncesto.
    manto(o, "suelos", "hormigon", zona((752, 124), (812, 90), (1008, 405), (936, 437)), suelo, ALZA, (0.29, 0.33, 0.22), 3.0, 0.0)
    for v, tenis in (([(778, 125), (812, 115), (850, 185), (808, 205)], False), ([(843, 235), (878, 222), (915, 290), (882, 305)], True), ([(905, 335), (945, 322), (980, 395), (945, 408)], True)):
        s0, s1, t0, t1 = pista(o, suelo, v, AZUL, None, tenis)
        if not tenis:
            # La de pádel, con sus paredes de cristal en los fondos y su armazón.
            for s in (s0, s1):
                y = suelo(s, (t0 + t1) / 2)
                for t in np.linspace(t0, t1, 6):
                    poste(o, s, t, y - 0.2, y + 3.0, 0.05, OSCURO)
                for h in (0.1, 2.0, 3.0):
                    o.barra("postes@grande", "pintura", (s, t0, y + h), (s, t1, y + h), 0.06, OSCURO)
                o.choca(s - 0.08, s + 0.08, t0, t1, y + 3, y - 0.2)
    valla(o, [en(752, 122), en(814, 88), en(1010, 405), en(938, 440)], suelo, 3.0, 3.0, (0.16, 0.24, 0.18))
    manto(o, "suelos", "hormigon", zona((500, 232), (640, 105), (672, 172), (552, 262)), suelo, ALZA, CEMENTO, 3.0, 0.0)
    pista(o, suelo, [(645, 98), (706, 62), (742, 122), (678, 160)], (0.22, 0.40, 0.29), VERDE)
    for i, j in ((560, 215), (632, 150)):
        s, t = en(i, j)
        y = suelo(s, t) + ALZA
        lado = -1 if i > 600 else 1
        d = np.array(en(632, 150)) - np.array(en(560, 215))
        d = d / np.hypot(*d) * lado
        o.torno("canastas@grande", "pintura", (s, t), [(0.10, y - 0.2), (0.08, y + 3.2), (0, y + 3.2)], (0.20, 0.28, 0.40), 8)
        o.barra("canastas@grande", "pintura", (s, t, y + 3.1), (*(np.array([s, t]) + d * 1.2), y + 3.3), 0.10, (0.20, 0.28, 0.40))
        c = np.array([s, t]) + d * 1.2
        n = np.array([-d[1], d[0]])
        o.prisma("canastas@grande", Polygon([c - n * 0.9, c + n * 0.9, c + n * 0.9 + d * 0.05, c - n * 0.9 + d * 0.05]), y + 2.9, y + 3.95, (0.90, 0.90, 0.89), "pintura", base=True)
        o.torno("canastas@grande", "pintura", tuple(c + d * 0.32), [(0.24, y + 3.04), (0.25, y + 3.08), (0.22, y + 3.06)], (0.62, 0.17, 0.05), 12)
        o.choca(s - 0.2, s + 0.2, t - 0.2, t + 0.2, y + 3, y - 0.2)


def piscina(o, suelo):
    """La piscina grande y la de los niños. El agua la pone `monumentos.py`."""
    borde = zona((513, 503), (598, 456), (625, 500), (640, 560), (662, 625), (592, 668), (574, 640))
    vasos = [zona(*v).buffer(0.01) for v in (((527, 505), (565, 480), (610, 558), (575, 580)), ((580, 597), (612, 579), (628, 601), (598, 618)))]
    y = max(suelo(*p) for p in borde.exterior.coords) + 0.10
    o.tapa("suelos", "losa_clara", borde.difference(shapely.union_all(vasos)), y, (0.84, 0.82, 0.77))
    for w in paredes(o, borde):
        w.muro("suelos", y - 1.6, y, (), (0.80, 0.77, 0.70), "revoco")
    o.choca_planta(borde, y, y - 1.0, 3.0)
    aguas = []
    for v in vasos:
        r = v.minimum_rotated_rectangle
        aro = r.buffer(0.35, join_style="mitre").difference(r)
        o.prisma("vasos", aro, y - 0.05, y + 0.05, (0.95, 0.94, 0.91))
        aguas.append((r, y + 0.02))
    # La ducha, las escalerillas y las sombrillas cerradas.
    r = aguas[0][0]
    v = np.array(r.exterior.coords)[:4]
    c = np.array(r.centroid.coords[0])
    for p in v:
        q = p + (c - p) / np.hypot(*(c - p)) * 1.8
        for k in (-0.22, 0.22):
            o.barra("vallas@grande", "pintura", (q[0] + k, q[1], y - 0.1), (q[0] + k, q[1], y + 0.85), 0.045, (0.86, 0.87, 0.88))
    return aguas


def vestuarios(o, suelo, y0):
    """Entre el pabellón y el campo: los vestuarios, la marquesina de la grada y las gradas; al sur, el bar y su terraza."""
    for g, alto, color in ((zona((568, 345), (590, 332), (628, 400), (605, 415)), 3.2, CLARO), (zona((560, 305), (573, 297), (590, 330), (577, 338)), 2.6, (0.82, 0.76, 0.68))):
        y = min(suelo(*p) for p in g.exterior.coords)
        for w in paredes(o, g):
            m = w.largo / 2
            huecos = [w.ventana(u, y + 1.8, y + 2.35, 0.9, 0.2) for u in np.arange(-m + 1.6, m - 1.2, 2.7)] if alto > 3 and w.largo > 8 else []
            w.muro("muros", y - 1, y + alto, huecos, color, "revoco")
            w.bloque("muros", -m, m, y + alto - 0.22, y + alto + 0.05, 0.10, BLANCO)
        o.tapa("cubierta", "hormigon", g, y + alto - 0.05, (0.62, 0.57, 0.50))
        o.choca_planta(g, y + alto, y - 1)
    g = zona((618, 395), (638, 385), (668, 440), (646, 452))
    y = suelo(*g.centroid.coords[0])
    o.prisma("cubierta", g, y + 3.5, y + 3.72, (0.90, 0.84, 0.70), "pintura", base=True)
    for p in list(g.buffer(-0.4).exterior.coords)[:4]:
        poste(o, *p, y - 0.3, y + 3.5, 0.07, (0.55, 0.56, 0.55))
        o.choca(p[0] - 0.1, p[0] + 0.1, p[1] - 0.1, p[1] + 0.1, y + 3.5, y - 0.3)
    for s0, s1 in ((-40.0, -8.0), (6.0, 32.0)):
        for k in range(4):
            t = 34.0 + 0.8 * k
            n = round((s1 - s0) / 4)
            for i in range(n):
                a, b = s0 + (s1 - s0) * i / n, s0 + (s1 - s0) * (i + 1) / n
                y = suelo((a + b) / 2, 35)
                o.prisma("gradas", rect(a, b, t, 37.2), y - 0.6, y + 0.40 * (k + 1), CLARISIMO, "hormigon", tapa=True)
                if k % 2 == 0 or k == 3:
                    o.choca(a, b, t, 37.2, y + 0.40 * (k + 1), y - 0.6)
    g = zona((612, 512), (640, 498), (706, 594), (672, 610))
    manto(o, "suelos", "losa_clara", g, suelo, ALZA + 0.04, BARRO, 3.0, 0.2)
    c = np.array(en(686, 568))
    casa(o, "muros", c[0] - 5.0, c[0] + 5.0, c[1] - 3.2, c[1] + 3.2, suelo(*c) + 3.1, suelo(*c) + 4.3, [(0.9, 2.1, 1.4)], CLARO, paso=3.0, suelo=suelo(*c), puertas=[("o", 0.0, 2.3, 1.4, "recto")], cuatro=True)


def modelo():
    o = Obra(1.3)
    suelo = planta.suelo("esports")
    y0 = pabellon(o, suelo)
    manto(o, "suelos", "hormigon", zona((398, 290), (500, 232), (556, 262), (580, 326), (497, 298), (396, 354)), suelo, ALZA, CLARISIMO, 3.0, 0.0)
    manto(o, "suelos", "hormigon", zona((330, 398), (398, 392), (402, 402), (487, 522), (512, 508), (592, 668), (500, 704), (430, 590), (398, 478), (355, 430)), suelo, ALZA, ASFALTO, 3.0, 0.0)
    manto(o, "suelos", "hormigon", zona((556, 262), (738, 568), (700, 596), (640, 498), (612, 512), (586, 446), (497, 302)), suelo, ALZA - 0.01, CEMENTO, 3.0, 0.0)
    # Las plazas de aparcamiento.
    for k in range(17):
        a, b = np.array(en(405, 480)) + (k * 2.6, 0), np.array(en(405, 480)) + (k * 2.6, -4.8)
        if k < 16:
            raya(o, suelo, [tuple(a), tuple(b)], 0.10, alza=ALZA + 0.02)
    campo(o, suelo)
    pistas(o, suelo)
    o.aguas = piscina(o, suelo)
    vestuarios(o, suelo, y0)
    return o
