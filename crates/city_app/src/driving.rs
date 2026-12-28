//! Conducir de verdad (MVP GTA punto 1, 2026-12-20): robar coches del
//! tráfico con F, atropellos con reacción de los peatones y daño del
//! vehículo (humo, deformación simple y pérdida de potencia).
//!
//! - **Robo**: un coche IA (`traffic::AiCar` robable: ni bus ni patrulla) se
//!   retira de su simulación IDM y la misma entidad pasa a cuerpo dinámico
//!   con la física de `city_physics::vehicle`, conservando posición, rumbo y
//!   velocidad. Al bajar queda aparcado como coche físico y se puede volver
//!   a subir con F. Los demás coches IA lo tratan como obstáculo.
//! - **Atropello**: si el coche conducido toca a un peatón (del distrito,
//!   policía a pie o multitud Rocketbox de la plaza) a más de
//!   [`RUNOVER_MIN_MS`], sale despedido, queda tendido unos segundos, se
//!   levanta y huye corriendo. A velocidad, los peatones que van a ser
//!   arrollados se apartan antes (susto).
//! - **Daño**: cada choque resta salud según la velocidad que hace perder
//!   (rozar un muro apenas daña); con salud
//!   baja sale humo del capó (oscuro y con llamas si está muy tocado), la
//!   carrocería se deforma por etapas y el motor pierde potencia.
//!
//! Depuración declarada: `OC_DRIVE_DEMO=1` roba el coche robable más
//! cercano al jugador al arrancar y lo conduce con un piloto automático que
//! sigue el carril (con un derrape con freno de mano a mitad de secuencia y
//! daño forzado al final para fotografiar el humo). Sirve para las capturas
//! con `OC_SCREENSHOT`/`OC_SHOT_TIME`; no es jugabilidad.

use crate::dents::{Dent, Dents};
use crate::pedestrian::{Pedestrian, HALF_HEIGHT};
use crate::player::{Driving, Notice};
use crate::rocketbox::RocketboxPed;
use crate::traffic::{AiCar, Traffic};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_sim::traffic::VEHICLE_LENGTH_M;
use city_physics::vehicle::{Vehicle, VehicleIntent, VehicleSpec};
use city_render::breakable::Vida;
use city_render::car_models::{Dentable, RealCar};
use city_render::destruction::Puff;

/// Velocidad mínima (m/s) para atropellar; por debajo el peatón se aparta.
pub const RUNOVER_MIN_MS: f32 = 2.5;
/// Velocidad (m/s) a la que los peatones de delante se apartan asustados.
const SCARE_MIN_MS: f32 = 6.0;
/// Impacto mínimo (m/s) que daña la carrocería.
const DAMAGE_MIN_MS: f32 = 3.5;
/// Salud que quita cada m/s perdido de golpe: de frente a 100 km/h, algo más de un cuarto.
const DAMAGE_PER_MS: f32 = 0.012;
/// Los choques abollan pero no matan el coche: de aquí no bajan la salud. Para
/// destrozarlo hacen falta balas, fuego o explosiones.
const CRASH_FLOOR: f32 = 0.2;
/// Tiempo (s) tras un contacto en el que un frenazo brusco cuenta como choque.
const HIT_WINDOW_S: f32 = 0.12;

/// Coche robado del tráfico: ya es físico y no vuelve a la simulación IA.
/// Guarda lo que hay que bajar sus piezas visuales (m): el chasis físico
/// reposa más alto que el origen que usaba el tráfico.
#[derive(Component, Debug)]
pub struct StolenCar(pub f32);

/// Salud del vehículo [0, 1] y estado del daño visible.
#[derive(Component, Debug)]
pub struct VehicleDamage {
    pub health: f32,
    /// Etapa de deformación deseada (0 = intacto) y la ya aplicada.
    stage: u8,
    applied_stage: u8,
    /// Velocidad del fotograma anterior: el impacto se mide antes de que el
    /// solver la frene.
    prev_vel: Vec3,
    /// Tiempo (s) que queda atendiendo al último contacto.
    hit_s: f32,
    smoke_in: f32,
    /// Calcinado y ya frío: no echa más humo.
    pub burnt_out: bool,
    /// Blindaje del taller: parte de cada golpe que no llega al coche [0, 1).
    pub armour: f32,
    /// Transformaciones originales de las piezas visuales (deformación).
    pub parts: Vec<(Entity, Transform)>,
    captured: bool,
}

impl Default for VehicleDamage {
    fn default() -> Self {
        Self { health: 1.0, stage: 0, applied_stage: 0, prev_vel: Vec3::ZERO, hit_s: 0.0, smoke_in: 0.0, burnt_out: false, armour: 0.0, parts: Vec::new(), captured: false }
    }
}

impl VehicleDamage {
    /// Quita salud (parte de 1) y pide la deformación que toque.
    pub fn hurt(&mut self, loss: f32) {
        self.health = (self.health - loss * (1.0 - self.armour)).clamp(0.0, 1.0);
        self.stage = self.stage.max(damage_stage(self.health));
    }

    /// Como salió de fábrica; la chapa hundida la arregla [`crate::dents::unbend`].
    pub fn repair(&mut self) {
        (self.health, self.stage, self.hit_s) = (1.0, 0, 0.0);
    }

    /// Salud guardada de una partida.
    pub fn at(health: f32) -> Self {
        let health = health.clamp(0.0, 1.0);
        Self { health, stage: damage_stage(health), ..default() }
    }
}

