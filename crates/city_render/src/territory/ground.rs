//! El suelo de una tesela, tendido sobre su relieve, y el relieve lejano.
//!
//! Se corta por los mismos triángulos que pisa la física ([`city_proto::relief`]), así que lo que se ve
//! está donde se pisa. De lejos se usa el mismo relieve con cuadros más grandes.

use super::{chance, linear, Buffer, Layer, Layers, Skin};
use bevy::math::Vec2;
use city_proto::relief::Relief;
use city_proto::territory::{Far, Surface, Tile, CELL_M, KERB_M, TILE_M};
use std::collections::HashMap;

/// El relieve de una tesela, en metros desde su esquina.
pub struct Slope {
    cell: f32,
    n: usize,
    h: Vec<f32>,
}

impl Slope {
    /// Uno de cada `step` puntos de `relief`.
    pub fn new(relief: &Relief, step: usize) -> Self {
        let h: Vec<f32> = relief.heights.iter().step_by(step).flat_map(|r| r.iter().step_by(step).copied()).collect();
        let n = relief.heights.len().div_ceil(step);
        Self { cell: relief.cell * step as f32, n, h }
    }

    fn at(&self, i: usize, j: usize) -> f32 {
        self.h[i * self.n + j]
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        let split = |v: f32| {
            let v = (v / self.cell).clamp(0.0, (self.n - 1) as f32);
            let i = (v as usize).min(self.n - 2);
            (i, v - i as f32)
        };
        let ((j, u), (i, v)) = (split(x), split(z));
        let (nw, ne, sw, se) = (self.at(i, j), self.at(i, j + 1), self.at(i + 1, j), self.at(i + 1, j + 1));
        if u + v <= 1.0 { nw + (ne - nw) * u + (sw - nw) * v } else { se + (sw - se) * (1.0 - u) + (ne - se) * (1.0 - v) }
    }

    fn normal(&self, x: f32, z: f32) -> [f32; 3] {
        let e = self.cell;
        let side = |a: [f32; 2], b: [f32; 2], d: f32| (self.height(b[0], b[1]) - self.height(a[0], a[1])) / d;
        let (w, r) = ((x - e).max(0.0), (x + e).min(TILE_M));
        let (n, s) = ((z - e).max(0.0), (z + e).min(TILE_M));
        let v = bevy::math::Vec3::new(-side([w, z], [r, z], r - w), 1.0, -side([x, n], [x, s], s - n)).normalize();
        v.to_array()
    }
}

/// Se queda con la parte del polígono donde `side` no es negativo.
fn clip(poly: &[Vec2], side: impl Fn(Vec2) -> f32, out: &mut Vec<Vec2>) {
    out.clear();
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let (da, db) = (side(*a), side(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            out.push(a.lerp(b, da / (da - db)));
        }
    }
}

/// Tiende triángulos sobre el relieve, a `lift` del suelo. `visit` recibe cada vértice nuevo y dice su
/// número, y los triángulos salen mirando hacia arriba.
pub fn lay(points: &[[f32; 2]], triangles: &[u32], slope: &Slope, mut visit: impl FnMut(Vec2) -> u32, idx: &mut Vec<u32>) {
    let c = slope.cell;
    let mut seen: HashMap<(i32, i32), u32> = HashMap::new();
    let mut at = |p: Vec2| *seen.entry(((p.x * 500.0).round() as i32, (p.y * 500.0).round() as i32)).or_insert_with(|| visit(p));
    let (mut row, mut cell, mut half, mut rest) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let last = slope.n as i32 - 2;
    for t in triangles.chunks_exact(3) {
        let mut tri = [t[0], t[1], t[2]].map(|i| Vec2::from(points[i as usize]));
        let area = (tri[1] - tri[0]).perp_dot(tri[2] - tri[0]);
        if area.abs() < 1e-5 {
            continue;
        }
        // En (x, z), con la z hacia el sur, mira arriba el que da la vuelta al revés.
        if area > 0.0 {
            tri.swap(1, 2);
        }
        let cells = |k: usize| {
            let (lo, hi) = tri.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[k]), hi.max(p[k])));
            ((lo / c).floor() as i32).clamp(0, last)..=(((hi / c).ceil() as i32) - 1).clamp(0, last)
        };
        for i in cells(1) {
            let (z0, z1) = (i as f32 * c, (i + 1) as f32 * c);
            clip(&tri, |p| p.y - z0, &mut rest);
            clip(&rest, |p| z1 - p.y, &mut row);
            if row.len() < 3 {
                continue;
            }
            let (lo, hi) = row.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.x), hi.max(p.x)));
            for j in ((lo / c).floor() as i32).clamp(0, last)..=(((hi / c).ceil() as i32) - 1).clamp(0, last) {
                let (x0, x1) = (j as f32 * c, (j + 1) as f32 * c);
                clip(&row, |p| p.x - x0, &mut rest);
                clip(&rest, |p| x1 - p.x, &mut cell);
                if cell.len() < 3 {
                    continue;
                }
                // La diagonal va del suroeste al noreste.
                let diagonal = |p: Vec2| (p.x - x0) + (p.y - z0) - c;
                for side in [-1.0f32, 1.0] {
                    clip(&cell, |p| side * diagonal(p), &mut half);
                    if half.len() < 3 {
                        continue;
                    }
                    let first = at(half[0]);
                    let mut before = at(half[1]);
                    for p in &half[2..] {
                        let next = at(*p);
                        if first != before && before != next && next != first {
                            idx.extend([first, before, next]);
                        }
                        before = next;
                    }
                }
            }
        }
    }
}

