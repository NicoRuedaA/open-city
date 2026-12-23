//! Sistema de búsqueda (MVP GTA punto 2, 2026-12-20): estrellas que escalan
//! con los delitos, persecución policial y huida perdiéndoles de vista.
//!
//! Mecánica, sobre la alerta existente (`witness::Alert`, niveles 0–5, un
//! coche de policía por nivel con dos agentes; decisiones 2.34–2.37):
//!
//! - **Delitos** ([`Crime`]): robar un coche, atropellar (más si es un
//!   agente), disparar, destruir (explosiones en la plaza; en el distrito
//!   ya lo denuncian los testigos de `crate::witness`) y chocar fuerte
//!   contra otro coche. Cada delito suma estrellas según su gravedad.
//! - **Testigos**: sin testigos no hay búsqueda. Si un agente lo ve, la
//!   denuncia es inmediata; si lo ve u oye un peatón (multitud de la plaza o
//!   peatones del distrito, radios de `budgets.toml`), tarda
//!   [`REPORT_DELAY_S`] en avisar. Disparos y explosiones se oyen de lejos.
//! - **Persecución y huida**: la policía acude en coche y a pie
//!   (`crate::police`, también en la plaza desde este punto). Mientras te
//!   ven, la alerta no baja; si les pierdes —alejándote sin testigos— baja
//!   un nivel cada `ALERT_COOLDOWN_S` y las estrellas parpadean en el HUD.
//!   Detenido: alerta a 0 y reapareces a pie (ya existía).
//!
//! Depuración declarada: `OC_WANTED_DEMO=<n>` pone n estrellas al arrancar
//! (combinable con `OC_DRIVE_DEMO=1` para fotografiar la persecución).

use crate::driving::KnockedDown;
use crate::pedestrian::Pedestrian;
use crate::player::Notice;
use crate::police::{Chase, Police};
use crate::rocketbox::RocketboxPed;
use crate::weapon::Explosion;
use crate::witness::{Alert, WitnessConfig};
use bevy::prelude::*;
use city_sim::witness::MAX_ALERT_LEVEL;

/// Retardo de denuncia de un testigo civil (s), como el de destrucción.
pub const REPORT_DELAY_S: f32 = 2.5;
/// Sin repetir denuncia del mismo delito en este tiempo (s): ráfagas de
/// disparos o una cadena de choques no llenan las estrellas de golpe.
const SAME_CRIME_COOLDOWN_S: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrimeKind {
    Theft,
    Collision,
    RunOver,
    RunOverPolice,
    Assault,
    AssaultPolice,
    Shot,
    Destruction,
}

impl CrimeKind {
    /// Estrellas que suma si hay testigos.
    pub fn severity(self) -> u8 {
        match self {
            CrimeKind::Theft | CrimeKind::Collision | CrimeKind::Shot => 1,
            CrimeKind::RunOver | CrimeKind::Assault | CrimeKind::Destruction => 2,
            CrimeKind::RunOverPolice | CrimeKind::AssaultPolice => 3,
        }
    }
    /// Se oye sin verlo (radio de oído en vez del de vista).
    pub fn loud(self) -> bool {
        matches!(self, CrimeKind::Shot | CrimeKind::Destruction)
    }
    pub fn label(self) -> &'static str {
        match self {
            CrimeKind::Theft => "robo de coche",
            CrimeKind::Collision => "choque",
            CrimeKind::RunOver => "atropello",
            CrimeKind::RunOverPolice => "atropello a un agente",
            CrimeKind::Assault => "agresión",
            CrimeKind::AssaultPolice => "agresión a un agente",
            CrimeKind::Shot => "disparos",
            CrimeKind::Destruction => "destrucción",
        }
    }
}

/// Delito cometido por el jugador en `pos`.
#[derive(Message, Debug, Clone, Copy)]
pub struct Crime {
    pub kind: CrimeKind,
    pub pos: Vec3,
}

#[derive(Resource, Default)]
struct PendingReports {
    list: Vec<(f32, CrimeKind, Vec3)>,
    last_by_kind: Vec<(CrimeKind, f32)>,
    next_event: u64,
}

/// Una estrella del HUD (índice 0–4). Se dibuja con dos cuadrados girados:
/// la fuente por defecto no tiene el glifo ★ (se veía como cajitas).
#[derive(Component)]
struct StarPart {
    index: u8,
}

pub struct WantedPlugin;

impl Plugin for WantedPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Crime>()
            .add_message::<Notice>()
            .init_resource::<PendingReports>()
            .add_systems(Startup, spawn_hud)
            .add_systems(Update, (collect_crimes.after(crate::weapon::ExplosionSet), pending_reports, stars_hud, wanted_demo).chain().run_if(crate::hud::not_paused));
    }
}

