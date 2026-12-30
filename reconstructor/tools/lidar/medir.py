"""Recorta PNOA en coordenadas del objeto de Blender. Todas las longitudes en metros."""

import argparse
import json
import math
import re
import shutil
import subprocess
from pathlib import Path
from tempfile import NamedTemporaryFile, TemporaryDirectory
from urllib.parse import urlsplit
from urllib.request import urlopen

import laspy
import numpy as np
from pyproj import Transformer
from shapely import Polygon, contains_xy, union_all

ROOT = Path(__file__).resolve().parents[2]
DEMO = ROOT / 'examples/feria/lidar/puerta.json'
DATA = ROOT / 'data/lidar'
CREDIT = 'Obra derivada de LiDAR-PNOA-cob3 2022-2025 CC-BY 4.0 scne.es'


class Site:
    def __init__(self, spec):
        self.spec = spec
        self.id = spec['id']
        if not re.fullmatch(r'[a-z0-9][a-z0-9_-]*', self.id):
            raise ValueError('Usa un id en minúsculas sin espacios ni rutas.')
        self.epsg = spec['epsg']
        if self.epsg not in (25829, 25830, 25831) or spec['projection'] not in ('local', 'utm'):
            raise ValueError('Usa ETRS89 UTM 29–31 y projection local o utm.')
        self.lon, self.lat = spec['lon'], spec['lat']
        if not (-10 <= self.lon <= 5 and 35 <= self.lat <= 44):
            raise ValueError('Revisa el centro WGS84 del objeto en la Península o Baleares.')
        self.utm = Transformer.from_crs(4326, self.epsg, always_xy=True)
        self.e, self.n = self.utm.transform(self.lon, self.lat)
        if not math.isfinite(spec['yaw']):
            raise ValueError('El giro debe ser un número finito en radianes.')
        self.c, self.s = math.cos(spec['yaw']), math.sin(spec['yaw'])
        self.parts = {
            k: Polygon(v['outer'], v.get('holes')) if isinstance(v, dict) else Polygon(v)
            for k, v in spec['parts'].items()
        }
        if not self.parts or any(not p.is_valid or p.area <= 0 for p in self.parts.values()):
            raise ValueError('Indica contornos simples válidos por cuerpo.')
        footprint = union_all(list(self.parts.values()))
        outer = footprint.buffer(6)
        self.ring = outer.difference(footprint.buffer(1))
        self.set_bounds(outer.bounds)

    def set_bounds(self, bounds):
        self.bounds = bounds
        # Margen conservador para la proyección local y la convergencia de cuadrícula.
        radius = math.hypot(*np.maximum(np.abs(self.bounds[:2]), np.abs(self.bounds[2:])))
        if not radius <= 400:
            raise ValueError('Divide la zona en objetos a menos de 400 m de su pivote.')
        self.radius = radius * 1.02 + 1

    def tiles(self):
        def columns(v):
            return range(math.floor((v - self.radius) / 1000), math.floor((v + self.radius) / 1000) + 1)

        # La fila del nombre indica el norte de la esquina superior izquierda.
        for i in columns(self.e):
            for j in columns(self.n):
                lon, lat = self.utm.transform(i * 1000 + 500, j * 1000 + 500, direction='INVERSE')
                yield {'key': f'{i}-{j + 1}', 'lon': round(lon, 7), 'lat': round(lat, 7)}

    def local(self, e, n):
        if self.spec['projection'] == 'local':
            lon, lat = self.utm.transform(e, n, direction='INVERSE')
            m = math.pi * 6378137 / 180
            east, north = (lon - self.lon) * m * math.cos(math.radians(self.lat)), (lat - self.lat) * m
        else:
            east, north = e - self.e, n - self.n
        return east * self.c + north * self.s, north * self.c - east * self.s


