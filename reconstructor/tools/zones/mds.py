"""Alturas de cubierta con el modelo de superficies de 2,5 m del IGN, sin descargar LAZ."""

import hashlib
import math
from urllib.request import Request, urlopen

import numpy as np
from dossier import AGENT
from medir import stats
from PIL import Image
from pyproj import Transformer
from shapely import contains_xy

CREDIT = 'Obra derivada de MDSnE2,5 CC-BY 4.0 scne.es'
SERVICE = 'https://wcs-mds.idee.es/mds?service=WCS&version=2.0.1&request=GetCoverage&format=image/tiff&coverageId=mdsn_e025'
# El servicio trabaja en huso 30 extendido para toda España, también donde Catastro usa el 29 o el 31.
EPSG = 25830
CELL = 2.5
# Metros sobre el suelo a partir de los que un punto es cubierta.
ROOF = 2.0
STOREY = 3.1


def url(site):
    e, n = Transformer.from_crs(4326, EPSG, always_xy=True).transform(site.lon, site.lat)
    r = site.radius + CELL
    x0, x1, y0, y1 = (math.floor(e - r), math.ceil(e + r), math.floor(n - r), math.ceil(n + r))
    return f'{SERVICE}&subset=x({x0},{x1})&subset=y({y0},{y1})'


def fetch(site, folder):
    link = url(site)
    path = folder / (hashlib.sha256(link.encode()).hexdigest()[:16] + '-mdsne.tif')
    if not path.exists():
        with urlopen(Request(link, headers={'User-Agent': AGENT}), timeout=90) as response:
            data = response.read()
        # Los errores del servicio llegan como XML con respuesta 200.
        if data[:4] not in (b'II*\0', b'MM\0*'):
            raise ValueError('El servicio no devolvió un TIFF. Revisa la zona y repite más tarde.')
        path.write_bytes(data)
    return path


def grid(path, site):
    """Centros de celda en los ejes del objeto y altura sobre el suelo."""
    with Image.open(path) as image:
        heights = np.asarray(image, dtype=float)
        step, tie = image.tag_v2[33550], image.tag_v2[33922]
    rows, columns = np.indices(heights.shape)
    e = tie[3] + (columns.ravel() + 0.5 - tie[0]) * step[0]
    n = tie[4] - (rows.ravel() + 0.5 - tie[1]) * step[1]
    x, y = site.local(*Transformer.from_crs(EPSG, site.epsg, always_xy=True).transform(e, n))
    h = heights.ravel()
    return x, y, np.where((h > 0) & (h < 300), h, 0)


def measure_parts(parts, cells):
    x, y, h = cells
    rows = {}
    for code, part in parts.items():
        # Solo celdas enteras dentro: en las del borde se cuela la altura del vecino o del patio.
        inside = part.buffer(-CELL / 2)
        values = h[contains_xy(inside, x, y)] if not inside.is_empty else h[:0]
        roof = values[values >= ROOF]
        item = {'cells': len(values), 'roof': stats(roof, 6)}
        if len(values) < 6:
            item['review'] = 'pieza pequeña para esta malla'
        elif len(roof) < 0.75 * len(values):
            item['review'] = 'parte de la huella sin cubierta en el vuelo'
        elif np.ptp(np.percentile(roof, [20, 80])) > STOREY:
            item['review'] = 'varias alturas'
        rows[code] = item
    return rows