/// Los puntos de `a` a `b` donde cambia la pendiente: los cortes con los triángulos del relieve, de cuadros de `c`.
/// Un canto largo tendido solo entre sus dos puntas quedaría por encima o por debajo del suelo que cierra.
fn along(a: Vec2, b: Vec2, c: f32) -> Vec<Vec2> {
    let mut cuts = vec![0.0, 1.0];
    for (from, to) in [(a.x, b.x), (a.y, b.y), (a.x + a.y, b.x + b.y)] {
        let (from, to) = (from / c, to / c);
        cuts.extend((from.min(to).ceil() as i32..=from.max(to).floor() as i32).map(|k| (k as f32 - from) / (to - from)).filter(|t| (0.0..=1.0).contains(t)));
    }
    cuts.sort_by(f32::total_cmp);
    let mut out = vec![a];
    // Los trozos de menos de 2 cm no se ven y no tienen cara.
    out.extend(cuts.into_iter().map(|t| a.lerp(b, t)).filter(|p| p.distance(b) > 0.02));
    out.push(b);
    out.dedup_by(|p, q| p.distance(*q) < 0.02);
    out
}

/// Material de cada suelo y cómo se tiñe.
fn look(s: Surface) -> Option<(Skin, [f32; 4])> {
    const NONE: [f32; 4] = [1.0; 4];
    Some(match s {
        Surface::Road => (Skin::Road, NONE),
        Surface::Runway => (Skin::Road, [1.12, 1.12, 1.10, 1.0]),
        Surface::Sidewalk => (Skin::Walk, NONE),
        Surface::Flagstone => (Skin::Flags, NONE),
        Surface::Kerb => (Skin::Kerb, NONE),
        Surface::Yard => (Skin::Yard, NONE),
        // Cuánta tierra asoma, lo seca que está; el azar lo pone cada vértice. El último, lo oscura que es la tierra:
        // con menos de 1, caliza, y la hierba, paja.
        Surface::Garden => (Skin::Lawn, [0.06, 0.16, 0.5, 1.0]),
        Surface::Grass => (Skin::Lawn, [0.24, 0.62, 0.5, 1.0]),
        Surface::Scrub => (Skin::Lawn, [0.44, 0.70, 0.5, 1.0]),
        Surface::Forest => (Skin::Lawn, [0.58, 0.55, 0.5, 1.0]),
        Surface::Field => (Skin::Lawn, [0.74, 0.60, 0.5, 1.0]),
        Surface::Stubble => (Skin::Lawn, [0.40, 0.60, 0.5, 0.25]),
        Surface::Pale => (Skin::Lawn, [0.76, 0.60, 0.5, 0.0]),
        Surface::Lot => (Skin::Earth, linear(0.98, 0.94, 0.86)),
        Surface::Gravel => (Skin::Earth, [1.55, 1.45, 1.28, 1.0]),
        Surface::Sand => (Skin::Earth, [2.6, 2.25, 1.70, 1.0]),
        Surface::Rock => (Skin::Rock, NONE),
        Surface::Rail => (Skin::Ballast, NONE),
        Surface::Paint => (Skin::Paint, NONE),
        Surface::YellowPaint => (Skin::YellowPaint, NONE),
        Surface::Pool => (Skin::Pool, NONE),
        Surface::Sea => return None,
    })
}

/// Colores planos del suelo, para verlo de muy lejos.
fn flat_color(s: Surface) -> [f32; 4] {
    let (r, g, b) = match s {
        Surface::Road | Surface::Runway => (0.36, 0.36, 0.37),
        Surface::Sidewalk | Surface::Kerb | Surface::Paint | Surface::YellowPaint => (0.58, 0.56, 0.52),
        Surface::Flagstone | Surface::Yard | Surface::Lot => (0.62, 0.57, 0.48),
        Surface::Gravel | Surface::Rail => (0.58, 0.52, 0.42),
        Surface::Garden => (0.28, 0.36, 0.18),
        Surface::Field => (0.52, 0.45, 0.30),
        Surface::Stubble => (0.68, 0.59, 0.41),
        Surface::Pale => (0.72, 0.67, 0.57),
        Surface::Grass => (0.42, 0.42, 0.24),
        Surface::Scrub => (0.32, 0.34, 0.20),
        Surface::Forest => (0.18, 0.25, 0.13),
        Surface::Sand => (0.80, 0.72, 0.55),
        Surface::Rock => (0.56, 0.53, 0.48),
        Surface::Pool => (0.16, 0.50, 0.58),
        Surface::Sea => (0.10, 0.20, 0.24),
    };
    linear(r, g, b)
}

/// El suelo de una tesela. `origin` es su esquina, para que el dibujo case con el de al lado; `close`,
/// con los bordillos y su canto.
pub fn ground(tile: &Tile, origin: Vec2, slope: &Slope, close: bool) -> Vec<Layer> {
    let mut out = Layers::default();
    for patch in &tile.patches {
        let Some((skin, tint)) = look(patch.surface) else { continue };
        // De lejos la pintura se pega al asfalto: un poco más alta no parpadea.
        let lift = patch.surface.lift() + if !close && matches!(skin, Skin::Paint | Skin::YellowPaint) { 0.05 } else { 0.0 };
        let b = out.of(skin);
        let mut idx = Vec::new();
        lay(
            &patch.points,
            &patch.triangles,
            slope,
            |p| {
                let (w, n) = (origin + p, slope.normal(p.x, p.y));
                let mut col = tint;
                if skin == Skin::Lawn {
                    // Manchas de varios metros, las mismas a los dos lados del borde.
                    let spot = |s: f32, k: u64| {
                        let q = (w / s).floor();
                        chance((q.x as i64 as u64).wrapping_mul(0x1_0001_4b5d) ^ (q.y as i64 as u64), k)
                    };
                    col[0] = (col[0] + (spot(7.0, 1) - 0.5) * 0.22 + (spot(2.5, 2) - 0.5) * 0.10).clamp(0.0, 1.0);
                    col[1] = (col[1] + (spot(11.0, 3) - 0.5) * 0.25).clamp(0.0, 1.0);
                    col[2] = spot(3.0, 4);
                }
                let along = bevy::math::Vec3::new(n[1], -n[0], 0.0).normalize_or(bevy::math::Vec3::X);
                b.vertex([p.x, slope.height(p.x, p.y) + lift, p.y], n, [w.x, w.y], [along.x, along.y, along.z, 1.0], col)
            },
            &mut idx,
        );
        b.idx.extend(idx);
    }
    for wall in quay_walls(tile, slope) {
        out.of(Skin::Rock).face(&wall, [0.86, 0.84, 0.80, 1.0]);
    }
    if close {
        // El canto del bordillo, del suelo de la calzada a la acera.
        let b = out.of(Skin::Kerb);
        for [p, q] in &tile.kerbs {
            let up = |p: Vec2, y: f32| bevy::math::Vec3::new(p.x, slope.height(p.x, p.y) + y, p.y);
            for s in along(Vec2::from(*p), Vec2::from(*q), slope.cell).windows(2) {
                b.face(&[up(s[0], -0.05), up(s[1], -0.05), up(s[1], KERB_M), up(s[0], KERB_M)], [0.92, 0.92, 0.90, 1.0]);
            }
        }
        wear_and_pits(&mut out, tile, origin, slope);
    }
    out.finish()
}

