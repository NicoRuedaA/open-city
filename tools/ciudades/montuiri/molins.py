"""Los molinos del Molinar, de norte a sur, y el d'en Gospet, con las casas en las que están metidos.

Medido: las plantas y el radio de cada torre (Catastro); lo alto de las cinco torres que asoman en la foto del pueblo hecha
desde el campo, al sur, calculando antes dónde estaba la cámara (`docs/aprendizaje/montuiri.md`); las demás, por el láser del
IGN y por su sombra en la foto aérea. Visto en fotos: Can Nofre y su patio. A ojo: las fachadas de las otras casas.

Can Ferrando, con su plaza, va en `ferrando.py`.
"""
import numpy as np
import shapely
from shapely.geometry import Polygon

from calle import losas_rotas, parra, persiana
from molino import antenada, capucha, hueco, torre
from obra import CIMIENTO, Obra, arco, paredes, rect
from planta import cuerpos, suelo

TOSCA = (1.02, 0.97, 0.90)
SILLAR = (0.94, 0.91, 0.88)
CLARA = (0.98, 0.96, 0.93)
CREMA = (0.86, 0.78, 0.66)
TEJA_LLANA = (0.74, 0.52, 0.40)
HORMIGON = (0.92, 0.90, 0.86)
PARDO = (0.27, 0.15, 0.09)
VERDE = (0.045, 0.20, 0.11)
GRIS = (0.42, 0.40, 0.38)


def cuerpo(o, planta, alto, color, material="piedra_tosca", pretil=0.5, huecos=None, azotea=TEJA_LLANA, pie=CIMIENTO, remate=SILLAR):
    """Una casa de terrado: sus paredes, con los huecos que diga `huecos(w)`, el pretil y el suelo de la azotea."""
    planta = planta if hasattr(planta, "geom_type") else Polygon(planta)
    for w in paredes(o, planta):
        w.muro("casas", pie, alto + pretil, huecos(w) if huecos else (), color, material)
        if pretil:
            w.bloque("casas", -w.largo / 2, w.largo / 2, alto + pretil - 0.14, alto + pretil, 0.05, remate, desde=-0.24)
            w._reves("casas", -w.largo / 2, w.largo / 2, alto - 0.05, alto + pretil, -0.24, np.array(remate) * 0.92)
    o.tapa("casas", "hormigon", planta.buffer(-0.15, join_style="mitre"), alto, azotea)
    o.choca_planta(planta, alto + pretil, pie)


def tres_creus():
    """En la esquina del carrer Major con el Molinar: una casa de una planta, con la torre en medio del terrado."""
    o = Obra(1.3)
    casa = cuerpos("tres_creus")[3][1]

    def huecos(w):
        if w.largo > 9 and w.n[1] > 0.5:
            u = w.de(1.6, 6.2)
            puerta = w.puerta(u, 0.10, 2.95, 1.55, "medio", 0.35, PARDO)
            w.aro("casas", puerta["forma"], 0.30, 0.05, SILLAR, pie=0.05)
            return [puerta] + [persiana(w, w.de(s, 6.2), 1.05, 2.45, 0.95, VERDE, marco=SILLAR) for s in (-5.4, -2.4, 4.4)]
        if w.n[0] < -0.5 and w.largo > 5:
            return [persiana(w, u, 1.15, 2.45, 0.9, VERDE, marco=SILLAR) for u in (-2.6, 1.4)]
        return []

    cuerpo(o, casa, 3.9, TOSCA, huecos=huecos)
    losas_rotas(o, "casas", casa.buffer(-0.3), 3.93)
    torre(o, (0, 0), 2.0, 1.88, 9.1, TOSCA, borde=SILLAR)
    for rumbo, y in ((60, 7.6), (150, 6.6), (-60, 5.6)):
        hueco(o, (0, 0), 1.93, rumbo, y, y + 0.62, 0.48, SILLAR)
    hueco(o, (0, 0), 1.96, 100, 3.95, 5.85, 0.85, SILLAR, puerta=PARDO)
    # Arriba lleva una cubierta baja de hierro y cristal, como una rueda.
    o.torno("capucha", "vidrio", (0, 0), [(1.72, 9.22), (0.25, 9.85)], (0.30, 0.34, 0.37), 20)
    o.torno("capucha", "hierro", (0, 0), [(1.80, 9.10), (1.80, 9.24), (1.70, 9.26)], GRIS, 20)
    o.torno("capucha", "hierro", (0, 0), [(0.30, 9.84), (0.30, 9.96), (0.0, 10.02)], GRIS, 12)
    for q in np.linspace(0, 2 * np.pi, 13)[:-1]:
        o.barra("capucha@mediano", "hierro", (1.74 * np.cos(q), 1.74 * np.sin(q), 9.25), (0.28 * np.cos(q), 0.28 * np.sin(q), 9.89), 0.05, GRIS)
    # Lo de detrás: dos cuerpos bajos y la casita de dos plantas.
    cuerpo(o, cuerpos("tres_creus")[0][1], 3.0, CLARA, "revoco", 0.35, azotea=HORMIGON, remate=CLARA)
    cuerpo(o, cuerpos("tres_creus")[1][1], 6.1, CREMA, "revoco", 0.35, lambda w: [persiana(w, 0, 3.9, 5.2, 0.9, VERDE, marco=CLARA)] if w.largo > 5 else [], HORMIGON, remate=CLARA)
    o.choca(-1.7, 1.7, -1.7, 1.7, 9.3, 3.5)
    return o


