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
//!
//! **Reacciones (MVP GTA punto 4).** Con el sospechoso a la vista los
//! agentes no se dispersan buscando al azar: los dos más cercanos cierran
//! hasta distancia de detención y el resto le rodea en posiciones repartidas
//! alrededor, a una distancia que crece con las estrellas
//! ([`standoff_m`]: con 5 mantienen 9 m en vez de amontonarse encima).
//! Mirando al sospechoso cuando llegan a su posición. Sin verle, buscan
//! alrededor de la última posición conocida en un radio acotado
//! ([`search_radius_m`], antes el radio de vista entero: se alejaban).
//! Llegar a cada posición es por la red peatonal en el distrito
//! ([`NavRequest::ToNearest`], sin atravesar paredes; recta solo en el
//! tramo final con línea de visión) y esquivando vehículos al caminar
//! (`crate::pedestrian`). Con 3+ estrellas y el sospechoso a pie o parado,
//! las patrullas también se reparten en anillo alrededor en vez de apuntar
//! todas al mismo punto. La policía no huye de disparos ni explosiones:
//! mantiene posiciones y sigue cerrando.

use crate::driving::KnockedDown;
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
/// Antes 30 m: la dotación tardaba en volver al coche y reanudar la
/// persecución en coche cuando el sospechoso huía conduciendo.
const RECALL_RANGE_M: f32 = 20.0;
const RETARGET_M: f32 = 5.0;

/// Radio de búsqueda a pie alrededor de la última posición conocida (m),
/// según estrellas. Antes se buscaba en todo el radio de vista (60 m) y
/// los agentes se alejaban del sospechoso.
pub fn search_radius_m(level: u8) -> f32 {
    12.0 + 3.0 * level.min(MAX_ALERT_LEVEL) as f32
}

/// Distancia del anillo de agentes que cubren alrededor del sospechoso a
/// la vista (m), según estrellas: a más estrellas, más distancia de
/// seguridad mantienen mientras los dos más cercanos cierran a detener.
pub fn standoff_m(level: u8) -> f32 {
    match level {
        0 | 1 => 2.5,
        2 => 3.5,
        3 => 5.0,
        4 => 7.0,
        _ => 9.0,
    }
}