/// Rejilla rápida de triángulos de unas superficies de la tesela (16 × 16 celdas de 16 m).
struct SurfaceGrid {
    tris: Vec<[Vec2; 3]>,
    cells: Vec<Vec<usize>>,
}

impl SurfaceGrid {
    const N: usize = 16;
    const CELL: f32 = TILE_M / Self::N as f32;

    fn of(tile: &Tile, keep: impl Fn(Surface) -> bool) -> Self {
        let mut tris = Vec::new();
        let mut cells = vec![Vec::new(); Self::N * Self::N];
        for patch in tile.patches.iter().filter(|p| keep(p.surface)) {
            for t in patch.triangles.chunks_exact(3) {
                let tri = [t[0], t[1], t[2]].map(|i| Vec2::from(patch.points[i as usize]));
                if (tri[1] - tri[0]).perp_dot(tri[2] - tri[0]).abs() < 1e-4 {
                    continue;
                }
                let idx = tris.len();
                tris.push(tri);
                let (lo, hi) = tri.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
                let (x0, x1) = (((lo.x / Self::CELL).floor() as i32).clamp(0, Self::N as i32 - 1), ((hi.x / Self::CELL).floor() as i32).clamp(0, Self::N as i32 - 1));
                let (z0, z1) = (((lo.y / Self::CELL).floor() as i32).clamp(0, Self::N as i32 - 1), ((hi.y / Self::CELL).floor() as i32).clamp(0, Self::N as i32 - 1));
                for z in z0..=z1 {
                    for x in x0..=x1 {
                        cells[z as usize * Self::N + x as usize].push(idx);
                    }
                }
            }
        }
        Self { tris, cells }
    }

    fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    fn contains(&self, p: Vec2) -> bool {
        if p.x < 0.0 || p.y < 0.0 || p.x >= TILE_M || p.y >= TILE_M {
            return false;
        }
        let (x, z) = ((p.x / Self::CELL) as usize, (p.y / Self::CELL) as usize);
        self.cells[z * Self::N + x].iter().any(|&i| {
            let [a, b, c] = self.tris[i];
            let s1 = (b - a).perp_dot(p - a);
            let s2 = (c - b).perp_dot(p - b);
            let s3 = (a - c).perp_dot(p - c);
            (s1 >= -1e-4 && s2 >= -1e-4 && s3 >= -1e-4) || (s1 <= 1e-4 && s2 <= 1e-4 && s3 <= 1e-4)
        })
    }

    fn fits(&self, c: Vec2, dir: Vec2, half_l: f32, half_w: f32) -> bool {
        let (f, r) = (dir * half_l, Vec2::new(-dir.y, dir.x) * half_w);
        self.contains(c) && self.contains(c - f - r) && self.contains(c - f + r) && self.contains(c + f + r) && self.contains(c + f - r)
    }
}

/// Rectángulo tendido sobre el relieve, mirando hacia arriba, con UV propias o en metros de mundo.
#[allow(clippy::too_many_arguments)]
fn stamp(b: &mut Buffer, slope: &Slope, origin: Vec2, center: Vec2, dir: Vec2, len: f32, width: f32, lift: f32, uv_rect: Option<(Vec2, Vec2)>, col: [f32; 4]) {
    let (f, r) = (dir * (len * 0.5), Vec2::new(-dir.y, dir.x) * (width * 0.5));
    let sub = if len.max(width) > 2.4 { 2usize } else { 1 };
    let first = b.pos.len() as u32;
    let stride = (sub + 1) as u32;
    for iz in 0..=sub {
        let vz = iz as f32 / sub as f32;
        for ix in 0..=sub {
            let ux = ix as f32 / sub as f32;
            let p = center + f * (ux * 2.0 - 1.0) + r * (vz * 2.0 - 1.0);
            let clamped = p.clamp(Vec2::ZERO, Vec2::splat(TILE_M));
            let n = slope.normal(clamped.x, clamped.y);
            let along = bevy::math::Vec3::new(n[1], -n[0], 0.0).normalize_or(bevy::math::Vec3::X);
            let uv = match uv_rect {
                Some((u0, size)) => [u0.x + ux * size.x, u0.y + (1.0 - vz) * size.y],
                None => [origin.x + clamped.x, origin.y + clamped.y],
            };
            b.vertex([clamped.x, slope.height(clamped.x, clamped.y) + lift, clamped.y], n, uv, [along.x, along.y, along.z, 1.0], col);
        }
    }
    for iz in 0..sub as u32 {
        for ix in 0..sub as u32 {
            let a = first + iz * stride + ix;
            let b0 = a + stride;
            let c0 = b0 + 1;
            let d = a + 1;
            b.idx.extend([a, b0, c0, a, c0, d]);
        }
    }
}

/// Sub-cuadro de la hoja 4×4 `suciedad_albedo`: (fila, primera columna, cuántas variantes).
fn stain_uv(row: usize, first: usize, count: usize, k: usize) -> (Vec2, Vec2) {
    (Vec2::new((first + k % count) as f32 * 0.25, row as f32 * 0.25), Vec2::splat(0.25))
}