def can_nofre():
    """El único que conserva la antenada antigua, sin velas ni celosía. La fachada del patio, como en la foto."""
    o = Obra(1.4)
    casa = Polygon([(-4.1, -5.2), (5.7, -4.0), (6.1, 5.0), (-3.1, 7.3)])
    ala = Polygon([(5.7, -4.0), (17.8, -4.5), (17.8, 5.0), (12.8, 5.8), (6.2, 7.2), (6.1, 5.0)])

    def patio(w):
        if w.n[1] < 0.7:
            return []
        # De izquierda a derecha, según la foto: la puerta, la ventana de arco y, encima de la puerta, un ventanuco.
        u = lambda f: (w.de(-3.1, 7.3) + f * w.largo * (1 if w.d[0] > 0 else -1))  # noqa: E731
        puerta = w.puerta(u(0.20), 0.08, 2.25, 1.12, "recto", 0.16, PARDO, clavos=False)
        w.bloque("casas", u(0.20) - 0.95, u(0.20) + 0.95, 2.25, 2.75, 0.03, CREMA, "revoco")
        w.aro("casas", puerta["forma"], 0.26, 0.03, CREMA, "revoco", pie=0.08)
        medio = arco(u(0.44), 0.55, 2.20, 0.62, "medio")
        w.panel("puertas", "tablas", medio, -0.12, PARDO)
        w.aro("casas", medio, 0.16, 0.03, CREMA, "revoco")
        alto = arco(u(0.24), 3.05, 3.50, 0.42, "recto")
        w.aro("casas", alto, 0.20, 0.03, SILLAR)
        w.bloque("casas", u(0.035) - 0.16, u(0.035) + 0.16, 0.95, 1.30, 0.03, PARDO, "pintura")
        # El banco de piedra, el farol y la salida de humos.
        w.bloque("casas", *sorted((u(0.0), u(0.12))), -0.4, 0.48, 0.45, SILLAR)
        o.barra("hierros@mediano", "hierro", w.p(u(0.505), 1.35, 0.10), w.p(u(0.505), 2.25, 0.10), 0.13, (0.10, 0.10, 0.10))
        w.bloque("casas", -w.largo / 2, w.largo / 2, 4.32, 4.44, 0.10, SILLAR)
        return [puerta, {"forma": medio, "hondo": 0.12}, {"forma": alto, "hondo": 0.3, "fondo": "hueco"}]

    def lado(w):
        if w.n[0] < -0.8 and w.largo < 3:
            # El costado que mira al patio: contraventana arriba y reja abajo.
            w.bloque("postigos@grande", -0.55, 0.55, 3.05, 4.45, 0.05, (0.13, 0.09, 0.07), "tablas")
            f = arco(0, 1.05, 1.80, 0.72, "recto")
            w.aro("casas", f, 0.16, 0.03, CREMA, "revoco")
            for x in np.linspace(-0.27, 0.27, 5):
                w.bloque("hierros@pequeno", x - 0.012, x + 0.012, 1.05, 1.80, -0.05, (0.08, 0.08, 0.08), "hierro", desde=-0.08)
            return [{"forma": f, "hondo": 0.25, "fondo": "hueco"}]
        if w.n[1] > 0.6:
            return [persiana(w, u, 1.1, 2.5, 1.0, PARDO, marco=SILLAR) for u in ((-1.6, 1.6) if w.largo > 5.5 else (0,))]
        return []

    cuerpo(o, casa, 4.42, TOSCA, pretil=0.52, huecos=patio, azotea=(0.80, 0.70, 0.58))
    cuerpo(o, ala, 5.3, TOSCA, pretil=0.45, huecos=lado)
    torre(o, (0, 0), 2.33, 2.12, 13.5, TOSCA, borde=SILLAR)
    hueco(o, (0, 0), 2.13, 76, 12.2, 12.72, 0.5, SILLAR)
    hueco(o, (0, 0), 2.18, 165, 9.7, 10.5, 0.45, SILLAR)
    hueco(o, (0, 0), 2.24, 120, 4.45, 6.35, 0.85, SILLAR, puerta=PARDO)
    o.torno("torre", "piedra_tosca", (0, 0), [(1.86, 13.55), (1.80, 14.05), (1.70, 14.08)], TOSCA, 28)
    capucha(o, (0, 0), 1.74, 14.05, 2.35, (0.50, 0.46, 0.42), "tablas", 7)
    antenada(o, (0, 0), 14.0, 92, 6.8, 3.55, None, 3.0, color=(0.25, 0.19, 0.16), botalon=1.6)
    parra(o, (-2.6, 7.35), (4.6, 5.50), suelo("can_nofre"), 2.75)
    # El patio, de hormigón claro.
    patio_ = Polygon([(-11.8, 7.6), (-3.1, 7.4), (6.05, 5.1), (6.0, 7.3), (5.6, 15.2), (0.3, 15.3), (-1.0, 13.6), (-6.9, 10.2), (-11.2, 11.2)])
    o.tapa("patio", "hormigon", patio_, 0.13, HORMIGON)
    o.prisma("patio", patio_, -0.6, 0.13, np.array(HORMIGON) * 0.9, "hormigon", tapa=False)
    o.choca(-1.9, 1.9, -1.9, 1.9, 14.0, 4.0)
    return o


