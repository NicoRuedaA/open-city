//! Policía en el juego (Fase 3).
//!
//! **Respuesta (decisiones 2.35 y 2.37).** Con alerta de nivel N acuden N coches
//! ([`PoliceCar`]), con [`AGENTS_PER_CAR`] agentes cada uno: aparecen en un carril fuera de la
//! vista (a `witness_sight_radius_m` o más de la última posición denunciada) y circulan como
//! vehículos prioritarios del tráfico (`city_sim::traffic`: hasta 60 km/h y sin detenerse en los
//! semáforos). Al llegar aparcan y los agentes bajan y buscan a pie por las parcelas cercanas. Si
//! la alerta baja, sobran coches: sus agentes vuelven a él y el coche se va, sin sirena, y
//! desaparece fuera de la vista del jugador. Hasta que llega el primer coche, la alerta no baja
//! ([`CooldownHold`]).
//!
//! **Persecución (decisión 2.36).** Con alerta, cada [`SEE_PERIOD_S`] se comprueba qué agentes y
//! qué coches con su dotación a bordo ven al jugador (a `witness_sight_radius_m` o menos, con línea
//! de visión). Mientras alguno le ve, la alerta no baja y su posición pasa a ser la última
//! conocida: los agentes a pie van hacia él y los coches en camino fijan su destino en él. Si
//! ninguno le ve, todos van a la última posición vista y empieza la cuenta atrás.
//!
//! **Detención (decisiones 2.36 y 2.37).** A pie: un agente a [`ARREST_RANGE_M`] o menos durante
//! [`ARREST_TIME_S`]. En coche: con el coche del jugador a menos de [`CAR_STOPPED_MS`] durante
//! [`ARREST_TIME_S`] y un agente o un coche de policía a [`CAR_ARREST_RANGE_M`] o menos. En los
//! dos casos la alerta vuelve a 0, los agentes vuelven a sus coches y el jugador reaparece a pie en
//! [`RespawnPoint`]. Con el coche en marcha no pueden detenerle; los coches de policía no le
//! embisten: se detienen detrás (el coche del jugador es un obstáculo del tráfico).
//!
//! Los agentes usan la navegación y el movimiento de los peatones (`crate::pedestrian`) y avatar Rocketbox de policía (`crate::rocketbox`).
//!
//! **Plaza (MVP GTA punto 2).** La respuesta vale en las dos simulaciones de
//! tráfico: distrito generado (0) y Plaça d'Espanya (1), según dónde esté la
//! última posición denunciada. En la plaza no hay red peatonal de parcelas,
//! así que los agentes a pie van en línea recta (búsqueda alrededor del
//! centro, persecución directa al ver al jugador, vuelta al coche). La línea
//! de visión en la plaza no la tapan los edificios importados: provisional,
//! declarado. Con 3+ estrellas los coches apuntan a un punto de
//! interceptación por delante del sospechoso, no a su posición.

use crate::pedestrian::{foot, release_door, NavRequest, NavService, Pedestrian, Task, HALF_HEIGHT};
use crate::player::{Driving, Notice};
use crate::traffic::{AiCar, Traffic, CAR_HEIGHT};
use crate::witness::{Alert, CooldownHold, WitnessConfig};
use avian3d::prelude::{Collider, ColliderDisabled, LinearVelocity, RigidBody, RigidBodyDisabled};
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::{Vehicle, CHASSIS_SIZE_M};
use city_sim::traffic::{VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};
use city_sim::witness::{EYE_HEIGHT_M, MAX_ALERT_LEVEL};
use city_stream::DoorHolds;
use city_types::DistrictCoord;