fn cell_seed(origin: Vec2, gx: i32, gz: i32, tag: u64) -> u64 {
    let wx = (origin.x as i64 + gx as i64 * 16) as u64;
    let wz = (origin.y as i64 + gz as i64 * 16) as u64;
    wx.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ wz.wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ tag
}

/// Desgaste del pavimento (parches de asfalto, tapas de registro, manchas de aceite/grietas/humedad/hojas)
/// y alcorques de los árboles urbanos sobre acera o losas.
fn wear_and_pits(out: &mut Layers, tile: &Tile, origin: Vec2, slope: &Slope) {
    const NONE: [f32; 4] = [1.0; 4];
    let road = SurfaceGrid::of(tile, |s| s == Surface::Road);
    let walk = SurfaceGrid::of(tile, |s| matches!(s, Surface::Sidewalk | Surface::Flagstone | Surface::Kerb));

    if !road.is_empty() {
        // Rejilla de 9 m en la calzada: remiendos, tapas de alcantarilla y manchas de aceite o grietas.
        const STEP: f32 = 9.0;
        let count = (TILE_M / STEP) as i32;
        for gz in 0..count {
            for gx in 0..count {
                let s = cell_seed(origin, gx, gz, 0x524F_4144);
                let c = Vec2::new((gx as f32 + 0.2 + 0.6 * chance(s, 1)) * STEP, (gz as f32 + 0.2 + 0.6 * chance(s, 2)) * STEP);
                if !road.contains(c) {
                    continue;
                }
                let dir = Vec2::from_angle(chance(s, 3) * std::f32::consts::TAU);
                let pick = chance(s, 4);
                if pick < 0.28 {
                    let (len, w) = (1.8 + chance(s, 5) * 2.4, 0.85 + chance(s, 6) * 0.75);
                    if road.fits(c, dir, len * 0.5, w * 0.5) {
                        let skin = if chance(s, 7) < 0.55 { Skin::RoadPatchDark } else { Skin::RoadPatchLight };
                        stamp(out.of(skin), slope, origin, c, dir, len, w, 0.008 + 0.001 * chance(s, 8), None, NONE);
                    }
                } else if pick < 0.42 {
                    if road.fits(c, dir, 0.42, 0.42) {
                        stamp(out.of(Skin::Cover), slope, origin, c, dir, 0.68, 0.68, 0.013, Some((Vec2::ZERO, Vec2::ONE)), NONE);
                    }
                } else if pick < 0.74 {
                    let (size, uv) = if chance(s, 9) < 0.62 {
                        (1.0 + chance(s, 10) * 1.1, stain_uv(0, 0, 4, (s >> 8) as usize))
                    } else {
                        (1.6 + chance(s, 10) * 1.0, stain_uv(1, 0, 4, (s >> 8) as usize))
                    };
                    if road.fits(c, dir, size * 0.45, size * 0.45) {
                        stamp(out.of(Skin::Grime), slope, origin, c, dir, size, size, 0.018, Some(uv), NONE);
                    }
                }
            }
        }
    }

    if !walk.is_empty() {
        // Suciedad sutil en aceras y plazas: cercos de humedad, chicles y grietas finas.
        const STEP: f32 = 11.0;
        let count = (TILE_M / STEP) as i32;
        for gz in 0..count {
            for gx in 0..count {
                let s = cell_seed(origin, gx, gz, 0x5741_4C4B);
                if chance(s, 0) > 0.28 {
                    continue;
                }
                let c = Vec2::new((gx as f32 + 0.2 + 0.6 * chance(s, 1)) * STEP, (gz as f32 + 0.2 + 0.6 * chance(s, 2)) * STEP);
                let dir = Vec2::from_angle(chance(s, 3) * std::f32::consts::TAU);
                let p = chance(s, 4);
                let (size, uv) = if p < 0.40 {
                    (1.5 + chance(s, 5) * 1.5, stain_uv(2, 2, 2, (s >> 4) as usize))
                } else if p < 0.72 {
                    (1.3 + chance(s, 5) * 0.9, stain_uv(2, 0, 2, (s >> 4) as usize))
                } else {
                    (1.4 + chance(s, 5) * 1.0, stain_uv(1, 0, 4, (s >> 4) as usize))
                };
                if walk.fits(c, dir, size * 0.45, size * 0.45) {
                    stamp(out.of(Skin::Grime), slope, origin, c, dir, size, size, KERB_M + 0.010, Some(uv), NONE);
                }
            }
        }

        // Alcorques de tierra y cerco metálico bajo los árboles de aceras y plazas, más hojas caídas alrededor.
        let (soil_col, iron_col) = (linear(0.54, 0.47, 0.39), linear(0.11, 0.12, 0.12));
        for (i, t) in tile.trees.iter().enumerate() {
            let c = Vec2::from(t.at);
            if !walk.contains(c) {
                continue;
            }
            let dir = Vec2::from_angle(t.seed as f32 * 0.024_543_7);
            let side = Vec2::new(-dir.y, dir.x);
            stamp(out.of(Skin::Earth), slope, origin, c, dir, 1.18, 1.18, KERB_M + 0.012, None, soil_col);
            // Cerco de fundición y dos barras interiores alrededor del tronco.
            let rim = out.of(Skin::Plain);
            for sgn in [-1.0f32, 1.0] {
                stamp(rim, slope, origin, c + dir * (sgn * 0.62), dir, 0.10, 1.34, KERB_M + 0.017, Some((Vec2::ZERO, Vec2::ONE)), iron_col);
                stamp(rim, slope, origin, c + side * (sgn * 0.62), dir, 1.14, 0.10, KERB_M + 0.017, Some((Vec2::ZERO, Vec2::ONE)), iron_col);
                stamp(rim, slope, origin, c + dir * (sgn * 0.30), dir, 0.045, 1.14, KERB_M + 0.015, Some((Vec2::ZERO, Vec2::ONE)), iron_col);
                stamp(rim, slope, origin, c + side * (sgn * 0.30), dir, 1.14, 0.045, KERB_M + 0.015, Some((Vec2::ZERO, Vec2::ONE)), iron_col);
            }
            // Hojas caídas al pie del árbol urbano.
            for k in 0..2 {
                let s = (i as u64).wrapping_mul(131) ^ (k as u64 * 97) ^ (t.seed as u64);
                let a = Vec2::from_angle(chance(s, 1) * std::f32::consts::TAU);
                let at = c + a * (1.1 + chance(s, 2) * 1.1);
                let sz = 1.3 + chance(s, 3) * 0.8;
                if walk.fits(at, a, sz * 0.4, sz * 0.4) {
                    stamp(out.of(Skin::Grime), slope, origin, at, a, sz, sz, KERB_M + 0.013, Some(stain_uv(3, 0, 3, i + k)), NONE);
                }
            }
        }
    }
}

