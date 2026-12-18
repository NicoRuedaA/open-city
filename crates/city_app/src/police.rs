//! Policía en el juego (Fase 3, decisión 2.35). Acude a la última posición denunciada
//! (`city_sim::witness::PoliceAlert::last_position`) con [`AGENTS_PER_LEVEL`] agentes por nivel de
//! alerta: aparecen fuera de la vista (a `witness_sight_radius_m` o más), van primero a la acera de
//! la parcela del evento y después buscan por las parcelas cercanas. Si la alerta baja, sobran
//! agentes y se retiran a una acera, donde desaparecen. Hasta que llega el primer agente, la alerta
//! no baja ([`CooldownHold`]).
//!
//! Los agentes usan la navegación y el movimiento de los peatones (`crate::pedestrian`).
//! Limitaciones: van a pie; no persiguen ni detienen al jugador.

use crate::pedestrian::{foot, NavService, Pedestrian, Task, HALF_HEIGHT};
use crate::player::Notice;
use crate::witness::{Alert, CooldownHold, WitnessConfig};
use bevy::prelude::*;

/// Agentes por nivel de alerta (máx. 5 × 2 = 10). Provisional, aprobado el 2026-12-18 (decisión 2.35).
pub const AGENTS_PER_LEVEL: u32 = 2;
/// Velocidad de los agentes (m/s), a la carrera. Provisional, aprobado el 2026-12-18 (decisión 2.35).
pub const POLICE_SPEED: f32 = 3.0;

#[derive(Component, Debug, Default)]
pub struct Police {
    /// Ha terminado su primera ruta (llegada a la zona del evento).
    pub arrived: bool,
}

pub struct PolicePlugin;

impl Plugin for PolicePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Notice>().add_systems(Update, (dispatch, retire).chain());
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
    mut last: Local<Option<[f32; 3]>>,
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
    hold.0 = a.level > 0 && !police.iter().any(|(_, p, pol, _)| searching(p) && pol.arrived);
    // Nueva posición denunciada: los agentes en búsqueda van directos a ella.
    let moved = a.last_position.is_some() && a.last_position != *last;
    *last = a.last_position;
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

/// Retira a los agentes que han terminado su retirada.
fn retire(mut commands: Commands, police: Query<(Entity, &Pedestrian), With<Police>>) {
    for (e, p) in &police {
        if p.done {
            commands.entity(e).despawn();
        }
    }
}
