//! Cornrows and hair buns.

use std::f64::consts::TAU;

use super::collision::{HEAD_CENTER, atan2};
use super::groom::{Braids, BunWrap};
use super::{KIND_BRAID, KIND_BUN, Stylist};
use crate::math::{
    Vec3, add, cross, length, lerp, lerp3, normalize_or, scale, smoothstep, sub, wide,
};
use crate::mesh::{Detail, REDUCED_FRACTION, StrandBuilder, StrandLook, Taper};
use crate::outfit::Bun;
use crate::random::hash_unit;

/// One cornrow from the forehead to the nape.
pub(super) struct BraidRow {
    /// How the free end hangs: sideways, backwards, and its bend (all -1..1).
    fall: Vec3,
    /// Angle across the head.
    lambda: f64,
    /// Angles around the ear axis where the row starts and ends.
    front: f64,
    back: f64,
    tail: f64,
    period: f64,
    half_width: f64,
    phase: f64,
}

impl BraidRow {
    pub fn layout(braids: &Braids, seed: u32, salt: u32) -> Vec<Self> {
        (0..braids.rows)
            .map(|row| {
                let random = |k: u32| hash_unit(seed, row as u32, salt ^ k);
                let place = (row as f64 + 0.5) / braids.rows as f64 - 0.5;
                let lambda = place * braids.spread + (random(1) - 0.5) * 0.05;
                Self {
                    fall: [7, 8, 9].map(|k| 2.0 * random(k + 30) - 1.0),
                    lambda,
                    front: braids.start - 0.3 * lambda.abs() + (random(2) - 0.5) * 0.06,
                    back: -2.15 + 0.35 * lambda.abs(),
                    tail: braids.tail_mm / 1000.0
                        * if braids.loose {
                            0.62 + 0.62 * random(3)
                        } else {
                            0.8 + 0.4 * random(3)
                        },
                    period: braids.period_mm / 1000.0 * (0.9 + 0.2 * random(4)),
                    half_width: braids.half_width_mm / 1000.0 * (0.9 + 0.2 * random(5)),
                    phase: random(6) * TAU,
                }
            })
            .collect()
    }

    /// Rows converge towards the nape.
    fn lambda_at(&self, t: f64) -> f64 {
        self.lambda * lerp(1.0, 0.72, smoothstep(0.45, 1.0, t))
    }
}

/// Distance (m) from a point to the nearest row.
pub(super) fn row_distance(rows: &[BraidRow], point: Vec3) -> f64 {
    let offset = sub(point, HEAD_CENTER);
    let [dx, dy, dz] = offset;
    let theta = atan2(dz, dy);
    let lambda = atan2(dx, (dy * dy + dz * dz).sqrt());
    let radius = length(offset);
    rows.iter()
        .map(|row| {
            let t = ((row.front - theta) / (row.front - row.back)).clamp(0.0, 1.0);
            (lambda - row.lambda_at(t)).abs() * radius
        })
        .fold(f64::INFINITY, f64::min)
}

/// Row nearest to a point, how far along it (0..1) and the angle to it.
fn nearest_row(rows: &[BraidRow], point: Vec3) -> Option<(&BraidRow, f64, f64)> {
    let [dx, dy, dz] = sub(point, HEAD_CENTER);
    let theta = atan2(dz, dy);
    let lambda = atan2(dx, (dy * dy + dz * dz).sqrt());
    rows.iter()
        .map(|row| {
            let t = (row.front - theta) / (row.front - row.back);
            (row, t, row.lambda_at(t.clamp(0.0, 1.0)) - lambda)
        })
        .filter(|(_, t, _)| (0.0..0.97).contains(t))
        .min_by(|a, b| a.2.abs().total_cmp(&b.2.abs()))
}

