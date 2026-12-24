//! Marcas que se amoldan a lo que hay debajo: se recorta la malla visible
//! alrededor del punto y se le pega encima el dibujo, así siguen curvas y
//! cantos en vez de quedar como una pegatina plana.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilityRange;
use bevy::ecs::system::SystemParam;
use bevy::math::Affine3A;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

/// Efecto pasajero o marca: las balas no dejan huella encima.
#[derive(Component, Default)]
pub struct NoMarks;

/// Lo primero que se ve en el camino de una bala.
#[derive(Debug, Clone, Copy)]
pub struct Contact {
    pub entity: Entity,
    pub point: Vec3,
    /// Hacia quien dispara.
    pub normal: Vec3,
    /// La cara tocada mira al revés que su orden de vértices.
    pub flipped: bool,
}

type Shape<'a> = (Entity, &'a Mesh3d, &'a GlobalTransform, &'a Aabb, &'a InheritedVisibility, Option<&'a VisibilityRange>, Option<&'a ChildOf>);
type Solid = (Without<NoMarks>, Without<SkinnedMesh>, Without<MeshMaterial3d<crate::destruction::PuffMaterial>>);

/// Mallas que se ven. Las de colisión son cajas: una marca puesta en ellas
/// flotaría delante del relieve o quedaría dentro.
#[derive(SystemParam)]
pub struct VisibleMeshes<'w, 's> {
    meshes: Res<'w, Assets<Mesh>>,
    shapes: Query<'w, 's, Shape<'static>, Solid>,
    batched: Query<'w, 's, &'static InheritedVisibility, With<crate::batch::InBatch>>,
    eye: Query<'w, 's, &'static GlobalTransform, With<Camera3d>>,
}

impl VisibleMeshes<'_, '_> {
    /// Primer contacto entre dos puntos, entre las mallas que acepta `wanted`.
    pub fn between(&self, from: Vec3, to: Vec3, wanted: impl Fn(Entity) -> bool) -> Option<Contact> {
        let (mid, reach) = ((from + to) / 2.0, from.distance(to) / 2.0);
        let eye = self.eye.iter().next().map(|t| t.translation());
        let mut near: Vec<(f32, Entity, &Handle<Mesh>, Affine3A)> = self
            .shapes
            .iter()
            .filter_map(|(e, mesh, at, aabb, seen, range, parent)| {
                let to_world = at.affine();
                let size = to_world.matrix3.x_axis.length().max(to_world.matrix3.y_axis.length()).max(to_world.matrix3.z_axis.length());
                let far = to_world.transform_point3a(aabb.center).distance(mid.into()) > reach + aabb.half_extents.length() * size;
                // Lo que se dibuja unido a su edificio está oculto por separado.
                let shown = || seen.get() || parent.and_then(|p| self.batched.get(p.0).ok()).is_some_and(|v| v.get());
                let other_lod = || range.zip(eye).is_some_and(|(r, eye)| r.is_culled(eye.distance(at.translation())));
                if far || !shown() || other_lod() {
                    return None;
                }
                let back = to_world.inverse();
                let entry = enters(aabb, back.transform_point3(from), back.transform_vector3(to - from))?;
                Some((entry, e, &mesh.0, to_world))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<(f32, Contact)> = None;
        for (entry, entity, mesh, to_world) in near {
            if best.as_ref().is_some_and(|b| b.0 < entry) {
                break;
            }
            let Some(mesh) = self.meshes.get(mesh).filter(|_| wanted(entity)) else { continue };
            let Some((t, normal, flipped)) = strike(mesh, &to_world, from, to - from) else { continue };
            if best.as_ref().is_none_or(|b| t < b.0) {
                best = Some((t, Contact { entity, point: from + (to - from) * t, normal, flipped }));
            }
        }
        best.map(|b| b.1)
    }

    /// Malla de la marca sobre lo tocado, en las coordenadas de esa pieza.
    pub fn wrap(&self, on: &Contact, patch: &Patch) -> Option<Mesh> {
        let (_, mesh, at, ..) = self.shapes.get(on.entity).ok()?;
        wrap(self.meshes.get(&mesh.0)?, &at.affine(), patch, on.flipped)
    }
}

/// Fracción del segmento a la que entra en la caja.
fn enters(b: &Aabb, from: Vec3, d: Vec3) -> Option<f32> {
    let (lo, hi) = (Vec3::from(b.min()) - 1e-3, Vec3::from(b.max()) + 1e-3);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for i in 0..3 {
        if d[i].abs() < 1e-9 {
            if from[i] < lo[i] || from[i] > hi[i] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[i] - from[i]) / d[i], (hi[i] - from[i]) / d[i]);
        (t0, t1) = (t0.max(a.min(b)), t1.min(a.max(b)));
    }
    (t0 <= t1).then_some(t0)
}

fn floats3(mesh: &Mesh, what: bevy::mesh::MeshVertexAttribute) -> Option<&[[f32; 3]]> {
    match mesh.try_attribute(what).ok()? {
        VertexAttributeValues::Float32x3(v) => Some(v),
        _ => None,
    }
}

/// Recorre los triángulos. Nada si la malla ya solo está en la gráfica.
fn triangles(mesh: &Mesh, mut each: impl FnMut([usize; 3])) -> Option<()> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    let count = floats3(mesh, Mesh::ATTRIBUTE_POSITION)?.len();
    match mesh.try_indices().ok() {
        Some(Indices::U16(i)) => i.chunks_exact(3).for_each(|t| each([t[0] as usize, t[1] as usize, t[2] as usize])),
        Some(Indices::U32(i)) => i.chunks_exact(3).for_each(|t| each([t[0] as usize, t[1] as usize, t[2] as usize])),
        None => (0..count / 3).for_each(|i| each([i * 3, i * 3 + 1, i * 3 + 2])),
    }
    Some(())
}

