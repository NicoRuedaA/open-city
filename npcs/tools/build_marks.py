"""Numbers, crests and tattoos.

    uv run --with numpy --with scipy --with pillow python tools/build_marks.py [sheet.png]

Everything here is drawn by this program: no font, badge or tattoo of anybody
is used. Writes crates/face-render/data/marks.png: squares below each other, in
the order of DRAWINGS, with the distance to the outline in the first channel
(0.5 on it, more inside) and soft shading in the second. With a name, also
writes a sheet to look at.
"""

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt, gaussian_filter

OUTPUT = Path(__file__).resolve().parents[1] / "crates/face-render/data/marks.png"
SIDE = 256
FINER = 4
# Distance at which the first channel ends, as a share of the side. Must match
# `MARK_REACH` in mesh.frag.
REACH = 1 / 16


class Pen:
    """Draws in a square from -1 to 1, with y up."""

    def __init__(self):
        size = SIDE * FINER
        self.ink = Image.new("L", (size, size), 0)
        self.soft = Image.new("L", (size, size), 0)

    def place(self, points):
        half = SIDE * FINER / 2
        return [((x + 1) * half, (1 - y) * half) for x, y in points]

    def fill(self, points, value=1):
        ImageDraw.Draw(self.ink).polygon(self.place(points), fill=int(255 * value))

    def shade(self, points, value=0.5):
        ImageDraw.Draw(self.soft).polygon(self.place(points), fill=int(255 * value))

    def disc(self, x, y, radius, value=1):
        self.fill(circle(x, y, radius), value)

    def ring(self, x, y, radius, width):
        self.line(circle(x, y, radius), width, closed=True)

    def line(self, points, width, closed=False, value=1, end=None, blunt=False):
        """A line along `points`; from `width` to `end`, or widths by place."""
        points = [tuple(p) for p in points]
        if closed:
            points.append(points[0])
        count = len(points)
        if callable(width):
            wide = [width(k / (count - 1)) for k in range(count)]
        else:
            last = width if end is None else end
            wide = [width + (last - width) * k / max(count - 1, 1) for k in range(count)]
        for k in range(count - 1):
            (ax, ay), (bx, by) = points[k], points[k + 1]
            long = math.hypot(bx - ax, by - ay)
            if long < 1e-9:
                continue
            nx, ny = -(by - ay) / long / 2, (bx - ax) / long / 2
            a, b = wide[k], wide[k + 1]
            self.fill([(ax + nx * a, ay + ny * a), (bx + nx * b, by + ny * b), (bx - nx * b, by - ny * b), (ax - nx * a, ay - ny * a)], value)
        for k, (x, y) in enumerate(points):
            if not (blunt and k in (0, count - 1)):
                self.fill(circle(x, y, wide[k] / 2, 20), value)

    def outline(self, points, width):
        self.line(points, width, closed=True)

    def cut(self, keep):
        """Keep what is where `keep(x, y)` holds."""
        size = SIDE * FINER
        at = (np.arange(size) + 0.5) / size * 2 - 1
        x, y = np.meshgrid(at, -at)
        self.ink = Image.fromarray(np.where(keep(x, y), np.asarray(self.ink), 0).astype(np.uint8))

    def finish(self):
        ink = np.asarray(self.ink) > 127
        # Nothing to measure from in an empty or a full square.
        inside = distance_transform_edt(ink) if not ink.all() else np.full(ink.shape, 1e6)
        outside = distance_transform_edt(~ink) if ink.any() else np.full(ink.shape, 1e6)
        away = (inside - outside) / (SIDE * FINER)
        away = away.reshape(SIDE, FINER, SIDE, FINER).mean((1, 3))
        shape = np.clip(0.5 + away / REACH / 2, 0, 1)
        soft = gaussian_filter(np.asarray(self.soft) / 255.0, FINER * 2.2)
        soft = soft.reshape(SIDE, FINER, SIDE, FINER).mean((1, 3))
        return np.stack([shape, soft], -1)


def circle(x, y, radius, count=72):
    return [(x + radius * math.cos(k * math.tau / count), y + radius * math.sin(k * math.tau / count)) for k in range(count)]


def smooth(points, closed=False, steps=12):
    """A soft curve through points."""
    count = len(points)
    at = (lambda k: points[k % count]) if closed else (lambda k: points[min(max(k, 0), count - 1)])
    curve = []
    for k in range(count if closed else count - 1):
        a, b, c, d = (at(k + n) for n in (-1, 0, 1, 2))
        for step in range(steps):
            t = step / steps
            curve.append(tuple(0.5 * (2 * b[i] + (c[i] - a[i]) * t + (2 * a[i] - 5 * b[i] + 4 * c[i] - d[i]) * t * t + (3 * b[i] - a[i] - 3 * c[i] + d[i]) * t**3) for i in (0, 1)))
    if not closed:
        curve.append(points[-1])
    return curve


def rounded(points, radius, closed=False):
    """A line with its corners turned into arcs."""
    count, path = len(points), []
    for k, corner in enumerate(points):
        if not closed and k in (0, count - 1):
            path.append(corner)
            continue
        ends = []
        for other in (points[k - 1], points[(k + 1) % count]):
            way = (other[0] - corner[0], other[1] - corner[1])
            long = math.hypot(*way)
            share = min(radius, long / 2) / long
            ends.append((corner[0] + way[0] * share, corner[1] + way[1] * share))
        (ax, ay), (bx, by) = ends
        for step in range(13):
            t = step / 12
            # Close to an arc of a circle.
            weight = 0.7071
            p, q, r = (1 - t) ** 2, 2 * weight * t * (1 - t), t * t
            all_ = p + q + r
            path.append(((ax * p + corner[0] * q + bx * r) / all_, (ay * p + corner[1] * q + by * r) / all_))
    return path


