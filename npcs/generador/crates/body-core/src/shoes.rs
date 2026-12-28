//! Boots and sneakers, modelled in pieces on the foot of every player: the
//! upper is a set of rings around the foot, like on a last, that turn from the
//! opening at the ankle over the heel towards the toes. Sole, studs, tongue and
//! laces follow its shape.

use crate::math::{Vec3, add, cross, dot, length, lerp, scale, smoothstep, sub};

/// Vertices of a ring.
const AROUND: usize = 64;
/// Rings from the opening to under the ankle, and from there to the toes.
const TURNING: usize = 16;
const AHEAD: usize = 44;
const RINGS: usize = TURNING + AHEAD;
/// Corners of the outline of a sole.
const OUTLINE: usize = 96;

/// Ways to make a shoe.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Make {
    /// Football boot: thin leather on a plate with studs.
    Boot,
    /// Low sneaker on a flat rubber cup.
    Court,
    /// Sports shoe on a thick sculpted midsole.
    Runner,
}

/// Pieces of a shoe, as they are told apart in `mesh.frag`. The upper is what
/// lies under the first one: its value is how much of the tongue there is.
pub mod piece {
    pub const SOLE: f64 = 1.0;
    pub const LACE: f64 = 2.0;
    pub const TONGUE: f64 = 3.0;
    pub const STUD: f64 = 4.0;
}

/// What a shoe is like. Lengths in meters.
#[derive(Clone, Copy)]
pub struct Last {
    pub make: Make,
    /// Height of the opening over the ground.
    pub opening: f64,
    /// Thickness under the foot, with studs, and around it.
    pub sole: f64,
    pub upper: f64,
    /// Thickness of the padding around the opening.
    pub padding: f64,
    /// How far the edge of the sole stands out.
    pub edge: f64,
    /// Height of the edge of the sole at heel, middle and toe.
    pub wall: [f64; 3],
    /// How far the tip is off the ground.
    pub spring: f64,
    /// Room ahead of the toes.
    pub room: f64,
    /// Crossings of the laces, and how far (0 to 1) they go towards the toes.
    pub laces: (usize, f64),
}

impl Last {
    pub const BOOT: Self = Self {
        make: Make::Boot,
        opening: 0.080,
        sole: 0.015,
        upper: 0.0045,
        padding: 0.0015,
        edge: 0.0005,
        wall: [0.007, 0.002, 0.004],
        spring: 0.005,
        room: 0.007,
        laces: (5, 0.52),
    };
    pub const COURT: Self = Self {
        make: Make::Court,
        opening: 0.084,
        sole: 0.017,
        upper: 0.006,
        padding: 0.0035,
        edge: 0.0035,
        wall: [0.013, 0.010, 0.013],
        spring: 0.004,
        room: 0.010,
        laces: (5, 0.50),
    };
    pub const RUNNER: Self = Self {
        make: Make::Runner,
        opening: 0.086,
        sole: 0.022,
        upper: 0.0055,
        padding: 0.004,
        edge: 0.0045,
        wall: [0.021, 0.012, 0.006],
        spring: 0.010,
        room: 0.010,
        laces: (6, 0.52),
    };
    /// Sneaker of canvas over the ankle.
    pub const HIGH: Self = Self {
        opening: 0.122,
        padding: 0.0025,
        laces: (7, 0.56),
        ..Self::COURT
    };
    /// Leather boot over the ankle, on a sole with a heel.
    pub const ANKLE: Self = Self {
        opening: 0.128,
        sole: 0.024,
        upper: 0.006,
        padding: 0.002,
        edge: 0.003,
        wall: [0.004, -0.001, 0.002],
        laces: (6, 0.50),
        ..Self::COURT
    };
}

pub struct Shoe {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// From heel (0) to toe (1), and height over the ground.
    pub places: Vec<[f64; 2]>,
    /// Way to the side from the middle of the foot.
    pub sides: Vec<f64>,
    /// What it is a part of, see [`piece`].
    pub pieces: Vec<f64>,
}

