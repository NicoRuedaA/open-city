//! Abolladuras de verdad en los modelos de una pieza (autobús, taxi, tren):
//! la chapa se hunde donde pega la explosión, con arrugas alrededor.

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use city_render::meshy::MeshyLod;

/// Golpes pendientes: (punto en el mundo, hacia dónde hunde, fondo en m).
#[derive(Component, Default)]
pub struct Dents(pub Vec<(Vec3, Vec3, f32)>);

/// Mallas propias de este vehículo: ya no se comparten y se pueden deformar.
#[derive(Component)]
struct OwnMesh;

const RADIUS_M: f32 = 1.9;

pub struct DentsPlugin;

impl Plugin for DentsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, dent);
    }
}

/// Cuánto se hunde el punto `p` (m) con el golpe en `c`: cuenco con pliegues.
fn sink(p: Vec3, c: Vec3, depth: f32) -> f32 {
    let r = p.distance(c) / RADIUS_M;
    if r >= 1.0 {
        return 0.0;
    }
    let bowl = (1.0 - r * r).powi(2);
    let folds = 0.78 + 0.22 * ((p.x * 7.1 + p.y * 3.3).sin() + (p.z * 6.3 - p.y * 5.7).sin()) * 0.5;
    depth * bowl * folds
}

/// Hunde los vértices y gira sus normales con la nueva superficie.
fn deform(mesh: &mut Mesh, c: Vec3, inward: Vec3, depth: f32) {
    let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let old: Vec<Vec3> = pos.iter().map(|p| Vec3::from(*p)).collect();
    if let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        const H: f32 = 0.02;
        for (n, p) in normals.iter_mut().zip(&old) {
            if p.distance(c) < RADIUS_M {
                let f = |d: Vec3| (sink(*p + d * H, c, depth) - sink(*p - d * H, c, depth)) / (2.0 * H);
                let slope = Vec3::new(f(Vec3::X), f(Vec3::Y), f(Vec3::Z));
                let v = Vec3::from(*n);
                *n = (v - slope * inward.dot(v)).normalize_or(v).to_array();
            }
        }
    }
    if let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for (out, p) in pos.iter_mut().zip(&old) {
            *out = (*p + inward * sink(*p, c, depth)).to_array();
        }
    }
}

fn dent(
    mut commands: Commands,
    mut cars: Query<(Entity, &mut Dents), Changed<Dents>>,
    children: Query<&Children>,
    models: Query<(), With<MeshyLod>>,
    parts: Query<(&Mesh3d, &GlobalTransform, Has<OwnMesh>)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (e, mut dents) in &mut cars {
        let hits = std::mem::take(&mut dents.bypass_change_detection().0);
        if hits.is_empty() || !children.iter_descendants(e).any(|c| models.contains(c)) {
            continue;
        }
        for part in children.iter_descendants(e) {
            let Ok((mesh, at, own)) = parts.get(part) else { continue };
            let to_local = at.affine().inverse();
            let work = |m: &mut Mesh| {
                for (p, dir, depth) in &hits {
                    deform(m, to_local.transform_point3(*p), to_local.transform_vector3(*dir).normalize_or_zero(), *depth);
                }
            };
            if own {
                if let Some(mut m) = meshes.get_mut(&mesh.0) {
                    work(&mut m);
                }
            } else if let Some(mut m) = meshes.get(&mesh.0).cloned() {
                work(&mut m);
                commands.entity(part).insert((Mesh3d(meshes.add(m)), OwnMesh));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dent_sinks_near_the_hit_only() {
        let mut m: Mesh = Plane3d::new(Vec3::X, Vec2::splat(6.0)).mesh().subdivisions(40).build();
        deform(&mut m, Vec3::ZERO, Vec3::NEG_X, 0.4);
        let Some(VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let deepest = p.iter().map(|p| p[0]).fold(0.0, f32::min);
        assert!((-0.42..-0.2).contains(&deepest), "{deepest}");
        assert!(p.iter().all(|p| p[1].hypot(p[2]) < RADIUS_M || p[0].abs() < 1e-5));
    }
}
