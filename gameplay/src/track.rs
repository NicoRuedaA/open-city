//! El escenario: un cuadrado de un kilómetro con líneas. Es una copia del de car-editor (`coches/src/track.rs`),
//! que cada uno cambia por su cuenta, y al sureste del centro tiene además lo que hace falta para probar a quien va
//! a pie: escaleras, bloques para saltar, muros para cubrirse y cosas que romper. La gente y los blancos los pone
//! `range.rs`. El norte es −Z.

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use city_render::breakable::{Breakable, PropBox, PropKind};
use city_render::destruction::{Leaf, Scorch};
use city_stream::Debris;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Medio lado del cuadrado (m).
pub const HALF_M: f32 = 500.0;
/// Donde se mide la aceleración y la frenada: de sur a norte por el eje.
pub const STRAIGHT_START: Vec3 = Vec3::new(0.0, 0.0, 480.0);
/// Centro de la zona de círculos, libre 70 m a la redonda.
pub const CIRCLE: Vec3 = Vec3::new(170.0, 0.0, 150.0);

/// Sitios a los que se puede ir: nombre, dónde y hacia dónde mira (grados desde el norte, a la derecha).
#[derive(Debug)]
pub struct Spot {
    pub key: &'static str,
    pub label: &'static str,
    pub at: Vec3,
    pub heading: f32,
    /// Rótulo en el suelo.
    pub sign: Vec3,
}

pub const SPOTS: &[Spot] = &[
    Spot { key: "tiro", label: "Tiro: 10, 25, 50 y 100 m", at: Vec3::new(40.0, 0.0, 110.0), heading: 0.0, sign: Vec3::new(40.0, 0.0, 107.0) },
    Spot { key: "gente", label: "Gente", at: Vec3::new(65.0, 0.0, 122.0), heading: 0.0, sign: Vec3::new(65.0, 0.0, 119.0) },
    Spot { key: "escaleras", label: "Escaleras", at: Vec3::new(90.0, 0.0, 122.0), heading: 0.0, sign: Vec3::new(90.0, 0.0, 119.0) },
    Spot { key: "saltos", label: "Saltos", at: Vec3::new(20.0, 0.0, 132.0), heading: 0.0, sign: Vec3::new(20.0, 0.0, 129.0) },
    Spot { key: "cobertura", label: "Muros para cubrirse", at: Vec3::new(65.0, 0.0, 92.0), heading: 0.0, sign: Vec3::new(65.0, 0.0, 89.0) },
    Spot { key: "cosas", label: "Cosas que se rompen", at: Vec3::new(90.0, 0.0, 92.0), heading: 0.0, sign: Vec3::new(90.0, 0.0, 89.0) },
    Spot { key: "centro", label: "Centro", at: Vec3::ZERO, heading: 0.0, sign: Vec3::ZERO },
    Spot { key: "recta", label: "Recta de 960 m", at: STRAIGHT_START, heading: 0.0, sign: Vec3::new(0.0, 0.0, 470.0) },
    Spot { key: "eslalon", label: "Eslalon", at: Vec3::new(40.0, 0.0, 10.0), heading: 0.0, sign: Vec3::new(40.0, 1.5, -20.0) },
    Spot { key: "rampas", label: "Rampas", at: Vec3::new(-40.0, 0.0, 10.0), heading: 0.0, sign: Vec3::new(-40.0, 3.0, -56.0) },
    Spot { key: "badenes", label: "Badenes", at: Vec3::new(-70.0, 0.0, 10.0), heading: 0.0, sign: Vec3::new(-70.0, 1.0, -30.0) },
    Spot { key: "ondas", label: "Suelo irregular", at: Vec3::new(-95.0, 0.0, 10.0), heading: 0.0, sign: Vec3::new(-95.0, 1.0, -30.0) },
    Spot { key: "cuesta", label: "Cuestas", at: Vec3::new(-130.0, 0.0, 10.0), heading: 0.0, sign: Vec3::new(-137.0, 7.0, -65.0) },
    Spot { key: "esquinas", label: "Esquinas de calle", at: Vec3::new(75.0, 0.0, 20.0), heading: 0.0, sign: Vec3::new(75.0, 1.5, -20.0) },
    Spot { key: "circulo", label: "Círculos", at: Vec3::new(CIRCLE.x + 30.0, 0.0, CIRCLE.z), heading: 0.0, sign: Vec3::new(CIRCLE.x, 0.0, CIRCLE.z) },
    Spot { key: "muro", label: "Muro y cajas", at: Vec3::new(-70.0, 0.0, 170.0), heading: 0.0, sign: Vec3::new(-70.0, 3.5, 90.0) },
];