def turned(points, angle, x=0.0, y=0.0, size=1.0):
    sin, cos = math.sin(angle), math.cos(angle)
    return [(x + size * (px * cos - py * sin), y + size * (px * sin + py * cos)) for px, py in points]


def mirrored(points):
    return [(-x, y) for x, y in points]


def star(points, outer, inner, x=0.0, y=0.0, angle=math.pi / 2):
    return [(x + (outer if k % 2 == 0 else inner) * math.cos(angle + k * math.pi / points), y + (outer if k % 2 == 0 else inner) * math.sin(angle + k * math.pi / points)) for k in range(points * 2)]


def leaf(x, y, angle, long, wide):
    """Outline of a leaf from its stalk."""
    half = [(t, wide / 2 * math.sin(math.pi * t**0.8) * (1 - 0.25 * t)) for t in np.linspace(0, 1, 17)]
    shape = [(t * long, w) for t, w in half] + [(t * long, -w) for t, w in reversed(half)]
    return turned(shape, angle, x, y)


# Numbers: strokes of 3.5 cm at a height of 28 cm.
TALL = 0.85
STROKE = 0.2125
RIGHT = 0.276
TOP = TALL - STROKE / 2


def digit(value):
    pen = Pen()
    h, t, r = RIGHT, TOP, 0.24

    def draw(points, closed=False, radius=r):
        pen.line(rounded(points, radius, closed), STROKE, closed=closed, blunt=not closed)

    if value == 0:
        draw([(-h, -t), (h, -t), (h, t), (-h, t)], True)
    elif value == 1:
        draw([(-0.30, 0.40), (0.06, 0.80), (0.06, 1.2)], radius=0.0001)
        draw([(0.06, 1.0), (0.06, -1.0)])
    elif value == 2:
        draw([(-h, 0.34), (-h, t), (h, t), (h, 0.10), (-h, -t + 0.06), (-h, -t)], radius=0.26)
        draw([(-h - STROKE / 2, -t), (h + STROKE / 2, -t)])
    elif value == 3:
        draw([(-h, 0.42), (-h, t), (h, t), (h, 0.04), (-0.12, 0.04)])
        draw([(-0.12, 0.04), (h, 0.04), (h, -t), (-h, -t), (-h, -0.42)])
    elif value == 4:
        draw([(0.02, 1.0), (-h - 0.03, -0.36), (h + 0.12, -0.36)], radius=0.02)
        draw([(0.15, 0.30), (0.15, -1.0)])
    elif value == 5:
        draw([(h + 0.08, t), (-h, t), (-h, 0.12), (h, 0.20), (h, -t), (-h, -t), (-h, -0.42)], radius=0.22)
        pen.fill([(-h - STROKE / 2, TALL), (h, TALL), (h, t - STROKE / 2), (-h + STROKE / 2, t - STROKE / 2), (-h + STROKE / 2, 0.3), (-h - STROKE / 2, 0.3)])
    elif value in (6, 9):
        way = 1 if value == 6 else -1
        draw([(way * x, way * y) for x, y in [(h, 0.42), (h, t), (-h, t), (-h, -t), (h, -t), (h, 0.10), (-h, 0.10)]])
    elif value == 7:
        draw([(-h - STROKE / 2, t), (h, t), (-0.10, -1.0)], radius=0.06)
    elif value == 8:
        draw([(-h + 0.02, 0.05), (h - 0.02, 0.05), (h - 0.02, t), (-h + 0.02, t)], True)
        draw([(-h, -t), (h, -t), (h, 0.05), (-h, 0.05)], True)
    pen.cut(lambda x, y: np.abs(y) <= TALL)
    return pen


def letter_c():
    pen = Pen()
    pen.line(rounded([(0.38, 0.40), (0.38, 0.70), (-0.38, 0.70), (-0.38, -0.70), (0.38, -0.70), (0.38, -0.40)], 0.30), 0.26, blunt=True)
    return pen


# Crests.
def outline(kind):
    pen = Pen()
    if kind == "shield":
        side = smooth([(0.72, 0.80), (0.72, 0.10), (0.60, -0.36), (0.32, -0.70), (0.0, -0.90)])
        pen.fill(side + mirrored(reversed(side)))
    elif kind == "round":
        pen.disc(0, 0, 0.84)
    elif kind == "pointed":
        side = smooth([(0.0, 0.90), (0.30, 0.76), (0.74, 0.78)]) + smooth([(0.74, 0.78), (0.70, 0.0), (0.44, -0.54), (0.0, -0.92)])
        pen.fill(side + mirrored(reversed(side)))
    elif kind == "square":
        pen.fill(rounded([(-0.76, -0.76), (0.76, -0.76), (0.76, 0.76), (-0.76, 0.76)], 0.26, True))
    elif kind == "oval":
        pen.fill([(x * 0.68, y * 0.90) for x, y in circle(0, 0, 1)])
    elif kind == "hexagon":
        pen.fill([(0.88 * math.cos(k * math.pi / 3 + math.pi / 6), 0.88 * math.sin(k * math.pi / 3 + math.pi / 6)) for k in range(6)])
    elif kind == "swallowtail":
        pen.fill([(-0.66, 0.84), (0.66, 0.84), (0.66, -0.88), (0.0, -0.50), (-0.66, -0.88)])
    elif kind == "diamond":
        pen.fill([(0, 0.92), (0.78, 0), (0, -0.92), (-0.78, 0)])
    return pen


