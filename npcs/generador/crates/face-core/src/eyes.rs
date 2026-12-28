//! Eyelashes, tear line and iris, fitted to the reconstructed eyelids.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::f64::consts::{PI, TAU};

use crate::appearance::{fill, hair_color};
use crate::math::{
    Vec3, add, cross, dot, length, lerp, lerp3, linear_to_srgb, luminance, normalize_or,
    orthogonal, round_to, scale, smoothstep, srgb_to_linear, sub, wide,
};
use crate::mesh::Mesh;
use crate::model::Model;
use crate::random::{Randomizer, hash_seed};
use crate::table::Table;
use crate::{Presentation, Profile, Trait};

/// Lid contact angles per eye.
pub const CONTACT_SAMPLES: usize = 32;
/// Rings around the lid margin: negative on the outer skin, positive inside the socket.
const MIN_DEPTH: i32 = -4;
const MAX_DEPTH: i32 = 5;
const DEPTHS: usize = (MAX_DEPTH - MIN_DEPTH + 1) as usize;

const LASH_SEGMENTS: usize = 6;
const LASH_CLUMP_PULL: f64 = 0.8;

/// Solve a small dense system by Gaussian elimination with pivoting.
fn solve<const N: usize>(mut matrix: [[f64; N]; N], mut rhs: [f64; N]) -> Option<[f64; N]> {
    for column in 0..N {
        let pivot = (column..N)
            .max_by(|&a, &b| matrix[a][column].abs().total_cmp(&matrix[b][column].abs()))?;
        matrix.swap(column, pivot);
        rhs.swap(column, pivot);
        if matrix[column][column].abs() < 1e-18 {
            return None;
        }
        for row in column + 1..N {
            let pivot = matrix[column];
            let factor = matrix[row][column] / pivot[column];
            for (value, above) in matrix[row].iter_mut().zip(pivot).skip(column) {
                *value -= factor * above;
            }
            rhs[row] -= factor * rhs[column];
        }
    }
    for row in (0..N).rev() {
        let known: f64 = (row + 1..N).map(|k| matrix[row][k] * rhs[k]).sum();
        rhs[row] = (rhs[row] - known) / matrix[row][row];
    }
    Some(rhs)
}

/// Least-squares fit of `row . x = value`.
fn fit<const N: usize>(samples: impl Iterator<Item = ([f64; N], f64)>) -> Option<[f64; N]> {
    let mut matrix = [[0.0; N]; N];
    let mut rhs = [0.0; N];
    for (row, value) in samples {
        for i in 0..N {
            rhs[i] += row[i] * value;
            for j in 0..N {
                matrix[i][j] += row[i] * row[j];
            }
        }
    }
    solve(matrix, rhs)
}

#[derive(Clone, Copy, Debug)]
pub struct Sphere {
    pub center: Vec3,
    pub radius: f64,
}

impl Sphere {
    pub(crate) fn fit(positions: &[Vec3], vertices: &[usize]) -> Self {
        let samples = vertices.iter().map(|&vertex| {
            let p = positions[vertex];
            ([2.0 * p[0], 2.0 * p[1], 2.0 * p[2], 1.0], dot(p, p))
        });
        let [x, y, z, d] = fit(samples).expect("eyeball vertices lie on a sphere");
        let center = [x, y, z];
        Self {
            center,
            radius: (d + dot(center, center)).sqrt(),
        }
    }
}

/// Turn an eyeball to the side and up (radians).
fn turn_ball(positions: &mut [Vec3], ball: &[usize], center: Vec3, [yaw, pitch]: [f64; 2]) {
    for &vertex in ball {
        let [x, y, z] = sub(positions[vertex], center);
        let (y, z) = (
            y * pitch.cos() + z * pitch.sin(),
            z * pitch.cos() - y * pitch.sin(),
        );
        let turned = [
            x * yaw.cos() + z * yaw.sin(),
            y,
            z * yaw.cos() - x * yaw.sin(),
        ];
        positions[vertex] = add(center, turned);
    }
}

/// An eyeball that nothing bends: what moves the skin around the eyes would
/// take points of it along, which turns the iris up and makes it oval.
pub(crate) struct Eyeball {
    pub ball: Vec<usize>,
    pub sclera: Vec<usize>,
    pub pupil: Vec<usize>,
}

impl Eyeball {
    /// Turn it until it looks straight ahead.
    pub fn look_ahead(&self, positions: &mut [Vec3]) {
        let center = Sphere::fit(positions, &self.sclera).center;
        let [x, y, z] = sub(average(positions, &self.pupil), center);
        let turn = [-x.atan2(z), -y.atan2(x.hypot(z))];
        // First sideways: afterwards the axis lies in the middle plane.
        turn_ball(positions, &self.ball, center, [turn[0], 0.0]);
        turn_ball(positions, &self.ball, center, [0.0, turn[1]]);
    }

    pub fn shape(&self, positions: &[Vec3]) -> Vec<Vec3> {
        self.ball.iter().map(|&v| positions[v]).collect()
    }

    /// Lay a closed lid over the ball and its cornea, which would shine through:
    /// `lids` are the points of the skin around the eye, and how thick (m) what
    /// lies between each of them and the ball is.
    pub fn cover(&self, share: f64, lids: &[(usize, f64)], positions: &mut [Vec3]) {
        let ball = Sphere::fit(positions, &self.sclera);
        let far = |v: usize| length(sub(positions[v], ball.center));
        let dome: Vec<usize> = (self.ball.iter().copied())
            .filter(|&v| far(v) > ball.radius * 1.012)
            .collect();
        if share <= 0.0 || dome.len() < 8 {
            return;
        }
        let cornea = Sphere::fit(positions, &dome);
        let ahead = normalize_or(sub(cornea.center, ball.center), [0.0, 0.0, 1.0]);
        for &(v, thick) in lids {
            let offset = sub(positions[v], ball.center);
            let distance = length(offset);
            let way = scale(offset, 1.0 / distance.max(1e-9));
            let front = smoothstep(0.35, 0.6, dot(way, ahead));
            let missing = outside(&ball, &cornea, way) + thick - distance;
            if front > 0.0 && missing > 0.0 {
                positions[v] = add(positions[v], scale(way, missing * front * share));
            }
        }
    }

