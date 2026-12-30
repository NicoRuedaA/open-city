//! Lo que se lee en pantalla: qué está pasando y las teclas. F1 lo esconde y F2 enseña las cajas de choque.

use crate::range::LastHit;
use crate::track::{Spot, SPOTS};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::{on_ground, CharacterController, PlayerCharacter};
use gameplay::driving::VehicleDamage;
use gameplay::health::PlayerHealth;
use gameplay::player::{Crouching, Driving, MainCamera};
use gameplay::weapon::{Aiming, Ammo, GripState};

const HELP: &str = "\
WASD andar   Mayús correr   Espacio saltar   C agacharse
Clic derecho o R apuntar   Clic izquierdo disparar o pegar   T recargar
1 lanzamisiles  2 rifle  3 pistola  4 francotirador  5 manos vacías   O y N, la mira
F subir y bajar del coche   V cámara libre
Av Pág / Re Pág, otro sitio   Retroceso, todo como al principio
F1 esconder esto   F2 cajas de choque   Esc soltar el ratón";

#[derive(Component)]
struct Readout;

pub struct PanelPlugin;

impl Plugin for PanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsDebugPlugin)
            .insert_gizmo_config(PhysicsGizmos::default(), GizmoConfig { enabled: false, ..default() })
            .add_systems(Startup, build)
            .add_systems(Update, (toggle, read_out, signs));
    }
}

fn build(mut commands: Commands) {
    let font = || TextFont { font_size: bevy::text::FontSize::Px(15.0), ..default() };
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(12.0), top: Val::Px(12.0), padding: UiRect::all(Val::Px(10.0)), row_gap: Val::Px(8.0), flex_direction: FlexDirection::Column, ..default() },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            Name::new("panel"),
            Panel,
        ))
        .with_children(|p| {
            p.spawn((Text::new(""), font(), Readout));
            p.spawn((Text::new(HELP), font(), TextColor(Color::srgb(0.75, 0.78, 0.82))));
        });
    for spot in SPOTS {
        commands.spawn((
            Name::new("rótulo"),
            Sign(spot),
            Node { position_type: PositionType::Absolute, padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), ..default() },
            BackgroundColor(Color::srgba(0.05, 0.10, 0.18, 0.75)),
            Text::new(spot.label),
            font(),
            Visibility::Hidden,
        ));
    }
}

/// Lo que se esconde con F1.
#[derive(Component)]
struct Panel;

/// Rótulo de un sitio del escenario, que flota encima de él.
#[derive(Component)]
struct Sign(&'static Spot);

/// Altura de los rótulos y desde dónde se leen (m).
const SIGN_UP_M: f32 = 3.2;
const SIGN_SEEN_M: f32 = 90.0;

fn signs(cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>, mut signs: Query<(&Sign, &mut Node, &mut Visibility, &ComputedNode)>, panel: Query<&Visibility, (With<Panel>, Without<Sign>)>) {
    let Ok((camera, eye)) = cam.single() else { return };
    let shown = panel.iter().all(|v| *v != Visibility::Hidden);
    for (sign, mut node, mut seen, size) in &mut signs {
        let at = sign.0.sign + Vec3::Y * SIGN_UP_M;
        let spot = Some(at).filter(|at| shown && at.distance(eye.translation()) < SIGN_SEEN_M).and_then(|at| camera.world_to_viewport(eye, at).ok());
        let wanted = if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *seen != wanted {
            *seen = wanted;
        }
        if let Some(p) = spot {
            (node.left, node.top) = (Val::Px(p.x - size.size().x * size.inverse_scale_factor() / 2.0), Val::Px(p.y));
        }
    }
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, mut panel: Query<&mut Visibility, With<Panel>>, mut gizmos: ResMut<GizmoConfigStore>) {
    if keys.just_pressed(KeyCode::F1) {
        for mut seen in &mut panel {
            *seen = if *seen == Visibility::Hidden { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
    if keys.just_pressed(KeyCode::F2) {
        let boxes = gizmos.config_mut::<PhysicsGizmos>().0;
        boxes.enabled = !boxes.enabled;
    }
}

/// Lo que se lee, también para el guion.
pub fn state(
    driving: &Driving,
    (crouch, aim, grip, ammo): (&Crouching, &Aiming, &GripState, &Ammo),
    health: &PlayerHealth,
    (at, vel, feet): (&Transform, &LinearVelocity, &CharacterController),
    car: Option<(&LinearVelocity, &VehicleDamage)>,
    last: &LastHit,
) -> String {
    // Sin «-0,00» cuando se está justo en el suelo.
    let up = ((at.translation.y - city_physics::character::FLOAT_HEIGHT_M) * 100.0).round() / 100.0 + 0.0;
    let doing = match car.filter(|_| driving.0.is_some()) {
        Some((v, d)) => format!("en coche a {:.0} km/h, coche al {:.0} %", v.length() * 3.6, d.health * 100.0),
        None => {
            let pace = vel.with_y(0.0).length();
            let how = if !on_ground(feet) { "en el aire" } else if crouch.on { "agachado" } else { "de pie" };
            format!("{how} a {pace:.1} m/s, a {up:.2} m de altura, en ({:.1}, {:.1})", at.translation.x, at.translation.z)
        }
    };
    let i = grip.kind.index();
    let gun = if grip.unarmed || grip.stowed { "manos vacías".into() } else { format!("{} {}/{}{}", grip.kind.label(), ammo.mag[i], ammo.reserve[i], if aim.0 { ", apuntando" } else { "" }) };
    let hit = if last.0.is_empty() { "—" } else { &last.0 };
    format!("{doing}\n{gun}\nvida {:.0}, chaleco {:.0}\núltimo tiro: {hit}", health.hp, health.armor)
}

#[allow(clippy::type_complexity)]
fn read_out(
    mut text: Query<&mut Text, With<Readout>>,
    driving: Res<Driving>,
    hands: (Res<Crouching>, Res<Aiming>, Res<GripState>, Res<Ammo>),
    health: Res<PlayerHealth>,
    player: Query<(&Transform, &LinearVelocity, &CharacterController), With<PlayerCharacter>>,
    cars: Query<(&LinearVelocity, &VehicleDamage)>,
    last: Res<LastHit>,
) {
    let (Ok(mut text), Ok(player)) = (text.single_mut(), player.single()) else { return };
    let now = state(&driving, (&hands.0, &hands.1, &hands.2, &hands.3), &health, player, driving.0.and_then(|e| cars.get(e).ok()), &last);
    if text.0 != now {
        text.0 = now;
    }
}
