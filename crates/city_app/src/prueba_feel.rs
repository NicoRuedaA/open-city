//! `OC_PRUEBA=feel OC_TITULO=0`: prueba en el juego real (con ventana, post-FX y reloj de verdad)
//! que los cues de `city_feel` producen recoil, trauma, post-FX, hitstop sobre `Time<Virtual>`,
//! conmoción auditiva y ondas de choque, y que todo vuelve limpio al reposo.
//!
//! Deja `logs/feel.txt` y capturas `logs/feel-*.png`.

use crate::feel::{Feel, TriggerFeelPreset};
use crate::hud::not_paused;
use crate::menu::Menu;
use crate::player::MainCamera;
use crate::shake::CameraShake;
use crate::sound::SoundBank;
use crate::weapon::{Explosion, ShotFired, WeaponKind};
use bevy::prelude::*;
use city_render::feel_postfx::FeelPostFx;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "feel"))
}

#[derive(Resource, Default)]
pub struct Prueba {
    paso: u32,
    /// Inicio del paso actual (s, reloj real).
    t: f64,
    entered: bool,
    foto_hecha: bool,
    min_speed: f32,
    max_recoil: f32,
    max_fov: f32,
    max_trauma: f32,
    min_cutoff: f32,
    saw_postfx: bool,
    saw_ring: bool,
    fallos: u32,
    texto: String,
}

impl Prueba {
    fn anota(&mut self, bien: bool, linea: &str) {
        self.fallos += u32::from(!bien);
        let linea = format!("{} {linea}", if bien { "OK   " } else { "FALLO" });
        info!("FEEL {linea}");
        self.texto.push_str(&linea);
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/feel.txt", &self.texto);
    }

    fn reset_peaks(&mut self) {
        self.min_speed = 10.0;
        self.max_recoil = 0.0;
        self.max_fov = 0.0;
        self.max_trauma = 0.0;
        self.min_cutoff = f32::INFINITY;
        self.saw_postfx = false;
        self.saw_ring = false;
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let _ = std::fs::create_dir_all("logs");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("logs/feel-{nombre}.png")));
}