    /// Give it a shape that it had, where it was or where its socket is now.
    pub fn restore(&self, shape: &[Vec3], follow: bool, positions: &mut [Vec3]) {
        let now = follow.then(|| Sphere::fit(positions, &self.sclera).center);
        for (&v, &point) in self.ball.iter().zip(shape) {
            positions[v] = point;
        }
        if let Some(now) = now {
            let shift = sub(now, Sphere::fit(positions, &self.sclera).center);
            for &v in &self.ball {
                positions[v] = add(positions[v], shift);
            }
        }
    }
}

/// Distance from the center of an eyeball to its surface, cornea included,
/// along a direction.
fn outside(ball: &Sphere, cornea: &Sphere, direction: Vec3) -> f64 {
    let to_cornea = sub(ball.center, cornea.center);
    let b = dot(direction, to_cornea);
    let discriminant = b * b - (dot(to_cornea, to_cornea) - cornea.radius.powi(2));
    let dome = if discriminant >= 0.0 {
        discriminant.sqrt() - b
    } else {
        0.0
    };
    ball.radius.max(dome)
}

fn average(positions: &[Vec3], vertices: &[usize]) -> Vec3 {
    let sum = vertices
        .iter()
        .fold([0.0; 3], |sum, &vertex| add(sum, positions[vertex]));
    scale(sum, 1.0 / vertices.len().max(1) as f64)
}

fn wrap_angle(angle: f64) -> f64 {
    angle.sin().atan2(angle.cos())
}

/// Eyeball sphere with its gaze axis.
#[derive(Clone, Copy, Debug)]
struct Frame {
    ball: Sphere,
    axis: Vec3,
    up: Vec3,
    right: Vec3,
    pupil: Vec3,
}

impl Frame {
    fn fit(positions: &[Vec3], sclera: &[usize], pupil: &[usize]) -> Self {
        let ball = Sphere::fit(positions, sclera);
        let pupil = average(positions, pupil);
        let axis = normalize_or(sub(pupil, ball.center), [0.0, 0.0, 1.0]);
        let up = normalize_or(orthogonal([0.0, 1.0, 0.0], axis), [0.0, 1.0, 0.0]);
        Self {
            ball,
            axis,
            up,
            right: cross(up, axis),
            pupil,
        }
    }

    fn azimuth(&self, point: Vec3) -> f64 {
        let offset = sub(point, self.ball.center);
        dot(offset, self.up).atan2(dot(offset, self.right))
    }
}

/// Path along one lid from the inner to the outer corner.
struct Lid {
    spokes: Vec<usize>,
    /// Arc length fraction of each spoke.
    t: Vec<f64>,
}

/// Position on a lid between two spokes.
#[derive(Clone, Copy)]
struct LidSample {
    a: usize,
    b: usize,
    f: f64,
}

impl Lid {
    fn sample(&self, t: f64) -> LidSample {
        let high = self.t[1..self.t.len() - 1].partition_point(|&value| value < t) + 1;
        let (t0, t1) = (self.t[high - 1], self.t[high]);
        LidSample {
            a: self.spokes[high - 1],
            b: self.spokes[high],
            f: ((t - t0) / (t1 - t0).max(1e-9)).clamp(0.0, 1.0),
        }
    }
}

struct Eye {
    side: f64,
    /// Every vertex of the eyeball.
    ball: Vec<usize>,
    sclera: Vec<usize>,
    pupil: Vec<usize>,
    iris: Vec<usize>,
    limbus: Vec<usize>,
    dome: Vec<usize>,
    /// Model vertices crossing the lid margin, one row of `DEPTHS` per spoke.
    spokes: Vec<[usize; DEPTHS]>,
    inner: usize,
    upper: Lid,
    lower: Lid,
    collision: Vec<usize>,
}

impl Eye {
    fn vertex(&self, spoke: usize, depth: i32) -> usize {
        self.spokes[spoke][(depth - MIN_DEPTH) as usize]
    }

    fn nearest(&self, sample: LidSample, depth: f64) -> usize {
        let spoke = if sample.f < 0.5 { sample.a } else { sample.b };
        self.vertex(spoke, depth.round() as i32)
    }
}

/// Static eyelid layout of the head model.
pub(crate) struct EyeTopology {
    eyes: [Eye; 2],
}

/// Eyeball vertices of the model: opaque interior and glass cornea.
pub(crate) struct EyeballVertices {
    pub interior: BTreeSet<usize>,
    pub cornea: BTreeSet<usize>,
}

impl EyeTopology {
    pub fn build(model: &Model, skin: &[[u32; 3]], balls: [EyeballVertices; 2]) -> Self {
        let template: Vec<Vec3> = model.template.iter().map(|&p| wide(p)).collect();
        let landmarks = model.landmarks(&template);
        let mut neighbors: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for triangle in skin {
            for edge in 0..3 {
                let (a, b) = (triangle[edge] as usize, triangle[(edge + 1) % 3] as usize);
                if a != b {
                    neighbors.entry(a).or_default().insert(b);
                    neighbors.entry(b).or_default().insert(a);
                }
            }
        }
        let eyes = balls.map(|ball| Self::eye(model, &template, &landmarks, &neighbors, &ball));
        Self { eyes }
    }

