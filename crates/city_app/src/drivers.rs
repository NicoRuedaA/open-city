//! Quien conduce los coches de la calle. Todos llevan a alguien ([`Manned`]); se le ve sentado en
//! los que tienen habitáculo, de cerca (`crate::seat`). Si te llevas su coche sale rodando a la
//! acera, y si le das un golpe fuerte se baja él. Lo que hace después lo dice su carácter
//! (`crate::grudge`).

use crate::blast::{Burning, Wreck};
use crate::crash::Knocked;
use crate::driving::KnockedDown;
use crate::grudge::{temper, Grudge, Temper};
use crate::pedestrian::{Busy, Pedestrian, Task, HALF_HEIGHT, WALK_SPEED};
use crate::player::{Driving, MainCamera};
use crate::rocketbox::{civilian_identity, RocketboxAvatar};
use crate::sound::{Clip, SoundBank};
use crate::traffic::{unseen, AiCar, Traffic};
use crate::voices::{Line, Say};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::Vehicle;
use city_render::car_models::RealCar;
use std::collections::HashMap;

/// Conductores que se ven a la vez y desde qué distancia de la cámara (m).
const MOST_SEEN: usize = 8;
const SEEN_M: f32 = 34.0;
/// Quien sale de su coche desaparece pasado este tiempo (s), si no se le ve.
const GONE_S: f32 = 25.0;
/// Tras un choque, lo que tarda en bajarse (s).
const CLIMB_OUT_S: f32 = 1.4;
/// Lo que aguanta parado detrás del jugador antes de pitar (s).
const PATIENCE_S: f32 = 1.6;

/// Lleva a alguien al volante; la semilla dice quién es.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Manned(pub u64);

impl Manned {
    pub fn identity(self) -> usize {
        civilian_identity(self.0 as usize)
    }
}

/// Le han quitado el coche a su conductor.
#[derive(Message, Debug, Clone, Copy)]
pub struct Carjacked {
    pub car: Entity,
}

/// Modelo de quien va sentado en `car`.
#[derive(Component, Debug)]
pub struct AtWheel {
    pub car: Entity,
}

/// Se ha quedado sin coche: cuando no se le vea, desaparece.
#[derive(Component, Debug, Default)]
pub struct Afoot(f32);

pub struct DriversPlugin;

impl Plugin for DriversPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Carjacked>()
            .add_message::<Say>()
            .add_systems(Update, (man_cars, thrown_out, climb_out, seat_drivers, honk, walk_away).chain().run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida));
    }
}

/// Cada coche que entra en el tráfico lleva a alguien; las patrullas, a su dotación.
fn man_cars(mut commands: Commands, cars: Query<(Entity, &AiCar), (Added<AiCar>, Without<Manned>)>) {
    for (e, car) in cars.iter().filter(|(_, c)| c.stealable) {
        commands.entity(e).insert(Manned((car.id * 5 + car.sim * 13 + 7) as u64));
    }
}

