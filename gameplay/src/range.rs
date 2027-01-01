//! A quién y a qué se dispara: una galería con blancos a distancias conocidas y unas cuantas personas.

use crate::Reset;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_render::breakable::Vida;
use gameplay::blast::Wreck;
use gameplay::driving::KnockedDown;
use gameplay::figures::{cast, civilian_identity, police_identity, FiguresMoved, FiguresPlaced, FiguresSet, RocketboxAvatar};
use gameplay::persons::RocketboxPed;
use gameplay::player::MainCamera;
use gameplay::weapon::BulletHit;

/// Desde dónde se tira y a cuántos metros está cada blanco.
const FIRING: Vec3 = Vec3::new(40.0, 0.0, 110.0);
const TARGETS_M: [f32; 4] = [10.0, 25.0, 50.0, 100.0];
/// Altura del centro de un blanco, y radio de cada aro (m).
const BULL_M: f32 = 1.45;
const RINGS_M: [f32; 3] = [0.10, 0.25, 0.45];

/// Blanco de tiro, con los metros a los que está.
#[derive(Component)]
pub struct Board(pub f32);

/// Persona de pruebas, con lo que hace.
#[derive(Component, Debug, Clone, Copy)]
pub struct Dummy {
    pub name: &'static str,
    home: Vec3,
    /// Metros que anda a cada lado de su sitio, y a qué velocidad (m/s).
    walk: Option<(f32, f32)>,
}

const PEOPLE: [(Dummy, Who); 7] = [
    (Dummy { name: "quieto", home: Vec3::new(61.0, 0.0, 112.0), walk: None }, Who::Neighbour(0)),
    (Dummy { name: "vecina", home: Vec3::new(63.0, 0.0, 112.0), walk: None }, Who::Neighbour(1)),
    (Dummy { name: "agente", home: Vec3::new(65.0, 0.0, 112.0), walk: None }, Who::Officer),
    (Dummy { name: "al fondo", home: Vec3::new(68.0, 0.0, 104.0), walk: None }, Who::Neighbour(2)),
    (Dummy { name: "paseando", home: Vec3::new(65.0, 0.0, 107.0), walk: Some((5.0, 1.2)) }, Who::Neighbour(3)),
    (Dummy { name: "corriendo", home: Vec3::new(40.0, 0.0, 78.0), walk: Some((9.0, 3.2)) }, Who::Neighbour(4)),
    (Dummy { name: "tras el muro", home: Vec3::new(65.0, 0.0, 76.8), walk: None }, Who::Neighbour(5)),
];

#[derive(Clone, Copy)]
enum Who {
    Neighbour(usize),
    Officer,
}

/// Lo último que se ha acertado, para el panel.
#[derive(Resource, Debug, Default, Clone)]
pub struct LastHit(pub String);

pub struct RangePlugin;

impl Plugin for RangePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LastHit>()
            .add_systems(Startup, (boards, people))
            .add_systems(Update, (again, stroll.after(FiguresPlaced).before(FiguresMoved).in_set(FiguresSet)))
            // Al final, con el daño ya restado.
            .add_systems(PostUpdate, report);
    }
}

fn boards(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut plain = |r: f32, g: f32, b: f32| materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: 0.8, ..default() });
    let (wood, white, red) = (plain(0.55, 0.42, 0.28), plain(0.92, 0.92, 0.90), plain(0.80, 0.10, 0.08));
    let size = Vec3::new(1.1, 1.1, 0.06);
    let (board, post) = (meshes.add(Cuboid::from_size(size)), meshes.add(Cuboid::new(0.08, BULL_M, 0.08)));
    for (i, far) in TARGETS_M.into_iter().enumerate() {
        // Uno al lado del otro, para que el de cerca no tape a los demás.
        let at = Vec3::new(FIRING.x - 3.0 + 2.0 * i as f32, BULL_M, FIRING.z - far);
        commands
            .spawn((Name::new(format!("blanco a {far:.0} m")), Board(far), RigidBody::Static, Collider::cuboid(size.x, size.y, size.z), Mesh3d(board.clone()), MeshMaterial3d(wood.clone()), Transform::from_translation(at)))
            .with_children(|p| {
                p.spawn((Mesh3d(post.clone()), MeshMaterial3d(wood.clone()), Transform::from_xyz(0.0, -BULL_M / 2.0, -0.08)));
                for (k, r) in RINGS_M.into_iter().enumerate().rev() {
                    let mat = if k % 2 == 0 { red.clone() } else { white.clone() };
                    p.spawn((Mesh3d(meshes.add(Circle::new(r))), MeshMaterial3d(mat), Transform::from_xyz(0.0, 0.0, size.z / 2.0 + 0.002 * (4 - k) as f32)));
                }
            });
    }
}

