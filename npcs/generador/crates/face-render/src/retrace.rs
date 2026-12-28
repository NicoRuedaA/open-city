//! The picture of a garment on a lighter mesh of it.
//!
//! A garment brings its own picture, cut in many pieces. A mesh with fewer
//! triangles has some that go from one piece to another, and between both the
//! picture holds anything. So the light mesh is painted in small bits, and each
//! takes its part of the picture from the garment as it came.

use std::collections::HashMap;

use face_core::Mesh;
use glam::{Vec2, Vec3};

use crate::model::MeshVertex;

/// Sides of the largest bits along the atlas, whatever its pixels.
const BITS: f32 = 300.0;
const CELL: f32 = 0.02;

struct Triangle {
    corners: [u32; 3],
    at: [Vec3; 3],
    way: Vec3,
}

/// One garment, ready to look for the place next to another.
pub struct Garment<'a> {
    all: &'a [MeshVertex],
    triangles: Vec<Triangle>,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

/// More vertices for the atlas, three for every triangle.
#[derive(Default)]
pub struct Bits {
    pub vertices: Vec<MeshVertex>,
    /// Place on the atlas, vertex that lends its shade, and tangent.
    pub more: Vec<[f32; 8]>,
}

fn cell(point: Vec3) -> [i32; 3] {
    (point / CELL).floor().as_ivec3().to_array()
}

/// Shares of the corners in a point of the plane of a triangle, also outside.
fn shares([a, b, c]: [Vec3; 3], point: Vec3) -> [f32; 3] {
    let [u, v, w] = [b - a, c - a, point - a];
    let (uu, uv, vv, wu, wv) = (u.dot(u), u.dot(v), v.dot(v), w.dot(u), w.dot(v));
    let area = (uu * vv - uv * uv).max(1e-18);
    let [s, t] = [(vv * wu - uv * wv) / area, (uu * wv - uv * wu) / area];
    [1.0 - s - t, s, t]
}

/// Closest point of a triangle.
fn closest(at: [Vec3; 3], point: Vec3) -> Vec3 {
    let own = shares(at, point);
    if own.iter().all(|&share| share >= 0.0) {
        return at[0] * own[0] + at[1] * own[1] + at[2] * own[2];
    }
    let edge = |a: Vec3, b: Vec3| {
        let way = b - a;
        a + way * ((point - a).dot(way) / way.length_squared().max(1e-18)).clamp(0.0, 1.0)
    };
    let edges = [edge(at[0], at[1]), edge(at[1], at[2]), edge(at[2], at[0])];
    let far = |p: &Vec3| p.distance_squared(point);
    (edges.into_iter())
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .expect("three edges")
}

impl<'a> Garment<'a> {
    /// The garment that a vertex of a figure is of, if any.
    pub fn number(all: &[MeshVertex], vertex: u32) -> Option<i32> {
        let [material, number, ..] = all[vertex as usize].surface;
        (material as i32 == body_material()).then_some(number as i32)
    }