pub fn spot(key: &str) -> Option<&'static Spot> {
    SPOTS.iter().find(|s| s.key == key)
}

/// Giro de quien mira a `heading` grados del norte.
pub fn facing(heading: f32) -> Quat {
    Quat::from_rotation_y(-heading.to_radians())
}

/// Suelo físico: una caja gruesa, para que nada la atraviese.
pub fn ground() -> impl Bundle {
    (Name::new("suelo"), RigidBody::Static, Collider::cuboid(4000.0, 60.0, 4000.0), Transform::from_xyz(0.0, -30.0, 0.0))
}

type GroundMaterial = ExtendedMaterial<StandardMaterial, Lines>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Lines {
    #[uniform(100)]
    ground: Vec4,
}

impl MaterialExtension for Lines {
    fn fragment_shader() -> ShaderRef {
        "embedded://gameplay_lab/ground.wesl".into()
    }
}

/// Lo que se mueve al golpearlo, con su sitio para volver a colocarlo.
#[derive(Component)]
pub struct Loose(pub Transform);

pub struct TrackPlugin;

impl Plugin for TrackPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "ground.wesl");
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default()).add_systems(Startup, build).add_systems(Update, put_back);
    }
}

/// Bloque de `width` metros con este perfil (z, y), que tiene que ser convexo y girar en un solo sentido.
fn prism(profile: &[Vec2], width: f32) -> (Mesh, Collider) {
    let center = profile.iter().sum::<Vec2>() / profile.len() as f32;
    let at = |x: f32, p: Vec2| Vec3::new(x * width / 2.0, p.y, p.x);
    let (mut pos, mut nor, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 3]>::new(), Vec::<u32>::new());
    let mut face = |corners: &[Vec3], out: Vec3| {
        let first = pos.len() as u32;
        let up = (corners[1] - corners[0]).cross(corners[2] - corners[0]).dot(out) > 0.0;
        pos.extend(corners.iter().map(|c| c.to_array()));
        nor.extend(corners.iter().map(|_| out.normalize().to_array()));
        for k in 1..corners.len() as u32 - 1 {
            idx.extend(if up { [first, first + k, first + k + 1] } else { [first, first + k + 1, first + k] });
        }
    };
    for (i, a) in profile.iter().enumerate() {
        let b = profile[(i + 1) % profile.len()];
        let side = (b - *a).perp();
        let side = if side.dot((*a + b) / 2.0 - center) < 0.0 { -side } else { side };
        face(&[at(-1.0, *a), at(1.0, *a), at(1.0, b), at(-1.0, b)], Vec3::new(0.0, side.y, side.x));
    }
    for x in [-1.0, 1.0] {
        let side: Vec<Vec3> = profile.iter().map(|p| at(x, *p)).collect();
        face(&side, Vec3::X * x);
    }
    let points: Vec<Vec3> = profile.iter().flat_map(|p| [at(-1.0, *p), at(1.0, *p)]).collect();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_indices(Indices::U32(idx));
    (mesh, Collider::convex_hull(&points).expect("perfil convexo"))
}

/// Badén: `long` metros de largo y `high` de alto, redondeado.
fn bump(long: f32, high: f32) -> Vec<Vec2> {
    (0..=8).map(|i| i as f32 / 8.0).map(|t| Vec2::new((t - 0.5) * long, high * (t * std::f32::consts::PI).sin())).collect()
}

struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
}

impl Builder<'_, '_, '_> {
    fn fixed(&mut self, name: &'static str, (mesh, col): (Mesh, Collider), mat: &Handle<StandardMaterial>, at: Transform) {
        self.commands.spawn((Name::new(name), Mesh3d(self.meshes.add(mesh)), MeshMaterial3d(mat.clone()), RigidBody::Static, col, at));
    }

    fn slab(&mut self, name: &'static str, size: Vec3, mat: &Handle<StandardMaterial>, at: Vec3) {
        self.fixed(name, (Cuboid::from_size(size).into(), Collider::cuboid(size.x, size.y, size.z)), mat, Transform::from_translation(at));
    }

    /// Pintura en el suelo.
    fn painted(&mut self, mesh: impl Into<Mesh>, mat: &Handle<StandardMaterial>, at: Vec3) {
        let flat = Transform::from_translation(at.with_y(0.012)).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
        self.commands.spawn((Mesh3d(self.meshes.add(mesh.into())), MeshMaterial3d(mat.clone()), flat, bevy::light::NotShadowCaster));
    }
}

fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut grounds: ResMut<Assets<GroundMaterial>>) {
    let mut plain = |r: f32, g: f32, b: f32| materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: 0.85, ..default() });
    let (concrete, orange, white, yellow, blue, wood) = (plain(0.62, 0.63, 0.65), plain(0.95, 0.35, 0.05), plain(0.9, 0.9, 0.9), plain(0.93, 0.70, 0.10), plain(0.16, 0.36, 0.62), plain(0.62, 0.44, 0.26));
    let floor = grounds.add(GroundMaterial {
        base: StandardMaterial { base_color: Color::srgb(0.30, 0.31, 0.33), perceptual_roughness: 0.92, reflectance: 0.3, ..default() },
        extension: Lines { ground: Vec4::new(HALF_M, 0.0, 0.0, 0.0) },
    });
    // Sigue más allá del cuadrado, sin líneas, para que el horizonte no sea un corte.
    commands.spawn((ground(), Visibility::default())).with_children(|p| {
        p.spawn((Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(4000.0)))), MeshMaterial3d(floor), Transform::from_xyz(0.0, 30.0, 0.0), bevy::light::NotShadowCaster));
    });
    let mut b = Builder { commands: &mut commands, meshes: &mut meshes };

    // Bordes.
    for (x, z) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0f32)] {
        let long = 2.0 * HALF_M + 1.0;
        let size = if x != 0.0 { Vec3::new(1.0, 1.2, long) } else { Vec3::new(long, 1.2, 1.0) };
        b.slab("borde", size, &orange, Vec3::new(x * HALF_M, 0.6, z * HALF_M));
    }

    // Recta: salida, y rayas cada 50 m.
    b.painted(Rectangle::new(8.0, 0.5), &white, STRAIGHT_START - Vec3::Z * 3.0);
    for i in 1..=18 {
        let z = STRAIGHT_START.z - 3.0 - 50.0 * i as f32;
        for x in [-5.0, 5.0] {
            b.painted(Rectangle::new(if i % 2 == 0 { 3.0 } else { 1.5 }, 0.25), &white, Vec3::new(x, 0.0, z));
        }
    }

    // Eslalon: conos cada 18 m, que se pueden tirar.
    let cone = b.meshes.add(Cone { radius: 0.17, height: 0.62 });
    let base = b.meshes.add(Cuboid::new(0.42, 0.04, 0.42));
    let put_cone = |b: &mut Builder, x: f32, z: f32| {
        let at = Transform::from_xyz(x, 0.02, z);
        b.commands
            .spawn((Name::new("cono"), Loose(at), at, Visibility::default(), RigidBody::Dynamic, Collider::compound(vec![(Vec3::Y * 0.30, Quat::IDENTITY, Collider::cylinder(0.11, 0.6)), (Vec3::ZERO, Quat::IDENTITY, Collider::cuboid(0.42, 0.04, 0.42))]), Mass(3.0)))
            .with_children(|p| {
                p.spawn((Mesh3d(cone.clone()), MeshMaterial3d(orange.clone()), Transform::from_xyz(0.0, 0.33, 0.0)));
                p.spawn((Mesh3d(base.clone()), MeshMaterial3d(orange.clone())));
            });
    };
    for i in 0..10 {
        put_cone(&mut b, 40.0, -18.0 * (i + 1) as f32);
    }

    // Rampas: una suave y otra para saltar, y un bloque con salida al otro lado.
    let wedge = |long: f32, angle: f32| vec![Vec2::new(long / 2.0, 0.0), Vec2::new(-long / 2.0, long * angle.to_radians().tan()), Vec2::new(-long / 2.0, 0.0)];
    b.fixed("rampa de 8°", prism(&wedge(14.0, 8.0), 6.0), &yellow, Transform::from_xyz(-40.0, 0.0, -50.0));
    b.fixed("rampa de 18°", prism(&wedge(10.0, 18.0), 6.0), &yellow, Transform::from_xyz(-40.0, 0.0, -170.0));

    // Badenes de calle: de menos a más altos.
    for (i, high) in [0.05, 0.07, 0.10, 0.12, 0.15].into_iter().enumerate() {
        b.fixed("badén", prism(&bump(0.9 + high * 8.0, high), 7.0), &yellow, Transform::from_xyz(-70.0, 0.0, -20.0 - 18.0 * i as f32));
    }
    // Suelo irregular: medios badenes a un lado y a otro, para retorcer la suspensión.
    for i in 0..16 {
        let x = -95.0 + if i % 2 == 0 { -1.1 } else { 1.1 };
        b.fixed("bache", prism(&bump(1.5, 0.11), 2.0), &yellow, Transform::from_xyz(x, 0.0, -20.0 - 4.5 * i as f32));
    }

    // Cuestas de 15 % y 30 %, para arrancar y frenar en pendiente, con llano arriba.
    for (x, slope) in [(-130.0, 0.15f32), (-144.0, 0.30)] {
        let (high, flat) = (6.0, 12.0);
        let run = high / slope;
        let hill = [Vec2::new(run + flat / 2.0, 0.0), Vec2::new(flat / 2.0, high), Vec2::new(-flat / 2.0, high), Vec2::new(-run - flat / 2.0, 0.0)];
        b.fixed("cuesta", prism(&hill, 8.0), &concrete, Transform::from_xyz(x, 0.0, -65.0));
    }

    // Una calle de 10 m con dos esquinas, con bordillo y pared: lo que se encuentra en la ciudad.
    for (at, size) in [
        (Vec3::new(65.0, 0.0, -10.0), Vec3::new(10.0, 0.0, 90.0)),
        (Vec3::new(105.0, 0.0, -7.5), Vec3::new(50.0, 0.0, 75.0)),
        (Vec3::new(105.0, 0.0, -60.0), Vec3::new(90.0, 0.0, 10.0)),
        (Vec3::new(145.0, 0.0, -12.5), Vec3::new(10.0, 0.0, 85.0)),
    ] {
        b.slab("bordillo", size + Vec3::Y * 0.14, &concrete, at + Vec3::Y * 0.07);
        let wall = Vec3::new(size.x - 4.0, 2.2, size.z - 4.0);
        b.slab("pared", wall, &blue, at + Vec3::Y * 1.1);
    }

    // Círculos de 15, 30 y 50 m de radio.
    for r in [15.0, 30.0, 50.0] {
        b.painted(Annulus::new(r - 0.12, r + 0.12).mesh().resolution(160), &white, CIRCLE);
    }
    for i in 0..8 {
        let a = TAU * i as f32 / 8.0;
        put_cone(&mut b, CIRCLE.x + 27.0 * a.cos(), CIRCLE.z + 27.0 * a.sin());
    }

    on_foot(&mut b, &concrete, &yellow, &blue);
    breakables(&mut b, &mut plain);

    // Muro y cajas.
    b.slab("muro", Vec3::new(16.0, 3.0, 1.0), &concrete, Vec3::new(-70.0, 1.5, 90.0));
    let (side, mesh) = (0.9, b.meshes.add(Cuboid::from_length(0.9)));
    for row in 0..4 {
        for col in 0..(5 - row) {
            let at = Transform::from_xyz(-45.0 + (col as f32 - (4 - row) as f32 / 2.0) * (side + 0.05), side / 2.0 + row as f32 * side, 95.0);
            b.commands.spawn((Name::new("caja"), Loose(at), at, Mesh3d(mesh.clone()), MeshMaterial3d(wood.clone()), RigidBody::Dynamic, Collider::cuboid(side, side, side), Mass(35.0)));
        }
    }
}

