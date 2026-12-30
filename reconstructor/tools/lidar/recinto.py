"""Exporta el Recinto Ferial en el sistema local de la Puerta de Hierros, Z arriba."""

import argparse
import json
from pathlib import Path

import numpy as np
from medir import CREDIT, DATA, DEMO, Site, crop, measure, sources


def write_ply(path, cloud, zero):
    x, y, h, cl = cloud
    vertices = np.empty(len(h), dtype=[('xyz', '<f4', 3), ('rgb', 'u1', 3), ('class', 'u1')])
    vertices['xyz'] = np.stack((x, y, h - zero), axis=1)
    vertices['class'] = cl
    # El color representa la cota sobre el suelo de la puerta, no la clase del retorno.
    heights = [-2, 0, 3, 6, 9, 13, 18, 24]
    colors = np.array(
        [
            [19, 42, 69],
            [42, 93, 134],
            [44, 197, 197],
            [120, 241, 202],
            [255, 227, 130],
            [255, 143, 67],
            [255, 82, 65],
            [255, 220, 207],
        ]
    )
    for i, channel in enumerate(colors.T):
        vertices['rgb'][:, i] = np.interp(h - zero, heights, channel).round()
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('wb') as out:
        out.write(
            f"""ply
format binary_little_endian 1.0
comment {CREDIT}
comment Puerta de Hierros, Albacete. Blender local XYZ (m). Z0 = {zero:.3f} m.
element vertex {len(h)}
property float x
property float y
property float z
property uchar red
property uchar green
property uchar blue
property uchar classification
end_header
""".encode('ascii')
        )
        vertices.tofile(out)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cache', type=Path, default=DATA / 'laz')
    parser.add_argument('--plan', action='store_true')
    parser.add_argument('--out', type=Path, default=DATA / 'feria.ply')
    args = parser.parse_args()
    args.muestra = args.cnig = False
    args.indice = None
    site = Site(json.loads(DEMO.read_text()))
    # La pared central de la puerta es el origen. El paseo va hacia +Y.
    site.set_bounds((-105, -35, 105, 285))
    tiles = list(site.tiles())
    if args.plan:
        print(json.dumps(tiles, indent=2))
    else:
        cloud = crop(site, sources(site, args, tiles))
        _, report = measure(site, cloud)
        zero = report['ground']['p50']
        write_ply(args.out, cloud, zero)
        print(args.out, len(cloud[0]), 'puntos. Cota de referencia', zero, 'm')
