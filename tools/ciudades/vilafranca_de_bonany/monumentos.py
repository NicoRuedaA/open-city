"""Los edificios con modelo propio de Vilafranca de Bonany y lo que se pone en sus plazas.

    python -I monumentos.py CIUDAD

Escribe `models/*.glb`, `models/tex/` y `scenery/*.toml`. Lo llama `municipio/rehaz.py` cuando el relieve ya está escrito:
varios modelos siguen la cuesta de verdad.
"""
import importlib
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI.parent)]

import cementeri  # noqa: E402
import escena  # noqa: E402
import esglesia  # noqa: E402
import esports  # noqa: E402
import palmeres  # noqa: E402
import planta  # noqa: E402
import sant_marti  # noqa: E402
from escena import pieza  # noqa: E402

# Nombre en el juego, programa y función, y sitio en `plantas.json`.
MODELOS = [
    ("Església de Santa Bàrbara", "esglesia.modelo", "esglesia"),
    ("Edifici de la plaça de ses Palmeres", "palmeres.edificio", "palmeres"),
    ("Plaça de ses Palmeres", "palmeres.placa", "palmeres"),
    ("Molí Nou", "moli_nou.modelo", "moli_nou"),
    ("Cases de Sant Martí", "sant_marti.modelo", "sant_marti"),
    ("Cementeri", "cementeri.modelo", "cementeri"),
    ("Poliesportiu", "esports.modelo", "esports"),
    ("Pou de Viguet", "pou.modelo", "pou"),
]


def en(nombre):
    """De los metros de un edificio a los del juego."""
    return escena.en(*planta.sitio(nombre))


def plazas():
    sitio = lambda nombre: escena.distrito(planta.sitio(nombre)[0])  # noqa: E731
    i = en("esglesia")
    # Las dos washingtonias altas del costado, las palmeras de los parterres y el árbol grande, medidos en las fotos.
    jardin = [pieza("palm", *i(s, t), height=h, crown=c) for s, t, h, c in ((12.5, 13.0, 12.5, 0.8), (21.5, 13.0, 10.5, 0.8), (39.5, 10.6, 4.6, 1.3), (39.2, -5.4, 4.2, 1.2))]
    p = en("palmeres")
    palmas = [pieza("palm", *p(s, t), height=h, crown=c) for s, t, h, c in palmeres.PALMERAS]
    placa = (planta.sitio("palmeres")[0][0] - 13, planta.sitio("palmeres")[0][1] - 41)
    m = en("sant_marti")
    marti = [pieza("palm", *m(s, t), height=h) for s, t, h in sant_marti.PALMERAS]
    e = en("esports")
    piscina = [pieza("palm", *e(*esports.en(s, t)), height=h, crown=0.8) for s, t, h in esports.PALMERAS]
    c = en("cementeri")
    r = lambda v: [round(k, 2) for k in v]  # noqa: E731
    setos = [pieza("hedge", **{"from": r(c(*a)), "to": r(c(*b)), "width": w, "height": h, "species": q}) for a, b, w, h, q in cementeri.SETOS]
    return [
        ("Jardí de l'església", sitio("esglesia"), jardin, esglesia.CERO + esglesia.F),
        ("Palmeres de la plaça", escena.distrito(placa), palmas),
        ("Palmeres de Sant Martí", sitio("sant_marti"), marti),
        ("Palmeres de la piscina", sitio("esports"), piscina),
        ("Bardisses del cementeri", sitio("cementeri"), setos),
    ]


def main():
    modelos = []
    for nombre, donde, sitio in MODELOS:
        programa, funcion = donde.split(".")
        modelos.append((nombre, programa if funcion == "modelo" else funcion, getattr(importlib.import_module(programa), funcion), *planta.sitio(sitio)))
    escena.escribe(Path(sys.argv[1]).resolve(), "vilafranca_de_bonany", modelos, plazas(), planta.relieve())


if __name__ == "__main__":
    main()
