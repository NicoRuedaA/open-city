"""L'Ajuntament (1967) y su placeta: losas irregulares, dos escalones a la calle, verjas a los callejones hundidos.

Medido: la planta (Catastro); el sitio de la placeta, los árboles y las verjas, en la foto aérea del IGN; los escalones,
contra la calle, en las fotos. Visto en fotos: el porche de cinco arcos, el balcón corrido, los huecos y los colores.
A ojo: la fachada de detrás y las de los lados.

La altura 0 es el suelo de la placeta. `s` va hacia el nordeste y `t`, de la plaza hacia la calle de detrás.
"""
import math

import numpy as np
import shapely
from shapely.geometry import LineString, Polygon

from calle import banco, cica, farol, guirnalda, losas_rotas, verja
from obra import OSCURO, Obra, Pared, arco, huecos_regulares, paredes, rect
from planta import cambia, relieve, sitio

CERO = 163.72  # metros sobre el mar del suelo de la placeta: 1,78 por debajo del pie de la iglesia
OCRE = (0.92, 0.72, 0.42)
PIEDRA = (0.74, 0.70, 0.63)
GRIS = (0.66, 0.64, 0.62)
VERDE = (0.035, 0.21, 0.105)
S0, S1, PORCHE, FRENTE, DETRAS = -8.90, 8.80, -5.45, -2.55, 5.42
BALCON, ALERO, CUMBRE, HONDO = 3.55, 7.15, 8.60, -7.4
VANO = (S1 - S0) / 5

de_iglesia = cambia("esglesia", "ajuntament")


def placeta():
    """Su contorno, dado en los ejes de la iglesia."""
    return Polygon([de_iglesia(*p) for p in ((-10.9, 19.2), (6.45, 19.2), (6.85, 35.60), (-10.85, 36.25))])


def suelo(o):
    g = placeta()
    esq = list(g.exterior.coords)[:-1]
    # Las franjas: una por el borde y, por dentro, en aspa.
    borde = [LineString([esq[i], esq[(i + 1) % 4]]).buffer(0.40, cap_style="flat").intersection(g) for i in range(4)]
    c = np.array(g.centroid.coords[0])
    aspa = []
    for giro in (45, -45):
        d = np.array([math.cos(math.radians(giro)), math.sin(math.radians(giro))])
        n = np.array([-d[1], d[0]])
        for k in range(-3, 4):
            m = c + n * k * 4.6
            aspa.append(LineString([m - d * 16, m + d * 16]).buffer(0.17, cap_style="flat"))
    dentro = g.buffer(-0.40, join_style="mitre")
    tiras = [t for b in aspa for t in shapely.get_parts(b.intersection(dentro)) if t.geom_type == "Polygon" and t.area > 0.2]
    losas_rotas(o, "placeta", g, 0.0, borde + tiras)
    # El macizo: por delante, el canto de los escalones; a los lados, el muro que baja a los callejones.
    for k in range(4):
        w = Pared(o, esq[k], esq[(k + 1) % 4], c)
        w.muro("placeta", HONDO, -0.10, (), (0.92, 0.90, 0.90), "piedra_tosca")
        w.bloque("placeta", -w.largo / 2, w.largo / 2, -0.12, 0.004, 0.04, (0.95, 0.93, 0.90), "hormigon")
    # Un escalón intermedio que se pierde hacia levante, donde sube la calle.
    f = lambda s, t: de_iglesia(s, t)  # noqa: E731
    o.prisma("placeta", Polygon([f(-10.9, 18.80), f(-0.5, 18.80), f(-0.5, 19.25), f(-10.9, 19.25)]), -0.9, -0.225, (0.92, 0.89, 0.85), "hormigon")
    # Cajas para pisar, por franjas: el solar no está a escuadra con el edificio.
    o.choca_planta(g, 0.0, -1.4, 1.5)
    a, b = np.array(f(-10.9, 19.0)), np.array(f(-0.5, 19.0))
    o.choca(a[0], b[0], (a[1] + b[1]) / 2 - 0.22, (a[1] + b[1]) / 2 + 0.22, -0.225, -1.2)


def faroles():
    """Dónde van."""
    return [de_iglesia(s, t) for s, t in ((-10.1, 20.4), (-10.1, 33.6), (5.75, 20.4), (6.0, 33.2))]


