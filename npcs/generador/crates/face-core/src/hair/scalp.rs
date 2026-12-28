//! Hair roots on the average head, shared by every player.

use super::collision::{HeadMapTable, NECK_AXIS};
use crate::math::{Vec3, blend, cross, dot, length, narrow, smoothstep, sub, wide};
use crate::random::{Grid, StaticStream, value_noise};

const CANDIDATES: f64 = 40_000.0;
const GUIDE_SPACING: f64 = 0.0055;
/// Skin below this height is under the jersey.
const HIDDEN_BELOW: f64 = 0.175;

/// Place on the scalp where a strand may grow.
pub(super) struct Root {
    pub corners: [u32; 3],
    pub weights: [f32; 3],
    /// Position on the average head.
    pub position: Vec3,
    /// Height above the hairline curve (mm).
    pub scalp: f64,
    pub noise: f64,
    pub region: Region,
    /// Three nearest guides and their weights.
    pub guides: [(usize, f64); 3],
}

impl Root {
    /// Head vertex nearest to the root.
    pub fn vertex(&self) -> u32 {
        let [a, b, c] = self.weights;
        let corner = if a >= b && a >= c {
            0
        } else if b >= c {
            1
        } else {
            2
        };
        self.corners[corner]
    }
}

/// How much a root belongs to each part of the head, 0..1.
pub(super) struct Region {
    pub hairline_front: f64,
    pub hairline_back: f64,
    pub off_front: f64,
    pub top: f64,
    pub fringe: f64,
    pub back: f64,
    pub nape: f64,
}

pub(crate) struct ScalpFields<'a> {
    pub scalp: &'a [f32],
    pub front: &'a [f32],
    pub ear: &'a [f32],
    pub eye_socket: &'a [f32],
    pub mouth_sock: &'a [f32],
    pub lip: &'a [f32],
}

/// Where hair grows.
pub(super) struct Growth {
    /// In a fixed random order: any prefix covers the scalp evenly.
    pub roots: Vec<Root>,
    /// Roots of the guide strands the others are interpolated from.
    pub guides: Vec<usize>,
}

pub(crate) struct Scalp {
    /// That of classic faces, and the one with sideburns and all the hair
    /// behind the ears.
    growths: [Growth; 2],
    pub(super) map: HeadMapTable,
    pub(super) neck: Vec<u32>,
    /// The same without the ears.
    pub(super) bare_neck: Vec<u32>,
    pub(super) shoulders: Vec<[u32; 3]>,
    /// Points (azimuth, height) of the average hairline.
    pub(super) hairline: [[f64; 2]; 8],
}

impl Scalp {
    pub fn build(
        positions: &[[f32; 3]],
        skin: &[[u32; 3]],
        cornea: &[[u32; 3]],
        fields: &ScalpFields,
        forehead_top: f64,
        ear_top: f64,
    ) -> Self {
        let at = |vertex: u32| wide(positions[vertex as usize]);
        // The jersey hides the shoulders, but the neck stays a collider inside it.
        let from_neck = |v: u32| (at(v)[0] - NECK_AXIS[0]).hypot(at(v)[2] - NECK_AXIS[1]);
        let in_neck = |v: u32| from_neck(v) < 0.075 && at(v)[1] > 0.09;
        let mut colliders: Vec<[u32; 3]> = skin
            .iter()
            .copied()
            .filter(|t| {
                t.iter().any(|&v| at(v)[1] >= HIDDEN_BELOW) || t.iter().all(|&v| in_neck(v))
            })
            .collect();
        colliders.extend(cornea);
        let on_shoulder = |v: u32| (0.1..0.21).contains(&at(v)[1]) && from_neck(v) > 0.045;
        let mut neck: Vec<u32> = skin
            .as_flattened()
            .iter()
            .copied()
            .filter(|&v| from_neck(v) < 0.1)
            .collect();
        neck.sort_unstable();
        neck.dedup();
        let (f, e) = (forehead_top, ear_top);
        Self {
            growths: [false, true].map(|whole| Growth::build(positions, skin, fields, whole)),
            map: HeadMapTable::build(positions, &colliders, skin, fields.ear),
            bare_neck: (neck.iter().copied())
                .filter(|&vertex| fields.ear[vertex as usize] < 0.2)
                .collect(),
            neck,
            shoulders: skin
                .iter()
                .copied()
                .filter(|triangle| triangle.iter().all(|&v| on_shoulder(v)))
                .collect(),
            hairline: [
                [0.0, f + 0.004],
                [0.55, f - 0.002],
                [0.95, f - 0.02],
                [1.25, e - 0.01],
                [1.55, e + 0.006],
                [1.95, e + 0.004],
                [2.35, e - 0.03],
                [std::f64::consts::PI, e - 0.06],
            ],
        }
    }

