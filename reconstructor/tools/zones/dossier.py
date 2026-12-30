"""Dossier privado de una zona española. Las descargas se reutilizan por URL."""

import argparse
import hashlib
import itertools
import json
import math
import re
import sys
from datetime import UTC, datetime
from pathlib import Path
from urllib.parse import urlencode, urlsplit
from urllib.request import Request, urlopen

from defusedxml.ElementTree import ParseError, fromstring
from PIL import Image
from pyproj import Transformer
from shapely import LineString, Point, Polygon, box, make_valid, transform, union_all
from shapely.geometry import mapping

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools/lidar'))

from medir import Site

AGENT = 'CityReconstruction/1.0 (+https://github.com/rubmoyanop/city-reconstruction)'


def urls(spec):
    lat, lon, epsg, radius = (spec[k] for k in ('lat', 'lon', 'epsg', 'radius'))
    if epsg not in (25829, 25830, 25831) or not (
        10 <= radius <= 200 and 35 <= lat <= 44 and -10 <= lon <= 5
    ):
        raise ValueError('Revisa el huso ETRS89, el centro en grados y el radio de 10 a 200 m.')
    t = Transformer.from_crs(4326, epsg, always_xy=True)
    e, n = t.transform(lon, lat)
    bounds = [round(v, 2) for v in (e - radius, n - radius, e + radius, n + radius)]
    bbox = ','.join(map(str, bounds))
    geo = ','.join(f'{v:.7f}' for v in t.transform_bounds(*bounds, direction='INVERSE'))
    px = int(radius * 12)
    crs = f'EPSG:{epsg}'
    query = f'[out:json][timeout:25];nwr(around:{radius},{lat},{lon})[~"^(amenity|shop|office|tourism|craft|entrance|highway|natural)$"~"."];out center;'
    return bounds, {
        'catastro.gml': 'https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=BU.BUILDINGPART&SRSNAME='
        + crs
        + '&BBOX='
        + bbox
        + ','
        + crs,
        'ortho.jpg': f'https://www.ign.es/wms-inspire/pnoa-ma?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=OI.OrthoimageCoverage&STYLES=&CRS={crs}&BBOX={bbox}&WIDTH={px}&HEIGHT={px}&FORMAT=image/jpeg',
        'osm.json': 'https://overpass-api.de/api/interpreter?' + urlencode({'data': query}),
        'commons.json': 'https://commons.wikimedia.org/w/api.php?'
        + urlencode(
            {
                'action': 'query',
                'generator': 'geosearch',
                'ggscoord': f'{lat}|{lon}',
                'ggsradius': radius,
                'ggsnamespace': 6,
                'ggslimit': 50,
                'prop': 'imageinfo',
                'iiprop': 'extmetadata|url',
                'iiurlwidth': 1024,
                'format': 'json',
            }
        ),
        'panoramax.json': f'https://api.panoramax.xyz/api/search?bbox={geo}&limit=100',
    }


def polygons(geometry):
    if geometry.is_empty:
        return
    if isinstance(geometry, Polygon):
        yield geometry
    else:
        for item in getattr(geometry, 'geoms', []):
            yield from polygons(item)


def parts(xml, epsg):
    root = fromstring(xml)
    if not root.tag.endswith('FeatureCollection'):
        raise ValueError(root.findtext('.//{*}ExceptionText') or 'Catastro no devolvió edificios')
    result = {}
    for part in root.findall('.//{*}BuildingPart'):
        key = part.findtext('.//{*}localId')
        if not key or not re.fullmatch(r'[\w.-]+', key):
            raise ValueError('Identificador catastral inválido')
        floors = part.findtext('.//{*}numberOfFloorsAboveGround')
        if floors and int(floors) <= 0:
            continue
        for surface in part.findall('.//{*}Surface'):
            if surface.get('srsName', '').split(':')[-1] != str(epsg):
                raise ValueError('CRS catastral inesperado')
            for patch in surface.findall('.//{*}PolygonPatch'):
                rings = []
                for pos in patch.findall('.//{*}posList'):
                    coords = list(map(float, pos.text.split()))
                    if pos.get('srsDimension', '2') != '2' or len(coords) % 2:
                        raise ValueError('Se esperaba un contorno XY')
                    rings.append(list(zip(coords[::2], coords[1::2])))
                if rings:
                    poly = make_valid(Polygon(rings[0], rings[1:]))
                    result.setdefault(key, []).extend(polygons(poly))
    if not result:
        raise ValueError('Sin partes sobre rasante. Revisa el área y la respuesta WFS.')
    return {k: union_all(v) for k, v in result.items() if v}


