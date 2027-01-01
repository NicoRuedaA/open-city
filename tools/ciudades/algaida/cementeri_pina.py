"""El cementerio de Pina: la capilla, el jardín de bojes y las filas de nichos.

Medido: el recinto (Catastro), los bloques y la capilla (foto aérea y láser del IGN) y el relieve. A ojo: las fachadas y
las lápidas. `s` va de la capilla, al norte, al fondo; `t`, de levante a la carretera.
"""
import planta
from nichos import bloque, cruz, losas
from obra import Obra, Pared, casa, cipres, manto, rect, tapia

PIEDRA = (1.00, 0.96, 0.86)
REVOCO = (0.93, 0.87, 0.76)
MATAS = [(-13.4, 6.4), (-13.8, 3.6), (-11.6, 5.2), (-9.4, 4.0), (-7.6, 5.4), (-8.2, 2.0), (-1.8, 5.4), (-2.0, 1.8), (-2.4, -4.6), (-13.8, -3.4)]


def modelo():
    o = Obra()
    suelo = planta.suelo("cementeri_pina")
    recinto = rect(-22, 27, -10, 10.4)
    manto(o, "suelos", "hormigon", recinto, suelo, 0.06, (0.48, 0.45, 0.40), 3.0)
    manto(o, "suelos", "revoco", rect(-14.6, -0.6, 0.6, 7.2), suelo, 0.11, (0.70, 0.67, 0.60), 3.0)
    casa(o, "capilla", -31.0, -22.6, -5.6, 6.4, 3.9, 5.6, [(1.3, 2.7, 0.8)], REVOCO, paso=4.0, suelo=0.35, ciegos="e", puertas=[("o", 0.0, 2.9, 1.7, "medio"), ("e", 0.0, 2.9, 1.7, "medio")])
    # La espadaña de la capilla, sobre la fachada del camino.
    w = Pared(o, (-31.0, -5.6), (-31.0, 6.4), (0, 0))
    w.bloque("capilla", -0.8, 0.8, 5.2, 6.6, 0.05, PIEDRA, desde=-0.5)
    w._reves("capilla", -0.8, 0.8, 5.2, 6.6, -0.5, PIEDRA)
    cruz(o, "capilla", -30.75, 0.4, 6.6, 0.9)
    tapia(o, [(-22.4, -5.6), (-22.4, -10), (27, -10)], suelo, 2.3, PIEDRA)
    tapia(o, [(-22.4, 6.4), (-22.4, 10.4), (27, 10.4), (27, -10)], suelo, 2.3, PIEDRA)
    bloque(o, -20.5, 1.0, -9.7, -7.5, suelo, 3, "s", teja=True)
    bloque(o, -20.5, 1.0, 8.1, 10.1, suelo, 3, "n", teja=True)
    for k, s in enumerate((3.0, 7.7, 12.4, 17.1, 21.8)):
        for t0, t1 in ((-9.6, -4.4), (-2.6, 2.6), (4.4, 8.2)):
            bloque(o, s, s + 2.4, t0, t1, suelo, 3 if k % 2 else 4, "eo", teja=True)
    losas(o, rect(-19.6, -15.6, -6.4, 7.0), suelo, [rect(-22, -15, -1.4, 1.4)], paso=(2.6, 1.6))
    losas(o, rect(-13.6, 0.0, -6.8, -3.0), suelo, [rect(-8.6, -3.4, -6.0, -0.4)], paso=(2.6, 1.6))
    for s, t, alto in ((-32.6, 7.6, 9.5), (-32.4, -7.0, 8.8)):
        cipres(o, s, t, alto, suelo(s, t))
    return o
