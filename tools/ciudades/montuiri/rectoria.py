"""La rectoría y la casa que cierra la terraza por poniente, de 1648 las dos, con su patio de árboles.

Medido: las plantas (Catastro), las alturas (láser del IGN) y, en la foto de la escalinata, la fachada de la casa que da a
ella: su alto, las dos ventanas y el farol. Visto en fotos: el portón y los ventanos de la que mira a la iglesia, la
piedra y los tejados. A ojo: las fachadas a la calle, de las que no hay foto.

Va en los ejes de la iglesia (`esglesia.py`) y con su altura 0.
"""
import numpy as np
from shapely.geometry import Point, Polygon

import escena
from calle import cadenas, farol_de_pared, persiana
from esglesia import CERO, TOSCA
from obra import Obra, Pared, arco, paredes, rect
from planta import relieve, sitio

SILLAR = (0.94, 0.90, 0.88)
TEJA_VIVA = (0.47, 0.28, 0.125)
REVOCO = (0.90, 0.82, 0.70)

# Cada cuerpo: esquinas en orden, con los dos aleros en los lados 1-2 y 3-4; alero, cumbre y las filas de sus ventanas.
RECTORIA = [(-37.55, 14.15), (-55.4, 14.4), (-55.6, 3.45), (-37.55, 3.2)]
AZOTEA = [(-67.4, 12.0), (-67.0, 9.7), (-66.6, 6.1), (-61.0, 6.3), (-60.6, 3.7), (-55.6, 3.45), (-55.4, 14.4), (-64.9, 14.6)]
CALLE = [(-66.6, 6.1), (-63.9, -14.2), (-52.5, -13.8), (-55.7, 3.5)]
ESQUINA = [(-63.2, -19.5), (-56.7, -19.0), (-57.7, -13.3), (-63.9, -14.2)]
FONDO = [(-56.7, -19.0), (-45.85, -18.3), (-47.1, -12.7), (-57.5, -13.8)]
ALA = [(-31.8, -18.5), (-37.35, -18.4), (-37.4, -6.3), (-31.8, -6.4)]
PORCHE = [(-37.4, -6.3), (-37.55, 3.2), (-41.0, 3.25), (-41.1, -6.2)]


def suelo():
    """La cuesta, en los ejes y la altura de la iglesia."""
    xz, r = escena.en(*sitio("esglesia")), relieve()
    return lambda s, t: r.alto(*xz(s, t)) - CERO


def persianas(w, u, y0, y1, ancho, abiertas=False):
    """Las de color teja, con cerco de sillar: cerradas, o abiertas contra el muro."""
    if not abiertas:
        return persiana(w, u, y0, y1, ancho, TEJA_VIVA, 0.0, marco=SILLAR, hondo=0.12)
    w.aro("sillares@grande", arco(u, y0, y1, ancho, "recto"), 0.17, 0.035, SILLAR)
    return w.ventana(u, y0, y1, ancho, 0.3, TEJA_VIVA)


def pie(piso, w):
    """Lo más alto que está el suelo a lo largo de una pared."""
    return max(piso(*(w.medio + w.d * u + w.n * 0.8)) for u in np.linspace(-w.largo / 2 + 0.3, w.largo / 2 - 0.3, 7))