    fn eye(
        model: &Model,
        template: &[Vec3],
        landmarks: &[Vec3],
        neighbors: &BTreeMap<usize, BTreeSet<usize>>,
        ball: &EyeballVertices,
    ) -> Eye {
        let ring = |vertices: &BTreeSet<usize>, low: f64, high: f64| -> Vec<usize> {
            let angle = |vertex: &usize| model.field("irisAngle", *vertex);
            vertices
                .iter()
                .copied()
                .filter(|v| (low..=high).contains(&angle(v)))
                .collect()
        };
        let sclera = ring(&ball.interior, 26.0, f64::INFINITY);
        let pupil = ring(&ball.interior, f64::NEG_INFINITY, 7.5);
        let frame = Frame::fit(template, &sclera, &pupil);
        let side = if frame.ball.center[0] < 0.0 {
            -1.0
        } else {
            1.0
        };
        let (inner, outer) = if side < 0.0 { (39, 36) } else { (42, 45) };
        let distance = |vertex: usize| length(sub(template[vertex], frame.ball.center));
        let near = |vertex: usize| distance(vertex) < 0.03;
        let socket = |vertex: usize| model.field("eyeSocket", vertex) >= 0.5;
        let azimuth = |vertex: usize| frame.azimuth(template[vertex]);

        // The margin is the loop where skin turns into the socket.
        let mut margin: Vec<usize> = neighbors
            .iter()
            .filter(|&(&v, around)| near(v) && !socket(v) && around.iter().any(|&n| socket(n)))
            .map(|(&vertex, _)| vertex)
            .collect();
        margin.sort_by(|&a, &b| azimuth(a).total_cmp(&azimuth(b)));
        let mut depth: HashMap<usize, i32> = margin.iter().map(|&vertex| (vertex, 0)).collect();
        let mut frontier = margin.clone();
        for step in 1..=MAX_DEPTH.max(-MIN_DEPTH) {
            let mut next = Vec::new();
            for vertex in frontier {
                for &candidate in &neighbors[&vertex] {
                    let signed = if socket(candidate) { step } else { -step };
                    if near(candidate)
                        && (MIN_DEPTH..=MAX_DEPTH).contains(&signed)
                        && !depth.contains_key(&candidate)
                    {
                        depth.insert(candidate, signed);
                        next.push(candidate);
                    }
                }
            }
            frontier = next;
        }
        // Spokes walk ring by ring, keeping close to the azimuth of their margin vertex.
        let spokes: Vec<[usize; DEPTHS]> = margin
            .iter()
            .map(|&root| {
                let mut spoke = [root; DEPTHS];
                let target = azimuth(root);
                for (direction, steps) in [(1, MAX_DEPTH), (-1, -MIN_DEPTH)] {
                    let mut current = root;
                    for step in 1..=steps {
                        let delta = |v: usize| wrap_angle(azimuth(v) - target).abs();
                        current = neighbors[&current]
                            .iter()
                            .copied()
                            .filter(|v| depth.get(v) == Some(&(direction * step)))
                            .min_by(|&a, &b| delta(a).total_cmp(&delta(b)))
                            .unwrap_or(current);
                        spoke[(direction * step - MIN_DEPTH) as usize] = current;
                    }
                }
                spoke
            })
            .collect();
        let count = margin.len();
        let nearest = |landmark: usize| {
            let gap = |index: usize| length(sub(template[margin[index]], landmarks[landmark]));
            (0..count)
                .min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
                .expect("eyelid margin")
        };
        let (inner, outer) = (nearest(inner), nearest(outer));
        let walk = |step: usize| {
            let mut path = vec![inner];
            let mut index = inner;
            while index != outer {
                index = (index + step) % count;
                path.push(index);
            }
            path
        };
        let lift = |path: &[usize]| {
            let middle = template[margin[path[path.len() / 2]]];
            dot(sub(middle, frame.ball.center), frame.up)
        };
        let (mut upper, mut lower) = (walk(1), walk(count - 1));
        if lift(&upper) <= lift(&lower) {
            std::mem::swap(&mut upper, &mut lower);
        }
        let lid = |spokes: Vec<usize>| {
            let mut t = vec![0.0];
            for pair in spokes.windows(2) {
                let gap = length(sub(template[margin[pair[1]]], template[margin[pair[0]]]));
                t.push(t[t.len() - 1] + gap);
            }
            let total = t[t.len() - 1];
            Lid {
                spokes,
                t: t.into_iter().map(|value| value / total).collect(),
            }
        };
        Eye {
            side,
            ball: ball.interior.union(&ball.cornea).copied().collect(),
            iris: ring(&ball.interior, f64::NEG_INFINITY, 20.0),
            limbus: ring(&ball.interior, 20.0, 23.5),
            dome: ring(&ball.cornea, f64::NEG_INFINITY, 16.0),
            sclera,
            pupil,
            inner,
            spokes,
            upper: lid(upper),
            lower: lid(lower),
            collision: neighbors
                .keys()
                .copied()
                .filter(|&v| !socket(v) && distance(v) < 0.026)
                .filter(|v| depth.get(v).is_none_or(|&depth| depth <= 0))
                .collect(),
        }
    }

    /// Turn both eyeballs to the side and up (degrees).
    pub fn turn(&self, positions: &mut [Vec3], [side, up]: [f64; 2]) {
        let turn = [side.to_radians(), up.to_radians()];
        for eye in &self.eyes {
            let center = Sphere::fit(positions, &eye.sclera).center;
            turn_ball(positions, &eye.ball, center, turn);
        }
    }

    /// Edges of the upper and the lower lid of an eye (right, then left), from
    /// the inner to the outer corner.
    fn edges(&self, side: usize, positions: &[Vec3]) -> Vec<[Vec3; 2]> {
        const SAMPLES: usize = 32;
        let eye = &self.eyes[side];
        let at = |lid: &Lid, t: f64| {
            let LidSample { a, b, f } = lid.sample(t);
            let [a, b] = [a, b].map(|spoke| positions[eye.vertex(spoke, 0)]);
            lerp3(a, b, f)
        };
        (0..=SAMPLES)
            .map(|k| k as f64 / SAMPLES as f64)
            .map(|t| [at(&eye.upper, t), at(&eye.lower, t)])
            .collect()
    }

    /// How far (m) the lids of an eye are from each other.
    #[cfg(test)]
    pub fn gaps(&self, side: usize, positions: &[Vec3]) -> Vec<f64> {
        let edges = self.edges(side, positions);
        let lower = from_side(edges.iter().map(|edge| edge[1]));
        let over = |up: Vec3| (up[1] - at_side(&lower, up[0])[1]).max(0.0);
        edges.iter().map(|edge| over(edge[0])).collect()
    }