fn spawn_hud(mut commands: Commands) {
    // Capturas limpias de comparación con foto: `OC_HIDE_HUD=1`.
    if std::env::var_os("OC_HIDE_HUD").is_some() {
        return;
    }
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                top: Val::Px(14.0),
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(7.0),
                padding: UiRect::all(Val::Px(9.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.78)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.22)),
            ZIndex(20),
        ))
        .with_children(|row| {
            for index in 0..MAX_ALERT_LEVEL {
                row.spawn(Node {
                    width: Val::Px(26.0),
                    height: Val::Px(26.0),
                    ..default()
                })
                .with_children(|star| {
                    for angle in [0.0f32, std::f32::consts::FRAC_PI_4] {
                        star.spawn((
                            StarPart { index },
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(5.0),
                                top: Val::Px(5.0),
                                width: Val::Px(16.0),
                                height: Val::Px(16.0),
                                ..default()
                            },
                            UiTransform::from_rotation(Rot2::radians(angle)),
                            BackgroundColor(Color::NONE),
                        ));
                    }
                });
            }
        });
}

/// Texto de estrellas: llenas hasta el nivel, huecas hasta el máximo.
pub fn stars_text(level: u8) -> String {
    let level = level.min(MAX_ALERT_LEVEL);
    "★".repeat(level as usize) + &"☆".repeat((MAX_ALERT_LEVEL - level) as usize)
}

fn report(alert: &mut Alert, pending: &mut PendingReports, kind: CrimeKind, pos: Vec3, notice: &mut MessageWriter<Notice>) {
    let before = alert.0.level;
    for _ in 0..kind.severity() {
        pending.next_event += 1;
        // Ids altos para no chocar con los eventos de destrucción.
        alert.0.report(1_000_000 + pending.next_event, [pos.x, pos.y, pos.z]);
    }
    // Solo si cambia algo: a tope de estrellas no se repite con cada tiro.
    if alert.0.level != before {
        notice.write(Notice(format!("Buscado por {}: nivel {}/{}", kind.label(), alert.0.level, MAX_ALERT_LEVEL)));
    }
}

/// ¿Hay testigos? Agentes (denuncia inmediata) o civiles (con retardo).
#[allow(clippy::too_many_arguments)]
fn collect_crimes(
    time: Res<Time>,
    mut crimes: MessageReader<Crime>,
    mut explosions: MessageReader<Explosion>,
    cfg: Option<Res<WitnessConfig>>,
    mut alert: ResMut<Alert>,
    mut pending: ResMut<PendingReports>,
    mut notice: MessageWriter<Notice>,
    police: Query<&Transform, (With<Police>, Without<KnockedDown>)>,
    peds: Query<(&Transform, &Pedestrian), (Without<Police>, Without<KnockedDown>)>,
    crowd: Query<&Transform, (With<RocketboxPed>, Without<KnockedDown>)>,
) {
    let now = time.elapsed_secs();
    let mut all: Vec<Crime> = crimes.read().copied().collect();
    // Explosiones en la plaza: en el distrito ya denuncian los testigos de
    // destrucción; la multitud de la plaza no estaba en ese sistema.
    for ex in explosions.read() {
        if ex.pos.x >= 256.0 {
            all.push(Crime { kind: CrimeKind::Destruction, pos: ex.pos });
        }
    }
    if all.is_empty() {
        return;
    }
    let (sight, hearing) = cfg.map_or((60.0, 150.0), |c| (c.0.sight_m, c.0.hearing_m));
    for crime in all {
        // Enfriamiento por tipo de delito.
        if let Some((_, last)) = pending.last_by_kind.iter_mut().find(|(k, _)| *k == crime.kind) {
            if now - *last < SAME_CRIME_COOLDOWN_S {
                continue;
            }
            *last = now;
        } else {
            pending.last_by_kind.push((crime.kind, now));
        }
        let radius = if crime.kind.loud() { hearing } else { sight };
        let near = |t: &Transform| t.translation.with_y(0.0).distance(crime.pos.with_y(0.0)) <= radius;
        if police.iter().any(|t| t.translation.with_y(0.0).distance(crime.pos.with_y(0.0)) <= sight) {
            report(&mut alert, &mut pending, crime.kind, crime.pos, &mut notice);
        } else if peds.iter().any(|(t, p)| p.placed && near(t)) || crowd.iter().any(near) {
            // Una llamada en marcha, o a tope de estrellas: ya lo sabe.
            if pending.list.is_empty() && alert.0.level < MAX_ALERT_LEVEL {
                notice.write(Notice("Un testigo está llamando a la policía".into()));
            }
            pending.list.push((REPORT_DELAY_S, crime.kind, crime.pos));
        }
        // Sin testigos: nadie denuncia. Así se pierde a la policía.
    }
}

fn pending_reports(
    time: Res<Time>,
    mut alert: ResMut<Alert>,
    mut pending: ResMut<PendingReports>,
    mut notice: MessageWriter<Notice>,
) {
    let dt = time.delta_secs();
    let mut ready = Vec::new();
    pending.list.retain_mut(|(t, kind, pos)| {
        *t -= dt;
        if *t <= 0.0 {
            ready.push((*kind, *pos));
            false
        } else {
            true
        }
    });
    for (kind, pos) in ready {
        report(&mut alert, &mut pending, kind, pos, &mut notice);
    }
}

