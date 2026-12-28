//! Beards and eyebrows: strands that walk over the skin of each face.

mod beard;
mod brow;
mod modelled;
mod walker;

pub(crate) use beard::underlay as beard_underlay;
pub(crate) use brow::underlay as brow_underlay;
pub(crate) use walker::smooth;
use walker::{Patch, Walker};

use crate::appearance::Appearance;
use crate::hair::spaced;
use crate::math::{Vec3, blend, cross, length, lerp, narrow, smoothstep, sub, wide};
use crate::mesh::{Detail, REDUCED_FRACTION};
use crate::random::{Grid, RandomStream, StaticStream, hash_unit, value_noise};

const KIND_TERMINAL: u8 = 0;
const KIND_STRAY: u8 = 1;
const KIND_FINE: u8 = 2;
/// Minimum height of hair above the skin (m).
const CLEARANCE: f64 = 0.000_06;
const EAR_Z: f64 = 0.017451;
const EDGE_NOISE: u32 = 0x1f83_d9ab;

/// Appearance fields per render vertex.
pub(crate) struct FacialFields {
    pub brow_t: Vec<f32>,
    pub brow_d: Vec<f32>,
    pub beard_upper: Vec<f32>,
    pub beard_lower: Vec<f32>,
    pub mouth_dx: Vec<f32>,
    pub mouth_dy: Vec<f32>,
    pub scalp: Vec<f32>,
    pub scalp_front: Vec<f32>,
    pub lip: Vec<f32>,
    pub mouth_sock: Vec<f32>,
    pub ear: Vec<f32>,
    pub eye_socket: Vec<f32>,
}

/// Field values that place beard hair at a point.
#[derive(Clone, Copy)]
struct BeardSpot {
    upper: f64,
    lower: f64,
    dx: f64,
    dy: f64,
    front: f64,
    lip: f64,
    mouth_sock: f64,
    noise: f64,
    /// Fades the beard out behind the jaw angle.
    posterior: f64,
}

/// Field values that place eyebrow hair at a point.
#[derive(Clone, Copy)]
struct BrowSpot {
    /// Along the brow (0..1) and across it (mm).
    t: f64,
    d: f64,
    noise: f64,
}

/// Skin point where a hair may grow.
struct Follicle<S> {
    triangle: usize,
    weights: Vec3,
    spot: S,
}

/// Follicles of one zone, in a fixed random order.
struct Zone<S> {
    patch: Patch,
    follicles: Vec<Follicle<S>>,
    /// Render vertices of the zone, for the tint under the hair.
    vertices: Vec<(u32, S)>,
}

pub(crate) struct FacialHair {
    fields: FacialFields,
    brow: Zone<BrowSpot>,
    brow_places: modelled::Places,
    beard: Zone<BeardSpot>,
    /// In front of the ears, up to the hair.
    sideburns: Zone<BeardSpot>,
    /// Follicles whose hair the beard clumps around, and the nearest one of each follicle.
    clump_seeds: Vec<usize>,
    clump_of: Vec<Option<usize>>,
}

/// Head being groomed.
pub(crate) struct Skin<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub seed: u32,
    pub detail: Detail,
}

impl Skin<'_> {
    fn walker<'a, S>(&'a self, zone: &'a Zone<S>, follicle: &Follicle<S>) -> Walker<'a> {
        let Follicle {
            triangle, weights, ..
        } = *follicle;
        Walker::new(&zone.patch, self.positions, self.normals, triangle, weights)
    }
}

