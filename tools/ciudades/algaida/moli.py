"""El molino de viento de Algaida, a la entrada del pueblo, con sus casas bajas.

Medido: la planta (Catastro) y las alturas de la torre y de las casas (láser del IGN). Visto en fotos: el cono rojo, las
seis aspas de celosía con sus vientos, el portal de arco y las bóvedas que asoman sobre la calle.
"""
import math

import numpy as np

import molino
from obra import CIMIENTO, Obra, Pared, arco, paredes, rect
from planta import cuerpos

PIEDRA = (1.0, 0.94, 0.82)
CLARA = (1.0, 0.97, 0.90)
HIERRO = (0.13, 0.12, 0.12)
ROJO = (0.42, 0.12, 0.10)
CENTRO, RADIO, ALTO = (8.6, 1.55), 2.15, 9.6


def modelo():
    o = Obra(1.2)
    casas = cuerpos("moli")[2][1]
    # Las casas: mampostería, con la terraza a la vista y un pretil bajo.
    for w in paredes(o, casas):
        huecos, calle = [], w.n[1] > 0.7
        if w.largo > 9 and calle:
            # A la calle: el portal grande de arco y, al lado, puertas y ventanos.
            huecos.append(w.puerta(w.largo * 0.18, 0.05, 3.0, 2.1, "medio", 0.4, (0.40, 0.30, 0.20)))
            w.aro("casas", huecos[-1]["forma"], 0.3, 0.05, CLARA, pie=0.05)
            for u in (-w.largo * 0.12, -w.largo * 0.36):
                huecos.append(w.puerta(u, 0.05, 2.2, 0.95, "recto", 0.35, (0.34, 0.25, 0.17), clavos=False))
        elif w.largo > 5:
            for u in np.arange(-w.largo / 2 + 2.2, w.largo / 2 - 1.5, 4.4):
                huecos.append(w.ventana(float(u), 1.3, 2.3, 0.7, 0.3))
        w.muro("casas", CIMIENTO, 3.75, huecos, PIEDRA, "piedra_mamposteria")
        w.bloque("casas", -w.largo / 2, w.largo / 2, 3.75, 3.95, 0.05, CLARA, desde=-0.28)
        w._reves("casas", -w.largo / 2, w.largo / 2, 3.5, 3.95, -0.28, CLARA)
    o.tapa("casas", "hormigon", casas.buffer(-0.2, join_style="mitre"), 3.6, (0.70, 0.62, 0.54))
    # Las bóvedas de piedra de los almacenes.
    for t in (-10.6, -6.6, -2.4, 1.6):
        perfil = [(t + 1.7 * math.cos(q), 3.6 + 1.05 * math.sin(q)) for q in np.linspace(0, math.pi, 9)]
        s1 = 5.8 if t < -4 else 1.0 if t < 1 else -3.2
        for (t0, y0), (t1, y1) in zip(perfil[:-1], perfil[1:]):
            m = (t0 + t1) / 2 - t
            o.cara("bovedas", "piedra_mamposteria", [(-13.8, t0, y0), (s1, t0, y0), (s1, t1, y1), (-13.8, t1, y1)], (0, m, 1), CLARA)
        for s, f in ((-13.8, -1), (s1, 1)):
            o.cara("bovedas", "piedra_mamposteria", [(s, a, b) for a, b in perfil], (f, 0, 0), PIEDRA)
    # El cuerpo del este, algo más alto, contra el que se apoya la torre.
    alto = rect(5.4, 13.6, -3.2, 7.6)
    o.prisma("casas", alto, 3.4, 4.7, PIEDRA, "piedra_mamposteria", color_tapa=(0.70, 0.62, 0.54), cubierta="hormigon")
    o.cornisa("casas", alto, 4.6, [(0.16, 0.08)], CLARA)
    o.prisma("casas", cuerpos("moli")[1][1], CIMIENTO, 3.0, PIEDRA, "piedra_mamposteria", tapa=False)
    o.cara("casas", "tejado", [(13.7, -4.1, 3.6), (19.4, -4.1, 2.9), (19.5, 8.3, 2.9), (13.7, 8.3, 3.6)], (0, 0, 1), (0.9, 1, 1))
    este = Pared(o, (18.9, -3.8), (19.25, 7.7))
    este.placa("casas", "tablas", arco(0, 0, 2.5, 2.6, "rebajado"), 0, 0.05, (0.38, 0.27, 0.18))
    torre(o)
    o.choca_planta(casas, 3.9)
    o.choca_planta(cuerpos("moli")[1][1], 3.2)
    o.choca(CENTRO[0] - 1.9, CENTRO[0] + 1.9, CENTRO[1] - 1.9, CENTRO[1] + 1.9, 11.0)
    return o


def torre(o):
    molino.torre(o, CENTRO, RADIO + 0.10, RADIO - 0.04, ALTO, PIEDRA, "piedra_mamposteria", borde=CLARA)
    for rumbo, y in ((126, 6.6), (23, 7.9), (252, 7.4)):
        molino.hueco(o, CENTRO, RADIO + 0.02, rumbo, y, y + 0.88, 0.52, CLARA)
    # La capucha, de chapa pintada, y las seis antenas, que miran al suroeste y llevan la celosía a un solo lado.
    molino.capucha(o, CENTRO, RADIO + 0.22, ALTO + 0.02, 2.75, ROJO, "pintura")
    molino.antenada(o, CENTRO, ALTO + 0.75, 152, 5.6, 3.15, (0.86, 0.0), 12.0, cubo=ROJO, cuerda=HIERRO, paso=0.27, alza=0.0)
