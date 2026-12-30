//! Tender sobre las cuestas lo que se dibuja como si el suelo fuera llano: calzadas, aceras,
//! bordillos, pintura, caminos.
//!
//! Cada triángulo se corta por los cuadros del relieve y por la diagonal de cada cuadro
//! ([`city_proto::relief`]), así que la malla queda pegada al suelo de la física en todos sus
//! puntos y no solo en las esquinas.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use city_proto::bridge::Span;
use city_proto::city::Point;
use city_proto::relief::Relief;
use city_proto::underpass::carve;

/// Vértice con todo lo que lleva: posición, normal, UV, tangente y color.
#[derive(Clone, Copy)]
struct V {
    pos: Vec3,
    nor: Vec3,
    uv: Vec2,
    tan: Vec4,
    col: Vec4,
}

impl V {
    fn lerp(&self, o: &V, t: f32) -> V {
        V { pos: self.pos.lerp(o.pos, t), nor: self.nor.lerp(o.nor, t), uv: self.uv.lerp(o.uv, t), tan: self.tan.lerp(o.tan, t).truncate().extend(self.tan.w), col: self.col.lerp(o.col, t) }
    }
}

/// Se queda con la parte del polígono donde `side` no es negativo.
fn clip(poly: &[V], side: impl Fn(Vec3) -> f32, out: &mut Vec<V>) {
    out.clear();
    for (i, a) in poly.iter().enumerate() {
        let b = &poly[(i + 1) % poly.len()];
        let (da, db) = (side(a.pos), side(b.pos));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            out.push(a.lerp(b, da / (da - db)));
        }
    }
}

/// Filas o columnas que toca el polígono en un eje, en cuadros.
fn span(poly: &[V], along: impl Fn(Vec3) -> f32) -> std::ops::Range<i32> {
    let (lo, hi) = poly.iter().map(|v| along(v.pos)).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let from = lo.floor() as i32;
    from..(hi.ceil() as i32).max(from + 1)
}

/// Triángulos de una malla, colocada con `tf`, y qué lleva además de posición y normal: UV, tangente y
/// color.
fn read(mesh: &Mesh, tf: Transform) -> (Vec<[V; 3]>, [bool; 3]) {
    let float3 = |id| mesh.attribute(id).and_then(|a| a.as_float3());
    let pos = float3(Mesh::ATTRIBUTE_POSITION).expect("malla con posiciones");
    let nor = float3(Mesh::ATTRIBUTE_NORMAL);
    let uv = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(v)) => Some(v),
        _ => None,
    };
    let float4 = |id| match mesh.attribute(id) {
        Some(VertexAttributeValues::Float32x4(v)) => Some(v),
        _ => None,
    };
    let (tan, col) = (float4(Mesh::ATTRIBUTE_TANGENT), vertex_colors(mesh));
    let vertex = |i: usize| V {
        pos: tf.transform_point(pos[i].into()),
        nor: tf.rotation * nor.map_or(Vec3::Y, |n| n[i].into()),
        uv: uv.map_or(Vec2::ZERO, |u| u[i].into()),
        tan: tan.map_or(Vec4::X, |t| (tf.rotation * Vec3::new(t[i][0], t[i][1], t[i][2])).extend(t[i][3])),
        col: col.as_ref().map_or(Vec4::ONE, |c| c[i].into()),
    };
    let order: Vec<usize> = mesh.indices().map_or_else(|| (0..pos.len()).collect(), |i| i.iter().collect());
    (order.chunks_exact(3).map(|t| [vertex(t[0]), vertex(t[1]), vertex(t[2])]).collect(), [uv.is_some(), tan.is_some(), col.is_some()])
}

fn write(points: &[V], index: Vec<u32>, [uv, tan, col]: [bool; 3]) -> Mesh {
    let mut out = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    out.insert_attribute(Mesh::ATTRIBUTE_POSITION, points.iter().map(|v| v.pos.to_array()).collect::<Vec<_>>());
    out.insert_attribute(Mesh::ATTRIBUTE_NORMAL, points.iter().map(|v| v.nor.to_array()).collect::<Vec<_>>());
    if uv {
        out.insert_attribute(Mesh::ATTRIBUTE_UV_0, points.iter().map(|v| v.uv.to_array()).collect::<Vec<_>>());
    }
    if tan {
        out.insert_attribute(Mesh::ATTRIBUTE_TANGENT, points.iter().map(|v| v.tan.to_array()).collect::<Vec<_>>());
    }
    if col {
        out.insert_attribute(Mesh::ATTRIBUTE_COLOR, points.iter().map(|v| v.col.to_array()).collect::<Vec<_>>());
    }
    out.insert_indices(Indices::U32(index));
    out
}