/// Convex outline of points, counterclockwise.
pub(crate) fn hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let half = |points: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut line: Vec<[f64; 2]> = Vec::new();
        for point in points {
            while line.len() > 1 && turn(line[line.len() - 2], line[line.len() - 1], point) <= 0.0 {
                line.pop();
            }
            line.push(point);
        }
        line.pop();
        line
    };
    let mut outline = half(&mut points.iter().copied());
    outline.extend(half(&mut points.iter().rev().copied()));
    outline
}

/// Distance from the origin to the outline in some direction.
pub(crate) fn reach(outline: &[[f64; 2]], direction: [f64; 2]) -> f64 {
    let mut far = 0.0f64;
    for (k, &a) in outline.iter().enumerate() {
        let b = outline[(k + 1) % outline.len()];
        let edge = [b[0] - a[0], b[1] - a[1]];
        let across = direction[0] * edge[1] - direction[1] * edge[0];
        if across.abs() < 1e-12 {
            continue;
        }
        let way = (a[0] * edge[1] - a[1] * edge[0]) / across;
        let along = (a[0] * direction[1] - a[1] * direction[0]) / across;
        if way > far && (-1e-9..=1.0 + 1e-9).contains(&along) {
            far = way;
        }
    }
    far
}

impl Shoe {
    /// The first points are the rings of the upper, from the opening on.
    pub const UPPER: usize = RINGS * AROUND;
    pub const OPENING: usize = AROUND;
}

/// The surface of the upper, in the coordinates of the foot: side, height and
/// length.
struct Upper {
    rings: Vec<[Vec3; AROUND]>,
}

impl Upper {
    /// The place some way around the shoe from its ridge, at some length, and
    /// the way out there.
    fn over_the_instep(&self, way: f64, around: f64) -> (Vec3, Vec3) {
        let ahead = &self.rings[TURNING..];
        let after = ahead
            .iter()
            .position(|ring| ring[0][2] >= way)
            .unwrap_or(AHEAD - 1)
            .max(1);
        let (from, to) = (ahead[after - 1][0][2], ahead[after][0][2]);
        let t = ((way - from) / (to - from)).clamp(0.0, 1.0);
        let at = |k: usize| lerp(ahead[after - 1][k % AROUND], ahead[after][k % AROUND], t);
        let step: isize = if around < 0.0 { -1 } else { 1 };
        let (mut k, mut left) = ((AROUND / 2) as isize, around.abs());
        // The rings count from below, so their sides lie the other way round.
        let step = -step;
        loop {
            let (a, b) = (at(k as usize), at((k + step) as usize));
            let long = length(sub(b, a));
            if left <= long || (k - (AROUND / 2) as isize).abs() > (AROUND / 3) as isize {
                let point = lerp(a, b, (left / long).min(1.0));
                let beside = scale(sub(b, a), step as f64);
                let forward = sub(ahead[after][k as usize], ahead[after - 1][k as usize]);
                let out = cross(beside, forward);
                let out = scale(out, 1.0 / length(out).max(1e-9));
                return (point, if out[1] < 0.0 { scale(out, -1.0) } else { out });
            }
            left -= long;
            k += step;
        }
    }
}

/// The parts of a shoe under construction, in the coordinates of the foot.
struct Parts {
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    pieces: Vec<f64>,
}

impl Parts {
    fn push(&mut self, point: Vec3, piece: f64) -> u32 {
        self.points.push(point);
        self.pieces.push(piece);
        self.points.len() as u32 - 1
    }

    /// Closed rings one after the other, with their outside on the right.
    fn sleeve(&mut self, rings: &[Vec<Vec3>], piece: f64, flip: bool) {
        let first = self.points.len() as u32;
        let around = rings[0].len() as u32;
        for &point in rings.iter().flatten() {
            self.push(point, piece);
        }
        for ring in 0..rings.len() as u32 - 1 {
            for k in 0..around {
                let next = (k + 1) % around;
                let [a, b] = [k, next].map(|k| first + ring * around + k);
                let [c, d] = [a + around, b + around];
                let both = if flip {
                    [[a, c, b], [b, c, d]]
                } else {
                    [[a, b, c], [b, d, c]]
                };
                self.triangles.extend(both);
            }
        }
    }

