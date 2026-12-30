"""Compara dos imágenes locales, o dos carpetas, en un HTML autónomo sin cambiar la relación de aspecto."""

import argparse
import base64
import hashlib
import html
import io
import json
from pathlib import Path
from string import Template
from uuid import uuid4

from PIL import Image


def check_camera(first, second):
    for k, tolerance in [
        ('lat', 1e-8),
        ('lon', 1e-8),
        ('heading', 0.001),
        ('pitch', 0.001),
        ('fov', 0.001),
        ('heightAboveGround', 0.001),
    ]:
        delta = first[k] - second[k]
        if k == 'heading':
            delta = (delta + 180) % 360 - 180
        if not abs(delta) <= tolerance:
            raise ValueError(f'Cambia la cámara en {k}')
    if first.get('fovAxis', 'vertical') != second.get('fovAxis', 'vertical'):
        raise ValueError('Cambia el eje óptico')


def compare(paths, out, cameras=None):
    if cameras:
        poses = [json.loads(path.read_text()) for path in cameras]
        check_camera(*poses)
    urls = []
    report = []
    for i, path in enumerate(paths):
        with Image.open(path) as image:
            if image.format not in ('JPEG', 'WEBP', 'PNG') or image.getexif().get(274, 1) != 1:
                raise ValueError('Usa PNG, WebP o JPEG con orientación normalizada')
            w, h = image.size
            if cameras:
                view = poses[i]['viewport']
                if (w, h) != (view['width'], view['height']):
                    raise ValueError('La ficha no coincide con su imagen')
            if i and w * report[0]['height'] != h * report[0]['width']:
                raise ValueError('Los encuadres tienen proporciones distintas')
            mime = Image.MIME[image.format]
            image.load()
        raw = path.read_bytes()
        urls.append('data:' + mime + ';base64,' + base64.b64encode(raw).decode())
        report.append(
            {'name': path.name, 'sha256': hashlib.sha256(raw).hexdigest(), 'width': w, 'height': h}
        )
    status = 'Fichas compatibles' if cameras else 'Sin verificar la cámara'
    template = Template(Path(__file__).with_name('comparar.html').read_text())
    content = template.substitute(
        imageA=urls[0],
        imageB=urls[1],
        labelA=html.escape(paths[0].name),
        labelB=html.escape(paths[1].name),
        status=status,
    )
    out.mkdir(parents=True, exist_ok=True)
    dest = out / (uuid4().hex[:12] + '.html')
    dest.write_text(content, encoding='utf-8')
    dest.with_suffix('.json').write_text(
        json.dumps({'images': report, 'camera': status}, indent=2) + '\n'
    )
    return dest


SUFFIXES = ('.png', '.webp', '.jpg', '.jpeg')


def pictures(folder):
    found = {}
    for path in sorted(folder.iterdir()):
        if path.suffix.lower() not in SUFFIXES:
            continue
        if path.stem in found:
            raise ValueError(f'{folder}: hay dos imágenes llamadas {path.stem}')
        found[path.stem] = path
    return found


def embed(path, width=1600):
    """Copia reducida para la página. Devuelve también el tamaño original."""
    with Image.open(path) as image:
        if image.getexif().get(274, 1) != 1:
            raise ValueError(f'{path}: normaliza la orientación')
        size = image.size
        image = image.convert('RGB')
        image.thumbnail((width, width))
        data = io.BytesIO()
        image.save(data, 'WEBP', quality=85)
    return 'data:image/webp;base64,' + base64.b64encode(data.getvalue()).decode(), size


def compare_folders(before, after, out, photos=None):
    """Una cortina por cada nombre que esté en las dos carpetas y, debajo, su fotografía."""
    a, b = pictures(before), pictures(after)
    real = pictures(photos) if photos else {}
    names = sorted(a.keys() & b.keys())
    if not names:
        raise ValueError('Ninguna vista se llama igual en las dos carpetas')
    blocks = []
    for name in names:
        (first, size), (second, other) = embed(a[name]), embed(b[name])
        if size[0] * other[1] != other[0] * size[1]:
            raise ValueError(f'{name}: los encuadres tienen proporciones distintas')
        title = html.escape(name)
        blocks.append(
            f'<h2>{title}</h2><figure><img src="{second}" alt="{title}, después">'
            f'<img class="a" src="{first}" alt="{title}, antes"><i></i></figure>'
            f'<input type="range" value="50" aria-label="{title}, de después a antes">'
        )
        if name in real:
            photo, _ = embed(real[name])
            blocks.append(
                f'<p>Fotografía</p><img class="photo" src="{photo}" alt="{title}, fotografía">'
            )
    alone = sorted(a.keys() ^ b.keys())
    if alone:
        blocks.append('<p>Solo en una carpeta: ' + html.escape(', '.join(alone)) + '</p>')
    template = Template(Path(__file__).with_name('comparar-lote.html').read_text(encoding='utf-8'))
    out.mkdir(parents=True, exist_ok=True)
    dest = out / (uuid4().hex[:12] + '.html')
    dest.write_text(
        template.substitute(
            before=html.escape(before.name), after=html.escape(after.name), views='\n'.join(blocks)
        ),
        encoding='utf-8',
    )
    return dest


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('images', type=Path, nargs=2, metavar='imagen_o_carpeta')
    parser.add_argument('--camaras', type=Path, nargs=2)
    parser.add_argument('--fotos', type=Path, help='Carpeta de fotografías con el nombre de cada vista')
    args = parser.parse_args()
    target = Path('data/comparaciones')
    if all(path.is_dir() for path in args.images):
        if args.camaras:
            parser.error('--camaras compara dos imágenes, no dos carpetas')
        print(compare_folders(*args.images, target, args.fotos))
    elif args.fotos:
        parser.error('--fotos acompaña a dos carpetas')
    else:
        print(compare(args.images, target, args.camaras))
