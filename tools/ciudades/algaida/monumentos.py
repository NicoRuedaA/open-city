"""Los edificios con modelo propio de Algaida y lo que se pone en sus plazas.

    python -I monumentos.py CIUDAD

Escribe `models/*.glb`, `models/tex/` y `scenery/*.toml`. Lo llama `municipio/rehaz.py` cuando el relieve ya está escrito:
varios modelos siguen la cuesta de verdad.
"""
import importlib
import math
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI.parent)]

import cementeri  # noqa: E402
import cementeri_pina  # noqa: E402
import escena  # noqa: E402
import planta  # noqa: E402
from escena import pieza  # noqa: E402

# Nombre en el juego, programa, sitio en `plantas.json` y, si no es el del Catastro, hacia dónde mira su eje.
MODELOS = [
    ("Parròquia de Sant Pere i Sant Pau", "parroquia", "parroquia", None),
    ("Molí de vent", "moli", "moli", None),
    ("Forn de vidre", "castell", "castell", None),
    ("Església de Randa", "randa", "randa", None),
    ("Església de Sant Cosme i Sant Damià", "pina", "pina", None),
    ("Santuari de Cura", "cura", "cura", None),
    ("Ermita de Sant Honorat", "honorat", "honorat", 5.4),
    ("Cementeri d'Algaida", "cementeri", "cementeri", None),
    ("Cementeri de Pina", "cementeri_pina", "cementeri_pina", None),
    ("Pista abandonada", "canodrom", "canodrom", 70.15),
]


def en(nombre, giro=None):
    """De los metros de un edificio a los del juego."""
    at, rumbo = planta.sitio(nombre)
    return escena.en(at, rumbo if giro is None else giro)


