//! Surfaces that hair rests on: the head, the neck and the shoulders.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::math::{Vec3, blend, dot, length, scale, smoothstep, sub, wide};
use crate::outfit::{BUST_SEGMENTS, Bust};

/// Head center used by the head map and the combing fields.
pub const HEAD_CENTER: Vec3 = [0.0, 0.29, 0.012];
/// Minimum height of hair above the skin (m).
pub(super) const CLEARANCE: f64 = 0.0003;
pub(super) const NECK_AXIS: [f64; 2] = [0.0, -0.005];

const THETA: usize = 128;
const LAMBDA: usize = 64;
const CELLS: usize = THETA * LAMBDA;

/// Fast atan2, accurate to 1e-5 rad.
pub(super) fn atan2(y: f64, x: f64) -> f64 {
    let (ax, ay) = (x.abs(), y.abs());
    let high = ax.max(ay);
    if high == 0.0 {
        return 0.0;
    }
    let a = ax.min(ay) / high;
    let s = a * a;
    let mut r = (((((-0.0117212 * s + 0.05265332) * s - 0.11643287) * s + 0.19354346) * s
        - 0.33262347)
        * s
        + 0.99997726)
        * a;
    if ay > ax {
        r = FRAC_PI_2 - r;
    }
    if x < 0.0 {
        r = PI - r;
    }
    if y < 0.0 { -r } else { r }
}

/// Map coordinates of a direction: around the ear axis and across it.
fn map_coordinates([dx, dy, dz]: Vec3) -> (f64, f64) {
    let across = (dy * dy + dz * dz).sqrt();
    (
        (atan2(dz, dy) + PI) * (THETA as f64 / TAU),
        (atan2(dx, across) + FRAC_PI_2) * (LAMBDA as f64 / PI),
    )
}

/// Visit every map cell covered by a triangle, with its barycentric weights.
fn rasterize(corners: [Vec3; 3], mut visit: impl FnMut(usize, Vec3)) {
    let mut cells = corners.map(|point| map_coordinates(sub(point, HEAD_CENTER)));
    let highest = cells
        .iter()
        .map(|cell| cell.0)
        .fold(f64::NEG_INFINITY, f64::max);
    let lowest = cells
        .iter()
        .map(|cell| cell.0)
        .fold(f64::INFINITY, f64::min);
    let half = THETA as f64 / 2.0;
    if highest - lowest > half {
        for cell in &mut cells {
            if cell.0 < half {
                cell.0 += THETA as f64;
            }
        }
    }
    let [(u0, v0), (u1, v1), (u2, v2)] = cells;
    let det = (u1 - u0) * (v2 - v0) - (u2 - u0) * (v1 - v0);
    if det.abs() < 1e-12 {
        return;
    }
    let low = |a: f64, b: f64, c: f64| (a.min(b).min(c) - 0.5).floor() as i64;
    let high = |a: f64, b: f64, c: f64| (a.max(b).max(c) - 0.5).ceil() as i64;
    for i in low(u0, u1, u2)..=high(u0, u1, u2) {
        for j in low(v0, v1, v2).max(0)..=high(v0, v1, v2).min(LAMBDA as i64 - 1) {
            let (cu, cv) = (i as f64 + 0.5, j as f64 + 0.5);
            let w1 = ((cu - u0) * (v2 - v0) - (u2 - u0) * (cv - v0)) / det;
            let w2 = ((u1 - u0) * (cv - v0) - (cu - u0) * (v1 - v0)) / det;
            let w0 = 1.0 - w1 - w2;
            if w0 >= -1e-6 && w1 >= -1e-6 && w2 >= -1e-6 {
                visit(
                    i.rem_euclid(THETA as i64) as usize + j as usize * THETA,
                    [w0, w1, w2],
                );
            }
        }
    }
}

