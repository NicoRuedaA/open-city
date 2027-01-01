"""El parterre de ocho lados de sa Plaça, visto en la foto aérea. El bordillo, la columna y su altura son a ojo."""
from shapely.geometry import Polygon

from obra import Obra, poligono

PIEDRA = (0.92, 0.89, 0.82)


def modelo():
    o = Obra()
    fuera, dentro = Polygon(poligono(0, 0, 4.3)), Polygon(poligono(0, 0, 3.85))
    o.prisma("bordillo", fuera.difference(dentro), -0.4, 0.42, PIEDRA)
    o.cornisa("bordillo", Polygon(poligono(0, 0, 4.25)).difference(Polygon(poligono(0, 0, 3.9))), 0.42, [(0.07, 0.06)], (0.97, 0.94, 0.88))
    o.tapa("tierra", "revoco", dentro, 0.30, (0.36, 0.27, 0.19))
    o.prisma("columna", poligono(0, 0, 0.75), 0.2, 0.75, PIEDRA)
    y = o.cornisa("columna", poligono(0, 0, 0.55), 0.75, [(0.16, 0.10), (0.12, 0.02)], PIEDRA)
    o.torno("columna", "piedra_mares", (0, 0), [(0.24, y), (0.22, y + 1.2), (0.17, y + 2.5), (0.26, y + 2.62), (0.26, y + 2.74), (0.0, y + 2.76)], PIEDRA, 14)
    o.torno("columna", "piedra_mares", (0, 0), [(0.12, y + 2.74), (0.27, y + 3.0), (0.22, y + 3.28), (0.0, y + 3.42)], PIEDRA, 14)
    o.choca(-4.1, 4.1, -1.8, 1.8, 0.45, -0.4)
    o.choca(-1.8, 1.8, -4.1, 4.1, 0.45, -0.4)
    o.choca(-3.0, 3.0, -3.0, 3.0, 0.45, -0.4)
    o.choca(-0.5, 0.5, -0.5, 0.5, 4.0)
    return o