    /// Close a ring with a point.
    fn cap(&mut self, ring: &[Vec3], tip: Vec3, piece: f64, flip: bool) {
        let first = self.points.len() as u32;
        for &point in ring {
            self.push(point, piece);
        }
        let tip = self.push(tip, piece);
        let count = ring.len() as u32;
        for k in 0..count {
            let (a, b) = (first + k, first + (k + 1) % count);
            self.triangles
                .push(if flip { [a, tip, b] } else { [a, b, tip] });
        }
    }

    /// A flat lace along points and the ways out of the shoe there.
    fn lace(&mut self, line: &[(Vec3, Vec3)], wide: f64, thick: f64) {
        const SIDES: usize = 8;
        let rings: Vec<Vec<Vec3>> = (0..line.len())
            .map(|n| {
                let (point, out) = line[n];
                let (before, after) = (line[n.max(1) - 1].0, line[(n + 1).min(line.len() - 1)].0);
                let side = cross(out, sub(after, before));
                let side = scale(side, 1.0 / length(side).max(1e-9));
                (0..SIDES)
                    .map(|k| {
                        let turn = k as f64 / SIDES as f64 * std::f64::consts::TAU;
                        let (sin, cos) = turn.sin_cos();
                        let across = add(scale(side, cos * wide), scale(out, sin * thick));
                        add(point, across)
                    })
                    .collect()
            })
            .collect();
        self.sleeve(&rings, piece::LACE, false);
        for (ring, flip) in [(0, true), (rings.len() - 1, false)] {
            self.cap(&rings[ring], line[ring].0, piece::LACE, flip);
        }
    }
}

impl Shoe {
    /// `foot` are points of the bare foot, `ahead` the way the toes point.
    pub fn over(foot: &[Vec3], ankle: Vec3, ahead: Vec3, ground: f64, last: Last) -> Self {
        let ahead = scale([ahead[0], 0.0, ahead[2]], 1.0 / ahead[0].hypot(ahead[2]));
        let side = [ahead[2], 0.0, -ahead[0]];
        // Coordinates of the foot: side, height, length.
        let mut local: Vec<Vec3> = foot
            .iter()
            .map(|&point| {
                let way = sub(point, ankle);
                [dot(way, side), point[1] - ground, dot(way, ahead)]
            })
            .collect();
        let end = |sign: f64| local.iter().map(|p| p[2] * sign).fold(f64::MIN, f64::max) * sign;
        let (heel, toe) = (end(-1.0), end(1.0));
        // Some bodies do not stand level: heel and toes go down to the ground.
        let share = |p: &Vec3| (p[2] - heel) / (toe - heel);
        let lowest = |from: f64, to: f64| {
            let part = local.iter().filter(|p| (from..=to).contains(&share(p)));
            part.map(|p| p[1]).fold(f64::INFINITY, f64::min)
        };
        let (back, front) = (lowest(0.0, 0.3), lowest(0.7, 1.0));
        for point in &mut local {
            let on = ((share(point) - 0.15) / 0.65).clamp(0.0, 1.0);
            // The ankle stays where the sock is.
            let low = smoothstep(0.075, 0.025, point[1]);
            point[1] -= (back + (front - back) * on) * low;
        }
        // The rings turn around the instep, in front of the opening.
        let front = local
            .iter()
            .filter(|p| (p[1] - last.opening).abs() < 0.012)
            .map(|p| p[2])
            .fold(0.0, f64::max);
        let (upper, throat) = Self::upper(&local, front, toe, last);
        let mut parts = Parts {
            points: Vec::new(),
            triangles: Vec::new(),
            pieces: Vec::new(),
        };
        let rings: Vec<Vec<Vec3>> = upper.rings.iter().map(|ring| ring.to_vec()).collect();
        parts.sleeve(&rings, 0.0, false);
        for (piece, throat) in parts.pieces.iter_mut().zip(throat) {
            *piece = throat * 0.9;
        }
        let tip = rings[RINGS - 1]
            .iter()
            .fold([0.0; 3], |sum, &p| add(sum, p));
        let tip = add(scale(tip, 1.0 / AROUND as f64), [0.0, 0.0, 0.0012]);
        parts.cap(&rings[RINGS - 1], tip, 0.0, false);
        Self::collar(&mut parts, &rings[0], last);
        Self::tongue(&mut parts, front, last);
        Self::sole(&mut parts, &upper, last);
        Self::laces(&mut parts, &upper, front, toe, last);

        let mut shoe = Self {
            points: Vec::new(),
            triangles: parts.triangles,
            places: Vec::new(),
            sides: Vec::new(),
            pieces: parts.pieces,
        };
        for &[across, height, way] in &parts.points {
            let point = add(ankle, add(scale(side, across), scale(ahead, way)));
            shoe.points.push([point[0], ground + height, point[2]]);
            shoe.places
                .push([(way - heel) / (toe - heel), height + last.sole]);
            shoe.sides.push(across);
        }
        shoe
    }

