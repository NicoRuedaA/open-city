//! Policía en el juego (Fase 3, decisión 2.35). Acude a la última posición denunciada
//! (`city_sim::witness::PoliceAlert::last_position`) con [`AGENTS_PER_LEVEL`] agentes por nivel de
//! alerta: aparecen fuera de la vista (a `witness_sight_radius_m` o más), van primero a la acera de
//! la parcela del evento y después buscan por las parcelas cercanas. Si la alerta baja, sobran
//! agentes y se retiran a una acera, donde desaparecen. Hasta que llega el primer agente, la alerta
//! no baja ([`CooldownHold`]).
//!
//! Persecución (decisión 2.36): con alerta, cada [`SEE_PERIOD_S`] se comprueba qué agentes ven al
//! jugador (a `witness_sight_radius_m` o menos, con línea de visión). Mientras alguno le ve, la
//! alerta no baja y su posición pasa a ser la última conocida; los que le ven van hacia él (en
//! línea recta si están a la misma altura, si no por la red peatonal). Si ninguno le ve, todos van
//! a la última posición vista y empieza la cuenta atrás. A pie, un agente a [`ARREST_RANGE_M`] o
//! menos durante [`ARREST_TIME_S`] le detiene: la alerta vuelve a 0, los agentes se retiran y el
//! jugador reaparece en [`RespawnPoint`]. En el coche no pueden detenerle.
//!
//! Los agentes usan la navegación y el movimiento de los peatones (`crate::pedestrian`).
//! Limitaciones: van a pie (el jugador corre a 5 m/s y ellos a 3 m/s).

use crate::pedestrian::{foot, release_door, NavRequest, NavService, Pedestrian, Task, HALF_HEIGHT};
use crate::player::{Driving, Notice};
use crate::witness::{Alert, CooldownHold, WitnessConfig};
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::Vehicle;
use city_sim::witness::EYE_HEIGHT_M;
use city_stream::DoorHolds;

/// Distancia de detención (m) y tiempo seguido a esa distancia (s). Aprobados el 2026-12-18
/// (decisión 2.36).
pub const ARREST_RANGE_M: f32 = 1.5;
pub const ARREST_TIME_S: f32 = 2.0;
/// Desnivel máximo entre agente y jugador para la detención (m): misma planta.
const ARREST_DY_M: f32 = 1.0;
/// Periodo de la comprobación de visión del jugador (s). Detalle técnico: la línea de visión se
/// calcula en el hilo de navegación.
pub const SEE_PERIOD_S: f32 = 0.2;
/// Desnivel máximo para ir hacia el jugador en línea recta (m); mayor, por la red peatonal.
const DIRECT_CHASE_DY_M: f32 = 0.5;

/// Pies del jugador al reaparecer tras una detención.
#[derive(Resource, Debug, Clone, Copy)]
pub struct RespawnPoint(pub Vec3);

/// Estado de la persecución.
#[derive(Resource, Debug, Default)]
pub struct Chase {
    /// Algún agente ve al jugador (última comprobación).
    pub seen: bool,
    /// Tiempo seguido con un agente a distancia de detención (s).
    pub arrest_s: f32,
    /// Detenciones (para pruebas y avisos).
    pub arrests: u32,
}

/// Agentes por nivel de alerta (máx. 5 × 2 = 10). Provisional, aprobado el 2026-12-18 (decisión 2.35).
pub const AGENTS_PER_LEVEL: u32 = 2;
/// Velocidad de los agentes (m/s), a la carrera. Provisional, aprobado el 2026-12-18 (decisión 2.35).
pub const POLICE_SPEED: f32 = 3.0;

#[derive(Component, Debug, Default)]
pub struct Police {
    /// Ha terminado su primera ruta (llegada a la zona del evento) o ha visto al jugador.
    pub arrived: bool,
    /// Ve al jugador (última comprobación).
    pub sees_player: bool,
}

pub struct PolicePlugin;

impl Plugin for PolicePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Notice>().init_resource::<Chase>().add_systems(Update, (dispatch, look_for_player, chase, arrest, retire).chain());
    }
}

fn searching(p: &Pedestrian) -> bool {
    matches!(p.task, Task::Search { .. })
}

