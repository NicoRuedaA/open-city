"""Los edificios con modelo propio de Sant Joan y lo que se pone en sus plazas.

    python -I monumentos.py CIUDAD

Escribe `models/*.glb`, `models/tex/` y `scenery/*.toml`. Lo llama `municipio/rehaz.py` cuando el relieve ya está escrito:
varios modelos siguen la cuesta de verdad.
"""
import importlib
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI.parent)]

import calderers  # noqa: E402
import escena  # noqa: E402
import planta  # noqa: E402
from escena import pieza  # noqa: E402

# Nombre en el juego, programa y función, y sitio en `plantas.json`.
MODELOS = [
    ("Església de Sant Joan Baptista", "esglesia.modelo", "esglesia"),
    ("Centre Catòlic", "centre.modelo", "centre"),
    ("Molí d'en Martí Gran", "molins.amistat", "amistat"),
    ("Molí blanc", "molins.blanc", "blanc"),
    ("Molí des Mirador", "molins.prudenci", "prudenci"),
    ("Molí de sa Torre Tronca", "molins.tronca", "tronca"),
    ("Santuari de Consolació", "consolacio.modelo", "consolacio"),
    ("Cementeri", "cementeri.modelo", "cementeri"),
    ("Els Calderers", "calderers.modelo", "calderers"),
    ("Poliesportiu", "esports.modelo", "esports"),
]


def en(nombre):
    """De los metros de un edificio a los del juego."""
    return escena.en(*planta.sitio(nombre))


def plazas():
    sitio = lambda nombre: escena.distrito(planta.sitio(nombre)[0])  # noqa: E731
    c, giro = en("centre"), -planta.sitio("centre")[1]
    # Las mesas del café, a la puerta del Centre Catòlic, donde las da la foto aérea.
    cafe = [pieza("terrace", *c(s, t), giro + g, umbrella=u) for s, t, g, u in ((-4.6, 3.2, 5, True), (-1.8, 3.4, 40, True), (-4.4, 6.0, 70, False), (3.6, 3.0, 15, False), (6.6, 3.4, 60, True))]
    cafe += [pieza("bin", *c(9.2, 4.0))]
    # El estanque de Els Calderers y los pinos y palmeras de su jardín.
    k = en("calderers")
    vaso, y = calderers.vaso()
    v = list(vaso.exterior.coords)[:4]
    fondo = calderers.CERO + calderers.FONDO
    agua = [pieza("water", corners=[[round(a, 2) for a in k(*p)] for p in v], y=round(y - calderers.FONDO, 2), look="pool")]
    palmas = [pieza("palm", *k(s, t), height=h) for s, t, h in ((25.6, 44.0, 6.5), (4.6, 41.5, 5.6))]
    return [
        ("Cafè del Centre Catòlic", sitio("centre"), cafe),
        ("Estany dels Calderers", sitio("calderers"), agua + palmas, fondo),
    ]


def main():
    modelos = []
    for nombre, donde, sitio in MODELOS:
        programa, funcion = donde.split(".")
        modelos.append((nombre, programa if funcion == "modelo" else funcion, getattr(importlib.import_module(programa), funcion), *planta.sitio(sitio)))
    escena.escribe(Path(sys.argv[1]).resolve(), "sant_joan", modelos, plazas(), planta.relieve())


if __name__ == "__main__":
    main()