impl FacialHair {
    pub fn build(
        positions: &[[f32; 3]],
        sources: &[u32],
        skin: &[[u32; 3]],
        fields: FacialFields,
        landmarks: &[Vec3],
    ) -> Self {
        let f = &fields;
        let read = |field: &[f32], v: usize| f64::from(field[v]);
        let lid_top = [
            landmarks[37][1].max(landmarks[38][1]),
            landmarks[43][1].max(landmarks[44][1]),
        ];
        let nose_base = landmarks[33][1];
        let nose_half_width = landmarks[31][0].abs().max(landmarks[35][0].abs());
        let azimuth = |[x, _, z]: Vec3| x.abs().atan2(z - EAR_Z);
        let jaw_angles = [landmarks[2], landmarks[14]].map(|p| (azimuth(p), p[1]));
        let side = |x: f64| usize::from(x >= 0.0);

        let count = positions.len();
        let mut in_brow = vec![false; count];
        let mut in_beard = vec![false; count];
        let mut in_sideburns = vec![false; count];
        let mut noise = vec![0f32; count];
        let mut posterior = vec![0f32; count];
        for v in 0..count {
            let point = wide(positions[v]);
            let [x, y, _] = point;
            let (brow_t, brow_d) = (read(&f.brow_t, v), read(&f.brow_d, v));
            let front = read(&f.scalp_front, v);
            let (ear, socket) = (read(&f.ear, v), read(&f.eye_socket, v));
            in_brow[v] = brow_t > -0.35
                && brow_t < 1.5
                && brow_d > -14.0
                && brow_d < 16.0
                && front > 0.3
                && socket < 0.35
                && ear < 0.2
                && y > lid_top[side(x)] + 0.0015;
            let nose = y > nose_base - 0.0008 && x.abs() < nose_half_width + 0.005;
            in_beard[v] = ear < 0.35
                && socket < 0.2
                && read(&f.mouth_sock, v) < 0.5
                && read(&f.beard_upper, v) < 18.0
                && read(&f.beard_lower, v) > -24.0
                && front > -0.15
                && !nose;
            in_sideburns[v] = ear < 0.35
                && socket < 0.2
                && (-0.05..0.62).contains(&front)
                && (-6.0..100.0).contains(&read(&f.mouth_dy, v))
                && read(&f.scalp, v) < 9.0;
            if !in_brow[v] && !in_beard[v] && !in_sideburns[v] {
                continue;
            }
            noise[v] = value_noise(point.map(|value| value * 260.0), EDGE_NOISE) as f32;
            // Behind the jaw angle the edge slants forward down the neck.
            let (jaw_azimuth, jaw_y) = jaw_angles[side(x)];
            let edge =
                jaw_azimuth - 5.0 * (jaw_y - y).max(0.0) + (f64::from(noise[v]) - 0.5) * 0.08;
            let behind = smoothstep(edge - 0.09, edge + 0.05, azimuth(point));
            let above = smoothstep(jaw_y - 0.004, jaw_y + 0.008, y);
            posterior[v] = lerp(1.0 - behind, 1.0, above) as f32;
        }

        let brow_spot = |mix: &dyn Fn(&[f32]) -> f64, noise: f64| BrowSpot {
            t: mix(&f.brow_t),
            d: mix(&f.brow_d),
            noise,
        };
        let beard_spot = |mix: &dyn Fn(&[f32]) -> f64, noise: f64| BeardSpot {
            upper: mix(&f.beard_upper),
            lower: mix(&f.beard_lower),
            dx: mix(&f.mouth_dx),
            dy: mix(&f.mouth_dy),
            front: mix(&f.scalp_front),
            lip: mix(&f.lip),
            mouth_sock: mix(&f.mouth_sock),
            noise,
            posterior: mix(&posterior),
        };
        let shape = Shape {
            positions,
            sources,
            skin,
            noise: &noise,
        };
        let brow = shape.zone(&in_brow, 5.0, 0x6a09_e667, brow_spot);
        let beard = shape.zone(&in_beard, 1.0, 0xbb67_ae85, beard_spot);
        let sideburns = shape.zone(&in_sideburns, 1.0, 0x510e_527f, beard_spot);

        let brow_places = modelled::Places::new(&brow, |index| {
            shape.place(&brow.patch, &brow.follicles[index])[0]
        });

        const CLUMP_SPACING: f64 = 0.0042;
        let places: Vec<Vec3> = beard
            .follicles
            .iter()
            .map(|follicle| shape.place(&beard.patch, follicle))
            .collect();
        let tries = (places.len() as f64 * 0.4).round() as usize;
        let clump_seeds = spaced(places[..tries].iter().copied(), CLUMP_SPACING);
        let mut grid = Grid::new(CLUMP_SPACING);
        for (seed, &follicle) in clump_seeds.iter().enumerate() {
            grid.insert(seed as u32, places[follicle]);
        }
        let clump_of = places
            .iter()
            .map(|&place| {
                let gap = |&seed: &u32| length(sub(places[clump_seeds[seed as usize]], place));
                let nearest = |ring: i32, shell: bool| {
                    grid.near(place, ring, shell)
                        .min_by(|a, b| gap(a).total_cmp(&gap(b)))
                };
                nearest(1, false)
                    .or_else(|| nearest(2, true))
                    .map(|seed| seed as usize)
            })
            .collect();
        Self {
            fields,
            brow,
            brow_places,
            beard,
            sideburns,
            clump_seeds,
            clump_of,
        }
    }

    /// Hair density under the strands per render vertex: beard, eyebrows.
    pub fn underlay(&self, appearance: &Appearance, vertex_count: usize) -> Vec<[f32; 2]> {
        let mut tint = vec![[0f32; 2]; vertex_count];
        if let Some(groom) = beard::groom(&appearance.beard_style) {
            for &(vertex, spot) in &self.beard.vertices {
                // The tint runs up to the red of the lips.
                let skin = BeardSpot {
                    lip: spot.lip.min(0.13),
                    ..spot
                };
                let density = groom.density_at(&skin) * (1.0 - smoothstep(0.22, 0.6, spot.lip));
                tint[vertex as usize][0] = density as f32;
            }
        }
        if let Some(groom) = beard::sideburns(&appearance.beard_style) {
            for (vertex, spot) in &self.sideburns.vertices {
                let density = groom.density_at(spot) as f32;
                let tint = &mut tint[*vertex as usize][0];
                *tint = tint.max(density);
            }
        }
        let style = &appearance.brow_style;
        for (vertex, spot) in &self.brow.vertices {
            tint[*vertex as usize][1] = brow::groom(style).density_at(style, spot) as f32;
        }
        tint
    }
}