def muebles(o):
    """Las verjas, los bancos y los faroles."""
    f = de_iglesia
    verja(o, f(-10.72, 19.9), f(-10.72, 35.9), 0.0)
    verja(o, f(6.32, 19.9), f(6.66, 35.4), 0.0)
    for t in (22.6, 26.4, 30.8):
        banco(o, *f(-9.75, t), 0.0, 90 + 2.3)
        banco(o, *f(5.35, t + 0.5), 0.0, 90 + 2.3)
    for s, t in faroles():
        farol(o, s, t, 0.0)
    for s, t in ((-3.4, 20.3), (-5.2, 20.1), (-8.7, 20.2), (4.9, 20.0)):
        cica(o, *f(s, t), 0.0, 1.0 + 0.2 * (s > -4))


def ventana_verde(w, u, y0, y1, ancho, abierta=False):
    """Hueco con sus persianas mallorquinas verdes y el cerco de piedra gris."""
    h = w.ventana(u, y0, y1, ancho, 0.24, VERDE, abiertos=abierta)
    w.aro("cuerpo", h["forma"], 0.20, 0.03, GRIS, "hormigon", pie=y0)
    return h


def edificio(o):
    # El cuerpo: bajo y planta noble hacia la placeta, y un sótano que da a la calle de detrás.
    w = Pared(o, (S0, FRENTE), (S1, FRENTE), (0, 0))
    u = lambda s: w.de(s, FRENTE)  # noqa: E731
    puerta = arco(u(0), 0.02, 2.50, 1.70, "recto")
    w.panel("puertas", "tablas", puerta, -0.30, (0.16, 0.10, 0.07))
    for k in (-1, 1):
        w.bloque("puertas@mediano", min(k * 0.05, k * 0.78), max(k * 0.05, k * 0.78), 0.20, 1.05, -0.26, (0.20, 0.13, 0.09), "tablas", desde=-0.30)
        w.bloque("puertas@mediano", min(k * 0.10, k * 0.74), max(k * 0.10, k * 0.74), 1.18, 2.36, -0.27, (0.07, 0.08, 0.08), "vidrio", desde=-0.30)
    w.aro("cuerpo", puerta, 0.22, 0.04, GRIS, "hormigon", pie=0.02)
    huecos = [{"forma": puerta, "hondo": 0.30}]
    for s in (-2 * VANO, -VANO, VANO, 2 * VANO):
        huecos.append(w.ventana(u(s), 0.95, 2.25, 1.35, 0.24))
        w.aro("cuerpo", huecos[-1]["forma"], 0.18, 0.03, GRIS, "hormigon")
        for d in np.linspace(-0.60, 0.60, 9):
            w.bloque("rejas@mediano", u(s) + d - 0.008, u(s) + d + 0.008, 0.93, 2.27, 0.05, (0.03, 0.03, 0.03), "hierro", desde=0.034)
        for h in (0.95, 1.6, 2.25):
            w.bloque("rejas@mediano", u(s) - 0.68, u(s) + 0.68, h - 0.01, h + 0.01, 0.055, (0.03, 0.03, 0.03), "hierro", desde=0.034)
    for k in range(-2, 3):
        huecos.append(ventana_verde(w, u(k * VANO * 0.91), BALCON + 0.08, BALCON + 2.52, 1.16, k == 0))
    w.muro("cuerpo", HONDO, ALERO, huecos, OCRE, "revoco")
    # El tablón de anuncios y un rótulo inventado.
    for s in (1.75, 5.35):
        w.bloque("tablones@mediano", u(s) - 0.42, u(s) + 0.42, 1.05, 2.0, 0.06, (0.24, 0.14, 0.08), "tablas")
        w.bloque("tablones@mediano", u(s) - 0.36, u(s) + 0.36, 1.11, 1.94, 0.075, (0.85, 0.84, 0.80), "pintura", desde=0.06)
    # Los lados y la fachada de la calle de detrás.
    o.pisa = -5.4
    for a, b in (((S0, DETRAS), (S0, FRENTE)), ((S1, FRENTE), (S1, DETRAS))):
        v = Pared(o, a, b, (0, 1.4))
        h = [ventana_verde(v, x, y, y + 1.35, 1.05) for x in (-2.0, 2.0) for y in (0.95, BALCON + 0.95)]
        h += [v.ventana(2.0 if v.n[0] < 0 else -2.0, -3.1, -2.1, 1.0, 0.24)]
        v.muro("cuerpo", HONDO, ALERO, h, OCRE, "revoco")
    v = Pared(o, (S1, DETRAS), (S0, DETRAS), (0, 0))
    h = [ventana_verde(v, k * 3.3, y, y + 1.4, 1.1) for k in (-2, -1, 0, 1, 2) for y in (0.95, BALCON + 0.95)]
    h += [v.puerta(k * 3.3, -5.45, -2.75, 1.5 if k else 2.6, "recto", 0.25, (0.05, 0.16, 0.10), False) for k in (-1, 0, 2)] + [v.ventana(k * 3.3, -4.1, -2.9, 1.2, 0.24) for k in (-2, 1)]
    v.muro("cuerpo", HONDO, ALERO, h, OCRE, "revoco")
    v.bloque("cuerpo", -v.largo / 2, v.largo / 2, HONDO, -4.75, 0.04, PIEDRA, "piedra_tosca")
    o.pisa = 0.0
    for p in paredes(o, rect(S0, S1, FRENTE, DETRAS)):
        p.bloque("cuerpo", -p.largo / 2, p.largo / 2, ALERO - 0.26, ALERO, 0.10, (0.93, 0.86, 0.72), "revoco")
    o.dos_aguas("tejado", S0, S1, FRENTE, DETRAS, ALERO, CUMBRE, vuelo=0.45, testero="revoco", color_testero=OCRE)
    # Las placas solares del faldón de detrás.
    m = (FRENTE + DETRAS) / 2
    y = lambda t: CUMBRE - (t - m) * (CUMBRE - ALERO) / (DETRAS - m) + 0.30  # noqa: E731
    for k in range(9):
        for a, b in ((m + 0.55, m + 1.95), (m + 2.05, m + 3.45)):
            s = -1.6 + 1.02 * k
            o.cara("placas", "vidrio", [(s, a, y(a)), (s + 0.98, a, y(a)), (s + 0.98, b, y(b)), (s, b, y(b))], (0, 0, 1), (0.05, 0.07, 0.14))
    o.prisma("chimeneas", rect(-3.4, -2.8, 0.2, 0.8), CUMBRE - 0.5, CUMBRE + 0.75, OCRE, "revoco")
    o.choca(S0, S1, FRENTE, DETRAS, CUMBRE, HONDO)


