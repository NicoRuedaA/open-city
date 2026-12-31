"""Los edificios con modelo propio de Montuïri y lo que se pone en sus plazas.

    python -I monumentos.py CIUDAD

Escribe `models/*.glb`, `models/tex/` y `scenery/*.toml`. Lo llama `municipio/rehaz.py` cuando el relieve ya está escrito:
varios modelos siguen la cuesta de verdad.
"""
import importlib
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI.parent)]

import ajuntament  # noqa: E402
import escena  # noqa: E402
import esglesia  # noqa: E402
import esports  # noqa: E402
import ferrando  # noqa: E402
import planta  # noqa: E402
from escena import pieza  # noqa: E402
from obra import Obra  # noqa: E402

# Nombre en el juego, programa y función, sitio en `plantas.json` y, si no es el del Catastro, hacia dónde mira su eje.
MODELOS = [
    ("Església de Sant Bartomeu", "esglesia.modelo", "esglesia", None),
    ("Ajuntament", "ajuntament.modelo", "ajuntament", None),
    ("Cases de la plaça Major", "placa.modelo", "esglesia", None),
    ("Rectoria", "rectoria.modelo", "esglesia", None),
    ("Ca Dona Maria Ferrando", "donya_maria.modelo", "donya_maria", None),
    ("Molí de ses Tres Creus", "molins.tres_creus", "tres_creus", None),
    ("Molí de Can Nofre", "molins.can_nofre", "can_nofre", None),
    ("Molí del Molinar, 39", "molins.molinar_39", "molinar_39", None),
    ("Molí de Can Ferrando", "ferrando.modelo", "can_ferrando", None),
    ("Molí del corral", "molins.molinar_sud", "molinar_sud", None),
    ("Molí del cap del carrer", "molins.molinar_ultim", "molinar_ultim", None),
    ("Molí de baix", "molins.molinar_744", "molinar_744", None),
    ("Molí del terrat", "molins.molinar_774", "molinar_774", None),
    ("Molí d'en Gospet", "molins.gospet", "gospet", None),
    ("Molí des Fraret", "fraret.modelo", "fraret", None),
    ("Torre des Velar", "fraret.velar", "velar", None),
    ("Poblat talaiòtic de Son Fornés", "fornes.modelo", "fornes", None),
    ("Ermita de la Bona Pau", "ermita.modelo", "ermita", None),
    ("Cementeri", "cementeri.modelo", "cementeri", None),
    ("Poliesportiu", "esports.modelo", "esports", None),
    ("Escales de la Penya", "racons.penya", "penya", None),
    ("Creu del Pou des Dau", "racons.creu", "creu", None),
]


def en(nombre, giro=None):
    """De los metros de un edificio a los del juego."""
    at, rumbo = planta.sitio(nombre)
    return escena.en(at, rumbo if giro is None else giro)


def placa_major():
    """La terraza, la calle y la placeta. Las palmeras y los árboles, medidos en las fotos y en la foto aérea; el resto, a ojo."""
    q = en("esglesia")
    giro = -planta.sitio("esglesia")[1]
    terraza = [pieza("palm", *q(s, t), height=h, crown=c) for s, t, h, c in ((-10.7, 6.7, 13.2, 1.65), (-1.4, 6.5, 9.4, 1.85), (-15.9, 6.6, 10.3, 1.6), (-19.0, 5.5, 7.6, 1.7), (3.9, 5.5, 12.4, 1.0))]
    calle = [pieza("palm", *q(-32.6, -4.0), height=12.5, crown=0.8)]
    calle += [pieza("ficus", *q(s, t), variant=v, scale=e) for s, t, v, e in ((-26.5, -9.0, 0, 1.25), (-24.5, -14.5, 2, 1.05))]
    calle += [pieza("plane_tree", *q(s, t), height=h) for s, t, h in ((-11.0, 13.5, 5.4), (-2.9, 12.8, 5.2), (8.5, 10.8, 7.4))]
    placeta = [pieza("ficus", *q(s, t), variant=v, scale=e) for s, t, v, e in ((-9.55, 24.5, 1, 0.66), (-9.35, 28.7, 0, 0.72), (-9.3, 33.0, 2, 0.62), (5.2, 24.9, 0, 0.76), (5.2, 29.2, 1, 0.68))]
    placeta += [pieza("terrace", *q(s, t), giro + g, umbrella=u) for s, t, g, u in ((-7.2, 22.6, 10, True), (-4.6, 23.2, 60, False), (-7.0, 25.6, 35, True), (-4.4, 26.4, 80, False))]
    placeta += [pieza("bin", *q(s, t)) for s, t in ((-9.8, 21.9), (5.6, 32.2))]
    a = en("ajuntament")
    banderas = [escena.bandera(*a(s, t), y, cual, giro + 90 + g, (1.8, 1.2)) for (s, t, y), cual, g in zip(ajuntament.BANDERAS, ("senyera", "espanya", "europa"), (0, 14, -14))]
    return [
        ("Palmeres de la terrassa", (0, 0), terraza, esglesia.CERO - 0.48),
        ("Al peu de l'església", (0, 0), calle),
        ("Placeta de l'Ajuntament", (0, 0), placeta + banderas, ajuntament.CERO),
    ]


def afueras():
    """Los árboles que se han quedado dentro de un sitio con modelo propio, donde los da la foto aérea, y el agua de la piscina."""
    q = en("can_ferrando")
    ferr = [pieza("ficus", *q(s, t), variant=k % 3, scale=e) for k, (s, t, e) in enumerate(ferrando.COPAS)]
    c = en("cementeri")
    palmas = [pieza("palm", *c(*p), height=h) for p, h in zip(((-37.0, -30.0), (-31.6, -29.6), (-23.6, -31.4), (-18.4, -32.2), (-14.0, -33.4)), (6.4, 8.2, 9.0, 7.4, 8.6))]
    e, suelo = en("esports"), planta.suelo("esports")
    agua = []
    for vaso, y in esports.piscina(Obra(), suelo):
        v = list(vaso.exterior.coords)[:4]
        agua.append(pieza("water", corners=[[round(k, 2) for k in e(*p)] for p in v], y=round(y - suelo(*v[0]), 2), look="pool"))
    seto = [esports.en(*p) for p in ((511, 504), (572, 641), (590, 671))]
    setos = [pieza("hedge", **{"from": [round(k, 2) for k in e(*a)], "to": [round(k, 2) for k in e(*b)], "width": 0.9, "height": 1.7, "species": "dark"}) for a, b in zip(seto[:-1], seto[1:])]
    sitio = lambda nombre: escena.distrito(planta.sitio(nombre)[0])  # noqa: E731
    return [
        ("Arbres de Can Ferrando", sitio("can_ferrando"), ferr, ferrando.CERO + ferrando.ALTO),
        ("Palmeres del cementeri", sitio("cementeri"), palmas),
        ("Piscina", sitio("esports"), agua + setos),
    ]


def main():
    modelos = []
    for nombre, donde, sitio, giro in MODELOS:
        at, rumbo = planta.sitio(sitio)
        programa, funcion = donde.split(".")
        modelos.append((nombre, programa if funcion == "modelo" else funcion, getattr(importlib.import_module(programa), funcion), at, rumbo if giro is None else giro))
    escena.escribe(Path(sys.argv[1]).resolve(), "montuiri", modelos, placa_major() + afueras(), planta.relieve())


if __name__ == "__main__":
    main()