    /// Close an eye: the upper lid slides down over the eyeball, and the lower
    /// one comes up a little.
    pub fn close(&self, side: usize, positions: &mut [Vec3]) {
        /// Part of the way that the lower lid does, and how far (m) the upper
        /// one goes past it.
        const LOWER: f64 = 0.14;
        const PAST: f64 = 0.000_4;
        let eye = &self.eyes[side];
        let ball = Frame::fit(positions, &eye.sclera, &eye.pupil).ball;
        let cornea = Sphere::fit(positions, &eye.dome);
        let surface = |direction| outside(&ball, &cornea, direction);
        let edges = self.edges(side, positions);
        let lids = [0, 1].map(|lid| from_side(edges.iter().map(|edge| edge[lid])));
        let sides = || edges.iter().flatten().map(|edge| edge[0]);
        let reach = [
            sides().fold(f64::MAX, f64::min),
            sides().fold(f64::MIN, f64::max),
        ];
        let own: HashSet<usize> = eye.ball.iter().copied().collect();
        for (vertex, position) in positions.iter_mut().enumerate() {
            let offset = sub(*position, ball.center);
            let far = length(offset);
            if far > 0.032 || offset[2] < 0.0 || own.contains(&vertex) {
                continue;
            }
            let [up, low] = [&lids[0], &lids[1]].map(|lid| at_side(lid, position[0]));
            let gap = sub(up, low);
            let open = length(gap);
            if open < 1e-5 || gap[1] <= 0.0 {
                continue;
            }
            let way = scale(gap, 1.0 / open);
            let height = dot(sub(*position, low), way);
            let past = PAST * smoothstep(0.0, 0.002, open);
            let down =
                -((1.0 - LOWER) * open + past) * (1.0 - smoothstep(0.000_5, 0.011, height - open));
            let rise = LOWER * open * (1.0 - smoothstep(0.000_5, 0.008, -height));
            // Past the corners the skin is one piece: it moves less and less,
            // and does not split.
            let x = position[0];
            let beyond = (reach[0] - x).max(x - reach[1]).max(0.0);
            let soft = 0.004 * smoothstep(0.0, 0.001, beyond) + 1e-9;
            let upper = smoothstep(-soft, soft, height - open / 2.0);
            let moved = lerp(rise, down, upper) * (1.0 - smoothstep(0.0, 0.004, beyond));
            if moved == 0.0 {
                continue;
            }
            let slid = add(*position, scale(way, moved));
            // Both sides of the lid stay outside of the eyeball, one over the
            // other.
            let forward = [0.0, 0.0, 1.0];
            let thick = (far - surface(normalize_or(offset, forward))).clamp(0.0, 0.001_2);
            let after = sub(slid, ball.center);
            let direction = normalize_or(after, forward);
            let over = if moved < 0.0 { 0.000_6 } else { 0.000_2 };
            let least = surface(direction) + thick + over;
            let much = (moved.abs() / open).min(1.0);
            let lift = (least - length(after)).max(0.0) * much;
            *position = add(slid, scale(direction, lift));
        }
    }

    /// Lash-line darkening and wet-margin masks per model vertex.
    pub fn surface_masks(&self, model: &Model) -> Vec<[f32; 2]> {
        let mut masks = vec![[0f32; 2]; model.vertex_count];
        let mut raise = |vertex: usize, channel: usize, value: f64| {
            let mask = &mut masks[vertex][channel];
            *mask = mask.max(value as f32);
        };
        for eye in &self.eyes {
            for (lid, strength) in [(&eye.upper, 1.0), (&eye.lower, 0.55)] {
                for (&spoke, &t) in lid.spokes.iter().zip(&lid.t) {
                    let fade = strength
                        * smoothstep(0.02, 0.22, t)
                        * (1.0 - 0.3 * smoothstep(0.9, 1.0, t));
                    raise(eye.vertex(spoke, -1), 0, fade * 0.85);
                    raise(eye.vertex(spoke, 0), 0, fade);
                    raise(eye.vertex(spoke, -2), 0, fade * 0.2);
                    raise(eye.vertex(spoke, 0), 1, 0.35);
                    for depth in 1..=3 {
                        raise(eye.vertex(spoke, depth), 1, 1.0);
                    }
                }
            }
            // Everything on the socket side near the inner corner is wet tissue.
            let point = |vertex: usize| wide(model.template[vertex]);
            let inner = point(eye.vertex(eye.inner, 0));
            for spoke in 0..eye.spokes.len() {
                for depth in 0..=MAX_DEPTH {
                    let vertex = eye.vertex(spoke, depth);
                    let gap = length(sub(point(vertex), inner));
                    raise(vertex, 1, 1.0 - smoothstep(0.0035, 0.0065, gap));
                }
            }
        }
        masks
    }
}

/// One fitted eye, in the form the shaders use.
#[derive(Clone, Debug)]
pub struct EyeRig {
    pub ball: Sphere,
    /// Direction from the eyeball center to the pupil.
    pub axis: Vec3,
    pub up: Vec3,
    pub iris_center: Vec3,
    pub iris_normal: Vec3,
    pub iris_radius: f64,
    pub cornea: Sphere,
    /// Foremost point of the cornea.
    pub apex: Vec3,
    pub inner_corner: Vec3,
    /// Polar angle where the lids touch the eyeball, at uniform azimuths.
    pub lid_contact: [f32; CONTACT_SAMPLES],
}

impl EyeRig {
    /// Radius of the eyeball surface, cornea included, along a direction.
    fn envelope(&self, direction: Vec3) -> f64 {
        outside(&self.ball, &self.cornea, direction)
    }
}

/// Points of a line in their order from side to side.
fn from_side(points: impl Iterator<Item = Vec3>) -> Vec<Vec3> {
    let mut points: Vec<Vec3> = points.collect();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    points
}

/// Point of such a line at a place across, or its end.
fn at_side(line: &[Vec3], x: f64) -> Vec3 {
    let next = line.partition_point(|point| point[0] < x);
    let next = next.clamp(1, line.len() - 1);
    let (a, b) = (line[next - 1], line[next]);
    lerp3(a, b, ((x - a[0]) / (b[0] - a[0]).max(1e-9)).clamp(0.0, 1.0))
}

