//! Choques contra el tráfico. Los coches de la simulación no son cuerpos con
//! peso: chocar con uno era como dar contra un muro. Justo antes de tocarlo se
//! suelta y pasa a ser un coche físico más ligero que el que embiste, que sale
//! girando y deja seguir. Cuando nadie mira, vuelve al tráfico.

use crate::blast::{Burning, Wreck};
use crate::driving::{spec_for, steal_car, Character, StolenCar, VehicleDamage};
use crate::player::{Driving, MainCamera};
use crate::police::PoliceCar;
use crate::traffic::{unseen, AiCar, Traffic};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::vehicle::{handling::HandlingStyle, Vehicle, VehicleIntent, VehicleSpec};

/// Peso y agarre del coche golpeado respecto a los suyos. Con esto quien
/// embiste conserva unos dos tercios de su velocidad (con más peso lo clavaría).
const LIGHT: f32 = 0.3;
const LOOSE: f32 = 0.9;
/// En la conducción clásica pesa algo más que en la de ciudad y el choque se nota,
/// pero resbala más: como en el vídeo de referencia, quien embiste conserva unos dos
/// tercios de la velocidad.
const CLASSIC_LIGHT: f32 = 0.4;
const CLASSIC_LOOSE: f32 = 0.35;
/// Clásica: velocidad extra del golpeado al tocarlo, hacia delante y hacia fuera,
/// respecto a la del choque. Lo aparta en vez de llevarlo pegado al morro (propio).
const CLASSIC_SHOVE: (f32, f32) = (0.2, 0.15);
/// Tras el golpe, tiempo (s) sin despegar del suelo: volando parecería de cartón.
const HEAVY_S: f32 = 0.6;
/// Giro (rad/s) por m/s de choque y metro descentrado.
const SPIN: f32 = 0.09;
/// Velocidad de encuentro (m/s) que saca a un coche de su ruta; por debajo es
/// un roce de atasco. Una patrulla aguanta más: lleva a los agentes dentro.
const KNOCK_MS: f32 = 2.5;
const KNOCK_PATROL_MS: f32 = 8.0;
/// Tiempo parado (s) antes de volver al tráfico, si no se le ve.
const REJOIN_S: f32 = 12.0;

/// Coche del tráfico sacado de su ruta por un choque.
#[derive(Component, Debug)]
pub struct Knocked {
    sim: usize,
    /// Cota y medidas que tenía en la simulación.
    y: f32,
    size: Vec3,
    patrol: bool,
    still_s: f32,
    /// Dirección y velocidad del que viene, hasta que lo toca.
    coming: Option<Vec3>,
    /// Lo que queda de [`HEAVY_S`].
    heavy_s: f32,
}

impl Knocked {
    #[cfg(test)]
    pub fn by(coming: Vec3) -> Self {
        Self { sim: 0, y: 0.75, size: Vec3::ONE, patrol: false, still_s: 0.0, coming: Some(coming), heavy_s: 0.0 }
    }

    /// Velocidad del que lo embiste, si aún no lo ha tocado.
    pub fn blow(&self) -> Vec3 {
        self.coming.unwrap_or(Vec3::ZERO)
    }
}

/// Devuelve al coche golpeado su peso y agarre: al subirse vuelve a ser normal.
pub fn restore(commands: &mut Commands, e: Entity, spec: VehicleSpec) {
    commands.entity(e).remove::<Knocked>().insert((spec, Mass(spec.mass_kg)));
}

pub struct CrashPlugin;

impl Plugin for CrashPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, (spin_out, knock_traffic).chain()).add_systems(Update, rejoin_traffic.run_if(crate::hud::not_paused));
    }
}