/// Which triangle of the head each map cell sees, fixed on the average head.
pub(super) struct HeadMapTable {
    triangles: Vec<Option<[u32; 3]>>,
    weights: Vec<[f32; 3]>,
    directions: Vec<[f32; 3]>,
    ear: Vec<bool>,
    ear_triangles: Vec<[u32; 3]>,
    /// The same without the ears, for the hair behind them.
    bare: Option<Box<HeadMapTable>>,
}

impl HeadMapTable {
    pub fn build(
        positions: &[[f32; 3]],
        triangles: &[[u32; 3]],
        skin: &[[u32; 3]],
        ear: &[f32],
    ) -> Self {
        let off_ear = |triangle: &&[u32; 3]| triangle.iter().all(|&v| ear[v as usize] < 0.2);
        let bare: Vec<[u32; 3]> = triangles.iter().filter(off_ear).copied().collect();
        let bare = Self::of(positions, &bare, &[], ear);
        Self {
            bare: Some(Box::new(bare)),
            ..Self::of(positions, triangles, skin, ear)
        }
    }

    fn of(positions: &[[f32; 3]], triangles: &[[u32; 3]], skin: &[[u32; 3]], ear: &[f32]) -> Self {
        let at = |corners: [u32; 3]| corners.map(|vertex| wide(positions[vertex as usize]));
        let mut seen: Vec<Option<[u32; 3]>> = vec![None; CELLS];
        let mut weights = vec![[0f32; 3]; CELLS];
        let mut radii = vec![0f32; CELLS];
        for &triangle in triangles {
            let corners = at(triangle);
            rasterize(corners, |cell, w| {
                let radius = length(sub(blend(corners, w), HEAD_CENTER));
                if radius > f64::from(radii[cell]) {
                    radii[cell] = radius as f32;
                    seen[cell] = Some(triangle);
                    weights[cell] = w.map(|value| value as f32);
                }
            });
        }
        // Cells below the neck borrow the surface of a neighbor.
        for _ in 0..24 {
            if seen.iter().all(Option::is_some) {
                break;
            }
            let (before, before_weights) = (seen.clone(), weights.clone());
            for cell in (0..CELLS).filter(|&cell| before[cell].is_none()) {
                let (i, row) = (cell % THETA, cell - cell % THETA);
                let around = [
                    Some(row + (i + 1) % THETA),
                    Some(row + (i + THETA - 1) % THETA),
                    Some(cell + THETA).filter(|&other| other < CELLS),
                    cell.checked_sub(THETA),
                ];
                if let Some(other) = around.into_iter().flatten().find(|&c| before[c].is_some()) {
                    seen[cell] = before[other];
                    weights[cell] = before_weights[other];
                }
            }
        }
        let directions = (0..CELLS)
            .map(|cell| {
                let theta = ((cell % THETA) as f64 + 0.5) / THETA as f64 * TAU - PI;
                let lambda = ((cell / THETA) as f64 + 0.5) / LAMBDA as f64 * PI - FRAC_PI_2;
                [
                    lambda.sin() as f32,
                    (theta.cos() * lambda.cos()) as f32,
                    (theta.sin() * lambda.cos()) as f32,
                ]
            })
            .collect();
        let ear_at = |vertex: u32| f64::from(ear[vertex as usize]);
        let on_ear = |cell: usize| {
            seen[cell].is_some_and(|triangle| {
                (0..3)
                    .map(|k| f64::from(weights[cell][k]) * ear_at(triangle[k]))
                    .sum::<f64>()
                    > 0.3
            })
        };
        Self {
            ear: (0..CELLS).map(on_ear).collect(),
            ear_triangles: skin
                .iter()
                .copied()
                .filter(|triangle| triangle.iter().any(|&vertex| ear_at(vertex) > 0.3))
                .collect(),
            triangles: seen,
            weights,
            directions,
            bare: None,
        }
    }

