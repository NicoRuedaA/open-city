//! Meshes with fewer triangles and a place of their own on a texture.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use face_render::Component;
use glam::{DVec3, Vec3};
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};

/// Bones that a vertex follows, and how much.
pub type Weights = ([u8; 4], [f32; 4]);

#[derive(Clone, Copy, Default)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: [f32; 2],
    pub tangent: [f32; 4],
    /// Vertex of the generated mesh that it comes from.
    pub source: u32,
    pub weights: Weights,
}

#[derive(Clone, Default)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// A piece of a figure of one material of the renderer.
#[derive(Clone)]
pub struct Part {
    pub component: Component,
    pub shape: Shape,
    /// How much more of the texture it gets than others of its size.
    pub detail: f32,
}

type Bits = [u32; 3];

fn bits(place: Vec3) -> Bits {
    place.to_array().map(f32::to_bits)
}

impl Shape {
    /// Some triangles of a larger mesh, with only their vertices.
    pub fn cut(
        triangles: impl Iterator<Item = [u32; 3]>,
        vertex: impl Fn(u32) -> (DVec3, [f32; 3], [f32; 2]),
    ) -> Self {
        let mut numbers = HashMap::new();
        let mut shape = Self::default();
        for source in triangles.flatten() {
            let next = shape.vertices.len() as u32;
            let index = *numbers.entry(source).or_insert_with(|| {
                let (position, normal, uv) = vertex(source);
                shape.vertices.push(Vertex {
                    position: position.as_vec3(),
                    normal: Vec3::from(normal).normalize_or(Vec3::Y),
                    uv,
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    source,
                    weights: ([0; 4], [1.0, 0.0, 0.0, 0.0]),
                });
                next
            });
            shape.indices.push(index);
        }
        shape
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Vertices of the mesh it comes from that are at its open edges.
    pub fn border(&self) -> HashSet<u32> {
        let place = |v: u32| bits(self.vertices[v as usize].position);
        let mut sides: HashMap<(Bits, Bits), u32> = HashMap::new();
        for triangle in self.indices.as_chunks::<3>().0 {
            for k in 0..3 {
                let (a, b) = (place(triangle[k]), place(triangle[(k + 1) % 3]));
                *sides.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let open = sides.into_iter().filter(|(_, count)| *count == 1);
        let ends: HashSet<Bits> = open.flat_map(|((a, b), _)| [a, b]).collect();
        let own = self.vertices.iter();
        own.filter(|vertex| ends.contains(&bits(vertex.position)))
            .map(|vertex| vertex.source)
            .collect()
    }

    /// Take triangles away until some `target` are left. `keep` tells which
    /// vertices matter most.
    pub fn simplified(&self, target: usize, keep: impl Fn(&Vertex) -> SimplifyVertex) -> Self {
        if self.triangles() <= target {
            return self.clone();
        }
        let bytes: Vec<u8> = (self.vertices.iter())
            .flat_map(|vertex| vertex.position.to_array())
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let adapter = VertexDataAdapter::new(&bytes, 12, 0).expect("places of vertices");
        let attributes: Vec<f32> = (self.vertices.iter())
            .flat_map(|v| [v.normal.x, v.normal.y, v.normal.z, v.uv[0], v.uv[1]])
            .collect();
        let locks: Vec<SimplifyVertex> = self.vertices.iter().map(keep).collect();
        let reduce = |indices: &[u32], error, options| {
            meshopt::simplify_with_attributes_and_locks(
                indices,
                &adapter,
                &attributes,
                &[0.25, 0.25, 0.25, 0.3, 0.3],
                20,
                &locks,
                target * 3,
                error,
                options,
                None,
            )
        };
        // Loose pieces smaller than this error, as buttonholes, may go.
        let mut indices = reduce(&self.indices, 0.02, SimplifyOptions::Prune);
        if indices.len() > target * 33 / 10 {
            indices = reduce(&indices, 1.0, SimplifyOptions::None);
        }
        self.only(&indices)
    }

    /// The same vertices with other triangles, without those left over.
    fn only(&self, indices: &[u32]) -> Self {
        let mut numbers = vec![u32::MAX; self.vertices.len()];
        let mut shape = Self::default();
        for &index in indices {
            let number = &mut numbers[index as usize];
            if *number == u32::MAX {
                *number = shape.vertices.len() as u32;
                shape.vertices.push(self.vertices[index as usize]);
            }
            shape.indices.push(*number);
        }
        shape
    }

    pub fn append(&mut self, other: &Self) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices
            .extend(other.indices.iter().map(|index| index + base));
    }

    /// Share the bones of every vertex with its neighbours, so that none pulls
    /// on its own. Vertices in the same place count as one. Nothing changes
    /// under a height.
    pub fn blend_weights(&mut self, times: usize, above: f32) {
        let mut names = HashMap::new();
        let own: Vec<usize> = (self.vertices.iter())
            .map(|vertex| {
                let next = names.len();
                *names.entry(bits(vertex.position)).or_insert(next)
            })
            .collect();
        let mut near = vec![BTreeSet::new(); names.len()];
        for triangle in self.indices.as_chunks::<3>().0 {
            let points = triangle.map(|v| own[v as usize]);
            for a in points {
                near[a].extend(points.into_iter().filter(|&b| b != a));
            }
        }
        type Shares = BTreeMap<u8, f32>;
        let mut shares = vec![Shares::new(); names.len()];
        for (vertex, &point) in self.vertices.iter().zip(&own) {
            if vertex.position.y < above {
                near[point].clear();
            }
            shares[point] = Shares::new();
            for (bone, share) in vertex.weights.0.into_iter().zip(vertex.weights.1) {
                *shares[point].entry(bone).or_default() += share;
            }
        }
        for _ in 0..times {
            let before = shares.clone();
            for (point, list) in near.iter().enumerate().filter(|(_, list)| !list.is_empty()) {
                let part = 0.5 / list.len() as f32;
                let mut sum = Shares::new();
                let all = list.iter().map(|&k| (k, part)).chain([(point, 0.5)]);
                for (k, part) in all {
                    for (&bone, share) in &before[k] {
                        *sum.entry(bone).or_default() += share * part;
                    }
                }
                shares[point] = sum;
            }
        }
        for (vertex, &point) in self.vertices.iter_mut().zip(&own) {
            let list = shares[point].iter();
            vertex.weights = strongest(list.map(|(&bone, &share)| (bone.into(), share)).collect());
        }
    }

    /// Axes of the texture on the surface, for its relief.
    pub fn find_tangents(&mut self) {
        let mut sums = vec![(Vec3::ZERO, Vec3::ZERO); self.vertices.len()];
        for triangle in self.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|v| &self.vertices[v as usize]);
            let (e1, e2) = (b.position - a.position, c.position - a.position);
            let [u1, v1] = [b.uv[0] - a.uv[0], b.uv[1] - a.uv[1]];
            let [u2, v2] = [c.uv[0] - a.uv[0], c.uv[1] - a.uv[1]];
            let area = u1 * v2 - u2 * v1;
            if area.abs() < 1e-12 {
                continue;
            }
            let size = e1.cross(e2).length();
            let along = ((e1 * v2 - e2 * v1) / area).normalize_or_zero() * size;
            let down = ((e2 * u1 - e1 * u2) / area).normalize_or_zero() * size;
            for &v in triangle {
                sums[v as usize].0 += along;
                sums[v as usize].1 += down;
            }
        }
        for (vertex, (along, down)) in self.vertices.iter_mut().zip(sums) {
            let normal = vertex.normal;
            let tangent = along - normal * normal.dot(along);
            let tangent = tangent.normalize_or(normal.any_orthonormal_vector());
            // The third axis goes up the picture, as everybody expects.
            let side = if normal.cross(tangent).dot(down) < 0.0 {
                1.0
            } else {
                -1.0
            };
            vertex.tangent = [tangent.x, tangent.y, tangent.z, side];
        }
    }
}