/// Junto a la puerta del conductor, un poco hacia atrás; si hay una pared, por el otro lado.
fn doorway(t: &Transform, half_width: f32, car: Entity, spatial: &SpatialQuery) -> (Vec3, Vec3) {
    let fwd = (t.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let left = Vec3::Y.cross(fwd);
    let filter = SpatialQueryFilter::from_excluded_entities([car]);
    let clear = |d: Vec3| Dir3::new(d).is_ok_and(|d| spatial.cast_ray(t.translation, d, half_width + 1.4, true, &filter).is_none());
    let side = if clear(left) || !clear(-left) { left } else { -left };
    let at = t.translation + side * (half_width + 0.55) - fwd * 0.9;
    let floor = spatial.cast_ray(at + Vec3::Y * 0.4, Dir3::NEG_Y, 3.0, true, &filter).map_or(crate::city::ground(at), |h| at.y + 0.4 - h.distance);
    (at.with_y(floor + HALF_HEIGHT), side)
}

/// Pone en la calle a quien conducía.
fn on_foot(commands: &mut Commands, who: Manned, at: Vec3, looking: Vec3, grudge: Grudge) -> Entity {
    let mut ped = Pedestrian::new(who.0, Task::Wander, WALK_SPEED);
    (ped.placed, ped.pending, ped.rest_s) = (true, false, 2.0);
    commands
        .spawn((
            Name::new("conductor sin coche"),
            ped,
            Afoot::default(),
            Busy,
            grudge,
            RocketboxAvatar::new(who.identity(), who.0, -HALF_HEIGHT, std::f32::consts::PI),
            Transform::from_translation(at).looking_to(looking.with_y(0.0).normalize_or(Vec3::NEG_Z), Vec3::Y),
            Visibility::default(),
        ))
        .id()
}

fn half_width(col: &Collider) -> f32 {
    col.shape_scaled().as_cuboid().map_or(0.9, |c| c.half_extents.x)
}

fn thrown_out(mut commands: Commands, spatial: SpatialQuery, mut jacked: MessageReader<Carjacked>, cars: Query<(&Transform, &Collider, &Manned)>, mut say: MessageWriter<Say>) {
    for Carjacked { car } in jacked.read() {
        let Ok((t, col, who)) = cars.get(*car) else { continue };
        let (at, side) = doorway(t, half_width(col), *car, &spatial);
        let e = on_foot(&mut commands, *who, at, -side, Grudge::new(temper(who.0), 0.5));
        commands.entity(*car).remove::<Manned>();
        commands.entity(e).insert(KnockedDown::thrown(&Transform::from_translation(at), side * 1.9 + Vec3::Y * 0.9, false).briefly());
        say.write(Say { who: e, line: Line::Thief });
    }
}

/// Con el coche parado tras un golpe, o ardiendo, se baja por su pie. En un coche calcinado ya no queda nadie.
#[allow(clippy::type_complexity)]
fn climb_out(
    time: Res<Time>,
    mut commands: Commands,
    spatial: SpatialQuery,
    driving: Res<Driving>,
    cars: Query<(Entity, &Transform, &Collider, &Manned, &LinearVelocity, Has<Knocked>, Has<Burning>, Has<Wreck>), With<Vehicle>>,
    mut waiting: Local<HashMap<Entity, f32>>,
) {
    waiting.retain(|e, _| cars.contains(*e));
    for (e, t, col, who, vel, hit, burning, wreck) in &cars {
        if wreck {
            commands.entity(e).remove::<Manned>();
            continue;
        }
        let stopped = vel.length() < 0.8 && (t.rotation * Vec3::Y).y > 0.5;
        if !(hit || burning) || !stopped || driving.0 == Some(e) {
            waiting.remove(&e);
            continue;
        }
        let w = waiting.entry(e).or_insert(0.0);
        *w += time.delta_secs();
        if *w < if burning { 0.3 } else { CLIMB_OUT_S } {
            continue;
        }
        let (at, side) = doorway(t, half_width(col), e, &spatial);
        let mood = if burning { Temper::Flees } else { temper(who.0) };
        on_foot(&mut commands, *who, at, side, Grudge::new(mood, 0.4));
        commands.entity(e).remove::<Manned>();
    }
}

/// Sienta a los conductores de los coches cercanos y quita a los que ya no se ven.
fn seat_drivers(
    mut commands: Commands,
    cam: Query<&Transform, With<MainCamera>>,
    cars: Query<(Entity, &Transform, &Manned, &RealCar)>,
    seated: Query<(Entity, &AtWheel)>,
) {
    let Ok(cam) = cam.single() else { return };
    let far = |t: &Transform| t.translation.distance(cam.translation);
    let mut now = HashMap::new();
    for (e, at) in &seated {
        if cars.get(at.car).is_ok_and(|(_, t, ..)| far(t) < SEEN_M + 6.0) {
            now.insert(at.car, e);
        } else {
            commands.entity(e).despawn();
        }
    }
    if now.len() >= MOST_SEEN {
        return;
    }
    let mut near: Vec<_> = cars.iter().filter(|(e, t, _, real)| real.0.file.seat.is_some() && !now.contains_key(e) && far(t) < SEEN_M).collect();
    near.sort_by(|a, b| far(a.1).total_cmp(&far(b.1)));
    // De uno en uno: cada modelo nuevo cuesta un poco.
    if let Some((car, t, who, _)) = near.first() {
        let mut avatar = RocketboxAvatar::new(who.identity(), who.0, 0.0, std::f32::consts::PI);
        avatar.seated = true;
        commands.spawn((Name::new("conductor"), AtWheel { car: *car }, avatar, **t, Visibility::Hidden));
    }
}

/// Parado por culpa del jugador, que está delante: pita y se queja.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn honk(
    time: Res<Time>,
    mut commands: Commands,
    traffic: Option<Res<Traffic>>,
    driving: Res<Driving>,
    player: Query<&Transform, With<PlayerCharacter>>,
    rides: Query<&Transform, With<Vehicle>>,
    cars: Query<(Entity, &AiCar, &Transform, &Collider), With<Manned>>,
    mut waited: Local<HashMap<Entity, f32>>,
    bank: Option<Res<SoundBank>>,
    mut say: MessageWriter<Say>,
) {
    let (Some(traffic), Some(at)) = (traffic, driving.0.and_then(|e| rides.get(e).ok()).or_else(|| player.single().ok())) else { return };
    waited.retain(|e, _| cars.contains(*e));
    for (e, car, t, col) in &cars {
        let to = t.rotation.inverse() * (at.translation - t.translation);
        let nose = col.shape_scaled().as_cuboid().map_or(2.1, |c| c.half_extents.z);
        let ahead = (nose..nose + 6.5).contains(&-to.z) && to.x.abs() < 1.7 && to.y.abs() < 2.0;
        let stopped = ahead && traffic.0[car.sim].index_of(car.id as u32).is_some_and(|i| traffic.0[car.sim].vehicles[i].v < 0.3);
        if !stopped {
            waited.remove(&e);
            continue;
        }
        let w = waited.entry(e).or_insert(0.0);
        *w += time.delta_secs();
        if *w > PATIENCE_S {
            // Cada cual, a su ritmo.
            *w = -1.5 - (car.id % 5) as f32 * 0.5;
            if let Some(bank) = &bank {
                bank.play(&mut commands, Clip::Horn, 0.5, 0.88 + (car.id % 6) as f32 * 0.05);
            }
            say.write(Say { who: e, line: Line::Move });
        }
    }
}