    /// Distance from the head center to the surface of this head, per cell.
    fn radii(&self, positions: &[[f32; 3]], normals: &[[f32; 3]]) -> Vec<f32> {
        let mut radii: Vec<f32> = (0..CELLS)
            .map(|cell| {
                let Some(corners) = self.triangles[cell] else {
                    return 0.0;
                };
                let weights = wide(self.weights[cell]);
                let at = |values: &[[f32; 3]]| {
                    blend(corners.map(|vertex| wide(values[vertex as usize])), weights)
                };
                let offset = sub(at(positions), HEAD_CENTER);
                let normal = at(normals);
                let radius = length(offset);
                let direction = wide(self.directions[cell]);
                let facing = dot(direction, normal);
                if facing / length(normal).max(1e-300) < 0.35 {
                    return radius as f32;
                }
                // The surface point drifts off the cell's ray on unusual heads:
                // slide it along its tangent plane, a few millimeters at most.
                let along = dot(offset, normal) / facing;
                let trusted = along > 0.0 && (along - radius).abs() < 0.006;
                (if trusted { along } else { radius }) as f32
            })
            .collect();
        for &triangle in &self.ear_triangles {
            let corners = triangle.map(|vertex| wide(positions[vertex as usize]));
            let r = corners.map(|point| length(sub(point, HEAD_CENTER)));
            rasterize(corners, |cell, weights| {
                let radius = dot(weights, r);
                if radius > f64::from(radii[cell]) {
                    radii[cell] = radius as f32;
                }
            });
        }
        radii
    }
}

/// Head surface as seen from its center, on one reconstructed head.
pub(super) struct HeadMap<'a> {
    table: &'a HeadMapTable,
    exact: Vec<f32>,
    /// Conservative radii: strands never dip into folds or cut through ears.
    safe: Vec<f32>,
    /// Both of them without the ears.
    bare: Option<[Vec<f32>; 2]>,
    /// Thickness of the hairstyle (m).
    volume: Vec<f32>,
}

/// Interpolation weights of a direction in the map.
pub(super) struct Lookup([(usize, f64); 4]);

impl Lookup {
    fn read(&self, values: &[f32]) -> f64 {
        self.0
            .iter()
            .map(|&(cell, weight)| f64::from(values[cell]) * weight)
            .sum()
    }
}

/// Exact surface at the root, conservative from 15 mm along the strand on.
pub(super) fn reach(along: f64) -> f64 {
    if along >= 0.015 {
        1.0
    } else {
        smoothstep(0.0, 0.015, along)
    }
}

/// Radii that strands can follow without dipping into folds.
fn conservative(exact: &[f32], ear: &[bool]) -> Vec<f32> {
    (0..CELLS)
        .map(|cell| {
            let (i, j) = (cell % THETA, cell / THETA);
            let (mut high, mut low) = (0f64, f64::INFINITY);
            for row in j.saturating_sub(1)..=(j + 1).min(LAMBDA - 1) {
                for column in [i + THETA - 1, i, i + 1] {
                    let other = column % THETA + row * THETA;
                    let radius = f64::from(exact[other]);
                    high = high.max(radius + if ear[other] { 0.003 } else { 0.0 });
                    low = low.min(radius);
                }
            }
            (high + 0.3 * (high - low).min(0.01)) as f32
        })
        .collect()
}

impl<'a> HeadMap<'a> {
    /// `volume` gives the hair thickness (m) at a surface point; `drape` lets
    /// long hair climb over the ears, and `behind` lets hair stay behind them.
    pub fn new(
        table: &'a HeadMapTable,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        [drape, behind]: [bool; 2],
        volume: impl Fn(Vec3) -> f64,
    ) -> Self {
        let exact = table.radii(positions, normals);
        let mut safe = conservative(&exact, &table.ear);
        let bare = table.bare.as_ref().filter(|_| behind).map(|bare| {
            let exact = bare.radii(positions, normals);
            let safe = conservative(&exact, &bare.ear);
            [exact, safe]
        });
        if drape {
            drape_over_ears(&mut safe, &table.ear);
        }
        let volume = (0..CELLS)
            .map(|cell| {
                let offset = scale(wide(table.directions[cell]), exact[cell].into());
                volume(crate::math::add(HEAD_CENTER, offset)) as f32
            })
            .collect();
        Self {
            table,
            exact,
            safe,
            bare,
            volume,
        }
    }