struct Shape<'a> {
    positions: &'a [[f32; 3]],
    sources: &'a [u32],
    skin: &'a [[u32; 3]],
    noise: &'a [f32],
}

impl Shape<'_> {
    fn place<S>(&self, patch: &Patch, follicle: &Follicle<S>) -> Vec3 {
        let corners = patch.triangles[follicle.triangle];
        let point = blend(
            corners.map(|v| wide(self.positions[v as usize])),
            follicle.weights,
        );
        wide(narrow(point))
    }

    /// Scatter follicles over the triangles whose corners are all in the zone.
    fn zone<S>(
        &self,
        inside: &[bool],
        per_mm2: f64,
        salt: u32,
        spot: impl Fn(&dyn Fn(&[f32]) -> f64, f64) -> S,
    ) -> Zone<S> {
        let mut stream = StaticStream(salt);
        let mut triangles = Vec::new();
        let mut candidates = Vec::new();
        for &triangle in self.skin {
            let [a, b, c] = triangle.map(|vertex| wide(self.positions[vertex as usize]));
            let area = 0.5 * length(cross(sub(b, a), sub(c, a)));
            if area > 1e-10 && triangle.iter().all(|&vertex| inside[vertex as usize]) {
                let points = stream.triangle_points(per_mm2 * area * 1e6);
                candidates.extend(points.map(|weights| (triangles.len(), weights)));
                triangles.push(triangle);
            }
        }
        let patch = Patch::new(triangles, self.sources);
        let follicles = stream
            .shuffled(candidates.len())
            .into_iter()
            .map(|index| {
                let (triangle, weights) = candidates[index];
                let weights = wide(narrow(weights));
                let corners = patch.triangles[triangle];
                let place = blend(corners.map(|v| wide(self.positions[v as usize])), weights);
                let noise = value_noise(place.map(|value| value * 260.0), EDGE_NOISE);
                let mix = |field: &[f32]| {
                    let sum: f64 = (0..3)
                        .map(|k| weights[k] * f64::from(field[corners[k] as usize]))
                        .sum();
                    f64::from(sum as f32)
                };
                let spot = spot(&mix, f64::from(noise as f32));
                Follicle {
                    triangle,
                    weights,
                    spot,
                }
            })
            .collect();
        let vertices = (0..inside.len())
            .filter(|&vertex| inside[vertex])
            .map(|vertex| {
                let read = |field: &[f32]| f64::from(field[vertex]);
                (vertex as u32, spot(&read, self.noise[vertex].into()))
            })
            .collect();
        Zone {
            patch,
            follicles,
            vertices,
        }
    }
}

impl<S> Zone<S> {
    /// Follicles that carry hair, with whether each is in the reduced level of detail.
    fn accept(
        &self,
        skin: &Skin,
        salt: u32,
        probability: impl Fn(&S) -> f64,
        allowed: impl Fn(&Follicle<S>) -> bool,
    ) -> Vec<(usize, bool)> {
        let reduced = (self.follicles.len() as f64 * REDUCED_FRACTION).round() as usize;
        let limit = if skin.detail == Detail::Reduced {
            reduced
        } else {
            self.follicles.len()
        };
        self.follicles[..limit]
            .iter()
            .enumerate()
            .filter(|(slot, follicle)| {
                let probability = f64::from(probability(&follicle.spot) as f32);
                probability > 0.0
                    && hash_unit(skin.seed, *slot as u32, salt) < probability
                    && allowed(follicle)
            })
            .map(|(slot, _)| (slot, slot < reduced))
            .collect()
    }

    /// Render vertex nearest to a follicle.
    fn vertex(&self, follicle: &Follicle<S>) -> u32 {
        let [a, b, c] = follicle.weights;
        let corner = if a >= b && a >= c {
            0
        } else if b >= c {
            1
        } else {
            2
        };
        self.patch.triangles[follicle.triangle][corner]
    }
}

fn draws<const N: usize>(seed: u32, slot: usize, salt: u32) -> [f64; N] {
    let mut random = RandomStream::new(seed, slot as u32, salt);
    std::array::from_fn(|_| random.next())
}

/// Rotate a surface direction around the unit normal.
fn turn(direction: Vec3, normal: Vec3, angle: f64) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    crate::math::add(
        crate::math::scale(direction, cos),
        crate::math::scale(cross(normal, direction), sin),
    )
}