/// Peatón atropellado: vuelo, tendido y recuperación.
#[derive(Component, Debug)]
pub struct KnockedDown {
    vel: Vec3,
    /// Tiempo tendido que queda (s) una vez en el suelo.
    down_s: f32,
    airborne: bool,
    /// Cota del centro al caminar (para levantarse a la misma altura).
    base_y: f32,
    /// Cota del origen una vez tendido.
    floor_y: f32,
    start: Vec3,
    spin: f32,
    /// Ya ha dejado su mancha.
    bled: bool,
    /// Tiempo desde que cayó (s), y dónde tiene el pecho.
    since_s: f32,
    chest: Option<Vec3>,
    /// Veces que otro golpe lo ha vuelto a lanzar.
    pushes: u32,
}

impl KnockedDown {
    /// Despedido por una explosión o una bala. `feet_origin`: el origen del
    /// modelo está en los pies (multitud de la plaza) y no en el centro.
    pub fn thrown(t: &Transform, vel: Vec3, feet_origin: bool) -> Self {
        Self {
            vel,
            down_s: 3.5,
            airborne: true,
            base_y: t.translation.y,
            floor_y: lying_y(t.translation.y, feet_origin),
            start: t.translation,
            spin: 5.0,
            bled: false,
            since_s: 0.0,
            chest: None,
            pushes: 0,
        }
    }

    /// Cuántas veces lo han lanzado y a qué velocidad va (`crate::ragdoll`).
    pub fn push(&self) -> (u32, Vec3) {
        (self.pushes, self.vel)
    }

    /// El cuerpo articulado dice dónde ha quedado el pecho.
    pub fn carried(&mut self, chest: Vec3) {
        self.chest = Some(chest);
    }

    /// Dónde tiene el pecho, si ya cae como un cuerpo articulado.
    pub fn chest(&self) -> Option<Vec3> {
        self.chest
    }

    /// Se levanta enseguida.
    pub fn briefly(mut self) -> Self {
        self.down_s = 1.1;
        self
    }

    pub fn landed(&self) -> bool {
        !self.airborne
    }

    /// Cota del suelo bajo el cuerpo.
    pub fn ground_y(&self) -> f32 {
        self.floor_y - 0.15
    }

    /// Lo que ha subido o bajado el suelo de la calle desde donde cayó.
    pub fn climbed(&self, at: Vec3) -> f32 {
        crate::city::ground(at) - crate::city::ground(self.start)
    }

    /// Otro golpe estando ya caído: tarda más en levantarse y, si es fuerte
    /// (una explosión), vuelve a salir despedido.
    pub fn again(&mut self, vel: Vec3) {
        self.down_s = self.down_s.max(3.5);
        if !self.airborne && vel.length() > 2.5 {
            self.vel = vel;
            self.airborne = true;
            self.pushes += 1;
        }
    }
}

/// Cota del origen con el cuerpo tendido en el suelo.
fn lying_y(base_y: f32, feet_origin: bool) -> f32 {
    base_y + 0.15 - if feet_origin { 0.0 } else { HALF_HEIGHT }
}

/// Mancha bajo un muerto; se limita el número total.
#[derive(Component)]
struct BloodStain;
const MAX_STAINS: usize = 30;
/// Lo que tarda en caer del todo y empezar a sangrar (s).
const BLEED_S: f32 = 1.6;

/// Peatón huyendo tras el susto/atropello: restaura su velocidad al acabar.
#[derive(Component, Debug)]
struct Fleeing {
    t: f32,
    orig_speed: f32,
}

/// Inmunidad breve tras levantarse, para no encadenar atropellos.
#[derive(Component, Debug)]
struct HitCooldown(f32);

pub struct DrivingPlugin;

impl Plugin for DrivingPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Notice>()
            .add_systems(
                Update,
                (capture_parts, impact_damage, deform, cars_hit_people, scare_people, knocked_down, fleeing, smoke, tyre_smoke).chain().run_if(crate::hud::not_paused),
            )
            .add_systems(PostUpdate, drive_demo.run_if(crate::hud::not_paused));
    }
}

/// Carácter del coche al conducirlo; sin él, se deduce por su tamaño.
#[derive(Component, Debug, Clone, Copy)]
pub struct Character(pub VehicleSpec);

/// Medio largo (m) desde el que es un autobús o el tren; el furgón más largo mide 7,5 m.
pub const BUS_HALF_M: f32 = 4.5;

/// Medidas físicas de un vehículo del tráfico, por su caja de choque.
pub fn spec_for(col: &Collider) -> VehicleSpec {
    match col.shape_scaled().as_cuboid().map(|c| c.half_extents) {
        Some(h) if h.z > BUS_HALF_M => VehicleSpec::BUS,
        // La caja de los coches sin modelo es algo más larga que ellos.
        Some(h) if h.z * 2.0 != VEHICLE_LENGTH_M => VehicleSpec::CAR.sized(h.x * 2.0, h.z * 2.0),
        _ => VehicleSpec::CAR,
    }
}

/// Potencia del motor según la salud: los golpes apenas la bajan; destrozado, nada.
fn power_for(health: f32) -> f32 {
    match health {
        h if h <= 0.05 => 0.0,
        h if h < 0.3 => 0.85,
        _ => 1.0,
    }
}

