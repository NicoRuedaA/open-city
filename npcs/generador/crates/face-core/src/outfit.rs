//! Jersey, glasses and hair bun, fitted to the reconstructed head.

use std::f64::consts::{PI, TAU};

use crate::math::{Vec3, add, cross, length, normalize_or, scale, sub, wide};
use crate::mesh::Mesh;
use crate::model::{Model, smooth_normals};
use crate::{Presentation, Profile, Trait};

pub(crate) const BUN_RADIUS: f64 = 0.03;

/// Jersey torso and the plane where the neck enters its collar.
#[derive(Clone, Debug)]
pub struct Bust {
    pub mesh: Mesh,
    /// Height (m) at depth `collar_z`; the plane slopes down towards the front.
    pub collar_height: f64,
    pub collar_z: f64,
    /// Whether the collar rises to the sides and the back of the neck, as on
    /// the shirts of varied faces.
    pub fitted: bool,
    /// How far (radians) it is turned under the head, towards the left of the
    /// player, and the place (x, z) of the axis.
    pub turn: f64,
    pub axis: [f64; 2],
}

/// Shape of the shoulders.
struct Build {
    half_width: f64,
    half_depth: f64,
    /// Exponent of the outline seen from above: 2 is an ellipse.
    squareness: f64,
    /// Fall from the neck to the end of the shoulders (m).
    shoulder_drop: f64,
    /// Extra fall per ring: rounds the edges off.
    slope: [f64; 11],
}

impl Build {
    fn of(profile: &Profile) -> Self {
        let Some(variation) = profile.variation() else {
            return Self {
                half_width: 0.215,
                half_depth: 0.115,
                squareness: 3.2,
                shoulder_drop: 0.020,
                slope: [0.0; 11],
            };
        };
        let full = f64::from(variation.get(Trait::Fullness)) / f64::from(Trait::MAX) - 0.5;
        let half_width = match profile.presentation() {
            Presentation::Masculine => 0.222,
            Presentation::Feminine => 0.188,
            Presentation::Neutral => 0.205,
        };
        let half_width = 0.205 + (half_width - 0.205) * profile.maturity();
        // Shoulders grow more than heads (Snyder et al. 1977): compared with
        // the head, at 10 years they are 0.84 times as broad as at 18.
        let small = 1.0 - 0.165 * profile.childhood();
        Self {
            half_width: (half_width + 0.02 * full) * small,
            half_depth: (0.112 + 0.03 * full) * small,
            squareness: 2.15,
            shoulder_drop: 0.034,
            // `shirt` has it already.
            slope: [0.0; 11],
        }
    }
}

/// Vertices per jersey ring.
pub const BUST_SEGMENTS: usize = 128;
/// Forward slope of the collar plane.
const COLLAR_SLOPE: f64 = 0.12;

impl Bust {
    /// Height (m) of a point above the collar plane.
    pub fn above_collar(&self, [x, y, z]: [f64; 3]) -> f64 {
        let (sin, cos) = self.turn.sin_cos();
        let (dx, dz) = (x - self.axis[0], z - self.axis[1]);
        let (x, z) = match self.turn == 0.0 {
            true => (x, z),
            false => (
                self.axis[0] + dx * cos - dz * sin,
                self.axis[1] + dz * cos + dx * sin,
            ),
        };
        y + COLLAR_SLOPE * (z - self.collar_z) - self.collar_height - self.rise(x, z)
    }

    /// How far (m) the collar rises over its plane. Must match `mesh.frag`.
    fn rise(&self, x: f64, z: f64) -> f64 {
        if self.fitted {
            4.0 * x * x + 0.12 * (self.collar_z - z).max(0.0)
        } else {
            0.0
        }
    }

