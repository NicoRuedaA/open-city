//! Subir y bajar de los vehículos (tecla F), salir del que queda calcinado y enderezar el que
//! vuelca.
//!
//! El alcance se mide hasta la carrocería y no hasta el centro: a un autobús de 12 m se sube
//! igual por el morro que por la puerta. Si el vehículo es del tráfico se roba: sale de la
//! simulación y pasa a físico ([`crate::driving::steal_car`]).

use crate::blast::Wreck;
use crate::cars::{Carjacked, Manned};
use crate::driving::{spec_for, steal_car, VehicleDamage};
use crate::player::{CameraMode, Driving, MainCamera, Notice};
use crate::cars::{AiCar, Traffic};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, CAPSULE_RADIUS_M, CAPSULE_SEGMENT_M, FLOAT_HEIGHT_M};
use city_physics::vehicle::{Vehicle, VehicleSpec};

/// Del jugador a la carrocería (m).
pub const ENTER_RANGE_M: f32 = 1.7;
/// Más rápido que esto (m/s) no se le puede robar el coche a nadie.
const STEAL_MAX_MS: f32 = 7.0;
/// Por debajo de esta salud el motor ya no arranca.
const DEAD_ENGINE: f32 = 0.05;
/// Segundos volcado y casi parado hasta que el coche se endereza solo.
const RIGHT_AFTER_S: f32 = 1.5;

/// Lo que se pide sin la tecla F.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Board {
    /// A este vehículo, esté donde esté.
    Enter(Entity),
    Leave,
}

/// Petición de subir o bajar, con las mismas reglas que la tecla F. La pone y la quita quien la hace.
#[derive(Resource, Debug)]
pub struct BoardRequest {
    /// Se vacía al atenderla.
    pub asked: Option<Board>,
    /// Por qué no se ha podido.
    pub refused: Option<&'static str>,
}