/// Convierte un coche IA en coche físico conducible. Devuelve su velocidad
/// en la simulación (m/s), o `None` si ya no estaba en ella o va más rápido
/// que `max_speed` (no se puede robar en marcha).
pub fn steal_car(
    commands: &mut Commands,
    traffic: &mut Traffic,
    e: Entity,
    sim_idx: usize,
    id: usize,
    t: &Transform,
    spec: VehicleSpec,
    max_speed: f32,
) -> Option<f32> {
    let sim = &mut traffic.0[sim_idx];
    let i = sim.index_of(id as u32)?;
    let v = sim.vehicles[i].v;
    if v > max_speed {
        return None;
    }
    let pose = sim.pose(&sim.vehicles[i]);
    let d = pose.1;
    sim.remove(id as u32);
    // Lo que hay del suelo a su origen, medido como lo pone el tráfico ([`crate::traffic::ride`]).
    let y = t.translation.y - crate::city::parked(t.translation, t.rotation * Vec3::NEG_Z, 0.0, crate::city::AXLE_M).translation.y;
    let nt = t.with_translation(t.translation + Vec3::Y * (spec.rest_y_m - y));
    commands.entity(e).insert((
        StolenCar(spec.rest_y_m - y),
        VehicleDamage::default(),
        spec.body(),
        LinearVelocity(Vec3::new(d[0], 0.0, d[1]) * v),
        nt,
    ));
    commands.entity(e).remove::<AiCar>();
    Some(v)
}

/// Baja las piezas visuales tras el robo (ver [`steal_car`]). Se hace en un
/// sistema porque las piezas son hijos y hay que tocar sus transformaciones.
fn capture_parts(
    mut cars: Query<(Entity, &mut VehicleDamage, Option<&Children>), Added<VehicleDamage>>,
    mut transforms: Query<&mut Transform>,
    stolen: Query<&StolenCar>,
) {
    for (e, mut dmg, children) in &mut cars {
        if dmg.captured {
            continue;
        }
        dmg.captured = true;
        let Some(children) = children else { continue };
        for &child in children {
            if let Ok(mut t) = transforms.get_mut(child) {
                if let Ok(s) = stolen.get(e) {
                    t.translation.y -= s.0;
                }
                dmg.parts.push((child, *t));
            }
        }
    }
}

/// Etapa de deformación según la salud.
fn damage_stage(health: f32) -> u8 {
    match health {
        h if h > 0.8 => 0,
        h if h > 0.55 => 1,
        h if h > 0.3 => 2,
        _ => 3,
    }
}

/// Deforma las piezas: morro hundido, cabina torcida y carrocería acortada,
/// según la etapa. Simple y visible, sin tocar el colisionador.
fn apply_deformation(dmg: &VehicleDamage, transforms: &mut Query<&mut Transform, Without<Dentable>>) {
    let dent = dmg.stage as f32 / 3.0;
    for (child, orig) in &dmg.parts {
        let Ok(mut t) = transforms.get_mut(*child) else { continue };
        *t = *orig;
        if orig.translation.z < -1.2 {
            // Morro y faros: se hunden hacia el habitáculo y cabecean.
            t.translation.z += dent * 0.38;
            t.translation.y -= dent * 0.10;
            t.rotation *= Quat::from_rotation_x(dent * 0.14);
        } else if orig.translation.y > 0.25 {
            // Cabina/techo: se tuerce y baja.
            t.rotation *= Quat::from_rotation_z(dent * 0.07);
            t.translation.y -= dent * 0.09;
            t.translation.x += dent * 0.06;
        } else if orig.translation.y > -0.3 {
            // Carrocería: se acorta y se aplasta un poco.
            t.scale.z = orig.scale.z * (1.0 - dent * 0.07);
            t.scale.y = orig.scale.y * (1.0 - dent * 0.12);
        }
    }
}

/// Daño por impactos del chasis contra lo que sea (paredes, coches IA,
/// bordillos duros). El peatón no tiene colisionador: eso es `cars_hit_people`.
fn impact_damage(
    time: Res<Time>,
    mut hits: MessageReader<CollisionStart>,
    mut notice: MessageWriter<Notice>,
    driving: Res<Driving>,
    ai_cars: Query<(), With<AiCar>>,
    mut crimes: MessageWriter<crate::wanted::Crime>,
    mut commands: Commands,
    mut cars: Query<(Entity, &Transform, &mut VehicleDamage, &mut Vehicle, &LinearVelocity, &VehicleSpec)>,
    mut dents: Query<&mut Dents>,
) {
    for hit in hits.read() {
        for (e, other) in [(hit.collider1, hit.collider2), (hit.collider2, hit.collider1)] {
            let Ok((_, t, mut dmg, ..)) = cars.get_mut(e) else { continue };
            // Choque fuerte contra un coche del tráfico conduciendo: delito.
            if driving.0 == Some(e) && ai_cars.contains(other) && dmg.prev_vel.with_y(0.0).length() > 7.0 {
                crimes.write(crate::wanted::Crime { kind: crate::wanted::CrimeKind::Collision, pos: t.translation });
            }
            dmg.hit_s = HIT_WINDOW_S;
        }
    }
    for (e, t, mut dmg, mut vehicle, vel, spec) in &mut cars {
        // El contacto puede avisar un paso antes de frenar el coche: se mira
        // durante un momento cuánta velocidad quita de golpe.
        let impact = (dmg.prev_vel - vel.0).with_y(0.0).length();
        if dmg.hit_s > 0.0 && impact > DAMAGE_MIN_MS {
            let before = dmg.stage;
            let left = (dmg.health - CRASH_FLOOR).max(0.0);
            let loss = ((impact - DAMAGE_MIN_MS) * DAMAGE_PER_MS).min(left);
            dmg.hurt(loss);
            // Un patinete no tiene chapa que hundir.
            if loss > 0.01 && !spec.is_scooter() {
                let new = crash_dent(t, spec, dmg.prev_vel - vel.0, loss);
                match dents.get_mut(e) {
                    Ok(mut d) => d.0.push(new),
                    Err(_) => {
                        commands.entity(e).insert(Dents(vec![new]));
                    }
                }
            }
            sparks(&mut commands, t, spec, dmg.prev_vel, vel.0);
            if dmg.stage > before {
                notice.write(Notice(match dmg.stage {
                    1 => "Golpe: carrocería tocada".into(),
                    2 => "Golpe fuerte: sale humo del capó".into(),
                    _ => "Coche muy tocado, pero aún corre".into(),
                }));
            }
        }
        dmg.hit_s = (dmg.hit_s - time.delta_secs()).max(0.0);
        // Velocidad de este fotograma: será la «previa» del próximo impacto.
        dmg.prev_vel = vel.0;
        vehicle.power = power_for(dmg.health);
    }
}

