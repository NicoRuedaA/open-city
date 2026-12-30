//! Quien juega, la cámara, el sol y el coche.

use crate::track::{facing, spot, Spot, SPOTS};
use crate::Reset;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::{spawn_player, CharacterSchemeConfig, PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::tuning::{stock, tuned};
use city_physics::vehicle::VehicleSpec;
use city_render::car_models::RealCars;
use gameplay::cars::AiCar;
use gameplay::driving::{StolenCar, VehicleDamage};
use gameplay::health::PlayerHealth;
use gameplay::player::{Driving, MainCamera, PlayerVisualRoot};
use gameplay::respawn::RespawnPoint;
use gameplay::weapon::Ammo;
use std::path::PathBuf;

/// Donde se empieza y donde está aparcado el coche.
pub const START: &str = "centro";
const CAR_AT: Vec3 = Vec3::new(4.0, 0.0, -6.0);
/// Modelo del coche (carpeta de `coches/listos`).
const CAR: &str = "nissan_skyline_r34";
/// Altura del origen de un modelo de coche (m).
const ORIGIN_M: f32 = 0.75;
/// Hacia el sol, como en el cielo del fondo.
const TO_SUN: Vec3 = Vec3::new(-250.0, 145.0, 215.0);

/// El coche de pruebas.
#[derive(Component)]
pub struct TestCar;

/// Ir a un sitio del escenario.
#[derive(Message, Debug, Clone, Copy)]
pub struct GoTo(pub &'static Spot);

#[derive(Resource, Default)]
struct Cars(RealCars);

/// Sitio en el que se está, de los de [`SPOTS`].
#[derive(Resource, Default)]
struct Here(usize);

pub fn assets_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets"))
}

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cars>()
            .init_resource::<Here>()
            .insert_resource(RespawnPoint(spot(START).expect("sitio de salida").at))
            .add_message::<GoTo>()
            .add_systems(Startup, (setup, load_car, park).chain())
            .add_systems(Update, (keys, go, park_again).chain().after(gameplay::player::player_input));
    }
}

fn setup(mut commands: Commands, mut configs: ResMut<Assets<CharacterSchemeConfig>>, assets: Res<AssetServer>) {
    let start = spot(START).expect("sitio de salida");
    spawn_player(&mut commands, &mut configs, start.at);
    commands.insert_resource(bevy::light::GlobalAmbientLight { brightness: 0.0, ..default() });
    commands.spawn((
        DirectionalLight { color: Color::srgb(1.0, 0.84, 0.62), illuminance: 15_000.0, shadow_maps_enabled: true, ..default() },
        Transform::from_translation(TO_SUN).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        MainCamera { yaw: -start.heading.to_radians(), pitch: -0.12 },
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 1.02, far: 5000.0, ..default() }),
        Transform::default(),
        bevy::camera::Hdr,
        bevy::camera::Exposure { ev100: 9.5 },
        bevy::light::Skybox { image: Some(assets.load("materials/polyhaven/cielo_fondo.ktx2")), brightness: 3000.0, ..default() },
        bevy::light::EnvironmentMapLight {
            diffuse_map: assets.load("materials/polyhaven/cielo_difusa.ktx2"),
            specular_map: assets.load("materials/polyhaven/cielo_reflejos.ktx2"),
            intensity: 600.0,
            ..default()
        },
        bevy::post_process::bloom::Bloom { intensity: 0.045, low_frequency_boost: 0.35, ..bevy::post_process::bloom::Bloom::NATURAL },
        // Lo piden el humo y las marcas para fundirse con lo que tocan.
        bevy::core_pipeline::prepass::DepthPrepass,
        Msaa::Off,
        bevy::anti_alias::fxaa::Fxaa::default(),
    ));
}

fn load_car(mut commands: Commands, mut cars: ResMut<Cars>, assets: Res<AssetServer>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let (mut real, _) = RealCars::load(&assets_dir(), &city_proto::city::current().root, false, &assets, &mut materials);
    match real.named(CAR).or_else(|| real.all().next()) {
        Some(kind) => real.ready(&kind, &mut commands, &mut materials),
        None => warn!("no hay ningún coche en coches/listos: se prueba sin coche"),
    }
    cars.0 = real;
}