/// Distancia de detención a pie (m) y tiempo seguido en condición de detención (s). Aprobados el
/// 2026-12-18 (decisión 2.36).
pub const ARREST_RANGE_M: f32 = 1.5;
pub const ARREST_TIME_S: f32 = 2.0;
/// Detención en coche: velocidad por debajo de la que el coche del jugador cuenta como parado
/// (m/s) y distancia entre el agente o el coche de policía y el coche del jugador (m). Aprobados el
/// 2026-12-18 (decisión 2.37).
pub const CAR_STOPPED_MS: f32 = 1.0;
pub const CAR_ARREST_RANGE_M: f32 = 3.0;
/// Desnivel máximo entre agente y jugador para la detención (m): misma planta.
const ARREST_DY_M: f32 = 1.0;
/// Periodo de la comprobación de visión del jugador (s). Detalle técnico: la línea de visión se
/// calcula en el hilo de navegación.
pub const SEE_PERIOD_S: f32 = 0.2;
/// Desnivel máximo para ir hacia el jugador en línea recta (m); mayor, por la red peatonal.
const DIRECT_CHASE_DY_M: f32 = 0.5;
/// Agentes por coche (decisión 2.37; nivel N: N coches, 2N agentes, como en la decisión 2.35).
pub const AGENTS_PER_CAR: u32 = 2;
/// Velocidad de los agentes a pie (m/s), a la carrera. Provisional, aprobado el 2026-12-18
/// (decisión 2.35).
pub const POLICE_SPEED: f32 = 3.0;
/// Detalles técnicos: los agentes bajan si el jugador (a pie, o con el coche parado) está a esta
/// distancia del coche o menos (m); vuelven al coche si el jugador se aleja en coche más de
/// [`RECALL_RANGE_M`]; el destino del coche se rehace si el objetivo se mueve más de
/// [`RETARGET_M`].
const DISMOUNT_RANGE_M: f32 = 10.0;
const RECALL_RANGE_M: f32 = 30.0;
const RETARGET_M: f32 = 5.0;
/// Altura de los ojos de la dotación sobre la calzada (m). Detalle técnico.
const CAR_EYE_HEIGHT_M: f32 = 1.2;
/// Periodo del destello de las luces (s). Detalle técnico.
const FLASH_PERIOD_S: f32 = 0.25;

/// Pies del jugador al reaparecer tras una detención.
#[derive(Resource, Debug, Clone, Copy)]
pub struct RespawnPoint(pub Vec3);

/// Estado de la persecución.
#[derive(Resource, Debug, Default)]
pub struct Chase {
    /// Algún agente o coche ve al jugador (última comprobación).
    pub seen: bool,
    /// Tiempo seguido en condición de detención (s).
    pub arrest_s: f32,
    /// Detenciones (para pruebas y avisos).
    pub arrests: u32,
}

#[derive(Component, Debug, Default)]
pub struct Police {
    /// Ha llegado a la zona (ha bajado del coche o terminado su primera ruta) o ha visto al jugador.
    pub arrived: bool,
    /// Ve al jugador (última comprobación).
    pub sees_player: bool,
    /// Coche al que pertenece.
    pub car: Option<Entity>,
}

/// Fase de un coche de policía.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarState {
    /// En camino con la dotación a bordo (o persiguiendo al coche del jugador).
    Responding,
    /// Aparcado; la dotación busca a pie.
    Deployed,
    /// Esperando a que la dotación vuelva; después se va (`leave`) o vuelve a ponerse en camino.
    Recalling { leave: bool },
    /// Se va, sin sirena; desaparece fuera de la vista del jugador.
    Leaving,
}

#[derive(Component, Debug)]
pub struct PoliceCar {
    /// Vehículo de la simulación de tráfico.
    pub vehicle: u32,
    /// Simulación en la que circula: 0 distrito, 1 plaza.
    pub sim: usize,
    pub state: CarState,
    /// Agentes que han bajado y aún no han vuelto.
    pub crew_out: Vec<Entity>,
    /// Destino fijado (x, z).
    target: Option<[f32; 2]>,
}

/// Luz del puente de luces (azul: `blue`).
#[derive(Component)]
struct Beacon {
    blue: bool,
}

#[derive(Resource)]
struct CarVisual {
    body: Handle<Mesh>,
    cabin: Handle<Mesh>,
    lamp: Handle<Mesh>,
    white: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    /// Apagada, azul encendida, roja encendida.
    lamps: [Handle<StandardMaterial>; 3],
}

pub struct PolicePlugin;

impl Plugin for PolicePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Notice>()
            .init_resource::<Chase>()
            .add_systems(Update, (dispatch, look_for_player, chase, drive_cars, arrest, retire, flash).chain().run_if(crate::hud::not_paused));
    }
}

fn searching(p: &Pedestrian) -> bool {
    matches!(p.task, Task::Search { .. })
}