    /// The leather around the foot, and how much of every point lies on the
    /// tongue.
    fn upper(local: &[Vec3], front: f64, toe: f64, last: Last) -> (Upper, Vec<f64>) {
        let pivot = [last.opening, front];
        let end = toe + last.room;
        let mut middles = Vec::with_capacity(RINGS);
        let mut reaches = vec![[0.0f64; AROUND]; RINGS];
        // Every ring lies in a plane: its direction away from the pivot, and
        // the pivot moved on.
        let plane = |ring: usize| {
            if ring < TURNING {
                let turn = ring as f64 / TURNING as f64 * std::f64::consts::FRAC_PI_2;
                (pivot, [-turn.sin(), -turn.cos()])
            } else {
                let on = (ring - TURNING) as f64 / (AHEAD - 1) as f64;
                // Closer together where the toes round off.
                let on = 1.0 - (1.0 - on).powf(1.6);
                ([pivot[0], front + (end - 0.0008 - front) * on], [-1.0, 0.0])
            }
        };
        for (ring, reaches) in reaches.iter_mut().enumerate() {
            let (from, down) = plane(ring);
            // The tip has the width of all toes; it is rounded below.
            let from = [from[0], from[1].min(toe - 0.034)];
            let across = [down[1], -down[0]];
            let cut: Vec<[f64; 2]> = local
                .iter()
                .filter_map(|p| {
                    let way = [p[1] - from[0], p[2] - from[1]];
                    let off = way[0] * across[0] + way[1] * across[1];
                    let on = way[0] * down[0] + way[1] * down[1];
                    // Nothing further ahead is wider: one cap over all toes.
                    let capped = ring >= TURNING && way[1] > 0.0;
                    ((off.abs() < 0.007 || capped) && on > -0.02).then_some([p[0], on])
                })
                .collect();
            let ends = |k: usize| {
                let values = cut.iter().map(|p| p[k]);
                let low = values.clone().fold(f64::MAX, f64::min);
                (low + values.fold(f64::MIN, f64::max)) / 2.0
            };
            let middle = if cut.len() < 3 {
                [0.0, 0.0]
            } else {
                [ends(0), ends(1)]
            };
            middles.push(middle);
            let outline = hull(
                cut.iter()
                    .map(|p| [p[0] - middle[0], p[1] - middle[1]])
                    .collect(),
            );
            for (k, reached) in reaches.iter_mut().enumerate() {
                let turn = k as f64 / AROUND as f64 * std::f64::consts::TAU;
                *reached = reach(&outline, [turn.sin(), turn.cos()]);
            }
        }
        // No steps from ring to ring, nor bones and toes under the leather.
        let bare = reaches.clone();
        let soften = |reaches: &mut Vec<[f64; AROUND]>, times: usize| {
            for _ in 0..times {
                let own = reaches.clone();
                for ring in 0..RINGS {
                    let (before, after) = (ring.max(1) - 1, (ring + 1).min(RINGS - 1));
                    for k in 0..AROUND {
                        let beside =
                            own[ring][(k + 1) % AROUND] + own[ring][(k + AROUND - 1) % AROUND];
                        reaches[ring][k] = own[ring][k] * 0.4
                            + beside * 0.12
                            + (own[before][k] + own[after][k]) * 0.18;
                    }
                }
            }
        };
        for _ in 0..14 {
            let centers = middles.clone();
            for ring in 1..RINGS - 1 {
                middles[ring] = [0, 1].map(|n| {
                    centers[ring][n] * 0.5 + (centers[ring - 1][n] + centers[ring + 1][n]) * 0.25
                });
            }
        }
        soften(&mut reaches, 14);
        // Where that went into the foot, the leather gives.
        let mut lack = reaches.clone();
        for (lack, bare) in lack.iter_mut().zip(&bare) {
            for (lack, bare) in lack.iter_mut().zip(bare) {
                *lack = (bare - *lack).max(0.0) * 1.3;
            }
        }
        soften(&mut lack, 4);

        let (rows, laced) = last.laces;
        let last_row = front + (end - front) * laced;
        let mut throat = Vec::with_capacity(RINGS * AROUND);
        let mut upper = Upper { rings: Vec::new() };
        for ring in 0..RINGS {
            let (from, down) = plane(ring);
            let [middle, below] = middles[ring];
            // The toes round off seen from above, and less from the side.
            let round = ((from[1] - (end - 0.066)) / 0.066).clamp(0.0, 1.0);
            let round = (1.0 - round.powf(2.2)).powf(1.0 / 2.2).max(0.03);
            let (narrow, low) = (round, 0.25 + 0.75 * round);
            let thick = last.upper + last.padding * smoothstep(5.0, 0.0, ring as f64);
            upper.rings.push(std::array::from_fn(|k| {
                let (sin, cos) = (k as f64 / AROUND as f64 * std::f64::consts::TAU).sin_cos();
                let far = reaches[ring][k] + lack[ring][k] + thick;
                let across = middle + far * sin * narrow;
                let mut on = below + far * cos;
                if ring >= TURNING {
                    // The top comes down on the toes; the sole stays level.
                    let floor = from[0];
                    on = floor - (floor - on) * low;
                }
                let way = from[1] + down[1] * on;
                let mut height = from[0] + down[0] * on;
                // Between both rows of eyelets lies the tongue.
                let top = if cos < 0.0 { 1.0 } else { 0.0 };
                let open = 0.0145 - 0.003 * smoothstep(front, last_row, way);
                let off = (across - middle).abs();
                let within = top
                    * smoothstep(front - 0.004, front + 0.002, way)
                    * smoothstep(last_row + 0.010, last_row + 0.004, way + off * 0.4);
                let gap = within * smoothstep(open + 0.0015, open - 0.0015, off);
                throat.push(gap);
                if rows > 0 {
                    let stay = within * smoothstep(open + 0.022, open + 0.017, off) * (1.0 - gap);
                    height += 0.0011 * stay - 0.0014 * gap;
                }
                // Flat below.
                let height = height + (-0.003 - height) * smoothstep(0.006, 0.0, height);
                [across, height, way]
            }));
        }
        (upper, throat)
    }