    pub(crate) fn fit(
        neck: &[usize],
        positions: &[Vec3],
        skin: &[[u32; 3]],
        profile: &Profile,
    ) -> Self {
        let build = Build::of(profile);
        let count = neck.len() as f64;
        let average = |axis: usize| neck.iter().map(|&v| positions[v][axis]).sum::<f64>() / count;
        let (cx, cz) = (average(0), average(2));
        let top = neck
            .iter()
            .map(|&v| positions[v][1])
            .fold(f64::NEG_INFINITY, f64::max);
        let mut bust = Self {
            mesh: Mesh::default(),
            collar_height: top + 0.014,
            collar_z: cz,
            fitted: profile.variation().is_some(),
            turn: 0.0,
            axis: [0.0; 2],
        };

        // Where the collar plane cuts the neck, as (angle, radius) around its axis.
        let mut cuts: Vec<(f64, f64)> = Vec::new();
        for triangle in skin {
            for edge in 0..3 {
                let a = positions[triangle[edge] as usize];
                let b = positions[triangle[(edge + 1) % 3] as usize];
                let (da, db) = (bust.above_collar(a), bust.above_collar(b));
                if (da < 0.0) == (db < 0.0) {
                    continue;
                }
                let t = da / (da - db);
                let x = a[0] + (b[0] - a[0]) * t - cx;
                let z = a[2] + (b[2] - a[2]) * t - cz;
                cuts.push((x.atan2(z), x.hypot(z)));
            }
        }
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (first, last) = (cuts[0], cuts[cuts.len() - 1]);
        cuts.insert(0, (last.0 - TAU, last.1));
        cuts.push((first.0 + TAU, first.1));
        let turn = |index: usize| -PI + index as f64 / BUST_SEGMENTS as f64 * TAU;
        let mut radii: Vec<f64> = (0..BUST_SEGMENTS)
            .map(|index| {
                let angle = turn(index);
                let next = 1 + cuts[1..].partition_point(|cut| cut.0 < angle);
                let (left, right) = (cuts[next - 1], cuts[next]);
                let t = (angle - left.0) / (right.0 - left.0).max(1e-9);
                left.1 + (right.1 - left.1) * t
            })
            .collect();
        if bust.fitted {
            radii = around_neck(&radii);
        }
        let neckline: Vec<Vec3> = (0..BUST_SEGMENTS)
            .map(|index| {
                let (angle, radius) = (turn(index), radii[index]);
                let (x, z) = (cx + angle.sin() * radius, cz + angle.cos() * radius);
                let plane = bust.collar_height - COLLAR_SLOPE * angle.cos() * radius;
                [x, plane + bust.rise(x, z), z]
            })
            .collect();

        // blend towards the shoulders, drop, outward offset (0 = shoulder ring), texture v
        const RINGS: [[f64; 4]; 11] = [
            [0.0, 0.001, 0.0008, 0.0],
            [0.0, -0.001, 0.0025, 0.015],
            [0.0, 0.009, 0.003, 0.085],
            [0.025, 0.011, 0.0025, 0.11],
            [0.07, 0.012, 0.001, 0.14],
            [0.3, 0.003, 0.0, 0.3],
            [0.62, 0.005, 0.0, 0.5],
            [0.84, 0.008, 0.0, 0.64],
            [0.95, 0.018, 0.0, 0.74],
            [1.0, 0.065, 0.0, 0.84],
            [1.0, 0.22, 0.0, 1.0],
        ];
        let round = |value: f64| value.signum() * value.abs().powf(2.0 / build.squareness);
        // blend, drop, offset, texture v, and extra fall of every ring
        let rings: Vec<([f64; 4], f64)> = if profile.variation().is_some() {
            shirt()
        } else {
            RINGS.into_iter().zip(build.slope).collect()
        };
        let count = rings.len();
        let mut points = Vec::with_capacity(count * BUST_SEGMENTS);
        for (row, ([blend, drop, offset, v], slope)) in rings.into_iter().enumerate() {
            let drop = drop + slope;
            for (index, &[x, y, z]) in neckline.iter().enumerate() {
                let (sin, cos) = (x - cx).atan2(z - cz).sin_cos();
                let shoulder_x = cx + build.half_width * round(sin);
                let shoulder_z = cz - 0.012 + build.half_depth * round(cos);
                let lateral = sin.abs().powf(1.6);
                let shoulder_y = bust.collar_height - 0.026 - build.shoulder_drop * lateral;
                let hang = if row == count - 1 {
                    1.0
                } else {
                    0.35 + 0.65 * lateral
                };
                // Collarbones, the pit between them and the muscles from the
                // neck to the shoulders show through the cloth.
                let relief = if profile.variation().is_some() {
                    let front = smooth(0.25, 0.75, cos);
                    let bone = bell(blend, 0.36, 0.13) * bell(sin.abs(), 0.62, 0.26);
                    let pit = bell(blend, 0.12, 0.12) * bell(sin, 0.0, 0.22);
                    let muscle = bell(blend, 0.22, 0.20) * bell(cos, -0.15, 0.42);
                    0.0050 * bone * front - 0.0045 * pit * front + 0.0060 * muscle
                } else {
                    0.0
                };
                points.push([
                    x + (shoulder_x - x) * blend + sin * offset,
                    if offset > 0.0 {
                        y - drop
                    } else {
                        (y - 0.012) + (shoulder_y - (y - 0.012)) * blend - drop * hang + relief
                    },
                    z + (shoulder_z - z) * blend + cos * offset,
                ]);
                bust.mesh
                    .uvs
                    .push([(index as f64 / BUST_SEGMENTS as f64) as f32, v as f32]);
            }
        }
        let segments = BUST_SEGMENTS as u32;
        for row in 0..count as u32 - 1 {
            for index in 0..segments {
                let a = row * segments + index;
                let b = row * segments + (index + 1) % segments;
                let (c, d) = (a + segments, b + segments);
                bust.mesh.indices.extend([a, c, b, b, c, d]);
            }
        }
        bust.mesh.positions = points.iter().map(|&p| crate::math::narrow(p)).collect();
        let stored: Vec<Vec3> = bust.mesh.positions.iter().map(|&p| wide(p)).collect();
        bust.mesh.normals = smooth_normals(&stored, bust.mesh.indices.as_chunks::<3>().0);
        bust
    }
}

