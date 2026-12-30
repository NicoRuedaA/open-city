"""Pruebas sin acceso a red ni al archivo privado."""

import io
import json
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import laspy
import numpy as np
from pyproj import CRS

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools/lidar'))
import medir
import recinto


class LidarTest(unittest.TestCase):
    def setUp(self):
        self.site = medir.Site(
            {
                'id': 'prueba',
                'epsg': 25830,
                'lon': -1.8683381248,
                'lat': 38.9969643658,
                'projection': 'utm',
                'yaw': 0,
                'parts': {'torre': [[-5, -3], [5, -3], [5, 3], [-5, 3]]},
            }
        )
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.cache = Path(folder.name)

    def test_ply_guarda_coordenadas_locales_color_y_clase(self):
        path = self.cache / 'nube.ply'
        recinto.write_ply(path, np.array([[1], [-2], [690.5], [6]]), 677.5)
        header, data = path.read_bytes().split(b'end_header\n', 1)
        self.assertIn(b'element vertex 1', header)
        self.assertIn(medir.CREDIT.encode(), header)
        self.assertEqual(struct.unpack('<fffBBBB', data), (1, -2, 13, 255, 143, 67, 6))

    def tile(self, key, epsg=25830):
        header = laspy.LasHeader(point_format=0, version='1.2')
        header.add_crs(CRS.from_epsg(epsg))
        cloud = laspy.LasData(header)
        cloud.x = self.site.e + np.full(32, -3 if key.startswith('597') else 3)
        cloud.y = self.site.n + np.repeat([0, 5], 16)
        cloud.z = np.repeat([692, 680], 16)
        cloud.classification = np.repeat([6, 2], 16)
        file = self.cache / f'PNOA_2025_X_{key}_H30_NPC01.LAZ'
        cloud.write(file)
        return file

    def test_merge_and_ground(self):
        keys = [t['key'] for t in self.site.tiles()]
        self.assertEqual(keys, ['597-4318', '598-4318'])
        cloud = medir.crop(self.site, {key: self.tile(key) for key in keys})
        # Dos puntos ajenos a la cubierta, uno de vegetación y otro junto al borde.
        cloud = np.column_stack((cloud, [0, 0, 700, 5], [4.9, 0, 730, 6]))
        _, report = medir.measure(self.site, cloud)
        self.assertEqual(report['ground']['p50'], 680)
        self.assertEqual(report['parts']['torre']['n'], 32)
        self.assertEqual(report['parts']['torre']['max'], 12)

    def test_weak_evidence(self):
        with self.assertRaisesRegex(ValueError, 'suelo'):
            medir.measure(self.site, np.zeros((4, 10)))
        self.assertEqual(medir.stats(np.ones(19)), {'n': 19})

    def test_rotation_and_projection(self):
        site = medir.Site(dict(self.site.spec, yaw=np.pi / 2, projection='local'))
        e, n = site.utm.transform(site.lon, site.lat + 10 / 111319.49)
        np.testing.assert_allclose(site.local(e, n), [10, 0], atol=1e-5)

    def test_invalid_crs_and_missing_tile(self):
        with self.assertRaisesRegex(ValueError, 'CRS'):
            medir.crop(self.site, {'597-4318': self.tile('597-4318', 25831)})
        args = SimpleNamespace(cache=self.cache, indice=None, muestra=False, cnig=False)
        with self.assertRaisesRegex(ValueError, '598-4318'):
            medir.sources(self.site, args, list(self.site.tiles()))

    @patch('medir.urlopen')
    def test_download_and_cache(self, fetch):
        key = '597-4318'
        path = self.tile(key)
        response = io.BytesIO(path.read_bytes())
        response.headers = {}
        fetch.return_value = response
        path.unlink()
        index = self.cache / 'index.json'
        index.write_text(json.dumps({key: 'https://example.org/tile.laz'}))
        args = SimpleNamespace(cache=self.cache, indice=index, muestra=False, cnig=False)
        for _ in range(2):
            files = medir.sources(self.site, args, [{'key': key}])
            self.assertTrue(files[key].is_file())
        fetch.assert_called_once()

    @patch('medir.urlopen', return_value=io.BytesIO(b'<html>'))
    def test_html_is_not_cached(self, _):
        with self.assertRaisesRegex(ValueError, 'LAS/LAZ'):
            medir.download('https://example.org/a', self.cache / 'a.laz', self.site, '597-4318')
        self.assertFalse(list(self.cache.iterdir()))


if __name__ == '__main__':
    unittest.main()
