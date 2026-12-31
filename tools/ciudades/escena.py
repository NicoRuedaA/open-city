"""Escribe en una ciudad sus modelos propios y lo que se pone en sus plazas: `models/` y `scenery/`.

Cada ciudad lo llama desde su `monumentos.py` (`own_programs`, en su `datos.toml`).
"""
import json
import math

from obra import copia_texturas


def pieza(kind, x=None, z=None, giro=None, **mas):
    """Una pieza del mobiliario: banco, farola, maceta, terraza… Sin `x` ni `z`, las que van de esquina a esquina."""
    lineas = [f'[[group.pieces]]\nkind = "{kind}"'] + ([f"at = [{x:.2f}, {z:.2f}]"] if x is not None else [])
    if giro is not None:
        lineas.append(f"yaw_deg = {giro:.1f}")
    lineas += [f"{k} = {str(v).lower() if isinstance(v, bool) else json.dumps(v)}" for k, v in mas.items()]
    return "\n".join(lineas) + "\n"


# Franjas de las banderas, de arriba abajo: color y parte del alto.
ROJO, ORO = [0.68, 0.03, 0.04], [0.95, 0.62, 0.02]
BANDERAS = {
    "espanya": [[ROJO, 0.25], [ORO, 0.5], [ROJO, 0.25]],
    "senyera": [[ROJO if k % 2 else ORO, 0.1111] for k in range(9)],
    "europa": [[[0.01, 0.06, 0.38], 1.0]],
}


def bandera(x, z, y, cual, giro=20.0, size=(2.1, 1.4)):
    """Una bandera atada por arriba a `y` metros del suelo."""
    return pieza("flag", x, z, giro, y=round(y, 2), size=list(size), stripes=BANDERAS[cual])


def en(at, rumbo):
    """De los metros de un edificio (`s`, `t`) a los del juego."""
    (x, z), r = at, math.radians(rumbo)
    return lambda s, t: (x + s * math.cos(r) - t * math.sin(r), z + s * math.sin(r) + t * math.cos(r))


def distrito(at):
    return math.floor(at[0] / 256), math.floor(at[1] / 256)


def luz(x, z, y, lumenes):
    """Una bombilla cálida, que se enciende al anochecer."""
    return pieza("light", x, z, y=round(y, 2), lumens=lumenes, range=17, color=[1.0, 0.80, 0.55])


def escribe(destino, ciudad, modelos, plazas, relieve=None):
    """`modelos` son (nombre, fichero, función que lo hace, sitio, rumbo), y `plazas`, (nombre, distrito, piezas) y, si el
    suelo lo pone un modelo, su altura sobre el mar. `relieve`, el de la ciudad: hace falta si algún modelo lleva luces."""
    (destino / "scenery").mkdir(parents=True, exist_ok=True)
    grupos, hechos = {}, {}
    for nombre, fichero, hace, at, rumbo in modelos:
        if fichero not in hechos:
            hechos[fichero] = hace()
            hechos[fichero].escribe(destino / f"models/{fichero}.glb")
        o = hechos[fichero]
        grupos.setdefault(distrito(at), []).append((nombre, [o.pieza(f"{fichero}.glb", at, -rumbo or 0.0)], None))
        if o.luces:
            q = en(at, rumbo)
            grupos[distrito(at)].append((f"Luces: {nombre}", [luz(*q(s, t), y, n) for s, t, y, n in o.luces], relieve.alto(*at) + o.alza))
        print(f"{nombre}: {len(o.cajas)} cajas de choque", flush=True)
    copia_texturas(destino, hechos.values())
    for nombre, d, piezas, *suelo in plazas:
        grupos.setdefault(d, []).append((nombre, piezas, suelo[0] if suelo else None))
    for (x, z), lista in sorted(grupos.items()):
        texto = f"# Lo escribe tools/ciudades/{ciudad}/monumentos.py: no se edita a mano.\n\n"
        texto += "\n".join(f'[[group]]\nname = "{nombre}"\n' + (f"floor = {suelo:.2f}\n" if suelo is not None else "") + "\n" + "\n".join(piezas) for nombre, piezas, suelo in lista)
        (destino / f"scenery/d{x}_{z}.toml").write_text(texto)