def porche(o):
    """Cinco arcos rebajados sobre pilares de piedra, y encima el balcón corrido con balaustres."""
    grueso = 0.42
    for cara, (a, b, dentro) in enumerate((((S0, PORCHE), (S1, PORCHE), (0, 0)), ((S1, PORCHE + grueso), (S0, PORCHE + grueso), (0, -9)))):
        w = Pared(o, a, b, dentro)
        huecos = [{"forma": arco(-w.largo / 2 + (k + 0.5) * VANO, 0.0, 2.92, VANO - 0.46, "rebajado"), "hondo": grueso if cara == 0 else 0.0} for k in range(5)]
        w.muro("cuerpo", 0.0, BALCON - 0.28, huecos, OCRE, "revoco")
    for a, b, dentro in (((S0, FRENTE), (S0, PORCHE), (0, -4)), ((S1, PORCHE), (S1, FRENTE), (0, -4))):
        w = Pared(o, a, b, dentro)
        w.muro("cuerpo", HONDO, BALCON - 0.28, [{"forma": arco(0.0, 0.0, 2.92, 2.0, "rebajado"), "hondo": grueso}], OCRE, "revoco")
        v = Pared(o, np.add(b, w.n * -grueso), np.add(a, w.n * -grueso), (20 * np.sign(a[0]), -4))
        v.muro("cuerpo", 0.0, BALCON - 0.28, [{"forma": arco(0.0, 0.0, 2.92, 2.0, "rebajado"), "hondo": 0.0}], OCRE, "revoco")
    for k in range(6):
        s = S0 + k * VANO
        s = min(max(s, S0 + 0.24), S1 - 0.24)
        o.prisma("pilares", rect(s - 0.25, s + 0.25, PORCHE - 0.03, PORCHE + grueso + 0.03), 0.0, 2.24, (0.92, 0.92, 0.98))
        o.prisma("pilares", rect(s - 0.29, s + 0.29, PORCHE - 0.07, PORCHE + grueso + 0.07), 2.24, 2.36, PIEDRA, "hormigon", base=True)
        o.prisma("pilares", rect(s - 0.28, s + 0.28, PORCHE - 0.06, PORCHE + grueso + 0.06), 0.0, 0.30, PIEDRA, "hormigon")
        o.choca(s - 0.25, s + 0.25, PORCHE, PORCHE + grueso, 3.2)
    # Techo, suelo y el balcón.
    o.tapa("cuerpo", "revoco", rect(S0, S1, PORCHE, FRENTE), BALCON - 0.28, (0.92, 0.88, 0.80), abajo=True)
    o.tapa("porche", "losa_clara", rect(S0, S1, PORCHE - 0.05, FRENTE), 0.02, (0.90, 0.88, 0.86))
    g = rect(S0 - 0.14, S1 + 0.14, PORCHE - 0.14, FRENTE)
    o.prisma("cuerpo", g, BALCON - 0.28, BALCON - 0.10, (0.88, 0.84, 0.76), "revoco", tapa=False, base=True)
    o.prisma("cuerpo", rect(S0 - 0.22, S1 + 0.22, PORCHE - 0.22, FRENTE), BALCON - 0.10, BALCON, PIEDRA, "hormigon", base=True)
    for a, b in (((S0, PORCHE - 0.04), (S1, PORCHE - 0.04)), ((S0 - 0.04, FRENTE), (S0 - 0.04, PORCHE)), ((S1 + 0.04, PORCHE), (S1 + 0.04, FRENTE))):
        Pared(o, a, b, (0, 0)).balaustrada(BALCON, 0.96, 0.27, 0.0, 0.22, PIEDRA, pilares=VANO, material="hormigon")
    o.choca(S0, S1, PORCHE - 0.2, FRENTE, BALCON, BALCON - 0.3)
    # Los faroles del techo del porche.
    for k in range(5):
        s = S0 + (k + 0.5) * VANO
        o.barra("faroles@mediano", "hierro", (s, -4.0, 2.75), (s, -4.0, BALCON - 0.28), 0.02, (0.04, 0.04, 0.04))
        o.tronco("faroles@mediano", list(rect(s - 0.08, s + 0.08, -4.08, -3.92).exterior.coords)[:-1], list(rect(s - 0.12, s + 0.12, -4.12, -3.88).exterior.coords)[:-1], 2.45, 2.75, (0.72, 0.68, 0.55), "pintura")
    # Los tres mástiles.
    o.barra("mastiles@grande", "hierro", (0, PORCHE - 0.10, BALCON + 0.3), (0, PORCHE - 0.16, 9.2), 0.055, (0.30, 0.24, 0.16))
    for k in (-1, 1):
        o.barra("mastiles@grande", "hierro", (k * 1.35, PORCHE - 0.10, BALCON + 0.55), (k * 3.25, PORCHE - 1.15, 7.0), 0.05, (0.30, 0.24, 0.16))


# (s, t, y) de donde cuelga cada bandera, y hacia dónde vuela, en grados desde `s`.
BANDERAS = ((0.0, PORCHE - 0.16, 9.1), (-3.15, PORCHE - 1.10, 6.9), (3.15, PORCHE - 1.10, 6.9))


def modelo():
    at, _ = sitio("ajuntament")
    o = Obra(alza=CERO - relieve().alto(*at))
    suelo(o)
    muebles(o)
    edificio(o)
    porche(o)
    # Las guirnaldas, del balcón a las palmeras de la terraza.
    guirnalda(o, (0.0, PORCHE - 0.16, 7.9), (*de_iglesia(-10.7, 6.9), 7.4), 1.3, 26)
    guirnalda(o, (0.0, PORCHE - 0.16, 7.9), (*de_iglesia(3.9, 5.7), 7.4), 1.3, 26)
    return o