/// Fitted eye plus the lid data needed to grow lashes.
struct Fitted {
    rig: EyeRig,
    profiles: Vec<[Vec3; DEPTHS]>,
    contact_depth: Vec<f64>,
    contacts: Vec<Vec3>,
    opening: Vec3,
    skin: SkinGrid,
}

impl Fitted {
    fn new(eye: &Eye, positions: &[Vec3], normals: &[[f32; 3]]) -> Self {
        let frame = Frame::fit(positions, &eye.sclera, &eye.pupil);
        let cornea = Sphere::fit(positions, &eye.dome);
        let (iris_normal, iris_radius) = Self::iris_plane(eye, positions, &frame);
        let mut rig = EyeRig {
            ball: frame.ball,
            axis: frame.axis,
            up: frame.up,
            iris_center: frame.pupil,
            iris_normal,
            iris_radius,
            cornea,
            apex: add(cornea.center, scale(frame.axis, cornea.radius)),
            inner_corner: positions[eye.vertex(eye.inner, 0)],
            lid_contact: [0.0; CONTACT_SAMPLES],
        };
        let profiles: Vec<[Vec3; DEPTHS]> = eye
            .spokes
            .iter()
            .map(|spoke| spoke.map(|vertex| positions[vertex]))
            .collect();
        let mut contact_depth = Vec::new();
        let mut contacts = Vec::new();
        let mut polar = Vec::new();
        for profile in &profiles {
            // First point from the margin inwards where the lid reaches the eyeball.
            let inside = &profile[-MIN_DEPTH as usize..];
            let gaps: Vec<f64> = inside
                .iter()
                .map(|&point| {
                    let offset = sub(point, rig.ball.center);
                    length(offset) - rig.envelope(normalize_or(offset, [0.0, 0.0, 1.0]))
                })
                .collect();
            let found = match gaps.iter().position(|&gap| gap <= 0.0) {
                Some(0) => 0.0,
                Some(index) => {
                    let before = gaps[index - 1];
                    index as f64 - 1.0 + before / (before - gaps[index]).max(1e-9)
                }
                None => (0..gaps.len())
                    .min_by(|&a, &b| gaps[a].total_cmp(&gaps[b]))
                    .unwrap_or(0) as f64,
            };
            let low = found as usize;
            let high = (low + 1).min(MAX_DEPTH as usize);
            let raw = lerp3(inside[low], inside[high], found - low as f64);
            let direction = normalize_or(sub(raw, rig.ball.center), [0.0, 0.0, 1.0]);
            let contact = add(rig.ball.center, scale(direction, rig.envelope(direction)));
            contact_depth.push(found);
            polar.push((
                frame.azimuth(contact),
                dot(direction, frame.axis).clamp(-1.0, 1.0).acos(),
            ));
            contacts.push(contact);
        }
        rig.lid_contact = Self::contact_table(polar);
        let all: Vec<usize> = (0..contacts.len()).collect();
        Self {
            opening: average(&contacts, &all),
            skin: SkinGrid::new(positions, normals, &eye.collision),
            rig,
            profiles,
            contact_depth,
            contacts,
        }
    }

    /// The iris is a flat disc, sometimes tilted against the gaze axis.
    fn iris_plane(eye: &Eye, positions: &[Vec3], frame: &Frame) -> (Vec3, f64) {
        let samples = eye.iris.iter().map(|&vertex| {
            let offset = sub(positions[vertex], frame.ball.center);
            (
                [dot(offset, frame.right), dot(offset, frame.up), 1.0],
                dot(offset, frame.axis),
            )
        });
        let [a, b, _] = fit(samples).unwrap_or_default();
        let tilted = sub(sub(frame.axis, scale(frame.right, a)), scale(frame.up, b));
        let normal = normalize_or(tilted, frame.axis);
        let radius =
            |&vertex: &usize| length(orthogonal(sub(positions[vertex], frame.pupil), normal));
        (
            normal,
            eye.limbus.iter().map(radius).sum::<f64>() / eye.limbus.len() as f64,
        )
    }

    fn contact_table(mut polar: Vec<(f64, f64)>) -> [f32; CONTACT_SAMPLES] {
        polar.sort_by(|a, b| a.0.total_cmp(&b.0));
        std::array::from_fn(|sample| {
            let azimuth = -PI + (sample as f64 + 0.5) * TAU / CONTACT_SAMPLES as f64;
            let after = polar.partition_point(|entry| entry.0 < azimuth) % polar.len();
            let before = (after + polar.len() - 1) % polar.len();
            let span = wrap_angle(polar[after].0 - polar[before].0);
            let span = if span < 0.0 {
                span + TAU
            } else {
                span.max(1e-9)
            };
            let t = (wrap_angle(azimuth - polar[before].0) / span).clamp(0.0, 1.0);
            lerp(polar[before].1, polar[after].1, t) as f32
        })
    }

    /// Lid surface at a fractional ring depth.
    fn lid(&self, sample: LidSample, depth: f64) -> Vec3 {
        let slot = depth - f64::from(MIN_DEPTH);
        let low = slot.floor();
        let w = slot - low;
        let low = low as usize;
        let high = if w > 0.0 { low + 1 } else { low };
        let at = |spoke: usize| lerp3(self.profiles[spoke][low], self.profiles[spoke][high], w);
        lerp3(at(sample.a), at(sample.b), sample.f)
    }

    fn contact(&self, sample: LidSample) -> (Vec3, f64) {
        let LidSample { a, b, f } = sample;
        (
            lerp3(self.contacts[a], self.contacts[b], f),
            lerp(self.contact_depth[a], self.contact_depth[b], f),
        )
    }

    /// Bend a lash away from the eyeball and the lid skin.
    fn resolve_collisions(&self, points: &mut [Vec3], clearance: f64) {
        for index in 1..points.len() {
            let mut offset = [0.0; 3];
            let from_center = sub(points[index], self.rig.ball.center);
            let distance = length(from_center);
            let direction = scale(from_center, 1.0 / distance.max(1e-9));
            let gap = distance - self.rig.envelope(direction);
            if gap < clearance {
                offset = scale(direction, clearance - gap);
            }
            if let Some((distance, normal)) = self.skin.distance(add(points[index], offset))
                && distance < clearance
            {
                offset = add(offset, scale(normal, clearance - distance));
            }
            if offset != [0.0; 3] {
                for point in &mut points[index..] {
                    *point = add(*point, offset);
                }
            }
        }
    }
}