/// Un vehículo al alcance y si se puede subir a él.
enum Offer {
    /// Ya físico.
    Parked(Entity),
    /// Del tráfico: entidad, simulación, número y medidas.
    Traffic(Entity, usize, usize, VehicleSpec),
    Refused(&'static str),
}

/// Sitio libre junto al vehículo para dejar al jugador de pie: a la izquierda y, si está ocupado,
/// a la derecha, detrás, delante o encima.
fn exit_spot(spatial: &SpatialQuery, car: Entity, player: Entity, vt: &Transform, spec: &VehicleSpec) -> Vec3 {
    let filter = SpatialQueryFilter::from_excluded_entities([car, player]);
    let fwd = (vt.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let left = Vec3::Y.cross(fwd);
    let half = spec.size_m / 2.0;
    // Lo que ocupa el chasis hacia un lado, esté como esté.
    let reach = |d: Vec3| {
        [Vec3::X * half.x, Vec3::Y * half.y, Vec3::Z * half.z].iter().map(|a| (vt.rotation * *a).dot(d).abs()).sum::<f32>()
    };
    let body = Collider::capsule(CAPSULE_RADIUS_M, CAPSULE_SEGMENT_M);
    for d in [left, -left, -fwd, fwd] {
        let out = reach(d) + CAPSULE_RADIUS_M + 0.25;
        let from = vt.translation + Vec3::Y * 0.3;
        let Ok(dir) = Dir3::new(d) else { continue };
        if spatial.cast_ray(from, dir, out, false, &filter).is_some() {
            continue; // hay una pared u otro coche en medio
        }
        let Some(floor) = spatial.cast_ray(from + d * out + Vec3::Y * 0.5, Dir3::NEG_Y, 6.0, true, &filter) else { continue };
        let at = from + d * out + Vec3::Y * (0.5 - floor.distance + FLOAT_HEIGHT_M);
        if spatial.shape_intersections(&body, at, Quat::IDENTITY, &filter).is_empty() {
            return at;
        }
    }
    vt.translation + Vec3::Y * (reach(Vec3::Y) + FLOAT_HEIGHT_M)
}

/// F o [`BoardRequest`]: subir al vehículo más cercano (a pie) o bajar de él. El personaje se desactiva en la física
/// y se oculta mientras conduce; en los coches con habitáculo lo sienta al volante `crate::seat`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn enter_exit_vehicle(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<CameraMode>,
    spatial: SpatialQuery,
    mut driving: ResMut<Driving>,
    mut commands: Commands,
    mut traffic: Option<ResMut<Traffic>>,
    mut player: Query<(Entity, &mut Transform, &mut Visibility), With<PlayerCharacter>>,
    vehicles: Query<(Entity, &Transform, &Collider, &VehicleSpec, Option<&VehicleDamage>, Has<Wreck>, (Has<crate::cars::PoliceCar>, Has<crate::cars::Barricade>)), (With<Vehicle>, Without<PlayerCharacter>)>,
    ai_cars: Query<(Entity, &AiCar, &Transform, &Collider, Option<&crate::driving::Character>), Without<PlayerCharacter>>,
    knocked: Query<(&Collider, Option<&crate::driving::Character>), With<crate::cars::Knocked>>,
    mut cam: Query<&mut MainCamera>,
    mut notice: MessageWriter<Notice>,
    (mut crimes, mut jacked, manned): (MessageWriter<crate::crime::Crime>, MessageWriter<Carjacked>, Query<(), With<Manned>>),
    mut request: Option<ResMut<BoardRequest>>,
) {
    let asked = request.as_mut().and_then(|r| r.asked.take());
    if *mode != CameraMode::ThirdPerson || (asked.is_none() && !keys.just_pressed(KeyCode::KeyF)) {
        return;
    }
    let mut refuse = |why: &'static str, notice: &mut MessageWriter<Notice>| {
        notice.write(Notice(why.into()));
        if let Some(r) = &mut request {
            r.refused = Some(why);
        }
    };
    let Ok((pe, mut pt, mut vis)) = player.single_mut() else { return };
    if let Some(v) = driving.0 {
        let Ok((_, vt, _, spec, ..)) = vehicles.get(v) else { return };
        pt.translation = exit_spot(&spatial, v, pe, vt, spec);
        step_out(&mut commands, pe, &mut vis, &mut driving);
        notice.write(Notice("A pie".into()));
        return;
    }
    let only = match asked {
        Some(Board::Enter(e)) => Some(e),
        Some(Board::Leave) => return,
        None => None,
    };
    let gap = |t: &Transform, col: &Collider| col.distance_to_point(t.translation, t.rotation, pt.translation, true);
    let parked = vehicles.iter().map(|(e, t, col, _, dmg, wreck, (patrol, barricade))| {
        let offer = if patrol || barricade {
            Offer::Refused("El coche patrulla está cerrado")
        } else if wreck {
            Offer::Refused("Está calcinado: no arranca")
        } else if dmg.is_some_and(|d| d.health <= DEAD_ENGINE) {
            Offer::Refused("Tiene el motor destrozado: no arranca")
        } else {
            Offer::Parked(e)
        };
        (gap(t, col), *t, offer, e)
    });
    let moving = ai_cars.iter().map(|(e, c, t, col, who)| {
        let offer = if c.stealable { Offer::Traffic(e, c.sim, c.id, who.map_or_else(|| spec_for(col), |w| w.0)) } else { Offer::Refused("El coche patrulla está cerrado") };
        (gap(t, col), *t, offer, e)
    });
    // El más cercano al que se pueda subir; si no hay, se explica por qué no.
    let nearest = parked
        .chain(moving)
        .filter(|(d, .., e)| only.map_or(*d <= ENTER_RANGE_M, |o| o == *e))
        .min_by(|a, b| (matches!(a.2, Offer::Refused(_)), a.0).partial_cmp(&(matches!(b.2, Offer::Refused(_)), b.0)).unwrap_or(std::cmp::Ordering::Equal));
    let Some((_, vt, offer, _)) = nearest else {
        refuse("No hay ningún vehículo al alcance: acércate más", &mut notice);
        return;
    };
    let name = match &offer {
        Offer::Traffic(.., spec) => spec.name,
        Offer::Parked(e) => vehicles.get(*e).map_or("coche", |(_, _, _, spec, ..)| spec.name),
        Offer::Refused(_) => "",
    };
    let (v, stolen) = match offer {
        Offer::Refused(why) => {
            refuse(why, &mut notice);
            return;
        }
        Offer::Parked(e) => (e, false),
        Offer::Traffic(e, sim, id, spec) => {
            let Some(traffic) = traffic.as_deref_mut() else { return };
            if steal_car(&mut commands, traffic, e, sim, id, &vt, spec, STEAL_MAX_MS).is_none() {
                refuse("Va demasiado rápido para robarlo", &mut notice);
                return;
            }
            (e, true)
        }
    };
    if let Ok((col, who)) = knocked.get(v) {
        crate::cars::restore(&mut commands, v, who.map_or_else(|| spec_for(col), |c| c.0));
    }
    // También de los que un choque ha sacado del tráfico.
    let stolen = stolen || manned.contains(v);
    if stolen {
        jacked.write(Carjacked { car: v });
    }
    driving.0 = Some(v);
    // La cámara se coloca detrás del vehículo al subir.
    if let Ok(mut c) = cam.single_mut() {
        let f = vt.rotation * Vec3::NEG_Z;
        c.yaw = (-f.x).atan2(-f.z);
        c.pitch = -0.25;
    }
    *vis = Visibility::Hidden;
    commands.entity(pe).insert((RigidBodyDisabled, ColliderDisabled));
    if stolen {
        crimes.write(crate::crime::Crime { kind: crate::crime::CrimeKind::Theft, pos: vt.translation });
    }
    let what = if stolen { "Robado" } else { "Conduciendo" };
    let nitro = if [VehicleSpec::SCOOTER.name, VehicleSpec::TRUCK.name].contains(&name) { "" } else { "Mayús nitro, " };
    notice.write(Notice(format!("{what}: {name}. Espacio derrape, {nitro}C cámara lenta, F bajar")));
}

