"""De las coordenadas oficiales (ETRS89 / UTM 31N, EPSG:25831) a las del juego.

El juego mide en metros, x al este y z al sur, y la Plaça d'Espanya que ya estaba dibujada ocupa el
distrito (1, 0). Esa plaza mira a 41,5 grados del norte, así que todo el municipio va girado lo mismo:
con un giro nada se estira y las calles de alrededor llegan a la plaza casi en su sitio. Lo poco que
falta (la plaza está dibujada algo más pequeña que la real) se reparte en los primeros metros.
"""
import numpy as np

GIRO = np.radians(41.5)
# Punto real (E, N) que cae en el punto (x, z) del juego.
REAL = np.array([470248.0, 4380712.0])
JUEGO = np.array([388.0, 252.0])
# El distrito dibujado a mano: ahí no se pone nada del municipio.
PLAZA = (256.0, 0.0, 512.0, 256.0)
# Dónde se reparte la diferencia: desde el borde de la plaza hasta aquí (m).
ANILLO = 220.0
# Salidas de la plaza: (dónde cae la calle real, dónde está en el juego).
AJUSTES = [
    ((256.0, 172.6), (256.0, 166.0)),  # les Avingudes, al oeste
    ((512.0, 209.1), (512.0, 196.0)),  # les Avingudes, al este
    ((252.0, 23.3), (266.0, 6.0)),  # cruce del noroeste
    ((486.3, 0.0), (496.0, 0.0)),  # calle que sube por el este del parque
    ((353.5, 0.0), (353.5, 0.0)),
    ((265.7, 275.7), (266.0, 275.7)),
    ((454.0, 256.0), (454.0, 256.0)),
]
# Las dos calzadas de les Avingudes acaban justo donde empiezan las de la plaza: (dónde acaba la real, dónde
# está el centro de esa mitad de la avenida dibujada). El eje se corre en los primeros metros.
EMPALMES = [
    ((512.0, 189.5), (512.0, 191.2)),
    ((512.0, 212.8), (512.0, 200.8)),
    ((256.0, 155.5), (256.0, 161.2)),
    ((256.0, 177.6), (256.0, 170.8)),
]
# En cuántos metros se reparte.
EMPALME = 40.0

# Cabrera está 45 km al sur. A esa distancia el juego perdería finura (sus cuentas llevan siete cifras) y en medio
# solo hay mar, así que el archipiélago entero va corrido en línea recta hasta la boca de la bahía: ni se gira ni
# se estira. Es de Cabrera lo que en la realidad queda al sur de SUR y en el juego, al sur de CORTE.
SUR = 4350000.0
CORTE = 6900.0
CABRERA = np.array([-44800.0, -4864.0])

_c, _s = np.cos(GIRO), np.sin(GIRO)


def recto(p):
    """Solo giro y traslado."""
    d = np.asarray(p, float) - REAL
    e, n = d[..., 0], d[..., 1]
    q = np.stack([e * _c - n * _s, -e * _s - n * _c], -1) + JUEGO
    return q + CABRERA * (np.asarray(p, float)[..., 1:] < SUR)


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
        d = v - CABRERA * (v[..., 1:] > CORTE) - JUEGO
        return np.stack([d[..., 0] * _c - d[..., 1] * _s, -d[..., 0] * _s - d[..., 1] * _c], -1) + REAL

    forma, q = q.shape, q.reshape(-1, 2)
    v = q.copy()
    # Fuera del anillo no hay nada que deshacer.
    x0, z0, x1, z1 = PLAZA
    m = ANILLO + 60.0
    cerca = np.nonzero((q[:, 0] > x0 - m) & (q[:, 0] < x1 + m) & (q[:, 1] > z0 - m) & (q[:, 1] < z1 + m))[0]
    if AJUSTES and len(cerca):
        for _ in range(vueltas):
            v[cerca] += q[cerca] - al_juego(gira(v[cerca]))
    return gira(v).reshape(forma)