def symbol(kind):
    pen = Pen()
    if kind == "star":
        pen.fill(star(5, 0.86, 0.36, y=-0.05))
    elif kind == "tower":
        pen.fill([(-0.42, -0.8), (0.42, -0.8), (0.36, 0.30), (-0.36, 0.30)])
        pen.fill([(-0.52, 0.30), (0.52, 0.30), (0.52, 0.80), (-0.52, 0.80)])
        for x in (-0.19, 0.19):
            pen.fill([(x - 0.085, 0.56), (x + 0.085, 0.56), (x + 0.085, 0.9), (x - 0.085, 0.9)], 0)
        pen.fill([(-0.14, -0.9), (0.14, -0.9), (0.14, -0.42)] + circle(0, -0.42, 0.14)[:37] + [(-0.14, -0.42)], 0)
        pen.fill([(-0.07, 0.0), (0.07, 0.0), (0.07, 0.2), (-0.07, 0.2)], 0)
    elif kind == "anchor":
        pen.line([(0, 0.46), (0, -0.74)], 0.17)
        pen.ring(0, 0.64, 0.17, 0.12)
        pen.line([(-0.36, 0.28), (0.36, 0.28)], 0.15)
        pen.line(smooth([(-0.66, -0.20), (-0.48, -0.60), (0, -0.78), (0.48, -0.60), (0.66, -0.20)]), 0.17)
        for way in (-1, 1):
            pen.fill([(way * 0.84, -0.22), (way * 0.44, -0.26), (way * 0.72, 0.10)])
    elif kind == "tree":
        pen.fill([(-0.10, -0.84), (0.10, -0.84), (0.08, 0.1), (-0.08, 0.1)])
        for x, y, r in [(0, 0.46, 0.38), (-0.36, 0.14, 0.32), (0.36, 0.14, 0.32), (0, 0.06, 0.34)]:
            pen.disc(x, y, r)
        pen.fill([(-0.42, -0.84), (0.42, -0.84), (0.10, -0.66), (-0.10, -0.66)])
    elif kind == "sun":
        pen.disc(0, 0, 0.40)
        for k in range(12):
            pen.fill(turned([(0.50, -0.10), (0.88, 0.0), (0.50, 0.10)], k * math.tau / 12))
    elif kind == "waves":
        for row in range(3):
            y = 0.46 - row * 0.46
            pen.line([(x, y + 0.13 * math.sin(x * math.pi * 2.2 + row)) for x in np.linspace(-0.84, 0.84, 80)], 0.17)
    elif kind == "mountain":
        pen.fill([(-0.90, -0.62), (0.90, -0.62), (0.44, 0.22), (0.24, -0.02), (-0.14, 0.72)])
        pen.line([(-0.36, 0.16), (-0.18, 0.30), (-0.06, 0.12), (0.08, 0.26)], 0.08, value=0)
    elif kind == "key":
        pen.ring(0, 0.48, 0.27, 0.17)
        pen.line([(0, 0.24), (0, -0.84)], 0.17, blunt=True)
        pen.line([(0, -0.74), (0.34, -0.74)], 0.16, blunt=True)
        pen.line([(0, -0.44), (0.27, -0.44)], 0.16, blunt=True)
    elif kind == "crown":
        pen.fill([(-0.72, -0.40), (0.72, -0.40), (0.84, 0.44), (0.42, 0.06), (0.0, 0.66), (-0.42, 0.06), (-0.84, 0.44)])
        pen.fill([(-0.72, -0.70), (0.72, -0.70), (0.72, -0.50), (-0.72, -0.50)])
        for x, y in [(-0.84, 0.50), (0, 0.72), (0.84, 0.50)]:
            pen.disc(x, y, 0.10)
    elif kind == "wheel":
        # Of a machine.
        pen.disc(0, 0, 0.68)
        for k in range(10):
            pen.fill(turned([(0.60, -0.15), (0.88, -0.10), (0.88, 0.10), (0.60, 0.15)], k * math.tau / 10))
        pen.disc(0, 0, 0.30, 0)
    elif kind == "leaf":
        pen.fill(leaf(0.0, -0.62, math.pi / 2, 1.5, 0.92))
        pen.line([(0, -0.88), (0, 0.62)], 0.08, value=0)
        for k in range(4):
            y = -0.36 + k * 0.26
            for way in (-1, 1):
                pen.line([(0, y), (way * 0.34, y + 0.24)], 0.055, value=0)
        pen.line([(0, -0.90), (0, -0.56)], 0.11)
    elif kind == "bird":
        body = smooth([(-0.92, 0.36), (-0.62, 0.44), (-0.44, 0.26), (-0.10, 0.30), (0.34, 0.86), (0.30, 0.30), (0.52, 0.04), (0.92, -0.26), (0.50, -0.20), (0.10, -0.40), (-0.34, -0.26), (-0.58, 0.06)], True)
        pen.fill(body)
        pen.fill([(0.40, -0.10), (0.95, -0.54), (0.30, -0.26)])
        pen.disc(-0.62, 0.32, 0.04, 0)
    elif kind == "fish":
        body = smooth([(-0.84, 0.0), (-0.40, 0.36), (0.14, 0.30), (0.52, 0.0), (0.14, -0.30), (-0.40, -0.36)], True)
        pen.fill(body)
        pen.fill([(0.36, 0.0), (0.90, 0.42), (0.74, 0.0), (0.90, -0.42)])
        pen.disc(-0.54, 0.10, 0.055, 0)
        pen.line(smooth([(-0.28, 0.32), (-0.18, 0.0), (-0.28, -0.32)]), 0.06, value=0)
    elif kind == "flame":
        pen.fill(smooth([(0.02, 0.92), (0.16, 0.48), (0.50, 0.10), (0.52, -0.42), (0.22, -0.80), (-0.22, -0.80), (-0.54, -0.42), (-0.44, 0.08), (-0.26, 0.26), (-0.20, 0.04), (-0.02, 0.36)], True))
        pen.fill(smooth([(0.04, 0.10), (0.24, -0.28), (0.16, -0.62), (-0.10, -0.66), (-0.24, -0.40), (-0.06, -0.18)], True), 0)
    elif kind == "bridge":
        pen.fill([(-0.90, 0.10), (0.90, 0.10), (0.90, 0.34), (-0.90, 0.34)])
        pen.fill([(-0.90, -0.62), (0.90, -0.62), (0.90, 0.12), (-0.90, 0.12)])
        for x, r in [(-0.52, 0.27), (0.52, 0.27), (0.0, 0.0)]:
            if r:
                pen.fill([(x - r, -0.7), (x + r, -0.7), (x + r, -0.32)] + circle(x, -0.32, r)[:37] + [(x - r, -0.32)], 0)
        pen.fill([(-0.17, -0.7), (0.17, -0.7), (0.17, -0.24)] + circle(0, -0.24, 0.17)[:37] + [(-0.17, -0.24)], 0)
        for x in np.linspace(-0.80, 0.80, 5):
            pen.fill([(x - 0.08, 0.30), (x + 0.08, 0.30), (x + 0.08, 0.56), (x - 0.08, 0.56)])
    elif kind == "arrow":
        pen.fill([(0, 0.92), (0.44, 0.24), (0.13, 0.32), (0.13, -0.50), (-0.13, -0.50), (-0.13, 0.32), (-0.44, 0.24)])
        for way in (-1, 1):
            pen.fill([(0, -0.40), (way * 0.34, -0.66), (way * 0.34, -0.92), (0, -0.66)])
    return pen


