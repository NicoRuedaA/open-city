"""La ermita de la Mare de Déu de la Bona Pau, en el Puig de Sant Miquel, con su convento y su hospedería.

Medido: las plantas y los pisos (Catastro), los tejados y la terraza (foto aérea) y la cuesta (relieve del IGN). Visto en
fotos: la fachada de sillares con sus pilastras, sus remates y su espadaña, la puerta con su hornacina y el costado de
piedra con las capillas más bajas. A ojo: las alturas de los aleros y los huecos del convento.
`s` va a levante; `t`, de la montaña a la fachada, que mira al sur.
"""
import math

import numpy as np
from shapely.geometry import Polygon

import planta
from calle import NEGRO, banco, farol_de_pared
from nichos import cruz
from obra import MADERA, Obra, Pared, arco, casa, paredes, rect, tapia

SILLAR = (1.00, 0.93, 0.80)
MUESTRA = (0.96, 0.86, 0.70)
PIEDRA = (0.98, 0.93, 0.85)
REVOCO = (0.93, 0.87, 0.76)
LOSA = (0.80, 0.74, 0.64)
VERDE = (0.13, 0.22, 0.15)
# La altura de la explanada sobre el mar (`levels`, en datos.toml, la deja 10 cm más baja) y la del suelo de la iglesia.
LLANO = 238.0
# La nave y, a poniente, las capillas.
S0, S1, T0, T1 = -1.75, 5.65, -4.5, 20.7
ALERO, CUMBRE = 6.5, 8.3
CAPILLAS, BAJO = 5.0, 4.1


def pilastra(w, u, y1, ancho=0.62, sale=0.16):
    w.bloque("fachada", u - ancho / 2 - 0.05, u + ancho / 2 + 0.05, -0.5, 0.55, sale + 0.06, SILLAR)
    w.bloque("fachada", u - ancho / 2, u + ancho / 2, 0.55, y1 - 0.42, sale, SILLAR)
    w.bloque("fachada", u - ancho / 2 - 0.07, u + ancho / 2 + 0.07, y1 - 0.42, y1 - 0.30, sale + 0.07, MUESTRA)
    w.bloque("fachada", u - ancho / 2, u + ancho / 2, y1 - 0.30, y1 - 0.12, sale, SILLAR)
    w.bloque("fachada", u - ancho / 2 - 0.12, u + ancho / 2 + 0.12, y1 - 0.12, y1 + 0.10, sale + 0.12, MUESTRA)


def pinaculo(o, s, t, y, alto=1.25):
    o.prisma("fachada", rect(s - 0.24, s + 0.24, t - 0.24, t + 0.24), y, y + 0.34, SILLAR)
    o.torno("fachada", "piedra_mares", (s, t), [(0.15, y + 0.34), (0.24, y + 0.44), (0.20, y + 0.56), (0.10, y + 0.80), (0.05, y + alto - 0.14), (0.0, y + alto)], SILLAR, 8)