/// Devuelve el cuerpo al jugador: vuelve a chocar y a verse.
fn step_out(commands: &mut Commands, player: Entity, vis: &mut Visibility, driving: &mut Driving) {
    *vis = Visibility::Inherited;
    commands.entity(player).remove::<(RigidBodyDisabled, ColliderDisabled)>().insert(LinearVelocity::ZERO);
    driving.0 = None;
}

/// Lo saca alguien a la fuerza: queda junto al coche.
pub fn dragged_out(spatial: &SpatialQuery, commands: &mut Commands, (player, at, seen): (Entity, &mut Transform, &mut Visibility), (car, ct, spec): (Entity, &Transform, &VehicleSpec), driving: &mut Driving) {
    at.translation = exit_spot(spatial, car, player, ct, spec);
    step_out(commands, player, seen, driving);
}

/// Frenazo (m/s de golpe) que tira al jugador de un patinete, y vida que le quita cada m/s.
const THROWN_MS: f32 = 4.0;
const FALL_HP_PER_MS: f32 = 3.0;

/// En patinete no hay carrocería: un golpe fuerte lo tira al suelo.
pub fn thrown_off(
    spatial: SpatialQuery,
    mut commands: Commands,
    mut driving: ResMut<Driving>,
    mut player: Query<(Entity, &mut Transform, &mut Visibility), With<PlayerCharacter>>,
    rides: Query<(&Transform, &VehicleSpec, &LinearVelocity), (With<Vehicle>, Without<PlayerCharacter>)>,
    health: Option<ResMut<crate::health::PlayerHealth>>,
    mut before: Local<Option<(Entity, Vec3)>>,
    mut notice: MessageWriter<Notice>,
) {
    let Some((v, (vt, spec, vel))) = driving.0.and_then(|v| Some((v, rides.get(v).ok()?))).filter(|(_, r)| r.1.is_scooter()) else {
        *before = None;
        return;
    };
    let jolt = before.replace((v, vel.0)).filter(|b| b.0 == v).map_or(0.0, |b| (b.1 - vel.0).with_y(0.0).length());
    if jolt < THROWN_MS {
        return;
    }
    let Ok((pe, mut pt, mut vis)) = player.single_mut() else { return };
    pt.translation = exit_spot(&spatial, v, pe, vt, spec);
    step_out(&mut commands, pe, &mut vis, &mut driving);
    *before = None;
    if let Some(mut health) = health {
        // Duele, pero caerse no mata.
        health.hp = (health.hp - jolt * FALL_HP_PER_MS).max(health.hp.min(5.0));
        health.since_damage_s = 0.0;
    }
    notice.write(Notice("¡Te has caído!".into()));
}

