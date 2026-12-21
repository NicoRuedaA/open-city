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
//! - **Daño**: cada colisión del chasis a velocidad resta salud; con salud
//!   baja sale humo del capó (oscuro y con llamas si está muy tocado), la
//!   carrocería se deforma por etapas y el motor pierde potencia.
//!
//! Depuración declarada: `OC_DRIVE_DEMO=1` roba el coche robable más
//! cercano al jugador al arrancar y lo conduce con un piloto automático que
//! sigue el carril (con un derrape con freno de mano a mitad de secuencia y
//! daño forzado al final para fotografiar el humo). Sirve para las capturas
//! con `OC_SCREENSHOT`/`OC_SHOT_TIME`; no es jugabilidad.

use crate::pedestrian::{Pedestrian, HALF_HEIGHT};
use crate::player::{Driving, Notice};
use crate::rocketbox::RocketboxPed;
use crate::traffic::{AiCar, Traffic};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{Vehicle, VehicleIntent, CHASSIS_SIZE_M, MASS_KG};
use city_render::breakable::Vida;
use city_render::destruction::Puff;

/// Velocidad mínima (m/s) para atropellar; por debajo el peatón se aparta.
pub const RUNOVER_MIN_MS: f32 = 2.5;
/// Velocidad (m/s) a la que los peatones de delante se apartan asustados.
const SCARE_MIN_MS: f32 = 6.0;
/// Impacto mínimo (m/s) que daña la carrocería.
const DAMAGE_MIN_MS: f32 = 3.5;

/// Coche robado del tráfico: ya es físico y no vuelve a la simulación IA.
#[derive(Component, Debug)]
pub struct StolenCar;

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
    smoke_in: f32,
    /// Calcinado y ya frío: no echa más humo.
    pub burnt_out: bool,
    /// Transformaciones originales de las piezas visuales (deformación).
    parts: Vec<(Entity, Transform)>,
    captured: bool,
}

impl Default for VehicleDamage {
    fn default() -> Self {
        Self { health: 1.0, stage: 0, applied_stage: 0, prev_vel: Vec3::ZERO, smoke_in: 0.0, burnt_out: false, parts: Vec::new(), captured: false }
    }
}

impl VehicleDamage {
    /// Quita salud (parte de 1) y pide la deformación que toque.
    pub fn hurt(&mut self, loss: f32) {
        self.health = (self.health - loss).clamp(0.0, 1.0);
        self.stage = self.stage.max(damage_stage(self.health));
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
        }
    }
}

/// Cota del origen con el cuerpo tendido en el suelo.
fn lying_y(base_y: f32, feet_origin: bool) -> f32 {
    if feet_origin { base_y + 0.15 } else { base_y - HALF_HEIGHT + 0.32 }
}

/// Peatón huyendo tras el susto/atropello: restaura su velocidad al acabar.
#[derive(Component, Debug)]
struct Fleeing {
    t: f32,
    orig_speed: f32,
}

/// Inmunidad breve tras levantarse, para no encadenar atropellos.
#[derive(Component, Debug)]
struct HitCooldown(f32);

#[derive(Component)]
struct SpeedHud;

pub struct DrivingPlugin;