/// Lid skin vertices by grid cell.
struct SkinGrid {
    cells: Table<[i32; 3], Vec<(Vec3, Vec3)>>,
}

impl SkinGrid {
    const CELL: f64 = 0.0012;
    /// Beyond this the tangent plane of a curved lid says nothing reliable.
    const REACH: f64 = 0.0016;

    fn cell(point: Vec3) -> [i32; 3] {
        point.map(|value| (value / Self::CELL).floor() as i32)
    }

    fn new(positions: &[Vec3], normals: &[[f32; 3]], vertices: &[usize]) -> Self {
        let mut cells: Table<_, Vec<_>> = Table::default();
        for &vertex in vertices {
            let point = positions[vertex];
            cells
                .entry(Self::cell(point))
                .or_default()
                .push((point, wide(normals[vertex])));
        }
        Self { cells }
    }

    /// Lowest signed distance to the tangent planes of the three nearest vertices.
    fn distance(&self, point: Vec3) -> Option<(f64, Vec3)> {
        let center = Self::cell(point);
        // Two cells cover the reach whatever the grid origin is.
        let mut near: Vec<(f64, f64, Vec3)> = Vec::new();
        for i in -2..=2 {
            for j in -2..=2 {
                for k in -2..=2 {
                    let cell = [center[0] + i, center[1] + j, center[2] + k];
                    for &(position, normal) in self.cells.get(&cell).into_iter().flatten() {
                        let offset = sub(point, position);
                        let squared = dot(offset, offset);
                        if squared <= Self::REACH * Self::REACH {
                            near.push((squared, dot(offset, normal), normal));
                        }
                    }
                }
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(3);
        near.into_iter()
            .map(|(_, signed, normal)| (signed, normal))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// Maps uniform values to positions distributed like `density` on 0..1.
fn inverse_density(density: impl Fn(f64) -> f64) -> impl Fn(f64) -> f64 {
    const SAMPLES: usize = 128;
    let mut cumulative = vec![0.0; SAMPLES + 1];
    for index in 0..SAMPLES {
        cumulative[index + 1] = cumulative[index] + density((index as f64 + 0.5) / SAMPLES as f64);
    }
    move |u| {
        let target = u.clamp(0.0, 1.0) * cumulative[SAMPLES];
        let low = cumulative[1..SAMPLES].partition_point(|&value| value < target);
        let span = cumulative[low + 1] - cumulative[low];
        (low as f64 + (target - cumulative[low]) / span) / SAMPLES as f64
    }
}

#[derive(Clone, Copy)]
struct LashStyle {
    name: &'static str,
    lower: bool,
    count: usize,
    length_mm: [f64; 2],
    peak: f64,
    curl_deg: f64,
    tilt_deg: f64,
    splay_deg: [f64; 2],
    half_width_mm: f64,
    root_depth: [f64; 2],
    /// How far the tips of a clump come together, 0..1.
    pull: f64,
    /// Lashes keep their width longer the higher this is.
    taper: f64,
    /// How much each differs from the next: classic lashes hardly do.
    uneven: f64,
}

const UPPER_LASHES: LashStyle = LashStyle {
    name: "upper",
    lower: false,
    count: 96,
    length_mm: [3.4, 9.4],
    peak: 0.6,
    curl_deg: 66.0,
    tilt_deg: 8.0,
    splay_deg: [-3.0, 22.0],
    half_width_mm: 0.068,
    root_depth: [-1.15, -0.65],
    pull: LASH_CLUMP_PULL,
    taper: 0.8,
    uneven: 0.0,
};

const LOWER_LASHES: LashStyle = LashStyle {
    name: "lower",
    lower: true,
    count: 30,
    length_mm: [1.5, 3.8],
    peak: 0.62,
    curl_deg: 30.0,
    tilt_deg: 9.0,
    splay_deg: [-2.0, 14.0],
    half_width_mm: 0.03,
    root_depth: [-1.15, -0.7],
    pull: LASH_CLUMP_PULL,
    taper: 0.8,
    uneven: 0.0,
};

impl LashStyle {
    /// Lashes of new faces: more of them, thinner and no two alike. Without
    /// make-up they are shorter and hang straighter.
    fn finer(self, fill: f64, presentation: Presentation) -> Self {
        let (long, curl) = match presentation {
            Presentation::Feminine => (0.98, 0.94),
            Presentation::Neutral => (0.88, 0.78),
            Presentation::Masculine => (0.80, 0.62),
        };
        Self {
            count: (self.count as f64 * 1.5 * fill).round() as usize,
            half_width_mm: if self.lower { 0.030 } else { 0.046 },
            length_mm: self.length_mm.map(|length| length * long),
            curl_deg: self.curl_deg * curl,
            pull: 0.80,
            taper: 1.7,
            uneven: 1.0,
            ..self
        }
    }

    /// Sparse at the inner corner, densest over the outer two thirds.
    fn density(&self, t: f64) -> f64 {
        if self.lower {
            0.02 + smoothstep(0.18, 0.5, t) * (1.0 - 0.3 * smoothstep(0.86, 1.0, t))
        } else {
            0.03 + smoothstep(0.04, 0.32, t)
                * (0.55 + 0.45 * smoothstep(0.2, 0.62, t))
                * (1.0 - 0.35 * smoothstep(0.86, 1.0, t))
        }
    }
}

struct Lash {
    points: [Vec3; LASH_SEGMENTS + 1],
    random: f64,
    half_width: f64,
    root: usize,
}

fn grow_lash(
    eye: &Eye,
    fitted: &Fitted,
    lid: &Lid,
    style: &LashStyle,
    t: f64,
    draws: [f64; 8],
) -> Lash {
    let sample = lid.sample(t);
    let ahead = fitted.lid(lid.sample((t + 0.02).min(1.0)), -0.5);
    let behind = fitted.lid(lid.sample((t - 0.02).max(0.0)), -0.5);
    let tangent = normalize_or(sub(ahead, behind), [0.0, 0.0, 1.0]);
    let axis = fitted.rig.axis;
    let forward = normalize_or(orthogonal(axis, tangent), axis);
    // Away from the eye opening.
    let mut away = normalize_or(cross(tangent, forward), [0.0, 0.0, 1.0]);
    if dot(
        away,
        orthogonal(sub(fitted.lid(sample, 0.0), fitted.opening), axis),
    ) < 0.0
    {
        away = scale(away, -1.0);
    }
    // The inner half is combed towards the vertical instead of fanning out.
    let up = scale(fitted.rig.up, if style.lower { -1.0 } else { 1.0 });
    let vertical = normalize_or(orthogonal(up, forward), away);
    let combed = 0.5 * (1.0 - smoothstep(0.3, 0.75, t));
    let away = normalize_or(lerp3(away, vertical, combed), away);

    let depth = lerp(style.root_depth[0], style.root_depth[1], draws[1]);
    let root = add(fitted.lid(sample, depth), scale(away, 0.0001));
    let reach = if t < style.peak {
        style.peak + 0.02
    } else {
        1.05 - style.peak
    };
    let profile = 1.0 - ((t - style.peak) / reach).powi(2);
    let length = lerp(
        style.length_mm[0],
        style.length_mm[1],
        profile.clamp(0.0, 1.0),
    ) * lerp(
        0.84 + 0.26 * draws[2],
        0.52 + 0.60 * draws[2].sqrt(),
        style.uneven,
    ) / 1000.0;
    let splay = lerp(style.splay_deg[0], style.splay_deg[1], t)
        + (draws[3] - 0.5) * lerp(10.0, 26.0, style.uneven);
    let (splay_sin, splay_cos) = splay.to_radians().sin_cos();
    let (tilt_sin, tilt_cos) = (style.tilt_deg + (draws[4] - 0.5) * lerp(10.0, 18.0, style.uneven))
        .to_radians()
        .sin_cos();
    let curl = (style.curl_deg * lerp(0.82 + 0.3 * draws[5], 0.62 + 0.6 * draws[5], style.uneven))
        .to_radians();
    let unit = |vector| normalize_or(vector, [0.0, 0.0, 1.0]);
    let tilted = unit(add(scale(forward, tilt_cos), scale(away, -tilt_sin)));
    let direction = unit(add(scale(tilted, splay_cos), scale(tangent, splay_sin)));
    let bend = normalize_or(orthogonal(away, direction), away);
    let mut points = [root; LASH_SEGMENTS + 1];
    for segment in 0..LASH_SEGMENTS {
        let u = (segment as f64 + 0.5) / LASH_SEGMENTS as f64;
        let (sin, cos) = (curl * u.powf(0.85)).sin_cos();
        let heading = unit(add(scale(direction, cos), scale(bend, sin)));
        points[segment + 1] = add(
            points[segment],
            scale(heading, length / LASH_SEGMENTS as f64),
        );
    }
    Lash {
        points,
        random: draws[6],
        half_width: style.half_width_mm * (0.85 + 0.3 * draws[7]) / 1000.0,
        root: eye.nearest(sample, -1.0),
    }
}

/// Seed-stable iris detail.
#[derive(Clone, Copy, Debug)]
pub struct IrisDetail {
    pub offset: [f64; 2],
    pub pupil: f64,
    pub collarette: f64,
    pub fiber_contrast: f64,
    pub crypts: f64,
    pub limbal_ring: f64,
    pub central_tint: f64,
    pub vessels: f64,
}

impl IrisDetail {
    fn of(profile: &Profile) -> Self {
        let mut random = Randomizer::new(hash_seed(&format!("gnm-player:iris:{}", profile.seed())));
        let mut next = || random.next_f64();
        let round = |value| round_to(value, 4);
        Self {
            offset: [round(next() * 64.0), round(next() * 64.0)],
            pupil: round(0.27 + 0.07 * next()),
            collarette: round(0.34 + 0.12 * next()),
            fiber_contrast: round(0.55 + 0.35 * next()),
            crypts: round(0.35 + 0.5 * next()),
            limbal_ring: round(0.55 + 0.35 * next()),
            central_tint: round(if next() < 0.45 {
                0.15 + 0.45 * next()
            } else {
                0.04 * next()
            }),
            vessels: round(0.55 + 0.45 * next()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Eyes {
    /// Right eye (negative x), then left eye.
    pub rigs: [EyeRig; 2],
    pub lashes: Mesh,
    pub tear_line: Mesh,
    pub iris: IrisDetail,
    /// Lash color (sRGB) at the root and at the tip.
    pub lash_root: Vec3,
    pub lash_tip: Vec3,
}

impl Eyes {
    /// `representative` maps model vertices to render vertices.
    pub(crate) fn fit(
        topology: &EyeTopology,
        profile: &Profile,
        positions: &[Vec3],
        normals: &[[f32; 3]],
        representative: &[u32],
    ) -> Self {
        let fitted = topology
            .eyes
            .each_ref()
            .map(|eye| Fitted::new(eye, positions, normals));
        let (mut lashes, mut tear_line) = (Mesh::default(), Mesh::default());
        for (eye, fitted) in topology.eyes.iter().zip(&fitted) {
            for (lid, style) in [(&eye.upper, &UPPER_LASHES), (&eye.lower, &LOWER_LASHES)] {
                let style = if let Some(variation) = profile.variation() {
                    style.finer(fill(variation, Trait::LashDensity), profile.presentation())
                } else {
                    *style
                };
                add_lashes(&mut lashes, eye, fitted, lid, &style, profile.seed());
                add_tear_line(&mut tear_line, eye, fitted, lid, style.lower);
            }
        }
        for root in lashes.roots.iter_mut().chain(&mut tear_line.roots) {
            *root = representative[*root as usize];
        }
        let hair = hair_color(profile).map(srgb_to_linear);
        let light = smoothstep(0.02, 0.3, luminance(hair));
        let shade = |factor: f64, floor: f64| {
            hair.map(|value| round_to(linear_to_srgb((value * factor).max(floor)), 4))
        };
        Self {
            rigs: fitted.map(|eye| eye.rig),
            lashes,
            tear_line,
            iris: IrisDetail::of(profile),
            lash_root: shade(0.3 - 0.18 * light, 0.004),
            lash_tip: shade(0.62 - 0.17 * light, 0.006),
        }
    }
}

fn add_lashes(
    mesh: &mut Mesh,
    eye: &Eye,
    fitted: &Fitted,
    lid: &Lid,
    style: &LashStyle,
    seed: u32,
) {
    let stream = |purpose: &str| {
        let text = format!("gnm-player:{purpose}:{seed}:{}:{}", eye.side, style.name);
        Randomizer::new(hash_seed(&text))
    };
    let position = inverse_density(|t| style.density(t));
    let mut random = stream("lashes");
    let mut lashes: Vec<Lash> = (0..style.count)
        .map(|index| {
            let draws: [f64; 8] = std::array::from_fn(|_| random.next_f64());
            let u = (index as f64 + 0.5 + (draws[0] - 0.5) * 0.9) / style.count as f64;
            grow_lash(eye, fitted, lid, style, position(u), draws)
        })
        .collect();

    // Clumps of two to four lashes pull their tips together.
    let mut clumps = stream("lash-clumps");
    let mut rest = &mut lashes[..];
    while !rest.is_empty() {
        let size = (2 + (clumps.next_f64() * 3.0) as usize).min(rest.len());
        let (clump, after) = rest.split_at_mut(size);
        rest = after;
        let sum = clump
            .iter()
            .fold([0.0; 3], |sum, lash| add(sum, lash.points[LASH_SEGMENTS]));
        let tip = scale(sum, 1.0 / size as f64);
        // Some hardly lean on each other.
        let pull = match style.uneven > 0.0 {
            true => style.pull * clumps.next_f64(),
            false => style.pull,
        };
        for lash in clump {
            let offset = sub(tip, lash.points[LASH_SEGMENTS]);
            for (index, point) in lash.points.iter_mut().enumerate() {
                let u = index as f64 / LASH_SEGMENTS as f64;
                *point = add(*point, scale(offset, pull * u * u));
            }
        }
    }
    for mut lash in lashes {
        fitted.resolve_collisions(&mut lash.points, 0.00012 + lash.half_width);
        let base = mesh.positions.len() as u32;
        for (index, &point) in lash.points.iter().enumerate() {
            let t = index as f64 / LASH_SEGMENTS as f64;
            let next = lash.points[(index + 1).min(LASH_SEGMENTS)];
            let tangent = sub(next, lash.points[index.saturating_sub(1)]);
            let half_width = lash.half_width * (1.0 - 0.9 * t.powf(style.taper));
            let lower = if style.lower { 1.0 } else { 0.0 };
            for side in [0.0, 1.0] {
                mesh.push(point, normalize_or(tangent, [0.0, 0.0, 1.0]), [side, t]);
                mesh.surface
                    .push([half_width as f32, lash.random as f32, lower, 0.0]);
                mesh.roots.push(lash.root as u32);
            }
            if index < LASH_SEGMENTS {
                let a = base + index as u32 * 2;
                mesh.indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
        }
    }
}

/// Thin concave film of tears where the lid meets the eyeball.
fn add_tear_line(mesh: &mut Mesh, eye: &Eye, fitted: &Fitted, lid: &Lid, lower: bool) {
    const SAMPLES: u32 = 36;
    const ROWS: u32 = 4;
    const LIFT: f64 = 0.000_02;
    let height = if lower { 0.000_24 } else { 0.000_12 };
    let rig = &fitted.rig;
    let unit = |vector| normalize_or(vector, [0.0, 0.0, 1.0]);
    let base = mesh.positions.len() as u32;
    for index in 0..=SAMPLES {
        let t = f64::from(index) / f64::from(SAMPLES);
        let sample = lid.sample(t);
        let (contact, depth) = fitted.contact(sample);
        let mut normal = unit(sub(contact, rig.ball.center));
        if rig.envelope(normal) > rig.ball.radius + 1e-6 {
            normal = unit(sub(contact, rig.cornea.center));
        }
        let ahead = fitted.contact(lid.sample((t + 0.02).min(1.0))).0;
        let behind = fitted.contact(lid.sample((t - 0.02).max(0.0))).0;
        let along = unit(sub(ahead, behind));
        let mut open = unit(cross(normal, along));
        if dot(open, sub(fitted.opening, contact)) < 0.0 {
            open = scale(open, -1.0);
        }
        let up_lid = unit(sub(fitted.lid(sample, (depth - 1.0).max(-1.0)), contact));
        let lid_side = normalize_or(add(up_lid, scale(normal, 0.35)), normal);
        let taper = smoothstep(0.0, 0.08, t) * (1.0 - smoothstep(0.92, 1.0, t));
        let size = height * (0.35 + 0.65 * taper);
        let corner = add(contact, scale(normal, LIFT));
        let eye_end = add(corner, scale(open, size));
        let lid_end = add(corner, scale(lid_side, size));
        for row in 0..ROWS {
            let s = f64::from(row) / f64::from(ROWS - 1);
            let position = lerp3(lerp3(eye_end, corner, s), lerp3(corner, lid_end, s), s);
            let slope = lerp3(sub(corner, eye_end), sub(lid_end, corner), s);
            let mut facing = normalize_or(cross(along, slope), normal);
            // At both ends the film is flat and the first product is zero, give or take rounding.
            if dot(facing, sub(position, corner)) < 1e-9 && dot(facing, normal) < 0.0 {
                facing = scale(facing, -1.0);
            }
            mesh.push(position, facing, [s, 1.0]);
            mesh.surface.push([0.0; 4]);
            let ring = depth.clamp(0.0, f64::from(MAX_DEPTH));
            mesh.roots.push(eye.nearest(sample, ring) as u32);
            if index < SAMPLES && row < ROWS - 1 {
                let a = base + index * ROWS + row;
                let b = a + ROWS;
                mesh.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
}
