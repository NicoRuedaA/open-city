//! Tiros de la policía (decisión de Nico, 2026-12-23): solo desde [`MIN_LEVEL`] estrellas y con
//! mala puntería.
//!
//! Dispara quien lleva un momento apuntando ([`crate::weapon::Sidearm`]), ve al jugador, le tiene
//! de frente y con el tiro limpio: ni pared, ni coche, ni otra persona en medio. Cubrirse sirve.
//! Van por turnos, así que diez agentes no disparan diez veces más. Mientras un agente está encima
//! del jugador, casi quieto, para detenerle, los demás no tiran.
//!
//! La bala vuela y choca como las demás; aquí solo se decide cuándo sale y cuánto se desvía.

use crate::driving::KnockedDown;
use crate::pedestrian::Pedestrian;
use crate::people::{body, hits_body};
use crate::player::Driving;
use crate::police::{Chase, Police, PoliceCar};
use crate::weapon::{spawn_police_bullet, ShotFired, Sidearm, WeaponKind};
use crate::witness::Alert;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::Vehicle;

/// Estrellas a partir de las que disparan.
pub const MIN_LEVEL: u8 = 3;
/// Vida que quita cada bala; dentro de un coche la chapa para casi todo.
pub const DAMAGE: f32 = 8.0;
pub const DAMAGE_IN_CAR: f32 = 3.0;
const RANGE_M: f32 = 35.0;
/// Tiempo apuntando antes del primer tiro (s): da margen para ponerse a cubierto.
const REACTION_S: f32 = 0.9;
/// Lo que tarda un mismo agente en volver a tirar (s).
const RECOVER_S: f32 = 1.3;
/// Con un agente así de cerca de quien va a pie, toca detener y no disparar (m).
const HANDS_ON_M: f32 = 2.5;
/// Más deprisa que esto se está escapando y vuelven a tirar (m/s).
const HANDS_ON_MS: f32 = 2.0;
/// Hueco que exigen entre la línea de tiro y otra persona (m).
const BYSTANDER_M: f32 = 0.7;
/// El coche tras el que se cubre el agente no le estorba: tira por encima (m).
const OWN_COVER_M: f32 = 3.0;

/// Segundos entre un tiro y el siguiente, contando a todos los agentes.
pub fn turn_s(level: u8) -> f32 {
    match level {
        0..=3 => 1.0,
        4 => 0.75,
        _ => 0.55,
    }
}

/// Lo más que se desvía la bala al llegar al blanco (m): más de lejos y si corre.
pub fn spread_m(distance_m: f32, speed: f32) -> f32 {
    0.5 + 0.07 * distance_m + 0.12 * speed.min(12.0)
}

/// Cuenta de cada agente.
#[derive(Component, Debug, Default)]
pub struct Trigger {
    aimed_s: f32,
    since_shot_s: f32,
}

/// Tiros hechos y acertados, para las pruebas.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct PoliceFire {
    pub shots: u32,
    pub hits: u32,
    last: Option<(Vec3, Vec3)>,
    wait_s: f32,
    seed: u32,
}

