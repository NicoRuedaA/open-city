"""La iglesia de Randa, con el campanario del reloj.

Medido: la planta (Catastro) y las alturas de la nave, los cuerpos bajos y el arranque de la torre (láser del IGN).
Visto en fotos: los ventanos cuadrados de la nave, el reloj, el ojo, la baranda, el cuerpo de campanas, la cúpula de
plomo y la linterna. A ojo: la portada, que en las fotos tapan los árboles.

`s` va de la portada (-5,5) a la cabecera (17,6); `t`, del huerto a la calle.
"""
import numpy as np
from shapely.geometry import Polygon

from obra import CIMIENTO, VIDRIO, Obra, Pared, arco, huecos_regulares, paredes, rect

OCRE = (1.00, 0.95, 0.88)
CLARO = (1.00, 0.99, 0.96)
REVOCO = (0.86, 0.76, 0.62)
PLOMO = (0.55, 0.62, 0.66)


def modelo():
    o = Obra()
    alero, cumbre, medio = 10.5, 12.9, 5.8
    s0, s1, t0, t1 = -5.4, 13.2, -2.1, 13.75
    # La nave: marès en las esquinas y revoco ocre, con ventanos cuadrados bajo el alero.
    for w in paredes(o, rect(s0, s1, t0, t1)):
        costado = abs(w.n[1]) > 0.5
        huecos = huecos_regulares(w, [(8.3, 9.0, 0.7)], 4.4, 1.2) if costado else []
        if costado:
            w.muro("nave", CIMIENTO, alero, huecos, REVOCO, "revoco")
        elif w.n[0] > 0:
            k, h = w.de(s1, medio), w.largo / 2
            w.muro("nave", 0, 0, (), REVOCO, "revoco", perfil=[(-h, CIMIENTO), (h, CIMIENTO), (h, alero), (k, cumbre), (-h, alero)])
        w.bloque("nave", -w.largo / 2, w.largo / 2, CIMIENTO, 0.7, 0.10, (0.88, 0.82, 0.74))
        for q in (-1, 1):
            a, b = sorted((q * w.largo / 2, q * (w.largo / 2 - 0.62)))
            w.bloque("nave", a, b, 0.7, alero, 0.05, OCRE)
        if costado:
            w.bloque("nave", -w.largo / 2, w.largo / 2, alero - 0.3, alero, 0.14, CLARO)
    o.dos_aguas("tejado", s0, s1, t0, t1, alero, cumbre, en=medio, vuelo=0.4)
    portada(o, s0, t0, medio, alero, cumbre)
    # El cuerpo bajo del huerto, con el tejado a dos aguas, y los de atrás.
    bajo = rect(-15.9, -5.4, -10.65, -0.9)
    for w in paredes(o, bajo):
        k, h = w.de(-10, -5.8), w.largo / 2
        if abs(w.n[1]) > 0.5:
            w.muro("bajos", CIMIENTO, 6.3, huecos_regulares(w, [(3.9, 4.9, 0.8), (1.0, 2.1, 0.8)], 4.6, 1.4, (0.20, 0.33, 0.25)), REVOCO, "revoco")
        else:
            huecos = [w.puerta(k + 1.5, 0.05, 2.5, 1.3, "recto", 0.3)] + huecos_regulares(w, [(4.0, 5.2, 0.9)], 4.0, 1.6, (0.20, 0.33, 0.25)) if w.n[0] < 0 else []
            w.muro("bajos", 0, 0, huecos, REVOCO, "revoco", perfil=[(-h, CIMIENTO), (h, CIMIENTO), (h, 6.3), (k, 8.1), (-h, 6.3)])
    o.dos_aguas("tejado", -15.9, -5.4, -10.65, -0.9, 6.3, 8.1, en=-5.8)
    paso = rect(-5.4, 0.6, -10.65, -2.1)
    for w in paredes(o, paso):
        w.muro("bajos", CIMIENTO, 6.2, huecos_regulares(w, [(3.2, 4.1, 0.7)], 4.0, 1.4) if w.n[0] > 0.5 or w.n[1] < -0.5 else [], REVOCO, "revoco")
    o.faldon("tejado", [(-5.5, -11.0, 6.3), (0.95, -11.0, 6.3), (0.95, -2.1, 7.9), (-5.5, -2.1, 7.9)])
    o.alero((-5.4, -11.0, 6.3), (0.9, -11.0, 6.3), (0, -1))
    atras = rect(13.2, 17.6, 1.1, 14.05)
    for w in paredes(o, atras):
        if w.n[0] > -0.5:
            w.muro("bajos", CIMIENTO, 8.2 if w.n[0] > 0.5 else 8.2, huecos_regulares(w, [(5.2, 6.4, 0.9), (1.2, 2.5, 0.9)], 4.2, 1.4, (0.20, 0.33, 0.25)), REVOCO, "revoco")
    o.faldon("tejado", [(17.95, 0.9, 8.2), (17.95, 14.3, 8.2), (13.2, 14.3, 9.7), (13.2, 0.9, 9.7)])
    o.alero((17.95, 1.0, 8.2), (17.95, 14.2, 8.2), (1, 0))
    for t, n in ((1.1, -1), (14.05, 1)):
        o.cara("bajos", "revoco", [(13.2, t, 8.0), (17.6, t, 8.0), (17.6, t, 8.25), (13.2, t, 9.7)], (0, n, 0), REVOCO)
    torre(o)
    o.choca(s0, s1, t0, t1, 11.6)
    o.choca(-5.6, -0.8, 9.6, 13.8, 17.6)
    o.choca(-15.9, -5.4, -10.65, -0.9, 7.2)
    o.choca(-5.4, 0.6, -10.65, -2.1, 7.0)
    o.choca(13.2, 17.6, 1.1, 14.05, 8.8)
    return o