/// A band around a neck spans its hollows, and has none of its corners.
fn around_neck(radii: &[f64]) -> Vec<f64> {
    let count = radii.len();
    let soft = |radii: &[f64], wide: i32| -> Vec<f64> {
        (0..count as i32)
            .map(|index| {
                let (mut sum, mut all) = (0.0, 0.0);
                for off in -3 * wide..=3 * wide {
                    let share = (-f64::from(off * off) / f64::from(wide * wide)).exp();
                    sum += share * radii[(index + off).rem_euclid(count as i32) as usize];
                    all += share;
                }
                sum / all
            })
            .collect()
    };
    let mut band = radii.to_vec();
    for wide in [8, 6, 4] {
        let wider = soft(&band, wide);
        band = (radii.iter().zip(wider))
            .map(|(&neck, band)| band.max(neck))
            .collect();
    }
    soft(&band, 2)
}

fn smooth(low: f64, high: f64, value: f64) -> f64 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bell(value: f64, middle: f64, width: f64) -> f64 {
    (-((value - middle) / width).powi(2)).exp()
}

/// Rings of the shirts of varied faces, as in [`Bust::fit`]: a ribbed collar
/// with a thickness, and round shoulders.
fn shirt() -> Vec<([f64; 4], f64)> {
    const COLLAR: [[f64; 4]; 9] = [
        [0.0, 0.004, 0.0004, 0.0],
        [0.0, 0.0002, 0.0006, 0.01],
        [0.0, -0.0014, 0.0016, 0.02],
        [0.0, -0.0014, 0.0029, 0.03],
        [0.0, 0.0004, 0.0040, 0.045],
        [0.0, 0.0055, 0.0046, 0.07],
        [0.0, 0.0105, 0.0043, 0.09],
        [0.0, 0.0140, 0.0034, 0.105],
        [0.0, 0.0150, 0.0022, 0.115],
    ];
    // blend, fall, texture v
    const SHIRT: [[f64; 3]; 11] = [
        [0.012, 0.0020, 0.125],
        [0.05, 0.0020, 0.14],
        [0.16, 0.0015, 0.20],
        [0.30, 0.0035, 0.30],
        [0.46, 0.0055, 0.40],
        [0.62, 0.0110, 0.50],
        [0.77, 0.0200, 0.60],
        [0.89, 0.0340, 0.69],
        [0.965, 0.0560, 0.77],
        [1.0, 0.0920, 0.86],
        [1.0, 0.2200, 1.0],
    ];
    const STEPS: usize = 3;
    let mut rings: Vec<([f64; 4], f64)> = COLLAR.iter().map(|&ring| (ring, 0.0)).collect();
    let last = SHIRT.len() - 1;
    for from in 0..last {
        let at = |k: usize| SHIRT[k.min(last)];
        let (a, b, c, d) = (
            at(from.saturating_sub(1)),
            at(from),
            at(from + 1),
            at(from + 2),
        );
        for step in 0..STEPS {
            // A smooth line through all of them.
            let t = step as f64 / STEPS as f64;
            let [blend, drop, v] = [0, 1, 2].map(|k| {
                let bend = 2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k];
                let turn = 3.0 * (b[k] - c[k]) + d[k] - a[k];
                b[k] + 0.5 * t * (c[k] - a[k] + t * (bend + t * turn))
            });
            rings.push(([blend.min(1.0), drop, 0.0, v], 0.0));
        }
    }
    let [blend, drop, v] = SHIRT[last];
    rings.push(([blend, drop, 0.0, v], 0.0));
    rings
}