def cuerpo(o, que, esquinas, alero, cumbre, otros, piso, filas, paso=3.7, material="piedra_tosca", color=TOSCA, hecho=None, vuelo=0.28):
    """Un cuerpo con su tejado: huecos en filas (altura desde el suelo de su pared) en lo que no tapa otro cuerpo.
    `hecho(w)` da los huecos de las paredes que se conocen por foto."""
    g = Polygon(esquinas)
    for w in paredes(o, g):
        y = pie(piso, w)
        fuera = Point(w.medio + w.n * 0.4)
        huecos = hecho(w, y) if hecho else None
        if huecos is None:
            huecos = []
            libre = w.largo - 2.4
            n = max(1, round(libre / paso)) if libre > 1.4 else 0
            for k in range(n):
                u = -w.largo / 2 + 1.2 + (k + 0.5) * libre / n
                p = Point(w.medio + w.d * u + w.n * 0.4)
                for a, b, ancho in filas:
                    if y + b < alero - 0.35 and not any(q.contains(p) and y + a < tapa for q, tapa in otros):
                        huecos.append(persianas(w, u, y + a, y + b, ancho, abiertas=(k * 5 + int(a)) % 3 == 1))
        w.muro(que, -6.5, alero, huecos, color, material)
        if w.largo > 3 and not any(q.contains(fuera) for q, _ in otros):
            cadenas(w, y - 0.6, alero - 0.1, SILLAR)
    if cumbre is not None:
        o.dos_aguas_de("tejados", esquinas, alero, cumbre, vuelo, material, color)
    o.choca_planta(g, alero if cumbre is None else (alero + max(np.atleast_1d(cumbre))) / 2, -5.0)