    /// The padded edge of the opening, and the lining as far as one can see.
    fn collar(parts: &mut Parts, ring: &[Vec3], last: Last) {
        let middle = scale(
            ring.iter().fold([0.0; 3], |sum, &p| add(sum, p)),
            1.0 / ring.len() as f64,
        );
        let thick = last.upper + last.padding;
        let rows: Vec<Vec<Vec3>> = [
            (0.0, 0.0),
            (0.12, 0.45),
            (0.4, 0.75),
            (0.7, 0.55),
            (0.88, 0.0),
            (0.9, -1.5),
            (0.8, -3.5),
        ]
        .iter()
        .map(|&(inwards, up)| {
            ring.iter()
                .map(|&point| {
                    let out = sub(point, middle);
                    let out = scale([out[0], 0.0, out[2]], 1.0 / out[0].hypot(out[2]).max(1e-9));
                    // Higher behind the heel, for the tendon.
                    let point = sub(point, scale(out, inwards * thick * 0.8));
                    add(point, [0.0, up * thick * 0.8, 0.0])
                })
                .collect()
        })
        .collect();
        parts.sleeve(&rows[..5], 0.0, true);
        parts.sleeve(&rows[4..], piece::TONGUE, true);
    }

    /// The end of the tongue, which stands out of the opening.
    fn tongue(parts: &mut Parts, front: f64, last: Last) {
        const ACROSS: usize = 20;
        let thick = if last.make == Make::Boot {
            0.0014
        } else {
            0.0026
        };
        let tall = if last.make == Make::Boot {
            0.016
        } else {
            0.024
        };
        let rows: Vec<Vec<Vec3>> = (0..8)
            .map(|row| {
                let t = row as f64 / 7.0;
                let up = last.opening - 0.014 + (tall + 0.014) * t.min(0.97);
                // Round at the end, and closed there.
                let wide = 0.023 * (1.0 - smoothstep(0.75, 1.15, t).powi(2) * 0.8);
                let thick = thick * (1.0 - t.powi(8)).max(0.05).sqrt();
                (0..ACROSS)
                    .map(|k| {
                        let turn = k as f64 / ACROSS as f64 * std::f64::consts::TAU;
                        let x = wide * turn.cos();
                        let z = front + 0.0045 + 0.003 * t - x * x / 0.07 + thick * turn.sin();
                        [x, up, z]
                    })
                    .collect()
            })
            .collect();
        parts.sleeve(&rows, piece::TONGUE, true);
        let end = &rows[7];
        let tip = scale(
            end.iter().fold([0.0; 3], |sum, &p| add(sum, p)),
            1.0 / ACROSS as f64,
        );
        parts.cap(end, tip, piece::TONGUE, true);
    }