/// El coche, vacío y con el morro al norte.
fn park(mut commands: Commands, cars: Res<Cars>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(kind) = cars.0.named(CAR).or_else(|| cars.0.all().next()) else { return };
    let paint = cars.0.paint(&kind, kind.0.file.tint(0, [0.75, 0.75, 0.78]), &mut materials);
    let usual = VehicleSpec::CAR;
    let spec = cars.0.size(&kind).map_or(usual, |s| tuned(stock(usual, &kind.0.file, s), &kind.0.tuning));
    commands
        .spawn((
            Name::new("coche de pruebas"),
            TestCar,
            VehicleDamage::default(),
            Visibility::default(),
            spec.body(),
            StolenCar(spec.rest_y_m - ORIGIN_M),
            Transform::from_translation(CAR_AT + Vec3::Y * spec.rest_y_m),
        ))
        .with_children(|p| cars.0.spawn(p, &kind, &paint, 0.0))
        .insert(kind);
}

/// Retroceso lo recoloca todo; Av Pág y Re Pág van de un sitio a otro.
fn keys(keys: Res<ButtonInput<KeyCode>>, mut here: ResMut<Here>, mut resets: MessageWriter<Reset>, mut trips: MessageWriter<GoTo>) {
    if keys.just_pressed(KeyCode::Backspace) {
        resets.write(Reset);
    }
    let step = keys.just_pressed(KeyCode::PageDown) as usize + (SPOTS.len() - 1) * keys.just_pressed(KeyCode::PageUp) as usize;
    if step > 0 {
        here.0 = (here.0 + step) % SPOTS.len();
        trips.write(GoTo(&SPOTS[here.0]));
    }
}

/// Lleva a quien juega, o al coche si va en él.
fn go(
    mut trips: MessageReader<GoTo>,
    driving: Res<Driving>,
    mut bodies: Query<(&mut Transform, &mut LinearVelocity, Option<&VehicleSpec>, Option<&mut AngularVelocity>)>,
    player: Query<Entity, With<PlayerCharacter>>,
    mut looks: Query<&mut PlayerVisualRoot>,
    mut cam: Query<&mut MainCamera>,
) {
    let Some(GoTo(spot)) = trips.read().last() else { return };
    let Some(who) = driving.0.or(player.single().ok()) else { return };
    let Ok((mut t, mut v, spec, spin)) = bodies.get_mut(who) else { return };
    let turn = facing(spot.heading);
    t.translation = spot.at + Vec3::Y * spec.map_or(FLOAT_HEIGHT_M, |s| s.rest_y_m + 0.05);
    if spec.is_some() {
        t.rotation = turn;
    }
    v.0 = Vec3::ZERO;
    if let Some(mut spin) = spin {
        spin.0 = Vec3::ZERO;
    }
    if let Ok(mut looks) = looks.single_mut() {
        looks.face(turn * Vec3::NEG_Z);
    }
    if let Ok(mut cam) = cam.single_mut() {
        (cam.yaw, cam.pitch) = (-spot.heading.to_radians(), -0.12);
    }
}

/// Al recolocar: coche nuevo, si no se va en él, y vida y balas llenas.
fn park_again(
    mut resets: MessageReader<Reset>,
    mut commands: Commands,
    driving: Res<Driving>,
    old: Query<Entity, Or<(With<TestCar>, With<AiCar>)>>,
    (mut health, mut ammo): (ResMut<PlayerHealth>, ResMut<Ammo>),
    cars: Res<Cars>,
    materials: ResMut<Assets<StandardMaterial>>,
) {
    if resets.read().count() == 0 {
        return;
    }
    (*health, *ammo) = (PlayerHealth::default(), Ammo::default());
    if driving.0.is_some() {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    park(commands, cars, materials);
}