fn people(mut commands: Commands) {
    for (i, (dummy, who)) in PEOPLE.into_iter().enumerate() {
        let identity = match who {
            Who::Neighbour(n) => civilian_identity(n),
            Who::Officer => police_identity(0, None),
        };
        commands.spawn((
            // Con el nombre de su modelo se reconoce a un agente.
            Name::new(format!("{} {}", dummy.name, cast().identities[identity].id)),
            dummy,
            RocketboxPed::standing(),
            RocketboxAvatar::new(identity, i as u64, 0.0, 0.0),
            Transform::from_translation(dummy.home),
            Visibility::default(),
        ));
    }
}

/// Otra vez todos en su sitio, sanos.
fn again(mut resets: MessageReader<Reset>, mut commands: Commands, old: Query<Entity, With<Dummy>>) {
    if resets.read().count() == 0 {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    people(commands);
}

/// Los que andan van y vienen; al resto, si se ha movido por un golpe, no se le toca.
fn stroll(time: Res<Time>, mut people: Query<(&Dummy, &mut Transform, &Vida), Without<KnockedDown>>) {
    let dt = time.delta_secs();
    for (dummy, mut t, vida) in &mut people {
        let Some((reach, speed)) = dummy.walk.filter(|_| vida.hp > 0.0) else { continue };
        // Mira a +Z: a un lado o a otro según hacia dónde iba.
        let mut way = if (t.rotation * Vec3::Z).x >= 0.0 { 1.0 } else { -1.0 };
        if (t.translation.x - dummy.home.x) * way > reach {
            way = -way;
        }
        t.rotation = Quat::from_rotation_y(way * std::f32::consts::FRAC_PI_2);
        t.translation.x += way * speed * dt;
        // Si lo han lanzado, vuelve poco a poco a su línea.
        t.translation.z += (dummy.home.z - t.translation.z).clamp(-speed * dt, speed * dt);
    }
}

fn report(
    mut hits: MessageReader<BulletHit>,
    mut last: ResMut<LastHit>,
    boards: Query<&Transform, With<Board>>,
    people: Query<(&Dummy, &Vida)>,
    names: Query<(&Name, Has<Wreck>)>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
) {
    for hit in hits.read() {
        let far = cam.single().map_or(0.0, |c| c.translation().distance(hit.pos));
        let what = match hit.target {
            Some(e) if boards.contains(e) => {
                let off = (hit.pos - boards.get(e).map_or(hit.pos, |t| t.translation)).with_z(0.0);
                format!("blanco: a {:.0} cm del centro ({})", off.length() * 100.0, ring(off.length()))
            }
            Some(e) if people.contains(e) => {
                let (dummy, vida) = people.get(e).unwrap();
                let part = if hit.zone > 1.0 { "cabeza" } else if hit.zone < 1.0 { "piernas" } else { "cuerpo" };
                format!("{}: {part}, le quedan {:.0} de {:.0}", dummy.name, vida.hp.max(0.0), vida.max)
            }
            Some(e) => names.get(e).map_or("algo".into(), |(n, wreck)| if wreck { format!("{n} (calcinado)") } else { n.to_string() }),
            None => "nada".into(),
        };
        last.0 = format!("{what}, a {far:.1} m");
    }
}

fn ring(off_m: f32) -> &'static str {
    match RINGS_M.iter().position(|r| off_m <= *r) {
        Some(0) => "diana",
        Some(1) => "blanco",
        Some(_) => "rojo de fuera",
        None => "madera",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_go_from_the_middle_out() {
        assert_eq!([0.0, 0.2, 0.4, 0.5].map(ring), ["diana", "blanco", "rojo de fuera", "madera"]);
    }

    /// Quien pasea va y viene sin alejarse, y un muerto no anda.
    #[test]
    fn walkers_go_back_and_forth() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(50)))
            .add_systems(Update, stroll);
        let dummy = PEOPLE.iter().find(|p| p.0.walk.is_some()).unwrap().0;
        let mut put = |hp: f32| app.world_mut().spawn((dummy, Transform::from_translation(dummy.home), Vida { hp, max: 100.0 })).id();
        let (alive, dead) = (put(100.0), put(0.0));
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for _ in 0..600 {
            app.update();
            let x = app.world().get::<Transform>(alive).unwrap().translation.x - dummy.home.x;
            (lo, hi) = (lo.min(x), hi.max(x));
        }
        let reach = dummy.walk.unwrap().0;
        assert!(hi > reach - 0.1 && lo < 0.1 - reach && hi.max(-lo) < reach + 0.2, "de {lo} a {hi}");
        assert_eq!(app.world().get::<Transform>(dead).unwrap().translation, dummy.home);
    }
}
