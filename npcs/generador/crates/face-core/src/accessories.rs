//! Glasses and hats from free models, fitted to each head.
//!
//! See `data/LICENSE-ACCESSORIES.txt` and `tools/build_accessories.py`.

use std::sync::OnceLock;

use crate::hair::HEAD_CENTER;
use crate::math::{
    Vec3, add, length, lerp, lerp3, narrow, normalize_or, scale, smoothstep, sub, wide,
};
use crate::mesh::Mesh;
use crate::outfit::Glasses;

const DATA: &[u8] = include_bytes!("../data/accessories.bin");
const NUMBERS: usize = 11;
/// What a vertex of a pair of glasses is made of.
const PAD: u8 = 3;
const LENS: u8 = 4;

struct Shape {
    /// Glasses: middle of the left lens (3), half of its width and height, where
    /// the temple starts (3) and where it bends over the ear (3). Hats: half
    /// width and depth of the opening, and height.
    numbers: [f64; NUMBERS],
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f64; 2]>,
    materials: Vec<u8>,
    indices: Vec<u32>,
}

struct Shapes {
    glasses: Vec<Shape>,
    hats: Vec<Shape>,
}

fn shapes() -> &'static Shapes {
    static SHAPES: OnceLock<Shapes> = OnceLock::new();
    SHAPES.get_or_init(|| {
        let mut data = DATA;
        let mut take = |count: usize| {
            let (taken, rest) = data.split_at(count);
            data = rest;
            taken
        };
        let word = |bytes: &[u8]| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let counts = [word(take(4)), word(take(4))];
        let [glasses, hats]: [Vec<Shape>; 2] = counts.map(|count| {
            (0..count)
                .map(|_| {
                    let numbers = std::array::from_fn(|_| f64::from(f32::from_bits(word(take(4)))));
                    let [vertices, faces] = [word(take(4)), word(take(4))].map(|n| n as usize);
                    let short = |[a, b]: [u8; 2]| f64::from(i16::from_le_bytes([a, b]));
                    let positions = take(vertices * 6).as_chunks::<2>().0;
                    let normals = take(vertices * 3).as_chunks::<3>().0;
                    let materials = take(vertices).to_vec();
                    let uvs = take(vertices * 4).as_chunks::<2>().0;
                    let indices = take(faces * 6).as_chunks::<2>().0;
                    let unsigned = |bytes: [u8; 2]| u16::from_le_bytes(bytes);
                    Shape {
                        numbers,
                        positions: (positions.as_chunks::<3>().0.iter())
                            .map(|point| point.map(|value| short(value) * 1e-5))
                            .collect(),
                        normals: (normals.iter())
                            .map(|normal| normal.map(|value| f64::from(value as i8) / 127.0))
                            .collect(),
                        uvs: (uvs.as_chunks::<2>().0.iter())
                            .map(|uv| uv.map(|value| f64::from(unsigned(value)) / 65535.0))
                            .collect(),
                        materials,
                        indices: indices.iter().map(|&i| unsigned(i).into()).collect(),
                    }
                })
                .collect()
        });
        let mut hats = hats;
        hats.push(helmet());
        Shapes { glasses, hats }
    })
}

/// What a vertex of a helmet is made of: hard plastic.
const SHELL: u8 = 3;

/// A helmet for building sites: a shell with ridges from front to back, a rim
/// all around and a short peak.
fn helmet() -> Shape {
    const COUNT: usize = 96;
    const WIDE: f64 = 0.086;
    const DEEP: f64 = 0.106;
    const HIGH: f64 = 0.098;
    // Way out (share of the opening) and up (m) of every ring: from inside,
    // around the rim and over the shell.
    let mut rings = vec![[0.93, 0.030], [0.95, 0.006], [1.0, -0.001], [1.055, -0.004]];
    rings.extend([
        [1.07, -0.0035],
        [1.072, -0.002],
        [1.06, -0.0005],
        [1.022, 0.003],
    ]);
    rings.extend((0..=22).map(|k| {
        let turn = (f64::from(k) / 22.0 * std::f64::consts::FRAC_PI_2).sin_cos();
        // Steeper on the sides than a ball.
        [
            turn.1.powf(0.72),
            0.008 + (HIGH - 0.008) * turn.0.powf(0.92),
        ]
    }));
    let mut positions = Vec::with_capacity(rings.len() * COUNT);
    let mut uvs = Vec::with_capacity(rings.len() * COUNT);
    for (row, &[out, up]) in rings.iter().enumerate() {
        for k in 0..COUNT {
            let turn = k as f64 / COUNT as f64;
            let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
            // The rim gets longer at the front and hangs a little.
            let peak = smoothstep(0.35, 0.95, cos) * smoothstep(1.0, 1.07, out);
            let [x, z] = [sin * WIDE * out, cos * (DEEP * out + 0.030 * peak)];
            // Three ridges on the top.
            let ridge = |middle: f64, half: f64| {
                1.0 - smoothstep(half * 0.7, half * 1.3, (x.abs() - middle).abs())
            };
            let ridges = ridge(0.0, 0.011).max(0.7 * ridge(0.030, 0.006));
            let along = smoothstep(0.045, 0.070, up) * f64::from(u8::from(row > 7));
            let y = up - 0.009 * peak + 0.0042 * ridges * along;
            positions.push([x, y, z]);
            uvs.push([turn, row as f64 / rings.len() as f64]);
        }
    }
    let count = COUNT as u32;
    let mut indices = Vec::new();
    for row in 0..rings.len() as u32 - 1 {
        for k in 0..count {
            let (a, b) = (row * count + k, row * count + (k + 1) % count);
            indices.extend([a, b, a + count, b, b + count, a + count]);
        }
    }
    let normals = crate::model::smooth_normals(&positions, indices.as_chunks::<3>().0);
    let mut numbers = [0.0; NUMBERS];
    numbers[..3].copy_from_slice(&[WIDE, DEEP, HIGH]);
    Shape {
        numbers,
        normals: normals.into_iter().map(wide).collect(),
        materials: vec![SHELL; positions.len()],
        positions,
        uvs,
        indices,
    }
}