fn walk_away(time: Res<Time>, mut commands: Commands, cam: Query<&Transform, With<MainCamera>>, mut people: Query<(Entity, &mut Afoot, &Transform)>) {
    let Ok(cam) = cam.single() else { return };
    for (e, mut a, t) in &mut people {
        a.0 += time.delta_secs();
        if a.0 > GONE_S && unseen(cam, t.translation) {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()))
            .add_message::<Carjacked>()
            .add_message::<Say>()
            .add_systems(Update, (man_cars, thrown_out).chain());
        app.finish();
        app
    }

    #[test]
    fn whoever_drives_ends_up_on_the_pavement() {
        let mut app = app();
        let car = app.world_mut().spawn((AiCar { sim: 0, id: 3, y: 0.75, stealable: true }, RigidBody::Kinematic, Collider::cuboid(1.8, 1.5, 4.2), Transform::from_xyz(0.0, 0.75, 0.0))).id();
        let patrol = app.world_mut().spawn((AiCar { sim: 0, id: 4, y: 0.75, stealable: false }, Transform::from_xyz(20.0, 0.75, 0.0))).id();
        app.update();
        let who = *app.world().get::<Manned>(car).expect("lleva conductor");
        assert!(app.world().get::<Manned>(patrol).is_none(), "la patrulla lleva agentes");
        app.world_mut().write_message(Carjacked { car });
        app.update();
        assert!(app.world().get::<Manned>(car).is_none());
        let mut out = app.world_mut().query::<(&Pedestrian, &RocketboxAvatar, &Transform, &KnockedDown)>();
        let (ped, avatar, t, _) = out.single(app.world()).expect("sale una persona");
        assert!(ped.placed && avatar.identity() == who.identity(), "la misma que conducía");
        assert!(t.translation.x < -1.2, "por la puerta izquierda: {}", t.translation);
    }
}