    pub fn new(all: &'a [MeshVertex], body: &Mesh, number: i32) -> Self {
        let mut own = Self {
            all,
            triangles: Vec::new(),
            cells: HashMap::new(),
        };
        for corners in body.indices.as_chunks::<3>().0 {
            if Self::number(all, corners[0]) != Some(number) {
                continue;
            }
            let at = corners.map(|v| Vec3::from(all[v as usize].position));
            let way = (at[1] - at[0]).cross(at[2] - at[0]);
            if way.length() < 1e-12 {
                continue;
            }
            let index = own.triangles.len() as u32;
            let low = cell(at[0].min(at[1]).min(at[2]));
            let high = cell(at[0].max(at[1]).max(at[2]));
            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    for z in low[2]..=high[2] {
                        own.cells.entry([x, y, z]).or_default().push(index);
                    }
                }
            }
            let way = way.normalize();
            let corners = *corners;
            own.triangles.push(Triangle { corners, at, way });
        }
        own
    }

    /// The triangle next to a point that looks to the same side.
    fn next_to(&self, point: Vec3, way: Vec3) -> Option<&Triangle> {
        let [x, y, z] = cell(point);
        let mut best: Option<(f32, &Triangle)> = None;
        for ring in 0..=6i32 {
            if best.is_some_and(|(far, _)| far <= (ring - 1) as f32 * CELL) {
                break;
            }
            for i in -ring..=ring {
                for j in -ring..=ring {
                    for k in -ring..=ring {
                        if i.abs().max(j.abs()).max(k.abs()) != ring {
                            continue;
                        }
                        for &index in self.cells.get(&[x + i, y + j, z + k]).into_iter().flatten() {
                            let own = &self.triangles[index as usize];
                            let turned = 1.0 - own.way.dot(way);
                            let far = closest(own.at, point).distance(point) + 0.01 * turned;
                            if best.is_none_or(|(least, _)| far < least) {
                                best = Some((far, own));
                            }
                        }
                    }
                }
            }
        }
        best.map(|(_, own)| own)
    }

    /// Cut a triangle of the light mesh into bits.
    pub fn trace(&self, corners: [(u32, [f32; 2], [f32; 4]); 3], bits: &mut Bits) {
        let own = corners.map(|(v, ..)| self.all[v as usize]);
        let at = own.map(|vertex| Vec3::from(vertex.position));
        let places = corners.map(|(_, place, _)| Vec2::from(place));
        let longest = [(0, 1), (1, 2), (2, 0)]
            .map(|(a, b)| places[a].distance(places[b]))
            .into_iter()
            .fold(0.0, f32::max);
        let steps = (longest * BITS).ceil().clamp(1.0, 256.0) as u32;
        let flat = (at[1] - at[0]).cross(at[2] - at[0]).normalize_or_zero();
        let share = |i: u32, j: u32| {
            let [s, t] = [i, j].map(|own| own as f32 / steps as f32);
            [1.0 - s - t, s, t]
        };
        for i in 0..steps {
            for j in 0..steps - i {
                let first = [share(i, j), share(i + 1, j), share(i, j + 1)];
                self.bit(&own, at, flat, corners, first, bits);
                if i + j + 1 < steps {
                    let second = [share(i + 1, j), share(i + 1, j + 1), share(i, j + 1)];
                    self.bit(&own, at, flat, corners, second, bits);
                }
            }
        }
    }

    fn bit(
        &self,
        own: &[MeshVertex; 3],
        at: [Vec3; 3],
        flat: Vec3,
        corners: [(u32, [f32; 2], [f32; 4]); 3],
        of: [[f32; 3]; 3],
        bits: &mut Bits,
    ) {
        fn mix<const N: usize>(list: [[f32; N]; 3], of: [f32; 3]) -> [f32; N] {
            std::array::from_fn(|k| (0..3).map(|c| list[c][k] * of[c]).sum())
        }
        let points = of.map(|of| at[0] * of[0] + at[1] * of[1] + at[2] * of[2]);
        let middle = (points[0] + points[1] + points[2]) / 3.0;
        let source = self.next_to(middle, flat);
        for (of, point) in of.into_iter().zip(points) {
            let nearest = (0..3).max_by(|&a, &b| of[a].total_cmp(&of[b])).unwrap();
            let mut vertex = own[nearest];
            vertex.position = point.to_array();
            vertex.normal = mix(own.map(|v| v.normal), of);
            vertex.template = mix(own.map(|v| v.template), of);
            vertex.uv = mix(own.map(|v| v.uv), of);
            let mut shade = corners[nearest].0;
            if let Some(source) = source {
                let from = shares(source.at, point);
                let uvs = source.corners.map(|v| self.all[v as usize].uv);
                vertex.uv = mix(uvs, from);
                let nearest = (0..3).max_by(|&a, &b| from[a].total_cmp(&from[b])).unwrap();
                shade = source.corners[nearest];
            }
            let [x, y] = mix(corners.map(|(_, place, _)| place), of);
            let mut tangent = mix(corners.map(|(.., tangent)| tangent), of);
            tangent[3] = corners[0].2[3];
            let [a, b, c, d] = tangent;
            bits.vertices.push(vertex);
            bits.more.push([x, y, shade as f32, 0.0, a, b, c, d]);
        }
    }
}

/// Number of `Material::Made` of `body-core`, the same as in the shader.
const fn body_material() -> i32 {
    23
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square of two triangles, whose picture is in two far pieces.
    #[test]
    fn a_triangle_across_a_cut_takes_both_pieces() {
        let point = |x: f32, y: f32, uv: [f32; 2]| MeshVertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv,
            surface: [23.0, 0.0, 0.0, 0.0],
            ..bytemuck::Zeroable::zeroed()
        };
        // Left half near the start of the picture, right half near its end.
        let all = vec![
            point(0.0, 0.0, [0.0, 0.0]),
            point(0.05, 0.0, [0.1, 0.0]),
            point(0.05, 0.1, [0.1, 0.2]),
            point(0.0, 0.1, [0.0, 0.2]),
            point(0.05, 0.0, [0.8, 0.0]),
            point(0.1, 0.0, [0.9, 0.0]),
            point(0.1, 0.1, [0.9, 0.2]),
            point(0.05, 0.1, [0.8, 0.2]),
        ];
        let body = Mesh {
            indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
            ..Default::default()
        };
        let garment = Garment::new(&all, &body, 0);
        let mut bits = Bits::default();
        let corner = |v: u32, place| (v, place, [1.0, 0.0, 0.0, 1.0]);
        let light = [
            corner(0, [0.0, 0.0]),
            corner(5, [1.0, 0.0]),
            corner(6, [1.0, 1.0]),
        ];
        garment.trace(light, &mut bits);
        assert!(bits.vertices.len() > 1000);
        for bit in bits.vertices.as_chunks::<3>().0 {
            let middle = (0..3).map(|k| bit[k].position[0]).sum::<f32>() / 3.0;
            for vertex in bit {
                let [x, y, _] = vertex.position;
                let wanted = if middle < 0.05 {
                    x * 2.0
                } else {
                    x * 2.0 + 0.7
                };
                assert!((vertex.uv[0] - wanted).abs() < 1e-3, "{vertex:?}");
                assert!((vertex.uv[1] - y * 2.0).abs() < 1e-3);
            }
        }
    }
}