def molinar_39():
    """La torre pelada que asoma detrás del número 39."""
    o = Obra(1.3)
    c = cuerpos("molinar_39")
    calle = c[1][1]

    def huecos(w):
        if w.n[0] < -0.8:
            puerta = w.puerta(1.9, 0.05, 2.7, 1.35, "medio", 0.3, PARDO)
            w.aro("casas", puerta["forma"], 0.24, 0.05, SILLAR, pie=0.05)
            return [puerta] + [persiana(w, u, y0, y1, 1.0, VERDE, marco=SILLAR) for u, y0, y1 in ((-2.6, 0.95, 2.35), (-2.6, 3.95, 5.35), (1.9, 3.95, 5.35))]
        if w.n[0] > 0.8:
            return [persiana(w, u, 3.95, 5.35, 1.0, VERDE, marco=SILLAR) for u in (-2.4, 2.4)]
        return []

    for w in paredes(o, calle):
        w.muro("casas", CIMIENTO, 6.2, huecos(w), TOSCA, "piedra_tosca")
    e = [(-13.7, -5.7), (-13.7, 4.2), (-4.0, 6.3), (-4.6, -4.1)]
    o.dos_aguas_de("tejado", e, 6.2, 8.0, 0.3, "piedra_tosca", TOSCA)
    o.choca_planta(calle, 7.0, CIMIENTO)
    for k, (h, color, material) in ((0, (3.1, CREMA, "revoco")), (2, (0.9, CLARA, "revoco"))):
        cuerpo(o, c[k][1], h, color, material, 0.35 if k == 0 else 0.0, azotea=TEJA_LLANA if k == 0 else HORMIGON, remate=CLARA)
    norte, sur = rect(-3.3, 5.1, -6.3, -1.75), rect(-3.1, 5.3, -1.75, 3.6)
    for w in paredes(o, norte):
        w.muro("casas", CIMIENTO, 3.6, (), CREMA, "revoco")
    o.dos_aguas("tejado", -3.3, 5.1, -6.3, -1.75, 3.6, 4.5, "s", 0.25, "revoco", CREMA)
    o.choca_planta(norte, 4.0, CIMIENTO)
    cuerpo(o, sur, 3.7, CLARA, "revoco", 0.6, lambda w: [persiana(w, 0, 1.0, 2.4, 1.1, VERDE, marco=CLARA)] if w.n[1] > 0.7 else [], CLARA, remate=CLARA)
    torre(o, (0, 0), 1.86, 1.74, 13.7, TOSCA, borde=CLARA, hueca=12.6)
    for rumbo, y in ((85, 11.6), (-20, 9.3), (170, 7.6)):
        hueco(o, (0, 0), 1.78, rumbo, y, y + 0.7, 0.48, SILLAR)
    o.barra("hierros@mediano", "hierro", (-1.5, 0.6, 12.6), (-1.5, 0.6, 16.6), 0.05, GRIS)
    o.choca(-1.5, 1.5, -1.5, 1.5, 13.7, 3.5)
    return o


