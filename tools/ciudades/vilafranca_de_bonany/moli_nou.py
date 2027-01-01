"""El Molí Nou, a la salida hacia Manacor: la torre sin capucha sobre su base de piedra vieja.

Medido: la planta y el radio de la torre (Catastro) y lo alto de las casas (láser del IGN). Visto en una foto: la torre
encalada y desconchada, sus ventanos, la base con el portón de tablas y la casa de detrás. A ojo: lo alto de la torre, por su
ancho en la foto.
"""
from calle import persiana
from molino import SILLAR, cuerpo, hueco, torre
from obra import Obra
from planta import cuerpos
from sant_marti import nave

TOSCA = (1.00, 0.93, 0.83)
CAL = (0.90, 0.83, 0.73)
SILLAR_VIEJO = (0.98, 0.88, 0.72)
MADERA = (0.30, 0.29, 0.27)
PIE = -1.6


def modelo():
    o = Obra(1.6)
    p = cuerpos("moli_nou")
    torre(o, (0, 0), 2.10, 1.86, 10.2, CAL, "revoco", PIE, borde=SILLAR, hueca=9.5)
    for rumbo, y, a in ((62, 8.75, 0.42), (150, 6.6, 0.32), (75, 6.3, 0.30), (-60, 7.4, 0.4)):
        hueco(o, (0, 0), 1.92, rumbo, y, y + 0.55, a, SILLAR)
    hueco(o, (0, 0), 1.98, 110, 3.3, 5.0, 0.72, SILLAR, puerta=MADERA)
    o.choca(-1.6, 1.6, -1.6, 1.6, 10.2, PIE)

    def frente(w):
        # El portón mira a levante, y al sur quedan tres ventanos y una puerta tapiada.
        if w.largo < 3:
            return []
        if w.n[0] > 0.8:
            d = w.puerta(0, -0.15, 2.45, 2.7, "recto", 0.25, MADERA, clavos=False)
            w.bloque("casas", -1.65, 1.65, 2.45, 2.80, 0.03, SILLAR)
            return [d]
        if w.n[1] > 0.8:
            return [{"forma": h, "hondo": 0.4, "fondo": "hueco"} for h in ([(u - a, y0), (u + a, y0), (u + a, y1), (u - a, y1)] for u, y0, y1, a in ((-w.largo * 0.3, 1.2, 1.9, 0.3), (w.largo * 0.28, 1.3, 1.95, 0.3)))]
        return []

    cuerpo(o, p[1][1], 2.75, TOSCA, "piedra_tosca", 0.35, frente, (0.74, 0.62, 0.48), PIE)
    cuerpo(o, p[4][1], 2.4, TOSCA, "piedra_tosca", 0.2, None, (0.70, 0.58, 0.45), PIE)
    cuerpo(o, p[5][1], 2.2, TOSCA, "piedra_tosca", 0.2, None, (0.70, 0.58, 0.45), PIE)
    cuerpo(o, p[3][1], 1.8, TOSCA, "piedra_tosca", 0.0, None, (0.70, 0.58, 0.45), PIE)
    # La casa de sillares, pegada por el norte.
    esquinas = [(-5.82, -6.05), (6.13, -6.09), (6.13, -2.1), (-5.8, -1.9)]
    nave(o, esquinas, 5.6, (5.6, 6.6), SILLAR_VIEJO, "piedra_mares", lambda w, y: [persiana(w, u, 3.4, 4.6, 0.9, (0.32, 0.22, 0.15), marco=SILLAR) for u in ((-3, 3) if w.largo > 8 else (0,))] if w.n[1] > 0.5 or w.n[0] > 0.5 else [], PIE)
    return o