impl Stylist<'_> {
    /// Hairs pulled tight over the scalp from both sides into each row.
    pub(super) fn pull_to_rows(&self, strands: &mut StrandBuilder, chance: f64) {
        const STEPS: usize = 4;
        for (slot, root) in self.growth.roots.iter().enumerate() {
            let random = |k: u32| hash_unit(self.seed, slot as u32, self.salt ^ k);
            if self.above(root) < 1.0 || random(21) > chance {
                continue;
            }
            let Some((row, t, gap)) = nearest_row(&self.rows, root.position) else {
                continue;
            };
            let (origin, _) = self.root_frame(root);
            let start = sub(origin, HEAD_CENTER);
            let radius = length(start);
            // The parting between two rows stays clean.
            let away = gap.abs() * radius;
            if away < row.half_width * 0.4 || away > 0.012 {
                continue;
            }
            let theta = atan2(start[2], start[1]);
            let lambda = atan2(start[0], start[1].hypot(start[2]));
            // They reach the braid a little further back.
            let (turn, reach) = (0.05 + 0.06 * random(22), gap * lerp(0.82, 1.0, random(23)));
            let points: [Vec3; STEPS + 1] = std::array::from_fn(|p| {
                let u = p as f64 / STEPS as f64;
                let (theta, lambda) = (theta - turn * u * u, lambda + reach * u);
                let normal = [
                    lambda.sin(),
                    theta.cos() * lambda.cos(),
                    theta.sin() * lambda.cos(),
                ];
                let surface = self.map.radius(&self.map.lookup(normal), 1.0, false);
                let rise = 0.000_15 + row.half_width * 0.4 * smoothstep(0.45, 1.0, u);
                match p {
                    0 => origin,
                    _ => add(HEAD_CENTER, scale(normal, surface + rise)),
                }
            });
            let look = StrandLook {
                root: root.vertex(),
                random: random(24),
                kind: KIND_BRAID,
                half_width: 0.000_032
                    * (0.8 + 0.4 * random(25))
                    * smoothstep(-0.02, 0.05, t).max(0.5),
                taper: Taper::Quadratic(0.3),
                shade: [0.75, 0.6 + 0.25 * random(26)],
            };
            strands.add(false, &points, look, None);
        }
    }

    /// Strands coiled as flattened spirals around the bun.
    pub(super) fn wrap_bun(
        &self,
        strands: &mut StrandBuilder,
        wrap: &BunWrap,
        bun: &Bun,
        detail: Detail,
    ) {
        const POINTS: usize = 21;
        let reduced = (wrap.strands as f64 * REDUCED_FRACTION).round() as usize;
        let axis = bun.normal;
        let e1 = normalize_or([-axis[2], 0.0, axis[0]], [0.0; 3]);
        let e2 = cross(axis, e1);
        for index in 0..if detail == Detail::Reduced {
            reduced
        } else {
            wrap.strands
        } {
            let random = |k: u32| hash_unit(self.seed, index as u32, self.salt ^ k);
            let turns = wrap.turns * (0.7 + 0.6 * random(11));
            let start = random(12) * TAU;
            let layer = random(13);
            let tilt = (random(14) - 0.5) * 0.9;
            let crown = 0.25 + 0.2 * random(15);
            let points: [Vec3; POINTS] = std::array::from_fn(|p| {
                let t = p as f64 / (POINTS - 1) as f64;
                let angle = start + t * turns * TAU;
                let polar = lerp(1.35, crown, t) + tilt * (angle * 0.5).sin();
                let radius =
                    bun.radius * (0.99 + 0.12 * layer) * (1.0 + 0.04 * (angle * 3.0 + start).sin());
                let (sin, cos) = polar.sin_cos();
                let around = add(scale(e1, angle.cos() * sin), scale(e2, angle.sin() * sin));
                let mut offset = scale(add(around, scale(axis, cos * 0.9)), radius);
                offset[1] *= 0.9;
                let mut point = add(bun.center, offset);
                self.map.keep_outside(&mut point, 1.0, 0.0005, false);
                point
            });
            let visibility = 0.72 + 0.28 * layer;
            let look = StrandLook {
                root: bun.root,
                random: random(17),
                kind: KIND_BUN,
                half_width: self.groom.width / 1000.0 * (0.8 + 0.4 * random(16)),
                taper: Taper::Quadratic(0.3),
                shade: [visibility; 2],
            };
            strands.add(index < reduced, &points, look, None);
        }
    }

    /// Three-strand plaits along each row, hanging free below the nape.
    pub(super) fn braid(&self, strands: &mut StrandBuilder, braids: &Braids, detail: Detail) {
        const SAMPLES: usize = 96;
        let reduced = ((braids.fibers as f64 * REDUCED_FRACTION + 0.5).round() as usize).max(3);
        let fibers = if detail == Detail::Reduced {
            reduced
        } else {
            braids.fibers
        };
        for (row_index, row) in self.rows.iter().enumerate() {
            let path: Vec<(Vec3, Vec3)> = (0..SAMPLES)
                .map(|k| {
                    let t = k as f64 / (SAMPLES - 1) as f64;
                    let (theta, lambda) = (lerp(row.front, row.back, t), row.lambda_at(t));
                    let normal = [
                        lambda.sin(),
                        theta.cos() * lambda.cos(),
                        theta.sin() * lambda.cos(),
                    ];
                    let surface = self.map.radius(&self.map.lookup(normal), 1.0, false);
                    let radius = surface + row.half_width * if braids.loose { 0.32 } else { 0.55 };
                    (add(HEAD_CENTER, scale(normal, radius)), normal)
                })
                .collect();
            let path_length: f64 = path
                .windows(2)
                .map(|pair| length(sub(pair[1].0, pair[0].0)))
                .sum();
            let total = path_length + row.tail;
            // Points for each turn of the plait: with few it looks like a net.
            let (turn, most) = if braids.loose { (9.0, 400) } else { (5.0, 220) };
            let count = ((total / (row.period / turn)).ceil() as usize + 1).min(most);
            let root = self.nearest_vertex(path[0].0);

            // Center, up and tangent of the row at each point.
            let frames: Vec<(f64, Vec3, Vec3, Vec3)> = (0..count)
                .map(|p| {
                    let s = p as f64 / (count - 1) as f64 * total;
                    if s <= path_length {
                        let f = s / path_length * (SAMPLES - 1) as f64;
                        let k = (f as usize).min(SAMPLES - 2);
                        let (a, b) = (path[k].0, path[k + 1].0);
                        (s, lerp3(a, b, f - k as f64), path[k].1, sub(b, a))
                    } else if !braids.loose {
                        let down = [0.0, -1.0, -0.12];
                        let center = add(path[SAMPLES - 1].0, scale(down, s - path_length));
                        (s, center, [0.0, 0.0, -1.0], down)
                    } else {
                        // From the way it leaves the nape, a free end soon
                        // hangs down, each a little to a side of its own.
                        let [aside, back, bend] = row.fall;
                        let way = s - path_length;
                        let end = path[SAMPLES - 1].0;
                        let leave = normalize_or(sub(end, path[SAMPLES - 2].0), [0.0, -1.0, 0.0]);
                        let loose = way / row.tail.max(1e-6);
                        let sway = [
                            0.010 * aside * loose + 0.006 * bend * (loose * 4.2).sin(),
                            0.0,
                            0.008 * back * loose - 0.10 * way,
                        ];
                        let turned = 0.016 * (1.0 - (-way / 0.016).exp());
                        let center = add(
                            add(end, scale(leave, turned)),
                            add([0.0, turned - way, 0.0], sway),
                        );
                        let down = [
                            (0.010 * aside + 0.0252 * bend * (loose * 4.2).cos())
                                / row.tail.max(1e-6),
                            -1.0,
                            -0.12,
                        ];
                        (s, center, [0.0, 0.0, -1.0], down)
                    }
                })
                .collect();
            for bundle in 0..3 {
                for fiber in 0..fibers {
                    let index = ((row_index * 3 + bundle) * 64 + fiber) as u32;
                    let random = |k: u32| hash_unit(self.seed, index, self.salt ^ k);
                    let (sin, cos) = (random(7) * TAU).sin_cos();
                    let spread =
                        random(8).sqrt() * row.half_width * if braids.loose { 0.46 } else { 0.34 };
                    let points: Vec<Vec3> = frames
                        .iter()
                        .map(|&(s, center, up, tangent)| {
                            let tangent = normalize_or(tangent, [0.0; 3]);
                            let side = normalize_or(cross(tangent, up), [0.0; 3]);
                            let grow = smoothstep(0.0, 0.045, s)
                                * (1.0 - 0.35 * smoothstep(path_length, total, s));
                            let weave =
                                s / row.period * TAU + row.phase + bundle as f64 * (TAU / 3.0);
                            let across = (weave.sin() * row.half_width * 0.55 + cos * spread)
                                * lerp(0.35, 1.0, grow);
                            let rise = ((2.0 * weave).sin() * row.half_width * 0.28 + sin * spread)
                                * lerp(0.3, 1.0, grow);
                            let mut point = add(center, add(scale(side, across), scale(up, rise)));
                            self.map.keep_outside(&mut point, 1.0, 0.0004, false);
                            point
                        })
                        .collect();
                    let look = StrandLook {
                        root,
                        random: random(10),
                        kind: KIND_BRAID,
                        half_width: self.groom.width / 1000.0
                            * if braids.loose { 1.7 } else { 1.4 }
                            * (0.8 + 0.4 * random(9)),
                        taper: Taper::Blunt,
                        shade: [0.66 + 0.3 * random(11); 2],
                    };
                    strands.add(fiber < reduced, &points, look, None);
                }
            }
        }
    }

    fn nearest_vertex(&self, point: Vec3) -> u32 {
        let gap = |vertex: u32| length(sub(wide(self.head.positions[vertex as usize]), point));
        self.growth
            .roots
            .iter()
            .step_by(7)
            .map(|root| root.corners[0])
            .min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
            .expect("the scalp has roots")
    }
}