/// Charcos de lluvia en tramos llanos de la calzada de la tesela (en metros locales desde su esquina).
pub fn puddles(tile: &Tile, origin: Vec2, slope: &Slope) -> Vec<(bevy::math::Vec3, bevy::math::Vec3, f32)> {
    const STEP: f32 = 14.0;
    const MAX_SLOPE: f32 = 0.035;
    let road = SurfaceGrid::of(tile, |s| s == Surface::Road);
    if road.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let count = (TILE_M / STEP) as i32;
    for gz in 0..count {
        for gx in 0..count {
            let s = cell_seed(origin, gx, gz, 0x5055_4444);
            if chance(s, 0) > 0.36 {
                continue;
            }
            let c = Vec2::new((gx as f32 + 0.2 + 0.6 * chance(s, 1)) * STEP, (gz as f32 + 0.2 + 0.6 * chance(s, 2)) * STEP);
            let dir = Vec2::from_angle(chance(s, 3) * std::f32::consts::TAU);
            if !road.fits(c, dir, 0.9, 0.9) {
                continue;
            }
            let n = slope.normal(c.x, c.y);
            // En cuestas fuertes el agua corre y no se encharca.
            if n[0].hypot(n[2]) >= MAX_SLOPE {
                continue;
            }
            let h0 = slope.height(c.x, c.y);
            let ahead = (c + dir * 0.5).clamp(Vec2::ZERO, Vec2::splat(TILE_M));
            let along = bevy::math::Vec3::new(dir.x, (slope.height(ahead.x, ahead.y) - h0) * 2.0, dir.y);
            out.push((bevy::math::Vec3::new(c.x, h0 + 0.022, c.y), along, 0.50 + 0.80 * chance(s, 4)));
        }
    }
    out
}

/// Los lados de una tesela sin otra al lado, como `[dx, dz]`.
pub const SIDES: [[i32; 2]; 4] = [[-1, 0], [1, 0], [0, -1], [0, 1]];

/// El corte del terreno donde acaba el mapa: baja lo bastante para tapar el hueco con el relieve lejano,
/// que lleva cuadros más grandes.
pub fn edges(slope: &Slope, sides: &[[i32; 2]]) -> Option<Layer> {
    const DOWN_M: f32 = 14.0;
    let (mut b, side) = (Buffer::default(), (slope.n - 1) as f32 * slope.cell);
    for [dx, dz] in sides {
        // Con el terreno a la izquierda, la cara mira hacia fuera.
        let at = |k: usize| {
            let s = k as f32 * slope.cell;
            match (dx, dz) {
                (-1, _) => (0.0, s),
                (1, _) => (side, side - s),
                (_, -1) => (side - s, 0.0),
                _ => (s, side),
            }
        };
        for k in 0..slope.n - 1 {
            let p = |k: usize, down: f32| { let (x, z) = at(k); bevy::math::Vec3::new(x, slope.height(x, z) - down, z) };
            b.face(&[p(k, DOWN_M), p(k + 1, DOWN_M), p(k + 1, 0.0), p(k, 0.0)], [0.60, 0.52, 0.40, 1.0]);
        }
    }
    (!b.is_empty()).then(|| Layer { skin: Skin::Rock, mesh: b.mesh() })
}

/// Hasta dónde baja la pared de un muelle o de un acantilado: más hondo que el agua que se ve (m).
const QUAY_FOOT_M: f32 = -2.8;
/// Hondura del agua junto a un muelle.
const SEABED_M: f32 = -2.2;

/// Las paredes de los muelles, en trozos que siguen el borde del suelo.
fn quay_walls<'a>(tile: &'a Tile, slope: &'a Slope) -> impl Iterator<Item = [bevy::math::Vec3; 4]> + 'a {
    tile.quays.iter().flat_map(move |[a, b]| {
        let (a, b) = (Vec2::from(*a), Vec2::from(*b));
        let n = (a.distance(b) / slope.cell).ceil().max(1.0) as usize;
        let at = move |i: usize, foot: bool| {
            let p = a.lerp(b, i as f32 / n as f32);
            bevy::math::Vec3::new(p.x, if foot { QUAY_FOOT_M } else { slope.height(p.x, p.y) }, p.y)
        };
        (0..n).map(move |i| [at(i, true), at(i + 1, true), at(i + 1, false), at(i, false)])
    })
}