impl PoliceFire {
    /// Boca del arma y dirección de la bala que acaba de salir (para las fotos de prueba).
    pub fn just_shot(&self) -> Option<(Vec3, Vec3)> {
        self.last
    }
    /// Número entre 0 y 1; misma partida, mismos números.
    fn roll(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn open_fire(
    time: Res<Time>,
    mut commands: Commands,
    (alert, chase, driving): (Option<Res<Alert>>, Option<Res<Chase>>, Option<Res<Driving>>),
    grace: Option<Res<crate::respawn::RespawnGrace>>,
    mut fire: ResMut<PoliceFire>,
    spatial: SpatialQuery,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut tracer: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    player: Query<(Entity, &Transform, Option<&LinearVelocity>), With<PlayerCharacter>>,
    vehicles: Query<(&Transform, Option<&LinearVelocity>), With<Vehicle>>,
    cars: Query<(), Or<(With<PoliceCar>, With<Vehicle>)>>,
    mut agents: Query<(Entity, &Transform, &Police, &mut Sidearm, Option<&mut Trigger>), Without<KnockedDown>>,
    people: Query<(Entity, &Transform, Option<&Pedestrian>), Or<(With<Pedestrian>, With<crate::rocketbox::RocketboxPed>)>>,
    mut shots: MessageWriter<ShotFired>,
) {
    let dt = time.delta_secs();
    fire.last = None;
    fire.wait_s = (fire.wait_s - dt).max(0.0);
    let (Some(alert), Some(chase), Ok((pe, pt, pv))) = (alert, chase, player.single()) else { return };
    let car = driving.and_then(|d| d.0);
    let (target, vel) = match car {
        Some(c) => {
            let Ok((t, v)) = vehicles.get(c) else { return };
            (t.translation + Vec3::Y * 0.2, v)
        }
        None => (pt.translation + Vec3::Y * (1.15 - FLOAT_HEIGHT_M), pv),
    };
    let allowed = alert.0.level >= MIN_LEVEL && chase.seen && grace.is_none_or(|g| g.left_s <= 0.0);
    let speed = vel.map_or(0.0, |v| v.0.length());
    let mut hands_on = false;
    let mut ready: Vec<(Entity, f32)> = Vec::new();
    for (e, t, pol, mut arm, trigger) in &mut agents {
        let Some(mut trigger) = trigger else {
            commands.entity(e).insert(Trigger { aimed_s: 0.0, since_shot_s: RECOVER_S });
            continue;
        };
        let to = target - t.translation;
        let distance = to.length();
        hands_on |= car.is_none() && speed < HANDS_ON_MS && distance < HANDS_ON_M;
        arm.pitch = if arm.aim { (to.y - 0.45).atan2(to.with_y(0.0).length().max(0.5)).clamp(-0.6, 0.9) } else { 0.0 };
        trigger.since_shot_s += dt;
        let facing = (t.rotation * Vec3::NEG_Z).dot(to.with_y(0.0).normalize_or_zero()) > 0.94;
        if allowed && pol.sees_player && arm.raised() && facing && distance <= RANGE_M {
            trigger.aimed_s += dt;
        } else {
            trigger.aimed_s = 0.0;
        }
        if trigger.aimed_s >= REACTION_S && trigger.since_shot_s >= RECOVER_S {
            ready.push((e, trigger.since_shot_s));
        }
    }
    if hands_on || fire.wait_s > 0.0 {
        return;
    }
    // Primero quien lleva más rato sin tirar.
    ready.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (e, _) in ready {
        let Ok((_, t, _, mut arm, Some(mut trigger))) = agents.get_mut(e) else { continue };
        let muzzle = arm.muzzle(t);
        let to = target - muzzle;
        let Ok(dir) = Dir3::new(to) else { continue };
        // Los coches tras los que se cubre (dos, si están pegados) no cuentan.
        let mut filter = SpatialQueryFilter::from_excluded_entities([pe]);
        let mut cover = [None; 2];
        for c in &mut cover {
            *c = spatial
                .cast_ray(muzzle, dir, to.length(), true, &filter)
                .filter(|h| h.distance < OWN_COVER_M && Some(h.entity) != car && cars.contains(h.entity))
                .map(|h| h.entity);
            filter.excluded_entities.extend(*c);
        }
        let blocked = spatial.cast_ray(muzzle, dir, to.length(), true, &filter);
        if blocked.is_some_and(|h| Some(h.entity) != car) {
            continue;
        }
        let someone = people.iter().any(|(p, pt, ped)| p != e && ped.is_none_or(|p| p.placed) && hits_body(muzzle, target, body(pt, ped.is_none()), BYSTANDER_M).is_some());
        if someone {
            continue;
        }
        let spread = spread_m(to.length(), speed);
        let (angle, reach) = (fire.roll() * std::f32::consts::TAU, fire.roll().sqrt() * spread);
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let aim = target + side * (angle.cos() * reach) + Vec3::Y * (angle.sin() * reach * 0.6);
        let look = tracer.get_or_insert_with(|| {
            (
                meshes.add(Cuboid::new(0.014, 0.014, 0.35)),
                materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.75, 0.3), emissive: LinearRgba::rgb(6.0, 3.4, 0.9), ..default() }),
            )
        });
        spawn_police_bullet(&mut commands, look, muzzle, (aim - muzzle).normalize_or(*dir), cover);
        shots.write(ShotFired { kind: WeaponKind::Pistol, from: Some(muzzle) });
        arm.kick();
        trigger.since_shot_s = 0.0;
        fire.shots += 1;
        fire.last = Some((muzzle, *dir));
        fire.wait_s = turn_s(alert.0.level) * (0.75 + 0.5 * fire.roll());
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watching() -> Police {
        let mut p = Police::default();
        p.sees_player = true;
        p
    }

