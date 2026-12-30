"""Entradas sintéticas. La suite no contacta a los proveedores."""

import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image
from shapely import LineString, Point, box

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools/zones'))
import mds
from alturas import measure_parts
from comparar import check_camera, compare, compare_folders
from dossier import Site, commons, frontages, parts, urls
from PIL.TiffImagePlugin import ImageFileDirectory_v2


class ZonesTest(unittest.TestCase):
    def test_catastro_hole(self):
        xml = b"""<FeatureCollection><BuildingPart><localId>A_part1</localId>
        <Surface srsName="urn:ogc:def:crs:EPSG::25830"><PolygonPatch>
        <exterior><posList>0 0 10 0 10 10 0 10 0 0</posList></exterior>
        <interior><posList>4 4 6 4 6 6 4 6 4 4</posList></interior>
        </PolygonPatch></Surface></BuildingPart></FeatureCollection>"""
        polygon = parts(xml, 25830)['A_part1']
        self.assertEqual(polygon.area, 96)
        with self.assertRaisesRegex(ValueError, 'CRS'):
            parts(xml, 25831)
        site = Site(
            {
                'id': 'test',
                'lat': 39,
                'lon': -2,
                'epsg': 25830,
                'yaw': 0,
                'projection': 'local',
                'parts': {
                    'a': {
                        'outer': list(polygon.exterior.coords),
                        'holes': [list(polygon.interiors[0].coords)],
                    }
                },
            }
        )
        self.assertFalse(site.parts['a'].contains(Point(5, 5)))

    def test_bad_wfs(self):
        with self.assertRaisesRegex(ValueError, 'parámetro'):
            parts(
                '<ExceptionReport><ExceptionText>parámetro inválido</ExceptionText></ExceptionReport>',
                25830,
            )

    def test_frontage_side_and_candidates(self):
        axis = LineString([(0, 0), (0, 40)])
        rows = frontages(
            {'a': box(6, 5, 21, 15), 'b': box(-20, 25, -5, 35)},
            axis,
            [('uno', Point(5, 7)), ('dos', Point(19, 15))],
        )
        self.assertEqual([r['side'] for r in rows], ['izquierda', 'derecha'])
        self.assertEqual(rows[0]['meters'], 10)
        self.assertEqual(rows[0]['candidates'], [{'name': 'uno', 'distance': 1}])

    def test_two_roof_heights_and_no_ground(self):
        cloud = np.array(
            [
                [x, y, z, cls]
                for x, y, z, cls in ((3, 2, 15, 6), (15, 2, 21, 6), (1, -3, 10, 2), (16, -3, 12, 2))
                for _ in range(25)
            ]
        ).T
        result = measure_parts(
            {'a': box(0, 0, 6, 6), 'b': box(12, 0, 18, 6), 'c': box(40, 40, 44, 44)}, cloud
        )
        self.assertEqual(result['a']['roof']['p50'], 5)
        self.assertEqual(result['b']['roof']['p50'], 9)
        self.assertNotIn('p50', result['c']['roof'])
        self.assertIn('review', result['c'])

    def test_radius_and_licence(self):
        with self.assertRaises(ValueError):
            urls({'lon': -1.855, 'lat': 39, 'epsg': 25830, 'radius': 2000})
        info = {
            'thumburl': 'https://upload.wikimedia.org/p.jpg',
            'descriptionurl': 'URL',
            'extmetadata': {'Artist': {'value': 'autor'}, 'LicenseShortName': {'value': 'CC BY 4.0'}},
        }
        data = {'query': {'pages': {'1': {'title': 'Calle', 'pageid': 1, 'imageinfo': [info]}}}}
        self.assertEqual(len(list(commons(data))), 1)
        info['extmetadata']['LicenseShortName']['value'] = 'CC BY-NC 4.0'
        self.assertFalse(list(commons(data)))

    def test_comparison(self):
        pose = {'lat': 39, 'lon': -2, 'heading': 0, 'pitch': 0, 'fov': 55, 'heightAboveGround': 1.7}
        check_camera(pose, {**pose, 'heading': 360})
        with self.assertRaisesRegex(ValueError, 'fov'):
            check_camera(pose, {**pose, 'fov': 53})
        with tempfile.TemporaryDirectory() as d:
            folder = Path(d)
            a, b = folder / 'a.png', folder / 'b.png'
            Image.new('RGB', (16, 9), 'red').save(a)
            Image.new('RGB', (32, 18), 'blue').save(b)
            result = compare([a, b], folder)
            self.assertEqual(result.read_text().count('data:image/png;base64,'), 2)
            self.assertEqual(
                json.loads(result.with_suffix('.json').read_text())['images'][1]['width'], 32
            )
            Image.new('RGB', (16, 10)).save(b)
            with self.assertRaisesRegex(ValueError, 'proporciones'):
                compare([a, b], folder)

    def test_surface_model_without_laz(self):
        cells = np.array(
            [[x, y, h] for x, y, h in ((x + 0.5, y + 0.5, 12) for x in range(20) for y in range(20))]
        ).T
        cells[2][(cells[0] > 10) & (cells[1] > 10)] = 20
        cells[2][cells[1] < 4] = 0
        rows = mds.measure_parts(
            {
                'llana': box(0, 5, 9, 19),
                'dos': box(0, 11, 20, 20),
                'patio': box(0, 0, 9, 9),
                'corta': box(0, 5, 3, 8),
            },
            cells,
        )
        self.assertEqual(rows['llana']['roof']['p50'], 12)
        self.assertNotIn('review', rows['llana'])
        self.assertEqual(rows['dos']['review'], 'varias alturas')
        self.assertIn('sin cubierta', rows['patio']['review'])
        self.assertIn('pequeña', rows['corta']['review'])
        self.assertNotIn('p50', rows['corta']['roof'])

    def test_surface_model_grid_is_centred_and_north_up(self):
        square = [[-9, -9], [9, -9], [9, 9], [-9, 9]]
        spec = {'id': 'a', 'lat': 38.99, 'lon': -1.85, 'epsg': 25830, 'yaw': 0, 'projection': 'local'}
        site = Site({**spec, 'parts': {'a': square}})
        e, n = site.e, site.n
        tags = ImageFileDirectory_v2()
        for tag, value in ((33550, (2.5, 2.5, 0.0)), (33922, (0.0, 0.0, 0.0, e - 5, n + 5, 0.0))):
            tags.tagtype[tag] = 12
            tags[tag] = value
        heights = np.zeros((4, 4), dtype='f4')
        heights[0, 3], heights[3, 0] = 9, -3e38
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / 'mds.tif'
            Image.fromarray(heights).save(path, tiffinfo=tags)
            x, y, h = mds.grid(path, site)
            turned = Site({**spec, 'yaw': np.pi / 2, 'parts': {'a': square}})
            u, v, _ = mds.grid(path, turned)
        # La esquina noreste, a 3,75 m del centro, salvo la escala de la proyección.
        self.assertEqual(h.max(), 9)
        self.assertEqual(h.min(), 0)
        self.assertAlmostEqual(x[h == 9][0], 3.75, delta=0.15)
        self.assertAlmostEqual(y[h == 9][0], 3.75, delta=0.15)
        np.testing.assert_allclose((u, v), (y, -x), atol=1e-6)

    def test_folder_comparison(self):
        with tempfile.TemporaryDirectory() as d:
            before, after, photos = (Path(d) / k for k in ('antes', 'despues', 'fotos'))
            for folder in (before, after, photos):
                folder.mkdir()
            Image.new('RGB', (16, 9), 'red').save(before / 'plaza.png')
            Image.new('RGB', (32, 18), 'blue').save(after / 'plaza.webp')
            Image.new('RGB', (10, 10)).save(photos / 'plaza.jpg')
            Image.new('RGB', (16, 9)).save(after / 'nueva.png')
            page = compare_folders(before, after, Path(d) / 'out', photos).read_text(encoding='utf-8')
            self.assertEqual(page.count('data:image/webp;base64,'), 3)
            self.assertIn('Solo en una carpeta: nueva', page)
            Image.new('RGB', (16, 10)).save(before / 'plaza.png')
            with self.assertRaisesRegex(ValueError, 'plaza: los encuadres'):
                compare_folders(before, after, Path(d) / 'out')
            (before / 'plaza.png').unlink()
            with self.assertRaisesRegex(ValueError, 'Ninguna vista'):
                compare_folders(before, after, Path(d) / 'out')