    fn sole(parts: &mut Parts, upper: &Upper, last: Last) {
        let low: Vec<[f64; 2]> = upper
            .rings
            .iter()
            .flatten()
            .filter(|p| p[1] < 0.022)
            .map(|p| [p[0], p[2]])
            .collect();
        let end =
            |k: usize, sign: f64| low.iter().map(|p| p[k] * sign).fold(f64::MIN, f64::max) * sign;
        let center = [
            (end(0, 1.0) + end(0, -1.0)) / 2.0,
            (end(1, 1.0) + end(1, -1.0)) / 2.0,
        ];
        let half = [end(0, 1.0) - center[0], end(1, 1.0) - center[1]];
        let outline = hull(
            low.iter()
                .map(|p| [p[0] - center[0], p[1] - center[1]])
                .collect(),
        );
        // Side and length of the corners, counterclockwise from above.
        let mut plan: Vec<[f64; 2]> = (0..OUTLINE)
            .map(|k| {
                let (sin, cos) = (k as f64 / OUTLINE as f64 * std::f64::consts::TAU).sin_cos();
                let direction = [sin * half[0], cos * half[1]];
                let far = reach(&outline, direction);
                [direction[0] * far, direction[1] * far]
            })
            .collect();
        for _ in 0..3 {
            let own = plan.clone();
            for k in 0..OUTLINE {
                let (a, b) = (own[(k + 1) % OUTLINE], own[(k + OUTLINE - 1) % OUTLINE]);
                plan[k] = [0, 1].map(|n| own[k][n] * 0.5 + (a[n] + b[n]) * 0.25);
            }
        }
        let outwards = |k: usize| {
            let (a, b) = (plan[(k + 1) % OUTLINE], plan[(k + OUTLINE - 1) % OUTLINE]);
            let (x, z) = (-(a[1] - b[1]), a[0] - b[0]);
            let size = x.hypot(z).max(1e-9);
            let sign = (x * plan[k][0] + z * plan[k][1]).signum();
            [x / size * sign, z / size * sign]
        };
        let along = |z: f64| (z + half[1]) / (2.0 * half[1]);
        let studs = if last.make == Make::Boot { 0.009 } else { 0.0 };
        let bottom = |t: f64| {
            studs - last.sole
                + last.spring * smoothstep(0.70, 1.0, t).powf(1.5)
                + 0.003 * smoothstep(0.10, 0.0, t)
        };
        let wall = |t: f64| {
            let [heel, middle, toe] = last.wall;
            heel + (middle - heel) * smoothstep(0.15, 0.55, t)
                + (toe - middle) * smoothstep(0.82, 0.97, t)
        };
        // Way out of the outline, share of the height, and less at the waist.
        let profile: &[(f64, f64, f64)] = match last.make {
            Make::Boot => &[
                (-0.010, 0.0, 1.0),
                (-0.003, 0.0, 1.0),
                (-0.001, 0.12, 0.8),
                (0.0, 0.5, 0.4),
                (0.0, 0.85, 0.0),
                (-0.0008, 1.0, 0.0),
                (-0.005, 1.0, 0.0),
            ],
            Make::Court => &[
                (-0.012, 0.0, 0.6),
                (-0.0025, 0.0, 0.6),
                (-0.0006, 0.07, 0.5),
                (0.0, 0.2, 0.4),
                (0.0, 0.5, 0.2),
                (0.0, 0.88, 0.0),
                (-0.0005, 0.96, 0.0),
                (-0.0016, 1.0, 0.0),
                (-0.006, 1.0, 0.0),
            ],
            Make::Runner => &[
                (-0.014, 0.0, 1.0),
                (-0.005, 0.0, 1.0),
                (-0.0025, 0.06, 1.0),
                (-0.0018, 0.14, 1.0),
                (-0.0034, 0.17, 1.0),
                (-0.001, 0.25, 0.8),
                (0.0012, 0.42, 0.5),
                (0.0008, 0.62, 0.3),
                (-0.0008, 0.80, 0.1),
                (-0.0008, 0.93, 0.0),
                (-0.002, 1.0, 0.0),
                (-0.006, 1.0, 0.0),
            ],
        };
        let rows: Vec<Vec<Vec3>> = profile
            .iter()
            .map(|&(out, share, waist)| {
                (0..OUTLINE)
                    .map(|k| {
                        let way = outwards(k);
                        let t = along(plan[k][1]);
                        let narrow = waist * 0.006 * (-((t - 0.42) / 0.15).powi(2)).exp();
                        let out = last.edge + out;
                        let x = plan[k][0] + way[0] * (out - narrow);
                        let z = plan[k][1] + way[1] * out;
                        let (low, high) = (bottom(t), wall(t));
                        [center[0] + x, low + (high - low) * share, center[1] + z]
                    })
                    .collect()
            })
            .collect();
        parts.sleeve(&rows, piece::SOLE, false);
        // Below, a strip from side to side: one point would fold where the tip
        // rises.
        let middle: Vec<Vec3> = rows[0].iter().map(|p| [center[0], p[1], p[2]]).collect();
        parts.sleeve(&[middle, rows[0].clone()], piece::SOLE, false);
        if studs > 0.0 {
            let width = |t: f64| {
                let z = t * 2.0 * half[1] - half[1];
                let near = plan.iter().filter(|p| (p[1] - z).abs() < 0.012);
                near.map(|p| p[0].abs()).fold(0.0, f64::max)
            };
            for (t, places) in [
                (0.90, &[-0.35, 0.35][..]),
                (0.78, &[-0.72, 0.0, 0.72]),
                (0.64, &[-0.76, 0.76]),
                (0.22, &[-0.66, 0.66]),
                (0.08, &[-0.55, 0.55]),
            ] {
                for &place in places {
                    let (x, z) = (
                        center[0] + width(t) * place,
                        center[1] + t * 2.0 * half[1] - half[1],
                    );
                    let ring = |radius: f64, height: f64| -> Vec<Vec3> {
                        (0..14)
                            .map(|k| {
                                let (sin, cos) =
                                    (k as f64 / 14.0 * std::f64::consts::TAU).sin_cos();
                                [x + sin * radius, height, z + cos * radius]
                            })
                            .collect()
                    };
                    let (base, tip) = (bottom(t) + 0.001, bottom(t) - studs);
                    let rows = [
                        ring(0.0045, tip),
                        ring(0.0054, tip + 0.0008),
                        ring(0.0066, tip + 0.005),
                        ring(0.0085, base - 0.0005),
                        ring(0.0095, base),
                    ];
                    parts.cap(&rows[0], [x, tip, z], piece::STUD, true);
                    parts.sleeve(&rows, piece::STUD, false);
                }
            }
        }
    }