    pub(super) fn growth(&self, varied: bool) -> &Growth {
        &self.growths[usize::from(varied)]
    }
}

impl Growth {
    fn build(positions: &[[f32; 3]], skin: &[[u32; 3]], fields: &ScalpFields, whole: bool) -> Self {
        let read = |field: &[f32], vertex: u32| f64::from(field[vertex as usize]);
        let at = |vertex: u32| wide(positions[vertex as usize]);
        let grows_hair = |vertex: u32| {
            let front = read(fields.front, vertex);
            let lowest =
                -8.0 * smoothstep(0.15, 0.85, front) - 54.0 * smoothstep(0.05, 0.75, -front);
            read(fields.ear, vertex) < 0.35
                && read(fields.eye_socket, vertex) < 0.3
                && read(fields.mouth_sock, vertex) < 0.3
                && read(fields.lip, vertex) < 0.3
                && (read(fields.scalp, vertex) > lowest - 7.0
                    || whole && beside_ear(at(vertex), LONGEST_SIDEBURN) > -7.0)
        };
        let mut patches = Vec::new();
        let mut total_area = 0.0;
        for &triangle in skin
            .iter()
            .filter(|triangle| triangle.iter().all(|&v| grows_hair(v)))
        {
            let [a, b, c] = triangle.map(at);
            let area = 0.5 * length(cross(sub(b, a), sub(c, a)));
            if area > 0.0 {
                patches.push((triangle, area));
                total_area += area;
            }
        }
        let mut stream = StaticStream(0x2545_f491);
        let mut candidates = Vec::new();
        for (triangle, area) in patches {
            let points = stream.triangle_points(CANDIDATES * area / total_area);
            candidates.extend(points.map(|weights| (triangle, weights)));
        }
        let mut roots: Vec<Root> = stream
            .shuffled(candidates.len())
            .into_iter()
            .map(|index| {
                let (corners, weights) = candidates[index];
                let mix = |field: &[f32]| {
                    let sum = (0..3).fold(0.0, |s, k| s + weights[k] * read(field, corners[k]));
                    f64::from(sum as f32)
                };
                let position = wide(narrow(blend(corners.map(at), weights)));
                let front = mix(fields.front);
                let y = position[1];
                let back = smoothstep(0.05, 0.65, -front);
                Root {
                    corners,
                    weights: narrow(weights),
                    position,
                    scalp: mix(fields.scalp),
                    noise: value_noise(position.map(|value| value * 260.0), 0x3c6e_f372),
                    region: Region {
                        hairline_front: smoothstep(0.15, 0.85, front),
                        hairline_back: smoothstep(0.05, 0.75, -front),
                        off_front: 1.0 - smoothstep(0.15, 0.85, front),
                        top: smoothstep(0.345, 0.392, y),
                        fringe: smoothstep(0.3, 0.75, front) * smoothstep(0.328, 0.372, y),
                        back,
                        nape: back * (1.0 - smoothstep(0.235, 0.29, y)),
                    },
                    guides: [(0, 0.0); 3],
                }
            })
            .collect();
        let guides = spaced(roots.iter().map(|root| root.position), GUIDE_SPACING);
        link_guides(&mut roots, &guides);

        Self { roots, guides }
    }
}