def modelo():
    at, _ = sitio("esglesia")
    o, piso = Obra(alza=CERO - relieve().alto(*at)), suelo()
    o.pisa = -1.2
    formas = {n: Polygon(c) for n, c in (("rectoria", RECTORIA), ("azotea", AZOTEA), ("calle", CALLE), ("esquina", ESQUINA), ("fondo", FONDO), ("ala", ALA), ("porche", PORCHE))}
    altos = {"rectoria": 5.7, "azotea": 5.9, "calle": 5.9, "esquina": 6.9, "fondo": 4.3, "ala": 5.45, "porche": 2.3}
    otros = lambda n: [(formas[k], altos[k]) for k in formas if k != n]  # noqa: E731

    def rectoria(w, y):
        if w.n[1] > 0.7:
            # La fachada a la calle: portal redondo de dovelas y ventanas grandes en la planta noble.
            portal = arco(0.6, y + 0.03, y + 3.05, 2.05, "medio")
            w.aro("sillares", portal, 0.50, 0.05, SILLAR, pie=y + 2.0)
            w.aro("sillares", portal, 0.28, 0.04, SILLAR, pie=y + 0.03)
            h = [w.puerta(0.6, y + 0.03, y + 3.05, 2.05, "medio", 0.45, (0.25, 0.145, 0.085))]
            h += [persianas(w, u, y + 4.15, y + 6.05, 1.15, abiertas=u > 4) for u in (-6.8, -3.1, 0.6, 4.3, 7.2)]
            h += [persianas(w, u, y + 1.15, y + 2.35, 0.95) for u in (-6.8, -3.4, 4.3)]
            for u in (-5.1, 6.0):
                farol_de_pared(w, u, y + 3.0)
            return h
        if w.n[0] > 0.7:
            # El testero que mira a la escalinata, que baja a su pie.
            return [persianas(w, u, 1.95, 3.75, 1.10, abiertas=u < 0) for u in (-2.7, 2.5)] + [persianas(w, -2.7, -0.95, 0.35, 0.95)]
        return None

    def ala(w, y):
        if w.n[1] > 0.7:
            # La de la foto: una ventana arriba, otra baja y el farol en la esquina.
            farol_de_pared(w, w.de(-32.05, -6.35), 3.0)
            return [persianas(w, w.de(s, -6.35), a, b, 1.05) for s in (-33.55, -35.9) for a, b in ((3.83, 4.95), (0.05, 1.62))]
        if w.n[0] > 0.7:
            u = lambda t: w.de(-31.8, t)  # noqa: E731
            h = [w.puerta(u(-13.7), y + 0.03, y + 2.65, 1.25, "recto", 0.30, (0.24, 0.11, 0.055), clavos=False)]
            w.aro("sillares@grande", h[0]["forma"], 0.20, 0.04, SILLAR, pie=y + 0.03)
            return h + [persianas(w, u(-11.3), y + 0.35, y + 1.25, 0.72), persianas(w, u(-17.0), y + 1.0, y + 2.1, 0.80), persianas(w, u(-15.4), y + 3.55, y + 4.75, 0.95), persianas(w, u(-9.6), y + 3.55, y + 4.75, 0.95)]
        return None

    cuerpo(o, "cuerpo", RECTORIA, altos["rectoria"], 7.0, otros("rectoria"), piso, [(1.1, 2.2, 0.95), (4.1, 5.7, 1.05)], hecho=rectoria)
    cuerpo(o, "cuerpo", AZOTEA, altos["azotea"] + 0.75, None, otros("azotea"), piso, [(1.1, 2.2, 0.95), (4.1, 5.5, 1.0)])
    o.tapa("cuerpo", "hormigon", formas["azotea"].buffer(-0.3, join_style="mitre"), altos["azotea"], (0.55, 0.57, 0.58))
    cuerpo(o, "cuerpo", CALLE, altos["calle"], 7.35, otros("calle"), piso, [(1.0, 2.3, 0.95), (4.4, 5.9, 1.05)])
    cuerpo(o, "cuerpo", ESQUINA, altos["esquina"], 8.1, otros("esquina"), piso, [(1.0, 2.3, 0.95), (4.0, 5.4, 1.0), (7.0, 8.1, 0.9)])
    cuerpo(o, "cuerpo", FONDO, altos["fondo"], 5.4, otros("fondo"), piso, [(1.0, 2.2, 0.95), (3.4, 4.7, 0.95)])
    # El ala que da a la terraza: el tejado cae hacia el norte, detrás de un pretil.
    cuerpo(o, "cuerpo", ALA, altos["ala"], None, otros("ala"), piso, [(0.9, 2.1, 0.9), (3.5, 4.8, 0.95)], hecho=ala)
    a, b, c, d = ALA
    o.dos_aguas_de("tejados", [a, b, c, d], 5.45, (5.45, 6.0), 0.3, "piedra_tosca", TOSCA)
    w = Pared(o, c, d, (-34.6, -12))
    w.bloque("cuerpo", -w.largo / 2, w.largo / 2, altos["ala"], 6.12, 0.0, TOSCA, "piedra_tosca", desde=-0.35)
    w.bloque("sillares", -w.largo / 2 - 0.05, w.largo / 2 + 0.05, 6.12, 6.24, 0.05, SILLAR, desde=-0.40)
    w._reves("cuerpo", -w.largo / 2, w.largo / 2, altos["ala"], 6.24, -0.38, TOSCA, "piedra_tosca")
    cuerpo(o, "cuerpo", PORCHE, altos["porche"], (2.3, 3.0), otros("porche"), piso, [(1.0, 2.1, 0.9)])
    # La tapia que cierra el patio por el norte, detrás de los árboles.
    tapia = Polygon([(-45.85, -18.35), (-37.35, -18.4), (-37.35, -17.95), (-45.85, -17.9)])
    y = max(piso(-45.85, -18.35), piso(-37.35, -18.4)) + 2.6
    o.prisma("tapias", tapia, -6.5, y, TOSCA, "piedra_tosca", color_tapa=SILLAR, cubierta="piedra_mares")
    o.choca_planta(tapia, y, -5.0)
    # Chimeneas.
    for s, t, y in ((-49.5, 10.6, 6.2), (-61.4, -9.5, 6.4), (-34.0, -15.2, 5.5)):
        o.prisma("chimeneas", rect(s - 0.32, s + 0.32, t - 0.26, t + 0.26), y - 0.4, y + 1.35, REVOCO, "revoco")
        o.cornisa("chimeneas", rect(s - 0.32, s + 0.32, t - 0.26, t + 0.26), y + 1.35, [(0.08, 0.07)], SILLAR)
        o.dos_aguas("chimeneas", s - 0.32, s + 0.32, t - 0.26, t + 0.26, y + 1.55, y + 1.80, vuelo=0.08, tejas=False)
    return o