def fachada(o):
    """El hastial del sur: la puerta con su hornacina, el óculo, las pilastras y la espadaña con su campana."""
    w = Pared(o, (S0 - 0.05, T1), (S1 + 0.05, T1), (0, 0))
    m = w.largo / 2
    sube = [(-m, -0.6), (m, -0.6), (m, ALERO + 0.35), (1.5, CUMBRE + 0.55), (-1.5, CUMBRE + 0.55), (-m, ALERO + 0.35)]
    puerta = w.puerta(0.0, 0.16, 2.46, 1.5, "recto", 0.42, (0.33, 0.13, 0.075), True)
    nicho = arco(0.0, 3.00, 4.05, 1.05, "medio")
    ojo = [(0.52 * math.cos(q), 5.75 + 0.52 * math.sin(q)) for q in np.linspace(0, 2 * math.pi, 20, endpoint=False)]
    w.muro("fachada", 0, 0, [puerta, {"forma": nicho, "hondo": 0.42}, {"forma": ojo, "hondo": 0.35}], SILLAR, perfil=sube)
    w.panel("fachada", "piedra_mares", nicho, -0.42, np.array(SILLAR) * 0.8)
    w.panel("fachada", "vidrio", ojo, -0.30, (0.10, 0.13, 0.16))
    w.aro("fachada", ojo, 0.20, 0.07, MUESTRA)
    # La puerta: jambas, dintel, cornisa y, encima, la hornacina entre dos aletas, con la imagen de la Virgen.
    w.aro("fachada", puerta["forma"], 0.30, 0.10, MUESTRA, pie=0.16)
    w.bloque("fachada", -1.35, 1.35, 2.78, 2.92, 0.26, MUESTRA)
    w.aro("fachada", nicho, 0.20, 0.10, MUESTRA, pie=2.95)
    for q in (-1, 1):
        w.placa("fachada", "piedra_mares", [(q * 0.75, 2.92), (q * 1.25, 2.92), (q * 0.95, 3.35), (q * 0.78, 3.95)][:: q], 0.0, 0.08, SILLAR)
    w.bloque("fachada", -0.16, 0.16, 4.28, 4.62, 0.12, MUESTRA)
    c = w.p(0.0, 0.0, -0.20)[:2]
    o.torno("fachada", "piedra_mares", tuple(c), [(0.24, 3.02), (0.20, 3.10), (0.17, 3.40), (0.19, 3.58), (0.09, 3.70), (0.10, 3.80), (0.08, 3.90), (0.0, 3.95)], (0.92, 0.90, 0.86), 10)
    for u in (-m + 0.38, -m + 1.25, m - 1.25, m - 0.38):
        alto = ALERO + 0.35 + max(0.0, (m - abs(u)) / (m - 1.5)) * (CUMBRE - ALERO + 0.2) - 0.55
        pilastra(w, u, alto)
    # La cornisa que sube con el tejado, el murete de arriba y los remates.
    for q in (-1, 1):
        w.placa("fachada", "piedra_mares", [(q * (m + 0.12), ALERO + 0.28), (q * (m + 0.12), ALERO + 0.52), (q * 1.45, CUMBRE + 0.72), (q * 1.45, CUMBRE + 0.48)][:: -q], -0.45, 0.22, MUESTRA)
        pinaculo(o, *w.p(q * (m - 0.38), 0, -0.2)[:2], ALERO + 0.60)
    w.bloque("fachada", -1.62, 1.62, CUMBRE + 0.45, CUMBRE + 0.68, 0.22, MUESTRA, desde=-0.60)
    y = CUMBRE + 0.68
    hueco = arco(0.0, y + 0.35, y + 1.60, 0.80, "medio")
    for lado, sale in ((w, 0.05), (Pared(o, (S1 + 0.05, T1 - 0.55), (S0 - 0.05, T1 - 0.55), (0, T1 + 9)), 0.0)):
        lado.muro("fachada", 0, 0, [{"forma": hueco, "hondo": 0.30}], SILLAR, perfil=[(-1.0, y), (1.0, y), (1.0, y + 1.75), (0.0, y + 2.45), (-1.0, y + 1.75)], sale=sale)
    for q in (-1, 1):
        a, b = w.p(q * 1.0, y, 0.05), w.p(q * 1.0, y, -0.55)
        o.cara("fachada", "piedra_mares", [a, b, np.add(b, (0, 0, 1.75)), np.add(a, (0, 0, 1.75))], (*(w.d * q), 0), SILLAR)
        w.placa("fachada", "piedra_mares", [(q * 1.14, y + 1.66), (q * 1.14, y + 1.84), (0, y + 2.60), (0, y + 2.40)][:: -q], -0.62, 0.14, MUESTRA)
    s, t = w.p(0.0, 0, -0.25)[:2]
    cruz(o, "fachada", s, t, y + 2.5, 0.95, NEGRO, a_lo_largo=True)
    o.torno("campana", "pintura", (s, t), [(0.30, y + 0.72), (0.24, y + 0.80), (0.18, y + 1.05), (0.12, y + 1.22), (0.0, y + 1.26)], (0.30, 0.22, 0.10), 14)
    o.barra("campana", "tablas", (s - 0.45, t, y + 1.32), (s + 0.45, t, y + 1.32), 0.14, (0.25, 0.16, 0.10))
    # Los cantos de la fachada, que sobresale del tejado.
    for a, dentro in ((S0 - 0.05, 9), (S1 + 0.05, -9)):
        Pared(o, (a, T1 - 0.65), (a, T1), (dentro, 5)).muro("fachada", -0.6, ALERO + 0.45, (), SILLAR)
    # El escalón de la entrada.
    for r, h in ((1.45, 0.16), (1.75, 0.0)):
        o.prisma("suelos", rect(2.0 - r, 2.0 + r, T1, T1 + r - 0.75), -0.4, h + 0.02, LOSA, "losa_clara")
    o.choca(0.5, 3.5, T1, T1 + 0.7, 0.16, -0.5)