/// Give every part its place on a square texture: cut where it shows least, and
/// laid out so that nothing overlaps.
pub fn unfold(parts: &mut [Part], size: u32) {
    use xatlas_rs_v2::*;
    let mut positions: Vec<f32> = Vec::new();
    let mut normals: Vec<f32> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut materials: Vec<u32> = Vec::new();
    let mut origins: Vec<(usize, usize)> = Vec::new();
    for (k, part) in parts.iter().enumerate() {
        let base = origins.len() as u32;
        for (v, vertex) in part.shape.vertices.iter().enumerate() {
            positions.extend((vertex.position * part.detail).to_array());
            normals.extend(vertex.normal.to_array());
            origins.push((k, v));
        }
        indices.extend(part.shape.indices.iter().map(|index| index + base));
        materials.extend(std::iter::repeat_n(k as u32, part.shape.triangles()));
    }
    let mesh = MeshDecl {
        vertex_position_data: MeshData::Contiguous(&positions),
        vertex_normal_data: Some(MeshData::Contiguous(&normals)),
        vertex_uv_data: None,
        face_ignore_data: None,
        face_material_data: Some(&materials),
        face_vertex_count: None,
        index_data: Some(IndexData::U32(&indices)),
        face_count: materials.len() as u32,
        epsilon: 1e-7,
    };
    let mut atlas = Xatlas::new();
    atlas.add_mesh(&mesh).expect("a mesh to lay out");
    atlas.generate(
        &ChartOptions {
            param_func: None,
            max_chart_area: 0.0,
            max_boundary_length: 0.0,
            normal_deviation_weight: 1.4,
            roundness_weight: 0.01,
            straightness_weight: 6.0,
            normal_seam_weight: 1.0,
            texture_seam_weight: 0.0,
            max_cost: 4.0,
            max_iterations: 2,
            use_input_mesh_uvs: false,
            fix_winding: false,
        },
        &PackOptions {
            max_chart_size: 0,
            padding: 4,
            texels_per_unit: 0.0,
            resolution: size,
            bilinear: true,
            block_align: false,
            brute_force: false,
            create_image: false,
            rotate_charts_to_axis: true,
            rotate_charts: true,
        },
    );
    let [width, height] = [atlas.width(), atlas.height()].map(|side| side.max(1) as f32);
    let square = width.max(height);
    let meshes = atlas.meshes();
    let mut shapes = vec![Shape::default(); parts.len()];
    let mut numbers: HashMap<u32, u32> = HashMap::new();
    for (face, triangle) in meshes[0].index_array.as_chunks::<3>().0.iter().enumerate() {
        let shape = &mut shapes[materials[face] as usize];
        for &index in triangle {
            let number = *numbers.entry(index).or_insert_with(|| {
                let own = &meshes[0].vertex_array[index as usize];
                let (k, v) = origins[own.xref as usize];
                let mut vertex = parts[k].shape.vertices[v];
                vertex.uv = own.uv.map(|value| value / square);
                shape.vertices.push(vertex);
                shape.vertices.len() as u32 - 1
            });
            shape.indices.push(number);
        }
    }
    drop(meshes);
    for (part, shape) in parts.iter_mut().zip(shapes) {
        part.shape = shape;
    }
}