/// El relieve que pisa la física junto a un muelle. El que se dibuja sigue a su altura un par de metros
/// dentro del agua, para que el borde no se hunda; aquí ahí hay fondo, y no un suelo que no se ve. Dice
/// también qué puntos ha bajado. `None` si la tesela no tiene muelles.
pub fn seabed(tile: &Tile, relief: &Relief) -> Option<(Relief, Vec<bool>)> {
    if tile.quays.is_empty() {
        return None;
    }
    let (n, c) = (relief.heights.len(), relief.cell);
    let mut land = vec![false; n * n];
    for patch in tile.patches.iter().filter(|p| !matches!(p.surface, Surface::Paint | Surface::YellowPaint)) {
        for t in patch.triangles.chunks_exact(3) {
            let [p, q, r] = [t[0], t[1], t[2]].map(|i| Vec2::from(patch.points[i as usize]) / c);
            let area = (q - p).perp_dot(r - p);
            if area.abs() < 1e-6 {
                continue;
            }
            let (lo, hi) = (p.min(q).min(r), p.max(q).max(r));
            for i in (lo.y - 0.01).ceil().max(0.0) as usize..=((hi.y + 0.01).floor().max(0.0) as usize).min(n - 1) {
                for j in (lo.x - 0.01).ceil().max(0.0) as usize..=((hi.x + 0.01).floor().max(0.0) as usize).min(n - 1) {
                    let at = Vec2::new(j as f32, i as f32);
                    let side = |a: Vec2, b: Vec2| (b - a).perp_dot(at - a) * area.signum() >= -0.01 * a.distance(b);
                    land[i * n + j] |= side(p, q) && side(q, r) && side(r, p);
                }
            }
        }
    }
    let mut deep = relief.clone();
    let mut sunk = vec![false; n * n];
    for (k, land) in land.into_iter().enumerate() {
        let h = &mut deep.heights[k / n][k % n];
        if !land && *h > -0.3 {
            (*h, sunk[k]) = (SEABED_M, true);
        }
    }
    Some((deep, sunk))
}

/// Lo que sobresale del relieve y se pisa: aceras, patios y jardines, con sus cantos. Y, junto a un muelle,
/// sus paredes y la calle de los cuadros en los que la física tiene un punto hundido (`sunk`).
pub fn raised(tile: &Tile, slope: &Slope, sunk: Option<&[bool]>) -> (Vec<bevy::math::Vec3>, Vec<[u32; 3]>) {
    let (mut points, mut idx) = (Vec::new(), Vec::new());
    if let Some(sunk) = sunk {
        for patch in tile.patches.iter().filter(|p| p.surface.lift() == 0.0) {
            let mut flat = Vec::new();
            lay(
                &patch.points,
                &patch.triangles,
                slope,
                |p| {
                    points.push(bevy::math::Vec3::new(p.x, slope.height(p.x, p.y), p.y));
                    points.len() as u32 - 1
                },
                &mut flat,
            );
            idx.extend(flat.chunks_exact(3).filter(|t| {
                let mid = t.iter().map(|i| points[*i as usize]).sum::<bevy::math::Vec3>() / 3.0 / slope.cell;
                let (i, j) = ((mid.z as usize).min(slope.n - 2), (mid.x as usize).min(slope.n - 2));
                [i * slope.n + j, i * slope.n + j + 1, (i + 1) * slope.n + j, (i + 1) * slope.n + j + 1].into_iter().any(|k| sunk[k])
            }).flatten().copied());
        }
    }
    for patch in tile.patches.iter().filter(|p| p.surface.lift() >= KERB_M && p.surface != Surface::Pool) {
        lay(
            &patch.points,
            &patch.triangles,
            slope,
            |p| {
                points.push(bevy::math::Vec3::new(p.x, slope.height(p.x, p.y) + KERB_M, p.y));
                points.len() as u32 - 1
            },
            &mut idx,
        );
    }
    let mut faces: Vec<[u32; 3]> = idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    for [p, q] in &tile.kerbs {
        let first = points.len() as u32;
        for (e, y) in [(p, -0.05), (q, -0.05), (q, KERB_M), (p, KERB_M)] {
            points.push(bevy::math::Vec3::new(e[0], slope.height(e[0], e[1]) + y, e[1]));
        }
        faces.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    }
    for wall in quay_walls(tile, slope) {
        let first = points.len() as u32;
        points.extend(wall);
        faces.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    }
    (points, faces)
}

/// Lado de un trozo del relieve lejano, en teselas.
pub const CHUNK_TILES: i32 = 4;

/// Un trozo del relieve lejano, sin lo que cae en las teselas para las que `skip` es cierto. Un poco
/// hundido: donde se junta con el suelo de verdad, gana este.
pub fn far(far: &Far, chunk: (i32, i32), skip: impl Fn((i32, i32)) -> bool) -> Option<Layer> {
    const SINK_M: f32 = 0.6;
    let per_tile = (TILE_M / far.cell).round() as i32;
    // Punto de la rejilla lejana en el que empieza el territorio.
    let start = |t: i32, k: usize| ((t as f32 * TILE_M - far.at[k]) / far.cell).round() as i32;
    let mut cells = Vec::new();
    for tz in 0..CHUNK_TILES {
        for tx in 0..CHUNK_TILES {
            let tile = (chunk.0 * CHUNK_TILES + tx, chunk.1 * CHUNK_TILES + tz);
            if !skip(tile) {
                let (j0, i0) = (start(tile.0, 0), start(tile.1, 1));
                cells.extend((i0..i0 + per_tile).flat_map(|i| (j0..j0 + per_tile).map(move |j| (i, j))));
            }
        }
    }
    let side = CHUNK_TILES as f32 * TILE_M;
    sheet(far, cells, [chunk.0 as f32 * side, chunk.1 as f32 * side], |_, _| SINK_M)
}

/// Lado de un trozo de lo que rodea el municipio, en cuadros de su rejilla.
const AROUND_CELLS: i32 = 32;

/// Lo que rodea el municipio, en trozos con su sitio. Donde ya está el relieve lejano no hay nada, salvo un
/// faldón de un cuadro que se mete por debajo: las dos rejillas no son igual de finas, y por la junta se vería el cielo.
pub fn around(horizon: &Far, far: &Far) -> Vec<(Vec2, Layer)> {
    const SKIRT_M: f32 = 40.0;
    let [x0, z0, x1, z1] = far.rect();
    let at = |i: i32, j: i32| [horizon.at[0] + j as f32 * horizon.cell, horizon.at[1] + i as f32 * horizon.cell];
    // Cuánto se mete un punto en lo que ya está dibujado; fuera, menos de cero.
    let depth = |i: i32, j: i32| {
        let [x, z] = at(i, j);
        (x - x0).min(x1 - x).min(z - z0).min(z1 - z)
    };
    let (rows, columns) = (horizon.size.1 as i32 - 1, horizon.size.0 as i32 - 1);
    let mut out = Vec::new();
    for i0 in (0..rows).step_by(AROUND_CELLS as usize) {
        for j0 in (0..columns).step_by(AROUND_CELLS as usize) {
            let cells = (i0..(i0 + AROUND_CELLS).min(rows)).flat_map(|i| (j0..(j0 + AROUND_CELLS).min(columns)).map(move |j| (i, j)));
            // Fuera, los que asoman; dentro, los que tocan el borde.
            let cells = cells.filter(|(i, j)| [(0, 0), (0, 1), (1, 0), (1, 1)].iter().any(|(a, b)| depth(i + a, j + b) < 1.0)).collect();
            let origin = at(i0, j0);
            if let Some(layer) = sheet(horizon, cells, origin, |i, j| if depth(i, j) > 1.0 { SKIRT_M } else { 0.0 }) {
                out.push((origin.into(), layer));
            }
        }
    }
    out
}