    /// `offset` is relative to the head center.
    pub fn lookup(&self, offset: Vec3) -> Lookup {
        let (u, v) = map_coordinates(offset);
        let (u, v) = (u - 0.5, (v - 0.5).clamp(0.0, LAMBDA as f64 - 1.000001));
        let (i, j) = (u.floor(), v.floor());
        let (fu, fv) = (u - i, v - j);
        let left = (i as i64).rem_euclid(THETA as i64) as usize;
        let right = (left + 1) % THETA;
        let row = j as usize * THETA;
        Lookup([
            (left + row, (1.0 - fu) * (1.0 - fv)),
            (right + row, fu * (1.0 - fv)),
            (left + row + THETA, (1.0 - fu) * fv),
            (right + row + THETA, fu * fv),
        ])
    }

    /// Distance of the surface from the head center, or of the skin `behind`
    /// the ear.
    pub fn radius(&self, lookup: &Lookup, reach: f64, behind: bool) -> f64 {
        let (exact, safe) = match &self.bare {
            Some([exact, safe]) if behind => (exact, safe),
            _ => (&self.exact, &self.safe),
        };
        let safe = lookup.read(safe);
        if reach >= 1.0 {
            return safe;
        }
        let exact = lookup.read(exact);
        exact + (safe - exact) * reach
    }

    pub fn volume(&self, lookup: &Lookup) -> f64 {
        lookup.read(&self.volume)
    }

    pub fn over_ear(&self, offset: Vec3) -> bool {
        let (u, v) = map_coordinates(offset);
        let row = v.clamp(0.0, LAMBDA as f64 - 1.0) as usize;
        self.table.ear[u as usize % THETA + row * THETA]
    }

    /// Push a point out of the head.
    pub fn keep_outside(&self, point: &mut Vec3, reach: f64, clearance: f64, behind: bool) {
        let offset = sub(*point, HEAD_CENTER);
        let r = length(offset);
        let needed = self.radius(&self.lookup(offset), reach, behind) + clearance;
        if r < needed && r > 0.0 {
            *point = crate::math::add(HEAD_CENTER, scale(offset, needed / r));
        }
    }
}

/// Raise the surface into a cone around each ear, so hanging hair climbs over
/// it smoothly instead of kinking at the rim.
fn drape_over_ears(radii: &mut [f32], ear: &[bool]) {
    const SLOPE: f64 = 0.6;
    const RADIUS: f64 = 0.09;
    let across = SLOPE * RADIUS * TAU / THETA as f64;
    let along: Vec<f64> = (0..LAMBDA)
        .map(|j| {
            ((j as f64 + 0.5) / LAMBDA as f64 * PI - FRAC_PI_2)
                .cos()
                .max(0.05)
                * across
        })
        .map(|value| f64::from(value as f32))
        .collect();
    let mut cone: Vec<f32> = radii
        .iter()
        .zip(ear)
        .map(|(&radius, &ear)| if ear { radius } else { -1.0 })
        .collect();
    let mut relax = |j: usize, i: usize, side: usize, other_row: Option<usize>| {
        let row = j * THETA;
        let diagonal = along[j].hypot(across);
        let at = |cell: usize, drop: f64| f64::from(cone[cell]) - drop;
        let mut value = at(row + i, 0.0).max(at(row + side, along[j]));
        if let Some(other) = other_row {
            let (left, right) = ((i + THETA - 1) % THETA, (i + 1) % THETA);
            value = value
                .max(at(other + i, across))
                .max(at(other + left, diagonal))
                .max(at(other + right, diagonal));
        }
        cone[row + i] = value as f32;
    };
    for _ in 0..2 {
        for j in 0..LAMBDA {
            for i in 0..THETA {
                relax(
                    j,
                    i,
                    (i + THETA - 1) % THETA,
                    j.checked_sub(1).map(|row| row * THETA),
                );
            }
        }
        for j in (0..LAMBDA).rev() {
            for i in (0..THETA).rev() {
                let below = (j + 1 < LAMBDA).then_some((j + 1) * THETA);
                relax(j, i, (i + 1) % THETA, below);
            }
        }
    }
    for (radius, cone) in radii.iter_mut().zip(cone) {
        *radius = radius.max(cone);
    }
}