/// Head that wears something.
pub(crate) struct Wearer<'a> {
    /// Vertices and skin triangles of the head model.
    pub points: &'a [Vec3],
    pub skin: &'a [[u32; 3]],
    pub is_ear: &'a [bool],
    pub landmarks: &'a [Vec3],
    /// Tops of the right and left ear, where they meet the head.
    pub ear_tops: [Vec3; 2],
}

impl Wearer<'_> {
    /// Points all over the skin without the ears, closer than the vertices.
    fn skin_points(&self) -> Vec<Vec3> {
        let mut result = Vec::with_capacity(self.skin.len() * 4);
        for triangle in self.skin {
            let corners = triangle.map(|vertex| vertex as usize);
            if corners.iter().any(|&vertex| self.is_ear[vertex]) {
                continue;
            }
            let [a, b, c] = corners.map(|vertex| self.points[vertex]);
            result.extend([a, lerp3(a, b, 0.5), lerp3(b, c, 0.5), lerp3(c, a, 0.5)]);
        }
        result
    }

    /// How far the ears stand out of the head, with room for the hair on them.
    fn ears(&self, head: &Globe) -> Globe {
        let mut ears = Globe(vec![0.0; AROUND * UPWARDS]);
        for (&point, _) in self.points.iter().zip(self.is_ear).filter(|(_, ear)| **ear) {
            let from = sub(point, HEAD_CENTER);
            let out = &mut ears.0[Globe::cell(from)];
            *out = out.max(length(from) - head.at(from) + 0.002);
        }
        // The hair comes down from them little by little.
        let largest = |values: [f64; 5]| values.into_iter().fold(0.0, f64::max);
        let falling = |values: [f64; 5]| values[0].max(largest(values) * 0.62);
        ears.spread(largest).spread(falling)
    }
}

/// Colors (linear) of metal and of plastic frames.
const METALS: [Vec3; 4] = [
    [0.83, 0.55, 0.23],
    [0.62, 0.63, 0.65],
    [0.13, 0.13, 0.145],
    [0.7, 0.42, 0.3],
];
const PLASTICS: [Vec3; 5] = [
    [0.012, 0.011, 0.011],
    [0.085, 0.034, 0.013],
    [0.014, 0.02, 0.042],
    [0.035, 0.032, 0.03],
    [0.06, 0.012, 0.014],
];