def iglesia(o):
    fachada(o)
    # El costado de levante, con sus contrafuertes y sus ventanas altas.
    w = Pared(o, (S1, T1), (S1, T0), (-9, 5))
    altas = [w.ventana(u, 4.3, 5.6, 0.75, 0.40, None, "medio") for u in (-8.2, -2.0, 4.2)]
    w.muro("nave", -2.5, ALERO, altas, PIEDRA, "piedra_tosca")
    for h in altas:
        w.aro("nave", h["forma"], 0.18, 0.05, SILLAR)
    for t in (15.6, 9.4, 3.2):
        g = rect(S1, S1 + 1.0, t - 0.4, t + 0.4)
        o.tronco("nave", g.exterior.coords[:-1], rect(S1, S1 + 0.35, t - 0.4, t + 0.4).exterior.coords[:-1], -2.5, 5.2, PIEDRA, "piedra_tosca")
        o.choca(S1, S1 + 1.0, t - 0.4, t + 0.4, 4.0, -2)
    # A poniente, encima del tejado de las capillas, la pared de la nave con sus ventanas.
    w = Pared(o, (S0, T0), (S0, T1), (9, 5))
    claras = [w.ventana(u, 5.25, 6.1, 0.8, 0.35, None, "recto") for u in (-8.0, -2.6, 2.8, 8.2)]
    w.muro("nave", 4.2, ALERO, claras, PIEDRA, "piedra_tosca")
    o.dos_aguas("tejados", S0, S1, T0, T1 - 0.45, ALERO, CUMBRE, a_lo_largo="t", testero="piedra_tosca", color_testero=PIEDRA)
    w = Pared(o, (S1, T0), (S0, T0), (0, 9))
    w.muro("nave", 0.0, ALERO, (), PIEDRA, "piedra_tosca")
    # Las capillas: un faldón pegado a la nave.
    a = S0 - 3.4
    fin = T1 - 0.6
    o.dos_aguas_de("tejados", [(a, T0), (a, fin), (S0, fin), (S0, T0)], BAJO, (BAJO, CAPILLAS), 0.3, "piedra_tosca", PIEDRA)
    w = Pared(o, (a, T0), (a, fin), (9, 5))
    puerta = w.puerta(7.2, 0.05, 2.25, 1.05, "medio", 0.3, MADERA)
    huecos = [puerta] + [w.ventana(u, 1.9, 2.9, 0.7, 0.35, None, "medio") for u in (-8.6, -3.4, 1.8)]
    w.muro("nave", -1.0, BAJO, huecos, PIEDRA, "piedra_tosca")
    w.aro("nave", puerta["forma"], 0.22, 0.06, SILLAR, pie=0.05)
    for u in (-6.0, -0.8, 4.4):
        w.bloque("nave", u - 0.35, u + 0.35, -1.0, 3.3, 0.5, PIEDRA, "piedra_tosca")
    w = Pared(o, (a, fin), (S0, fin), (0, 0))
    w.muro("nave", 0, 0, (), PIEDRA, "piedra_tosca", perfil=[(-w.largo / 2, -1.0), (w.largo / 2, -1.0), (w.largo / 2, CAPILLAS), (-w.largo / 2, BAJO)])
    o.choca(a, S0, T0, fin, BAJO, -2)
    o.choca(S0, S1, T0, T1, CUMBRE, -3)