/// Unos cuadros (fila y columna) de un relieve visto de lejos, con cada punto hundido lo que diga `sink`.
fn sheet(far: &Far, cells: Vec<(i32, i32)>, origin: [f32; 2], sink: impl Fn(i32, i32) -> f32) -> Option<Layer> {
    let mut b = Buffer::default();
    let get = |i: i32, j: i32| {
        let inside = i >= 0 && j >= 0 && (i as usize) < far.size.1 && (j as usize) < far.size.0;
        inside.then(|| i as usize * far.size.0 + j as usize)
    };
    let mut at: HashMap<(i32, i32), u32> = HashMap::new();
    for (i, j) in cells {
        let corners = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
        let Some(ks) = corners.iter().map(|c| get(c.0, c.1)).collect::<Option<Vec<_>>>() else { continue };
        // En alta mar no hace falta fondo.
        if ks.iter().all(|k| far.surface[*k] == Surface::Sea && far.heights[*k] < -0.4) {
            continue;
        }
        let v = corners.map(|(i, j)| {
            *at.entry((i, j)).or_insert_with(|| {
                let k = get(i, j).expect("dentro");
                let near = |di: i32, dj: i32| get(i + di, j + dj).map_or(far.heights[k], |k| far.heights[k]);
                let n = bevy::math::Vec3::new(near(0, -1) - near(0, 1), 2.0 * far.cell, near(-1, 0) - near(1, 0)).normalize();
                let p = [far.at[0] + j as f32 * far.cell - origin[0], far.heights[k] - sink(i, j), far.at[1] + i as f32 * far.cell - origin[1]];
                let mut col = flat_color(far.surface[k]);
                let shade = 0.88 + 0.24 * chance(k as u64, 9);
                col[..3].iter_mut().for_each(|c| *c *= shade);
                b.vertex(p, n.to_array(), [0.0; 2], [1.0, 0.0, 0.0, 1.0], col)
            })
        });
        b.idx.extend([v[0], v[1], v[2], v[2], v[1], v[3]]);
    }
    (!b.is_empty()).then(|| Layer { skin: Skin::Plain, mesh: b.mesh() })
}