/// Va a quedarse (no se va ni vuelve para irse).
fn staying(c: &PoliceCar) -> bool {
    !matches!(c.state, CarState::Leaving | CarState::Recalling { leave: true })
}

fn xz(v: Vec3) -> [f32; 2] {
    [v.x, v.z]
}

/// Punto de acera más cercano a la puerta derecha del coche (pies): la calzada no es parte de la
/// red peatonal (`city_sim::pednav::street_input`).
fn side_point(t: &Transform, sim: usize) -> [f32; 3] {
    let right = t.rotation * Vec3::X;
    let p = t.translation + right * (VEHICLE_WIDTH_M / 2.0 + 0.6);
    let p = [p.x, 0.0, p.z];
    if sim == 1 {
        // Plaza: sin red peatonal de parcelas; junto al coche.
        return p;
    }
    // Margen: radio del agente y 0,2 m.
    city_sim::pednav::nearest_walkway(DistrictCoord::new(0, 0), p, crate::pedestrian::AGENT.radius + 0.2).unwrap_or(p)
}

/// Ordena a la dotación de un coche que vuelva a él.
fn recall_crew(car: &PoliceCar, car_t: &Transform, police: &mut Query<(Entity, &mut Pedestrian, &mut Police, &Transform)>, holds: &mut DoorHolds) {
    for e in &car.crew_out {
        if let Ok((_, mut p, ..)) = police.get_mut(*e) {
            release_door(&mut p, holds);
            p.task = Task::Return { to: side_point(car_t, car.sim), sent: false };
            p.next = p.route.len();
            p.rest_s = 0.0;
        }
    }
}

/// Pasa el coche a esperar a su dotación (o a irse, si no hay nadie fuera).
fn recall(car: &mut PoliceCar, leave: bool, traffic: &mut Traffic) {
    car.state = if car.crew_out.is_empty() && leave { CarState::Leaving } else { CarState::Recalling { leave } };
    if car.state == CarState::Leaving {
        traffic.0[car.sim].set_emergency(car.vehicle, false);
        traffic.0[car.sim].clear_destination(car.vehicle);
    }
}

