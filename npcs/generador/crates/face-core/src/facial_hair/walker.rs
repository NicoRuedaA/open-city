//! Walking along the skin, so facial hair follows every face.

use std::collections::HashMap;

use crate::math::{Vec3, add, blend, cross, dot, length, normalize_or, scale, sub, wide};
use crate::mesh::surface_point;

/// The triangle across an edge, and which of its corners continue the edge.
type Crossing = (usize, [usize; 2]);

/// Triangles where facial hair may grow.
pub(super) struct Patch {
    pub triangles: Vec<[u32; 3]>,
    /// Per triangle and edge (edge k is opposite corner k).
    neighbors: Vec<[Option<Crossing>; 3]>,
}

impl Patch {
    /// `sources` identifies vertices duplicated along texture seams.
    pub fn new(triangles: Vec<[u32; 3]>, sources: &[u32]) -> Self {
        let source =
            |triangle: usize, corner: usize| sources[triangles[triangle][corner % 3] as usize];
        let edge = |t: usize, k: usize| (source(t, k + 1), source(t, k + 2));
        let corner_of = |t: usize, wanted: u32| {
            (0..3)
                .find(|&corner| source(t, corner) == wanted)
                .expect("shared edge")
        };
        let mut neighbors = vec![[None; 3]; triangles.len()];
        // `None` marks edges that already joined two triangles.
        let mut owners: HashMap<(u32, u32), Option<(usize, usize)>> = HashMap::new();
        for t in 0..triangles.len() {
            for k in 0..3 {
                let (a, b) = edge(t, k);
                let key = (a.min(b), a.max(b));
                match owners.get(&key).copied() {
                    None => {
                        owners.insert(key, Some((t, k)));
                    }
                    Some(Some((u, m))) => {
                        let (c, d) = edge(u, m);
                        neighbors[t][k] = Some((u, [corner_of(u, a), corner_of(u, b)]));
                        neighbors[u][m] = Some((t, [corner_of(t, c), corner_of(t, d)]));
                        owners.insert(key, None);
                    }
                    Some(None) => {}
                }
            }
        }
        Self {
            triangles,
            neighbors,
        }
    }
}

/// Position and heading on the skin.
pub(super) struct Walker<'a> {
    patch: &'a Patch,
    positions: &'a [[f32; 3]],
    normals: &'a [[f32; 3]],
    pub triangle: usize,
    pub weights: Vec3,
    pub heading: Vec3,
    pub normal: Vec3,
    corners: [Vec3; 3],
    edges: [Vec3; 2],
    /// Metric of the triangle plane and the inverse of its determinant.
    metric: [f64; 4],
}

impl<'a> Walker<'a> {
    pub fn new(
        patch: &'a Patch,
        positions: &'a [[f32; 3]],
        normals: &'a [[f32; 3]],
        triangle: usize,
        weights: Vec3,
    ) -> Self {
        let mut walker = Self {
            patch,
            positions,
            normals,
            triangle,
            weights,
            heading: [0.0; 3],
            normal: [0.0; 3],
            corners: [[0.0; 3]; 3],
            edges: [[0.0; 3]; 2],
            metric: [0.0; 4],
        };
        walker.enter(triangle);
        walker
    }

    fn enter(&mut self, triangle: usize) {
        self.triangle = triangle;
        self.corners =
            self.patch.triangles[triangle].map(|vertex| wide(self.positions[vertex as usize]));
        let [a, b, c] = self.corners;
        let (e1, e2) = (sub(b, a), sub(c, a));
        let (g11, g12, g22) = (dot(e1, e1), dot(e1, e2), dot(e2, e2));
        let det = g11 * g22 - g12 * g12;
        self.edges = [e1, e2];
        self.metric = [g11, g12, g22, if det > 1e-24 { 1.0 / det } else { 0.0 }];
        self.normal = normalize_or(cross(e1, e2), [0.0; 3]);
    }

    /// Head along the part of `direction` that lies in the surface.
    pub fn head_along(&mut self, direction: Vec3) -> bool {
        let flat = sub(direction, scale(self.normal, dot(direction, self.normal)));
        let size = length(flat);
        if size > 1e-9 {
            self.heading = scale(flat, 1.0 / size);
        }
        size > 1e-9
    }

    /// Slope of a per-vertex field along the surface (per meter).
    pub fn gradient(&self, field: &[f32]) -> Vec3 {
        let [f0, f1, f2] =
            self.patch.triangles[self.triangle].map(|vertex| f64::from(field[vertex as usize]));
        let (d1, d2) = (f1 - f0, f2 - f0);
        let [g11, g12, g22, inverse] = self.metric;
        let a = (d1 * g22 - d2 * g12) * inverse;
        let b = (d2 * g11 - d1 * g12) * inverse;
        add(scale(self.edges[0], a), scale(self.edges[1], b))
    }