/// Triángulo más cercano que corta el segmento: a qué fracción, su normal
/// hacia el origen y si mira al revés.
fn strike(mesh: &Mesh, to_world: &Affine3A, from: Vec3, d: Vec3) -> Option<(f32, Vec3, bool)> {
    let pos = floats3(mesh, Mesh::ATTRIBUTE_POSITION)?;
    let back = to_world.inverse();
    let (o, dir) = (back.transform_point3(from), back.transform_vector3(d));
    let mut best: Option<(f32, [Vec3; 3])> = None;
    triangles(mesh, |t| {
        let [a, b, c] = t.map(|i| Vec3::from(pos[i]));
        let (ab, ac) = (b - a, c - a);
        let p = dir.cross(ac);
        let det = ab.dot(p);
        if det == 0.0 {
            return;
        }
        let s = o - a;
        let u = s.dot(p) / det;
        let q = s.cross(ab);
        let v = dir.dot(q) / det;
        let t = ac.dot(q) / det;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t) && best.is_none_or(|x| t < x.0) {
            best = Some((t, [a, b, c]));
        }
    })?;
    let (t, corners) = best?;
    let [a, b, c] = corners.map(|p| to_world.transform_point3(p));
    let n = (b - a).cross(c - a).try_normalize()?;
    let flipped = n.dot(d) > 0.0;
    Some((t, if flipped { -n } else { n }, flipped))
}

/// Cuadrado que ocupa la marca y su trozo de la lámina de dibujos.
#[derive(Debug, Clone, Copy)]
pub struct Patch {
    pub point: Vec3,
    pub normal: Vec3,
    /// Hacia arriba en el dibujo.
    pub up: Vec3,
    /// Mitad del lado (m).
    pub half: f32,
    pub tile: Rect,
}

/// Separación de la superficie (m): evita que parpadee con lo de debajo.
const LIFT_M: f32 = 0.003;