def plazas():
    """[(nombre, piezas)]: bancos, farolas, terrazas y macetas. Los sitios, según la foto aérea; el resto, a ojo."""
    salida = []
    p = []
    # Sa Plaça: el parterre, los bancos a su alrededor y las sombrillas a poniente y a levante.
    x, z = 221.0, 171.5
    for k in range(10):
        a = math.radians(36 * k + 10)
        p.append(pieza("bush", x + 2.5 * math.cos(a), z + 2.5 * math.sin(a), 36 * k, variant=k % 3))
    for k in range(6):
        a = math.radians(60 * k + 22.5)
        p.append(pieza("bench", x + 6.6 * math.cos(a), z + 6.6 * math.sin(a), 90 - math.degrees(a)))
    p += [pieza("terrace", *q, umbrella=True) for q in ((210.5, 175.5, 20), (213.5, 178.5, 60), (210.8, 179.6, 0), (214.6, 182.2, 35), (229.5, 163.0, 10), (232.6, 165.2, 50), (228.6, 166.4, 80))]
    p += [pieza("lamp", *q) for q in ((213.0, 170.0), (226.5, 178.0), (227.0, 159.5), (236.0, 171.5))]
    p += [pieza("bin", *q) for q in ((214.8, 172.0), (228.0, 172.5))]
    p += [pieza("planter", *q, flower=True) for q in ((209.5, 172.5, 60), (218.5, 184.5, 55), (234.5, 159.5, 10))]
    salida.append(("Sa Plaça", (0, 0), p))
    p = []
    # La plaza de la parroquia: enlosada, con macetas junto a las casas y pilones de piedra en la calle de poniente.
    p += [pieza("bench", *q) for q in ((150.4, 144.6, -55), (145.2, 152.0, -55), (131.5, 160.6, 28))]
    p += [pieza("planter", *q, flower=True) for q in ((151.8, 143.0, 35), (143.9, 153.4, 35), (127.4, 162.6, 28))]
    p += [pieza("lamp", *q) for q in ((151.2, 146.0), (124.0, 163.4), (108.2, 143.0))]
    p += [pieza("bin", *q) for q in ((134.2, 159.4),)]
    p += [pieza("bollard", 109.6 + 2.0 * k, 138.6 + 5.0 * k) for k in range(5)]
    salida.append(("Plaça de l'Església", (0, 0), p))
    p = []
    # La calle ancha del centro: dos hileras de matas, donde se ven en la foto aérea.
    matas = ((151.0, 56.4), (153.5, 61.4), (155.1, 64.7), (156.8, 68.0), (157.3, 53.1), (159.0, 57.5), (167.6, 75.7), (169.4, 76.8), (160.4, 75.1), (162.0, 80.1))
    p += [pieza("bush", x, z, 47 * k % 360, variant=k % 3) for k, (x, z) in enumerate(matas)]
    salida.append(("Carrer ample del centre", (0, 0), p))
    p = []
    # La plaza de Pina: bancos entre los árboles y las mesas del bar delante de la iglesia.
    p += [pieza("terrace", *q, umbrella=u) for *q, u in ((2760.4, -4313.6, 20, True), (2762.8, -4311.2, 60, True), (2758.6, -4310.6, 0, False), (2761.0, -4308.4, 35, False))]
    p += [pieza("bench", *q) for q in ((2752.5, -4308.5, 40), (2748.0, -4303.5, 40), (2756.6, -4299.4, 220), (2751.8, -4294.6, 220))]
    p += [pieza("lamp", *q) for q in ((2755.0, -4312.6), (2745.2, -4300.2), (2757.8, -4296.8))]
    p += [pieza("bin", *q) for q in ((2754.0, -4306.6),)]
    p += [pieza("planter", *q, flower=True) for q in ((2757.4, -4315.6, 40), (2765.6, -4307.4, 40))]
    salida.append(("Plaça de Pina", (10, -17), p))
    q = en("randa")
    p = [pieza("bench", *q(-7.6, 2.0), 63.5 + 90), pieza("planter", *q(-6.6, 7.6), 63.5, flower=True), pieza("planter", *q(-6.6, 1.0), 63.5, flower=True), pieza("lamp", *q(-7.4, 9.0))]
    salida.append(("Davant l'església", (7, 14), p))
    q = en("cura")
    p = []
    # Cura: las mesas de la terraza de poniente, los bancos del patio, las encinas y las macetas de la entrada.
    for k, (s, t) in enumerate(((-24, 9), (-20.6, 11), (-24.4, 13), (-21, 15), (-24, 17.4), (-20.4, 19), (-27.6, 10.6), (-28, 15), (-44, 9), (-38, 9.6), (-33, 8.8))):
        p.append(pieza("terrace", *q(s, t), 25 * k % 180, umbrella=k != 9))
    for s, t, g in ((3.0, 46.0, 90), (3.0, 37.5, 90), (18.0, 53.0, 180), (27.0, 53.4, 180), (33.6, 45.0, 270), (21.6, 1.4, 90), (24.6, -2.4, 0)):
        p.append(pieza("bench", *q(s, t), g - 7))
    for s, t, e, v in ((22.0, 40.0, 1.05, 0), (30.5, 48.0, 0.9, 1), (30.0, 34.0, 1.15, 2), (21.5, 22.5, 0.95, 1), (35.0, 9.0, 1.0, 0), (27.5, 24.0, 0.85, 2), (-40.0, 24.0, 1.1, 0), (-29.0, 27.5, 0.95, 1)):
        p.append(pieza("ficus", *q(s, t), variant=v, scale=e))
    for k, (s, t) in enumerate(((14.6, -4.2), (14.8, 6.8), (18.0, 8.4), (3.0, 15.4), (6.0, 15.6), (9.0, 15.4), (24.0, 4.4), (26.0, 6.8), (28.0, 9.4), (12.0, 27.8), (16.6, 17.0), (17.4, 21.0), (2.2, 31.4), (2.4, 34.4))):
        p.append(pieza("bush", *q(s, t), 40 * k % 360, variant=k % 3))
    p += [pieza("planter", *q(s, t), -7, flower=True) for s, t in ((17.0, -2.6), (17.0, 5.0), (2.2, 40.4), (2.2, 43.0), (-16.0, 30.4))]
    p += [pieza("lamp", *q(s, t)) for s, t in ((19.0, 31.0), (4.0, 50.0), (33.0, 53.0), (22.4, -1.6), (-18.6, 27.0), (-31.0, 12.0))]
    p += [pieza("bin", *q(s, t)) for s, t in ((3.2, 48.2), (22.2, 3.0), (-18.4, 22.0))]
    salida.append(("Pati de Cura", (11, 14), p))
    q = en("honorat", 5.4)
    p = [pieza("bush", *q(s, t), 50 * k % 360, variant=k % 3) for k, (s, t) in enumerate(((-39.4, -7.6), (-39.2, -0.8), (-39.6, 11.0), (-24.2, 1.8), (-18.0, 5.0), (-13.0, 5.2), (-8.0, 5.0), (-1.0, 5.2), (4.0, 5.0), (9.0, 5.2), (17.8, 5.6), (18.6, 9.0), (18.2, 12.4)))]
    p += [pieza("palm", *q(-19.4, 21.8), height=6.5), pieza("palm", *q(22.4, 22.4), height=7.0)]
    p += [pieza("bench", *q(-39.2, 3.0), -95.0 + 180), pieza("lamp", *q(-39.4, -5.6)), pieza("lamp", *q(20.8, 14.6))]
    salida.append(("Voltants de l'ermita", (11, 17), p))
    q = en("cementeri")
    p = [pieza("palm", *q(s, t), height=h) for s, t, h in cementeri.PALMERAS] + [pieza("bush", *q(s, t), 70 * k % 360, variant=k % 3) for k, (s, t) in enumerate(cementeri.MATAS)]
    salida.append(("Jardí del cementeri", (4, 2), p))
    q = en("cementeri_pina")
    p = [pieza("bush", *q(s, t), 70 * k % 360, variant=k % 3) for k, (s, t) in enumerate(cementeri_pina.MATAS)] + [pieza("ficus", *q(-6.0, -1.9), variant=1, scale=0.75)]
    salida.append(("Jardí del cementeri", (11, -20), p))
    # Maleza que ha crecido dentro del óvalo.
    q = en("canodrom", 70.15)
    p = [pieza("bush", *q(-30 + (k * 37) % 61, -15.5 + (k * 23) % 22), 47 * k % 360, variant=k % 3) for k in range(34)]
    salida.append(("Maleza", (-1, -3), p))
    # Banderas en las dos torres del castillo.
    q = en("castell")
    p = []
    p += [escena.bandera(*q(s, t), y, cual) for s, t, y, cual in ((-12.7, 18.2, 16.4, "espanya"), (25.7, 17.4, 16.2, "senyera"))]
    p += [pieza("bush", *q(s, 24.0 + (k % 2) * 0.4), 60 * k, variant=k % 3) for k, s in enumerate((-8.0, -6.4, 19.0, 21.0))]
    salida.append(("Banderes", (-7, -5), p))
    return salida


def main():
    modelos = []
    for nombre, programa, sitio, giro in MODELOS:
        at, rumbo = planta.sitio(sitio)
        modelos.append((nombre, programa, importlib.import_module(programa).modelo, at, rumbo if giro is None else giro))
    modelos.append(("Parterre de sa Plaça", "placa", importlib.import_module("placa").modelo, (221.0, 171.5), 0.0))
    escena.escribe(Path(sys.argv[1]).resolve(), "algaida", modelos, plazas())


if __name__ == "__main__":
    main()