/// Hundimiento de un choque: en el lado que se ha llevado el golpe.
fn crash_dent(t: &Transform, spec: &VehicleSpec, push: Vec3, loss: f32) -> Dent {
    let half = spec.size_m / 2.0;
    let side = (t.rotation.inverse() * push).with_y(0.0).normalize_or(Vec3::NEG_Z);
    Dent {
        at: t.transform_point(Vec3::new(side.x * half.x, 0.0, side.z * half.z)),
        inward: t.rotation * -side,
        depth: (0.06 + loss * 1.2).min(0.34),
        radius: 1.0,
        folds: 0.24,
    }
}

/// Chispas en el lado del golpe: saltan hacia donde iba el coche.
fn sparks(commands: &mut Commands, t: &Transform, spec: &VehicleSpec, before: Vec3, after: Vec3) {
    let push = t.rotation.inverse() * (before - after);
    let half = spec.size_m / 2.0;
    let side = push.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let at = t.transform_point(Vec3::new(side.x * half.x, 0.0, side.z * half.z));
    let n = (push.length() * 1.6).clamp(8.0, 26.0) as u32;
    for i in 0..n {
        let r = |k: u32| {
            let h = (i * 31 + k).wrapping_mul(0x9e37_79b9) ^ (at.x * 97.0) as i32 as u32;
            (h.wrapping_mul(0x85eb_ca6b) >> 8) as f32 / (1 << 24) as f32
        };
        let vel = before * (0.5 + 0.5 * r(1)) + Vec3::new(r(2) - 0.5, r(3) * 0.9, r(4) - 0.5) * 9.0;
        let mut p = Puff::new(vel, 0.018 + 0.022 * r(5), 0.0, 0.2 + 0.3 * r(6), [1.0, 0.72, 0.32], 1.0);
        p.additive = true;
        p.rise = -9.0;
        p.drag = 0.8;
        p.seed = i;
        commands.spawn((p, Transform::from_translation(at), Visibility::default()));
    }
}

/// Aplica la deformación cuando la etapa deseada cambia (impactos o demo).
fn deform(mut cars: Query<&mut VehicleDamage>, mut transforms: Query<&mut Transform, Without<Dentable>>) {
    for mut dmg in &mut cars {
        if dmg.stage != dmg.applied_stage && dmg.captured {
            let snapshot = VehicleDamage {
                stage: dmg.stage,
                parts: dmg.parts.clone(),
                ..VehicleDamage::default()
            };
            apply_deformation(&snapshot, &mut transforms);
            dmg.applied_stage = dmg.stage;
        }
    }
}

/// Humo del capó según la salud; llamas si está destrozado.
fn smoke(
    time: Res<Time>,
    mut commands: Commands,
    mut cars: Query<(&Transform, &LinearVelocity, &mut VehicleDamage, Option<&Collider>)>,
) {
    let dt = time.delta_secs();
    for (t, vel, mut dmg, col) in &mut cars {
        if dmg.health > 0.45 || dmg.burnt_out {
            continue;
        }
        dmg.smoke_in -= dt;
        if dmg.smoke_in > 0.0 {
            continue;
        }
        dmg.smoke_in = if dmg.health < 0.3 { 0.05 } else { 0.11 };
        // En un autobús o el tren sale a lo largo, por ventanas y techo.
        let half = col.and_then(|c| c.shape_scaled().as_cuboid().map(|c| c.half_extents)).filter(|h| h.z > BUS_HALF_M);
        let hood = match half {
            Some(h) => {
                let r = |k: f32| ((time.elapsed_secs() * 61.7 + t.translation.z * 3.1) * k).sin();
                t.translation + t.rotation * Vec3::new(r(1.7) * h.x * 0.9, h.y * (0.55 + 0.4 * r(2.9)), r(1.0) * h.z * 0.8)
            }
            // Pegado a la chapa del capó, también en cuesta o volcado.
            None => t.transform_point(Vec3::new(0.0, 0.10, -0.71 * col.and_then(|c| Some(c.shape_scaled().as_cuboid()?.half_extents.z)).unwrap_or(2.1))),
        };
        let big = if half.is_some() { 1.9 } else { 1.0 };
        let dark = 1.0 - dmg.health;
        let grey = 0.55 - dark * 0.4;
        let mut puff = Puff::new(
            // Se queda algo atrás: sube por encima del techo y se ve al conducir.
            vel.0 * 0.96 + Vec3::Y * (1.6 + dark),
            (0.3 + dark * 0.18) * big,
            1.15 * big,
            1.2,
            [grey, grey, grey * 1.02],
            // Solo tocado es un hilo de humo: no debe tapar la calle.
            if dmg.health < 0.18 { 0.34 } else { 0.16 },
        );
        puff.drag = 0.25;
        puff.rise = 1.6;
        puff.seed = (time.elapsed_secs() * 977.0) as u32 ^ (hood.x * 131.0) as u32;
        commands.spawn((puff, Transform::from_translation(hood), Visibility::default()));
        if dmg.health < 0.18 {
            let mut flame = Puff::new(
                // Va con el coche: si no, el fuego se queda atrás flotando.
                vel.0 * 0.93 + Vec3::Y * 1.9,
                0.28 * big,
                0.8 * big,
                0.45,
                [1.0, 0.5, 0.14],
                0.85,
            );
            flame.additive = true;
            flame.drag = 0.3;
            flame.seed = puff.seed ^ 0x5eed;
            commands.spawn((flame, Transform::from_translation(hood), Visibility::default()));
        }
    }
}