/// Tube around a polyline.
fn tube(points: &[Vec3], radius: f64, closed: bool, sides: usize, reference: Vec3) -> Mesh {
    let count = points.len();
    let mut mesh = Mesh::default();
    for (index, &point) in points.iter().enumerate() {
        let neighbor = |step: usize| {
            if closed {
                (index + count + step - 1) % count
            } else {
                (index + step).clamp(1, count) - 1
            }
        };
        let tangent = normalize_or(sub(points[neighbor(2)], points[neighbor(0)]), [0.0; 3]);
        let mut side = cross(tangent, reference);
        if length(side) < 1e-6 {
            side = cross(tangent, [1.0, 0.0, 0.0]);
        }
        let side = normalize_or(side, [0.0; 3]);
        let up = cross(side, tangent);
        for ring in 0..sides {
            let (sin, cos) = (ring as f64 / sides as f64 * TAU).sin_cos();
            let normal = add(scale(side, cos), scale(up, sin));
            let uv = [index as f64 / count as f64, ring as f64 / sides as f64];
            mesh.push(add(point, scale(normal, radius)), normal, uv);
        }
    }
    for index in 0..if closed { count } else { count - 1 } {
        let next = (index + 1) % count;
        for ring in 0..sides {
            let turn = (ring + 1) % sides;
            let [a, b, c, d] = [
                index * sides + ring,
                index * sides + turn,
                next * sides + ring,
                next * sides + turn,
            ]
            .map(|vertex| vertex as u32);
            mesh.indices.extend([a, c, b, b, c, d]);
        }
    }
    mesh
}

#[derive(Clone, Debug)]
pub struct Glasses {
    pub frames: Mesh,
    pub lenses: Mesh,
    /// Linear color of the frame.
    pub color: Vec3,
    /// 1 for metal, 0 for plastic.
    pub metal: f64,
    /// Linear color of the ends of metal temples.
    pub tips: Vec3,
}

/// Size, corners (2 is an ellipse; more is squarer), thickness of the rims (m)
/// and color of the glasses of the original project.
const HEIGHT: f64 = 0.66;
const CORNERS: [f64; 2] = [3.2, 2.6];
const RIM: f64 = 0.0013;
const COLOR: Vec3 = [0.018, 0.016, 0.015];