    fn laces(parts: &mut Parts, upper: &Upper, front: f64, toe: f64, last: Last) {
        let (rows, laced) = last.laces;
        let (first, end) = (front + 0.004, front + (toe + last.room - front) * laced);
        let row = |k: usize| first + (end - first) * k as f64 / (rows - 1) as f64;
        let (wide, thick) = if last.make == Make::Boot {
            (0.0022, 0.0009)
        } else {
            (0.003, 0.0011)
        };
        let eyelet = |k: usize| 0.0195 - 0.003 * k as f64 / (rows - 1) as f64;
        let mut line = |from: [f64; 2], to: [f64; 2], lift: f64, bend: &dyn Fn(f64) -> [f64; 3]| {
            const STEPS: usize = 14;
            let line: Vec<(Vec3, Vec3)> = (0..=STEPS)
                .map(|n| {
                    let t = n as f64 / STEPS as f64;
                    let [x, z, up] = bend(t);
                    let (point, out) = upper.over_the_instep(
                        from[1] + (to[1] - from[1]) * t + z,
                        from[0] + (to[0] - from[0]) * t + x,
                    );
                    (add(point, scale(out, lift + up)), out)
                })
                .collect();
            parts.lace(&line, wide, thick);
        };
        // The ends go into the eyelets.
        let sunk = |t: f64| [0.0, 0.0, -0.0032 * (2.0 * t - 1.0).abs().powi(10)];
        line(
            [-eyelet(rows - 1), row(rows - 1)],
            [eyelet(rows - 1), row(rows - 1)],
            0.0022,
            &sunk,
        );
        for k in 1..rows {
            let (lower, higher) = (row(k), row(k - 1));
            let (a, b) = (eyelet(k), eyelet(k - 1));
            line([-a, lower], [b, higher], 0.0020, &sunk);
            line([a, lower], [-b, higher], 0.0020, &|t| {
                let over = 0.0022 * (1.0 - (2.0 * t - 1.0).abs() * 2.6).max(0.0).sqrt();
                let [x, z, up] = sunk(t);
                [x, z, up + over]
            });
        }
        // The bow: two loops, two ends and the knot.
        let knot = first + 0.004;
        for sign in [-1.0, 1.0] {
            line([0.0, knot], [0.0, knot], 0.0046, &|t| {
                let turn = t * std::f64::consts::TAU;
                let far = (1.0 - turn.cos()) / 2.0;
                [
                    sign * 0.034 * far,
                    0.010 * far + 0.0065 * turn.sin(),
                    0.002 * (t * std::f64::consts::PI).sin(),
                ]
            });
            line([0.0, knot], [sign * 0.021, knot + 0.030], 0.0042, &|t| {
                [
                    sign * 0.006 * (t * std::f64::consts::PI).sin(),
                    0.0,
                    -0.0018 * t,
                ]
            });
        }
        line(
            [-0.0035, knot + 0.0005],
            [0.0035, knot + 0.0005],
            0.0058,
            &|_| [0.0; 3],
        );
    }
}

/// The transform of the points next to a place.
pub fn nearest(points: &[Vec3], place: Vec3, count: usize) -> Vec<(usize, f64)> {
    let mut order: Vec<(f64, usize)> = points
        .iter()
        .enumerate()
        .map(|(v, &point)| (length(sub(point, place)), v))
        .collect();
    let count = count.min(order.len());
    order.select_nth_unstable_by(count - 1, |a, b| a.0.total_cmp(&b.0));
    order[..count]
        .iter()
        .map(|&(_, v)| (v, 1.0 / count as f64))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outlines_reach_their_corners() {
        let square = hull(vec![
            [-1.0, -1.0],
            [1.0, -1.0],
            [0.2, 0.1],
            [1.0, 1.0],
            [-1.0, 1.0],
        ]);
        assert_eq!(square.len(), 4);
        assert!((reach(&square, [1.0, 0.0]) - 1.0).abs() < 1e-9);
        assert!((reach(&square, [0.6, 0.8]) - 1.25).abs() < 1e-9);
    }
}