/// The four bones that count most, each once, adding up to one.
pub fn strongest(mut list: Vec<(usize, f32)>) -> Weights {
    list.sort_by_key(|(bone, _)| *bone);
    list.dedup_by(|b, a| {
        let same = a.0 == b.0;
        if same {
            a.1 += b.1;
        }
        same
    });
    list.retain(|(_, share)| *share > 1e-4);
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    list.truncate(4);
    let sum: f32 = list.iter().map(|(_, share)| share).sum();
    let mut weights: Weights = ([0; 4], [0.0; 4]);
    for (k, (bone, share)) in list.into_iter().enumerate() {
        weights.0[k] = bone as u8;
        weights.1[k] = share / sum;
    }
    weights
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_add_up_and_join_repeated_bones() {
        let list = vec![
            (3, 0.2),
            (1, 0.4),
            (3, 0.3),
            (7, 0.05),
            (9, 0.04),
            (2, 0.01),
        ];
        let (bones, shares) = strongest(list);
        assert_eq!(bones, [3, 1, 7, 9]);
        assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!(shares.is_sorted_by(|a, b| a >= b));
    }

    #[test]
    fn parts_do_not_overlap_on_the_texture() {
        // Two squares.
        let square = |z: f64| {
            let corner = move |v: u32| {
                let place = DVec3::new(f64::from(v & 1), f64::from(v >> 1), z);
                (place, [0.0, 0.0, 1.0], [0.0; 2])
            };
            Shape::cut([[0, 1, 2], [2, 1, 3]].into_iter(), corner)
        };
        let part = |z| Part {
            component: Component::Body,
            shape: square(z),
            detail: 1.0,
        };
        let mut parts = [part(0.0), part(1.0)];
        unfold(&mut parts, 256);
        let boxes = parts.each_ref().map(|part| {
            assert_eq!(part.shape.triangles(), 2);
            [0, 1].map(|axis| {
                let places = part.shape.vertices.iter().map(|vertex| vertex.uv[axis]);
                places.fold([f32::MAX, f32::MIN], |[low, high], at| {
                    [low.min(at), high.max(at)]
                })
            })
        });
        let [a, b] = boxes;
        assert!((0..2).any(|axis| a[axis][1] < b[axis][0] || b[axis][1] < a[axis][0]));
        assert!(
            boxes
                .as_flattened()
                .as_flattened()
                .iter()
                .all(|at| (0.0..=1.0).contains(at))
        );
    }
}
