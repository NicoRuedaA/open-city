"""De las coordenadas oficiales (ETRS89 / UTM) a las del juego, con los números de cada ciudad:
`tools/ciudades/<ciudad>/datos.toml`. La ciudad es lo primero que se le dice a cada programa.

El juego mide en metros, x al este y z al sur. El municipio se mueve y, si hace falta, se gira (`turn_deg`): con
un giro nada se estira. Si hay un distrito dibujado a mano (`plaza`) y no mide lo mismo que el sitio real, la
diferencia se reparte en los primeros metros de alrededor.
"""
import sys
import tomllib
from pathlib import Path

import numpy as np

CIUDAD = sys.argv[1] if len(sys.argv) > 1 else ""
_fichero = Path(__file__).resolve().parents[1] / CIUDAD / "datos.toml"
if not CIUDAD or not _fichero.is_file():
    raise SystemExit(f"falta la ciudad: python -I {Path(sys.argv[0]).name} CIUDAD … (no está {_fichero})")
DATOS = tomllib.loads(_fichero.read_text())

EPSG = DATOS["epsg"]
ZONAS = {n: tuple(c) for n, c in DATOS["areas"].items()}
_marco = DATOS.get("frame", {})
GIRO = np.radians(_marco.get("turn_deg", 0.0))
# Punto real (E, N) que cae en el punto (x, z) del juego.
REAL = np.array(_marco.get("real", [0.0, 0.0]))
JUEGO = np.array(_marco.get("game", [0.0, 0.0]))
TESELAS = tuple(_marco.get("tiles", (0, 0, 0, 0)))
CASCO = DATOS.get("old_town", [])

_plaza = DATOS.get("plaza")
# El distrito dibujado a mano, si lo hay, y lo que ocupa.
LA_PLAZA = tuple(_plaza["district"]) if _plaza else None
PLAZA = (LA_PLAZA[0] * 256.0, LA_PLAZA[1] * 256.0, LA_PLAZA[0] * 256.0 + 256.0, LA_PLAZA[1] * 256.0 + 256.0) if _plaza else None
NOMBRE_PLAZA = _plaza["name"] if _plaza else ""
ANILLO = _plaza["ring"] if _plaza else 0.0
AJUSTES = _plaza.get("shifts", []) if _plaza else []
EMPALMES = _plaza.get("joints", []) if _plaza else []
EMPALME = _plaza.get("joint_m", 40.0) if _plaza else 0.0

# Una isla lejana que se trae más cerca.
_isla = DATOS.get("far_island")
SUR = _isla["south_of"] if _isla else -np.inf
CORTE = _isla["cut"] if _isla else np.inf
ISLA = np.array(_isla["move"] if _isla else [0.0, 0.0])

_c, _s = np.cos(GIRO), np.sin(GIRO)


def rustica(ref):
    """¿Es una finca del campo? Su referencia empieza por el código del municipio y una letra; la de una parcela
    urbana lleva siete cifras."""
    return ref[:5] == DATOS["cadastre"] and ref[5:6].isalpha()


def recto(p):
    """Solo giro y traslado."""
    d = np.asarray(p, float) - REAL
    e, n = d[..., 0], d[..., 1]
    q = np.stack([e * _c - n * _s, -e * _s - n * _c], -1) + JUEGO
    return q + ISLA * (np.asarray(p, float)[..., 1:] < SUR)


def _peso(q):
    x0, z0, x1, z1 = PLAZA
    dx = np.maximum(np.maximum(x0 - q[..., 0], q[..., 0] - x1), 0)
    dz = np.maximum(np.maximum(z0 - q[..., 1], q[..., 1] - z1), 0)
    t = np.clip(1 - np.hypot(dx, dz) / ANILLO, 0, 1)
    return t * t * (3 - 2 * t)


def al_juego(p):
    q = recto(p)
    if not AJUSTES:
        return q
    a = np.array([k[0] for k in AJUSTES], float)
    d = np.array([k[1] for k in AJUSTES], float) - a
    w = 1 / (((q[..., None, :] - a) ** 2).sum(-1) + 30.0**2) ** 1.5
    mueve = (w[..., None] * d).sum(-2) / w.sum(-1)[..., None]
    return q + mueve * _peso(q)[..., None]


def al_real(q, vueltas=30):
    """La inversa, para preguntar las alturas."""
    q = np.asarray(q, float)

    def gira(v):
        d = v - ISLA * (v[..., 1:] > CORTE) - JUEGO
        return np.stack([d[..., 0] * _c - d[..., 1] * _s, -d[..., 0] * _s - d[..., 1] * _c], -1) + REAL

    forma, q = q.shape, q.reshape(-1, 2)
    v = q.copy()
    if AJUSTES:
        # Fuera del anillo no hay nada que deshacer.
        x0, z0, x1, z1 = PLAZA
        m = ANILLO + 60.0
        cerca = np.nonzero((q[:, 0] > x0 - m) & (q[:, 0] < x1 + m) & (q[:, 1] > z0 - m) & (q[:, 1] < z1 + m))[0]
        if len(cerca):
            for _ in range(vueltas):
                v[cerca] += q[cerca] - al_juego(gira(v[cerca]))
    return gira(v).reshape(forma)