impl Glasses {
    /// One of the modelled pairs, picked and colored by `random`.
    pub(crate) fn wear(wearer: &Wearer, random: u32) -> Self {
        let designs = &shapes().glasses;
        let shape = &designs[random as usize % designs.len()];
        let metal = shape.materials.contains(&0);
        let pick = (random / designs.len() as u32) as usize;
        let color = if metal {
            METALS[pick % METALS.len()]
        } else {
            PLASTICS[pick % PLASTICS.len()]
        };
        // Brown or black covers on the ends of metal temples.
        let tips = PLASTICS[usize::from(pick / METALS.len() % 3 == 1)];

        let [cx, cy, cz, _, lens_height, hx, hy, hz, bx, by, bz] = shape.numbers;
        let landmarks = wearer.landmarks;
        let eye = |first: usize| {
            (first..first + 6).fold([0.0; 3], |sum, index| {
                add(sum, scale(landmarks[index], 1.0 / 6.0))
            })
        };
        let (right, left) = (eye(36), eye(42));
        let middle = lerp3(right, left, 0.5);
        let pupil = (left[0] - right[0]) / 2.0;
        let skin = wearer.skin_points();
        let temple = skin
            .iter()
            .filter(|p| (p[1] - middle[1]).abs() < 0.008 && p[2] < middle[2] - 0.012)
            .filter(|p| p[2] > middle[2] - 0.03)
            .map(|p| (p[0] - middle[0]).abs())
            .fold(0.0, f64::max);
        let size = (0.55 * pupil / cx + 0.45 * (temple + 0.003) / hx).clamp(0.88, 1.2);

        // The lower edge is closer to the cheeks than the upper to the brows.
        const TILT: f64 = 0.09;
        let front = |p: Vec3| {
            let up = (p[1] - cy) * size;
            [p[0] * size, up, (p[2] - cz) * size + up * TILT]
        };
        // How far the face comes forward, in squares of 2 mm.
        const CELL: f64 = 0.002;
        const WIDE: usize = 80;
        const HIGH: usize = 50;
        let cell = |x: f64, y: f64| {
            let u = ((x - middle[0]) / CELL + WIDE as f64 / 2.0) as usize;
            let v = ((y - middle[1]) / CELL + HIGH as f64 / 2.0) as usize;
            v.min(HIGH - 1) * WIDE + u.min(WIDE - 1)
        };
        let mut face = vec![f64::NEG_INFINITY; WIDE * HIGH];
        for &[x, y, z] in &skin {
            if (x - middle[0]).abs() < 0.078 && (y - middle[1]).abs() < 0.048 {
                for (dx, dy) in [
                    (0.0, 0.0),
                    (CELL, 0.0),
                    (-CELL, 0.0),
                    (0.0, CELL),
                    (0.0, -CELL),
                ] {
                    let highest = &mut face[cell(x + dx, y + dy)];
                    *highest = highest.max(z);
                }
            }
        }
        let rim: Vec<Vec3> = (shape.positions.iter().zip(&shape.materials))
            .filter(|(p, material)| p[2] > hz && **material != PAD)
            .map(|(&p, _)| front(p))
            .collect();
        // As close to the face as they go, not far from the usual height.
        let usual = -0.0025 - (lens_height * size - 0.02).max(0.0) * 0.3;
        let (_, drop, depth) = (0..9)
            .map(|step| {
                let drop = usual + (f64::from(step) - 4.0) * 0.001;
                let depth = rim.iter().fold(middle[2] + 0.012, |depth, p| {
                    let skin = face[cell(middle[0] + p[0], middle[1] + drop + p[1])];
                    depth.max(skin + 0.0012 - p[2])
                });
                (depth + (drop - usual).abs() * 0.8, drop, depth)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or_default();
        let place = [middle[0], middle[1] + drop, depth];

        // Temples go from the front to the ears, around the head.
        let sides = [(-1.0, wearer.ear_tops[0]), (1.0, wearer.ear_tops[1])].map(|(side, ear)| {
            let hinge = add(place, front([side * hx, hy, hz]));
            let ear = add(ear, [side * 0.002, 0.002, -0.001]);
            let bulge = skin
                .iter()
                .filter_map(|p| {
                    let t = (hinge[2] - p[2]) / (hinge[2] - ear[2]);
                    let line = lerp3(hinge, ear, t);
                    let near = (0.06..0.94).contains(&t)
                        && (p[1] - line[1]).abs() < 0.005
                        && (p[0] - middle[0]) * side > 0.0;
                    near.then(|| (side * (p[0] - line[0]) + 0.0022) / (4.0 * t * (1.0 - t)))
                })
                .fold(0.0, f64::max);
            (hinge, ear, bulge.min(0.012))
        });
        let place_vertex = |p: Vec3| {
            if p[2] >= hz {
                return add(place, front(p));
            }
            let side = if p[0] < 0.0 { -1.0 } else { 1.0 };
            let (hinge, ear, bulge) = sides[usize::from(side > 0.0)];
            let t = (hz - p[2]) / (hz - bz);
            let line = [side * lerp(hx, bx, t), lerp(hy, by, t)];
            let offset = [(p[0] - line[0]) * size, (p[1] - line[1]) * size];
            let behind = (t - 1.0).max(0.0) * (hz - bz) * size;
            let target = lerp3(hinge, ear, t.min(1.0));
            let out = bulge * 4.0 * t.min(1.0) * (1.0 - t.min(1.0));
            [
                target[0] + offset[0] + side * (out - 0.1 * behind),
                target[1] + offset[1],
                target[2] - behind,
            ]
        };
        let (mut frames, mut lenses) = (Mesh::default(), Mesh::default());
        let mut names = Vec::with_capacity(shape.positions.len());
        for (vertex, &material) in shape.materials.iter().enumerate() {
            let mesh = if material == LENS {
                &mut lenses
            } else {
                &mut frames
            };
            names.push(mesh.positions.len() as u32);
            mesh.push(
                place_vertex(shape.positions[vertex]),
                shape.normals[vertex],
                shape.uvs[vertex],
            );
            mesh.surface.push([material.into(), 0.0, 0.0, 0.0]);
        }
        for triangle in shape.indices.as_chunks::<3>().0 {
            let mesh = if shape.materials[triangle[0] as usize] == LENS {
                &mut lenses
            } else {
                &mut frames
            };
            mesh.indices
                .extend(triangle.map(|vertex| names[vertex as usize]));
        }
        Self {
            frames,
            lenses,
            color,
            metal: metal.into(),
            tips,
        }
    }
}

/// Something worn on the head.
#[derive(Clone, Debug)]
pub struct Hat {
    /// `surface` has 1 for the ribbon and 0 for the rest.
    pub mesh: Mesh,
    /// Linear color of the cloth.
    pub color: [f64; 3],
    /// Brightness of the ribbon compared with the cloth.
    pub ribbon: f64,
    /// Which picture of cloth it has.
    pub cloth: usize,
}

/// How a hat sits.
struct Style {
    shape: usize,
    /// Turned around.
    back: bool,
    /// Height (m) of the edge over the eyebrows and over the ears.
    over: [f64; 2],
    /// 1 follows the head, 0 keeps its shape.
    snug: f64,
    ribbon: f64,
}

/// In the order of the values of [`crate::Feature::Headwear`], from 1 on.
static STYLES: [Style; 6] = [
    Style {
        shape: 0,
        back: false,
        over: [0.019, 0.010],
        snug: 0.0,
        ribbon: 1.0,
    },
    Style {
        shape: 0,
        back: true,
        over: [0.034, 0.008],
        snug: 0.0,
        ribbon: 1.0,
    },
    Style {
        shape: 1,
        back: false,
        over: [0.018, 0.004],
        snug: 0.8,
        ribbon: 1.0,
    },
    Style {
        shape: 2,
        back: false,
        over: [0.034, 0.014],
        snug: 0.0,
        ribbon: 1.25,
    },
    Style {
        shape: 3,
        back: false,
        over: [0.036, 0.016],
        snug: 0.0,
        ribbon: 0.22,
    },
    Style {
        shape: HELMET,
        back: false,
        over: [0.030, 0.020],
        snug: 0.0,
        ribbon: 1.0,
    },
];

/// Place of [`helmet`] among the shapes of hats.
const HELMET: usize = 4;
/// White, yellow, blue and orange, linear.
const SHELLS: [Vec3; 4] = [
    [0.80, 0.80, 0.77],
    [0.83, 0.50, 0.015],
    [0.02, 0.12, 0.37],
    [0.83, 0.14, 0.012],
];

/// Muted colors of cloth, linear.
const CLOTHS: [Vec3; 8] = [
    [0.014, 0.014, 0.016],
    [0.016, 0.026, 0.062],
    [0.36, 0.27, 0.17],
    [0.075, 0.082, 0.042],
    [0.2, 0.2, 0.205],
    [0.115, 0.014, 0.02],
    [0.55, 0.53, 0.48],
    [0.09, 0.05, 0.028],
];

const AROUND: usize = 48;
const UPWARDS: usize = 24;

/// A number for every direction from the middle of the head.
#[derive(Clone)]
struct Globe(Vec<f64>);

impl Globe {
    /// How far the skin reaches.
    fn of(skin: &[Vec3]) -> Self {
        let mut head = Self(vec![0.0; AROUND * UPWARDS]);
        for &p in skin {
            let from = sub(p, HEAD_CENTER);
            let radius = &mut head.0[Self::cell(from)];
            *radius = radius.max(length(from));
        }
        head.spread(|values| {
            if values[0] > 0.0 {
                values[0]
            } else {
                values.into_iter().fold(0.0, f64::max)
            }
        })
    }

    fn coordinates(direction: Vec3) -> (f64, f64) {
        let [x, y, z] = direction;
        let around = x.atan2(z) / std::f64::consts::TAU + 0.5;
        let up = (y / length(direction).max(1e-9)).clamp(-1.0, 1.0).acos() / std::f64::consts::PI;
        (around * AROUND as f64, up * UPWARDS as f64)
    }

    fn cell(direction: Vec3) -> usize {
        let (u, v) = Self::coordinates(direction);
        (v as usize).min(UPWARDS - 1) * AROUND + (u as usize) % AROUND
    }

    fn at(&self, direction: Vec3) -> f64 {
        let (u, v) = Self::coordinates(direction);
        let (u, v) = (u - 0.5 + AROUND as f64, (v - 0.5).max(0.0));
        let (column, row) = (u as usize, v as usize);
        let (s, t) = (u.fract(), v.fract());
        let value =
            |row: usize, column: usize| self.0[row.min(UPWARDS - 1) * AROUND + column % AROUND];
        lerp(
            lerp(value(row, column), value(row, column + 1), s),
            lerp(value(row + 1, column), value(row + 1, column + 1), s),
            t,
        )
    }

    /// Mean or maximum of the neighbors.
    fn spread(&self, merge: impl Fn([f64; 5]) -> f64) -> Self {
        let value = |row: usize, column: usize| self.0[row * AROUND + column % AROUND];
        Self(
            (0..AROUND * UPWARDS)
                .map(|index| {
                    let (row, column) = (index / AROUND, index % AROUND + AROUND);
                    merge([
                        value(row, column),
                        value(row, column - 1),
                        value(row, column + 1),
                        value(row.saturating_sub(1), column),
                        value((row + 1).min(UPWARDS - 1), column),
                    ])
                })
                .collect(),
        )
    }
}

/// Room for the hair between a hat and the head.
pub(crate) struct Cover {
    /// Half the width (m) of a band that leaves the hair on both sides free;
    /// hats have none.
    band: Option<f64>,
    head: Globe,
    /// How far the ears stand out of the head.
    ears: Globe,
    /// Middle of the edge of the hat, and the direction out of it.
    middle: Vec3,
    up: Vec3,
}

impl Cover {
    /// Thickness (m) of the hair that a hat presses down.
    const PRESSED: f64 = 0.003;

    /// Height (m) over the edge of the hat; below it, negative.
    fn above(&self, point: Vec3) -> f64 {
        crate::math::dot(sub(point, self.middle), self.up)
    }

    /// Way of a cord as it comes out under the edge; `None` if it stays inside.
    pub fn lead_out(&self, path: &[Vec3]) -> Option<Vec<Vec3>> {
        const INSIDE: f64 = 0.002;
        if self.is_open() {
            return Some(path.iter().map(|&point| self.press(point)).collect());
        }
        let first = match path.iter().rposition(|&point| self.above(point) > INSIDE) {
            // It hangs from inside.
            Some(last) if last + 3 > path.len() => return None,
            Some(last) => last,
            None => 0,
        };
        Some(
            path[first..]
                .iter()
                .map(|&point| self.press(point))
                .collect(),
        )
    }

    /// Move a point of a tail down to the edge.
    pub fn under(&self, point: Vec3) -> Vec3 {
        if self.is_open() {
            return point;
        }
        let over = self.above(point) + 0.006;
        add(point, scale(self.up, -over.max(0.0)))
    }

    /// Whether hair goes on over it.
    pub fn is_open(&self) -> bool {
        self.band.is_some()
    }

    /// Completely hidden.
    pub fn hides(&self, point: Vec3) -> bool {
        self.band.is_none() && self.above(point) > 0.012
    }

    /// A point of an ear that hair hangs over: next to the edge of the hat both
    /// lie flat on the head, and the ear stands out little by little below it.
    pub fn tuck(&self, point: Vec3) -> Vec3 {
        let below = -self.above(point);
        if self.is_open() || below > 0.03 {
            return point;
        }
        let from = sub(point, HEAD_CENTER);
        let radius = length(from);
        let limit = self.head.at(from) + 0.0012 + 0.9 * (below - 0.002).max(0.0);
        // A soft limit, or the ear would have an edge there.
        let over = radius - limit;
        if over <= 0.0 {
            return point;
        }
        let kept = limit + 0.1 * over;
        add(HEAD_CENTER, scale(from, kept / radius))
    }

    /// Press a point of the hair under the hat.
    pub fn press(&self, point: Vec3) -> Vec3 {
        let above = self.above(point);
        if above < -0.05 || (self.band.is_some() && above > 0.05) {
            return point;
        }
        let from = sub(point, HEAD_CENTER);
        let radius = length(from);
        // Below the edge the hair comes out little by little.
        let room = match self.band {
            Some(half) => 0.0012 + (above.abs() - half).max(0.0) * 1.1,
            None => Self::PRESSED + (-above).max(0.0) * 0.7,
        };
        // Only what comes out under the edge can lie on the ears.
        let below = -above - self.band.unwrap_or(0.0);
        let ears = self.ears.at(from) * smoothstep(-0.002, 0.005, below);
        let limit = self.head.at(from) + room.max(ears);
        if radius <= limit {
            return point;
        }
        add(HEAD_CENTER, scale(from, limit / radius))
    }
}

impl Hat {
    /// Hat number `kind` (from 1) with a color picked by `random`.
    pub(crate) fn wear(
        wearer: &Wearer,
        kind: usize,
        random: u32,
        (kit, own): ([Vec3; 2], Option<Vec3>),
        hairy: bool,
    ) -> (Self, Cover) {
        let style = &STYLES[(kind - 1).min(STYLES.len() - 1)];
        let shape = &shapes().hats[style.shape];
        let [half_width, half_depth, height, ..] = shape.numbers;
        let skin = wearer.skin_points();

        // Edge of the hat: from the forehead to just over the ears.
        let brow =
            (wearer.landmarks[17..27].iter()).fold(f64::NEG_INFINITY, |top, p| top.max(p[1]));
        let front_y = brow + style.over[0];
        let front_z = (skin.iter())
            .filter(|p| p[0].abs() < 0.01 && (p[1] - front_y).abs() < 0.005)
            .fold(0.0, |front: f64, p| front.max(p[2]));
        let [right, left] = wearer.ear_tops;
        let ear = lerp3(right, left, 0.5);
        let ear_y = right[1].max(left[1]) + style.over[1];
        let slope = ((front_y - ear_y) / (front_z - ear[2])).clamp(-0.1, 0.45);
        let up = normalize_or([0.0, 1.0, -slope], [0.0, 1.0, 0.0]);
        let ahead = [0.0, -up[2], up[1]];
        let origin = [0.0, front_y, front_z];
        let (mut wide_x, mut near, mut far) = (0.0f64, 0.0f64, 0.0f64);
        for &p in &skin {
            let from = sub(p, origin);
            if crate::math::dot(from, up).abs() < 0.005 {
                let along = crate::math::dot(from, ahead);
                wide_x = wide_x.max(p[0].abs());
                near = near.max(along);
                far = far.min(along);
            }
        }
        let room = if hairy { 0.005 } else { 0.0025 };
        // A helmet hangs in its straps, away from the head.
        let room = room + if style.shape == HELMET { 0.004 } else { 0.0 };
        let middle = add(origin, scale(ahead, (near + far) / 2.0));
        let sizes = [
            (wide_x + room) / half_width,
            ((near - far) / 2.0 + room) / half_depth,
        ];
        let tall = (sizes[0] + sizes[1]) / 2.0;
        let turn = if style.back { -1.0 } else { 1.0 };
        let to_head = |[x, y, z]: Vec3| {
            add(
                add([x * turn, 0.0, 0.0], scale(up, y)),
                scale(ahead, z * turn),
            )
        };
        let mut positions: Vec<Vec3> = (shape.positions.iter())
            .map(|&[x, y, z]| add(middle, to_head([x * sizes[0], y * tall, z * sizes[1]])))
            .collect();

        // Radius of the head, and of the inside of the hat, in all directions.
        let head = Globe::of(&skin);
        let mut push = Globe(vec![0.0; AROUND * UPWARDS]);
        for (&p, shape) in positions.iter().zip(&shape.positions) {
            // The brim is not on the head.
            let flat = (shape[0] / half_width).hypot(shape[2] / half_depth);
            if shape[1] < -0.004 || flat > 1.12 {
                continue;
            }
            let from = sub(p, HEAD_CENTER);
            let factor = &mut push.0[Globe::cell(from)];
            *factor = factor.max((head.at(from) + room) / length(from));
        }
        let largest = |values: [f64; 5]| values.into_iter().fold(0.0, f64::max);
        let mean = |values: [f64; 5]| {
            let known = values.into_iter().filter(|&value| value > 0.0);
            let (sum, count) = known.fold((0.0, 0.0), |(s, n), value| (s + value, n + 1.0));
            if count > 0.0 { sum / count } else { 0.0 }
        };
        let push = push.spread(largest).spread(mean).spread(mean).spread(mean);
        for (p, shape) in positions.iter_mut().zip(&shape.positions) {
            let from = sub(*p, HEAD_CENTER);
            let needed = push.at(from);
            if needed <= 0.0 {
                continue;
            }
            // Loose at the top.
            let snug = style.snug * (1.0 - 0.6 * smoothstep(0.3, 0.9, shape[1] / height));
            let factor = lerp(needed.max(1.0), needed, snug);
            *p = add(HEAD_CENTER, scale(from, factor));
        }

        let mut mesh = Mesh::default();
        for (vertex, &position) in positions.iter().enumerate() {
            let [x, y, z] = shape.normals[vertex];
            let normal = to_head([x / sizes[0], y / tall, z / sizes[1]]);
            mesh.push(position, normalize_or(normal, up), shape.uvs[vertex]);
            mesh.surface
                .push([shape.materials[vertex].into(), 0.0, 0.0, 0.0]);
        }
        mesh.indices.clone_from(&shape.indices);
        let pick = random as usize % (CLOTHS.len() + 2);
        // Caps and knitted hats also come in the colors of the team.
        let color = match pick.checked_sub(CLOTHS.len()) {
            _ if own.is_some() => own.unwrap_or_default(),
            _ if style.shape == HELMET => SHELLS[random as usize % SHELLS.len()],
            Some(index) if style.shape < 2 => kit[index].map(|value| value * 0.8 + 0.004),
            _ => CLOTHS[pick % CLOTHS.len()],
        };
        let hat = Self {
            mesh,
            color,
            ribbon: style.ribbon,
            // The plastic of helmets has no picture.
            cloth: style.shape % HELMET,
        };
        let band = None;
        (
            hat,
            Cover {
                band,
                ears: wearer.ears(&head),
                head,
                middle,
                up,
            },
        )
    }
}

impl Hat {
    /// Elastic band over the hairline and behind the ears, `width` (m) wide.
    pub(crate) fn band(wearer: &Wearer, width: f64, color: Vec3, hairy: bool) -> (Self, Cover) {
        const COUNT: usize = 144;
        // Across the band: place (half widths) and height (m) over the hair.
        const ROWS: [[f64; 2]; 9] = [
            [-0.96, -0.0010],
            [-1.0, 0.0002],
            [-0.93, 0.0011],
            [-0.5, 0.0014],
            [0.0, 0.0015],
            [0.5, 0.0014],
            [0.93, 0.0011],
            [1.0, 0.0002],
            [0.96, -0.0010],
        ];
        let skin = wearer.skin_points();
        let brow =
            (wearer.landmarks[17..27].iter()).fold(f64::NEG_INFINITY, |top, p| top.max(p[1]));
        let front_y = brow + 0.040 + width * 0.3;
        let front_z = (skin.iter())
            .filter(|p| p[0].abs() < 0.01 && (p[1] - front_y).abs() < 0.005)
            .fold(0.0, |front: f64, p| front.max(p[2]));
        let [right, left] = wearer.ear_tops;
        let ear = lerp3(right, left, 0.5);
        let ear_y = right[1].max(left[1]) + 0.007 + width * 0.5;
        let slope = ((front_y - ear_y) / (front_z - ear[2])).clamp(0.0, 0.75);
        let up = normalize_or([0.0, 1.0, -slope], [0.0, 1.0, 0.0]);
        let ahead = [0.0, -up[2], up[1]];
        // The point of the band's plane that is nearest to the middle of the head.
        let origin = [0.0, front_y, front_z];
        let away = crate::math::dot(sub(HEAD_CENTER, origin), up);
        let middle = sub(HEAD_CENTER, scale(up, away));

        let head = Globe::of(&skin);
        let half = width / 2.0;
        let mut mesh = Mesh::default();
        for [across, lift] in ROWS {
            let center = add(middle, scale(up, across * half));
            let mut radii: Vec<f64> = (0..COUNT)
                .map(|k| {
                    let (sin, cos) = (k as f64 / COUNT as f64 * std::f64::consts::TAU).sin_cos();
                    let way = add([sin, 0.0, 0.0], scale(ahead, cos));
                    // Where this way leaves the head.
                    (0..12).fold(0.09, |radius, _| {
                        let from = sub(add(center, scale(way, radius)), HEAD_CENTER);
                        radius + head.at(from) - length(from)
                    })
                })
                .collect();
            // It spans the hollows.
            for _ in 0..3 {
                let own = radii.clone();
                for (k, radius) in radii.iter_mut().enumerate() {
                    let sides = own[(k + 2) % COUNT] + own[(k + COUNT - 2) % COUNT];
                    *radius = own[k].max(sides / 2.0) * 0.6 + sides / 2.0 * 0.4;
                }
            }
            let over = lift + if hairy { 0.0016 } else { 0.0003 };
            for (k, radius) in radii.into_iter().enumerate() {
                let turn = k as f64 / COUNT as f64;
                let (sin, cos) = (turn * std::f64::consts::TAU).sin_cos();
                let way = add([sin, 0.0, 0.0], scale(ahead, cos));
                let point = add(center, scale(way, radius + over));
                mesh.push(point, way, [turn, across * half]);
                mesh.surface.push([2.0, 0.0, 0.0, 0.0]);
            }
        }
        let count = COUNT as u32;
        for row in 0..ROWS.len() as u32 - 1 {
            for k in 0..count {
                let (a, b) = (row * count + k, row * count + (k + 1) % count);
                mesh.indices
                    .extend([a, b, a + count, b, b + count, a + count]);
            }
        }
        let points: Vec<Vec3> = mesh.positions.iter().map(|&p| wide(p)).collect();
        mesh.normals = crate::model::smooth_normals(&points, mesh.indices.as_chunks::<3>().0);
        let hat = Self {
            mesh,
            color,
            ribbon: 1.0,
            cloth: 0,
        };
        let band = Some(half);
        (
            hat,
            Cover {
                band,
                ears: wearer.ears(&head),
                head,
                middle,
                up,
            },
        )
    }
}

/// Studs or small rings, on the right ear, the left one or both. The first
/// value of the surface says gold (4) or silver (5).
pub(crate) fn earrings(wearer: &Wearer, kind: u8, random: u32) -> Mesh {
    let metal = 4.0 + (random % 2) as f32;
    let ring = kind > 3;
    let sides = match (kind - 1) % 3 {
        0 => [true, false],
        1 => [false, true],
        _ => [true; 2],
    };
    let mut mesh = Mesh::default();
    for (side, _) in [-1.0, 1.0].into_iter().zip(sides).filter(|(_, on)| *on) {
        let ear = || {
            (wearer.points.iter().zip(wearer.is_ear))
                .filter(|&(p, &is_ear)| is_ear && p[0] * side > 0.0)
                .map(|(&p, _)| p)
        };
        let low = ear().fold(f64::INFINITY, |low, p| low.min(p[1]));
        // The middle of the lobe, on its outside.
        let near = |p: &Vec3| (low + 0.0025..low + 0.0075).contains(&p[1]);
        let (sum, count) = (ear().filter(near)).fold(([0.0; 3], 0.0), |(sum, count), p| {
            (add(sum, p), count + 1.0)
        });
        let lobe = scale(sum, 1.0 / f64::max(count, 1.0));
        let out = (ear().filter(near)).fold(0.0, |out: f64, p| out.max(p[0] * side));
        let hole = [out * side, lobe[1], lobe[2]];
        let start = mesh.positions.len();
        if ring {
            const RADIUS: f64 = 0.0066;
            const TUBE: f64 = 0.00085;
            const AROUND: u32 = 40;
            const SIDES: u32 = 10;
            // Through the lobe, and down from it.
            let across = normalize_or([side, 0.0, 0.35], [side, 0.0, 0.0]);
            let middle = add(hole, [-side * 0.0012, -RADIUS + 0.0006, 0.0]);
            for k in 0..AROUND {
                let (sin, cos) =
                    (f64::from(k) / f64::from(AROUND) * std::f64::consts::TAU).sin_cos();
                let way = add(scale(across, cos), [0.0, sin, 0.0]);
                let flat = [-across[2], 0.0, across[0]];
                for j in 0..SIDES {
                    let (rise, round) =
                        (f64::from(j) / f64::from(SIDES) * std::f64::consts::TAU).sin_cos();
                    let normal = add(scale(way, round), scale(flat, rise));
                    let point = add(add(middle, scale(way, RADIUS)), scale(normal, TUBE));
                    mesh.push(point, normal, [0.0; 2]);
                }
            }
            let vertex = |k: u32, j: u32| start as u32 + (k % AROUND) * SIDES + j % SIDES;
            for k in 0..AROUND {
                for j in 0..SIDES {
                    let [a, b] = [vertex(k, j), vertex(k, j + 1)];
                    let [c, d] = [vertex(k + 1, j), vertex(k + 1, j + 1)];
                    mesh.indices.extend([a, c, b, b, c, d]);
                }
            }
        } else {
            const RADIUS: f64 = 0.0022;
            const AROUND: u32 = 16;
            const DOWN: u32 = 9;
            let middle = add(hole, [side * 0.0006, 0.0, 0.0]);
            for j in 0..=DOWN {
                let (ring, up) = (f64::from(j) / f64::from(DOWN) * std::f64::consts::PI).sin_cos();
                for k in 0..AROUND {
                    let (sin, cos) =
                        (f64::from(k) / f64::from(AROUND) * std::f64::consts::TAU).sin_cos();
                    let normal = [ring * sin, up, ring * cos];
                    mesh.push(add(middle, scale(normal, RADIUS)), normal, [0.0; 2]);
                }
            }
            for j in 0..DOWN {
                for k in 0..AROUND {
                    let at = |j: u32, k: u32| start as u32 + j * AROUND + k % AROUND;
                    let [a, b, c, d] = [at(j, k), at(j, k + 1), at(j + 1, k), at(j + 1, k + 1)];
                    mesh.indices.extend([a, c, b, b, c, d]);
                }
            }
        }
    }
    let count = mesh.positions.len();
    mesh.surface.resize(count, [metal, 0.0, 0.0, 0.0]);
    mesh
}

/// Press the points of the solid hair under a hat.
pub(crate) fn press_all(cover: &Cover, points: &mut [[f32; 3]]) {
    for point in points {
        *point = narrow(cover.press(wide(*point)));
    }
}