/// Humo de las ruedas traseras al derrapar o quemar goma.
fn tyre_smoke(time: Res<Time>, mut commands: Commands, mut wait: Local<f32>, cars: Query<(&Transform, &LinearVelocity, &Vehicle, &VehicleSpec)>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.05;
    for (t, vel, v, spec) in &cars {
        if !v.skidding {
            continue;
        }
        for (i, anchor) in spec.anchors.iter().enumerate().skip(2).filter(|(i, _)| v.grounded[*i]) {
            let at = t.translation + t.rotation * (*anchor - Vec3::Y * (spec.rest_y_m + anchor.y - 0.12));
            let mut puff = Puff::new(vel.0 * 0.18 + Vec3::Y * 0.5, 0.28, 1.7, 0.9, [0.95, 0.95, 0.96], 0.16 + 0.16 * v.drift);
            puff.rise = 0.5;
            puff.seed = (time.elapsed_secs() * 811.0) as u32 ^ (i as u32 * 7919);
            commands.spawn((puff, Transform::from_translation(at), Visibility::default()));
        }
    }
}

/// ¿Está el peatón dentro de la caja del coche (en planta)?
pub fn car_hits_ped(car_pos: Vec3, car_rot: Quat, ped_pos: Vec3) -> bool {
    in_car_box(car_pos, car_rot, ped_pos, Vec2::new(1.15, 2.45))
}

/// `half`: medio ancho y medio largo, con el grosor de la persona incluido.
fn in_car_box(car_pos: Vec3, car_rot: Quat, ped_pos: Vec3, half: Vec2) -> bool {
    let local = car_rot.inverse() * (ped_pos - car_pos);
    local.x.abs() < half.x && local.z.abs() < half.y && local.y.abs() < 1.6
}

/// Un coche en marcha, para los atropellos.
struct Mover {
    at: Vec3,
    rot: Quat,
    vel: Vec3,
    half: Vec2,
    driven: bool,
    /// Del tráfico: solo atropella con el morro (los peatones pasan rozando).
    ai: bool,
}

/// Atropella cualquier coche en marcha: el conducido, uno lanzado por una
/// explosión o del tráfico. Quita vida según la velocidad.
#[allow(clippy::type_complexity)]
fn cars_hit_people(
    time: Res<Time>,
    mut commands: Commands,
    driving: Res<Driving>,
    mut cars: Query<(Entity, &Transform, &mut LinearVelocity, &Collider, Has<AiCar>, Option<&mut VehicleDamage>), Or<(With<Vehicle>, With<AiCar>)>>,
    mut peds: Query<
        (Entity, &Transform, Option<&mut Pedestrian>, &mut Vida, Option<&mut KnockedDown>, Has<HitCooldown>, Has<crate::police::Police>),
        (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<Vehicle>, Without<AiCar>),
    >,
    mut before: Local<std::collections::HashMap<Entity, Vec3>>,
    mut notice: MessageWriter<Notice>,
    mut crimes: MessageWriter<crate::wanted::Crime>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut movers: Vec<(Entity, Mover)> = Vec::new();
    for (e, t, lv, col, ai, _) in &cars {
        // Los del tráfico se mueven por posición: su velocidad se deduce.
        let vel = if ai {
            before.insert(e, t.translation).map_or(Vec3::ZERO, |p| t.translation - p) / dt
        } else {
            lv.0
        }
        .with_y(0.0);
        let speed = vel.length();
        // Más de 40 m/s en el tráfico es un salto de sitio, no velocidad.
        if speed < RUNOVER_MIN_MS || (ai && speed > 40.0) {
            continue;
        }
        let half = col.shape_scaled().as_cuboid().map_or(Vec2::new(0.9, 2.2), |c| Vec2::new(c.half_extents.x, c.half_extents.z))
            // Al peatón se le aparta del coche a esa distancia (`capsule_push`):
            // el morro tiene que llegar antes, o lo empujaría sin atropellarlo.
            + Vec2::new(0.25, if ai { 0.25 } else { crate::pedestrian::VEHICLE_CLEARANCE_M + 0.2 });
        movers.push((e, Mover { at: t.translation, rot: t.rotation, vel, half, driven: driving.0 == Some(e), ai }));
    }
    before.retain(|e, _| cars.contains(*e));
    let mut slowed: Vec<(Entity, f32)> = Vec::new();
    for (e, t, mut ped, mut vida, down, spared, police) in &mut peds {
        if ped.as_ref().is_some_and(|p| !p.placed) {
            continue;
        }
        for (ce, m) in &movers {
            if m.at.distance_squared(t.translation) > 81.0 || !in_car_box(m.at, m.rot, t.translation.with_y(t.translation.y.max(m.at.y - 1.0)), m.half) {
                continue;
            }
            let speed = m.vel.length();
            // Ya caído y debajo del coche: lo pisa.
            if let Some(kd) = &down {
                if !kd.airborne {
                    vida.hp -= 90.0 * dt;
                }
                continue;
            }
            let to_ped = t.translation - m.at;
            let side = to_ped.dot(m.rot * Vec3::X);
            let nose = (m.rot.inverse() * to_ped).z < -m.half.y * 0.6;
            if spared || (m.ai && !(nose && speed > 3.5)) {
                continue;
            }
            vida.hp -= crate::people::car_damage(speed);
            // Despedido en el sentido de la marcha, con algo de lateral.
            let mut kd = KnockedDown::thrown(t, m.vel * 0.72 + (m.rot * Vec3::X) * side.signum() * 1.2 + Vec3::Y * (2.6 + speed * 0.16), ped.is_none());
            kd.spin = if side >= 0.0 { 5.0 } else { -5.0 };
            commands.entity(e).insert(kd);
            if let Some(ped) = &mut ped {
                ped.witness = None;
            }
            slowed.push((*ce, speed));
            if m.driven {
                notice.write(Notice(if vida.hp <= 0.0 { "¡Atropello mortal!" } else { "¡Atropello!" }.into()));
                crimes.write(crate::wanted::Crime {
                    kind: if police { crate::wanted::CrimeKind::RunOverPolice } else { crate::wanted::CrimeKind::RunOver },
                    pos: t.translation,
                });
            }
            break;
        }
    }
    // El golpe frena un poco el coche y le abolla el morro.
    for (e, speed) in slowed {
        if let Ok((_, _, mut lv, _, ai, dmg)) = cars.get_mut(e) && !ai {
            lv.0 *= 0.94;
            if let Some(mut dmg) = dmg {
                dmg.hurt(speed * 0.002);
            }
        }
    }
}

