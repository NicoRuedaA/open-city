//! `OC_PRUEBA=crosshair OC_TITULO=0`: prueba en el juego real de la mira CS:GO nativa.
//! Comprueba con el shader WESL de verdad que en cadera está oculta, apuntando se ve,
//! la ráfaga abre el hueco y recupera al soltar, el hitmarker sale también desde cadera
//! (con su color de cabeza) y la cámara libre la tapa. Deja `logs/crosshair.txt` y
//! capturas `logs/crosshair-*.png`.

use crate::crosshair::{CrosshairNode, CrosshairState};
use crate::menu::Menu;
use crate::pedestrian::{Pedestrian, Task};
use crate::player::CameraMode;
use crate::settings::Settings;
use crate::weapon::{BulletHit, GripState, ShotFired, WeaponKind};
use bevy::prelude::*;
use bevy::time::Real;
use city_crosshair::{HitKind, ReticleBehaviour, ReticleColors, ReticleStyle};

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "crosshair"))
}

#[derive(Resource, Default)]
pub struct Prueba {
    paso: u32,
    /// Inicio del paso actual (s, reloj real).
    t: f64,
    entered: bool,
    foto_hecha: bool,
    fallos: u32,
    texto: String,
    /// Peatón de prueba para que `BulletHit` cuente como persona (no pared).
    target: Option<Entity>,
    shot_cd: f32,
    saw_hidden_hip: bool,
    saw_ads_visible: bool,
    ads_gap_idle: f32,
    max_gap: f32,
    saw_hip_hit: bool,
    saw_hip_hit_marker: f32,
    saw_hip_base_alpha: f32,
    saw_hip_hit_visible: bool,
    saw_hip_normal: bool,
    saw_ads_headshot: bool,
    saw_headshot_color: bool,
    saw_fly_hidden: bool,
}

impl Prueba {
    fn anota(&mut self, bien: bool, linea: &str) {
        self.fallos += u32::from(!bien);
        let linea = format!("{} {linea}", if bien { "OK   " } else { "FALLO" });
        info!("CROSSHAIR {linea}");
        self.texto.push_str(&linea);
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/crosshair.txt", &self.texto);
    }

    fn reset_peaks(&mut self) {
        self.shot_cd = 0.0;
        self.saw_hidden_hip = false;
        self.saw_ads_visible = false;
        self.ads_gap_idle = f32::INFINITY;
        self.max_gap = 0.0;
        self.saw_hip_hit = false;
        self.saw_hip_hit_marker = 0.0;
        self.saw_hip_base_alpha = 1.0;
        self.saw_hip_hit_visible = false;
        self.saw_hip_normal = false;
        self.saw_ads_headshot = false;
        self.saw_headshot_color = false;
        self.saw_fly_hidden = false;
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let _ = std::fs::create_dir_all("logs");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("logs/crosshair-{nombre}.png")));
}

fn dur(paso: u32) -> f64 {
    match paso {
        0 => 0.5,  // cadera oculta
        1 => 0.7,  // apuntando en reposo
        2 => 0.9,  // ráfaga de rifle abriendo
        3 => 0.55, // recuperación al soltar
        4 => 0.55, // acierto desde cadera
        5 => 0.55, // acierto a la cabeza apuntando
        6 => 0.45, // cámara libre tapa la mira
        7 => 0.2,  // cierre
        _ => 0.2,
    }
}