def frontages(buildings, axis, shops):
    """Ejes X este, Z sur. Mide únicamente aristas exteriores del edificio unido."""
    rows = []
    for ref, geometry in buildings.items():
        edges = []
        for poly in polygons(geometry):
            vertices = list(poly.exterior.coords)
            for a, b in itertools.pairwise(vertices):
                edge = LineString([a, b])
                if edge.length < 1:
                    continue
                mid = edge.centroid
                s = axis.project(mid)
                q = axis.interpolate(s)
                if q.distance(mid) > 11 or s <= 0 or s >= axis.length:
                    continue
                p, r = axis.interpolate(max(0, s - 0.1)), axis.interpolate(s + 0.1)
                dx, dz = r.x - p.x, r.y - p.y
                dot = dx * (b[0] - a[0]) + dz * (b[1] - a[1])
                if abs(dot) <= 0.8 * edge.length * math.hypot(dx, dz):
                    continue
                side = 'derecha' if dx * (mid.y - q.y) - dz * (mid.x - q.x) > 0 else 'izquierda'
                edges.append((s, side, edge))
        for side in sorted({v[1] for v in edges}):
            group = [(s, e) for s, k, e in edges if k == side]
            candidates = []
            for name, point in shops:
                d = min(e.distance(point) for _, e in group)
                if d <= 4:
                    candidates.append({'name': name, 'distance': round(d, 2)})
            rows.append(
                {
                    'ref': ref,
                    'side': side,
                    's': round(min(s for s, _ in group), 2),
                    'meters': round(sum(e.length for _, e in group), 2),
                    'candidates': candidates,
                    'edges': [list(e.coords) for _, e in group],
                }
            )
    return sorted(rows, key=lambda row: row['s'])