/// Sustos: los peatones se apartan del coche conducido.
#[allow(clippy::too_many_arguments)]
fn scare_people(
    mut commands: Commands,
    driving: Res<Driving>,
    cars: Query<(&Transform, &LinearVelocity), With<Vehicle>>,
    mut peds: Query<
        (
            Entity,
            &mut Transform,
            Option<&mut Pedestrian>,
            Option<&mut RocketboxPed>,
            Option<&Fleeing>,
        ),
        (
            Or<(With<Pedestrian>, With<RocketboxPed>)>,
            Without<Vehicle>,
            Without<KnockedDown>,
            Without<HitCooldown>,
        ),
    >,
) {
    let Some(car_e) = driving.0 else { return };
    let Ok((ct, vel)) = cars.get(car_e) else { return };
    let speed = vel.0.with_y(0.0).length();
    if speed < RUNOVER_MIN_MS {
        return;
    }
    let fwd = ct.rotation * Vec3::NEG_Z;
    for (e, mut t, ped, crowd, fleeing) in &mut peds {
        if ped.as_ref().is_some_and(|p| !p.placed) {
            continue;
        }
        let to_ped = t.translation - ct.translation;
        if to_ped.with_y(0.0).length() > 9.0 {
            continue;
        }
        if car_hits_ped(ct.translation, ct.rotation, t.translation) {
            continue; // eso es `cars_hit_people`
        }
        // Susto: peatón justo delante de un coche rápido se aparta.
        let local = ct.rotation.inverse() * to_ped;
        if speed > SCARE_MIN_MS && local.z < -2.45 && local.z > -8.0 && local.x.abs() < 2.0 {
            let away = (ct.rotation * Vec3::X) * if local.x >= 0.0 { 1.0 } else { -1.0 };
            if let Some(mut crowd) = crowd {
                if crowd.flee.length() < 0.5 {
                    crowd.flee = away * 2.6;
                }
            } else if let Some(mut ped) = ped {
                let from = [t.translation.x, t.translation.y - HALF_HEIGHT, t.translation.z];
                let to = t.translation + away * 5.0;
                ped.route = vec![from, [to.x, from[1], to.z]];
                ped.doors.clear();
                ped.parcels.clear();
                ped.next = 1;
                ped.pending = false;
                ped.witness = None;
                if fleeing.is_none() {
                    commands.entity(e).insert(Fleeing { t: 5.0, orig_speed: ped.speed });
                }
                ped.speed = 3.4;
            }
            let _ = fwd;
            t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, away.with_y(0.0).normalize_or_zero());
        }
    }
}

