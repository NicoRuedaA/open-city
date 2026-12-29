//! Closed locks: locs, two-strand twists and box braids; and tied hair:
//! ponytails and plaits.

use std::f64::consts::{PI, TAU};

use super::collision::{CLEARANCE, HEAD_CENTER, NECK_AXIS};
use super::groom::{Cord, Cords, Tail};
use super::{KIND_BRAID, KIND_SCALP, Stylist};
use crate::math::{
    Vec3, add, cross, dot, length, lerp, lerp3, normalize_or, scale, smoothstep, sub, wide,
};
use crate::mesh::{Detail, REDUCED_FRACTION, StrandBuilder, StrandLook, Taper};
use crate::outfit::Bun;
use crate::random::{hash_unit, value_noise};

/// A path with a cross-section: how far along (m), center, and two directions
/// across it that turn as little as possible.
struct Frame {
    way: f64,
    center: Vec3,
    across: Vec3,
    out: Vec3,
}

/// Evenly spaced frames along a smooth curve through `points`.
fn frames(points: &[Vec3], step: f64) -> Vec<Frame> {
    let last = points.len() - 1;
    // Catmull-Rom between the points.
    let at = |k: usize, t: f64| {
        let p = |i: isize| points[(k as isize + i).clamp(0, last as isize) as usize];
        let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
        [0, 1, 2].map(|i| {
            0.5 * (2.0 * b[i]
                + (c[i] - a[i]) * t
                + (2.0 * a[i] - 5.0 * b[i] + 4.0 * c[i] - d[i]) * t * t
                + (3.0 * b[i] - a[i] - 3.0 * c[i] + d[i]) * t * t * t)
        })
    };
    let fine: Vec<Vec3> = (0..last)
        .flat_map(|k| (0..4).map(move |i| (k, f64::from(i) / 4.0)))
        .map(|(k, t)| at(k, t))
        .chain([points[last]])
        .collect();
    let mut ways = vec![0.0];
    for pair in fine.windows(2) {
        ways.push(ways[ways.len() - 1] + length(sub(pair[1], pair[0])));
    }
    let total = ways[ways.len() - 1];
    let count = ((total / step).ceil() as usize).max(2);
    let mut segment = 0;
    let centers: Vec<Vec3> = (0..=count)
        .map(|k| {
            let way = total * k as f64 / count as f64;
            while segment + 2 < ways.len() && ways[segment + 1] < way {
                segment += 1;
            }
            let long = (ways[segment + 1] - ways[segment]).max(1e-9);
            let t = ((way - ways[segment]) / long).clamp(0.0, 1.0);
            lerp3(fine[segment], fine[segment + 1], t)
        })
        .collect();
    let mut out = normalize_or(sub(centers[0], HEAD_CENTER), [0.0, 1.0, 0.0]);
    (0..=count)
        .map(|k| {
            let along = sub(centers[(k + 1).min(count)], centers[k.saturating_sub(1)]);
            let along = normalize_or(along, [0.0, -1.0, 0.0]);
            let flat = sub(out, scale(along, dot(out, along)));
            out = normalize_or(flat, normalize_or(cross(along, [1.0, 0.0, 0.0]), out));
            Frame {
                way: total * k as f64 / count as f64,
                center: centers[k],
                across: cross(along, out),
                out,
            }
        })
        .collect()
}

/// Share of the length of a [`Cord::Tress`] where it is bound.
const TIED_AT: f64 = 0.86;

/// How the hairs of a cord lie.
struct Rope {
    cord: Cord,
    half_width: f64,
    /// Length (m) of one turn.
    period: f64,
    phase: f64,
    fibers: usize,
    /// Half-width (m) of a fiber.
    fiber: f64,
    /// Width left at the end, compared with the start.
    end: f64,
    /// Lengths (m) at the start over which it gets to its width.
    grows: f64,
    root: u32,
    salt: u32,
    /// Whether it stays behind the ear.
    behind: bool,
}