    /// Diez segundos con dos agentes a 10 m del jugador; devuelve los tiros.
    fn shots_in_10_s(level: u8, extra: impl FnOnce(&mut World)) -> u32 {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, bevy::scene::ScenePlugin, PhysicsPlugins::default()))
            .init_asset::<StandardMaterial>()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(50)))
            .insert_resource(Driving(None))
            .insert_resource(Chase { seen: true, ..default() })
            .init_resource::<PoliceFire>()
            .add_message::<ShotFired>()
            .add_systems(Update, open_fire);
        let mut alert = Alert::default();
        alert.0.level = level;
        app.insert_resource(alert);
        app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(0.0, FLOAT_HEIGHT_M, 0.0)));
        for x in [-1.0, 1.0] {
            let at = Transform::from_xyz(x, crate::pedestrian::HALF_HEIGHT, 10.0);
            app.world_mut().spawn((watching(), Sidearm::aiming(-crate::pedestrian::HALF_HEIGHT), at));
        }
        extra(app.world_mut());
        app.finish();
        app.cleanup();
        for _ in 0..200 {
            app.update();
        }
        app.world().resource::<PoliceFire>().shots
    }

    fn wall(z: f32) -> impl FnOnce(&mut World) {
        move |w| {
            w.spawn((RigidBody::Static, Collider::cuboid(8.0, 3.0, 0.3), Transform::from_xyz(0.0, 1.5, z)));
        }
    }

    #[test]
    fn they_shoot_from_three_stars_and_only_with_a_clear_line() {
        assert_eq!(shots_in_10_s(2, |_| ()), 0, "con dos estrellas no");
        let (three, five) = (shots_in_10_s(3, |_| ()), shots_in_10_s(5, |_| ()));
        assert!((6..=12).contains(&three), "{three}");
        assert!(five > three, "{five} con cinco, {three} con tres");
        assert_eq!(shots_in_10_s(5, wall(3.0)), 0, "tras un muro no");
        // Los coches tras los que se cubren ellos no les tapan.
        let own_cars = |w: &mut World| {
            for z in [8.6, 7.6] {
                w.spawn((Vehicle::default(), RigidBody::Static, Collider::cuboid(6.0, 1.5, 0.8), Transform::from_xyz(0.0, 0.75, z)));
            }
        };
        assert!(shots_in_10_s(3, own_cars) >= 6);
        // Alguien en medio, o un compañero a punto de detenerle: esperan.
        let bystander = |w: &mut World| {
            let mut ped = Pedestrian::new(1, crate::pedestrian::Task::Search { center: [0.0; 3], radius_m: 1.0, first: false }, 1.0);
            ped.placed = true;
            w.spawn((ped, Transform::from_xyz(0.0, crate::pedestrian::HALF_HEIGHT, 1.5)));
        };
        assert_eq!(shots_in_10_s(5, bystander), 0, "con alguien en medio no");
        let arresting = |w: &mut World| {
            w.spawn((watching(), Sidearm::aiming(-crate::pedestrian::HALF_HEIGHT), Transform::from_xyz(-1.2, crate::pedestrian::HALF_HEIGHT, 0.0)));
        };
        assert_eq!(shots_in_10_s(5, arresting), 0, "durante la detención no");
    }

    /// Parte de tiros que dan en el cuerpo a esa distancia y velocidad.
    fn hit_rate(distance_m: f32, speed: f32) -> f32 {
        let mut fire = PoliceFire::default();
        let spread = spread_m(distance_m, speed);
        let feet = Vec3::ZERO;
        let hits = (0..4000)
            .filter(|_| {
                let (a, r) = (fire.roll() * std::f32::consts::TAU, fire.roll().sqrt() * spread);
                let aim = Vec3::new(a.cos() * r, 1.15 + a.sin() * r * 0.6, 0.0);
                let from = Vec3::new(0.0, 1.35, distance_m);
                let to = from + (aim - from) * 1.2;
                hits_body(from, to, (feet, feet + Vec3::Y * 1.75), crate::people::BODY_RADIUS_M).is_some()
            })
            .count();
        hits as f32 / 4000.0
    }

    #[test]
    fn they_aim_badly_and_worse_from_afar_or_running() {
        let (near, far, running) = (hit_rate(6.0, 0.0), hit_rate(25.0, 0.0), hit_rate(6.0, 5.0));
        assert!(near < 0.5 && near > 0.2, "de cerca {near}");
        assert!(far < 0.25 && far > 0.05, "de lejos {far}");
        assert!(running < near * 0.8, "corriendo {running}, quieto {near}");
    }

    /// Quieto y al descubierto se aguanta un buen rato incluso con cinco estrellas.
    #[test]
    fn standing_in_the_open_is_survivable_for_a_while() {
        let life_s = |level| 100.0 / (hit_rate(9.0, 0.0) * DAMAGE / turn_s(level));
        assert!(life_s(5) > 12.0, "{}", life_s(5));
        assert!(life_s(3) > life_s(5) * 1.5);
    }
}