impl Glasses {
    /// The glasses that the original project gives to classic faces.
    pub(crate) fn fit(model: &Model, positions: &[Vec3], landmarks: &[Vec3]) -> Self {
        const UP: Vec3 = [0.0, 1.0, 0.0];
        const OUTLINE: usize = 40;
        struct Rim {
            side: f64,
            center: Vec3,
            half_width: f64,
            half_height: f64,
        }
        let (tilt_sin, tilt_cos) = 0.14f64.sin_cos();
        let plane = [0.0, tilt_sin, tilt_cos];
        let brow_front = landmarks[19][2].max(landmarks[24][2]);
        let (mut frames, mut lenses) = (Mesh::default(), Mesh::default());
        let rims = [(-1.0, 36, 36, 39), (1.0, 42, 45, 42)].map(|(side, first, outer, inner)| {
            let eye = (first..first + 6).fold([0.0; 3], |sum, index| {
                add(sum, scale(landmarks[index], 1.0 / 6.0))
            });
            let width = (landmarks[outer][0] - landmarks[inner][0]).abs();
            let half_width = width * 0.98 + 0.002;
            let half_height = half_width * HEIGHT;
            let center = [
                eye[0] + side * 0.0025,
                eye[1] + 0.0015,
                (brow_front + 0.004).max(eye[2] + 0.015),
            ];
            let outline: Vec<Vec3> = (0..OUTLINE)
                .map(|index| {
                    let (s, c) = (index as f64 / OUTLINE as f64 * TAU).sin_cos();
                    let x = half_width * c.signum() * c.abs().powf(2.0 / CORNERS[0]);
                    let y = half_height
                        * s.signum()
                        * s.abs().powf(2.0 / CORNERS[1])
                        * if s < 0.0 { 0.92 } else { 1.0 };
                    add(center, [x, y * tilt_cos, -y * tilt_sin])
                })
                .collect();
            frames.append(tube(&outline, RIM, true, 7, plane));
            let mut lens = Mesh::default();
            lens.push(center, plane, [0.5, 0.5]);
            for (index, &point) in outline.iter().enumerate() {
                lens.push(
                    add(center, scale(sub(point, center), 0.97)),
                    plane,
                    [0.0, 0.0],
                );
                lens.indices
                    .extend([0, 1 + index as u32, 1 + ((index + 1) % OUTLINE) as u32]);
            }
            lenses.append(lens);
            Rim {
                side,
                center,
                half_width,
                half_height,
            }
        });

        let [right, left] = &rims;
        let bridge_y = (right.center[1] + left.center[1]) / 2.0 + right.half_height * 0.35;
        let bridge_z = (landmarks[28][2] + 0.004).max(right.center[2]);
        let start = right.center[0] + right.half_width;
        let end = left.center[0] - left.half_width;
        let bridge: Vec<Vec3> = (0..=8)
            .map(|index| {
                let t = f64::from(index) / 8.0;
                let lift = (PI * t).sin();
                [
                    start + (end - start) * t,
                    bridge_y + 0.003 * lift,
                    right.center[2] + (bridge_z - right.center[2]) * lift,
                ]
            })
            .collect();
        frames.append(tube(&bridge, RIM - 0.0001, false, 6, UP));
        for rim in &rims {
            let (ear, contour) = if rim.side < 0.0 {
                ("rightEarTop", 0)
            } else {
                ("leftEarTop", 16)
            };
            let ear = positions[model.fixed_vertex(ear)];
            let start = [
                rim.center[0] + rim.side * rim.half_width,
                rim.center[1] + rim.half_height * 0.35,
                rim.center[2],
            ];
            let hinge = [start[0] + rim.side * 0.004, start[1], start[2] - 0.012];
            let side = rim.side * (landmarks[contour][0].abs() + 0.006).max(hinge[0].abs());
            let end = [ear[0] + rim.side * 0.004, ear[1] + 0.002, ear[2] - 0.006];
            let mut path = vec![start, hinge];
            path.extend((1..=6).map(|index| {
                let t = f64::from(index) / 6.0;
                [
                    side + (end[0] - side) * t * t,
                    hinge[1] + (end[1] - hinge[1]) * t,
                    hinge[2] + (end[2] - hinge[2]) * t,
                ]
            }));
            frames.append(tube(&path, RIM - 0.0002, false, 6, UP));
        }
        Self {
            frames,
            lenses,
            color: COLOR,
            metal: 0.0,
            tips: COLOR,
        }
    }
}

/// Core of a hair bun; its strands wind around it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bun {
    pub center: Vec3,
    pub radius: f64,
    /// Axis out of the head.
    pub normal: Vec3,
    pub base: Vec3,
    pub root: u32,
}

impl Bun {
    pub fn seat(base: Vec3, normal: Vec3, root: u32, radius: f64) -> Self {
        let center = add(base, scale(normal, radius * 0.72));
        Self {
            center,
            radius,
            normal,
            base,
            root,
        }
    }

    pub fn core(&self) -> Mesh {
        const RINGS: u32 = 12;
        const SEGMENTS: u32 = 18;
        let mut mesh = Mesh::default();
        for ring in 0..=RINGS {
            let v = f64::from(ring) / f64::from(RINGS);
            for segment in 0..=SEGMENTS {
                let u = f64::from(segment) / f64::from(SEGMENTS);
                let ((sin_v, cos_v), (sin_u, cos_u)) = ((v * PI).sin_cos(), (u * TAU).sin_cos());
                let [x, y, z] = [sin_v * cos_u, cos_v, sin_v * sin_u];
                let offset = scale([x, y * 0.86, z * 0.92], self.radius);
                let normal = normalize_or([x, y / 0.86, z / 0.92], [0.0; 3]);
                mesh.push(add(self.center, offset), normal, [u, v]);
                if ring < RINGS && segment < SEGMENTS {
                    let a = ring * (SEGMENTS + 1) + segment;
                    let b = a + SEGMENTS + 1;
                    mesh.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
        }
        mesh
    }
}