/// Posiciones del anillo: repartidas por igual alrededor de `center` a
/// `radius_m`, en el mismo orden angular que las orientaciones actuales
/// (`bearings`, rad) para que nadie cruce por delante de otro a su puesto.
pub fn ring_slots(center: Vec3, radius_m: f32, bearings: &[f32]) -> Vec<Vec3> {
    if bearings.is_empty() {
        return Vec::new();
    }
    let base = bearings[0];
    bearings
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let ang = base + i as f32 * std::f32::consts::TAU / bearings.len() as f32;
            center + Vec3::new(ang.cos() * radius_m, 0.0, ang.sin() * radius_m)
        })
        .collect()
}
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
    /// Última posición asignada alrededor del sospechoso (pies), para no
    /// repedir ruta de navegación cada fotograma.
    slot: Option<[f32; 3]>,
    /// Espera antes de repedir ruta a su posición (s).
    repath_in: f32,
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
            .add_systems(Update, (dispatch, look_for_player, chase, position_agents, drive_cars, arrest.run_if(not(resource_exists::<crate::diag::EscenaPrueba>)), retire, flash).chain().run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida));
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
                                p.task = Task::Search { center, radius_m: search_radius_m(a.level), first: true };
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
    if cfg.is_none() {
        return;
    }
    let Ok(rx) = service.seen_rx.lock() else { return };
    while let Ok(r) = rx.try_recv() {
        let was_seen = state.seen;
        state.seen = !r.seen.is_empty() && alert.0.level > 0;
        let target_foot = [r.target[0], r.target[1] - FLOAT_HEIGHT_M, r.target[2]];
        for (e, mut p, mut pol, _) in &mut police {
            pol.sees_player = r.seen.contains(&e);
            if !searching(&p) {
                continue;
            }
            if state.seen {
                // La búsqueda pasa a la posición del jugador; el movimiento
                // (cerrar, rodear, mantener distancia) lo pone
                // `position_agents` cada fotograma.
                p.task = Task::Search { center: target_foot, radius_m: search_radius_m(alert.0.level), first: true };
                if pol.sees_player {
                    pol.arrived = true;
                }
            } else if was_seen {
                // Le han perdido de vista: todos a la última posición conocida.
                if let Some(c) = alert.0.last_position {
                    p.task = Task::Search { center: c, radius_m: search_radius_m(alert.0.level), first: true };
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

/// Con el sospechoso a la vista, posiciones alrededor de él (punto 4):
/// los dos agentes más cercanos cierran hasta distancia de detención; el
/// resto le rodea a [`standoff_m`] según estrellas, mirándole al llegar.
/// Sin verle no toca nada (sigue la búsqueda acotada). Si el sospechoso
/// huye en coche, los agentes a pie mantienen posición y le miran (la
/// vuelta al coche y la persecución en coche son de `drive_cars`); la
/// evitación de vehículos al caminar impide que el coche les atraviese.
#[allow(clippy::too_many_arguments)]
fn position_agents(
    time: Res<Time>,
    alert: Res<Alert>,
    state: Res<Chase>,
    service: Res<NavService>,
    mut holds: ResMut<DoorHolds>,
    driving: Option<Res<Driving>>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>, Without<PoliceCar>)>,
    vehicles: Query<(&Transform, Option<&LinearVelocity>), (With<Vehicle>, Without<Police>, Without<PlayerCharacter>, Without<PoliceCar>)>,
    mut police: Query<(Entity, &mut Pedestrian, &mut Police, &mut Transform), Without<KnockedDown>>,
) {
    let level = alert.0.level;
    if level == 0 || !state.seen {
        return;
    }
    let Some((suspect_pos, in_car, suspect_vel)) = suspect(&player, driving.as_deref(), &vehicles) else { return };
    let dt = time.delta_secs();
    let suspect_foot = suspect_pos - Vec3::Y * FLOAT_HEIGHT_M;
    let driving_fast = in_car && suspect_vel.with_y(0.0).length() >= CAR_STOPPED_MS;
    // Agentes en búsqueda y colocados, por distancia al sospechoso.
    let mut agents: Vec<(Entity, f32)> = police
        .iter()
        .filter(|(_, p, _, _)| p.placed && searching(p))
        .map(|(e, _, _, t)| (e, t.translation.with_y(0.0).distance(suspect_pos.with_y(0.0))))
        .collect();
    agents.sort_by(|a, b| a.1.total_cmp(&b.1));
    let arresters = if agents.len() <= 2 { agents.len() } else { 2 };
    // Anillo: puestos repartidos en orden angular de los agentes que cubren.
    let mut ring: Vec<(Entity, f32)> = agents[arresters.min(agents.len())..]
        .iter()
        .filter_map(|(e, _)| {
            police.get(*e).ok().map(|(_, _, _, t)| {
                let d = t.translation - suspect_pos;
                (*e, d.z.atan2(d.x))
            })
        })
        .collect();
    ring.sort_by(|a, b| a.1.total_cmp(&b.1));
    let bearings: Vec<f32> = ring.iter().map(|(_, b)| *b).collect();
    let slots = ring_slots(suspect_foot, standoff_m(level), &bearings);
    let speed = (POLICE_SPEED + 0.22 * (level.saturating_sub(1)) as f32).min(4.0);
    for (i, (e, _)) in agents.iter().enumerate() {
        let Ok((_, mut p, mut pol, mut t)) = police.get_mut(*e) else { continue };
        p.speed = speed;
        pol.repath_in -= dt;
        let face_suspect = |t: &mut Transform| {
            let flat = (suspect_pos - t.translation).with_y(0.0);
            if flat.length_squared() > 0.04 {
                t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, flat.normalize());
            }
        };
        if driving_fast {
            // No perseguir un coche en marcha a pie ni meterse delante:
            // mantener posición mirándole hasta volver al coche.
            p.next = p.route.len();
            p.rest_s = 0.5;
            face_suspect(&mut t);
            continue;
        }
        let slot = if i < arresters {
            // Cierre a detención desde su propia orientación (sin cruzar).
            let bearing = (t.translation - suspect_pos).with_y(0.0).normalize_or_zero();
            let bearing = if bearing == Vec3::ZERO { Vec3::X } else { bearing };
            let dist = if in_car { 2.6 } else { 1.1 };
            suspect_foot + bearing * dist
        } else {
            let k = ring.iter().position(|(re, _)| re == e).unwrap_or(0);
            slots.get(k).copied().unwrap_or(suspect_foot)
        };
        let f = foot(&t);
        let dist_slot = Vec3::from_array(f).with_y(0.0).distance(slot.with_y(0.0));
        if dist_slot < 0.35 {
            // En su puesto: quieto, mirando al sospechoso, sin pedir
            // búsqueda que le aleje.
            p.next = p.route.len();
            p.rest_s = 0.5;
            face_suspect(&mut t);
            continue;
        }
        let plaza = slot.x >= 256.0;
        let direct = plaza || (pol.sees_player && dist_slot <= 8.0 && (slot.y - f[1]).abs() <= DIRECT_CHASE_DY_M);
        if direct {
            // Tramo final con línea de visión (o plaza abierta): recta al
            // puesto, esquivando coches al caminar (`walk`).
            release_door(&mut p, &mut holds);
            p.pending = false;
            p.route = vec![f, slot.to_array()];
            p.doors.clear();
            p.parcels.clear();
            p.next = 1;
            p.rest_s = 0.5;
            pol.slot = Some(slot.to_array());
        } else if !p.pending && pol.repath_in <= 0.0 {
            // Por la red peatonal hasta el puesto o lo más cerca posible:
            // sin atravesar paredes ni quedarse sin ruta.
            let moved = pol.slot.is_none_or(|s| Vec3::from_array(s).with_y(0.0).distance(slot.with_y(0.0)) > 3.0);
            if moved || p.next >= p.route.len() {
                pol.slot = Some(slot.to_array());
                pol.repath_in = 1.4;
                p.pending = true;
                let _ = service.tx.send(NavRequest::ToNearest { ped: *e, from: f, to: slot.to_array() });
            }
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
    // Orden estable de las patrullas en camino, para repartirlas en anillo
    // alrededor del sospechoso con 3+ estrellas.
    let mut responding: Vec<Entity> = cars.iter().filter(|(_, c, _)| c.state == CarState::Responding).map(|(e, ..)| e).collect();
    responding.sort_by_key(|e| e.to_bits());
    for (ce, mut car, t) in &mut cars {
        // Dotación que ya no existe (retirada por otro sistema).
        car.crew_out.retain(|e| police.contains(*e));
        let here = t.translation.with_y(0.0);
        let dist = suspect.map(|(p, ..)| p.with_y(0.0).distance(here));
        let chasing_car = state.seen && suspect.is_some_and(|(_, in_car, v)| in_car && v.length() >= CAR_STOPPED_MS);
        match car.state {
            CarState::Responding => {
                let target = match (state.seen, suspect) {
                    // 3+ estrellas y sospechoso conduciendo: interceptación
                    // por delante.
                    (true, Some((p, true, vel))) if alert.0.level >= 3 && vel.with_y(0.0).length() >= CAR_STOPPED_MS => {
                        Some(xz(p + vel.with_y(0.0) * 1.6))
                    }
                    // 3+ estrellas y sospechoso a pie o parado: las patrullas
                    // se reparten en anillo alrededor (desde ahí baja la
                    // dotación y rodea a pie), no todas al mismo punto.
                    (true, Some((p, ..))) if alert.0.level >= 3 => {
                        let n = responding.len().max(1);
                        let k = responding.iter().position(|e| *e == ce).unwrap_or(0);
                        let ang = 0.6 + k as f32 * std::f32::consts::TAU / n as f32;
                        let r = 8.0 + alert.0.level as f32;
                        Some(xz(p + Vec3::new(ang.cos() * r, 0.0, ang.sin() * r)))
                    }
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
                        let mut p = Pedestrian::new(0x9_0000 ^ *spawned, Task::Search { center, radius_m: search_radius_m(alert.0.level), first: true }, POLICE_SPEED);
                        let mut e = commands.spawn((
                            Name::new(format!("policía {}", *spawned)),
                            Police { arrived: true, sees_player: false, car: Some(ce), ..default() },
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
    (respawn, grace): (Option<Res<RespawnPoint>>, Option<ResMut<crate::respawn::RespawnGrace>>),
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
        if let Some(mut g) = grace {
            g.start();
        }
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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standoff_and_search_radius_scale_with_stars() {
        assert_eq!(standoff_m(1), 2.5);
        assert_eq!(standoff_m(5), 9.0);
        assert!(standoff_m(5) > standoff_m(3) && standoff_m(3) > standoff_m(1));
        // Buscar ya no es alejarse 60 m: radio acotado según estrellas.
        assert!(search_radius_m(5) <= 30.0 && search_radius_m(1) < search_radius_m(5));
        // Anillo: puestos sobre el círculo, repartidos y distintos.
        let slots = ring_slots(Vec3::new(300.0, 0.0, 0.0), 9.0, &[0.0, 1.0, 2.0, 3.0]);
        assert_eq!(slots.len(), 4);
        for s in &slots {
            assert!((s.with_y(0.0).distance(Vec3::new(300.0, 0.0, 0.0)) - 9.0).abs() < 1e-4);
        }
        assert!(slots[0].distance(slots[1]) > 5.0);
    }

    /// Con 5 estrellas y el sospechoso a la vista (plaza): los dos agentes
    /// más cercanos cierran a distancia de detención y el resto rodea a
    /// 9 m, nadie sale buscando al azar lejos.
    #[test]
    fn agents_close_in_and_surround_at_five_stars() {
        use bevy::time::TimeUpdateStrategy;
        let (service, _req_rx) = crate::pedestrian::test_nav_service();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)))
            .insert_resource(service)
            .init_resource::<DoorHolds>()
            .insert_resource(Driving(None))
            .add_systems(Update, position_agents);
        let mut alert = Alert::default();
        alert.0.level = 5;
        app.insert_resource(alert);
        app.insert_resource(Chase { seen: true, ..default() });
        // Sospechoso a pie en la plaza (x >= 256: puestos directos).
        app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(300.0, FLOAT_HEIGHT_M, 0.0)));
        let mut agents = Vec::new();
        for i in 0..6 {
            let ang = i as f32 * std::f32::consts::TAU / 6.0;
            let pos = Vec3::new(300.0 + ang.cos() * 20.0, HALF_HEIGHT, ang.sin() * 20.0);
            let mut ped = Pedestrian::new(i as u64, Task::Search { center: [300.0, 0.0, 0.0], radius_m: search_radius_m(5), first: false }, POLICE_SPEED);
            ped.placed = true;
            ped.pending = false;
            let pol = Police { arrived: true, sees_player: true, ..default() };
            agents.push(app.world_mut().spawn((ped, pol, Transform::from_translation(pos))).id());
        }
        app.update();
        app.update();
        let mut slot_dists: Vec<f32> = agents
            .iter()
            .map(|e| {
                let p = app.world().get::<Pedestrian>(*e).unwrap();
                let slot = *p.route.last().expect("puesto asignado");
                Vec3::from_array(slot).with_y(0.0).distance(Vec3::new(300.0, 0.0, 0.0))
            })
            .collect();
        slot_dists.sort_by(|a, b| a.total_cmp(b));
        assert!(slot_dists[0] <= ARREST_RANGE_M && slot_dists[1] <= ARREST_RANGE_M, "dos cierran a detener: {slot_dists:?}");
        for d in &slot_dists[2..] {
            assert!((d - standoff_m(5)).abs() < 0.01, "anillo a 9 m: {slot_dists:?}");
        }
        // Velocidad según estrellas, sin huir: todos con puesto cerca.
        for e in &agents {
            assert!(app.world().get::<Pedestrian>(*e).unwrap().speed > POLICE_SPEED);
        }
    }
}