def portada(o, s0, t0, medio, alero, cumbre):
    """La fachada, entre la nave baja y la torre: portal de arco, ojo de buey y testero en punta."""
    w = Pared(o, (s0, t0), (s0, 9.75), (5, 5))
    h, k = w.largo / 2, w.de(s0, 4.4)
    puerta = w.puerta(k, 0.35, 4.1, 2.2, "medio", 0.45, (0.38, 0.26, 0.18))
    ojo = [(k + 0.85 * np.cos(q), 7.9 + 0.85 * np.sin(q)) for q in np.linspace(0, 2 * np.pi, 20, endpoint=False)]
    en = lambda t: cumbre + 0.45 - abs(t - medio) * (cumbre - alero) / 7.9  # noqa: E731
    e = 1 if w.de(s0, 5) > w.de(s0, 4) else -1
    perfil = [(-h, CIMIENTO), (h, CIMIENTO)] + ([(h, en(9.75)), (w.de(s0, medio), en(medio)), (-h, en(t0))] if e > 0 else [(h, en(t0)), (w.de(s0, medio), en(medio)), (-h, en(9.75))])
    w.muro("portada", 0, 0, [puerta, {"forma": ojo, "hondo": 0.4, "fondo": "vidrio", "color": VIDRIO}], OCRE, perfil=perfil)
    for (u0, y0), (u1, y1) in ((perfil[2], perfil[3]), (perfil[3], perfil[4])):
        o.barra("portada", "piedra_mares", w.p(u0, y0, -0.15), w.p(u1, y1, -0.15), 0.55, CLARO, 0.22)
    w.aro("portada", puerta["forma"], 0.38, 0.12, CLARO, pie=0.35)
    w.aro("portada", ojo, 0.24, 0.10, CLARO)
    w.bloque("portada", k - 1.7, k + 1.7, 4.6, 4.85, 0.2, CLARO)
    m = w.p(k, 0)[:2]
    o.prisma("portada", rect(s0 - 1.3, s0, m[1] - 2.0, m[1] + 2.0), CIMIENTO, 0.35, (0.86, 0.82, 0.76))
    c = w.p(w.de(s0, medio), 0, -0.15)[:2]
    o.barra("portada", "piedra_mares", (*c, en(medio)), (*c, en(medio) + 1.2), 0.16, CLARO)
    o.barra("portada", "piedra_mares", (c[0], c[1] - 0.36, en(medio) + 0.85), (c[0], c[1] + 0.36, en(medio) + 0.85), 0.16, CLARO)


