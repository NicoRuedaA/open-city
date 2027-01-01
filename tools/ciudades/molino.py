"""Molinos de viento de Mallorca: la torre redonda, la capucha, y las seis antenas con su celosía y sus cuerdas.

Lo usan los programas de cada ciudad. Los rumbos van en grados de `s` hacia `t`; las alturas, desde el suelo del modelo.
"""
import math

import numpy as np
import shapely
from shapely.geometry import Polygon

from obra import CIMIENTO, OSCURO, Pared, arco, paredes

ANTENA = (0.20, 0.17, 0.15)
CUERDA = (0.60, 0.58, 0.54)
SILLAR = (0.94, 0.91, 0.88)
TEJA_LLANA = (0.74, 0.52, 0.40)


def hacia(grados):
    return np.array([math.cos(math.radians(grados)), math.sin(math.radians(grados))])


def torre(o, centro, abajo, arriba, alto, color, material="piedra_tosca", pie=CIMIENTO, borde=None, hueca=None, n=32):
    """De radio `abajo` a `arriba`. `borde`, el color de su remate. `hueca`, si no tiene techo: a qué altura se le ve el
    suelo por dentro."""
    r = lambda y: abajo + (arriba - abajo) * y / alto  # noqa: E731
    o.torno("torre", material, centro, [(r(pie), pie), (r(alto / 2), alto / 2), (arriba, alto)], color, n)
    borde = color if borde is None else borde
    if hueca is None:
        o.torno("torre", "piedra_mares", centro, [(arriba, alto), (arriba - 0.10, alto + 0.09), (0.3, alto + 0.12)], borde, n)
        return
    dentro = arriba - 0.55
    o.torno("torre", "piedra_mares", centro, [(arriba, alto), (dentro, alto)], borde, n)
    o.torno("torre", material, centro, [(dentro, hueca), (dentro, alto)], np.array(color) * 0.85, n, dentro=True)
    o.torno("torre", "hormigon", centro, [(dentro, hueca), (0.0, hueca)], np.array(borde) * 0.8, n)


def hueco(o, centro, radio, rumbo, y0, y1, ancho, cerco, forma="recto", puerta=None):
    """Un ventano, o una puerta si se da el color de sus tablas, en una pared redonda de ese `radio`."""
    c, d = np.array(centro), hacia(rumbo)
    lado = np.array([-d[1], d[0]]) * ancho
    w = Pared(o, c + d * radio - lado, c + d * radio + lado, centro)
    f = arco(0, y0, y1, ancho, forma)
    w.aro("torre", f, 0.13, 0.07, cerco, pie=y0 if puerta else None)
    if puerta is None:
        w.panel("torre", "hueco", f, 0.02, OSCURO)
        return
    w.panel("torre", "tablas", f, 0.03, puerta)
    w.placa("torre@mediano", "tablas", shapely.box(-0.03, y0, 0.03, y1).intersection(shapely.Polygon(f)), 0.03, 0.05, np.array(puerta) * 0.7)


def capucha(o, centro, radio, y, alto, color, material="tablas", anillos=0):
    """El tejado de pico. Con `anillos`, hecho de aros que montan uno sobre otro."""
    if anillos:
        perfil = []
        for k in range(anillos):
            perfil += [(radio * (1 - k / anillos) + 0.05, y + alto * k / anillos), (radio * (1 - (k + 1) / anillos) + 0.012, y + alto * (k + 1) / anillos)]
    else:
        perfil = [(radio, y - 0.10), (radio, y), (0.05, y + alto)]
    o.torno("capucha", material, centro, perfil, color, 28)
    o.torno("capucha", "pintura", centro, [(0.05, y + alto - 0.05), (0.12, y + alto + 0.10), (0.0, y + alto + 0.30)], color, 10)


def antenada(o, centro, y, rumbo, largo=6.5, sale=3.1, celosia=(0.75, 0.95), giro=12.0, color=ANTENA, cubo=None, cuerda=CUERDA, paso=0.38, botalon=1.9, alza=5.0):
    """El eje, que mira hacia `rumbo`, y sus seis antenas de `largo` metros, `sale` metros delante del centro de la torre.
    `celosia`, lo que tiene de ancho a cada lado de la antena; sin ella, la antena desnuda, con el palo de su punta. `giro`,
    en qué postura están paradas; `alza`, lo que el eje mira hacia arriba, en grados."""
    q, a = math.radians(rumbo), math.radians(alza)
    f = np.array([math.cos(q) * math.cos(a), math.sin(q) * math.cos(a), math.sin(a)])
    lado = np.array([-math.sin(q), math.cos(q), 0.0])
    arriba = np.array([-math.cos(q) * math.sin(a), -math.sin(q) * math.sin(a), math.cos(a)])
    cubo = np.array(color) * 0.9 if cubo is None else cubo
    c = np.array([*centro, y]) + f * sale
    o.barra("antenas", "tablas", np.array([*centro, y]), c + f * 0.35, 0.32, cubo)
    o.barra("antenas", "tablas", c - f * 0.22, c + f * 0.24, 0.60, cubo)
    punta = c + f * (0.24 + botalon)
    if botalon:
        o.barra("antenas", "tablas", c, punta, 0.11, cubo)
    fines = []
    for k in range(6):
        g = math.radians(giro + 60 * k)
        d = lado * math.cos(g) + arriba * math.sin(g)
        # De la antena hacia atrás: contra las agujas del reloj visto de frente, y un poco hacia la torre.
        t = (lado * math.sin(g) - arriba * math.cos(g)) * 0.97 - f * 0.24
        fin = c + d * largo
        fines.append(fin)
        o.barra("antenas", "tablas", c, c + d * largo * 0.55, 0.19, color)
        o.barra("antenas", "tablas", c + d * largo * 0.55, fin, 0.14, color)
        if celosia:
            a0, a1 = -celosia[0], celosia[1]
            for v in np.linspace(a0, a1, max(3, round((a1 - a0) / 0.25) + 1)):
                if abs(v) > 0.10:
                    o.barra("antenas", "tablas", c + d * 1.15 + t * v, fin + t * v, 0.035, color)
            for x in np.arange(1.15, largo + 0.01, paso):
                o.barra("antenas", "tablas", c + d * x + t * a0, c + d * x + t * a1, 0.035, color)
        else:
            m = largo * 0.26
            o.barra("antenas", "tablas", fin, fin + t * m, 0.08, color)
            o.barra("antenas", "tablas", fin + t * m, c + d * largo * 0.24, 0.07, color)
        if botalon:
            o.barra("cuerdas@mediano", "pintura", punta, fin, 0.020, cuerda)
    for p, r in zip(fines, fines[1:] + fines[:1]):
        o.barra("cuerdas@mediano", "pintura", p, r, 0.022, cuerda)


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