    pub fn read(&self, field: &[f32]) -> f64 {
        let corners = self.patch.triangles[self.triangle];
        (0..3)
            .map(|k| self.weights[k] * f64::from(field[corners[k] as usize]))
            .sum()
    }

    /// Skin position and smooth normal here.
    pub fn point(&self) -> (Vec3, Vec3) {
        let corners = self.patch.triangles[self.triangle];
        surface_point(self.positions, self.normals, corners, self.weights)
    }

    /// Walk straight ahead; false when the edge of the patch stops the walk.
    pub fn step(&mut self, distance: f64) -> bool {
        let mut remaining = distance;
        for _ in 0..24 {
            if remaining <= 1e-12 {
                break;
            }
            let r1 = dot(self.heading, self.edges[0]);
            let r2 = dot(self.heading, self.edges[1]);
            let [g11, g12, g22, inverse] = self.metric;
            let v1 = (g22 * r1 - g12 * r2) * inverse;
            let v2 = (g11 * r2 - g12 * r1) * inverse;
            let speed = [-v1 - v2, v1, v2];
            let mut exit = None;
            let mut time = remaining;
            for (k, (weight, speed)) in self.weights.into_iter().zip(speed).enumerate() {
                if speed < 0.0 && -weight / speed < time {
                    time = -weight / speed;
                    exit = Some(k);
                }
            }
            let time = time.max(0.0);
            self.weights = add(self.weights, scale(speed, time));
            remaining -= time;
            let Some(exit) = exit else { break };
            self.weights[exit] = 0.0;
            let Some((next, [na, nc])) = self.patch.neighbors[self.triangle][exit] else {
                self.normalize();
                return false;
            };
            // Unfold the heading across the shared edge.
            let (a, c) = ((exit + 1) % 3, (exit + 2) % 3);
            let origin = self.corners[a];
            let edge = normalize_or(sub(self.corners[c], origin), [0.0; 3]);
            let along = dot(self.heading, edge);
            let across = (1.0 - along * along).max(0.0).sqrt();
            let (wa, wc) = (self.weights[a], self.weights[c]);
            self.enter(next);
            let opposite = 3 - na - nc;
            let inwards = sub(self.corners[opposite], origin);
            let inwards = sub(inwards, scale(edge, dot(inwards, edge)));
            let inwards = normalize_or(inwards, [0.0; 3]);
            self.heading = add(scale(edge, along), scale(inwards, across));
            self.weights[na] = wa;
            self.weights[nc] = wc;
            self.weights[opposite] = 0.0;
            self.normalize();
        }
        self.normalize();
        true
    }

    fn normalize(&mut self) {
        let positive = self.weights.map(|weight| weight.max(0.0));
        let sum: f64 = positive.iter().sum();
        self.weights = scale(positive, 1.0 / if sum > 0.0 { sum } else { 1.0 });
    }
}

/// Redistribute a polyline into `target` evenly spaced points.
pub(super) fn resample(points: &mut Vec<Vec3>, target: usize) {
    if points.len() == target {
        return;
    }
    let mut lengths = vec![0.0];
    for pair in points.windows(2) {
        lengths.push(lengths[lengths.len() - 1] + length(sub(pair[1], pair[0])));
    }
    let last = points.len() - 2;
    let total = lengths[last + 1];
    let mut segment = 0;
    let resampled = (0..target)
        .map(|p| {
            let s = total * (p as f64 / (target - 1) as f64);
            while segment < last && lengths[segment + 1] < s {
                segment += 1;
            }
            let span = lengths[segment + 1] - lengths[segment];
            let u = if span <= 1e-12 {
                0.0
            } else {
                ((s - lengths[segment]) / span).clamp(0.0, 1.0)
            };
            blend(
                [points[segment], points[segment + 1], [0.0; 3]],
                [1.0 - u, u, 0.0],
            )
        })
        .collect();
    *points = resampled;
}

/// Take the kinks out of a hair; its ends stay in place.
pub(crate) fn smooth(points: &mut [Vec3]) {
    for _ in 0..2 {
        let mut before = points[0];
        for p in 1..points.len().saturating_sub(1) {
            let here = points[p];
            points[p] = blend([before, here, points[p + 1]], [0.25, 0.5, 0.25]);
            before = here;
        }
    }
}