def molinar_sud():
    """Una torre sola, sin techo, en medio de un corral."""
    o = Obra(1.6)
    torre(o, (0, 0), 2.45, 2.28, 8.1, TOSCA, hueca=5.6)
    hueco(o, (0, 0), 2.45, 165, 0.0, 2.05, 1.0, SILLAR, puerta=PARDO)
    for rumbo, y in ((60, 5.9), (200, 4.2), (-50, 5.2)):
        hueco(o, (0, 0), 2.37, rumbo, y, y + 0.7, 0.5, SILLAR)
    o.choca(-2.05, 2.05, -2.05, 2.05, 8.1, -1.0)
    return o


def molinar_ultim():
    """El que está junto a la casa grande del final de la calle."""
    o = Obra(1.4)
    s = suelo("molinar_ultim")
    torre(o, (0, 0), 2.36, 2.22, 7.2, TOSCA, borde=CLARA, hueca=6.5, pie=-2.0)
    hueco(o, (0, 0), 2.36, 150, 0.0, 2.0, 0.95, SILLAR, puerta=PARDO)
    for rumbo, y in ((60, 5.2), (240, 4.6)):
        hueco(o, (0, 0), 2.29, rumbo, y, y + 0.66, 0.5, SILLAR)
    o.choca(-2.0, 2.0, -2.0, 2.0, 7.2, -1.5)
    y = s(-16, 9.6)
    casa_ = Polygon([(-26.9, 1.6), (-6.95, 1.1), (-6.9, 8.4), (-26.9, 9.2)])
    baja = Polygon([(-26.8, -3.6), (-15.6, -3.5), (-14.7, -1.1), (-7.1, -0.8), (-6.95, 1.1), (-26.9, 1.6)])

    def huecos(w):
        if w.largo < 5 or w.n[0] > 0.8:
            return []
        n = 5 if w.largo > 12 else 2
        us = [(k - (n - 1) / 2) * w.largo / n for k in range(n)]
        salida = [persiana(w, u, y + 3.7, y + 5.0, 1.0, VERDE, marco=SILLAR) for u in us]
        for k, u in enumerate(us):
            if k == n // 2 and w.n[1] > 0.5:
                salida.append(w.puerta(u, y + 0.05, y + 2.7, 1.5, "medio", 0.3, PARDO))
                w.aro("casas", salida[-1]["forma"], 0.24, 0.05, SILLAR, pie=y + 0.05)
            else:
                salida.append(persiana(w, u, y + 0.95, y + 2.35, 1.0, VERDE, marco=SILLAR))
        return salida

    for w in paredes(o, casa_):
        w.muro("casas", y - 2.0, y + 6.0, huecos(w) if w.n[1] > -0.5 else (), CREMA, "revoco")
    for w in paredes(o, baja):
        w.muro("casas", y - 2.0, y + 6.0, huecos(w) if w.n[1] < -0.5 else (), CREMA, "revoco")
    # Un solo tejado grande, con la cumbrera sobre el muro del medio.
    o.dos_aguas_de("tejado", [(-26.9, 9.2), (-6.9, 8.4), (-7.0, -1.0), (-26.9, -3.6)], y + 5.9, y + 7.9, 0.35, "revoco", CREMA)
    for a, b in ((-20.0, 4.6), (-11.0, 3.6)):
        g = rect(a - 0.35, a + 0.35, b - 0.35, b + 0.35)
        o.prisma("chimeneas", g, y + 6.0, y + 8.9, CREMA, "revoco")
        o.cornisa("chimeneas", g, y + 8.9, [(0.08, 0.10), (0.10, -0.05)], TEJA_LLANA, "revoco")
    o.choca_planta(casa_, y + 7.0, y - 1.5)
    o.choca_planta(baja, y + 6.0, y - 1.5)
    return o