def convento(o, suelo):
    """Las casas de detrás y la hospedería, de sencillo pueblo: piedra y revoco, teja y persianas verdes."""
    alto = lambda s, t: suelo(s, t)  # noqa: E731
    dos, uno = [(0.9, 2.2, 0.95), (3.7, 4.9, 0.95)], [(0.9, 2.1, 0.9)]
    pon = lambda s0, s1, t0, t1, sube, tejado, filas, color, material, **mas: casa(o, "convento", s0, s1, t0, t1, alto((s0 + s1) / 2, (t0 + t1) / 2) + sube, alto((s0 + s1) / 2, (t0 + t1) / 2) + tejado, filas, color, material, suelo=alto((s0 + s1) / 2, (t0 + t1) / 2), postigos=VERDE, **mas)  # noqa: E731
    pon(4.5, 18.6, -10.3, -4.8, 5.7, 6.8, dos, PIEDRA, "piedra_tosca", ciegos="o", puertas=[("s", 0.55, 2.3, 1.2, "medio")])
    pon(11.1, 18.8, -14.7, -10.3, 5.2, 6.1, dos, REVOCO, "revoco", ciegos="s")
    pon(-6.2, 4.5, -10.4, -4.5, 3.3, 4.4, uno, PIEDRA, "piedra_tosca", ciegos="e")
    pon(-21.8, -6.2, -10.8, -4.8, 3.2, 4.2, uno, REVOCO, "revoco", ciegos="e", puertas=[("s", -0.3, 2.2, 1.1, "recto"), ("s", 0.5, 2.2, 1.1, "recto")])
    # La hospedería: un cuerpo largo de norte a sur, una azotea a poniente y un patio con tapia a levante.
    pon(17.2, 24.4, -4.6, 2.6, 5.6, 6.9, dos, PIEDRA, "piedra_tosca", ciegos="no")
    pon(17.2, 24.4, 2.6, 11.0, 3.5, 4.8, uno, PIEDRA, "piedra_tosca", ciegos="n", puertas=[("s", 0.0, 2.3, 1.2, "medio")])
    pon(19.0, 27.5, -15.1, -4.7, 3.3, 4.6, uno, REVOCO, "revoco", ciegos="o")
    azotea = rect(13.7, 17.2, -4.7, 10.9)
    y = alto(15.4, 4)
    for w in paredes(o, azotea):
        huecos = [w.ventana(u, y + 0.9, y + 2.1, 0.9, 0.26, VERDE) for u in (-5, -1.5, 2, 5.5)] if w.n[0] < -0.5 else []
        w.muro("convento", y - 2.0, y + 3.9, huecos, REVOCO, "revoco")
    o.tapa("convento", "hormigon", azotea, y + 3.3, (0.74, 0.68, 0.60))
    o.prisma("convento", azotea.difference(azotea.buffer(-0.22, join_style="mitre")), y + 3.2, y + 3.95, REVOCO, "revoco")
    o.choca(13.7, 17.2, -4.7, 10.9, y + 3.9, y - 2)
    tapia(o, [(24.6, 10.8), (29.4, 10.8), (29.6, -4.2)], suelo, 2.3, PIEDRA)
    # El almacén de techo plano, detrás.
    nave = rect(20.6, 28.4, -25.0, -15.3)
    y = alto(24.5, -20)
    for w in paredes(o, nave):
        w.muro("convento", y - 1.5, y + 3.5, [w.ventana(u, y + 1.6, y + 2.5, 1.2, 0.2) for u in (-2.6, 0.0, 2.6)] if w.n[0] > 0.5 else (), REVOCO, "revoco")
    o.tapa("convento", "hormigon", nave, y + 3.5, (0.44, 0.45, 0.46))
    o.choca(20.6, 28.4, -25.0, -15.3, y + 3.5, y - 1.5)