/// Lo que queda de un triángulo al quitarle los huecos.
fn outside(tri: &[V; 3], holes: &[[Point; 4]]) -> Vec<Vec<V>> {
    carve(tri, holes, |v| [v.pos.x, v.pos.z], V::lerp).unwrap_or_else(|| vec![tri.to_vec()])
}

/// Colores por vértice. Los modelos los traen a 16 bits ([`crate::painted::gltf_plugin`]); lo que hace el juego, en
/// coma flotante.
pub fn vertex_colors(mesh: &Mesh) -> Option<std::borrow::Cow<'_, [[f32; 4]]>> {
    match mesh.attribute(Mesh::ATTRIBUTE_COLOR)? {
        VertexAttributeValues::Float32x4(c) => Some(c.as_slice().into()),
        VertexAttributeValues::Unorm16x4(c) => Some(c.iter().map(|c| c.map(|v| f32::from(v) / 65535.0)).collect()),
        VertexAttributeValues::Unorm8x4(c) => Some(c.iter().map(|c| c.map(|v| f32::from(v) / 255.0)).collect()),
        _ => None,
    }
}

/// La malla sin lo que cae dentro de unos huecos, vistos desde arriba.
pub fn cut(mesh: &Mesh, holes: &[[Point; 4]]) -> Mesh {
    let (triangles, kept) = read(mesh, Transform::default());
    let (mut points, mut index): (Vec<V>, Vec<u32>) = (Vec::new(), Vec::new());
    for piece in triangles.iter().flat_map(|t| outside(t, holes)) {
        let first = points.len() as u32;
        index.extend((1..piece.len() as u32 - 1).flat_map(|k| [first, first + k, first + k + 1]));
        points.extend(piece);
    }
    write(&points, index, kept)
}

/// Lo que cae de la malla en los puentes, subido a su tablero. `None` si no cae nada.
pub fn onto(mesh: &Mesh, spans: &[Span]) -> Option<Mesh> {
    let (triangles, kept) = read(mesh, Transform::default());
    let (mut points, mut index): (Vec<V>, Vec<u32>) = (Vec::new(), Vec::new());
    for (span, i) in spans.iter().flat_map(|s| s.sections().map(move |i| (s, i))) {
        let quad = span.quad(i, 0.0).map(Vec2::from);
        let turn = (0..4).map(|k| quad[k].perp_dot(quad[(k + 1) % 4])).sum::<f32>().signum();
        for tri in &triangles {
            let mut left = tri.to_vec();
            let mut next = Vec::new();
            for k in 0..4 {
                let (a, b) = (quad[k], quad[(k + 1) % 4]);
                clip(&left, |p| (b - a).perp_dot(p.xz() - a) * turn, &mut next);
                std::mem::swap(&mut left, &mut next);
            }
            if left.len() < 3 {
                continue;
            }
            let first = points.len() as u32;
            index.extend((1..left.len() as u32 - 1).flat_map(|k| [first, first + k, first + k + 1]));
            let middle = left.iter().map(|v| v.pos.xz()).sum::<Vec2>() / left.len() as f32;
            let [east, south] = span.deck(middle.x, middle.y).map_or([0.0; 2], |d| d.slope);
            points.extend(left.into_iter().map(|mut v| {
                v.pos.y += span.level(i, [v.pos.x, v.pos.z]);
                v.nor = Vec3::new(-east, 1.0, -south).normalize();
                let t = v.tan.truncate();
                v.tan = Vec3::new(t.x, t.y + east * t.x + south * t.z, t.z).normalize_or(Vec3::X).extend(v.tan.w);
                v
            }));
        }
    }
    (!index.is_empty()).then(|| write(&points, index, kept))
}

