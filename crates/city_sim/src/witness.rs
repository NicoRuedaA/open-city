//! Testigos y alerta policial (Fase 3, documento 06 §3), a partir de eventos `WorldDelta`.
//!
//! Mecánica: un testigo percibe un evento si lo ve (dentro del radio de vista y con línea de visión)
//! o, si el evento es ruidoso, si lo oye (dentro del radio de oído, sin línea de visión). Tras
//! [`REPORT_DELAY_S`] avisa a la policía: cada evento distinto denunciado sube un nivel la alerta,
//! hasta [`MAX_ALERT_LEVEL`]; sin denuncias nuevas, baja un nivel cada [`ALERT_COOLDOWN_S`].
//! Referencia de la mecánica (no de sus valores): en GTA V la búsqueda se basa en la línea de
//! visión y el nivel va de 1 a 5 (https://gta.wiki/wiki/Wanted_Level_in_GTA_V).

use city_types::WorldDelta;
use std::collections::BTreeSet;

/// Nivel máximo de alerta (5 niveles, como la referencia citada).
pub const MAX_ALERT_LEVEL: u8 = 5;
/// Tiempo que tarda un testigo en avisar (s). Provisional, aprobado el 2026-12-18 (decisión 2.34).
pub const REPORT_DELAY_S: f32 = 3.0;
/// Tiempo sin denuncias nuevas para bajar un nivel (s). Provisional, aprobado el 2026-12-18 (decisión 2.34).
pub const ALERT_COOLDOWN_S: f32 = 30.0;
/// Altura de los ojos sobre los pies (m): altura del agente peatonal (1,7 m) menos 0,1 m.
pub const EYE_HEIGHT_M: f32 = 1.6;

/// Radios de percepción (`budgets.toml`, `[simulation]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerceptionRadii {
    pub sight_m: f32,
    pub hearing_m: f32,
}

/// Cómo puede percibir un testigo un evento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Perception {
    /// Lo oye: es testigo sin comprobar la línea de visión.
    Hears,
    /// Está dentro del radio de vista: es testigo si hay línea de visión.
    NeedsSight,
    /// Fuera de alcance.
    None,
}

/// Si un `WorldDelta` es un evento que pueden denunciar testigos, y si es ruidoso.
/// `None`: no lo es (abrir o cerrar una puerta).
pub fn disturbance(delta: &WorldDelta) -> Option<bool> {
    match delta {
        WorldDelta::WallBreached { .. } => Some(true),
        WorldDelta::NodeDamaged { .. } | WorldDelta::PropDestroyed { .. } => Some(false),
        WorldDelta::DoorStateChanged { .. } => None,
    }
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

pub fn classify(eye: [f32; 3], event: [f32; 3], loud: bool, r: PerceptionRadii) -> Perception {
    let d = dist(eye, event);
    if loud && d <= r.hearing_m {
        Perception::Hears
    } else if d <= r.sight_m {
        Perception::NeedsSight
    } else {
        Perception::None
    }
}

/// Estado de la alerta policial.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PoliceAlert {
    pub level: u8,
    /// Última posición denunciada.
    pub last_position: Option<[f32; 3]>,
    /// Eventos ya denunciados (un evento solo sube el nivel una vez).
    reported: BTreeSet<u64>,
    /// Testigos que han avisado.
    pub reports: u32,
    quiet_s: f32,
}

impl PoliceAlert {
    /// Denuncia de un testigo. Devuelve `true` si el evento es nuevo (sube el nivel).
    pub fn report(&mut self, event: u64, pos: [f32; 3]) -> bool {
        self.reports += 1;
        self.last_position = Some(pos);
        self.quiet_s = 0.0;
        let new = self.reported.insert(event);
        if new {
            self.level = (self.level + 1).min(MAX_ALERT_LEVEL);
        }
        new
    }

    /// Un agente ve al sospechoso en `pos`: última posición conocida y cuenta atrás reiniciada,
    /// sin subir el nivel (decisión 2.36).
    pub fn sighting(&mut self, pos: [f32; 3]) {
        if self.level > 0 {
            self.last_position = Some(pos);
            self.quiet_s = 0.0;
        }
    }