# Tattoos: lines of a needle, some solid parts and soft shading.
FINE, BOLD = 0.028, 0.05


def tattoo(kind):
    pen = Pen()
    if kind == "bands":
        # The first two go around the whole limb.
        for y, width in [(0.62, 0.05), (0.36, 0.26), (-0.36, 0.26), (-0.62, 0.05)]:
            pen.fill([(-1.1, y - width / 2), (1.1, y - width / 2), (1.1, y + width / 2), (-1.1, y + width / 2)])
        for k in range(8):
            x = -0.875 + k * 0.25
            pen.fill([(x, 0.14), (x + 0.085, 0.0), (x, -0.14), (x - 0.085, 0.0)])
    elif kind == "chevrons":
        for row, (width, y) in enumerate([(0.05, 0.72), (0.13, 0.46), (0.20, 0.10), (0.13, -0.26), (0.05, -0.52)]):
            line = [(-1.25 + 0.25 * k, y + (0.14 if k % 2 else -0.14)) for k in range(11)]
            for a, b in zip(line, line[1:]):
                pen.fill([(a[0], a[1] + width / 2), (b[0], b[1] + width / 2), (b[0], b[1] - width / 2), (a[0], a[1] - width / 2)])
        for k in range(4):
            pen.disc(-0.75 + 0.5 * k, -0.80, 0.045)
    elif kind == "triangles":
        def up(x, y, r, way=1):
            return [(x + r * math.cos(way * math.pi / 2 + k * math.tau / 3), y + r * math.sin(way * math.pi / 2 + k * math.tau / 3)) for k in range(3)]
        # Mountains of triangles that stand in front of each other.
        for x, y, r in [(0, 0.22, 0.66), (-0.34, -0.26, 0.50), (0.34, -0.26, 0.50), (0, -0.40, 0.42)]:
            pen.fill(up(x, y, r), 0)
            pen.outline(up(x, y, r), BOLD)
            pen.outline(up(x, y, r * 0.72), FINE)
        pen.fill(up(0, -0.40, 0.17))
        pen.fill(up(0, 0.34, 0.14))
        for way in (-1, 1):
            pen.shade(up(way * 0.40, -0.26, 0.30), 0.7)
        for k in range(5):
            pen.disc(-0.24 + 0.12 * k, -0.78, 0.026 - 0.006 * abs(k - 2))
    elif kind == "mandala":
        pen.disc(0, 0, 0.07)
        pen.ring(0, 0, 0.16, FINE)
        for k in range(8):
            angle = k * math.tau / 8
            petal = leaf(0.17 * math.cos(angle), 0.17 * math.sin(angle), angle, 0.34, 0.24)
            pen.outline(petal, FINE)
            pen.fill(leaf(0.22 * math.cos(angle), 0.22 * math.sin(angle), angle, 0.18, 0.09))
        pen.ring(0, 0, 0.54, BOLD)
        for k in range(16):
            angle = (k + 0.5) * math.tau / 16
            pen.outline(leaf(0.55 * math.cos(angle), 0.55 * math.sin(angle), angle, 0.27, 0.20), FINE)
            pen.shade(leaf(0.55 * math.cos(angle), 0.55 * math.sin(angle), angle, 0.20, 0.18), 0.6)
            pen.disc(0.68 * math.cos(angle), 0.68 * math.sin(angle), 0.024)
            other = k * math.tau / 16
            pen.disc(0.86 * math.cos(other), 0.86 * math.sin(other), 0.030)
    elif kind == "hexagons":
        spots = [(0, 0), (1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1), (2, -1), (-2, 1), (1, 1), (-1, -1)]
        for n, (q, r) in enumerate(spots):
            x, y = 0.27 * math.sqrt(3) * (q + r / 2), 0.27 * 1.5 * r
            shape = [(x + 0.245 * math.cos(math.pi / 6 + k * math.pi / 3), y + 0.245 * math.sin(math.pi / 6 + k * math.pi / 3)) for k in range(6)]
            pen.outline(shape, BOLD if n % 3 else FINE)
            if n % 4 == 1:
                pen.fill(turned(shape, 0, x * 0.35, y * 0.35, 0.65))
            elif n % 4 == 2:
                pen.shade(shape, 0.7)
            elif n % 4 == 3:
                pen.outline(turned(shape, 0, x * 0.5, y * 0.5, 0.5), FINE)
    elif kind == "compass":
        pen.ring(0, 0, 0.62, BOLD)
        pen.ring(0, 0, 0.54, FINE)
        for k in range(32):
            pen.line(turned([(0.55, 0), (0.61, 0)], k * math.tau / 32), 0.016)
        for turn, long in [(math.pi / 4, 0.50), (0, 0.92)]:
            for k in range(4):
                angle = turn + k * math.pi / 2
                tip, a, b = [turned(p, angle) for p in ([(long, 0)], [(0.13, 0.13)], [(0.13, -0.13)])]
                pen.fill([(0, 0), a[0], tip[0], b[0]], 0)
                pen.outline([(0, 0), a[0], tip[0]], FINE)
                pen.fill([(0, 0), b[0], tip[0]])
        pen.disc(0, 0, 0.055, 0)
        pen.ring(0, 0, 0.055, FINE)
    elif kind == "dots":
        for k in range(1, 260):
            r = 0.053 * math.sqrt(k)
            angle = k * 2.399963
            size = 0.030 * (1 - r / 1.05) + 0.007
            pen.disc(r * math.cos(angle), r * math.sin(angle), size)
    elif kind == "spiral":
        # The shell of a nautilus, with its chambers.
        def shell(turn, share=1.0):
            r = 0.80 * math.exp(-0.205 * turn) * share
            return (-0.06 + r * math.cos(turn - 0.5), 0.02 + r * math.sin(turn - 0.5))
        pen.line([shell(t) for t in np.linspace(0, 15, 260)], BOLD, end=0.02)
        inner = 0.80 * math.exp(-0.205 * math.tau) / 0.80
        for k in range(26):
            turn = 0.02 + k * 0.33
            wall = [shell(turn + 0.42 * math.sin(math.pi * t) * (1 - t) ** 0.6, 1 - (1 - inner) * t) for t in np.linspace(0, 1, 14)]
            pen.line(wall, FINE if k else BOLD, end=0.018)
        for k in range(1, 12):
            turn = 0.02 + k * 0.33
            pen.shade([shell(turn), shell(turn + 0.33), shell(turn + 0.33, 0.80), shell(turn, 0.80)], 0.8)
    elif kind == "rose":
        rose(pen, 0.0, 0.16, 0.56)
        for angle, long in [(-2.5, 0.62), (-0.64, 0.62), (-1.75, 0.56)]:
            at = (0.40 * math.cos(angle), 0.16 + 0.40 * math.sin(angle))
            shape = leaf(*at, angle, long, 0.30)
            pen.outline(shape, FINE)
            pen.line([at, (at[0] + 0.86 * long * math.cos(angle), at[1] + 0.86 * long * math.sin(angle))], 0.02)
            pen.shade(leaf(*at, angle, long, 0.16), 0.8)
    elif kind == "branch":
        stem = smooth([(-0.40, -0.88), (-0.16, -0.36), (0.06, 0.20), (0.36, 0.84)])
        pen.line(stem, 0.05, end=0.02)
        for k in range(9):
            x, y = stem[int((0.10 + 0.098 * k) * (len(stem) - 1))]
            way = 1 if k % 2 else -1
            angle = 1.15 + way * 0.85
            shape = leaf(x, y, angle, 0.44 - 0.018 * k, 0.17)
            pen.outline(shape, FINE)
            pen.shade(leaf(x, y, angle, 0.24, 0.15), 0.8)
            pen.line([(x, y), (x + 0.30 * math.cos(angle), y + 0.30 * math.sin(angle))], 0.016)
        pen.fill(leaf(*stem[-1], 1.15, 0.20, 0.09))
    elif kind == "fern":
        stem = smooth([(0.10, -0.92), (-0.06, -0.40), (0.0, 0.20), (0.22, 0.80)])
        pen.line(stem, 0.045, end=0.012)
        for k in range(15):
            t = 0.10 + 0.06 * k
            x, y = stem[int(t * (len(stem) - 1))]
            long = 0.62 * (1 - t) ** 0.75 * min(1.0, t * 3.5) + 0.05
            for way in (-1, 1):
                angle = 1.45 - 0.22 * t + way * 1.05
                steps = max(int(long / 0.055), 2)
                for step in range(steps):
                    s = (step + 0.6) / steps
                    px, py = x + long * s * math.cos(angle), y + long * s * math.sin(angle)
                    for side in (-1, 1):
                        pen.fill(leaf(px, py, angle + side * 0.95, 0.105 * (1.1 - 0.7 * s), 0.036))
                pen.line([(x, y), (x + long * math.cos(angle), y + long * math.sin(angle))], 0.014)
    elif kind == "lotus":
        for angle, long, wide in [(0.32, 0.80, 0.30), (0.72, 0.86, 0.34), (1.14, 0.94, 0.36)]:
            for shape in (leaf(0, -0.30, angle, long, wide), leaf(0, -0.30, math.pi - angle, long, wide)):
                pen.fill(shape, 0)
                pen.outline(shape, FINE)
        for way in (0.72, math.pi - 0.72, 1.14, math.pi - 1.14):
            pen.shade(leaf(0, -0.30, way, 0.46, 0.22), 0.8)
        middle = leaf(0, -0.34, math.pi / 2, 1.02, 0.42)
        pen.fill(middle, 0)
        pen.outline(middle, BOLD)
        pen.shade(leaf(0, -0.34, math.pi / 2, 0.58, 0.30), 0.9)
        pen.line(smooth([(-0.62, -0.42), (0, -0.56), (0.62, -0.42)]), FINE)
        for k in range(4):
            pen.disc(0, -0.66 - 0.085 * k, 0.030 - 0.005 * k)
    elif kind == "tree":
        def grow(x, y, angle, long, width, deep):
            tip = (x + long * math.cos(angle), y + long * math.sin(angle))
            pen.line([(x, y), tip], width, end=width * 0.7)
            if deep:
                for turn, share in [(-0.46, 0.76), (0.38, 0.80)] + ([(-0.02, 0.62)] if deep > 3 else []):
                    grow(*tip, angle + turn, long * share, width * 0.68, deep - 1)
            else:
                pen.disc(*tip, 0.026)
        grow(0, -0.38, math.pi / 2, 0.34, 0.10, 6)
        for turn in (-0.95, -0.45, 0.0, 0.45, 0.95):
            root = [(0, -0.36), (0.16 * turn, -0.52), (0.46 * turn, -0.70), (0.62 * turn, -0.86 + 0.12 * abs(turn))]
            pen.line(smooth(root), 0.06, end=0.012)
    elif kind == "laurel":
        for way in (-1, 1):
            stem = [(way * 0.66 * math.sin(a), -0.10 - 0.66 * math.cos(a)) for a in np.linspace(0.08, 2.55, 60)]
            pen.line(stem, 0.034, end=0.014)
            for k in range(10):
                n = 4 + k * 6
                (x, y), (nx, ny) = stem[n - 1], stem[min(n, 59)]
                angle = math.atan2(ny - y, nx - x)
                for side in (-1, 1):
                    shape = leaf(x, y, angle + side * 0.55, 0.25 - 0.006 * k, 0.095)
                    if side == way:
                        pen.fill(shape)
                    else:
                        pen.outline(shape, 0.022)
    elif kind == "swallow":
        wing = smooth([(-0.10, 0.12), (0.10, 0.52), (0.52, 0.80), (0.94, 0.86), (0.62, 0.60), (0.42, 0.30), (0.16, 0.04)])
        far = smooth([(-0.24, 0.10), (-0.42, 0.44), (-0.40, 0.90), (-0.20, 0.62), (0.02, 0.22)])
        body = smooth([(-0.66, 0.12), (-0.44, 0.22), (-0.16, 0.16), (0.22, -0.10), (0.44, -0.36), (0.10, -0.26), (-0.28, -0.12), (-0.52, -0.02)], True)
        pen.fill(far)
        pen.fill(wing)
        pen.fill(body)
        pen.fill([(-0.62, 0.15), (-0.62, 0.06), (-0.80, 0.08)])
        pen.fill(smooth([(0.26, -0.18), (0.62, -0.40), (0.96, -0.44), (0.60, -0.52), (0.30, -0.32)]))
        pen.fill(smooth([(0.24, -0.20), (0.50, -0.62), (0.62, -0.94), (0.38, -0.66), (0.16, -0.28)]))
        for k in range(5):
            pen.line([(0.10 + 0.09 * k, 0.14 + 0.09 * k), (0.34 + 0.11 * k, 0.52 + 0.055 * k)], 0.018, value=0)
        pen.line(smooth([(-0.52, 0.04), (-0.26, 0.0), (0.10, -0.16)]), 0.022, value=0)
        pen.disc(-0.53, 0.11, 0.020, 0)
    elif kind == "fish":
        spine = smooth([(-0.42, 0.72), (-0.02, 0.62), (0.26, 0.26), (0.10, -0.20), (-0.16, -0.50)])
        def wide(t):
            return 0.36 * math.sin(math.pi * min(t * 0.86 + 0.13, 1.0)) ** 0.8 + 0.02
        sides = ([], [])
        for k, (x, y) in enumerate(spine):
            a, b = spine[max(k - 1, 0)], spine[min(k + 1, len(spine) - 1)]
            long = math.hypot(b[0] - a[0], b[1] - a[1])
            nx, ny = -(b[1] - a[1]) / long, (b[0] - a[0]) / long
            half = wide(k / (len(spine) - 1)) / 2
            sides[0].append((x + nx * half, y + ny * half))
            sides[1].append((x - nx * half, y - ny * half))
        body = sides[0] + sides[1][::-1]
        for shape in ([(-0.16, -0.50), (-0.52, -0.62), (-0.70, -0.92), (-0.30, -0.80)], [(-0.12, -0.52), (0.02, -0.76), (-0.06, -0.98), (-0.30, -0.74)], [(0.30, 0.44), (0.66, 0.36), (0.72, 0.08), (0.34, 0.12)], [(-0.06, 0.40), (-0.36, 0.26), (-0.42, 0.0), (-0.04, 0.20)]):
            shape = smooth(shape, True)
            pen.outline(shape, FINE)
            pen.shade(shape, 0.7)
        pen.fill(body, 0)
        for k in range(8, len(spine) - 4, 5):
            for n in range(-2, 3):
                t = (n + (0.5 if k // 5 % 2 else 0.0)) / 2.6
                (ax, ay), (bx, by) = sides[0][k], sides[1][k]
                x, y = ax + (bx - ax) * (t + 1) / 2, ay + (by - ay) * (t + 1) / 2
                if abs(t) < 0.92:
                    pen.line(circle(x, y, 0.052)[k % 7 : k % 7 + 40], 0.018)
        pen.shade([p for p in sides[0]] + [((a[0] + b[0]) / 2, (a[1] + b[1]) / 2) for a, b in zip(*sides)][::-1], 0.6)
        pen.outline(body, BOLD)
        pen.disc(-0.31, 0.71, 0.026)
        pen.line(smooth([sides[0][9], spine[7], sides[1][9]]), FINE)
        pen.line(smooth([(-0.44, 0.72), (-0.60, 0.70), (-0.68, 0.78)]), 0.02)
        pen.line(smooth([(-0.44, 0.68), (-0.58, 0.60), (-0.70, 0.62)]), 0.02)
    elif kind == "snake":
        body = [(0.40 * math.sin(4.3 * math.pi * t + 0.5) * (0.55 + 0.45 * math.sin(math.pi * t)), 0.78 - 1.62 * t) for t in np.linspace(0, 1, 150)]
        girth = lambda t: 0.155 * (1 - t) ** 0.55 * (0.72 + 0.28 * min(t * 9, 1)) + 0.012
        pen.line(body, lambda t: girth(t) + 0.05)
        pen.line(body, girth, value=0)
        for k in range(8, 146, 4):
            (ax, ay), (bx, by) = body[k - 1], body[k + 1]
            long = math.hypot(bx - ax, by - ay)
            nx, ny = -(by - ay) / long, (bx - ax) / long
            half = girth(k / 149) * 0.5
            x, y = body[k]
            pen.fill([(x + nx * half, y + ny * half), (x + (bx - ax) * 1.1, y + (by - ay) * 1.1), (x - nx * half, y - ny * half), (x - (bx - ax) * 0.4, y - (by - ay) * 0.4)])
        hx, hy = body[0]
        head = turned(smooth([(0.24, 0.0), (0.14, 0.10), (-0.06, 0.115), (-0.12, 0.0), (-0.06, -0.115), (0.14, -0.10)], True), 1.9, hx, hy)
        pen.fill(head)
        for side in (-1, 1):
            pen.disc(*turned([(0.08, side * 0.05)], 1.9, hx, hy)[0], 0.020, 0)
        tongue = turned([(0.22, 0.0), (0.34, 0.0)], 1.9, hx, hy)
        pen.line(tongue, 0.02)
        for side in (-1, 1):
            pen.line([tongue[1], turned([(0.42, side * 0.05)], 1.9, hx, hy)[0]], 0.018)
    elif kind == "butterfly":
        upper = smooth([(0.05, 0.10), (0.24, 0.56), (0.66, 0.80), (0.92, 0.66), (0.82, 0.26), (0.46, 0.02)], True)
        lower = smooth([(0.06, 0.02), (0.44, -0.04), (0.68, -0.22), (0.62, -0.56), (0.40, -0.72), (0.24, -0.46)], True)
        for side in (lambda p: p, mirrored):
            for wing, core in ((upper, (0.50, 0.42)), (lower, (0.42, -0.32))):
                pen.fill(side(wing))
                for angle in np.linspace(0, math.tau, 6, endpoint=False):
                    cx, cy = core[0] + 0.19 * math.cos(angle + 0.4), core[1] + 0.17 * math.sin(angle + 0.4)
                    pen.fill(side([(cx + 0.085 * math.cos(a), cy + 0.075 * math.sin(a)) for a in np.linspace(0, math.tau, 24)]), 0)
                pen.shade(side(wing), 0.5)
        pen.line([(0, 0.24), (0, -0.44)], 0.09, end=0.03)
        pen.disc(0, 0.30, 0.06)
        for way in (-1, 1):
            pen.line(smooth([(0, 0.32), (way * 0.10, 0.60), (way * 0.24, 0.74)]), 0.022)
            pen.disc(way * 0.24, 0.74, 0.03)
    elif kind == "feather":
        shaft = smooth([(-0.34, -0.94), (-0.16, -0.40), (0.02, 0.20), (0.30, 0.90)])
        count = len(shaft) - 1
        for way in (-1, 1):
            for k in range(76):
                t = 0.20 + 0.78 * k / 75
                x, y = shaft[int(t * count)]
                if (way, k // 3) in ((-1, 7), (-1, 16), (1, 11), (1, 19)):
                    continue
                angle = 1.22 + way * (0.72 - 0.25 * t)
                long = 0.38 * math.sin(math.pi * min((t - 0.12) * 1.06, 1.0)) ** 0.6
                tip = (x + long * math.cos(angle), y + long * math.sin(angle))
                bend = (x + 0.55 * long * math.cos(angle - way * 0.16), y + 0.55 * long * math.sin(angle - way * 0.16))
                pen.line(smooth([(x, y), bend, tip], steps=5), 0.021, end=0.010)
        pen.line(shaft, 0.045, end=0.014)
    elif kind == "waves":
        for row in range(4):
            y = 0.54 - 0.44 * row
            for k in range(-1, 4):
                x = -0.75 + 0.5 * k + (0.25 if row % 2 else 0.0)
                pen.fill(circle(x, y - 0.06, 0.30), 0)
                for r in (0.29, 0.22, 0.15, 0.08):
                    pen.line([(x + r * math.cos(a), y - 0.06 + r * math.sin(a)) for a in np.linspace(0.0, math.pi, 24)], BOLD if r == 0.29 else FINE)
        pen.cut(lambda x, y: y > -0.86)
    elif kind == "sun":
        pen.ring(0, 0, 0.36, BOLD)
        pen.ring(0, 0, 0.28, FINE)
        pen.shade(circle(0, 0, 0.26), 0.45)
        for k in range(8):
            angle = k * math.tau / 8
            pen.fill(turned([(0.44, -0.11), (0.92, 0), (0.44, 0.11)], angle))
            ray = [(0.44 + 0.34 * t, 0.045 * math.sin(t * math.tau)) for t in np.linspace(0, 1, 20)]
            pen.line(turned(ray, angle + math.tau / 16), 0.045, end=0.012)
        pen.fill(star(8, 0.20, 0.09))
    elif kind == "moon":
        # Its phases, one over the other.
        pen.ring(0, 0, 0.36, BOLD)
        for x, y, r in [(-0.12, 0.10, 0.085), (0.12, -0.08, 0.06), (-0.06, -0.18, 0.045), (0.14, 0.16, 0.04)]:
            pen.ring(x, y, r, 0.02)
        pen.shade(circle(0.08, -0.05, 0.27), 0.6)
        for way in (-1, 1):
            y = way * 0.66
            pen.ring(0, y, 0.22, FINE)
            rim = [(way * 0.22 * math.sin(a), y + 0.22 * math.cos(a)) for a in np.linspace(0, math.pi, 40)]
            inner = [(way * 0.09 * math.sin(a), y + 0.22 * math.cos(a)) for a in np.linspace(math.pi, 0, 40)]
            pen.fill(rim + inner)
        for y in (0.94, -0.94):
            pen.disc(0, y, 0.022)
        for way in (-1, 1):
            pen.line([(way * (0.44 + 0.05 * math.cos(a * 3)), 0.30 * math.sin(a)) for a in np.linspace(-1.2, 1.2, 30)], FINE)
    elif kind == "anchor":
        pen.line([(0, 0.48), (0, -0.70)], 0.11)
        pen.ring(0, 0.66, 0.15, 0.07)
        pen.line([(-0.34, 0.32), (0.34, 0.32)], 0.09)
        for way in (-1, 1):
            pen.disc(way * 0.36, 0.32, 0.065)
            pen.line(smooth([(0, -0.74), (way * 0.40, -0.60), (way * 0.60, -0.20)]), 0.13, end=0.08)
            pen.fill([(way * 0.78, -0.24), (way * 0.42, -0.22), (way * 0.66, 0.08)])
        rope = [(0.30 * math.sin(3.4 * math.pi * t + 0.2), 0.60 - 1.40 * t) for t in np.linspace(0, 1, 90)]
        pen.line(rope, 0.095, value=0)
        for shift in (-0.032, 0.032):
            pen.line([(x + shift, y) for x, y in rope], 0.018)
        for k in range(2, 88, 3):
            x, y = rope[k]
            pen.line([(x - 0.030, y - 0.012), (x + 0.030, y + 0.012)], 0.014)
    elif kind == "mountains":
        pen.ring(0.10, 0.34, 0.30, FINE)
        pen.shade(circle(0.10, 0.34, 0.27), 0.35)
        for peak, base, wide in [((0.46, 0.34), -0.44, 0.46), ((-0.44, 0.46), -0.44, 0.48), ((0.02, 0.72), -0.44, 0.60)]:
            shape = [(peak[0] - wide, base), peak, (peak[0] + wide, base)]
            pen.fill(shape, 0)
            pen.outline(shape, FINE)
            ridge = [peak, (peak[0] + 0.05, peak[1] - 0.24), (peak[0] - 0.03, peak[1] - 0.46), (peak[0] + 0.08, base)]
            pen.fill(ridge + [(peak[0] + wide, base)])
            for k in range(5):
                y = peak[1] - 0.26 - 0.17 * k
                if y > base + 0.05:
                    left = peak[0] - wide * (peak[1] - y) / (peak[1] - base)
                    pen.line([(left + 0.05, y + 0.02), (left + 0.16, y - 0.05)], 0.018)
        for k, half in enumerate((0.88, 0.66, 0.42, 0.18)):
            pen.line([(x, -0.54 - 0.11 * k + 0.018 * math.sin(x * 16 + k)) for x in np.linspace(-half, half, 60)], FINE)
    return pen


def rose(pen, x, y, size):
    """A rose from above: petals around a wound-up middle."""
    for ring, (count, out, wide) in enumerate([(5, 1.0, 0.92), (5, 0.74, 0.74), (4, 0.50, 0.58), (3, 0.29, 0.42)]):
        for k in range(count):
            angle = (k + 0.5 * (ring % 2)) * math.tau / count + 0.3 * ring
            petal = smooth([(0.08, 0.0), (0.42, 0.50 * wide), (0.86, 0.44 * wide), (1.0, 0.10), (0.93, -0.12), (0.84, -0.46 * wide), (0.40, -0.48 * wide)], True)
            petal = turned([(px * out, py) for px, py in petal], angle, x, y, size)
            pen.fill(petal, 0)
            pen.outline(petal, FINE + 0.008 * (ring == 0))
            pen.shade(turned([(px * out * 0.72, py * 0.8) for px, py in smooth([(0.1, 0.0), (0.45, 0.4 * wide), (0.8, 0.3 * wide), (0.8, -0.3 * wide), (0.45, -0.4 * wide)], True)], angle, x, y, size), 0.75)
    curl = [(x + size * 0.17 * t * math.cos(9.5 * t), y + size * 0.17 * t * math.sin(9.5 * t)) for t in np.linspace(0.1, 1, 60)]
    pen.disc(x, y, size * 0.19, 0)
    pen.line(curl, FINE)


OUTLINES = ["shield", "round", "pointed", "square", "oval", "hexagon", "swallowtail", "diamond"]
SYMBOLS = ["star", "tower", "anchor", "tree", "sun", "waves", "mountain", "key", "crown", "wheel", "leaf", "bird", "fish", "flame", "bridge", "arrow"]
TATTOOS = ["bands", "chevrons", "triangles", "mandala", "hexagons", "compass", "dots", "spiral", "rose", "branch", "fern", "lotus", "tree", "laurel", "swallow", "fish", "snake", "butterfly", "feather", "waves", "sun", "moon", "anchor", "mountains"]
# The order of the layers in mesh.frag.
DRAWINGS = [lambda k=k: digit(k) for k in range(10)] + [letter_c]
DRAWINGS += [lambda k=k: outline(k) for k in OUTLINES]
DRAWINGS += [lambda k=k: symbol(k) for k in SYMBOLS]
DRAWINGS += [lambda k=k: tattoo(k) for k in TATTOOS]


def main():
    layers = [drawing().finish() for drawing in DRAWINGS]
    stack = np.round(np.concatenate(layers) * 255).astype(np.uint8)
    Image.fromarray(stack, "LA").save(OUTPUT, optimize=True)
    print(len(layers), "drawings,", OUTPUT.stat().st_size // 1024, "KiB")
    if len(sys.argv) > 1:
        across = 12
        rows = -(-len(layers) // across)
        sheet = np.ones((rows * SIDE, across * SIDE))
        for k, layer in enumerate(layers):
            y, x = divmod(k, across)
            ink = np.clip((layer[..., 0] - 0.5) * SIDE * REACH * 2 + 0.5, 0, 1)
            sheet[y * SIDE : (y + 1) * SIDE, x * SIDE : (x + 1) * SIDE] = 1 - np.maximum(ink, 0.45 * layer[..., 1])
        Image.fromarray((sheet * 255).astype(np.uint8)).resize((across * 168, rows * 168)).save(sys.argv[1])


if __name__ == "__main__":
    main()