/// Horizontal extent of the neck by height and angle.
pub(super) struct NeckField(Vec<f32>);

impl NeckField {
    const ANGLES: usize = 48;
    const BANDS: usize = 9;
    const BOTTOM: f64 = 0.1;
    const TOP: f64 = 0.28;
    const REACH: f64 = 0.1;

    fn cell(y: f64, dx: f64, dz: f64) -> Option<usize> {
        if !(Self::BOTTOM..Self::TOP).contains(&y) {
            return None;
        }
        let angle = ((atan2(dx, dz) + PI) / TAU * Self::ANGLES as f64) as usize;
        let band = ((y - Self::BOTTOM) / (Self::TOP - Self::BOTTOM) * Self::BANDS as f64) as usize;
        Some(band * Self::ANGLES + angle.min(Self::ANGLES - 1))
    }

    pub fn new(positions: &[[f32; 3]], neck: &[u32]) -> Self {
        let mut radius = vec![0f32; Self::ANGLES * Self::BANDS];
        for &vertex in neck {
            let [x, y, z] = wide(positions[vertex as usize]);
            let (dx, dz) = (x - NECK_AXIS[0], z - NECK_AXIS[1]);
            let r = (dx * dx + dz * dz).sqrt();
            if r <= Self::REACH
                && let Some(cell) = Self::cell(y, dx, dz)
            {
                radius[cell] = radius[cell].max(r as f32);
            }
        }
        let dilated = (0..radius.len()).map(|cell| {
            let (angle, band) = (cell % Self::ANGLES, cell / Self::ANGLES);
            let bands = band.saturating_sub(1)..=(band + 1).min(Self::BANDS - 1);
            bands
                .flat_map(|band| {
                    [angle + Self::ANGLES - 1, angle, angle + 1]
                        .map(|angle| band * Self::ANGLES + angle % Self::ANGLES)
                })
                .fold(0f32, |high, cell| high.max(radius[cell]))
        });
        Self(dilated.collect())
    }

    /// Push a point sideways out of the neck.
    pub fn keep_outside(&self, point: &mut Vec3, clearance: f64) {
        let (dx, dz) = (point[0] - NECK_AXIS[0], point[2] - NECK_AXIS[1]);
        let Some(cell) = Self::cell(point[1], dx, dz) else {
            return;
        };
        let r = (dx * dx + dz * dz).sqrt();
        let needed = f64::from(self.0[cell]) + clearance;
        if self.0[cell] > 0.0 && r < needed && r > 1e-6 {
            point[0] = NECK_AXIS[0] + dx * (needed / r);
            point[2] = NECK_AXIS[1] + dz * (needed / r);
        }
    }
}

/// Height of the jersey and the bare shoulders, seen from above.
pub(super) struct ShoulderField(Vec<f32>);

impl ShoulderField {
    const CELL: f64 = 0.005;
    const ORIGIN: [f64; 2] = [-0.3, -0.24];
    const NX: usize = 121;
    const NZ: usize = 97;