    /// Detención: la alerta vuelve a 0 (decisión 2.36).
    pub fn clear(&mut self) {
        *self = PoliceAlert { reported: std::mem::take(&mut self.reported), ..Default::default() };
    }

    /// Avanza `dt` s. Devuelve `true` si el nivel ha bajado.
    pub fn update(&mut self, dt: f32) -> bool {
        if self.level == 0 {
            return false;
        }
        self.quiet_s += dt;
        if self.quiet_s >= ALERT_COOLDOWN_S {
            self.quiet_s = 0.0;
            self.level -= 1;
            if self.level == 0 {
                self.last_position = None;
                self.reports = 0;
            }
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_types::{ParcelId, StructuralNodeId};

    const R: PerceptionRadii = PerceptionRadii { sight_m: 60.0, hearing_m: 150.0 };

    #[test]
    fn sighting_keeps_alert_and_clear_resets() {
        let mut a = PoliceAlert::default();
        a.sighting([1.0, 0.0, 0.0]);
        assert_eq!(a.last_position, None, "sin alerta, un avistamiento no hace nada");
        a.report(1, [0.0; 3]);
        a.update(ALERT_COOLDOWN_S - 1.0);
        a.sighting([5.0, 0.0, 5.0]);
        assert!(!a.update(ALERT_COOLDOWN_S - 1.0), "el avistamiento reinicia la cuenta atrás");
        assert_eq!((a.level, a.last_position), (1, Some([5.0, 0.0, 5.0])));
        a.clear();
        assert_eq!((a.level, a.last_position, a.reports), (0, None, 0));
        assert!(!a.report(1, [0.0; 3]), "un evento ya denunciado no vuelve a subir la alerta");
    }

    #[test]
    fn perception_by_distance_and_loudness() {
        let e = [0.0, 0.0, 0.0];
        assert_eq!(classify([100.0, 0.0, 0.0], e, true, R), Perception::Hears);
        assert_eq!(classify([100.0, 0.0, 0.0], e, false, R), Perception::None);
        assert_eq!(classify([50.0, 0.0, 0.0], e, false, R), Perception::NeedsSight);
        assert_eq!(classify([50.0, 0.0, 0.0], e, true, R), Perception::Hears);
        assert_eq!(classify([151.0, 0.0, 0.0], e, true, R), Perception::None);
    }

    #[test]
    fn which_deltas_are_disturbances() {
        let p = ParcelId(1);
        assert_eq!(disturbance(&WorldDelta::WallBreached { parcel_id: p, node_id: StructuralNodeId(1), impulse: [0.0; 3] }), Some(true));
        assert_eq!(disturbance(&WorldDelta::PropDestroyed { parcel_id: p, prop_uid: 3 }), Some(false));
        assert_eq!(disturbance(&WorldDelta::DoorStateChanged { parcel_id: p, portal_uid: 1, is_open: true }), None);
    }

    #[test]
    fn alert_rises_per_event_caps_and_cools_down() {
        let mut a = PoliceAlert::default();
        assert!(a.report(1, [1.0, 0.0, 0.0]));
        assert!(!a.report(1, [1.0, 0.0, 0.0]), "segundo testigo del mismo evento");
        assert_eq!((a.level, a.reports), (1, 2));
        for e in 2..10 {
            a.report(e, [0.0; 3]);
        }
        assert_eq!(a.level, MAX_ALERT_LEVEL);
        assert!(!a.update(ALERT_COOLDOWN_S - 0.1));
        assert!(a.update(0.2));
        assert_eq!(a.level, MAX_ALERT_LEVEL - 1);
        for _ in 0..MAX_ALERT_LEVEL {
            a.update(ALERT_COOLDOWN_S);
        }
        assert_eq!(a, PoliceAlert { reported: a.reported.clone(), ..Default::default() });
        assert_eq!(a.level, 0);
    }
}