/// Suelta los coches del tráfico que otro coche está a punto de tocar.
#[allow(clippy::type_complexity)]
pub fn knock_traffic(
    mut commands: Commands,
    spatial: SpatialQuery,
    traffic: Option<ResMut<Traffic>>,
    driving: Res<Driving>,
    style: Option<Res<HandlingStyle>>,
    rams: Query<(Entity, &Transform, &LinearVelocity, &VehicleSpec), With<Vehicle>>,
    targets: Query<(&AiCar, &Transform, &Collider, Option<&Character>, Has<PoliceCar>)>,
    mut crimes: MessageWriter<crate::wanted::Crime>,
) {
    let Some(mut traffic) = traffic else { return };
    let (weight, hold) = if style.is_some_and(|s| *s == HandlingStyle::Classic) { (CLASSIC_LIGHT, CLASSIC_LOOSE) } else { (LIGHT, LOOSE) };
    let mut done: Vec<Entity> = Vec::new();
    for (me, t, vel, spec) in &rams {
        let flat = vel.0.with_y(0.0);
        let speed = flat.length();
        if speed < 1.0 {
            continue;
        }
        // Unos cuatro pasos de física: da tiempo a que tenga su peso al tocarlo.
        let ahead = speed * 0.06 + 0.2;
        let shape = Collider::cuboid(spec.size_m.x + 0.15, spec.size_m.y, spec.size_m.z + 0.2);
        for e in spatial.shape_intersections(&shape, t.translation + flat / speed * ahead, t.rotation, &SpatialQueryFilter::from_excluded_entities([me])) {
            let Ok((ai, at, col, who, patrol)) = targets.get(e) else { continue };
            let Some(size) = col.shape_scaled().as_cuboid().map(|c| Vec3::from(c.half_extents) * 2.0) else { continue };
            // El autobús sí que para a cualquiera, y a un patinete, cualquier coche.
            let scooter = who.is_some_and(|w| w.0.is_scooter());
            let bus = size.z > crate::driving::BUS_HALF_M * 2.0 && !who.is_some_and(|w| w.0.is_truck());
            if bus || (spec.is_scooter() && !scooter) || done.contains(&e) {
                continue;
            }
            let sim = &traffic.0[ai.sim];
            let own = sim.index_of(ai.id as u32).map_or(0.0, |i| sim.vehicles[i].v);
            let meet = flat - at.rotation * Vec3::NEG_Z * own;
            if meet.length() < if patrol { KNOCK_PATROL_MS } else { KNOCK_MS } {
                continue;
            }
            let whole = who.map_or_else(|| spec_for(col), |c| c.0);
            // Un camión pesa lo suyo, y a un patinete no se le puede quitar más peso.
            let weight = if whole.is_truck() || scooter { 1.0 } else { weight };
            let light = VehicleSpec { mass_kg: whole.mass_kg * weight, grip: whole.grip * hold, ..whole };
            let knocked = Knocked { sim: ai.sim, y: ai.y, size, patrol, still_s: 0.0, coming: Some(meet), heavy_s: 0.0 };
            if steal_car(&mut commands, &mut traffic, e, ai.sim, ai.id, at, light, f32::INFINITY).is_none() {
                continue;
            }
            commands.entity(e).remove::<PoliceCar>().insert((knocked, VehicleIntent { brake: true, ..default() }));
            done.push(e);
            if driving.0 == Some(me) && speed > 7.0 {
                crimes.write(crate::wanted::Crime { kind: crate::wanted::CrimeKind::Collision, pos: t.translation });
            }
        }
    }
}

/// Al tocarlo, el golpeado gira según lo descentrado del golpe, sin levantarse.
/// La física sola lo empuja de lado sin apenas girarlo.
#[allow(clippy::type_complexity)]
pub fn spin_out(
    time: Res<Time>,
    style: Option<Res<HandlingStyle>>,
    mut hits: MessageReader<CollisionStart>,
    mut cars: Query<(&mut Knocked, &Transform, &mut LinearVelocity, &mut AngularVelocity)>,
    others: Query<&Transform, With<Vehicle>>,
) {
    let classic = style.is_some_and(|s| *s == HandlingStyle::Classic);
    for hit in hits.read() {
        for (e, other) in [(hit.collider1, hit.collider2), (hit.collider2, hit.collider1)] {
            let (Ok((mut k, t, mut lv, mut av)), Ok(o)) = (cars.get_mut(e), others.get(other)) else { continue };
            let Some(meet) = k.coming.take() else { continue };
            // El golpe cae a medio camino entre los dos centros.
            let lever = ((o.translation - t.translation) * 0.5).cross(meet.normalize_or_zero()).y;
            av.0.y += lever * meet.length() * SPIN;
            k.heavy_s = HEAVY_S;
            if classic {
                let out = meet.with_y(0.0).cross(Vec3::Y).normalize_or_zero();
                let side = if (t.translation - o.translation).dot(out) < 0.0 { -1.0 } else { 1.0 };
                lv.0 += meet * CLASSIC_SHOVE.0 + out * side * meet.length() * CLASSIC_SHOVE.1;
            }
        }
    }
    for (mut k, t, mut lv, mut av) in &mut cars {
        if k.heavy_s > 0.0 {
            k.heavy_s -= time.delta_secs();
            lv.0.y = lv.0.y.min(0.0);
            // Gira sobre sí mismo, pero no cabecea.
            let up = t.rotation * Vec3::Y;
            let spin = up * av.0.dot(up);
            av.0 = spin + (av.0 - spin) * 0.7;
        }
    }
}