def header(reader, site, key):
    h = reader.header
    crs = h.parse_crs()
    if not h.point_count or crs is None or crs.to_epsg() != site.epsg:
        raise ValueError(f'{key}: LAZ vacío o CRS distinto de EPSG:{site.epsg}.')
    i, j = map(int, key.split('-'))
    if (
        h.x_min < i * 1000 - 1
        or h.x_max > (i + 1) * 1000 + 1
        or h.y_min < (j - 1) * 1000 - 1
        or h.y_max > j * 1000 + 1
    ):
        raise ValueError(f'La cabecera no corresponde a la tesela {key}.')


def download(url, dest, site, key):
    if urlsplit(url).scheme != 'https':
        raise ValueError('El índice solo admite enlaces HTTPS directos autorizados.')
    dest.parent.mkdir(parents=True, exist_ok=True)
    with NamedTemporaryFile(dir=dest.parent, delete=False) as tmp:
        path = Path(tmp.name)
    try:
        with urlopen(url, timeout=90) as response, path.open('wb') as out:
            if response.read(4) != b'LASF':
                raise ValueError(f'{key}: la respuesta no es un LAS/LAZ.')
            out.write(b'LASF')
            shutil.copyfileobj(response, out)
            if response.headers.get('Content-Length') and out.tell() != int(
                response.headers['Content-Length']
            ):
                raise ValueError(f'{key}: descarga incompleta.')
        validate(path, site, key)
        path.replace(dest)
    finally:
        path.unlink(missing_ok=True)


def validate(path, site, key):
    with laspy.open(path) as reader:
        header(reader, site, key)
        for _ in reader.chunk_iterator(500_000):
            pass  # Verifica el flujo completo antes de moverlo a la caché.


def sources(site, args, tiles):
    if args.muestra:
        if args.ficha.resolve() != DEMO:
            raise ValueError('La muestra solo cubre la ficha de la Puerta de Hierros.')
        return {t['key']: DEMO.with_name(f'muestra-{t["key"]}.laz') for t in tiles}
    urls = json.loads(args.indice.read_text()) if args.indice else {}
    files = {}
    missing = []
    for tile in tiles:
        key = tile['key']
        matches = [
            f
            for f in args.cache.glob('*')
            if f.is_file()
            and re.search(rf'(^|[-_]){key}(?=[-_.])', f.name)
            and f.suffix.lower() == '.laz'
        ]
        if len(matches) > 1:
            raise ValueError(f'{key}: hay varias versiones. Aísla una campaña con --cache.')
        if matches:
            files[key] = matches[0]
        elif key in urls:
            files[key] = args.cache / f'{key}.laz'
            download(urls[key], files[key], site, key)
        else:
            missing.append(tile)
    if missing and args.cnig:
        args.cache.mkdir(parents=True, exist_ok=True)
        with TemporaryDirectory(dir=args.cache) as staging:
            run = subprocess.run(
                [
                    'node',
                    str(Path(__file__).with_name('cnig.mjs')),
                    str(args.cache),
                    staging,
                    json.dumps(missing),
                ],
                check=False,
            )
            for tile in missing:
                key = tile['key']
                path = next(Path(staging).glob(f'*{key}*'), None)
                if path:
                    validate(path, site, key)
                    files[key] = args.cache / path.name
                    path.replace(files[key])
            if run.returncode or len(files) != len(tiles):
                raise ValueError(f'Descarga incompleta. Revisa las fichas en {args.cache}.')
        return files
    if missing:
        raise ValueError(
            f'Faltan {", ".join(t["key"] for t in missing)} en {args.cache}. '
            'Usa --cnig, --indice o descarga las teselas de la guía.'
        )
    return files