impl Stylist<'_> {
    /// Where the hairs of a rope go along its frames.
    fn rope(&self, strands: &mut StrandBuilder, frames: &[Frame], rope: &Rope, detail: Detail) {
        let total = frames[frames.len() - 1].way;
        let bundles = match rope.cord {
            Cord::Loc => 1,
            Cord::Twist => 2,
            Cord::Plait | Cord::Tress => 3,
        };
        let reduced = ((rope.fibers as f64 * REDUCED_FRACTION).round() as usize).max(3);
        let fibers = match detail {
            Detail::Full => rope.fibers,
            Detail::Reduced => reduced,
        };
        for bundle in 0..bundles {
            for fiber in 0..fibers {
                let index = (bundle * 512 + fiber) as u32;
                let random = |k: u32| hash_unit(rope.salt, index, self.salt ^ k);
                let turn = match rope.cord {
                    // More in the middle of the flat side than a circle has.
                    Cord::Tress if fiber % 2 == 0 => {
                        let half_turn = (1.0 - 2.0 * (2.0 * random(61)).fract()).acos();
                        if random(61) < 0.5 {
                            half_turn
                        } else {
                            -half_turn
                        }
                    }
                    _ => random(61) * TAU,
                };
                // Most hairs are where they can be seen.
                let inside = random(62).powf(0.35);
                let lumps = random(66) * 40.0;
                // Some hairs work loose, and none end at the same place.
                let loose = if random(67) < 0.07 { random(68) } else { 0.0 };
                let kept = match rope.cord {
                    Cord::Tress => {
                        let long = lerp(TIED_AT + 0.05, 1.0, random(69).sqrt());
                        ((frames.len() as f64 * long) as usize).clamp(3, frames.len())
                    }
                    _ => frames.len(),
                };
                let points: Vec<Vec3> = frames[..kept]
                    .iter()
                    .map(|frame| {
                        let way = frame.way;
                        let grown = lerp(0.55, 1.0, smoothstep(0.0, rope.grows, way));
                        let thin = lerp(1.0, rope.end, smoothstep(0.35, 1.0, way / total));
                        let half = rope.half_width * grown * thin;
                        let round = way / rope.period * TAU + rope.phase;
                        let (across, out) = match rope.cord {
                            Cord::Loc => {
                                // Matted: uneven, with hairs that wander around it.
                                let place = [way * 90.0 + rope.phase * 9.0, lumps * 0.2, 3.0];
                                let lump = 0.84 + 0.32 * value_noise(place, rope.salt);
                                let wander = value_noise([way * 160.0, lumps, 7.0], rope.salt);
                                let angle = turn + 0.35 * round + 2.4 * (wander - 0.5);
                                let radius = half * inside * lump;
                                (angle.cos() * radius, angle.sin() * radius)
                            }
                            Cord::Twist => {
                                let middle = round + bundle as f64 * PI;
                                let own = turn + 1.2 * round;
                                let radius = half * 0.52 * inside;
                                (
                                    middle.cos() * half * 0.5 + own.cos() * radius,
                                    middle.sin() * half * 0.5 + own.sin() * radius,
                                )
                            }
                            Cord::Plait => {
                                let weave = round + bundle as f64 * (TAU / 3.0);
                                let radius = half * 0.44 * inside;
                                (
                                    weave.sin() * half * 0.56 + turn.cos() * radius,
                                    (2.0 * weave).sin() * half * 0.28 + turn.sin() * radius,
                                )
                            }
                            Cord::Tress => {
                                let weave = round + bundle as f64 * (TAU / 3.0);
                                let place = [way * 34.0, bundle as f64 * 5.0, 1.0];
                                let lump = 0.88 + 0.24 * value_noise(place, rope.salt);
                                // The band draws the strands together, and
                                // they open again under it.
                                let u = way / total;
                                let free = 1.0 - smoothstep(TIED_AT - 0.07, TIED_AT, u);
                                let tuft = 0.30 + 0.32 * smoothstep(TIED_AT, TIED_AT + 0.09, u)
                                    - 0.22 * smoothstep(TIED_AT + 0.09, 1.0, u);
                                let wander = value_noise([way * 60.0, lumps, 5.0], rope.salt);
                                let own = turn + 0.12 * round;
                                let radius = inside * lump + loose * (0.25 + 0.6 * wander);
                                // Flat strands, that lie on each other where
                                // they cross.
                                let (wide, thick) =
                                    (lerp(tuft, 0.45, free), lerp(tuft, 0.27, free));
                                (
                                    half * (weave.sin() * 0.55 * free + own.cos() * radius * wide),
                                    half * ((2.0 * weave).sin() * 0.29 * free
                                        + own.sin() * radius * thick),
                                )
                            }
                        };
                        let mut point = add(
                            frame.center,
                            add(scale(frame.across, across), scale(frame.out, out)),
                        );
                        self.map.keep_outside(&mut point, 1.0, 0.0004, rope.behind);
                        point
                    })
                    .collect();
                let look = StrandLook {
                    root: rope.root,
                    random: random(63),
                    kind: KIND_BRAID,
                    half_width: rope.fiber * (0.75 + 0.5 * random(64)),
                    taper: match rope.cord {
                        Cord::Tress => Taper::Quadratic(0.45),
                        _ => Taper::Blunt,
                    },
                    shade: [0.5 + 0.45 * inside * (0.7 + 0.3 * random(65)); 2],
                };
                strands.add_placed(fiber < reduced, &points, look, None);
            }
        }
    }

    /// Locs, twists or box braids from a grid of partings.
    pub(super) fn cords(&self, strands: &mut StrandBuilder, cords: &Cords, detail: Detail) {
        let own: Vec<&super::Root> = (self.growth.roots.iter())
            .filter(|root| self.above(root) > 3.0 && self.density(root) > 0.2)
            .collect();
        let bases = super::spaced(own.iter().map(|root| root.position), cords.spacing);
        let mut places = Vec::with_capacity(bases.len());
        for (number, &base) in bases.iter().enumerate() {
            let root = own[base];
            let random = |k: u32| hash_unit(self.seed, number as u32, self.salt ^ k);
            // Shorter ones would stand on their ends.
            let long = self.cut_length(root, cords.length).max(34.0) * lerp(0.82, 1.12, random(71));
            // Those at the forehead are the shortest that do not fall on it.
            let index = 0x4_0000 + number as u32;
            let guide =
                self.grow_from(root, index, long * self.style.length_scale.clamp(0.8, 1.25));
            let kept = guide.length.min(guide.cut * 0.96);
            let step = guide.length / (guide.points.len() - 1) as f64;
            let mut count = ((kept / step).floor() as usize + 1).clamp(2, guide.points.len());
            if let Some(hem) = cords.hem {
                let longer = self.style.length_scale.clamp(0.7, 1.3) - 1.0;
                let hem = hem - 0.09 * longer + 0.045 * (random(75) - 0.35);
                let ends = |point: &[f32; 3]| f64::from(point[1]) < hem;
                count = count.min(guide.points.iter().position(ends).unwrap_or(count).max(4));
            }
            let mut path: Vec<Vec3> = guide.points[..count].iter().map(|&p| wide(p)).collect();
            super::smooth(&mut path);
            let half = cords.half_width_mm / 1000.0 * lerp(0.85, 1.15, random(72));
            // The cord lies on the scalp, not in it.
            let raised = path.iter().enumerate().map(|(k, &point)| {
                let mut point = point;
                let rest = half * if k == 0 { 0.2 } else { 0.8 };
                self.map.keep_outside(&mut point, 1.0, rest, guide.behind);
                self.shoulders_hold(&mut point, half, guide.behind);
                point
            });
            let mut path: Vec<Vec3> = raised.collect();
            if let Some(cover) = self.head.cover {
                let Some(out) = cover.lead_out(&path) else {
                    continue;
                };
                path = out;
            }
            let period = cords.period_mm / 1000.0 * lerp(0.9, 1.1, random(73));
            let step = match cords.cord {
                Cord::Loc => 0.0055,
                Cord::Twist => period / 9.0,
                Cord::Plait | Cord::Tress => period / 7.0,
            };
            let rope = Rope {
                cord: cords.cord,
                half_width: half,
                period,
                phase: random(74) * TAU,
                fibers: cords.fibers,
                fiber: cords.fiber_mm / 1000.0,
                end: cords.end,
                grows: 0.006,
                root: root.vertex(),
                salt: self.seed ^ (number as u32).wrapping_mul(0x9e37_79b1),
                behind: guide.behind,
            };
            self.rope(strands, &frames(&path, step), &rope, detail);
            places.push((root.position, path[1.min(path.len() - 1)]));
        }
        if detail == Detail::Full {
            self.pull_to_cords(strands, &places, cords.spacing);
        }
    }

    /// Hairs pulled over the scalp into the nearest cord, with clean partings
    /// between them.
    fn pull_to_cords(&self, strands: &mut StrandBuilder, places: &[(Vec3, Vec3)], spacing: f64) {
        const STEPS: usize = 3;
        for (slot, root) in self.growth.roots.iter().enumerate() {
            let random = |k: u32| hash_unit(self.seed, slot as u32, self.salt ^ k);
            if self.above(root) < 1.0 || random(81) > 0.75 * self.crown(root.position) {
                continue;
            }
            let mut gaps = [(f64::INFINITY, 0), (f64::INFINITY, 0)];
            for (k, (place, _)) in places.iter().enumerate() {
                let gap = length(sub(*place, root.position));
                if gap < gaps[0].0 {
                    gaps = [(gap, k), gaps[0]];
                } else if gap < gaps[1].0 {
                    gaps[1] = (gap, k);
                }
            }
            let (gap, nearest) = gaps[0];
            if gap > spacing || gaps[1].0 - gap < 0.0011 {
                continue;
            }
            let (origin, _) = self.root_frame(root);
            let end = lerp3(origin, places[nearest].1, 0.92);
            let points: [Vec3; STEPS + 1] = std::array::from_fn(|p| {
                let t = p as f64 / STEPS as f64;
                let mut point = lerp3(origin, end, t);
                if p > 0 {
                    self.map
                        .keep_outside(&mut point, t, 0.0003 + 0.0016 * t * t, false);
                }
                point
            });
            let look = StrandLook {
                root: root.vertex(),
                random: random(82),
                kind: KIND_BRAID,
                half_width: 0.000_036 * (0.8 + 0.4 * random(83)),
                taper: Taper::Quadratic(0.3),
                shade: [0.75, 0.55 + 0.25 * random(84)],
            };
            strands.add(false, &points, look, None);
        }
    }

    /// Keep a point over the shoulders and out of the neck.
    fn shoulders_hold(&self, point: &mut Vec3, room: f64, behind: bool) {
        if let Some(neck) = &self.neck
            && point[1] < 0.28
        {
            neck[usize::from(behind)].keep_outside(point, room);
        }
        if let Some(shoulders) = &self.shoulders
            && point[1] < 0.26
        {
            let top = shoulders.height(point[0], point[2]);
            if top > 0.0 && point[1] < top + room {
                point[1] = top + room;
            }
        }
    }

    /// Way of a tail or plait from its tie, down over the back or the front.
    fn hanging(&self, knot: &Bun, tail: &Tail, room: f64) -> Vec<Vec3> {
        const STEP: f64 = 0.007;
        let total = tail.length_mm / 1000.0 * self.style.length_scale.clamp(0.75, 1.3);
        let side = if knot.center[0].abs() < 0.02 {
            0.0
        } else {
            knot.center[0].signum()
        };
        // A hat leaves no way up.
        let cover = self.head.cover.filter(|cover| !cover.is_open());
        let rises = if cover.is_some() { -0.4 } else { tail.rises };
        let out = normalize_or(add(knot.normal, [0.0, rises, 0.0]), [0.0, 0.0, -1.0]);
        let mut point = cover.map_or(knot.center, |cover| cover.under(knot.center));
        let mut heading = out;
        let mut path = vec![point];
        let random = |k: u32| hash_unit(self.seed, 77, self.salt ^ k) - 0.5;
        // Plaits at the sides come to the front.
        let aside = [0.25 * side + 0.12 * random(1), 0.0, 0.9 * side.abs()];
        for k in 1..=(total / STEP) as usize {
            let way = k as f64 * STEP;
            let falls = tail.falls * smoothstep(0.0, 0.03, way);
            heading = add(heading, scale([0.0, -1.0, 0.0], falls));
            if side != 0.0 && (0.17..0.25).contains(&point[1]) {
                heading = add(heading, scale(aside, 0.10));
            }
            heading = normalize_or(heading, [0.0, -1.0, 0.0]);
            let before = point;
            point = add(point, scale(heading, STEP));
            if let Some(cover) = cover {
                point = cover.under(point);
            }
            let own = room * smoothstep(0.0, 0.05, way);
            self.map
                .keep_outside(&mut point, 1.0, CLEARANCE + own, false);
            if let Some(neck) = &self.neck {
                neck[0].keep_outside(&mut point, own);
            }
            let mut resting = false;
            if let Some(shoulders) = &self.shoulders {
                let top = shoulders.height(point[0], point[2]);
                if top > 0.0 && point[1] < top + own {
                    point[1] = top + own;
                    resting = true;
                }
            }
            heading = normalize_or(sub(point, before), heading);
            if resting && let Some(shoulders) = &self.shoulders {
                heading = super::slide(shoulders, point, heading);
                if side != 0.0 {
                    heading = normalize_or(add(heading, scale(aside, 0.5)), heading);
                }
            }
            path.push(point);
        }
        for _ in 0..2 {
            super::smooth(&mut path);
        }
        path
    }

    /// Loose or plaited hair that hangs from each tie.
    pub(super) fn tails(&self, strands: &mut StrandBuilder, tail: &Tail, detail: Detail) {
        for (number, knot) in self.head.knots.iter().flatten().enumerate() {
            let half = tail.half_width_mm / 1000.0;
            let path = self.hanging(knot, tail, half * 0.75);
            let salt = self.seed ^ (number as u32 + 1).wrapping_mul(0x85eb_ca77);
            if tail.plaited {
                let period = half * 5.0;
                let rope = Rope {
                    cord: Cord::Tress,
                    half_width: half,
                    period,
                    phase: number as f64 * PI,
                    fibers: tail.strands,
                    fiber: self.groom.width / 1000.0 * 2.1,
                    end: 0.72,
                    grows: 0.02,
                    root: knot.root,
                    salt,
                    behind: false,
                };
                self.rope(strands, &frames(&path, period / 20.0), &rope, detail);
            } else {
                self.loose_tail(strands, tail, &frames(&path, 0.009), knot, salt, detail);
            }
        }
    }

    fn loose_tail(
        &self,
        strands: &mut StrandBuilder,
        tail: &Tail,
        frames: &[Frame],
        knot: &Bun,
        salt: u32,
        detail: Detail,
    ) {
        let half = tail.half_width_mm / 1000.0;
        let reduced = (tail.strands as f64 * REDUCED_FRACTION).round() as usize;
        let count = match detail {
            Detail::Full => tail.strands,
            Detail::Reduced => reduced,
        };
        let total = frames[frames.len() - 1].way;
        let waviness = self.style.waviness;
        for index in 0..count {
            let random = |k: u32| hash_unit(salt, index as u32, self.salt ^ k);
            let turn = random(91) * TAU;
            let inside = random(92).sqrt();
            // Locks of about thirty strands move and end together.
            let lock = (turn / TAU * 14.0) as u32 * 3 + (inside * 3.0) as u32;
            let shared = |k: u32| hash_unit(salt, lock, self.salt ^ k ^ 0x5151);
            let long = lerp(0.72, 1.0, shared(1)) * lerp(0.86, 1.0, random(93));
            let kept = ((frames.len() as f64 * long) as usize).clamp(3, frames.len());
            let wave = lerp(0.0012, 0.0085, waviness) * (0.6 + 0.8 * shared(2));
            let length_of_wave = lerp(0.13, 0.062, waviness) * (0.85 + 0.3 * shared(3));
            let phase = TAU * (shared(4) + 0.08 * random(94));
            let stray = (random(95) - 0.5) * 2.0 * self.groom.frizz / 1000.0;
            let mut points: Vec<Vec3> = frames[..kept]
                .iter()
                .map(|frame| {
                    let way = frame.way / total;
                    // Bound at the tie, full below it and thin at the end.
                    let full = lerp(0.36, 1.0, smoothstep(0.0, 0.22, way))
                        * lerp(1.0, 0.5, smoothstep(0.45, 1.0, way));
                    let radius = half * full * inside;
                    let swing = wave * smoothstep(0.02, 0.09, frame.way);
                    let angle = phase + frame.way / length_of_wave * TAU;
                    let across = turn.cos() * radius + swing * angle.sin() + stray * way * way;
                    // Flatter against the back than wide.
                    let out = turn.sin() * radius * 0.85 + 0.6 * swing * angle.cos();
                    let mut point = add(
                        frame.center,
                        add(scale(frame.across, across), scale(frame.out, out)),
                    );
                    self.map.keep_outside(&mut point, 1.0, CLEARANCE, false);
                    self.shoulders_hold(&mut point, 0.002, false);
                    point
                })
                .collect();
            super::smooth(&mut points);
            let depth = lerp(0.5, 1.0, inside);
            let look = StrandLook {
                root: knot.root,
                // The highest values take the dye: every lock, or some.
                random: if self.style.streaked && shared(6) > 0.34 {
                    0.7 * random(96)
                } else {
                    0.72 + 0.28 * random(96)
                },
                kind: KIND_SCALP,
                half_width: self.groom.width / 1000.0 * (0.7 + 0.5 * random(97)),
                taper: Taper::Quadratic(0.75),
                shade: [0.55 * depth + 0.3, 0.45 + 0.55 * depth],
            };
            let boost = vec![0.35f32; points.len()];
            strands.add_placed(index < reduced, &points, look, Some(&boost));
        }
    }

    /// The tie that a root is combed to.
    pub(super) fn knot(&self, side: f64) -> Option<&Bun> {
        let [first, second] = &self.head.knots;
        match second {
            Some(left) if side > 0.0 => Some(left),
            _ => first.as_ref(),
        }
    }

    /// Whether hair at a place of the head is tied up when only the upper half is.
    pub(super) fn gathered(&self, [x, y, z]: Vec3) -> bool {
        // From over the ears up to the crown.
        y > 0.352 - 0.10 * (z - NECK_AXIS[1]).min(0.0) - 0.05 * x.abs()
    }
}