/// Vuelo y tendido del atropellado; al levantarse huye del coche.
fn knocked_down(
    time: Res<Time>,
    mut commands: Commands,
    driving: Res<Driving>,
    cars: Query<&Transform, With<Vehicle>>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<KnockedDown>)>,
    spatial: Option<avian3d::prelude::SpatialQuery>,
    walls: Query<&RigidBody>,
    stains: Query<Entity, With<BloodStain>>,
    mut peds: Query<(Entity, &mut Transform, &mut KnockedDown, Option<&mut Pedestrian>, Option<&mut RocketboxPed>, Option<&mut Vida>, Has<crate::police::DeadOfficer>, Option<&Name>), (Without<Vehicle>, Without<PlayerCharacter>)>,
    cam: Query<&Transform, (With<crate::player::MainCamera>, Without<KnockedDown>)>,
) {
    let dt = time.delta_secs().min(0.05);
    let car_pos = driving.0.and_then(|e| cars.get(e).ok()).map(|t| t.translation);
    for (e, mut t, mut kd, ped, crowd, vida, officer, name) in &mut peds {
        kd.since_s += dt;
        if kd.airborne {
            kd.vel.y -= 9.81 * dt;
            // Contra una pared se para: antes la atravesaba.
            let flat = kd.vel.with_y(0.0);
            if let (Some(spatial), Ok(dir)) = (&spatial, Dir3::new(flat)) {
                let from = t.translation.with_y((kd.base_y + kd.climbed(t.translation)).max(t.translation.y));
                let solid = |e: Entity| walls.get(e).is_ok_and(|b| *b == RigidBody::Static);
                if spatial.cast_ray_predicate(from, dir, flat.length() * dt + 0.35, true, &avian3d::prelude::SpatialQueryFilter::default(), &solid).is_some() {
                    kd.vel = Vec3::Y * kd.vel.y.min(0.0);
                }
            }
            t.translation += kd.vel * dt;
            t.rotation *= Quat::from_rotation_x(kd.spin * dt);
            let floor = kd.floor_y + kd.climbed(t.translation);
            if t.translation.y <= floor {
                t.translation.y = floor;
                kd.airborne = false;
                // Tendido de espaldas, orientado según el vuelo.
                // Si cayó a plomo o contra una pared, hacia donde se movió.
                let moved = (t.translation - kd.start).with_y(0.0).normalize_or(Vec3::X);
                let yaw = Quat::from_rotation_arc(Vec3::NEG_Z, kd.vel.with_y(0.0).normalize_or(moved));
                t.rotation = yaw * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            }
            continue;
        }
            // La sangre, cuando ya está en el suelo y bajo el pecho.
            if !kd.bled && kd.since_s > BLEED_S && vida.as_ref().is_some_and(|v| v.hp <= 0.0) {
                let under = kd.chest.unwrap_or(t.translation);
                kd.bled = true;
                if stains.iter().len() >= MAX_STAINS && let Some(old) = stains.iter().min() {
                    commands.entity(old).despawn();
                }
                commands.spawn((
                    Name::new("sangre en el suelo"),
                    BloodStain,
                    city_render::destruction::Scorch { radius_m: 0.85, seed: (under.x * 97.0) as i32 as u32, strength: 0.8, color: [0.16, 0.01, 0.008] },
                    Transform::from_xyz(under.x, kd.ground_y() + kd.climbed(under) + 0.02, under.z).with_rotation(crate::city::tilt(under) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                    Visibility::default(),
                ));
            }
        kd.down_s -= dt;
        if kd.down_s > 0.0 {
            continue;
        }
        // Muerto: se queda tendido mientras el jugador esté cerca o lo vea. Lejos y
        // fuera de la vista, el policía desaparece y el civil vuelve como otra persona.
        if let Some(mut vida) = vida && vida.hp <= 0.0 {
            let near = player.single().is_ok_and(|p| p.translation.distance(t.translation) < 45.0);
            if near || cam.single().is_ok_and(|c| !crate::traffic::unseen(c, t.translation)) {
                continue;
            }
            // También la pareja de policías que pasea por la plaza.
            if officer || name.is_some_and(|n| crate::rocketbox::is_police(n)) {
                commands.entity(e).despawn();
                continue;
            }
            vida.hp = vida.max;
        }
        // Se levanta y huye en dirección contraria al coche (o a donde cayó).
        let away = car_pos
            .map(|c| (t.translation - c).with_y(0.0).normalize_or_zero())
            .filter(|a| *a != Vec3::ZERO)
            .unwrap_or_else(|| (t.translation - kd.start).with_y(0.0).normalize_or_zero());
        t.translation.y = kd.base_y + kd.climbed(t.translation);
        t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, away);
        commands.entity(e).remove::<KnockedDown>();
        commands.entity(e).insert(HitCooldown(3.0));
        if let Some(mut crowd) = crowd {
            // La multitud vuelve a su ruta: el desplazamiento decae en
            // `walk_crowd`, así que huye sin teletransporte.
            crowd.flee += (t.translation - kd.start).with_y(0.0) + away * 0.4;
            crowd.leave_trail();
        } else if let Some(mut ped) = ped {
            let from = [t.translation.x, t.translation.y - HALF_HEIGHT, t.translation.z];
            let to = t.translation + away * 14.0;
            ped.route = vec![from, [to.x, from[1], to.z]];
            ped.doors.clear();
            ped.parcels.clear();
            ped.next = 1;
            ped.pending = false;
            ped.witness = None;
            commands.entity(e).insert(Fleeing { t: 6.0, orig_speed: if ped.speed > 2.0 { 1.3 } else { ped.speed } });
            ped.speed = 3.4;
        }
    }
}

fn fleeing(
    time: Res<Time>,
    mut commands: Commands,
    mut peds: Query<(Entity, &mut Fleeing, Option<&mut Pedestrian>)>,
    mut cooldowns: Query<(Entity, &mut HitCooldown)>,
) {
    let dt = time.delta_secs();
    for (e, mut f, ped) in &mut peds {
        f.t -= dt;
        if f.t <= 0.0 {
            if let Some(mut ped) = ped {
                ped.speed = f.orig_speed;
            }
            commands.entity(e).remove::<Fleeing>();
        }
    }
    for (e, mut c) in &mut cooldowns {
        c.0 -= dt;
        if c.0 <= 0.0 {
            commands.entity(e).remove::<HitCooldown>();
        }
    }
}

