//! Testigos y alerta policial en el juego (Fase 3, decisión 2.34). Cada `WorldDelta` de
//! destrucción ([`DeltaEvent`]) se envía al hilo de navegación, que decide qué peatones lo
//! perciben (radios de `budgets.toml` y línea de visión). Cada testigo se para mirando el evento y,
//! tras `REPORT_DELAY_S`, avisa: la alerta ([`Alert`]) sube un nivel por evento denunciado y baja
//! con el tiempo (`city_sim::witness`).

use crate::pedestrian::{NavRequest, NavService, Panic, Pedestrian, Witnessing};
use crate::police::Police;
use crate::player::Notice;
use bevy::prelude::*;
use city_sim::witness::{disturbance, PerceptionRadii, PoliceAlert, EYE_HEIGHT_M, MAX_ALERT_LEVEL, REPORT_DELAY_S};
use city_types::WorldDelta;

/// `WorldDelta` aplicado en el juego, para los testigos. Lo emite quien registra el delta.
#[derive(Message, Debug, Clone)]
pub struct DeltaEvent(pub WorldDelta);

/// Radios de percepción (`budgets.toml`). Sin este recurso no hay testigos (valor pendiente).
#[derive(Resource, Debug, Clone, Copy)]
pub struct WitnessConfig(pub PerceptionRadii);

#[derive(Resource, Debug, Default)]
pub struct Alert(pub PoliceAlert);

/// Mientras sea `true`, la alerta no baja: la policía va de camino y aún no ha llegado ningún
/// agente (lo mantiene `crate::police`). Decisión 2.35.
#[derive(Resource, Debug, Default)]
pub struct CooldownHold(pub bool);

pub struct WitnessPlugin;

impl Plugin for WitnessPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<DeltaEvent>()
            .add_message::<Notice>()
            .init_resource::<Alert>()
            .init_resource::<CooldownHold>()
            .add_systems(Update, (send_disturbances, receive_sightings, report.run_if(crate::tourist::playing), cool_down).chain().run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida));
    }
}

fn send_disturbances(
    mut events: MessageReader<DeltaEvent>,
    cfg: Option<Res<WitnessConfig>>,
    service: Res<NavService>,
    mut next_id: Local<u64>,
    peds: Query<(Entity, &Pedestrian, &Transform), (Without<Police>, Without<crate::driving::KnockedDown>)>,
) {
    let Some(cfg) = cfg else {
        events.clear();
        return;
    };
    for DeltaEvent(delta) in events.read() {
        let Some(loud) = disturbance(delta) else { continue };
        let node = match delta {
            WorldDelta::WallBreached { node_id, .. } | WorldDelta::NodeDamaged { node_id, .. } => Some(node_id.0),
            _ => None,
        };
        *next_id += 1;
        let eyes = peds
            .iter()
            .filter(|(_, p, _)| p.placed && p.witness.is_none())
            .map(|(e, _, t)| (e, [t.translation.x, t.translation.y - crate::pedestrian::HALF_HEIGHT + EYE_HEIGHT_M, t.translation.z]))
            .collect();
        let _ = service.tx.send(NavRequest::Disturbance { event: *next_id, parcel: delta.parcel_id(), node, loud, radii: cfg.0, eyes });
    }
}

fn receive_sightings(service: Res<NavService>, mut peds: Query<(&mut Pedestrian, &mut Transform, Option<&Panic>)>) {
    let Ok(rx) = service.sight_rx.lock() else { return };
    while let Ok(s) = rx.try_recv() {
        for e in s.witnesses {
            let Ok((mut p, mut t, panic)) = peds.get_mut(e) else { continue };
            if p.witness.is_some() {
                continue;
            }
            p.witness = Some(Witnessing { event: s.event, pos: s.pos, report_in_s: REPORT_DELAY_S });
            // En pánico huye mientras avisa: no girarse a mirar el evento.
            let flat = Vec3::new(s.pos[0] - t.translation.x, 0.0, s.pos[2] - t.translation.z);
            if panic.is_none() && flat.length_squared() > 1e-6 {
                t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, flat.normalize());
            }
        }
    }
}

fn report(time: Res<Time>, mut alert: ResMut<Alert>, mut notice: MessageWriter<Notice>, mut peds: Query<&mut Pedestrian>) {
    let dt = time.delta_secs();
    for mut p in &mut peds {
        let Some(w) = p.witness.as_mut() else { continue };
        w.report_in_s -= dt;
        if w.report_in_s > 0.0 {
            continue;
        }
        let (event, pos) = (w.event, w.pos);
        p.witness = None;
        let before = alert.0.level;
        if alert.0.report(event, pos) && alert.0.level != before {
            notice.write(Notice(format!("Un testigo ha avisado a la policía: alerta {}/{MAX_ALERT_LEVEL}", alert.0.level)));
        }
    }
}

fn cool_down(time: Res<Time>, hold: Res<CooldownHold>, mut alert: ResMut<Alert>, mut notice: MessageWriter<Notice>) {
    if !hold.0 && alert.0.update(time.delta_secs()) {
        let text = match alert.0.level {
            0 => "Alerta policial terminada".to_string(),
            l => format!("La alerta baja: {l}/{MAX_ALERT_LEVEL}"),
        };
        notice.write(Notice(text));
    }
}