    pub fn new(bust: &Bust, positions: &[[f32; 3]], shoulders: &[[u32; 3]]) -> Self {
        let mut field = Self(vec![-1.0; Self::NX * Self::NZ]);
        let ring = &bust.mesh.positions[..BUST_SEGMENTS];
        let average = |axis: usize| {
            ring.iter()
                .map(|p| f64::from(p[axis]) / BUST_SEGMENTS as f64)
                .sum::<f64>()
        };
        let (rx, rz) = (average(0), average(2));
        // A shallow dome caps the neck opening, so hair slides outwards.
        for i in 0..Self::NX {
            for k in 0..Self::NZ {
                let x = Self::ORIGIN[0] + i as f64 * Self::CELL - rx;
                let z = Self::ORIGIN[1] + k as f64 * Self::CELL - rz;
                let radial = (x * x + z * z).sqrt();
                if radial > 0.09 {
                    continue;
                }
                let turn = (atan2(x, z) + PI) / TAU * BUST_SEGMENTS as f64;
                let edge = wide(ring[(turn + 0.5) as usize % BUST_SEGMENTS]);
                let limit = (edge[0] - rx).hypot(edge[2] - rz);
                if radial <= limit {
                    field.0[i * Self::NZ + k] = (edge[1] + 0.012 * (1.0 - radial / limit)) as f32;
                }
            }
        }
        for triangle in bust.mesh.indices.as_chunks::<3>().0 {
            field.raise(triangle.map(|v| wide(bust.mesh.positions[v as usize])), 0.0);
        }
        for triangle in shoulders {
            let corners = triangle.map(|vertex| wide(positions[vertex as usize]));
            if corners
                .iter()
                .any(|&corner| bust.above_collar(corner) >= -0.001)
            {
                // Steep neck skin would lift hair up to the jaw.
                field.raise(corners, 0.5);
            }
        }
        field
    }

    fn raise(&mut self, corners: [Vec3; 3], min_up: f64) {
        let [a, b, c] = corners;
        if min_up > 0.0 {
            let normal = crate::math::cross(sub(b, a), sub(c, a));
            if normal[1].abs() < min_up * length(normal) {
                return;
            }
        }
        let cell = |p: Vec3| {
            (
                (p[0] - Self::ORIGIN[0]) / Self::CELL,
                (p[2] - Self::ORIGIN[1]) / Self::CELL,
            )
        };
        let ((ax, az), (bx, bz), (cx, cz)) = (cell(a), cell(b), cell(c));
        let det = (bx - ax) * (cz - az) - (cx - ax) * (bz - az);
        if det.abs() < 1e-9 {
            return;
        }
        let range = |a: f64, b: f64, c: f64, size: usize| {
            let high = a.max(b).max(c).ceil().min(size as f64 - 1.0);
            a.min(b).min(c).floor().max(0.0) as usize..(high + 1.0).max(0.0) as usize
        };
        for i in range(ax, bx, cx, Self::NX) {
            for k in range(az, bz, cz, Self::NZ) {
                let (x, z) = (i as f64, k as f64);
                let w1 = ((x - ax) * (cz - az) - (cx - ax) * (z - az)) / det;
                let w2 = ((bx - ax) * (z - az) - (x - ax) * (bz - az)) / det;
                let w0 = 1.0 - w1 - w2;
                if w0 < -0.02 || w1 < -0.02 || w2 < -0.02 {
                    continue;
                }
                let height = &mut self.0[i * Self::NZ + k];
                *height = height.max((w0 * a[1] + w1 * b[1] + w2 * c[1]) as f32);
            }
        }
    }

    /// Surface height (m), or -1 where there is none.
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let u = (x - Self::ORIGIN[0]) / Self::CELL;
        let v = (z - Self::ORIGIN[1]) / Self::CELL;
        if u < 0.0 || v < 0.0 || u >= Self::NX as f64 - 1.0 || v >= Self::NZ as f64 - 1.0 {
            return -1.0;
        }
        let (i, k) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f64, v - k as f64);
        let base = i * Self::NZ + k;
        let corners =
            [base, base + Self::NZ, base + 1, base + Self::NZ + 1].map(|c| f64::from(self.0[c]));
        if corners.iter().any(|&height| height < 0.0) {
            return corners.into_iter().fold(f64::NEG_INFINITY, f64::max);
        }
        let [h00, h10, h01, h11] = corners;
        (h00 * (1.0 - fu) + h10 * fu) * (1.0 - fv) + (h01 * (1.0 - fu) + h11 * fu) * fv
    }
}