/// Piloto automático de capturas (`OC_DRIVE_DEMO=1`, ver cabecera del módulo).
#[allow(clippy::too_many_arguments)]
pub(crate) fn drive_demo(
    time: Res<Time>,
    mut commands: Commands,
    mut driving: ResMut<Driving>,
    slow: Option<Res<crate::boost::SlowMotion>>,
    mut traffic: Option<ResMut<Traffic>>,
    mut player: Query<(Entity, &mut Transform, &mut Visibility), With<PlayerCharacter>>,
    ai_cars: Query<(Entity, &AiCar, &Transform, &Collider, Option<&Character>, Option<&RealCar>), Without<PlayerCharacter>>,
    mut cars: Query<(&Transform, &Vehicle, &mut VehicleIntent, &mut VehicleDamage), Without<PlayerCharacter>>,
    mut started: Local<bool>,
    mut damaged: Local<bool>,
) {
    if std::env::var_os("OC_DRIVE_DEMO").is_none() {
        return;
    }
    let t = time.elapsed_secs();
    if !*started {
        if t < 1.5 {
            return;
        }
        let (Some(mut traffic), Ok((pe, mut pt, mut vis))) = (traffic.as_deref_mut(), player.single_mut()) else {
            return;
        };
        // Coche robable más cercano al jugador (la plaza al arrancar), del
        // modelo que pida `OC_DEMO_CAR` (su carpeta de `coches/listos`).
        let wanted = std::env::var("OC_DEMO_CAR").ok();
        let nearest = ai_cars
            .iter()
            .filter(|(_, c, ..)| c.stealable)
            .filter(|c| wanted.as_deref().is_none_or(|w| c.5.is_some_and(|r| r.name() == w)))
            .min_by(|a, b| {
                a.2.translation.distance(pt.translation).total_cmp(&b.2.translation.distance(pt.translation))
            });
        let Some((e, car, ct, col, who, _)) = nearest else { return };
        let (e, car_sim, car_id, ct) = (e, car.sim, car.id, *ct);
        if steal_car(&mut commands, &mut traffic, e, car_sim, car_id, &ct, who.map_or_else(|| spec_for(col), |c| c.0), f32::INFINITY).is_none() {
            return;
        }
        pt.translation = ct.translation;
        *vis = Visibility::Hidden;
        commands.entity(pe).insert((RigidBodyDisabled, ColliderDisabled));
        driving.0 = Some(e);
        *started = true;
        info!("OC_DRIVE_DEMO: robado «vehículo IA {car_sim}-{car_id}» en ({:.0}, {:.0})", ct.translation.x, ct.translation.z);
        return;
    }
    let Some(car_e) = driving.0 else { return };
    let Ok((ct, vehicle, mut intent, mut dmg)) = cars.get_mut(car_e) else { return };
    // Daño forzado al final de la secuencia para fotografiar el humo y el fuego.
    if t > 13.0 && !*damaged && !crate::film::enabled() {
        *damaged = true;
        dmg.health = 0.15;
        dmg.stage = damage_stage(dmg.health);
        // Y un golpe de frente, algo ladeado, como a 100 km/h.
        commands.entity(car_e).insert(Dents(vec![crash_dent(ct, &VehicleSpec::CAR, ct.rotation * Vec3::new(-0.3, 0.0, -1.0), 0.27)]));
        info!("OC_DRIVE_DEMO: daño forzado para la captura de humo y fuego");
    }
    // Objetivo: punto del carril más cercano, 16 m por delante. Si el carril
    // va en sentido contrario se usa su dirección invertida (no debería
    // pasar: el coche robado ya va en su carril).
    let mut steer = 0.0;
    if let Some(traffic) = traffic.as_deref() {
        let sim = &traffic.0[crate::city::net(ct.translation)];
        if let Some((lane, s, _)) = sim.nearest_road_point_from([ct.translation.x, ct.translation.z], crate::city::is_below(ct.translation)) {
            let lane = sim.graph.lane(lane);
            let (p, d) = lane.pose_at((s + 16.0).min(lane.length));
            let target = Vec3::new(p[0], ct.translation.y, p[1]);
            let fwd = ct.rotation * Vec3::NEG_Z;
            let to = (target - ct.translation).with_y(0.0).normalize_or_zero();
            let cross = fwd.cross(to).y;
            steer = (cross * 2.2).clamp(-1.0, 1.0);
            let _ = d;
        }
    }
    // Derrape de la secuencia: freno de mano con giro entre los 8,5 y 9,6 s.
    let drifting = (8.5..9.6).contains(&t) && vehicle.speed_ms > 7.0;
    let nitro = (4.0..5.2).contains(&t);
    *intent = VehicleIntent {
        throttle: if vehicle.speed_ms < 15.0 || nitro { 1.0 } else { 0.25 },
        steer: if drifting { steer.signum().max(0.6) } else { steer },
        brake: false,
        handbrake: drifting,
        nitro,
        slow: slow.as_ref().is_some_and(|s| s.active),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_box_follows_car_heading() {
        let pos = Vec3::new(10.0, 0.85, 20.0);
        // Rumbo +X (yaw -90°): el morro mira a -Z local = +X mundo.
        let rot = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        assert!(car_hits_ped(pos, rot, pos + Vec3::new(2.2, 0.0, 0.0)), "delante");
        assert!(car_hits_ped(pos, rot, pos + Vec3::new(-2.2, 0.0, 0.5)), "detrás");
        assert!(!car_hits_ped(pos, rot, pos + Vec3::new(0.0, 0.0, 1.6)), "al lado");
        assert!(!car_hits_ped(pos, rot, pos + Vec3::new(3.2, 0.0, 0.0)), "lejos delante");
        assert!(!car_hits_ped(pos, rot, pos + Vec3::new(0.0, 2.5, 0.0)), "encima");
    }

    #[test]
    fn damage_stages() {
        assert_eq!(damage_stage(1.0), 0);
        assert_eq!(damage_stage(0.7), 1);
        assert_eq!(damage_stage(0.4), 2);
        assert_eq!(damage_stage(0.1), 3);
    }
}