def molinar_744():
    """Una torre baja y pelada, delante de una casa nueva."""
    o = Obra(1.6)
    torre(o, (0, 0), 2.30, 2.12, 7.8, TOSCA, borde=CLARA, hueca=7.2, pie=-2.5)
    hueco(o, (0, 0), 2.30, 180, 0.0, 2.0, 0.95, SILLAR, puerta=PARDO)
    hueco(o, (0, 0), 2.18, 100, 5.4, 6.1, 0.5, SILLAR)
    o.choca(-1.95, 1.95, -1.95, 1.95, 7.8, -2.0)
    return o


def molinar_774():
    """El último, que sale del terrado de una casa de comidas."""
    o = Obra(1.5)
    torre(o, (0, 0), 2.42, 2.25, 8.4, TOSCA, borde=CLARA, hueca=7.4, pie=-2.5)
    for rumbo, y in ((120, 6.2), (30, 5.0)):
        hueco(o, (0, 0), 2.32, rumbo, y, y + 0.7, 0.5, SILLAR)
    o.choca(-2.05, 2.05, -2.05, 2.05, 8.4, -2.0)
    return o


def gospet():
    """El molino d'en Gospet, en el campo, al pie de poniente: casa encalada de terrados y la torre con tejado llano."""
    o = Obra(1.0)
    casa_ = cuerpos("gospet")[0][1]
    terrado = max(shapely.get_parts(casa_.intersection(rect(-12, 8, -6, 5.82))), key=lambda g: g.area).union(rect(-1.12, 1.88, 5.6, 6.82))

    def huecos(w):
        if w.largo < 2.4:
            return []
        if w.n[1] > 0.7 and w.largo > 5:
            puerta = w.puerta(0.6, 0.05, 2.5, 1.3, "medio", 0.3, PARDO)
            w.aro("casas", puerta["forma"], 0.2, 0.05, SILLAR, pie=0.05)
            return [puerta, persiana(w, -1.7, 1.0, 2.2, 0.95, VERDE)]
        return [persiana(w, 0, 1.0, 2.2, 1.0, VERDE)]

    cuerpo(o, terrado, 3.3, CREMA, "revoco", 0.45, huecos, (0.90, 0.82, 0.70), remate=CLARA)
    # Lo de teja, en escuadra alrededor de un patinillo.
    for (s0, s1, t0, t1), eje, cumbre in (((1.88, 5.88, 5.82, 11.32), "t", 4.4), ((-1.12, 1.88, 8.82, 11.32), "s", 4.0)):
        for w in paredes(o, rect(s0, s1, t0, t1)):
            w.muro("casas", CIMIENTO, 3.2, huecos(w) if w.largo > 5 else (), CREMA, "revoco")
        o.dos_aguas("tejado", s0, s1, t0, t1, 3.2, cumbre, eje, 0.3, "revoco", CREMA)
        o.choca_planta(rect(s0, s1, t0, t1), 3.6, CIMIENTO)
    torre(o, (0, 0), 1.95, 1.84, 7.6, CREMA, "revoco", borde=TEJA_LLANA)
    o.torno("torre", "hormigon", (0, 0), [(1.70, 7.72), (0.0, 7.80)], TEJA_LLANA, 28)
    o.torno("torre", "revoco", (0, 0), [(1.90, 7.45), (1.98, 7.50), (1.98, 7.68), (1.72, 7.72)], CLARA, 28)
    for rumbo, y in ((100, 5.6), (200, 4.9), (-20, 5.4)):
        hueco(o, (0, 0), 1.88, rumbo, y, y + 0.8, 0.6, CLARA, "medio")
    o.choca(-1.6, 1.6, -1.6, 1.6, 7.7, 3.0)
    return o