/// Escaleras, bloques y muros: lo que se sube, se salta o cubre.
fn on_foot(b: &mut Builder, concrete: &Handle<StandardMaterial>, yellow: &Handle<StandardMaterial>, blue: &Handle<StandardMaterial>) {
    // Dos escaleras: la de una casa y la empinada. Arriba, un llano; por el otro lado se baja por una cuesta.
    for (x, rise, run) in [(86.0, 0.17, 0.30), (94.0, 0.25, 0.25)] {
        let steps = 12;
        let (high, foot) = (rise * steps as f32, 112.0);
        for i in 0..steps {
            let up = rise * (i + 1) as f32;
            b.slab("peldaño", Vec3::new(3.0, up, run), concrete, Vec3::new(x, up / 2.0, foot - run * (i as f32 + 0.5)));
        }
        let top = foot - run * steps as f32;
        b.slab("rellano", Vec3::new(3.0, high, 4.0), concrete, Vec3::new(x, high / 2.0, top - 2.0));
        let long = 7.0;
        let down = [Vec2::new(long / 2.0, 0.0), Vec2::new(long / 2.0, high), Vec2::new(-long / 2.0, 0.0)];
        b.fixed("bajada", prism(&down, 3.0), yellow, Transform::from_xyz(x, 0.0, top - 4.0 - long / 2.0));
    }
    // Bloques de 0,3 a 3 m: hasta cuál se llega saltando y desde cuál duele caer.
    for (i, high) in [0.3, 0.6, 0.9, 1.2, 1.5, 2.0, 3.0, 6.0].into_iter().enumerate() {
        b.slab("bloque", Vec3::new(2.4, high, 2.4), if i % 2 == 0 { yellow } else { blue }, Vec3::new(10.0 + 3.0 * i as f32, high / 2.0, 122.0));
    }
    // Para subir al de 6 m.
    let climb = [Vec2::new(8.0, 0.0), Vec2::new(-8.0, 6.0), Vec2::new(-8.0, 0.0)];
    b.fixed("subida", prism(&climb, 2.4), concrete, Transform::from_xyz(31.0, 0.0, 131.2));
    // Muros de medio cuerpo y enteros, y un pasillo con techo bajo: solo se pasa agachado o ni así.
    for (x, high) in [(58.0, 1.1), (65.0, 1.1), (72.0, 2.4)] {
        b.slab("muro", Vec3::new(3.0, high, 0.4), concrete, Vec3::new(x, high / 2.0, 78.0));
    }
}