def save(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


def commons(data):
    for obj in data.get('query', {}).get('pages', {}).values():
        info = obj.get('imageinfo', [{}])[0]
        meta = info.get('extmetadata', {})
        license_id = meta.get('LicenseShortName', {}).get('value', '')
        url = info.get('thumburl', '')
        source = urlsplit(url)
        if not re.fullmatch(r'CC0|CC BY [1-4]\.0', license_id):
            continue
        if source.scheme != 'https' or source.hostname not in (
            'upload.wikimedia.org',
            'thumb.wikimedia.org',
        ):
            continue
        if not source.path.lower().endswith(('.jpg', '.jpeg')) or not meta.get('Artist'):
            continue
        yield {
            'title': obj['title'],
            'author': re.sub('<[^>]+>', '', meta['Artist']['value']),
            'license': license_id,
            'terms': meta.get('LicenseUrl', {}).get('value'),
            'page': info['descriptionurl'],
            'url': url,
            'id': int(obj['pageid']),
        }


def dossier(spec, offline=False, photos=0):
    key = spec['id']
    if not re.fullmatch('[a-z0-9][a-z0-9_-]*', key):
        raise ValueError('Identificador de zona inválido')
    bounds, links = urls(spec)
    folder = ROOT / 'data' / 'dossiers' / key
    folder.mkdir(parents=True, exist_ok=True)
    manifest = {'zone': spec, 'boundsUTM': bounds, 'sources': {}, 'errors': {}}

    def fetch(name):
        url = links[name]
        file = folder / (hashlib.sha256(url.encode()).hexdigest()[:16] + '-' + name)
        if not file.exists():
            if offline:
                raise ValueError('Falta en caché')
            with urlopen(Request(url, headers={'User-Agent': AGENT}), timeout=45) as response:
                data = response.read()
            if name.endswith('.json'):
                payload = json.loads(data)
                if 'error' in payload or 'remark' in payload:
                    raise ValueError(str(payload.get('error') or payload.get('remark')))
                if name == 'panoramax.json' and not isinstance(payload.get('features'), list):
                    raise ValueError('Respuesta de Panoramax incompleta')
            elif name.endswith('.gml'):
                parts(data, spec['epsg'])
            elif not data.startswith(b'\xff\xd8'):
                raise ValueError('El WMS no devolvió un JPEG')
            file.write_bytes(data)
        manifest['sources'][name] = {
            'file': file.name,
            'url': url,
            'date': datetime.fromtimestamp(file.stat().st_mtime, UTC).isoformat(),
        }
        return file

    files = {}
    for name in links:
        try:
            files[name] = fetch(name)
        except (OSError, ValueError, ParseError) as error:
            manifest['errors'][name] = str(error)
    items = []
    if 'commons.json' in files:
        metadata = json.loads(files['commons.json'].read_bytes())
        if 'error' in metadata:
            manifest['errors']['commons.json'] = metadata['error'].get('info', 'Error en Commons')
        items = list(commons(metadata))
        words = {w for w in spec['title'].casefold().split() if len(w) > 3}
        items.sort(
            key=lambda i: (-sum(w in i['title'].casefold() for w in words), i['license'] != 'CC0')
        )
        for item in items[:photos]:
            name = f'commons-{item["id"]}.jpg'
            links[name] = item['url']
            try:
                item['file'] = fetch(name).name
            except (OSError, ValueError, ParseError) as error:
                manifest['errors'][name] = str(error)
    save(folder / 'fotos.json', items)
    save(folder / 'manifest.json', manifest)
    if 'catastro.gml' not in files:
        raise ValueError(f'Falta Catastro. Revisa {folder}/manifest.json')
    raw = parts(files['catastro.gml'].read_bytes(), spec['epsg'])
    t = Transformer.from_crs(spec['epsg'], 4326, always_xy=True)
    m = 6378137 * math.pi / 180
    scale = m * math.cos(math.radians(spec['lat']))

    def local(lon, lat):
        return ((lon - spec['lon']) * scale, (spec['lat'] - lat) * m)

    def xz(e, n):
        return local(*t.transform(e, n))

    buildings = {}
    target = {}
    geos = {code: transform(geom, xz, interleaved=False) for code, geom in raw.items()}
    for code, g in geos.items():
        ref = code.split('_part')[0]
        buildings.setdefault(ref, []).append(g)
        if ref == spec.get('ref'):
            for i, poly in enumerate(polygons(g)):

                def ring(r):
                    return [[x, -z] for x, z in list(r.coords)[:-1]]

                coords = ring(poly.exterior)
                target[f'{code}-{i}'] = (
                    {'outer': coords, 'holes': [ring(h) for h in poly.interiors]}
                    if poly.interiors
                    else coords
                )
    # Evitar medir piezas truncadas o que requieran suelo fuera del recorte.
    r = spec['radius'] * 0.97
    window = box(-r, -r, r, r)
    batch = {code: mapping(geom) for code, geom in geos.items() if window.contains(geom.buffer(6))}
    save(folder / 'partes.json', batch)
    manifest['completeParts'] = len(batch)
    if target:
        lidar = {
            'id': key,
            'lat': spec['lat'],
            'lon': spec['lon'],
            'epsg': spec['epsg'],
            'projection': 'local',
            'yaw': 0,
            'parts': target,
        }
        manifest['tiles'] = list(Site(lidar).tiles())
        save(folder / 'lidar.json', lidar)
    else:
        (folder / 'lidar.json').unlink(missing_ok=True)
        if spec.get('ref'):
            manifest['errors']['ref'] = 'No se encontró la referencia solicitada'
    shops = []
    if 'osm.json' in files:
        osm = json.loads(files['osm.json'].read_bytes())
        if 'remark' in osm:
            manifest['errors']['osm.json'] = osm['remark']
        for item in osm.get('elements', []):
            tags = item.get('tags', {})
            p = item.get('center', item)
            if (
                'lon' in p
                and tags.get('name')
                and any(k in tags for k in ('shop', 'amenity', 'office', 'craft'))
            ):
                shops.append((tags['name'], Point(local(p['lon'], p['lat']))))
    footprints = {ref: union_all(gs) for ref, gs in buildings.items()}
    axis = LineString(spec['axis']) if spec.get('axis') else None
    rows = frontages(footprints, axis, shops) if axis else []
    save(folder / 'frentes.json', rows)
    photos = []
    if 'panoramax.json' in files:
        for f in json.loads(files['panoramax.json'].read_bytes())['features']:
            lon, lat = f['geometry']['coordinates'][:2]
            point = Point(local(lon, lat))
            if point.distance(Point(0, 0)) <= spec['radius'] and all(
                point.distance(Point(p['xz'])) >= 8 for p in photos
            ):
                photos.append(
                    {
                        'xz': list(point.coords[0]),
                        'date': f['properties'].get('datetime'),
                        'url': 'https://api.panoramax.xyz/#focus=pic&pic=' + f['id'],
                    }
                )
    save(folder / 'camaras.json', photos)
    manifest.update(parts=len(raw), selected=len(target), frontages=len(rows), cameras=len(photos))
    save(folder / 'manifest.json', manifest)
    import matplotlib

    matplotlib.use('Agg')
    import matplotlib.pyplot as plt

    fig, ax = plt.subplots(figsize=(9, 9))
    ax.set_facecolor('#333c45')
    if 'ortho.jpg' in files:
        from matplotlib.transforms import Affine2D

        e, n, E, N = bounds
        a, b = xz(e, n)
        c, d = xz(E, n)
        g, h = xz(e, N)
        aff = Affine2D.from_values(c - a, d - b, g - a, h - b, a, b)
        ax.imshow(
            Image.open(files['ortho.jpg']),
            extent=(0, 1, 0, 1),
            origin='upper',
            transform=aff + ax.transData,
        )
    for ref, geom in footprints.items():
        for poly in polygons(geom):
            for r in [poly.exterior, *poly.interiors]:
                ax.plot(
                    *r.xy,
                    color='#ffe568' if ref == spec.get('ref') else 'white',
                    lw=2 if ref == spec.get('ref') else 0.55,
                )
    if axis:
        ax.plot(*axis.xy, color='#00edfb', ls='--', lw=2)
    for row in rows:
        for edge in row['edges']:
            ax.plot(*zip(*edge), color='#ff712e', lw=3)
    r = spec['radius'] * 0.97
    ax.set(xlim=(-r, r), ylim=(r, -r), aspect='equal', title=spec['title'] + '  ·  X este / Z sur (m)')
    fig.text(
        0.5,
        0.04,
        'D. G. del Catastro  ·  PNOA-MA © IGN / scne.es  ·  © colaboradores de OpenStreetMap',
        ha='center',
    )
    fig.savefig(folder / 'planta.png', dpi=150)
    fig.savefig(folder / 'planta.webp', dpi=125, pil_kwargs={'quality': 90})
    plt.close(fig)
    print(folder, {k: v for k, v in manifest.items() if k not in ('sources', 'zone')})
    return not manifest['errors']


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('zona', type=Path)
    parser.add_argument('--offline', action='store_true')
    parser.add_argument('--fotos', type=int, choices=range(6), default=0)
    args = parser.parse_args()
    sys.exit(0 if dossier(json.loads(args.zona.read_text()), args.offline, args.fotos) else 2)