/// El que lleva un rato parado y no se ve vuelve a circular, ya arreglado; así
/// las calles ni se vacían ni se llenan de coches cruzados.
#[allow(clippy::type_complexity)]
pub fn rejoin_traffic(
    time: Res<Time>,
    mut commands: Commands,
    traffic: Option<ResMut<Traffic>>,
    driving: Res<Driving>,
    cam: Query<&Transform, With<MainCamera>>,
    mut cars: Query<(Entity, &mut Knocked, &Transform, &LinearVelocity, &VehicleDamage, &StolenCar, Option<&Character>), (Without<Wreck>, Without<Burning>)>,
    mut parts: Query<&mut Transform, (Without<Knocked>, Without<MainCamera>)>,
    children: Query<&Children>,
    bent: Query<&crate::dents::OwnMesh>,
) {
    let (Some(mut traffic), Ok(cam)) = (traffic, cam.single()) else { return };
    for (e, mut k, t, vel, dmg, stolen, who) in &mut cars {
        k.still_s = if vel.0.length() < 0.4 { k.still_s + time.delta_secs() } else { 0.0 };
        if k.still_s < REJOIN_S || driving.0 == Some(e) || !unseen(cam, t.translation) {
            continue;
        }
        // La patrulla la repone la policía.
        if k.patrol {
            commands.entity(e).despawn();
            continue;
        }
        let sim = &mut traffic.0[k.sim];
        let first = sim.graph.lanes[0].id;
        let id = sim.add_vehicle(first, 0.0, k.size.z, k.size.x, who.map_or(f32::INFINITY, |w| crate::traffic::cruise(&w.0)));
        if !sim.relocate(id, [cam.translation.x, cam.translation.z], 70.0) {
            sim.remove(id);
            k.still_s = REJOIN_S - 2.0;
            continue;
        }
        let Some(i) = sim.index_of(id) else { continue };
        let ((c, d), lane) = (sim.pose(&sim.vehicles[i]), sim.graph.lane(sim.vehicles[i].lane));
        for (part, orig) in &dmg.parts {
            if let Ok(mut p) = parts.get_mut(*part) {
                *p = orig.with_translation(orig.translation + Vec3::Y * stolen.0);
            }
        }
        for part in children.iter_descendants(e) {
            if let Ok(own) = bent.get(part) {
                commands.entity(part).insert(Mesh3d(own.0.clone())).remove::<crate::dents::OwnMesh>();
            }
        }
        commands
            .entity(e)
            .remove::<crate::dents::Dents>()
            .remove::<(Vehicle, VehicleIntent, VehicleSpec, VehicleDamage, StolenCar, Knocked)>()
            .remove::<(Mass, CenterOfMass, AngularDamping, CollisionEventsEnabled, SleepingDisabled)>()
            .insert((
                AiCar { sim: k.sim, id: id as usize, y: k.y, stealable: true },
                RigidBody::Kinematic,
                Collider::cuboid(k.size.x, k.size.y, k.size.z),
                LinearVelocity::ZERO,
                AngularVelocity::ZERO,
                crate::traffic::ride(lane, c, d, k.y),
            ));
    }
}