/// Una fila de cosas de la calle, de las que se rompen o se tumban.
fn breakables(b: &mut Builder, plain: &mut impl FnMut(f32, f32, f32) -> Handle<StandardMaterial>) {
    for (i, (kind, size)) in THINGS.into_iter().enumerate() {
        let [r, g, bl] = kind.color();
        let mat = plain(r, g, bl);
        let at = Transform::from_xyz(82.0 + 2.6 * i as f32, 0.0, 80.0);
        b.commands.spawn(Thing).insert(thing(b.meshes, mat, kind, size, at));
    }
}

const THINGS: [(PropKind, Vec3); 8] = [
    (PropKind::Bench, Vec3::new(1.8, 0.8, 0.6)),
    (PropKind::Bin, Vec3::new(0.5, 1.0, 0.5)),
    (PropKind::Bollard, Vec3::new(0.2, 0.9, 0.2)),
    (PropKind::Planter, Vec3::new(1.0, 0.8, 1.0)),
    (PropKind::Chair, Vec3::new(0.5, 0.9, 0.5)),
    (PropKind::Furniture, Vec3::new(1.4, 0.8, 0.8)),
    (PropKind::Stone, Vec3::new(1.0, 1.0, 1.0)),
    (PropKind::Glass, Vec3::new(1.8, 2.2, 0.06)),
];