impl Patch {
    fn frame(&self) -> Affine3A {
        let z = self.normal;
        let x = self.up.cross(z).try_normalize().unwrap_or_else(|| z.any_orthonormal_vector());
        Affine3A::from_mat3_translation(Mat3::from_cols(x, z.cross(x), z), self.point)
    }

    /// Marca plana, en coordenadas del mundo.
    pub fn flat(&self) -> Option<Mesh> {
        wrap(&Rectangle::new(self.half * 2.0, self.half * 2.0).into(), &self.frame(), self, false)
    }
}

/// Recorta la malla con el cuadrado de la marca.
fn wrap(mesh: &Mesh, to_world: &Affine3A, patch: &Patch, flipped: bool) -> Option<Mesh> {
    let pos = floats3(mesh, Mesh::ATTRIBUTE_POSITION)?;
    let smooth = floats3(mesh, Mesh::ATTRIBUTE_NORMAL);
    let frame = patch.frame();
    let to_patch = frame.inverse() * *to_world;
    let turn = to_patch.matrix3.inverse().transpose();
    let from_patch = to_patch.inverse();
    let side = if flipped { -1.0 } else { 1.0 };
    let h = patch.half;
    let limits = Vec3::new(h, h, h * 0.7);
    let (mut p, mut n, mut uv, mut tan, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
    let hand = if to_world.matrix3.determinant() < 0.0 { -1.0 } else { 1.0 };
    let along = from_patch.transform_vector3(Vec3::X).normalize_or(Vec3::X);
    triangles(mesh, |t| {
        let at = t.map(|i| to_patch.transform_point3(Vec3::from(pos[i])));
        let (lo, hi) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
        if lo.cmpgt(limits).any() || hi.cmplt(-limits).any() {
            return;
        }
        // Lo que está de canto o mira a otro lado se queda sin marca.
        let Some(face) = ((at[1] - at[0]).cross(at[2] - at[0]) * side).try_normalize().filter(|f| f.z > 0.25) else { return };
        let mut poly: Vec<(Vec3, Vec3)> = (0..3)
            .map(|k| {
                let soft = smooth.map(|s| Vec3::from(turn * Vec3A::from(Vec3::from(s[t[k]]))).normalize_or(face));
                (at[k], soft.map_or(face, |s| if s.dot(face) < 0.0 { -s } else { s }))
            })
            .collect();
        for axis in 0..3 {
            for sign in [1.0, -1.0] {
                poly = clip(&poly, |v| limits[axis] - v[axis] * sign);
            }
        }
        if poly.len() < 3 {
            return;
        }
        let first = p.len() as u32;
        for (v, normal) in &poly {
            let q = Vec2::new(v.x / h * 0.5 + 0.5, 0.5 - v.y / h * 0.5);
            p.push(from_patch.transform_point3(*v + face * LIFT_M).to_array());
            n.push(Vec3::from(to_patch.matrix3.transpose() * Vec3A::from(*normal)).normalize_or(Vec3::Z).to_array());
            uv.push((patch.tile.min + q * patch.tile.size()).to_array());
            tan.push(along.extend(hand).to_array());
        }
        idx.extend((2..poly.len() as u32).flat_map(|k| [first, first + k - 1, first + k]));
    })?;
    if idx.is_empty() {
        return None;
    }
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tan)
            .with_inserted_indices(Indices::U32(idx)),
    )
}