def torre(o):
    s, t, m = -3.2, 11.7, 2.25
    c = lambda r: [(s - r, t - r), (s + r, t - r), (s + r, t + r), (s - r, t + r)]  # noqa: E731
    for w in paredes(o, c(m)):
        ojo = [(0.42 * np.cos(q), 11.9 + 0.42 * np.sin(q)) for q in np.linspace(0, 2 * np.pi, 16, endpoint=False)]
        w.muro("torre", CIMIENTO, 13.0, [{"forma": ojo, "hondo": 0.4, "fondo": "hueco"}], (0.88, 0.80, 0.70), "revoco")
        w.aro("torre", ojo, 0.16, 0.07, CLARO)
        for q in (-1, 1):
            a, b = sorted((q * m, q * (m - 0.5)))
            w.bloque("torre", a, b, CIMIENTO, 13.0, 0.06, OCRE)
        w.bloque("torre", -m, m, 8.2, 8.36, 0.10, CLARO)
        reloj(w, 9.75)
    y = o.cornisa("torre", c(m), 12.95, [(0.16, 0.14), (0.14, 0.32), (0.12, 0.44)], CLARO)
    for w in paredes(o, c(m + 0.36)):
        w.balaustrada(y, 0.78, 0.3, color=CLARO, fondo=0.2)
    r = 1.92
    for w in paredes(o, c(r)):
        huecos = []
        for u in (-0.78, 0.78):
            f = arco(u, y + 0.75, y + 3.0, 1.0, "medio")
            huecos.append({"forma": f, "hondo": 0.5, "fondo": "hueco", "color": (0.07, 0.07, 0.08)})
            w.aro("torre", f, 0.13, 0.06, CLARO, pie=y + 0.75)
        w.muro("torre", y, y + 3.7, huecos, (0.94, 0.90, 0.84))
        w.bloque("torre", -r, r, y + 2.32, y + 2.44, 0.05, CLARO)
        for u in (-0.78, 0.78):
            o.torno("campanas@mediano", "hierro", w.p(u, 0, -0.42)[:2], [(0.33, y + 1.35), (0.24, y + 1.6), (0.17, y + 1.95), (0.0, y + 2.1)], (0.34, 0.28, 0.18), 10)
    y = o.cornisa("torre", c(r), y + 3.6, [(0.14, 0.12), (0.14, 0.28)], CLARO)
    # La cúpula, de cuatro lados y perfil de campana, forrada de plomo, y la linterna.
    perfil = [(2.12, 0.0), (1.98, 0.35), (1.72, 0.85), (1.32, 1.35), (0.90, 1.70), (0.62, 1.85)]
    for (a, h0), (b, h1) in zip(perfil[:-1], perfil[1:]):
        o.tronco("cupula", _ochava(s, t, a), _ochava(s, t, b), y + h0, y + h1, PLOMO, "revoco")
    y += 1.85
    for r0, r1, h0, h1 in ((0.72, 0.72, 0, 0.12), (0.52, 0.46, 0.12, 0.85), (0.66, 0.66, 0.85, 0.97), (0.44, 0.24, 0.97, 1.55), (0.36, 0.36, 1.55, 1.64)):
        o.torno("cupula", "revoco", (s, t), [(r0, y + h0), (r1, y + h1), (0, y + h1)], PLOMO, 12)
    o.torno("cupula", "revoco", (s, t), [(0.10, y + 1.64), (0.25, y + 1.85), (0.10, y + 2.08), (0.0, y + 2.12)], PLOMO, 12)
    o.barra("veleta", "hierro", (s, t, y + 2.1), (s, t, y + 3.5), 0.05, (0.2, 0.2, 0.2))
    o.barra("veleta", "hierro", (s - 0.5, t, y + 2.7), (s + 0.5, t, y + 2.7), 0.04, (0.2, 0.2, 0.2))
    o.barra("veleta", "hierro", (s, t - 0.5, y + 2.7), (s, t + 0.5, y + 2.7), 0.04, (0.2, 0.2, 0.2))
    o.barra("veleta", "hierro", (s - 0.35, t, y + 3.2), (s + 0.45, t, y + 3.2), 0.03, (0.2, 0.2, 0.2), 0.22)


def _ochava(s, t, r):
    k = r * 0.72
    return [(s + a, t + b) for a, b in ((r, k), (k, r), (-k, r), (-r, k), (-r, -k), (-k, -r), (k, -r), (r, -k))]


def reloj(w, y, r=0.82):
    aro = lambda q, n=28: [(q * np.cos(a), y + q * np.sin(a)) for a in np.linspace(0, 2 * np.pi, n, endpoint=False)]  # noqa: E731
    w.placa("reloj", "piedra_mares", Polygon(aro(r + 0.14)), 0, 0.09, CLARO)
    w.placa("reloj", "pintura", Polygon(aro(r)), 0, 0.11, (0.52, 0.68, 0.72))
    w.placa("reloj@grande", "pintura", Polygon(aro(r * 0.70)), 0.11, 0.115, (0.62, 0.76, 0.79))
    for k in range(12):
        a = np.pi * k / 6
        w.placa("reloj@mediano", "pintura", Polygon([(np.sin(a + d) * q, y + np.cos(a + d) * q) for q, d in ((0.62 * r / 0.82, -0.05), (0.62 * r / 0.82, 0.05), (0.76 * r / 0.82, 0.04), (0.76 * r / 0.82, -0.04))]), 0.11, 0.13, (0.10, 0.13, 0.16))
    # La una menos cinco, como en la foto. `u` crece hacia la izquierda de quien mira.
    for a, largo, g in ((np.radians(27), 0.42, 0.045), (np.radians(330), 0.62, 0.032)):
        n, d = np.array([-np.sin(a), np.cos(a)]), np.array([np.cos(a), np.sin(a)]) * g
        w.placa("reloj@grande", "pintura", Polygon([tuple(np.array([0, y]) + v) for v in (-n * 0.12 - d, n * largo, -n * 0.12 + d)]), 0.13, 0.15, (0.08, 0.10, 0.12))
