//! Abolladuras de verdad en los coches con modelo (autobús, taxi, tren y los de
//! `car_models`): la chapa se hunde donde pega el golpe, con arrugas alrededor.

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use city_render::car::Wheel;
use city_render::car_models::Dentable;
use city_render::meshy::MeshyLod;

/// Un golpe en la chapa.
#[derive(Debug, Clone, Copy)]
pub struct Dent {
    /// Punto en el mundo y hacia dónde hunde.
    pub at: Vec3,
    pub inward: Vec3,
    /// Fondo y radio (m).
    pub depth: f32,
    pub radius: f32,
    /// Cuánto se arruga la chapa, de 0 (cuenco liso) a 1.
    pub folds: f32,
}

/// Golpes pendientes.
#[derive(Component, Default)]
pub struct Dents(pub Vec<Dent>);

/// Malla propia de este vehículo: ya no se comparte y se puede deformar. Guarda
/// la de fábrica, para arreglarlo.
#[derive(Component)]
pub struct OwnMesh(pub Handle<Mesh>);

/// Radio de la abolladura de una explosión.
pub const BLAST_RADIUS_M: f32 = 1.9;

pub struct DentsPlugin;

impl Plugin for DentsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, dent);
    }
}

/// Onda en zigzag de -1 a 1: la chapa se dobla en arista, no como la goma.
fn crease(x: f32) -> f32 {
    x.sin().asin() * std::f32::consts::FRAC_2_PI
}

/// Cuánto se hunde el punto `p` (m) con el golpe `d` en `c`: cuenco con pliegues,
/// más finos cuanto más pequeño es el golpe.
fn sink(p: Vec3, c: Vec3, d: &Dent) -> f32 {
    let r = p.distance(c) / d.radius;
    if r >= 1.0 {
        return 0.0;
    }
    let bowl = (1.0 - r * r).powi(2);
    let q = p * (BLAST_RADIUS_M / d.radius);
    let folds = 1.0 - d.folds + d.folds * (crease(q.x * 7.1 + q.y * 3.3) + crease(q.z * 6.3 - q.y * 5.7 + q.x * 2.1)) * 0.5;
    d.depth * bowl * folds
}

/// Hunde los vértices y gira sus normales con la nueva superficie.
fn deform(mesh: &mut Mesh, c: Vec3, inward: Vec3, d: &Dent) {
    let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let old: Vec<Vec3> = pos.iter().map(|p| Vec3::from(*p)).collect();
    if let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        const H: f32 = 0.02;
        for (n, p) in normals.iter_mut().zip(&old) {
            if p.distance(c) < d.radius {
                let f = |axis: Vec3| (sink(*p + axis * H, c, d) - sink(*p - axis * H, c, d)) / (2.0 * H);
                let slope = Vec3::new(f(Vec3::X), f(Vec3::Y), f(Vec3::Z));
                let v = Vec3::from(*n);
                *n = (v - slope * inward.dot(v)).normalize_or(v).to_array();
            }
        }
    }
    if let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for (out, p) in pos.iter_mut().zip(&old) {
            *out = (*p + inward * sink(*p, c, d)).to_array();
        }
    }
}

/// Devuelve a un coche su chapa de fábrica.
pub fn unbend(commands: &mut Commands, car: Entity, children: &Query<&Children>, own: &Query<&OwnMesh>) {
    for part in children.iter_descendants(car) {
        if let Ok(OwnMesh(factory)) = own.get(part) {
            commands.entity(part).insert(Mesh3d(factory.clone())).remove::<OwnMesh>();
        }
    }
    commands.entity(car).remove::<Dents>();
}

fn dent(
    mut commands: Commands,
    mut cars: Query<(Entity, &mut Dents), Changed<Dents>>,
    children: Query<&Children>,
    models: Query<(), Or<(With<MeshyLod>, With<Dentable>)>>,
    parts: Query<(&Mesh3d, &GlobalTransform, Has<OwnMesh>), Without<Wheel>>,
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
                for d in &hits {
                    deform(m, to_local.transform_point3(d.at), to_local.transform_vector3(d.inward).normalize_or_zero(), d);
                }
            };
            if own {
                if let Some(mut m) = meshes.get_mut(&mesh.0) {
                    work(&mut m);
                }
            } else if let Some(mut m) = meshes.get(&mesh.0).cloned() {
                work(&mut m);
                commands.entity(part).insert((Mesh3d(meshes.add(m)), OwnMesh(mesh.0.clone())));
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
        let d = Dent { at: Vec3::ZERO, inward: Vec3::NEG_X, depth: 0.4, radius: BLAST_RADIUS_M, folds: 0.22 };
        deform(&mut m, Vec3::ZERO, Vec3::NEG_X, &d);
        let Some(VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let deepest = p.iter().map(|p| p[0]).fold(0.0, f32::min);
        assert!((-0.42..-0.2).contains(&deepest), "{deepest}");
        assert!(p.iter().all(|p| p[1].hypot(p[2]) < BLAST_RADIUS_M || p[0].abs() < 1e-5));
    }

    #[test]
    fn a_dented_car_does_not_dent_its_twins_and_keeps_the_factory_mesh() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().add_plugins(DentsPlugin);
        let factory = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::new(1.8, 1.0, 4.5));
        let part = (Dentable, Mesh3d(factory.clone()), GlobalTransform::default());
        let hit = Dent { at: Vec3::new(0.9, 0.5, -2.25), inward: Vec3::Z, depth: 0.3, radius: 1.0, folds: 0.0 };
        let body = app.world_mut().spawn(part).id();
        let wheel = app.world_mut().spawn((Dentable, Wheel::new(0.3), Mesh3d(factory.clone()), GlobalTransform::default())).id();
        app.world_mut().spawn(Dents(vec![hit])).add_children(&[body, wheel]);
        app.update();
        let world = app.world();
        let own = &world.get::<Mesh3d>(body).unwrap().0;
        assert_ne!(own, &factory);
        assert_eq!(world.get::<OwnMesh>(body).unwrap().0, factory);
        assert_eq!(world.get::<Mesh3d>(wheel).unwrap().0, factory);
        let nose = |h: &Handle<Mesh>| {
            let m = world.resource::<Assets<Mesh>>().get(h).unwrap();
            let p = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
            p.iter().filter(|p| p[0] > 0.0 && p[1] > 0.0).map(|p| p[2]).fold(9.0, f32::min)
        };
        assert!((nose(own) + 1.95).abs() < 0.01, "{}", nose(own));
        assert!((nose(&factory) + 2.25).abs() < 0.001);
    }
}