/// Si el vehículo que se conduce arde del todo, el jugador sale de él.
pub fn leave_wreck(
    spatial: SpatialQuery,
    mut commands: Commands,
    mut driving: ResMut<Driving>,
    mut player: Query<(Entity, &mut Transform, &mut Visibility), With<PlayerCharacter>>,
    wrecks: Query<(&Transform, &VehicleSpec), (With<Wreck>, Without<PlayerCharacter>)>,
    mut notice: MessageWriter<Notice>,
) {
    let Some(v) = driving.0 else { return };
    let (Ok((vt, spec)), Ok((pe, mut pt, mut vis))) = (wrecks.get(v), player.single_mut()) else { return };
    pt.translation = exit_spot(&spatial, v, pe, vt, spec);
    step_out(&mut commands, pe, &mut vis, &mut driving);
    notice.write(Notice("El vehículo ha quedado calcinado".into()));
}

/// El vehículo que conduce el jugador se endereza solo si queda volcado y casi parado: gira sobre
/// el sitio hasta apoyar las ruedas, un poco más arriba si algo le estorba.
pub fn right_overturned(
    time: Res<Time>,
    spatial: SpatialQuery,
    driving: Res<Driving>,
    mut cars: Query<(&mut Transform, &mut LinearVelocity, &mut AngularVelocity, &VehicleSpec), With<Vehicle>>,
    mut overturned_s: Local<f32>,
    mut notice: MessageWriter<Notice>,
) {
    let Some((e, (mut t, mut lv, mut av, spec))) = driving.0.and_then(|e| Some((e, cars.get_mut(e).ok()?))) else {
        *overturned_s = 0.0;
        return;
    };
    let up = (t.rotation * Vec3::Y).y;
    *overturned_s = if up < 0.45 && lv.length() < 1.5 { *overturned_s + time.delta_secs() } else { 0.0 };
    if *overturned_s < RIGHT_AFTER_S {
        return;
    }
    *overturned_s = 0.0;
    let fwd = (t.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let rot = Quat::from_rotation_arc(Vec3::NEG_Z, fwd);
    let rot = if (rot * Vec3::Y).y > 0.99 { rot } else { Quat::from_rotation_y((-fwd.x).atan2(-fwd.z)) };
    let filter = SpatialQueryFilter::from_excluded_entities([e]);
    let floor = spatial.cast_ray(t.translation, Dir3::NEG_Y, 6.0, true, &filter).map_or(t.translation.y - spec.rest_y_m, |h| t.translation.y - h.distance);
    let body = Collider::cuboid(spec.size_m.x, spec.size_m.y, spec.size_m.z);
    let at = |lift: f32| t.translation.with_y(floor + spec.rest_y_m + 0.1 + lift);
    let lift = [0.0, 0.5, 1.0, 1.6].into_iter().find(|l| spatial.shape_intersections(&body, at(*l), rot, &filter).is_empty()).unwrap_or(2.2);
    *t = Transform::from_translation(at(lift)).with_rotation(rot);
    lv.0 = Vec3::ZERO;
    av.0 = Vec3::ZERO;
    notice.write(Notice("Vehículo enderezado".into()));
}