fn dur(paso: u32) -> f64 {
    match paso {
        0 => 0.8,
        1 => 0.35,
        2 => 1.8,
        3 => 0.6,
        4 => 0.8,
        5 => 1.4,
        6 => 2.5,
        7 => 2.6,
        _ => 0.2,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    clock: Res<Time<Virtual>>,
    menu: Option<Res<Menu>>,
    feel: ResMut<Feel>,
    bank: Option<ResMut<SoundBank>>,
    postfx: Query<(), With<FeelPostFx>>,
    cam: Query<
        &Transform,
        (
            With<MainCamera>,
            Without<city_physics::character::PlayerCharacter>,
        ),
    >,
    player: Query<
        &Transform,
        (
            With<city_physics::character::PlayerCharacter>,
            Without<MainCamera>,
        ),
    >,
    shake: Option<Res<CameraShake>>,
    mut shots: MessageWriter<ShotFired>,
    mut booms: MessageWriter<Explosion>,
    mut presets: MessageWriter<TriggerFeelPreset>,
    mut salir: MessageWriter<AppExit>,
    mut r: ResMut<Prueba>,
) {
    let ahora = real.elapsed_secs_f64();
    if menu.as_ref().is_some_and(|m| m.warming || ahora < 5.0) || !not_paused(None) {
        r.t = ahora;
        return;
    }
    if menu.as_ref().is_some_and(|m| m.is_open()) {
        // `OC_TITULO=0` ya entra directo; por si el usuario no lo pone, avisamos en el log una vez.
        r.texto
            .push_str("AVISO: el menú está abierto; recomendado OC_TITULO=0\n");
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/feel.txt", &r.texto);
        r.t = ahora;
        return;
    }
    if ahora > 90.0 {
        r.anota(false, "tiempo máximo agotado");
        salir.write(AppExit::Success);
        return;
    }

    let speed = clock.relative_speed();
    let cutoff = bank.as_ref().map_or(20_500.0, |b| b.cutoff_hz());
    if r.min_speed == 0.0 {
        r.reset_peaks();
    }
    r.min_speed = r.min_speed.min(speed);
    r.max_recoil = r.max_recoil.max(feel.last.recoil_pitch_rad.abs());
    r.max_fov = r.max_fov.max(feel.last.fov_offset_deg.abs());
    r.max_trauma = r.max_trauma.max(feel.last.trauma_01);
    r.min_cutoff = r.min_cutoff.min(cutoff);
    r.saw_postfx = r.saw_postfx || !postfx.is_empty();
    r.saw_ring = r.saw_ring || !feel.runtime.shock_rings().is_empty();

    let r = &mut *r;
    if !r.entered {
        r.entered = true;
        r.foto_hecha = false;
        let fwd = cam
            .single()
            .ok()
            .map(|t| {
                let f = t.rotation * Vec3::NEG_Z;
                Vec3::new(f.x, 0.0, f.z).normalize_or_zero()
            })
            .unwrap_or(Vec3::NEG_Z);
        let base = player
            .single()
            .map_or(Vec3::new(0.0, 0.15, 0.0), |t| t.translation);
        let pos = base + fwd * 6.0;
        match r.paso {
            0 => foto(&mut commands, "00-base"),
            1 => {
                shots.write(ShotFired {
                    kind: WeaponKind::Pistol,
                    from: None,
                });
            }
            2 => {
                booms.write(Explosion {
                    pos: base + fwd * 3.0 + Vec3::Y * 1.0,
                    dir: Vec3::NEG_Z,
                    radius_m: 7.0,
                    damage: 0.0,
                    force: 0.0,
                });
            }
            3 => {}
            4 => {
                presets.write(TriggerFeelPreset {
                    name: "heavy_hit".into(),
                    pos: None,
                    intensity: 1.0,
                });
            }
            5 => {
                presets.write(TriggerFeelPreset {
                    name: "shockwave".into(),
                    pos: Some(pos),
                    intensity: 1.0,
                });
            }
            6 => {
                presets.write(TriggerFeelPreset {
                    name: "concussion".into(),
                    pos: None,
                    intensity: 1.0,
                });
            }
            7 => {}
            _ => {}
        }
    }

    let lleva = ahora - r.t;
    // Fotos en el instante álgido del efecto.
    if !r.foto_hecha {
        let shot_at: Option<(&str, f64)> = match r.paso {
            1 => Some(("01-recoil", 0.05)),
            2 => Some(("02-explosion", 0.12)),
            3 => Some(("03-clean", 0.3)),
            4 => Some(("04-heavyhit", 0.04)),
            5 => Some(("05-shockwave", 0.24)),
            6 => Some(("06-concussion", 0.25)),
            7 => Some(("07-recovered", 0.5)),
            _ => None,
        };
        if let Some((nombre, t_shot)) = shot_at {
            if lleva >= t_shot {
                r.foto_hecha = true;
                foto(&mut commands, nombre);
            }
        }
    }

    if lleva < dur(r.paso) {
        return;
    }

    match r.paso {
        0 => {
            let shake_on = shake.as_ref().map_or(true, |s| s.enabled);
            r.anota(
                feel.enabled && shake_on && r.min_speed > 0.98,
                &format!("reposo inicial: reloj {speed:.3}, shake K activo"),
            );
        }
        1 => r.anota(
            r.max_recoil > 0.004 && r.max_fov > 0.3,
            &format!(
                "disparo de pistola: retroceso {:.4} rad, pico FOV {:.2}°",
                r.max_recoil, r.max_fov
            ),
        ),
        2 => r.anota(
            r.saw_postfx && r.min_cutoff < 15_000.0 && r.max_trauma > 0.25,
            &format!(
                "explosión cercana: post-FX={}, cutoff min {:.0} Hz, trauma máx {:.2}",
                r.saw_postfx, r.min_cutoff, r.max_trauma
            ),
        ),
        3 => r.anota(
            (r.min_speed - 1.0).abs() < 0.02 && r.max_trauma < 0.2,
            &format!(
                "tras explosión el reloj vuelve a 1,0 (min {:.3})",
                r.min_speed
            ),
        ),
        4 => r.anota(
            r.min_speed < 0.3 && r.saw_postfx,
            &format!(
                "heavy_hit: hitstop baja reloj a {:.3} y enciende post-FX={}",
                r.min_speed, r.saw_postfx
            ),
        ),
        5 => r.anota(
            r.saw_ring,
            &format!(
                "onda de choque: anillo y frente de onda activos ({})",
                r.saw_ring
            ),
        ),
        6 => r.anota(
            r.min_cutoff < 1500.0,
            &format!("conmoción: filtro baja a {:.0} Hz", r.min_cutoff),
        ),
        7 => {
            r.anota(
                cutoff > 19_000.0 && (speed - 1.0).abs() < 0.01 && postfx.is_empty(),
                &format!(
                    "recuperación limpia: cutoff {:.0} Hz, reloj {:.3}, post-FX={}",
                    cutoff,
                    speed,
                    !postfx.is_empty()
                ),
            );
        }
        _ => {
            let n = r.fallos;
            r.anota(n == 0, &format!("RESULTADO: {n} fallos"));
            salir.write(AppExit::Success);
            return;
        }
    }
    r.paso += 1;
    r.t = ahora;
    r.entered = false;
    r.reset_peaks();
}