fn foto_de(paso: u32) -> Option<(&'static str, f64)> {
    match paso {
        0 => Some(("00-hip", 0.2)),
        1 => Some(("01-ads-idle", 0.3)),
        2 => Some(("02-ads-burst", 0.8)),
        3 => Some(("03-ads-recovered", 0.35)),
        4 => Some(("04-hip-hit", 0.05)),
        5 => Some(("05-ads-headshot", 0.05)),
        6 => Some(("06-fly-hidden", 0.2)),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    menu: Option<Res<Menu>>,
    mut grip: Option<ResMut<GripState>>,
    state: Res<CrosshairState>,
    nodes: Query<&Visibility, With<CrosshairNode>>,
    mut settings: Option<ResMut<Settings>>,
    mut camera_mode: Option<ResMut<CameraMode>>,
    mut shots: MessageWriter<ShotFired>,
    mut bullets: MessageWriter<BulletHit>,
    mut salir: MessageWriter<AppExit>,
    mut r: ResMut<Prueba>,
) {
    let ahora = real.elapsed_secs_f64();
    if menu.as_ref().is_some_and(|m| m.warming || ahora < 5.0) {
        r.t = ahora;
        return;
    }
    if menu.as_ref().is_some_and(|m| m.is_open()) {
        r.texto.push_str("AVISO: el menú está abierto; recomendado OC_TITULO=0\n");
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/crosshair.txt", &r.texto);
        r.t = ahora;
        return;
    }
    if ahora > 90.0 {
        r.anota(false, "tiempo máximo agotado");
        salir.write(AppExit::Success);
        return;
    }

    let r = &mut *r;
    let entering = !r.entered;
    if entering {
        r.entered = true;
        r.foto_hecha = false;
        r.reset_peaks();
        if let Some(s) = settings.as_deref_mut() {
            s.crosshair_color = ReticleColors::DEFAULT_INDEX;
            s.crosshair_outline = true;
            s.crosshair_style = ReticleBehaviour::Dynamic;
        }
        if let Some(g) = grip.as_deref_mut() {
            g.demo = matches!(r.paso, 1 | 2 | 3 | 5);
        }
        if r.paso == 0 && r.target.is_none() {
            let mut ped = Pedestrian::new(0xC0_55, Task::Leave { sent: true }, 0.0);
            ped.pending = false;
            ped.placed = false;
            let target = commands.spawn((ped, Transform::default())).id();
            r.target = Some(target);
        }
        match r.paso {
            4 => {
                shots.write(ShotFired { kind: WeaponKind::Pistol, from: None });
                bullets.write(BulletHit {
                    pos: Vec3::ZERO,
                    dir: Vec3::NEG_Z,
                    target: r.target,
                    damage: 25.0,
                    zone: 1.0,
                });
            }
            5 => {
                shots.write(ShotFired { kind: WeaponKind::Rifle, from: None });
                bullets.write(BulletHit {
                    pos: Vec3::ZERO,
                    dir: Vec3::NEG_Z,
                    target: r.target,
                    damage: 16.0,
                    zone: 4.0,
                });
            }
            6 => {
                if let Some(m) = camera_mode.as_deref_mut() {
                    *m = CameraMode::Fly;
                }
            }
            _ => {}
        }
    }

    // Ráfaga de rifle durante el paso 2.
    if r.paso == 2 && !entering {
        r.shot_cd -= real.delta_secs().clamp(0.0, 0.05);
        if r.shot_cd <= 0.0 {
            shots.write(ShotFired { kind: WeaponKind::Rifle, from: None });
            r.shot_cd = 0.14;
        }
    }

    // Observa el último fotograma pintado (el del PostUpdate anterior).
    if !entering {
        let vis = nodes.single().ok().copied().unwrap_or(Visibility::Hidden);
        let f = state.last_frame;
        match r.paso {
            0 => {
                r.saw_hidden_hip |= vis == Visibility::Hidden && !f.visible;
            }
            1 => {
                r.saw_ads_visible |= f.visible;
                r.ads_gap_idle = r.ads_gap_idle.min(f.gap);
            }
            2 => {
                r.saw_ads_visible |= f.visible;
                r.max_gap = r.max_gap.max(f.gap);
            }
            3 => {}
            4 => {
                if f.hit_marker > 0.5 {
                    r.saw_hip_hit_marker = r.saw_hip_hit_marker.max(f.hit_marker);
                    r.saw_hip_base_alpha = f.base_alpha;
                    r.saw_hip_hit_visible |= vis == Visibility::Inherited;
                    r.saw_hip_hit |= !f.visible;
                    r.saw_hip_normal |= state.hit.active_kind() == HitKind::Normal;
                }
            }
            5 => {
                if f.hit_marker > 0.5 {
                    r.saw_ads_headshot |= f.visible && state.hit.active_kind() == HitKind::Headshot;
                    r.saw_headshot_color |= f.hit_color == ReticleStyle::csgo().headshot_color;
                }
            }
            6 => {
                r.saw_fly_hidden |= vis == Visibility::Hidden && !f.visible;
            }
            _ => {}
        }
    }

    let lleva = ahora - r.t;
    if !r.foto_hecha
        && let Some((nombre, t_shot)) = foto_de(r.paso)
        && lleva >= t_shot
    {
        r.foto_hecha = true;
        foto(&mut commands, nombre);
    }

    if lleva < dur(r.paso) {
        return;
    }

    let base = ReticleStyle::csgo().gap;
    match r.paso {
        0 => r.anota(
            r.saw_hidden_hip,
            &format!("en cadera la mira está oculta (frame.visible={})", state.last_frame.visible),
        ),
        1 => r.anota(
            r.saw_ads_visible && (r.ads_gap_idle - base).abs() < 0.05,
            &format!(
                "apuntando se ve en reposo: gap {:.2} (base {:.2})",
                r.ads_gap_idle, base
            ),
        ),
        2 => r.anota(
            r.saw_ads_visible && r.max_gap > base + 4.5,
            &format!(
                "ráfaga de rifle abre la mira: gap máx {:.2} (base {:.2})",
                r.max_gap, base
            ),
        ),
        3 => {
            let gap = state.last_frame.gap;
            let bloom = state.spread.bloom_px;
            r.anota(
                gap < base + 0.6 && bloom < 0.15,
                &format!("al soltar vuelve a la base: gap {gap:.2}, bloom {bloom:.3}"),
            );
        }
        4 => r.anota(
            r.saw_hip_hit
                && r.saw_hip_normal
                && r.saw_hip_hit_marker > 0.5
                && r.saw_hip_base_alpha == 0.0
                && r.saw_hip_hit_visible,
            &format!(
                "acierto desde cadera: hitmarker {:.2}, base {:.1}, nodo visible={}",
                r.saw_hip_hit_marker, r.saw_hip_base_alpha, r.saw_hip_hit_visible
            ),
        ),
        5 => r.anota(
            r.saw_ads_headshot && r.saw_headshot_color,
            &format!(
                "acierto a la cabeza apuntando: cruz visible={}, color dorado={}",
                r.saw_ads_headshot, r.saw_headshot_color
            ),
        ),
        6 => r.anota(
            r.saw_fly_hidden,
            &format!("cámara libre tapa la mira: oculta={}", r.saw_fly_hidden),
        ),
        _ => {
            if let Some(m) = camera_mode.as_deref_mut() {
                *m = CameraMode::ThirdPerson;
            }
            let n = r.fallos;
            r.anota(n == 0, &format!("RESULTADO: {n} fallos"));
            salir.write(AppExit::Success);
            return;
        }
    }
    r.paso += 1;
    r.t = ahora;
    r.entered = false;
}