def crop(site, files):
    chunks = []
    left, bottom, right, top = site.bounds
    for key, path in files.items():
        with laspy.open(path) as reader:
            header(reader, site, key)
            for points in reader.chunk_iterator(500_000):
                mask = (
                    (np.abs(points.x - site.e) <= site.radius)
                    & (np.abs(points.y - site.n) <= site.radius)
                    & np.isin(np.asarray(points.classification), [2, 3, 4, 5, 6])
                    & (np.asarray(points.withheld) == 0)
                )
                if not mask.any():
                    continue
                x, y = site.local(np.asarray(points.x)[mask], np.asarray(points.y)[mask])
                inside = (x >= left) & (x <= right) & (y >= bottom) & (y <= top)
                chunks.append(
                    np.array(
                        [x, y, np.asarray(points.z)[mask], np.asarray(points.classification)[mask]]
                    )[:, inside]
                )
    if not any(a.size for a in chunks):
        raise ValueError('Recorte vacío. Revisa huellas, anclaje, huso y cobertura.')
    return np.hstack(chunks)


def stats(values, minimum=20):
    result = {'n': len(values)}
    if len(values) >= minimum:
        result.update(
            zip(('p10', 'p50', 'p95', 'max'), np.percentile(values, [10, 50, 95, 100]).round(3).tolist())
        )
    return result


def measure(site, cloud):
    x, y, h, cl = cloud
    ground = h[(cl == 2) & contains_xy(site.ring, x, y)]
    if len(ground) < 20:
        raise ValueError(f'Solo {len(ground)} puntos de suelo. Falta una referencia vertical fiable.')
    z = h - np.median(ground)
    parts = {}
    for name, polygon in site.parts.items():
        mask = (cl == 6) & contains_xy(polygon.buffer(-0.5), x, y)
        parts[name] = stats(z[mask])
    return z, {'ground': stats(ground), 'parts': parts}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('ficha', type=Path, nargs='?', default=DEMO)
    parser.add_argument('--cache', type=Path, default=DATA / 'laz')
    parser.add_argument('--plan', action='store_true', help='Solo calcular teselas, sin red')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--muestra', action='store_true', help='Recorte de Feria incluido')
    mode.add_argument('--indice', type=Path, help='JSON de enlaces HTTPS por tesela')
    mode.add_argument('--catalogo', action='store_true', help='Localizar fichas en CNIG sin descargar')
    mode.add_argument(
        '--cnig', action='store_true', help='Usar el formulario público con Chromium visible'
    )
    args = parser.parse_args()
    if args.indice and args.indice.resolve() == DEMO.with_name('indice.json'):
        if args.ficha.resolve() != DEMO:
            raise ValueError('El índice de la muestra solo cubre la Puerta de Hierros.')
        if args.cache == DATA / 'laz':
            args.cache = DATA / 'muestra'
    site = Site(json.loads(args.ficha.read_text(encoding='utf-8')))
    tiles = list(site.tiles())
    if args.plan:
        print(json.dumps(tiles, indent=2))
        return
    if args.catalogo:
        args.cache.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            ['node', str(Path(__file__).with_name('cnig.mjs')), str(args.cache), '', json.dumps(tiles)],
            check=True,
        )
        return
    files = sources(site, args, tiles)
    cloud = crop(site, files)
    z, report = measure(site, cloud)
    report.update(source=CREDIT, files=[f.name for f in files.values()], tiles=tiles, spec=site.spec)
    folder = DATA / site.id
    folder.mkdir(parents=True, exist_ok=True)
    x, y, _, cl = cloud
    np.savetxt(
        folder / 'puntos.csv',
        np.column_stack((x, y, z, cl)),
        delimiter=',',
        fmt=('%.3f', '%.3f', '%.3f', '%d'),
        header='x,y,z,clase',
        comments='',
    )
    from perfil import plot

    plot(folder / 'perfil.png', site, x, y, z, cl, report)
    (folder / 'medidas.json').write_text(
        json.dumps(report, indent=2, ensure_ascii=False) + '\n', encoding='utf-8'
    )
    print(json.dumps(report, ensure_ascii=False, indent=2))
    print(folder)


if __name__ == '__main__':
    try:
        main()
    except (
        ValueError,
        KeyError,
        TypeError,
        OSError,
        laspy.errors.LaspyException,
        subprocess.CalledProcessError,
    ) as error:
        raise SystemExit(f'LiDAR: {error}') from None