/// Cosa que se rompe.
#[derive(Component)]
pub struct Thing;

fn thing(meshes: &mut Assets<Mesh>, mat: Handle<StandardMaterial>, kind: PropKind, size: Vec3, at: Transform) -> impl Bundle {
    let solid = PropBox { center: Vec3::Y * size.y / 2.0, size, rot: Quat::IDENTITY };
    let mesh = Mesh::from(Cuboid::from_size(size)).translated_by(solid.center);
    (Name::new("cosa"), Breakable::new(kind, size.y, vec![solid]), Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), at)
}

/// Vuelve a poner lo que se ha movido o roto.
pub fn put_back(
    mut resets: MessageReader<crate::Reset>,
    mut commands: Commands,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut loose: Query<(&Loose, &mut Transform, &mut LinearVelocity, &mut AngularVelocity)>,
    // Lo entero y los trozos que ha soltado.
    things: Query<Entity, Or<(With<Thing>, With<Debris>, With<Scorch>, With<Leaf>)>>,
) {
    if resets.read().count() == 0 {
        return;
    }
    for (home, mut t, mut v, mut w) in &mut loose {
        (*t, v.0, w.0) = (home.0, Vec3::ZERO, Vec3::ZERO);
    }
    for e in &things {
        commands.entity(e).despawn();
    }
    let mut plain = |r: f32, g: f32, b: f32| materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: 0.85, ..default() });
    breakables(&mut Builder { commands: &mut commands, meshes: &mut meshes }, &mut plain);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_look_outwards() {
        for profile in [bump(1.2, 0.1), vec![Vec2::new(5.0, 0.0), Vec2::new(-5.0, 2.0), Vec2::new(-5.0, 0.0)]] {
            let (mesh, _) = prism(&profile, 4.0);
            let pos = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let nor = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap() {
                bevy::mesh::VertexAttributeValues::Float32x3(n) => n,
                _ => panic!(),
            };
            let idx: Vec<_> = mesh.indices().unwrap().iter().collect();
            let center = profile.iter().sum::<Vec2>() / profile.len() as f32;
            for t in idx.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(pos[t[k]]));
                let n = Vec3::from(nor[t[0]]);
                assert!((b - a).cross(c - a).dot(n) > 0.0, "cara del revés");
                assert!(n.dot((a + b + c) / 3.0 - Vec3::new(0.0, center.y, center.x)) > 0.0, "mira hacia dentro");
            }
        }
    }

    #[test]
    fn the_straight_and_the_circles_are_clear_and_spots_fit() {
        for s in SPOTS {
            assert!(spot(s.key).is_some_and(|found| std::ptr::eq(found, s)), "{} está repetido", s.key);
            assert!(s.at.abs().max_element() < HALF_M - 10.0, "{}", s.key);
            // Nada en el eje de la recta.
            assert!(s.at.x == 0.0 || s.at.x.abs() >= 20.0, "{}", s.key);
        }
        assert!((facing(90.0) * Vec3::NEG_Z - Vec3::X).length() < 1e-6, "90° es el este");
    }
}