/// Parte del polígono con `inside` positivo.
fn clip(poly: &[(Vec3, Vec3)], inside: impl Fn(Vec3) -> f32) -> Vec<(Vec3, Vec3)> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (i, a) in poly.iter().enumerate() {
        let b = &poly[(i + 1) % poly.len()];
        let (da, db) = (inside(a.0), inside(b.0));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push((a.0.lerp(b.0, t), a.1.lerp(b.1, t).normalize_or(a.1)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(point: Vec3, normal: Vec3, half: f32) -> Patch {
        Patch { point, normal, up: Vec3::Y, half, tile: Rect::new(0.25, 0.5, 0.5, 0.75) }
    }

    fn corners(m: &Mesh, to_world: &Affine3A) -> Vec<Vec3> {
        floats3(m, Mesh::ATTRIBUTE_POSITION).unwrap().iter().map(|p| to_world.transform_point3(Vec3::from(*p))).collect()
    }

    #[test]
    fn a_mark_on_a_turned_and_stretched_wall_keeps_its_size() {
        let wall: Mesh = Cuboid::new(1.0, 1.0, 1.0).into();
        let at = Affine3A::from_scale_rotation_translation(Vec3::new(4.0, 3.0, 0.2), Quat::from_rotation_y(0.7), Vec3::new(5.0, 1.0, 2.0));
        let out = at.transform_vector3(Vec3::Z).normalize();
        let aim = Vec3::new(5.0, 1.0, 2.0);
        let (t, n, flipped) = strike(&wall, &at, aim + out * 2.0, -out * 4.0).unwrap();
        assert!((t - 1.9 / 4.0).abs() < 1e-4 && n.distance(out) < 1e-4 && !flipped);
        let hit = aim + out * 0.1;
        let mark = wrap(&wall, &at, &patch(hit, n, 0.1), flipped).unwrap();
        for p in corners(&mark, &at) {
            assert!(((p - hit).dot(out) - LIFT_M).abs() < 1e-4, "separada {p}");
            assert!((p - hit).length() < 0.1 * 1.5);
        }
        let Some(VertexAttributeValues::Float32x2(uv)) = mark.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!() };
        let u: Vec<f32> = uv.iter().map(|x| x[0]).collect();
        let (lo, hi) = (u.iter().copied().fold(9.0, f32::min), u.iter().copied().fold(0.0, f32::max));
        assert!((lo - 0.25).abs() < 1e-4 && (hi - 0.5).abs() < 1e-4, "{lo} {hi}");
    }

    /// En un tronco la marca se curva con él.
    #[test]
    fn marks_follow_round_shapes() {
        let trunk: Mesh = Cylinder::new(0.15, 2.0).mesh().resolution(48).build();
        let at = Affine3A::IDENTITY;
        let mark = wrap(&trunk, &at, &patch(Vec3::X * 0.15, Vec3::X, 0.1), false).unwrap();
        let all = corners(&mark, &at);
        assert!(all.iter().all(|p| (p.xz().length() - 0.153).abs() < 0.002));
        assert!(all.iter().any(|p| p.x < 0.13));
    }

    /// Al borde de un muro se corta, y no pasa a la cara de atrás.
    #[test]
    fn marks_stop_at_the_edge_and_skip_the_far_side() {
        let wall: Mesh = Cuboid::new(1.0, 1.0, 0.05).into();
        let at = Affine3A::IDENTITY;
        let mark = wrap(&wall, &at, &patch(Vec3::new(0.45, 0.0, 0.025), Vec3::Z, 0.1), false).unwrap();
        let all = corners(&mark, &at);
        assert!(all.iter().all(|p| p.x <= 0.5 + 1e-4 && p.z > 0.0));
    }

    #[test]
    fn seen_from_behind_the_mark_goes_on_the_near_face() {
        let sheet: Mesh = Rectangle::new(1.0, 1.0).into();
        let at = Affine3A::IDENTITY;
        let (_, n, flipped) = strike(&sheet, &at, Vec3::NEG_Z, Vec3::Z * 2.0).unwrap();
        assert!(flipped && n.distance(Vec3::NEG_Z) < 1e-5);
        let mark = wrap(&sheet, &at, &patch(Vec3::ZERO, n, 0.1), flipped).unwrap();
        assert!(corners(&mark, &at).iter().all(|p| p.z < 0.0));
    }

    #[test]
    fn a_mesh_only_on_the_graphics_card_is_skipped() {
        let empty = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        assert!(strike(&empty, &Affine3A::IDENTITY, Vec3::ZERO, Vec3::Z).is_none());
        assert!(patch(Vec3::ONE, Vec3::Y, 0.1).flat().is_some());
    }
}