/// El suelo de cerca lleva cuadros de 2 m, y el de más allá, de 8.
pub const COARSE_STEP: usize = (8.0 / CELL_M) as usize;

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::territory::Patch;

    fn bumpy() -> Relief {
        Relief { at: [0.0, 0.0], cell: 2.0, heights: (0..129).map(|i| (0..129).map(|j| ((i * 7 + j * 3) as f32 * 0.11).sin() * 0.4 + j as f32 * 0.05).collect()).collect() }
    }

    fn square(surface: Surface, a: f32, b: f32) -> Tile {
        let points = vec![[a, a], [b, a], [b, b], [a, b]];
        Tile { patches: vec![Patch { surface, points, triangles: vec![0, 1, 2, 0, 2, 3] }], ..Default::default() }
    }

    /// El canto de una acera sigue la cuesta: en ningún punto se separa del suelo que cierra.
    #[test]
    fn a_long_kerb_follows_the_slope() {
        let slope = Slope::new(&bumpy(), 1);
        for (a, b) in [([3.3, 5.1], [61.7, 28.4]), ([10.0, 4.0], [10.0, 40.0]), ([7.0, 9.0], [7.3, 9.0])] {
            let (a, b) = (Vec2::from(a), Vec2::from(b));
            let points = along(a, b, 2.0);
            assert_eq!((points[0], points[points.len() - 1]), (a, b));
            for s in points.windows(2) {
                let middle = (s[0] + s[1]) / 2.0;
                let kerb = (slope.height(s[0].x, s[0].y) + slope.height(s[1].x, s[1].y)) / 2.0;
                assert!(s[0].distance(s[1]) > 0.01 && (kerb - slope.height(middle.x, middle.y)).abs() < 0.003, "{s:?}");
            }
        }
    }

    /// Junto a un muelle el borde no se hunde, fuera hay fondo y en medio, una pared.
    #[test]
    fn a_quay_is_solid_to_its_edge_and_drops_straight() {
        let relief = Relief { at: [0.0, 0.0], cell: 2.0, heights: vec![vec![1.4; 129]; 129] };
        let mut tile = square(Surface::Road, 0.0, 101.0);
        tile.sea = true;
        tile.quays = vec![[[101.0, 0.0], [101.0, 101.0]]];
        let (deep, sunk) = seabed(&tile, &relief).unwrap();
        assert_eq!((deep.heights[10][50], deep.heights[10][51]), (1.4, SEABED_M));
        let slope = Slope::new(&relief, 1);
        let (points, faces) = raised(&tile, &slope, Some(&sunk));
        // La calle del cuadro que se hunde, hasta el canto justo.
        let flat: f32 = faces.iter().map(|f| f.map(|i| points[i as usize])).map(|[a, b, c]| (b - a).cross(c - a).y.abs() / 2.0).sum();
        assert!((flat - (101.0 + 100.0)).abs() < 2.0, "{flat}");
        assert!(points.iter().all(|p| p.x <= 101.01) && points.iter().any(|p| p.y < -1.0));
        let walls = ground(&tile, Vec2::ZERO, &slope, true);
        assert!(walls.iter().any(|l| l.skin == Skin::Rock));
        assert!(seabed(&square(Surface::Road, 0.0, 101.0), &relief).is_none());
    }

    /// Tendido, el suelo cubre lo mismo, mira hacia arriba y está a la altura que se pisa.
    #[test]
    fn laid_ground_covers_the_same_and_follows_the_slope() {
        let relief = bumpy();
        let slope = Slope::new(&relief, 1);
        let tile = square(Surface::Sidewalk, 3.3, 91.7);
        let (points, faces) = raised(&tile, &slope, None);
        let mut area = 0.0;
        for f in &faces {
            let [a, b, c] = f.map(|i| points[i as usize]);
            let up = (b - a).cross(c - a).y;
            assert!(up > -1e-4, "boca abajo");
            area += up / 2.0;
            let mid = (a + b + c) / 3.0;
            assert!((mid.y - KERB_M - relief.height(mid.x, mid.z)).abs() < 2e-3, "{mid:?}");
        }
        assert!((area - 88.4 * 88.4).abs() < 1.0, "{area}");
    }

    #[test]
    fn the_coarse_ground_is_much_lighter() {
        let relief = bumpy();
        let mut tile = square(Surface::Road, 0.0, 256.0);
        // Partido por la misma diagonal que los cuadros del relieve: no corta ninguno.
        tile.patches[0].triangles = vec![0, 1, 3, 1, 2, 3];
        let count = |step| ground(&tile, Vec2::ZERO, &Slope::new(&relief, step), false)[0].mesh.indices().unwrap().len();
        assert_eq!(count(1), 128 * 128 * 6);
        assert_eq!(count(COARSE_STEP), 32 * 32 * 6);
    }

    /// El relieve lejano deja sitio a las teselas cargadas.
    #[test]
    fn far_ground_opens_where_tiles_are_loaded() {
        let n = 65;
        let far_map = Far { at: [-1024.0, -1024.0], cell: 32.0, size: (n, n), heights: vec![10.0; n * n], surface: vec![Surface::Field; n * n] };
        let count = |skip: &dyn Fn((i32, i32)) -> bool| far(&far_map, (0, 0), skip).map_or(0, |l| l.mesh.indices().unwrap().len() / 6);
        assert_eq!(count(&|_| false), 32 * 32);
        assert_eq!(count(&|t| t == (1, 2)), 32 * 32 - 64);
        assert_eq!(count(&|_| true), 0);
    }

    /// Lo de alrededor no tapa el relieve lejano: solo mete por debajo un cuadro de faldón.
    #[test]
    fn the_surroundings_leave_the_far_ground_alone() {
        let plain = |half: f32, cell: f32| {
            let n = (2.0 * half / cell) as usize + 1;
            Far { at: [-half, -half], cell, size: (n, n), heights: vec![10.0; n * n], surface: vec![Surface::Field; n * n] }
        };
        let (inner, outer) = (plain(1024.0, 32.0), plain(10240.0, 256.0));
        let mut area = 0.0;
        for (at, l) in around(&outer, &inner) {
            let p = l.mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            for q in p {
                let (x, z) = (at.x + q[0], at.y + q[2]);
                let under = x.abs().max(z.abs()) < 1023.0;
                assert_eq!(q[1], if under { -30.0 } else { 10.0 }, "{x} {z}");
                assert!(x.abs().max(z.abs()) > 767.0);
            }
            area += l.mesh.indices().unwrap().len() as f32 / 6.0;
        }
        // 80 × 80 cuadros, menos los 6 × 6 de dentro.
        assert_eq!(area, 6400.0 - 36.0);
    }

    #[test]
    fn the_cut_at_the_end_of_the_map_faces_out() {
        let slope = Slope::new(&bumpy(), 1);
        for side in SIDES {
            let l = edges(&slope, &[side]).unwrap();
            let normals = l.mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
            assert!(normals.iter().all(|n| n[0] * side[0] as f32 + n[2] * side[1] as f32 > 0.99), "{side:?}: {:?}", normals[0]);
        }
        assert!(edges(&slope, &[]).is_none());
    }

    /// Parches, suciedad, alcorques y charcos salen mirando hacia arriba sobre su superficie.
    #[test]
    fn wear_pits_and_puddles_face_up_and_stay_on_their_surfaces() {
        let flat = Relief { at: [0.0, 0.0], cell: 2.0, heights: vec![vec![5.0; 129]; 129] };
        let slope = Slope::new(&flat, 1);
        let mut tile = square(Surface::Road, 10.0, 120.0);
        tile.patches.push(Patch {
            surface: Surface::Flagstone,
            points: vec![[130.0, 10.0], [240.0, 10.0], [240.0, 120.0], [130.0, 120.0]],
            triangles: vec![0, 1, 2, 0, 2, 3],
        });
        tile.trees.push(city_proto::territory::Planted { at: [180.0, 60.0], height: 8.0, kind: city_proto::territory::Tree::Plane, seed: 5 });
        let layers = ground(&tile, Vec2::ZERO, &slope, true);
        let has = |skin: Skin| layers.iter().any(|l| l.skin == skin);
        assert!(has(Skin::Grime) && has(Skin::Earth) && has(Skin::Plain));
        assert!(has(Skin::RoadPatchDark) || has(Skin::RoadPatchLight) || has(Skin::Cover));
        for l in layers.iter().filter(|l| matches!(l.skin, Skin::Grime | Skin::Cover | Skin::RoadPatchDark | Skin::RoadPatchLight)) {
            let pos = l.mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let idx: Vec<usize> = l.mesh.indices().unwrap().iter().collect();
            for t in idx.chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| bevy::math::Vec3::from(pos[i]));
                assert!((b - a).cross(c - a).y > 0.0, "{:?}: cara del revés", l.skin);
            }
        }
        let spots = puddles(&tile, Vec2::ZERO, &slope);
        assert!(!spots.is_empty());
        assert!(spots.iter().all(|(p, _, _)| (10.0..=120.0).contains(&p.x) && (10.0..=120.0).contains(&p.z)));
    }
}