#[allow(clippy::too_many_arguments)]
fn dispatch(
    mut commands: Commands,
    alert: Res<Alert>,
    cfg: Option<Res<WitnessConfig>>,
    traffic: Option<ResMut<Traffic>>,
    service: Res<NavService>,
    mut hold: ResMut<CooldownHold>,
    mut holds: ResMut<DoorHolds>,
    mut notice: MessageWriter<Notice>,
    chase_state: Res<Chase>,
    mut last_reports: Local<u32>,
    mut reached: Local<bool>,
    visual: Option<Res<CarVisual>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut cars: Query<(Entity, &mut PoliceCar, &Transform)>,
    mut police: Query<(Entity, &mut Pedestrian, &mut Police, &Transform)>,
) {
    let (Some(cfg), Some(mut traffic)) = (cfg, traffic) else { return };
    let radius_m = cfg.0.sight_m;
    let a = &alert.0;
    if visual.is_none() {
        if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
            let lamp = |m: &mut Assets<StandardMaterial>, c: Color, e: LinearRgba| m.add(StandardMaterial { base_color: c, emissive: e, ..default() });
            commands.insert_resource(CarVisual {
                body: meshes.add(Cuboid::new(VEHICLE_WIDTH_M, CAR_HEIGHT - 0.4, VEHICLE_LENGTH_M)),
                cabin: meshes.add(Cuboid::new(VEHICLE_WIDTH_M - 0.2, 0.5, VEHICLE_LENGTH_M * 0.5)),
                lamp: meshes.add(Cuboid::new(0.5, 0.15, 0.25)),
                white: materials.add(Color::srgb(0.92, 0.92, 0.95)),
                glass: materials.add(Color::srgb(0.1, 0.12, 0.15)),
                lamps: [
                    lamp(&mut materials, Color::srgb(0.2, 0.2, 0.25), LinearRgba::BLACK),
                    lamp(&mut materials, Color::srgb(0.1, 0.3, 1.0), LinearRgba::rgb(0.3, 0.8, 6.0)),
                    lamp(&mut materials, Color::srgb(1.0, 0.1, 0.1), LinearRgba::rgb(6.0, 0.3, 0.3)),
                ],
            });
        }
    }
    // Llegadas de los agentes a pie: primera ruta de búsqueda terminada.
    for (_, p, mut pol, _) in &mut police {
        if !pol.arrived && searching(&p) && p.placed && !p.pending && p.next >= p.route.len() && !p.route.is_empty() {
            pol.arrived = true;
        }
    }
    // La alerta no baja hasta que llega el primer coche (o alguien ve al jugador), ni mientras
    // alguien le ve.
    *reached = a.level > 0
        && (*reached || chase_state.seen || cars.iter().any(|(_, c, _)| c.state == CarState::Deployed) || police.iter().any(|(_, p, pol, _)| searching(p) && pol.arrived));
    hold.0 = a.level > 0 && (chase_state.seen || !*reached);
    let moved = a.last_position.is_some() && a.reports != *last_reports;
    *last_reports = a.reports;
    let Some(center) = a.last_position else {
        // Sin alerta: todos se van.
        for (_, mut c, t) in &mut cars {
            if staying(&c) {
                recall_crew(&c, t, &mut police, &mut holds);
                recall(&mut c, true, &mut traffic);
            }
        }
        return;
    };
    if moved {
        // Denuncia nueva: los agentes a pie van a ella; si queda lejos, vuelven al coche.
        for (_, mut c, t) in &mut cars {
            match c.state {
                CarState::Deployed if t.translation.with_y(0.0).distance(Vec3::new(center[0], 0.0, center[2])) > radius_m => {
                    recall_crew(&c, t, &mut police, &mut holds);
                    recall(&mut c, false, &mut traffic);
                }
                CarState::Deployed => {
                    for e in &c.crew_out {
                        if let Ok((e, mut p, _, pt)) = police.get_mut(*e) {
                            if searching(&p) {
                                p.task = Task::Search { center, radius_m, first: true };
                                if p.placed && !p.pending {
                                    if let Some(req) = p.request(e, Some(foot(pt))) {
                                        p.pending = true;
                                        let _ = service.tx.send(req);
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // Simulación de la zona denunciada: 0 distrito, 1 plaza (x >= 256).
    let sim_idx = if center[0] >= 256.0 { 1 } else { 0 };
    // Coches de la otra zona: se retiran; la respuesta es local.
    for (_, mut c, t) in &mut cars {
        if c.sim != sim_idx && staying(&c) {
            recall_crew(&c, t, &mut police, &mut holds);
            recall(&mut c, true, &mut traffic);
        }
    }
    let wanted = (a.level.min(MAX_ALERT_LEVEL)) as usize;
    let active: Vec<Entity> = cars.iter().filter(|(_, c, _)| staying(c) && c.sim == sim_idx).map(|(e, ..)| e).collect();
    if active.len() < wanted {
        let mut n = 0;
        for _ in active.len()..wanted {
            let Some(id) = traffic.0[sim_idx].spawn_emergency([center[0], center[2]], radius_m) else { break };
            traffic.0[sim_idx].set_destination(id, [center[0], center[2]]);
            let v = traffic.0[sim_idx].vehicles[traffic.0[sim_idx].index_of(id).unwrap()];
            let (c, d) = traffic.0[sim_idx].pose(&v);
            let mut e = commands.spawn((
                Name::new(format!("coche de policía {id}")),
                AiCar { sim: sim_idx, id: id as usize, y: CAR_HEIGHT / 2.0, stealable: false },
                PoliceCar { vehicle: id, sim: sim_idx, state: CarState::Responding, crew_out: Vec::new(), target: Some([center[0], center[2]]) },
                RigidBody::Kinematic,
                Collider::cuboid(VEHICLE_WIDTH_M, CAR_HEIGHT, VEHICLE_LENGTH_M),
                Transform::from_xyz(c[0], CAR_HEIGHT / 2.0, c[1]).looking_to(Vec3::new(d[0], 0.0, d[1]), Vec3::Y),
                Visibility::default(),
            ));
            if let Some(vis) = visual.as_ref() {
                e.with_children(|p| {
                    p.spawn((Mesh3d(vis.body.clone()), MeshMaterial3d(vis.white.clone()), Transform::from_xyz(0.0, -0.2, 0.0)));
                    p.spawn((Mesh3d(vis.cabin.clone()), MeshMaterial3d(vis.glass.clone()), Transform::from_xyz(0.0, 0.5, 0.3)));
                    p.spawn((Beacon { blue: true }, Mesh3d(vis.lamp.clone()), MeshMaterial3d(vis.lamps[0].clone()), Transform::from_xyz(-0.3, 0.83, 0.3)));
                    p.spawn((Beacon { blue: false }, Mesh3d(vis.lamp.clone()), MeshMaterial3d(vis.lamps[0].clone()), Transform::from_xyz(0.3, 0.83, 0.3)));
                });
            }
            n += 1;
        }
        if n > 0 {
            notice.write(Notice(format!("Policía en camino: {} coches", active.len() + n)));
        }
    } else if active.len() > wanted {
        // Sobran: se van los últimos en llegar.
        for e in active.iter().rev().take(active.len() - wanted) {
            if let Ok((_, mut c, t)) = cars.get_mut(*e) {
                recall_crew(&c, t, &mut police, &mut holds);
                recall(&mut c, true, &mut traffic);
            }
        }
    }
}

/// Centro del jugador o, si conduce, del vehículo; si conduce; y su velocidad.
fn suspect(
    player: &Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>, Without<PoliceCar>)>,
    driving: Option<&Driving>,
    vehicles: &Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<Police>, Without<PlayerCharacter>, Without<PoliceCar>)>,
) -> Option<(Vec3, bool, Vec3)> {
    match driving.and_then(|d| d.0) {
        Some(v) => vehicles.get(v).ok().map(|(t, vel)| (t.translation, true, vel.map_or(Vec3::ZERO, |v| v.0))),
        None => player.single().ok().map(|t| (t.translation, false, Vec3::ZERO)),
    }
}

#[allow(clippy::too_many_arguments)]
fn look_for_player(
    time: Res<Time>,
    mut acc: Local<f32>,
    alert: Res<Alert>,
    cfg: Option<Res<WitnessConfig>>,
    service: Res<NavService>,
    driving: Option<Res<Driving>>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>, Without<PoliceCar>)>,
    vehicles: Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<Police>, Without<PlayerCharacter>, Without<PoliceCar>)>,
    police: Query<(Entity, &Pedestrian, &Transform), With<Police>>,
    cars: Query<(Entity, &PoliceCar, &Transform)>,
) {
    let Some(cfg) = cfg else { return };
    if alert.0.level == 0 {
        *acc = 0.0;
        return;
    }
    *acc += time.delta_secs();
    if *acc < SEE_PERIOD_S {
        return;
    }
    *acc = 0.0;
    let Some((target, ..)) = suspect(&player, driving.as_deref(), &vehicles) else { return };
    let mut eyes: Vec<(Entity, [f32; 3])> = police
        .iter()
        .filter(|(_, p, _)| p.placed && searching(p))
        .map(|(e, _, t)| {
            let f = foot(t);
            (e, [f[0], f[1] + EYE_HEIGHT_M, f[2]])
        })
        .collect();
    // Coches con la dotación a bordo.
    eyes.extend(cars.iter().filter(|(_, c, _)| c.state == CarState::Responding).map(|(e, _, t)| (e, [t.translation.x, CAR_EYE_HEIGHT_M, t.translation.z])));
    if !eyes.is_empty() {
        let _ = service.tx.send(NavRequest::SeePlayer { target: target.to_array(), sight_m: cfg.0.sight_m, eyes });
    }
}

fn chase(
    service: Res<NavService>,
    cfg: Option<Res<WitnessConfig>>,
    mut alert: ResMut<Alert>,
    mut state: ResMut<Chase>,
    mut holds: ResMut<DoorHolds>,
    mut police: Query<(Entity, &mut Pedestrian, &mut Police, &Transform)>,
) {
    let Some(cfg) = cfg else { return };
    let radius_m = cfg.0.sight_m;
    let Ok(rx) = service.seen_rx.lock() else { return };
    while let Ok(r) = rx.try_recv() {
        let was_seen = state.seen;
        state.seen = !r.seen.is_empty() && alert.0.level > 0;
        let target_foot = [r.target[0], r.target[1] - FLOAT_HEIGHT_M, r.target[2]];
        for (e, mut p, mut pol, t) in &mut police {
            pol.sees_player = r.seen.contains(&e);
            if !searching(&p) {
                continue;
            }
            if state.seen {
                // La búsqueda pasa a la posición del jugador.
                p.task = Task::Search { center: target_foot, radius_m, first: true };
                if !pol.sees_player {
                    continue;
                }
                pol.arrived = true;
                let f = foot(t);
                if (target_foot[1] - f[1]).abs() <= DIRECT_CHASE_DY_M {
                    // En línea recta hacia el jugador (hay línea de visión).
                    release_door(&mut p, &mut holds);
                    p.route = vec![f, target_foot];
                    p.doors.clear();
                    p.parcels.clear();
                    p.next = 1;
                    // Al llegar espera la siguiente comprobación de visión en vez de pedir búsqueda.
                    p.rest_s = 2.0 * SEE_PERIOD_S;
                } else if !p.pending {
                    if let Some(req) = p.request(e, Some(f)) {
                        p.pending = true;
                        let _ = service.tx.send(req);
                    }
                }
            } else if was_seen {
                // Le han perdido de vista: todos a la última posición conocida.
                if let Some(c) = alert.0.last_position {
                    p.task = Task::Search { center: c, radius_m, first: true };
                }
                if !p.pending {
                    release_door(&mut p, &mut holds);
                    p.next = p.route.len();
                    p.rest_s = 0.0;
                }
            }
        }
        if state.seen {
            alert.0.sighting(target_foot);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn drive_cars(
    mut commands: Commands,
    alert: Res<Alert>,
    cfg: Option<Res<WitnessConfig>>,
    traffic: Option<ResMut<Traffic>>,
    service: Res<NavService>,
    state: Res<Chase>,
    mut holds: ResMut<DoorHolds>,
    visual: Option<Res<CarVisual>>,
    mut spawned: Local<u64>,
    driving: Option<Res<Driving>>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>, Without<PoliceCar>)>,
    vehicles: Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<Police>, Without<PlayerCharacter>, Without<PoliceCar>)>,
    mut cars: Query<(Entity, &mut PoliceCar, &Transform), Without<Police>>,
    mut police: Query<(Entity, &mut Pedestrian, &mut Police, &Transform)>,
) {
    let (Some(cfg), Some(mut traffic)) = (cfg, traffic) else { return };
    let radius_m = cfg.0.sight_m;
    let suspect = suspect(&player, driving.as_deref(), &vehicles);
    for (ce, mut car, t) in &mut cars {
        // Dotación que ya no existe (retirada por otro sistema).
        car.crew_out.retain(|e| police.contains(*e));
        let here = t.translation.with_y(0.0);
        let dist = suspect.map(|(p, ..)| p.with_y(0.0).distance(here));
        let chasing_car = state.seen && suspect.is_some_and(|(_, in_car, v)| in_car && v.length() >= CAR_STOPPED_MS);
        match car.state {
            CarState::Responding => {
                let target = match (state.seen, suspect) {
                    // 3+ estrellas: interceptación por delante del sospechoso.
                    (true, Some((p, _, vel))) if alert.0.level >= 3 => Some(xz(p + vel.with_y(0.0) * 1.6)),
                    (true, Some((p, ..))) => Some(xz(p)),
                    _ => alert.0.last_position.map(|c| [c[0], c[2]]),
                };
                if let Some(target) = target {
                    let far = car.target.is_none_or(|c| ((c[0] - target[0]).powi(2) + (c[1] - target[1]).powi(2)).sqrt() > RETARGET_M);
                    if far && traffic.0[car.sim].set_destination(car.vehicle, target) {
                        car.target = Some(target);
                    }
                }
                let Some(i) = traffic.0[car.sim].index_of(car.vehicle) else { continue };
                let v = traffic.0[car.sim].vehicles[i].v;
                let arrived = traffic.0[car.sim].to_destination(car.vehicle).is_some_and(|d| d < 4.0) && v < 0.05;
                let stopped_player = state.seen && dist.is_some_and(|d| d <= DISMOUNT_RANGE_M * 1.6) && suspect.is_some_and(|(_, in_car, sv)| !in_car || sv.length() < CAR_STOPPED_MS);
                // Sospechoso parado a la vista: bajan aunque la patrulla aun ruede
                // despacio (si esta fuera del carril, el destino nunca se alcanza
                // y pasarian de largo en bucle, visto en la plaza).
                if (arrived && !chasing_car) || (stopped_player && v < 6.0) {
                    traffic.0[car.sim].park(car.vehicle);
                    let center = match (state.seen, suspect) {
                        (true, Some((p, ..))) => [p.x, p.y - FLOAT_HEIGHT_M, p.z],
                        _ => alert.0.last_position.unwrap_or([here.x, 0.0, here.z]),
                    };
                    let from = side_point(t, car.sim);
                    for _ in 0..AGENTS_PER_CAR {
                        *spawned += 1;
                        let mut p = Pedestrian::new(0x9_0000 ^ *spawned, Task::Search { center, radius_m, first: true }, POLICE_SPEED);
                        let mut e = commands.spawn((
                            Name::new(format!("policía {}", *spawned)),
                            Police { arrived: true, sees_player: false, car: Some(ce) },
                            Transform::from_xyz(from[0], from[1] + HALF_HEIGHT, from[2]),
                            Visibility::Hidden,
                        ));
                        if visual.is_some() {
                            // Avatar Rocketbox de policía (fase 2): alterna
                            // Police_Male_01/07, sin gorra de capitán blanco.
                            e.insert(crate::rocketbox::RocketboxAvatar::new(
                                crate::rocketbox::police_identity(*spawned),
                                0x9_0000 ^ *spawned,
                                -HALF_HEIGHT,
                                std::f32::consts::PI,
                            ));
                        }
                        let id = e.id();
                        if car.sim == 1 {
                            // Plaza: directo al centro buscado, sin navegación
                            // de parcelas (el hilo solo conoce el distrito 0).
                            p.placed = true;
                            p.pending = false;
                            p.route = vec![from, center];
                            p.next = 1;
                            e.insert(Visibility::Inherited);
                        } else if let Some(req) = p.request(id, Some(from)) {
                            p.pending = true;
                            let _ = service.tx.send(req);
                        }
                        e.insert(p);
                        car.crew_out.push(id);
                    }
                    car.state = CarState::Deployed;
                }
            }
            CarState::Deployed => {
                // El jugador huye en coche: la dotación vuelve para seguirle.
                if chasing_car && dist.is_some_and(|d| d > RECALL_RANGE_M) {
                    recall_crew(&car, t, &mut police, &mut holds);
                    recall(&mut car, false, &mut traffic);
                }
            }
            CarState::Recalling { leave } => {
                if car.crew_out.is_empty() {
                    if leave {
                        recall(&mut car, true, &mut traffic);
                    } else {
                        car.state = CarState::Responding;
                        car.target = None;
                    }
                }
            }
            CarState::Leaving => {
                // Desaparece fuera de la vista del jugador.
                if dist.is_none_or(|d| d >= radius_m) {
                    traffic.0[car.sim].remove(car.vehicle);
                    commands.entity(ce).despawn();
                }
            }
        }
    }
}

/// Distancia de `p` al segmento `a`–`b` (en planta).
fn point_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

/// Eje (en planta) de una cápsula que envuelve un vehículo de `length` × `width` orientado por `t`.
fn axis(t: &Transform, length: f32, width: f32) -> (Vec2, Vec2) {
    let f = t.rotation * Vec3::NEG_Z;
    let f = Vec2::new(f.x, f.z).normalize_or_zero() * (length - width) / 2.0;
    let c = Vec2::new(t.translation.x, t.translation.z);
    (c - f, c + f)
}

/// Distancia entre dos segmentos en planta (0 si se cortan).
fn segment_segment(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> f32 {
    let cross = |o: Vec2, p: Vec2, q: Vec2| (p - o).perp_dot(q - o);
    let (d1, d2, d3, d4) = (cross(b.0, b.1, a.0), cross(b.0, b.1, a.1), cross(a.0, a.1, b.0), cross(a.0, a.1, b.1));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return 0.0;
    }
    point_segment(a.0, b.0, b.1).min(point_segment(a.1, b.0, b.1)).min(point_segment(b.0, a.0, a.1)).min(point_segment(b.1, a.0, a.1))
}

#[allow(clippy::too_many_arguments)]
fn arrest(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<Chase>,
    mut alert: ResMut<Alert>,
    respawn: Option<Res<RespawnPoint>>,
    driving: Option<ResMut<Driving>>,
    mut notice: MessageWriter<Notice>,
    mut player: Query<(Entity, &mut Transform, Option<&mut LinearVelocity>, Option<&mut Visibility>), (With<PlayerCharacter>, Without<Police>, Without<PoliceCar>, Without<Vehicle>)>,
    vehicles: Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<PlayerCharacter>, Without<Police>, Without<PoliceCar>)>,
    police: Query<(&Pedestrian, &Transform), (With<Police>, Without<PoliceCar>)>,
    cars: Query<&Transform, (With<PoliceCar>, Without<Police>)>,
) {
    let Ok((pe, mut pt, vel, vis)) = player.single_mut() else { return };
    if alert.0.level == 0 {
        state.arrest_s = 0.0;
        return;
    }
    let car = driving.as_ref().and_then(|d| d.0).and_then(|v| vehicles.get(v).ok());
    let near = match car {
        // En coche: parado, con un agente o un coche de policía al lado (decisión 2.37).
        Some((vt, vv)) => {
            let me = axis(vt, CHASSIS_SIZE_M.z, CHASSIS_SIZE_M.x);
            let r = CHASSIS_SIZE_M.x / 2.0;
            vv.map_or(0.0, |v| v.0.length()) < CAR_STOPPED_MS
                && (police.iter().any(|(p, t)| p.placed && point_segment(Vec2::new(t.translation.x, t.translation.z), me.0, me.1) - r <= CAR_ARREST_RANGE_M)
                    || cars.iter().any(|t| segment_segment(me, axis(t, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M)) - r - VEHICLE_WIDTH_M / 2.0 <= CAR_ARREST_RANGE_M))
        }
        None if driving.as_ref().is_some_and(|d| d.0.is_some()) => false,
        None => {
            let pf = pt.translation - Vec3::Y * FLOAT_HEIGHT_M;
            police.iter().any(|(p, t)| {
                let f = Vec3::from_array(foot(t));
                p.placed && f.with_y(0.0).distance(pf.with_y(0.0)) <= ARREST_RANGE_M && (f.y - pf.y).abs() <= ARREST_DY_M
            })
        }
    };
    state.arrest_s = if near { state.arrest_s + time.delta_secs() } else { 0.0 };
    if state.arrest_s < ARREST_TIME_S {
        return;
    }
    state.arrest_s = 0.0;
    state.seen = false;
    state.arrests += 1;
    alert.0.clear();
    // Sale del coche (como al bajar con F) y reaparece a pie.
    if let Some(mut d) = driving {
        if d.0.take().is_some() {
            commands.entity(pe).remove::<(RigidBodyDisabled, ColliderDisabled)>();
            if let Some(mut vis) = vis {
                *vis = Visibility::Inherited;
            }
        }
    }
    if let Some(r) = respawn {
        pt.translation = r.0 + Vec3::Y * FLOAT_HEIGHT_M;
        if let Some(mut v) = vel {
            v.0 = Vec3::ZERO;
        }
    }
    notice.write(Notice("Detenido. La alerta queda a 0".into()));
}

/// Retira a los agentes que han terminado: los que vuelven a su coche suben a él.
fn retire(mut commands: Commands, police: Query<(Entity, &Pedestrian, &Police)>, mut cars: Query<&mut PoliceCar>) {
    for (e, p, pol) in &police {
        if p.done {
            if let Some(mut car) = pol.car.and_then(|c| cars.get_mut(c).ok()) {
                car.crew_out.retain(|x| *x != e);
            }
            commands.entity(e).despawn();
        }
    }
}

/// Destello alterno azul y rojo mientras la sirena está activa.
fn flash(
    time: Res<Time>,
    visual: Option<Res<CarVisual>>,
    cars: Query<(&PoliceCar, &Children)>,
    mut beacons: Query<(&Beacon, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let Some(vis) = visual else { return };
    let phase = (time.elapsed_secs() / FLASH_PERIOD_S) as u32 % 2 == 0;
    for (car, children) in &cars {
        let on = car.state != CarState::Leaving;
        for c in children.iter() {
            if let Ok((b, mut m)) = beacons.get_mut(c) {
                let lit = on && (b.blue == phase);
                let k = if !lit { 0 } else if b.blue { 1 } else { 2 };
                if m.0 != vis.lamps[k] {
                    m.0 = vis.lamps[k].clone();
                }
            }
        }
    }
}
