//! Tren: va y viene por la vía de la ciudad (`train` en `city.toml`). Si le pega una
//! explosión frena y se queda parado en la vía; con daño de sobra, arde.

use crate::blast::Wreck;
use crate::driving::VehicleDamage;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_proto::city::Train;

/// Centro del convoy en metros desde el principio de la vía, velocidad con signo y destino.
#[derive(Resource)]
struct TrainState {
    at: f32,
    v: f32,
    target: usize,
    dwell: f32,
}

impl TrainState {
    fn start(track: &Train) -> Self {
        Self { at: track.stops[0].at_m, v: 0.0, target: 0, dwell: track.stops[0].wait_s }
    }
}

/// La vía de la ciudad, si tiene.
fn track() -> Option<&'static Train> {
    crate::city::current().file.train.as_ref()
}

/// Punto de la vía a `m` metros del principio, y el giro del convoy, que mira hacia el principio.
fn pose(track: &Train, m: f32) -> (Vec3, Quat) {
    let (from, to) = (crate::city::spot(track.from, 1.7), crate::city::spot(track.to, 1.7));
    let dir = (to - from).normalize_or(Vec3::Z);
    (from + dir * m, Transform::default().looking_to(-dir, Vec3::Y).rotation)
}

/// Coche del tren, con su desplazamiento por la vía respecto al centro del convoy.
#[derive(Component)]
pub struct TrainCar {
    offset: f32,
    /// Vencido hacia un lado al quemarse (0 a 1).
    lean: f32,
}

/// Por debajo de esta salud en algún coche, el tren ya no anda.
const STOPS_BELOW: f32 = 0.88;
/// Frenada de emergencia (m/s²).
const BRAKE: f32 = 2.2;
/// Segundos calcinado antes de que lo cambien por otro, si nadie lo ve.
const REPLACED_S: f32 = 120.0;
const SMOKES_S: f32 = 25.0;

pub struct TrainPlugin;

impl Plugin for TrainPlugin {
    fn build(&self, app: &mut App) {
        let Some(track) = track() else { return };
        app.insert_resource(TrainState::start(track))
            .add_systems(Startup, spawn_train)
            .add_systems(FixedUpdate, step_train.run_if(crate::diag::ia_encendida))
            .add_systems(Update, burnt_train.run_if(crate::hud::not_paused));
    }
}

/// Cuatro coches-tranvía Meshy de Nico de 7,6 m (con pantógrafo, 5,3 m de
/// alto total) en convoy, el automotor hacia el principio de la vía.
fn spawn_train(mut commands: Commands, assets: Res<AssetServer>) {
    let Some(track) = track() else { return };
    for (i, offset) in [-12.0f32, -4.0, 4.0, 12.0].into_iter().enumerate() {
        let (at, turn) = pose(track, track.stops[0].at_m + offset);
        let entity = commands
            .spawn((
                Name::new(if i == 0 { "automotor del tren".to_string() } else { format!("coche del tren {i}") }),
                TrainCar { offset, lean: 0.0 },
                VehicleDamage::default(),
                RigidBody::Kinematic,
                Collider::cuboid(2.35, 3.4, 7.6),
                Transform::from_translation(at).with_rotation(turn),
                Visibility::default(),
            ))
            .id();
        // El modelo va con origen en el suelo y frente a +X: bajar 1,7 m
        // del centro del colisionador y girar el frente a −Z.
        let root = Transform::from_xyz(0.0, -1.7, 0.0).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        city_render::meshy::spawn_meshy_child(&mut commands, &assets, entity, "tren", root, 60.0);
    }
}

/// Va de parada en parada, con aceleración y frenada suaves. Averiado, frena y ahí se queda.
fn step_train(time: Res<Time>, mut train: ResMut<TrainState>, mut cars: Query<(&mut TrainCar, &mut Transform, &VehicleDamage, Has<Wreck>)>) {
    let Some(track) = track() else { return };
    let dt = time.delta_secs().min(0.05);
    if cars.iter().any(|(_, _, d, _)| d.health < STOPS_BELOW) {
        train.v -= train.v.clamp(-BRAKE * dt, BRAKE * dt);
        train.at += train.v * dt;
    } else if train.dwell > 0.0 {
        train.dwell -= dt;
        train.v = 0.0;
        if train.dwell <= 0.0 {
            train.target = (train.target + 1) % track.stops.len();
        }
    } else {
        let stop = &track.stops[train.target];
        let dist = stop.at_m - train.at;
        let desired = dist.signum() * (2.0 * 0.45 * dist.abs()).sqrt().min(5.5);
        let dv = (desired - train.v).clamp(-0.45 * dt, 0.45 * dt);
        train.v += dv;
        train.at += train.v * dt;
        if dist.abs() < 0.35 && train.v.abs() < 0.25 {
            train.at = stop.at_m;
            train.v = 0.0;
            train.dwell = stop.wait_s;
        }
    }
    for (mut car, mut t, _, burnt) in &mut cars {
        if burnt && car.lean < 1.0 {
            car.lean = (car.lean + dt * 2.5).min(1.0);
        }
        // El calcinado se vence sobre las ballestas, cada uno a su lado.
        let side = if (car.offset / 8.0).floor() as i32 % 2 == 0 { 1.0 } else { -1.0 };
        let (at, turn) = pose(track, train.at + car.offset);
        t.translation = at - Vec3::Y * 0.10 * car.lean;
        t.rotation = turn * Quat::from_rotation_z(0.055 * car.lean * side);
    }
}

/// El fuego se apaga al rato, y al tren quemado lo cambian cuando no se ve.
fn burnt_train(
    time: Res<Time>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut train: ResMut<TrainState>,
    cam: Query<&Transform, (With<crate::player::MainCamera>, Without<TrainCar>)>,
    mut cars: Query<(Entity, &Transform, &mut VehicleDamage, Option<&mut Wreck>), With<TrainCar>>,
) {
    let mut oldest = 0.0f32;
    for (_, _, mut dmg, wreck) in &mut cars {
        if let Some(mut w) = wreck {
            w.0 += time.delta_secs();
            if w.0 > SMOKES_S && !dmg.burnt_out {
                dmg.burnt_out = true;
            }
            oldest = oldest.max(w.0);
        }
    }
    let Ok(cam) = cam.single() else { return };
    if oldest > REPLACED_S && cars.iter().all(|(_, t, ..)| crate::traffic::unseen(cam, t.translation)) {
        for (e, ..) in &cars {
            commands.entity(e).despawn();
        }
        if let Some(track) = track() {
            *train = TrainState::start(track);
        }
        spawn_train(commands, assets);
    }
}