/// Height (mm on the average head) that the longest sideburns come down to.
const LONGEST_SIDEBURN: f64 = 276.0;

/// How far (mm) a place of the average head is inside of the hairline around
/// the ear: down the sideburn, close over the ear, down behind it and over to
/// the nape. The shader paints the scalp the same way.
pub(super) fn beside_ear([_, y, z]: Vec3, sideburn: f64) -> f64 {
    let (z, y) = (z * 1000.0, y * 1000.0);
    if !(-70.0..70.0).contains(&z) || !(228.0..350.0).contains(&y) {
        return -100.0;
    }
    let line = [
        [57.0, 322.0],
        [53.0, sideburn],
        [38.0, sideburn],
        [35.0, 296.0],
        [30.0, 303.0],
        [10.0, 305.0],
        [3.0, 300.0],
        [-1.0, 288.0],
        [-5.0, 270.0],
        [-9.0, 252.0],
        [-22.0, 244.0],
        [-62.0, 241.0],
        [-62.0, 348.0],
        [57.0, 348.0],
    ];
    let (mut least, mut inside) = (f64::INFINITY, false);
    let mut last = line[line.len() - 1];
    for next in line {
        let (along, up) = (next[0] - last[0], next[1] - last[1]);
        let (from, over) = (z - last[0], y - last[1]);
        let t = ((from * along + over * up) / (along * along + up * up)).clamp(0.0, 1.0);
        least = least.min((from - along * t).hypot(over - up * t));
        if (last[1] > y) != (next[1] > y) && from < along * over / up {
            inside = !inside;
        }
        last = next;
    }
    if inside { least } else { -least }
}

/// Greedy subset of points at least `spacing` apart.
pub(crate) fn spaced(points: impl Iterator<Item = Vec3>, spacing: f64) -> Vec<usize> {
    let mut grid = Grid::new(spacing);
    let mut kept: Vec<(usize, Vec3)> = Vec::new();
    for (index, point) in points.enumerate() {
        let gap = |other: u32| {
            let offset = sub(kept[other as usize].1, point);
            dot(offset, offset)
        };
        if grid
            .near(point, 1, false)
            .all(|other| gap(other) >= spacing * spacing)
        {
            grid.insert(kept.len() as u32, point);
            kept.push((index, point));
        }
    }
    kept.into_iter().map(|(index, _)| index).collect()
}

fn link_guides(roots: &mut [Root], guides: &[usize]) {
    let mut grid = Grid::new(GUIDE_SPACING * 2.0);
    let places: Vec<Vec3> = guides.iter().map(|&root| roots[root].position).collect();
    for (guide, &place) in places.iter().enumerate() {
        grid.insert(guide as u32, place);
    }
    for root in roots {
        let mut best: [Option<(f64, usize)>; 3] = [None; 3];
        for ring in 0..=3 {
            if ring >= 2 && best[2].is_some() {
                break;
            }
            for guide in grid.near(root.position, ring, true) {
                let offset = sub(places[guide as usize], root.position);
                let mut candidate = Some((dot(offset, offset), guide as usize));
                for slot in &mut best {
                    let Some((distance, _)) = candidate else {
                        break;
                    };
                    if slot.is_none_or(|(other, _)| distance < other) {
                        std::mem::swap(slot, &mut candidate);
                    }
                }
            }
        }
        let nearest = best[0].map_or(0, |(_, guide)| guide);
        let found = best.map(|slot| match slot {
            Some((distance, guide)) => (guide, f64::from((1.0 / (distance + 2.25e-6)) as f32)),
            None => (nearest, 0.0),
        });
        let total: f64 = found.iter().map(|(_, weight)| weight).sum();
        root.guides = found.map(|(guide, weight)| (guide, f64::from((weight / total) as f32)));
    }
}
