//! Mallas ligeras: menos triángulos y sitio propio en la textura.

use face_render::Component;
use glam::{DVec3, Vec3};
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use std::collections::HashMap;

/// Huesos que sigue un punto y cuánto.
pub type Weights = ([u8; 4], [f32; 4]);

#[derive(Clone, Copy, Default)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: [f32; 2],
    pub tangent: [f32; 4],
    /// Punto de la malla del generador del que sale.
    pub source: u32,
    pub weights: Weights,
}

#[derive(Clone, Default)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Un trozo de persona de un solo material del generador.
#[derive(Clone)]
pub struct Part {
    pub component: Component,
    pub shape: Shape,
    /// Detalle en la textura comparado con el resto.
    pub detail: f32,
}

impl Shape {
    /// Se queda con unos triángulos de una malla grande y solo con sus puntos.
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

    /// Sin las piezas sueltas más pequeñas que `size` (m): cordones, botones.
    pub fn without_bits(&self, size: f32) -> Self {
        fn root(up: &mut [u32], mut v: u32) -> u32 {
            while up[v as usize] != v {
                up[v as usize] = up[up[v as usize] as usize];
                v = up[v as usize];
            }
            v
        }
        // Los puntos que están en el mismo sitio son el mismo.
        let mut same = HashMap::new();
        let mut up: Vec<u32> = (self.vertices.iter().enumerate())
            .map(|(v, own)| {
                *same
                    .entry(own.position.to_array().map(f32::to_bits))
                    .or_insert(v as u32)
            })
            .collect();
        for t in self.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|v| root(&mut up, v));
            up[b as usize] = a;
            let c = root(&mut up, c);
            up[c as usize] = a;
        }
        let mut boxes: HashMap<u32, (Vec3, Vec3)> = HashMap::new();
        for v in 0..self.vertices.len() as u32 {
            let place = self.vertices[v as usize].position;
            let own = boxes.entry(root(&mut up, v)).or_insert((place, place));
            *own = (own.0.min(place), own.1.max(place));
        }
        let list = self.indices.as_chunks::<3>().0.iter();
        let kept: Vec<u32> = list
            .filter(|t| {
                let (low, high) = boxes[&root(&mut up, t[0])];
                low.distance(high) > size
            })
            .flatten()
            .copied()
            .collect();
        self.only(&kept)
    }

    /// Puntos del borde de la malla.
    pub fn border(&self) -> std::collections::HashSet<u32> {
        let mut same = HashMap::new();
        let place = |v: u32| {
            self.vertices[v as usize]
                .position
                .to_array()
                .map(f32::to_bits)
        };
        for t in self.indices.as_chunks::<3>().0 {
            for k in 0..3 {
                let (a, b) = (place(t[k]), place(t[(k + 1) % 3]));
                *same.entry(if a < b { (a, b) } else { (b, a) }).or_insert(0) += 1;
            }
        }
        let ends: std::collections::HashSet<_> = same
            .into_iter()
            .filter(|(_, count)| *count == 1)
            .flat_map(|((a, b), _)| [a, b])
            .collect();
        (0..self.vertices.len() as u32)
            .filter(|&v| ends.contains(&place(v)))
            .map(|v| self.vertices[v as usize].source)
            .collect()
    }

    /// Quita triángulos hasta quedarse en unos `target`. `keep` dice qué puntos
    /// importan más.
    pub fn simplified(&self, target: usize, keep: impl Fn(&Vertex) -> SimplifyVertex) -> Self {
        if self.triangles() <= target {
            return self.clone();
        }
        let positions: Vec<[f32; 3]> = self.vertices.iter().map(|v| v.position.into()).collect();
        let bytes: Vec<u8> = positions
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let adapter = VertexDataAdapter::new(&bytes, 12, 0).unwrap();
        let attributes: Vec<f32> = (self.vertices.iter())
            .flat_map(|v| [v.normal.x, v.normal.y, v.normal.z, v.uv[0], v.uv[1]])
            .collect();
        let locks: Vec<SimplifyVertex> = (self.vertices.iter()).map(keep).collect();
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
        // Las piezas sueltas menores que este error (botones, ojales) se pueden ir;
        // con uno más grande se irían hasta los zapatos.
        let mut indices = reduce(&self.indices, 0.02, SimplifyOptions::Prune);
        if indices.len() > target * 33 / 10 {
            indices = reduce(&indices, 1.0, SimplifyOptions::None);
        }
        // Con muchos cortes en la textura no llega: aquí se le deja saltárselos.
        if indices.len() > target * 33 / 10 {
            indices = reduce(&indices, 1.0, SimplifyOptions::Permissive);
        }
        self.only(&indices)
    }

    /// La misma malla con otros triángulos, sin los puntos que sobran.
    pub fn only(&self, indices: &[u32]) -> Self {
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

    /// Ejes de la textura sobre la superficie, para el relieve.
    /// Reparte los huesos de cada punto con los de sus vecinos, para que ninguno
    /// tire por su cuenta. Los puntos repetidos en un corte del dibujo cuentan
    /// como uno. Por debajo de `above` no se toca nada.
    pub fn blend_weights(&mut self, times: usize, above: f32) {
        let mut names = std::collections::HashMap::new();
        let own: Vec<usize> = (self.vertices.iter())
            .map(|vertex| {
                let next = names.len();
                let place = vertex.position.to_array().map(f32::to_bits);
                *names.entry(place).or_insert(next)
            })
            .collect();
        let mut near = vec![std::collections::BTreeSet::new(); names.len()];
        for triangle in self.indices.as_chunks::<3>().0 {
            let points = triangle.map(|v| own[v as usize]);
            for a in points {
                near[a].extend(points.into_iter().filter(|&b| b != a));
            }
        }
        for (vertex, &point) in self.vertices.iter().zip(&own) {
            if vertex.position.y < above {
                near[point].clear();
            }
        }
        type Shares = std::collections::BTreeMap<u8, f32>;
        let mut shares = vec![Shares::new(); names.len()];
        for (vertex, &point) in self.vertices.iter().zip(&own) {
            let list = vertex.weights.0.into_iter().zip(vertex.weights.1);
            shares[point] = Shares::new();
            for (bone, share) in list {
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

    pub fn find_tangents(&mut self) {
        let mut sums = vec![(Vec3::ZERO, Vec3::ZERO); self.vertices.len()];
        for t in self.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| &self.vertices[i as usize]);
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
            for &i in t {
                sums[i as usize].0 += along;
                sums[i as usize].1 += down;
            }
        }
        for (vertex, (along, down)) in self.vertices.iter_mut().zip(sums) {
            let n = vertex.normal;
            let tangent = (along - n * n.dot(along)).normalize_or(n.any_orthonormal_vector());
            let side = if n.cross(tangent).dot(down) < 0.0 {
                -1.0
            } else {
                1.0
            };
            vertex.tangent = [tangent.x, tangent.y, tangent.z, side];
        }
    }
}

/// Reparte las piezas en una textura cuadrada: corta cada una por donde menos
/// se nota y las coloca sin que se pisen.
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
    let decl = MeshDecl {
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
    atlas.add_mesh(&decl).expect("malla para repartir");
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

/// Busca deprisa los puntos cercanos.
pub struct Near {
    cells: HashMap<[i32; 3], Vec<u32>>,
    side: f32,
}

impl Near {
    pub fn new(points: impl Iterator<Item = (u32, Vec3)>, side: f32) -> Self {
        let mut cells: HashMap<_, Vec<u32>> = HashMap::new();
        for (number, point) in points {
            cells
                .entry(Self::cell(point, side))
                .or_default()
                .push(number);
        }
        Self { cells, side }
    }

    fn cell(point: Vec3, side: f32) -> [i32; 3] {
        (point / side).floor().as_ivec3().to_array()
    }

    /// El punto con menor distancia, que calcula `gap` (nunca menos que la real).
    pub fn best(&self, point: Vec3, rings: i32, gap: impl Fn(u32) -> f32) -> Option<(u32, f32)> {
        let [x, y, z] = Self::cell(point, self.side);
        let mut best: Option<(u32, f32)> = None;
        for ring in 0..=rings {
            if best.is_some_and(|(_, gap)| gap <= (ring - 1) as f32 * self.side) {
                break;
            }
            for i in -ring..=ring {
                for j in -ring..=ring {
                    for k in -ring..=ring {
                        if i.abs().max(j.abs()).max(k.abs()) != ring {
                            continue;
                        }
                        for &number in self.cells.get(&[x + i, y + j, z + k]).into_iter().flatten()
                        {
                            let own = gap(number);
                            if best.is_none_or(|(_, gap)| own < gap) {
                                best = Some((number, own));
                            }
                        }
                    }
                }
            }
        }
        best
    }
}

/// Los cuatro huesos que más cuentan, sin repetir y sumando uno.
pub fn strongest(mut list: Vec<(usize, f32)>) -> Weights {
    list.sort_by_key(|(bone, _)| *bone);
    list.dedup_by(|b, a| {
        let same = a.0 == b.0;
        if same {
            a.1 += b.1;
        }
        same
    });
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