impl Plugin for DrivingPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Notice>()
            .add_systems(Startup, spawn_hud)
            .add_systems(
                Update,
                (capture_parts, impact_damage, deform, run_over, knocked_down, fleeing, smoke, speed_hud).chain().run_if(crate::hud::not_paused),
            )
            .add_systems(PostUpdate, drive_demo.run_if(crate::hud::not_paused));
    }
}

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        SpeedHud,
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(22.0), ..default() },
        TextColor(Color::srgb(0.95, 0.95, 0.92)),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(18.0),
            bottom: Val::Px(44.0),
            ..default()
        },
    ));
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
    // El origen IA va al centro del colisionador (0,75 m); el chasis físico
    // reposa a ~0,85 m: se sube la entidad y se bajan las piezas visuales
    // para que las ruedas sigan tocando el suelo.
    let mut nt = *t;
    nt.translation.y = 0.85;
    commands.entity(e).insert((
        StolenCar,
        Vehicle::default(),
        VehicleIntent::default(),
        VehicleDamage::default(),
        RigidBody::Dynamic,
        Collider::cuboid(CHASSIS_SIZE_M.x, CHASSIS_SIZE_M.y, CHASSIS_SIZE_M.z),
        Mass(MASS_KG),
        CenterOfMass(Vec3::new(0.0, -0.35, 0.0)),
        AngularDamping(0.6),
        CollisionEventsEnabled,
        SleepingDisabled,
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
    stolen: Query<(), With<StolenCar>>,
) {
    for (e, mut dmg, children) in &mut cars {
        if dmg.captured {
            continue;
        }
        dmg.captured = true;
        let Some(children) = children else { continue };
        for &child in children {
            if let Ok(mut t) = transforms.get_mut(child) {
                if stolen.contains(e) {
                    t.translation.y -= 0.10;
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
fn apply_deformation(dmg: &VehicleDamage, transforms: &mut Query<&mut Transform>) {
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
/// bordillos duros). El peatón no tiene colisionador: eso es `run_over`.
fn impact_damage(
    mut hits: MessageReader<CollisionStart>,
    mut notice: MessageWriter<Notice>,
    driving: Res<Driving>,
    ai_cars: Query<(), With<AiCar>>,
    mut crimes: MessageWriter<crate::wanted::Crime>,
    mut cars: Query<(&Transform, &mut VehicleDamage, &mut Vehicle, &LinearVelocity)>,
) {
    for hit in hits.read() {
        for (e, other) in [(hit.collider1, hit.collider2), (hit.collider2, hit.collider1)] {
            let Ok((t, mut dmg, mut vehicle, _)) = cars.get_mut(e) else { continue };
            // Choque fuerte contra un coche del tráfico conduciendo: delito.
            if driving.0 == Some(e) && ai_cars.contains(other) && dmg.prev_vel.with_y(0.0).length() > 7.0 {
                crimes.write(crate::wanted::Crime { kind: crate::wanted::CrimeKind::Collision, pos: t.translation });
            }
            let impact = dmg.prev_vel.with_y(0.0).length();
            if impact <= DAMAGE_MIN_MS {
                continue;
            }
            let before = dmg.stage;
            dmg.health = (dmg.health - (impact - DAMAGE_MIN_MS) * 0.05).clamp(0.0, 1.0);
            dmg.stage = damage_stage(dmg.health);
            vehicle.power = if dmg.health <= 0.05 {
                0.0
            } else if dmg.health < 0.3 {
                0.45
            } else if dmg.health < 0.55 {
                0.75
            } else {
                1.0
            };
            if dmg.stage > before {
                notice.write(Notice(match dmg.stage {
                    1 => "Golpe: carrocería tocada".into(),
                    2 => "Golpe fuerte: sale humo del capó".into(),
                    _ => "Coche destrozado: el motor apenas tira".into(),
                }));
            }
        }
    }
    // Velocidad de este fotograma: será la «previa» del próximo impacto.
    for (_, mut dmg, _, vel) in &mut cars {
        dmg.prev_vel = vel.0;
    }
}

/// Aplica la deformación cuando la etapa deseada cambia (impactos o demo).
fn deform(mut cars: Query<&mut VehicleDamage>, mut transforms: Query<&mut Transform>) {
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
    mut cars: Query<(&Transform, &LinearVelocity, &mut VehicleDamage)>,
) {
    let dt = time.delta_secs();
    for (t, vel, mut dmg) in &mut cars {
        if dmg.health > 0.55 || dmg.burnt_out {
            continue;
        }
        dmg.smoke_in -= dt;
        if dmg.smoke_in > 0.0 {
            continue;
        }
        dmg.smoke_in = if dmg.health < 0.3 { 0.05 } else { 0.11 };
        let fwd = t.rotation * Vec3::NEG_Z;
        let hood = t.translation + fwd * 1.85 + Vec3::Y * 0.55;
        let dark = 1.0 - dmg.health;
        let grey = 0.55 - dark * 0.4;
        let mut puff = Puff::new(
            vel.0 * 0.35 + Vec3::Y * (1.3 + dark),
            0.3 + dark * 0.18,
            1.15,
            1.2,
            [grey, grey, grey * 1.02],
            0.34,
        );
        puff.drag = 1.1;
        puff.rise = 1.6;
        puff.seed = (time.elapsed_secs() * 977.0) as u32 ^ (hood.x * 131.0) as u32;
        commands.spawn((puff, Transform::from_translation(hood), Visibility::default()));
        if dmg.health < 0.18 {
            let mut flame = Puff::new(
                vel.0 * 0.3 + Vec3::Y * 1.4,
                0.34,
                1.1,
                0.4,
                [1.0, 0.5, 0.14],
                0.85,
            );
            flame.additive = true;
            flame.seed = puff.seed ^ 0x5eed;
            commands.spawn((flame, Transform::from_translation(hood), Visibility::default()));
        }
    }
}

/// ¿Está el peatón dentro de la caja del coche (en planta)?
pub fn car_hits_ped(car_pos: Vec3, car_rot: Quat, ped_pos: Vec3) -> bool {
    let local = car_rot.inverse() * (ped_pos - car_pos);
    local.x.abs() < 1.15 && local.z.abs() < 2.45 && local.y.abs() < 1.6
}

/// Atropellos y sustos del coche conducido.
#[allow(clippy::too_many_arguments)]
fn run_over(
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
            Option<&crate::police::Police>,
        ),
        (
            Or<(With<Pedestrian>, With<RocketboxPed>)>,
            Without<Vehicle>,
            Without<KnockedDown>,
            Without<HitCooldown>,
        ),
    >,
    mut notice: MessageWriter<Notice>,
    mut crimes: MessageWriter<crate::wanted::Crime>,
) {
    let Some(car_e) = driving.0 else { return };
    let Ok((ct, vel)) = cars.get(car_e) else { return };
    let speed = vel.0.with_y(0.0).length();
    if speed < RUNOVER_MIN_MS {
        return;
    }
    let fwd = ct.rotation * Vec3::NEG_Z;
    for (e, mut t, ped, crowd, fleeing, police) in &mut peds {
        if ped.as_ref().is_some_and(|p| !p.placed) {
            continue;
        }
        let to_ped = t.translation - ct.translation;
        if to_ped.with_y(0.0).length() > 9.0 {
            continue;
        }
        if car_hits_ped(ct.translation, ct.rotation, t.translation) {
            // Despedido en el sentido de la marcha, con algo de lateral.
            let side = (ct.rotation * Vec3::X) * (to_ped.dot(ct.rotation * Vec3::X)).signum() * 1.2;
            commands.entity(e).insert(KnockedDown {
                vel: vel.0.with_y(0.0) * 0.72 + side + Vec3::Y * (2.6 + speed * 0.16),
                down_s: 3.5,
                airborne: true,
                base_y: t.translation.y,
                floor_y: lying_y(t.translation.y, crowd.is_some()),
                start: t.translation,
                spin: if to_ped.dot(ct.rotation * Vec3::X) >= 0.0 { 5.0 } else { -5.0 },
            });
            notice.write(Notice("¡Atropello!".into()));
            crimes.write(crate::wanted::Crime {
                kind: if police.is_some() {
                    crate::wanted::CrimeKind::RunOverPolice
                } else {
                    crate::wanted::CrimeKind::RunOver
                },
                pos: t.translation,
            });
            continue;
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
    mut peds: Query<(Entity, &mut Transform, &mut KnockedDown, Option<&mut Pedestrian>, Option<&mut RocketboxPed>, Option<&mut Vida>, Has<crate::police::Police>), (Without<Vehicle>, Without<PlayerCharacter>)>,
) {
    let dt = time.delta_secs().min(0.05);
    let car_pos = driving.0.and_then(|e| cars.get(e).ok()).map(|t| t.translation);
    for (e, mut t, mut kd, ped, crowd, vida, police) in &mut peds {
        if kd.airborne {
            kd.vel.y -= 9.81 * dt;
            t.translation += kd.vel * dt;
            t.rotation *= Quat::from_rotation_x(kd.spin * dt);
            let floor = kd.floor_y;
            if t.translation.y <= floor {
                t.translation.y = floor;
                kd.airborne = false;
                // Tendido de espaldas, orientado según el vuelo.
                let flat = kd.vel.with_y(0.0).normalize_or_zero();
                if flat != Vec3::ZERO {
                    let yaw = Quat::from_rotation_arc(Vec3::NEG_Z, flat);
                    t.rotation = yaw * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                }
            }
            continue;
        }
        kd.down_s -= dt;
        if kd.down_s > 0.0 {
            continue;
        }
        // Muerto: se queda tendido mientras el jugador esté cerca. Al alejarse,
        // el policía desaparece y el civil vuelve a su paseo como otra persona.
        if let Some(mut vida) = vida && vida.hp <= 0.0 {
            if player.single().is_ok_and(|p| p.translation.distance(t.translation) < 45.0) {
                continue;
            }
            if police {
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
        t.translation.y = kd.base_y;
        t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, away);
        commands.entity(e).remove::<KnockedDown>();
        commands.entity(e).insert(HitCooldown(3.0));
        if let Some(mut crowd) = crowd {
            // La multitud vuelve a su ruta: el desplazamiento decae en
            // `walk_crowd`, así que huye sin teletransporte.
            crowd.flee = (t.translation - kd.start).with_y(0.0) + away * 3.0;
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

/// Velocímetro y estado de la carrocería mientras se conduce.
fn speed_hud(
    driving: Res<Driving>,
    cars: Query<(&Vehicle, &VehicleDamage)>,
    mut hud: Query<&mut Text, With<SpeedHud>>,
) {
    let Ok(mut text) = hud.single_mut() else { return };
    let Some((vehicle, dmg)) = driving.0.and_then(|e| cars.get(e).ok()) else {
        if !text.0.is_empty() {
            text.0.clear();
        }
        return;
    };
    let kmh = (vehicle.speed_ms.abs() * 3.6).round() as i32;
    let drift = if vehicle.slip_ms.abs() > 2.6 { "  derrape!" } else { "" };
    text.0 = format!("{kmh} km/h | estado {}%{drift}", (dmg.health * 100.0).round() as i32);
}

/// Piloto automático de capturas (`OC_DRIVE_DEMO=1`, ver cabecera del módulo).
#[allow(clippy::too_many_arguments)]
fn drive_demo(
    time: Res<Time>,
    mut commands: Commands,
    mut driving: ResMut<Driving>,
    mut traffic: Option<ResMut<Traffic>>,
    mut player: Query<(Entity, &mut Transform, &mut Visibility), With<PlayerCharacter>>,
    ai_cars: Query<(Entity, &AiCar, &Transform), Without<PlayerCharacter>>,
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
        // Coche robable más cercano al jugador (la plaza al arrancar).
        let nearest = ai_cars
            .iter()
            .filter(|(_, c, _)| c.stealable)
            .min_by(|a, b| {
                a.2.translation.distance(pt.translation).total_cmp(&b.2.translation.distance(pt.translation))
            });
        let Some((e, car, ct)) = nearest else { return };
        let (e, car_sim, car_id, ct) = (e, car.sim, car.id, *ct);
        if steal_car(&mut commands, &mut traffic, e, car_sim, car_id, &ct, f32::INFINITY).is_none() {
            return;
        }
        pt.translation = ct.translation;
        *vis = Visibility::Hidden;
        commands.entity(pe).insert((RigidBodyDisabled, ColliderDisabled));
        driving.0 = Some(e);
        *started = true;
        info!("OC_DRIVE_DEMO: coche robado en ({:.0}, {:.0})", ct.translation.x, ct.translation.z);
        return;
    }
    let Some(car_e) = driving.0 else { return };
    let Ok((ct, vehicle, mut intent, mut dmg)) = cars.get_mut(car_e) else { return };
    // Daño forzado al final de la secuencia para fotografiar el humo.
    if t > 13.0 && !*damaged {
        *damaged = true;
        dmg.health = 0.42;
        dmg.stage = damage_stage(dmg.health);
        info!("OC_DRIVE_DEMO: daño forzado para la captura de humo");
    }
    // Objetivo: punto del carril más cercano, 16 m por delante. Si el carril
    // va en sentido contrario se usa su dirección invertida (no debería
    // pasar: el coche robado ya va en su carril).
    let mut steer = 0.0;
    if let Some(traffic) = traffic.as_deref() {
        let sim = &traffic.0[if ct.translation.x >= 256.0 { 1 } else { 0 }];
        if let Some((lane, s, _)) = sim.nearest_road_point([ct.translation.x, ct.translation.z]) {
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
    *intent = VehicleIntent {
        throttle: if vehicle.speed_ms < 15.0 { 1.0 } else { 0.25 },
        steer: if drifting { steer.signum().max(0.6) } else { steer },
        brake: false,
        handbrake: drifting,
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