/// La malla `mesh`, colocada con `tf` sobre un suelo llano, tendida sobre el relieve y sin lo que cae
/// en las rampas de los pasos inferiores (`holes`). Sale en coordenadas de la ciudad.
pub fn drape(mesh: &Mesh, tf: Transform, relief: &Relief, holes: &[[Point; 4]]) -> Mesh {
    let (triangles, kept) = read(mesh, tf);
    let (mut points, mut index): (Vec<V>, Vec<u32>) = (Vec::new(), Vec::new());
    let [x0, z0] = relief.at;
    let gx = |p: Vec3| (p.x - x0) / relief.cell;
    let gz = |p: Vec3| (p.z - z0) / relief.cell;
    let (mut a, mut row, mut b, mut cell, mut half) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for tri in triangles.iter().flat_map(|t| outside(t, holes)) {
        for i in span(&tri, gz) {
            clip(&tri, |p| gz(p) - i as f32, &mut a);
            clip(&a, |p| (i + 1) as f32 - gz(p), &mut row);
            if row.len() < 3 {
                continue;
            }
            for j in span(&row, gx) {
                clip(&row, |p| gx(p) - j as f32, &mut b);
                clip(&b, |p| (j + 1) as f32 - gx(p), &mut cell);
                if cell.len() < 3 {
                    continue;
                }
                let diagonal = |p: Vec3| gx(p) + gz(p) - (i + j + 1) as f32;
                let across = cell.iter().any(|v| diagonal(v.pos) > 1e-4) && cell.iter().any(|v| diagonal(v.pos) < -1e-4);
                for side in if across { &[1.0f32, -1.0][..] } else { &[0.0][..] } {
                    if *side == 0.0 {
                        half.clone_from(&cell);
                    } else {
                        clip(&cell, |p| diagonal(p) * side, &mut half);
                    }
                    let first = points.len() as u32;
                    let before = index.len();
                    for k in 1..half.len().saturating_sub(1) {
                        if (half[k].pos - half[0].pos).cross(half[k + 1].pos - half[0].pos).length_squared() > 1e-12 {
                            index.extend([first, first + k as u32, first + k as u32 + 1]);
                        }
                    }
                    if index.len() > before {
                        points.extend_from_slice(&half);
                    }
                }
            }
        }
    }
    for v in &mut points {
        let [ex, ez] = relief.slope(v.pos.x, v.pos.z);
        v.pos.y += relief.height(v.pos.x, v.pos.z);
        v.nor = Vec3::new(v.nor.x - ex * v.nor.y, v.nor.y, v.nor.z - ez * v.nor.y).normalize_or(Vec3::Y);
        let t = v.tan.truncate();
        v.tan = Vec3::new(t.x, t.y + ex * t.x + ez * t.z, t.z).normalize_or(Vec3::X).extend(v.tan.w);
    }
    write(&points, index, kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hills() -> Relief {
        let h = |i: usize, j: usize| ((i * 7 + j * 3) as f32 * 0.7).sin() * 0.3 + j as f32 * 0.1;
        Relief { at: [-6.0, -4.0], cell: 2.0, heights: (0..12).map(|i| (0..14).map(|j| h(i, j)).collect()).collect() }
    }

    fn triangles(mesh: &Mesh) -> Vec<[Vec3; 3]> {
        let pos = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let idx: Vec<usize> = mesh.indices().unwrap().iter().collect();
        idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|i| Vec3::from(pos[i]))).collect()
    }

    /// Un suelo tendido queda pegado al relieve también en medio de cada triángulo, cubre lo
    /// mismo que antes y sigue mirando hacia arriba.
    #[test]
    fn a_draped_floor_touches_the_ground_everywhere() {
        let relief = hills();
        let floor = Plane3d::default().mesh().size(15.3, 9.7).build().with_generated_tangents().unwrap();
        let tf = Transform::from_xyz(4.1, 0.05, 5.2).with_rotation(Quat::from_rotation_y(0.4));
        let out = drape(&floor, tf, &relief, &[]);
        let mut area = 0.0;
        for [a, b, c] in triangles(&out) {
            for p in [a, b, c, (a + b) / 2.0, (a + b + c) / 3.0] {
                assert!((p.y - 0.05 - relief.height(p.x, p.z)).abs() < 1e-3, "{p}: suelo a {}", relief.height(p.x, p.z));
            }
            let up = (b - a).cross(c - a).y / 2.0;
            assert!(up > -1e-5, "boca abajo");
            area += up;
        }
        assert!((area - 15.3 * 9.7).abs() < 0.02, "cubre {area}");
        for id in [Mesh::ATTRIBUTE_NORMAL, Mesh::ATTRIBUTE_UV_0, Mesh::ATTRIBUTE_TANGENT] {
            assert_eq!(out.attribute(id).unwrap().len(), out.count_vertices());
        }
    }

    /// Los colores de un modelo se leen igual a 16 bits que en coma flotante.
    #[test]
    fn colours_are_read_in_any_format() {
        let plane = || Plane3d::default().mesh().size(2.0, 2.0).build();
        let soft = plane().with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0, 0.0, 0.2, 1.0]; 4]);
        let mut tight = soft.clone();
        tight.quantize_float32_attribute(Mesh::ATTRIBUTE_COLOR, bevy::mesh::AttributeQuantization::Unorm16).unwrap();
        assert!(matches!(tight.attribute(Mesh::ATTRIBUTE_COLOR), Some(VertexAttributeValues::Unorm16x4(_))));
        for m in [&soft, &tight] {
            assert_eq!(vertex_colors(m).unwrap()[3], [1.0, 0.0, 0.2, 1.0]);
        }
        assert!(vertex_colors(&plane()).is_none());
    }

    /// La pintura de una calle que pasa por un puente sube con él, y fuera se queda como estaba.
    #[test]
    fn paint_climbs_the_bridge() {
        use city_proto::{bridge::Bridge, city::Finish};
        let axis = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 2.0], [20.0, 0.0, 2.0]];
        let plan = Bridge { name: "x".into(), axis, half_width: 3.0, walkway: 0.0, open: None, thickness: 0.8, piers: vec![], parapet: 1.0, finish: Finish::Stone, railing: None, hidden: false };
        let spans = [Span::new(plan)];
        let bar = Plane3d::default().mesh().size(40.0, 1.0).build().with_generated_tangents().unwrap();
        let up = triangles(&onto(&bar, &spans).unwrap());
        let area: f32 = up.iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).y / 2.0).sum();
        assert!((area - 20.0).abs() < 1e-2, "{area}");
        assert!(up.iter().flatten().all(|p| (p.y - (p.x * 0.2).min(2.0)).abs() < 1e-3));
        let quads: Vec<_> = spans[0].sections().map(|i| spans[0].quad(i, 0.0)).collect();
        let rest: f32 = triangles(&cut(&bar, &quads)).iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).y / 2.0).sum();
        assert!((rest - 20.0).abs() < 1e-2);
        assert!(onto(&bar.translated_by(Vec3::Z * 9.0), &spans).is_none());
    }

    /// Lo tendido no tapa las rampas, y del mar no queda nada dentro del hueco.
    #[test]
    fn holes_stay_open() {
        let relief = hills();
        let hole = [[1.0, 1.0], [6.0, 3.0], [5.0, 6.0], [0.5, 4.0]];
        let size: f32 = (0..4).map(|k| hole[k][0] * hole[(k + 1) % 4][1] - hole[(k + 1) % 4][0] * hole[k][1]).sum::<f32>() / 2.0;
        let floor = Plane3d::default().mesh().size(15.3, 9.7).build().with_generated_tangents().unwrap();
        for out in [drape(&floor, Transform::from_xyz(4.1, 0.0, 3.2), &relief, &[hole]), cut(&floor.clone().translated_by(Vec3::new(4.1, 0.0, 3.2)), &[hole])] {
            let area: f32 = triangles(&out).iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).y / 2.0).sum();
            assert!((area - (15.3 * 9.7 - size)).abs() < 0.02, "quedan {area} m² y el hueco mide {size}");
            assert!(out.attribute(Mesh::ATTRIBUTE_UV_0).is_some() && out.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
        }
    }

    /// Las caras de pie (el canto de un bordillo) conservan su alto.
    #[test]
    fn an_upright_face_keeps_its_height() {
        let relief = hills();
        let wall = Rectangle::new(9.0, 0.12).mesh().build();
        let out = drape(&wall, Transform::from_xyz(3.0, 0.06, 2.0), &relief, &[]);
        let lift: Vec<f32> = triangles(&out).iter().flatten().map(|p| p.y - relief.height(p.x, p.z)).collect();
        assert!(lift.iter().all(|y| y.abs() < 1e-3 || (y - 0.12).abs() < 1e-3 || (0.0..0.12).contains(y)));
        assert!(lift.iter().any(|y| y.abs() < 1e-3) && lift.iter().any(|y| (y - 0.12).abs() < 1e-3));
    }
}
