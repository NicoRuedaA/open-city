"""Dibuja desde arriba un trozo del territorio ya escrito, para revisarlo sin abrir el juego.

    python -I mira.py CARPETA/territorio x0 z0 lado salida.png
"""
import struct
import sys
from pathlib import Path

import numpy as np
import zstandard
from PIL import Image, ImageDraw

COLOR = [(84, 84, 88), (186, 182, 174), (172, 160, 140), (150, 148, 144), (206, 198, 180), (120, 160, 84), (170, 168, 166), (190, 172, 134), (176, 146, 96), (160, 176, 104),
         (134, 142, 84), (84, 116, 62), (232, 214, 164), (150, 146, 138), (120, 122, 126), (110, 100, 92), (250, 250, 250), (240, 200, 60), (90, 180, 210), (80, 130, 180), (214, 190, 130), (226, 216, 194)]
CASA = [(196, 110, 80), (206, 146, 104), (176, 156, 170), (146, 156, 178), (206, 176, 128)]  # por estilo


class B:
    def __init__(self, b):
        self.b, self.i = b, 0

    def __call__(self, f):
        v = struct.unpack_from("<" + f, self.b, self.i)
        self.i += struct.calcsize("<" + f)
        return v if len(v) > 1 else v[0]

    def lista(self, tipo, n):
        a = np.frombuffer(self.b, tipo, n, self.i)
        self.i += a.nbytes
        return a


def lee(raiz, x, z):
    f = raiz / f"r_{x // 8}_{z // 8}.pal"
    if not f.exists():
        return None
    d = f.read_bytes()
    for k in range(struct.unpack_from("<H", d, 4)[0]):
        a, b, sitio, largo = struct.unpack_from("<hhII", d, 6 + 12 * k)
        if (a, b) == (x, z):
            return tesela(zstandard.decompress(d[sitio : sitio + largo]))
    return None


def tesela(crudo):
    b = B(crudo)
    b("B")
    n, mar = b("BB")
    t = {"suelo": [], "casas": [], "mar": mar}
    for _ in range(n):
        c, nv, ni = b("BII")
        v = b.lista("<u2", 2 * nv).reshape(2, -1).T / 200
        t["suelo"].append((c, v, b.lista("<u2" if nv < 65536 else "<u4", ni).reshape(-1, 3)))
    t["cantos"] = b.lista("<u2", 4 * b("I")).reshape(-1, 4) / 200
    for _ in range(b("H")):
        ref = bytes(b.lista("u1", b("B"))).decode()
        uso, ano, est, tono, fl, mx, mz, base, nv = b("BHBBBhhfB")
        vol = []
        for _ in range(nv):
            pl, k = b("BB")
            vol.append((pl, b.lista("<i4", 2 * k).reshape(-1, 2) / 100, b.lista("u1", k)))
        t["casas"].append((ref, uso, ano, est, tono, fl, base, vol))
    t["arboles"] = [b("HHBBB") for _ in range(b("H"))]
    t["cosas"] = [b("BHHBB") for _ in range(b("H"))]
    t["muros"] = [b("BBHHHH") for _ in range(b("H"))]
    t["paseos"] = [b.lista("<i4", 2 * b("H")).reshape(-1, 2) / 100 for _ in range(b("H"))]
    t["muelles"] = b.lista("<u2", 4 * b("H")).reshape(-1, 4) / 200
    assert b.i == len(crudo), "sobran bytes"
    return t


def main():
    raiz, x0, z0, lado = Path(sys.argv[1]), float(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4])
    n, e = 1400, 1400 / lado
    im = Image.new("RGB", (n, n), (255, 0, 255))
    d = ImageDraw.Draw(im)
    for paso in range(2):
        for i in range(int(x0 // 256), int((x0 + lado) // 256) + 1):
            for j in range(int(z0 // 256), int((z0 + lado) // 256) + 1):
                t = lee(raiz, i, j)
                if t is None:
                    continue
                o = np.array([i * 256 - x0, j * 256 - z0])
                p = lambda v: [tuple(q) for q in (np.atleast_2d(v) + o) * e]
                if paso == 0:
                    if t["mar"]:
                        d.rectangle(p([[0, 0], [256, 256]]), fill=COLOR[19])
                    for c, v, tri in t["suelo"]:
                        for q in tri:
                            d.polygon(p(v[q]), fill=COLOR[c])
                    continue
                for c in t["casas"]:
                    for pl, v, da in c[7]:
                        s = 0.75 + min(pl, 8) * 0.04
                        d.polygon(p(v), fill=tuple(int(q * s) for q in CASA[c[3]]))
                        q = p(v)
                        for k in range(len(q)):
                            d.line([q[k], q[(k + 1) % len(q)]], fill=[(150, 90, 70), (90, 50, 40), (200, 0, 0)][da[k]])
                for a in t["arboles"]:
                    x, z = p([a[0] / 200, a[1] / 200])[0]
                    r = max(1.2, a[2] / 10 * 0.28 * e)
                    d.ellipse([x - r, z - r, x + r, z + r], outline=[(40, 120, 40), (20, 80, 40), (160, 160, 0), (0, 100, 0), (110, 120, 60), (60, 90, 30), (0, 60, 30)][a[3]])
                for m in t["muros"]:
                    d.line(p([[m[2] / 200, m[3] / 200], [m[4] / 200, m[5] / 200]]), fill=[(250, 240, 220), (110, 100, 80), (60, 60, 200), (150, 120, 80), (220, 180, 110)][m[0]], width=2)
                for c in t["cosas"]:
                    x, z = p([c[1] / 200, c[2] / 200])[0]
                    a = c[3] / 256 * 2 * np.pi
                    if c[0] in (3, 4, 8):
                        l, w = {3: (0.7, 0.55), 4: (2.1, 0.9), 8: (1.0, 0.35)}[c[0]]
                        u, v = np.array([np.cos(a), np.sin(a)]) * l * e, np.array([-np.sin(a), np.cos(a)]) * w * e
                        q = np.array([x, z])
                        d.polygon([tuple(q + u + v), tuple(q + u - v), tuple(q - u - v), tuple(q - u + v)], fill=[(200, 60, 50), (240, 240, 240), (60, 80, 140), (40, 40, 44)][c[4] % 4])
                    else:
                        d.ellipse([x - 2, z - 2, x + 2, z + 2], fill=(255, 160, 0) if c[0] == 0 else (0, 80, 255))
                for w in t["paseos"]:
                    d.line(p(np.r_[w, w[:1]]), fill=(0, 140, 255))
    im.save(sys.argv[5])


if __name__ == "__main__":
    main()