def explanada(o, suelo):
    """La terraza de losas, a poniente y delante de la iglesia, con su pretil, sus bancos y la cisterna."""
    plana = Polygon([(-17.2, -4.0), (S0 - 3.4, -4.0), (S0 - 3.4, T1 - 0.6), (S0, T1 - 0.6), (S0, T1), (S1, T1), (8.6, T1 + 0.2), (8.4, 26.0), (-14.6, 25.4), (-17.0, 12.0)])
    o.tapa("suelos", "losa_clara", plana.difference(rect(-9.4, -6.6, 10.4, 14.0)), 0.0, LOSA)
    o.choca_planta(plana, 0.0, -0.6, 3.0)
    llano = lambda s, t: 0.0  # noqa: E731
    fuera = lambda s, t: min(0.0, suelo(s, t))  # noqa: E731
    for linea in ([(-17.2, -4.0), (-17.0, 12.0), (-14.6, 25.4)], [(-14.6, 25.4), (-2.0, 25.7)], [(5.6, 25.9), (8.4, 26.0), (8.6, 20.9)]):
        for a, b in zip(linea[:-1], linea[1:]):
            tapia(o, [a, b], llano, 0.62, PIEDRA, "piedra_tosca", 0.42)
            # Por fuera, el pretil baja hasta el terreno.
            a, b = np.array(a), np.array(b)
            w = Pared(o, a, b, (-4, 12))
            y = min(fuera(*(a + w.n * 2)), fuera(*(b + w.n * 2))) - 0.8
            w.muro("tapias", y, 0.6, (), PIEDRA, "piedra_tosca", sale=0.21)
    # Los peldaños de la bajada, delante de la puerta.
    for k in range(5):
        o.prisma("suelos", rect(-1.8, 5.4, 25.8 + 0.36 * k, 26.2 + 0.36 * k), -1.6, -0.16 * (k + 1) + 0.02, LOSA, "losa_clara")
        o.choca(-1.8, 5.4, 25.8 + 0.36 * k, 26.2 + 0.36 * k, -0.16 * (k + 1), -1.6)
    # La cisterna, abierta en medio de la terraza, con su brocal.
    g = rect(-9.4, -6.6, 10.4, 14.0)
    o.prisma("suelos", g.buffer(0.32, join_style="mitre").difference(g), -0.8, 0.72, PIEDRA, "piedra_tosca", color_tapa=(0.95, 0.90, 0.80))
    o.tapa("suelos", "hueco", g, -0.5, (0.05, 0.035, 0.02))
    o.choca(-9.8, -6.2, 10.0, 14.4, 0.72, -0.8)
    for s, t, giro in ((-16.2, 3.0, 90), (-16.0, 9.0, 90), (-11.0, 24.6, 0), (-6.0, 24.8, 0)):
        banco(o, s, t, 0.0, giro)
    w = Pared(o, (S0 - 3.4, T0), (S0 - 3.4, T1 - 0.6), (9, 5))
    farol_de_pared(w, 9.0, 3.0)


def modelo():
    o = Obra(1.2, alza=LLANO - planta.relieve().alto(*planta.sitio("ermita")[0]))
    del_sitio = planta.suelo("ermita")
    baja = planta.relieve().alto(*planta.sitio("ermita")[0]) - LLANO
    suelo = lambda s, t: del_sitio(s, t) + baja  # noqa: E731
    iglesia(o)
    convento(o, suelo)
    explanada(o, suelo)
    return o