/// Estrellas arriba a la derecha: amarillas si te ven, parpadeando en gris
/// si te han perdido (la alerta está bajando), huecas las que no tienes.
fn stars_hud(
    time: Res<Time>,
    alert: Res<Alert>,
    chase: Option<Res<Chase>>,
    mut parts: Query<(&StarPart, &mut BackgroundColor)>,
) {
    let level = alert.0.level;
    let seen = chase.is_some_and(|c| c.seen);
    let blink_on = (time.elapsed_secs() * 2.0) as u32 % 2 == 0;
    for (part, mut bg) in &mut parts {
        bg.0 = if part.index >= level {
            Color::srgba(0.9, 0.9, 0.9, 0.14)
        } else if seen {
            Color::srgb(1.0, 0.82, 0.2)
        } else if blink_on {
            Color::srgba(0.88, 0.88, 0.88, 0.75)
        } else {
            Color::srgba(0.88, 0.88, 0.88, 0.22)
        };
    }
}

/// Demo de capturas: `OC_WANTED_DEMO=<n>` estrellas a los 2,5 s en la
/// posición del jugador o de su coche.
fn wanted_demo(
    time: Res<Time>,
    mut done: Local<bool>,
    mut log_in: Local<f32>,
    police_cars: Query<(&Transform, &crate::police::PoliceCar)>,
    agents: Query<&Transform, With<Police>>,
    mut alert: ResMut<Alert>,
    mut pending: ResMut<PendingReports>,
    mut notice: MessageWriter<Notice>,
    driving: Res<crate::player::Driving>,
    player: Query<&Transform, With<city_physics::character::PlayerCharacter>>,
    cars: Query<&Transform, With<city_physics::vehicle::Vehicle>>,
) {
    if *done {
        // Depuración de la demo: distancia de la patrulla más cercana.
        if std::env::var_os("OC_WANTED_DEMO").is_some() {
            *log_in -= time.delta_secs();
            if *log_in <= 0.0 {
                *log_in = 4.0;
                let pos = driving
                    .0
                    .and_then(|e| cars.get(e).ok())
                    .map(|t| t.translation)
                    .or_else(|| player.single().ok().map(|t| t.translation));
                if let Some(pos) = pos {
                    let nearest = police_cars
                        .iter()
                        .map(|(t, _)| t.translation.with_y(0.0).distance(pos.with_y(0.0)))
                        .fold(f32::INFINITY, f32::min);
                    let mut each: Vec<String> = police_cars.iter().map(|(t, c)| format!("{:?}@{:.0},{:.0}", c.state, t.translation.x, t.translation.z)).collect();
                    each.sort();
                    info!(
                        "OC_WANTED_DEMO: t={:.0} nivel={} patrullas={} mas_cercana={:.0} m agentes={} {}",
                        time.elapsed_secs(),
                        alert.0.level,
                        police_cars.iter().count(),
                        nearest,
                        agents.iter().count(),
                        each.join(" ")
                    );
                }
            }
        }
        return;
    }
    if time.elapsed_secs() < 2.5 {
        return;
    }
    let Some(level) = std::env::var("OC_WANTED_DEMO").ok().and_then(|v| v.parse::<u8>().ok()) else {
        *done = true;
        return;
    };
    *done = true;
    let pos = driving
        .0
        .and_then(|e| cars.get(e).ok())
        .map(|t| t.translation)
        .or_else(|| player.single().ok().map(|t| t.translation))
        .unwrap_or(Vec3::ZERO);
    for _ in 0..level.min(MAX_ALERT_LEVEL) {
        pending.next_event += 1;
        alert.0.report(2_000_000 + pending.next_event, [pos.x, pos.y, pos.z]);
    }
    notice.write(Notice(format!("OC_WANTED_DEMO: nivel {}/{}", alert.0.level, MAX_ALERT_LEVEL)));
    info!("OC_WANTED_DEMO: {} estrellas en ({:.0}, {:.0})", alert.0.level, pos.x, pos.z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_scales_with_crime() {
        assert_eq!(CrimeKind::Theft.severity(), 1);
        assert_eq!(CrimeKind::Shot.severity(), 1);
        assert_eq!(CrimeKind::RunOver.severity(), 2);
        assert_eq!(CrimeKind::Destruction.severity(), 2);
        assert_eq!(CrimeKind::RunOverPolice.severity(), 3);
        assert!(CrimeKind::Shot.loud());
        assert!(!CrimeKind::Theft.loud());
    }

    #[test]
    fn stars_text_levels() {
        assert_eq!(stars_text(0), "☆☆☆☆☆");
        assert_eq!(stars_text(3), "★★★☆☆");
        assert_eq!(stars_text(9), "★★★★★");
    }
}