#[allow(clippy::too_many_arguments)]
fn dispatch(
    mut commands: Commands,
    alert: Res<Alert>,
    cfg: Option<Res<WitnessConfig>>,
    service: Res<NavService>,
    mut hold: ResMut<CooldownHold>,
    mut notice: MessageWriter<Notice>,
    chase_state: Res<Chase>,
    mut last_reports: Local<u32>,
    mut spawned: Local<u64>,
    mut visual: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut police: Query<(Entity, &mut Pedestrian, &mut Police, &Transform)>,
) {
    let Some(cfg) = cfg else { return };
    let radius_m = cfg.0.sight_m;
    let a = &alert.0;
    let wanted = a.level as usize * AGENTS_PER_LEVEL as usize;
    // Llegadas: primera ruta de búsqueda terminada.
    for (_, p, mut pol, _) in &mut police {
        if !pol.arrived && searching(&p) && p.placed && !p.pending && p.next >= p.route.len() && !p.route.is_empty() {
            pol.arrived = true;
        }
    }
    let active: Vec<Entity> = police.iter().filter(|(_, p, _, _)| searching(p)).map(|(e, ..)| e).collect();
    // Con alerta, este sistema despacha agentes en este mismo fotograma: la retención no depende de
    // que ya existan (los recién creados aún no aparecen en la consulta).
    // Mientras algún agente ve al jugador, la alerta tampoco baja (decisión 2.36).
    hold.0 = a.level > 0 && (chase_state.seen || !police.iter().any(|(_, p, pol, _)| searching(p) && pol.arrived));
    // Denuncia nueva: los agentes en búsqueda van directos a su posición. (Los avistamientos del
    // jugador los gestiona `chase`.)
    let moved = a.last_position.is_some() && a.reports != *last_reports;
    *last_reports = a.reports;
    let Some(center) = a.last_position else {
        // Sin alerta: todos se retiran.
        for (_, mut p, ..) in &mut police {
            if searching(&p) {
                leave(&mut p);
            }
        }
        return;
    };
    if moved {
        for (e, mut p, _, t) in &mut police {
            if searching(&p) {
                p.task = Task::Search { center, radius_m, first: true };
                if p.placed && !p.pending {
                    if let Some(req) = p.request(e, Some(foot(t))) {
                        p.pending = true;
                        let _ = service.tx.send(req);
                    }
                }
            }
        }
    }
    if active.len() < wanted {
        if visual.is_none() {
            if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
                *visual = Some((meshes.add(Capsule3d::new(0.25, 1.2)), materials.add(Color::srgb(0.1, 0.2, 0.75))));
            }
        }
        for _ in active.len()..wanted {
            *spawned += 1;
            let mut p = Pedestrian::new(0x9_0000 ^ *spawned, Task::Search { center, radius_m, first: true }, POLICE_SPEED);
            let mut e = commands.spawn((Name::new(format!("policía {}", *spawned)), Police::default(), Transform::from_xyz(0.0, HALF_HEIGHT, 0.0), Visibility::Hidden));
            if let Some((mesh, mat)) = visual.as_ref() {
                e.insert((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone())));
            }
            let id = e.id();
            if let Some(req) = p.request(id, None) {
                let _ = service.tx.send(req);
            }
            e.insert(p);
        }
        notice.write(Notice(format!("Policía en camino: {wanted} agentes")));
    } else if active.len() > wanted {
        // Sobran: se retiran los últimos en llegar.
        for e in active.iter().rev().take(active.len() - wanted) {
            if let Ok((_, mut p, ..)) = police.get_mut(*e) {
                leave(&mut p);
            }
        }
    }
}

/// Pasa a retirada: termina la ruta actual y `walk` pide la ruta a una acera.
fn leave(p: &mut Pedestrian) {
    p.task = Task::Leave { sent: false };
}

/// Centro del jugador o, si conduce, del vehículo; y si conduce.
fn suspect(
    player: &Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>)>,
    driving: Option<&Driving>,
    vehicles: &Query<&Transform, (With<Vehicle>, Without<Police>, Without<PlayerCharacter>)>,
) -> Option<(Vec3, bool)> {
    match driving.and_then(|d| d.0) {
        Some(v) => vehicles.get(v).ok().map(|t| (t.translation, true)),
        None => player.single().ok().map(|t| (t.translation, false)),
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
    player: Query<&Transform, (With<PlayerCharacter>, Without<Police>, Without<Vehicle>)>,
    vehicles: Query<&Transform, (With<Vehicle>, Without<Police>, Without<PlayerCharacter>)>,
    police: Query<(Entity, &Pedestrian, &Transform), With<Police>>,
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
    let Some((target, _)) = suspect(&player, driving.as_deref(), &vehicles) else { return };
    let eyes: Vec<(Entity, [f32; 3])> = police
        .iter()
        .filter(|(_, p, _)| p.placed && searching(p))
        .map(|(e, _, t)| {
            let f = foot(t);
            (e, [f[0], f[1] + EYE_HEIGHT_M, f[2]])
        })
        .collect();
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
fn arrest(
    time: Res<Time>,
    mut state: ResMut<Chase>,
    mut alert: ResMut<Alert>,
    respawn: Option<Res<RespawnPoint>>,
    driving: Option<Res<Driving>>,
    mut notice: MessageWriter<Notice>,
    mut player: Query<(&mut Transform, Option<&mut LinearVelocity>), (With<PlayerCharacter>, Without<Police>)>,
    police: Query<(&Pedestrian, &Transform), With<Police>>,
) {
    let in_car = driving.is_some_and(|d| d.0.is_some());
    let Ok((mut pt, vel)) = player.single_mut() else { return };
    if alert.0.level == 0 || in_car {
        state.arrest_s = 0.0;
        return;
    }
    let pf = pt.translation - Vec3::Y * FLOAT_HEIGHT_M;
    let near = police.iter().any(|(p, t)| {
        let f = Vec3::from_array(foot(t));
        p.placed && f.with_y(0.0).distance(pf.with_y(0.0)) <= ARREST_RANGE_M && (f.y - pf.y).abs() <= ARREST_DY_M
    });
    state.arrest_s = if near { state.arrest_s + time.delta_secs() } else { 0.0 };
    if state.arrest_s < ARREST_TIME_S {
        return;
    }
    state.arrest_s = 0.0;
    state.seen = false;
    state.arrests += 1;
    alert.0.clear();
    if let Some(r) = respawn {
        pt.translation = r.0 + Vec3::Y * FLOAT_HEIGHT_M;
        if let Some(mut v) = vel {
            v.0 = Vec3::ZERO;
        }
    }
    notice.write(Notice("Detenido. La alerta queda a 0".into()));
}

/// Retira a los agentes que han terminado su retirada.
fn retire(mut commands: Commands, police: Query<(Entity, &Pedestrian), With<Police>>) {
    for (e, p) in &police {
        if p.done {
            commands.entity(e).despawn();
        }
    }
}
