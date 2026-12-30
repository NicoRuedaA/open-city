//! `OC_PRUEBA=scope OC_TITULO=0`: prueba en el juego real de la mira del francotirador.
//! Entra y sale de la mira, comprueba que el visor (`RifleScope`) se cuelga de la cámara,
//! que el cuerpo y la mira CS se ocultan, prueba el zoom con rueda y la patada al disparar,
//! y deja capturas `logs/scope-*.png` además de `logs/showcase-*.png` (mira, ADS, agachado
//! y blur radial de aterrizaje) para el vídeo.

use crate::crosshair::CrosshairState;
use crate::feel::{CROUCH_VIGNETTE, Feel, StanceVignette};
use crate::menu::Menu;
use crate::player::{Crouching, MainCamera, PlayerVisualRoot};
use crate::scope::ScopeView;
use crate::weapon::{GripState, ShotFired, WeaponKind};
use bevy::input::mouse::MouseWheel;
use bevy::input::touch::TouchPhase;
use bevy::prelude::*;
use bevy::time::Real;
use city_feel::{CameraBasis, FeelFeedback, FeelFeedbackKind};
use city_render::feel_postfx::FeelPostFx;
use city_render::rifle_scope::RifleScope;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "scope"))
}

#[derive(Resource, Default)]
pub struct Prueba {
    paso: u32,
    t: f64,
    entered: bool,
    foto_hecha: bool,
    showcase_hecha: bool,
    fallos: u32,
    texto: String,
    wheel_sent: u32,
    saw_scope_active: bool,
    saw_frame_active: bool,
    saw_material: bool,
    saw_body_hidden: bool,
    saw_crosshair_hidden: bool,
    wide_fov_deg: f32,
    max_kick_cross: f32,
    max_kick_iris: f32,
    saw_closing: bool,
    saw_material_gone: bool,
    saw_body_restored: bool,
    ads_vignette: f32,
    crouch_weight: f32,
    crouch_vignette: f32,
    stance_seen: f32,
    radial_blur_peak: f32,
    saw_postfx: bool,
}

impl Prueba {
    fn anota(&mut self, bien: bool, linea: &str) {
        self.fallos += u32::from(!bien);
        let linea = format!("{} {linea}", if bien { "OK   " } else { "FALLO" });
        info!("SCOPE {linea}");
        self.texto.push_str(&linea);
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/scope.txt", &self.texto);
    }

    fn reset_peaks(&mut self) {
        self.wheel_sent = 0;
        self.saw_scope_active = false;
        self.saw_frame_active = false;
        self.saw_material = false;
        self.saw_body_hidden = false;
        self.saw_crosshair_hidden = false;
        self.wide_fov_deg = 0.0;
        self.max_kick_cross = 0.0;
        self.max_kick_iris = 0.0;
        self.saw_closing = false;
        self.saw_material_gone = false;
        self.saw_body_restored = false;
        self.ads_vignette = 0.0;
        self.crouch_weight = 0.0;
        self.crouch_vignette = 0.0;
        self.stance_seen = 0.0;
        self.radial_blur_peak = 0.0;
        self.saw_postfx = false;
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let _ = std::fs::create_dir_all("logs");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("logs/scope-{nombre}.png")));
}

fn foto_showcase(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let _ = std::fs::create_dir_all("logs");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("logs/showcase-{nombre}.png")));
}

fn dur(paso: u32) -> f64 {
    match paso {
        0 => 2.0,  // mira abierta a FOV amplio
        1 => 3.2,  // zoom con rueda y asiento del muelle
        2 => 0.8,  // disparo y patada
        3 => 2.6,  // soltar: iris cerrándose y material fuera
        4 => 2.0,  // ADS con rifle: viñeta sin mira
        5 => 2.4,  // agachado: viñeta de postura
        6 => 1.5,  // blur radial de aterrizaje duro
        7 => 0.3,  // fin
        _ => 0.2,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    menu: Option<Res<Menu>>,
    view: Res<ScopeView>,
    mut grip: Option<ResMut<GripState>>,
    mut crouching: Option<ResMut<Crouching>>,
    mut feel: Option<ResMut<Feel>>,
    stance: Option<Res<StanceVignette>>,
    crosshair: Option<Res<CrosshairState>>,
    cam_scope: Query<Option<&RifleScope>, With<MainCamera>>,
    visual: Query<&Visibility, With<PlayerVisualRoot>>,
    postfx: Query<(), With<FeelPostFx>>,
    mut wheel: MessageWriter<MouseWheel>,
    mut shots: MessageWriter<ShotFired>,
    mut salir: MessageWriter<AppExit>,
    mut r: ResMut<Prueba>,
) {
    let ahora = real.elapsed_secs_f64();
    if menu.as_ref().is_some_and(|m| m.warming) || ahora < 12.0 {
        r.t = ahora;
        return;
    }
    if menu.as_ref().is_some_and(|m| m.is_open()) {
        r.texto.push_str("AVISO: el menú está abierto; recomendado OC_TITULO=0\n");
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/scope.txt", &r.texto);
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
        r.showcase_hecha = false;
        r.reset_peaks();
        r.t = ahora;
        match r.paso {
            0 => {
                if let Some(g) = grip.as_deref_mut() {
                    g.kind = WeaponKind::Sniper;
                    g.demo = true;
                    g.unarmed = false;
                    g.stowed = false;
                }
                if let Some(c) = crouching.as_deref_mut() {
                    c.on = false;
                }
            }
            2 => {
                shots.write(ShotFired {
                    kind: WeaponKind::Sniper,
                    from: None,
                });
            }
            3 => {
                if let Some(g) = grip.as_deref_mut() {
                    g.demo = false;
                }
            }
            4 => {
                if let Some(g) = grip.as_deref_mut() {
                    g.kind = WeaponKind::Rifle;
                    g.demo = true;
                    g.unarmed = false;
                }
            }
            5 => {
                if let Some(g) = grip.as_deref_mut() {
                    g.demo = false;
                    g.unarmed = true;
                }
                if let Some(c) = crouching.as_deref_mut() {
                    c.on = true;
                }
            }
            6 => {
                if let Some(f) = feel.as_deref_mut() {
                    f.runtime.play_transient(
                        FeelFeedback::new(FeelFeedbackKind::RadialBlur {
                            max_blur: 0.30,
                            screen_center: Vec2::splat(0.5),
                        })
                        .with_duration(0.30),
                        None,
                        1.0,
                        &CameraBasis::default(),
                    );
                }
            }
            _ => {}
        }
    }

    // Rueda: un evento por fotograma para que `step_zoom` avance un paso cada vez.
    if r.paso == 1 && r.wheel_sent < 9 {
        wheel.write(MouseWheel {
            unit: bevy::input::mouse::MouseScrollUnit::Line,
            x: 0.0,
            y: 1.0,
            window: Entity::PLACEHOLDER,
            phase: TouchPhase::Moved,
        });
        r.wheel_sent += 1;
    }

    let lleva = ahora - r.t;

    if !entering {
        let has_material = cam_scope.single().ok().flatten().is_some();
        let hidden_body = visual.single().is_ok_and(|v| *v == Visibility::Hidden);
        match r.paso {
            0 => {
                r.saw_scope_active |= view.active;
                r.saw_frame_active |= view.frame.active;
                r.saw_material |= has_material;
                r.saw_body_hidden |= hidden_body;
                r.saw_crosshair_hidden |=
                    crosshair.as_ref().is_some_and(|c| !c.last_frame.visible);
                if view.active && view.frame.active {
                    r.wide_fov_deg = view.target_fov_rad.to_degrees();
                }
            }
            2 => {
                r.max_kick_cross = r.max_kick_cross.max(view.frame.cross_scale);
                r.max_kick_iris = r.max_kick_iris.max(view.frame.iris);
            }
            3 => {
                r.saw_closing |= !view.active && view.frame.active;
                r.saw_material_gone |= !has_material;
                r.saw_body_restored |= !hidden_body;
            }
            4 => {
                r.ads_vignette = r.ads_vignette.max(
                    feel.as_ref().map_or(0.0, |f| f.last.postfx.vignette),
                );
            }
            5 => {
                r.crouch_weight = r
                    .crouch_weight
                    .max(crouching.as_ref().map_or(0.0, |c| c.weight));
                // Fuera del arrastre del ADS (0,6..1,3 s) solo queda la viñeta de postura.
                if (0.6..1.3).contains(&lleva) {
                    r.crouch_vignette = r.crouch_vignette.max(
                        feel.as_ref().map_or(0.0, |f| f.last.postfx.vignette),
                    );
                    r.stance_seen = r
                        .stance_seen
                        .max(stance.as_ref().map_or(0.0, |s| s.0));
                }
            }
            6 => {
                r.radial_blur_peak = r.radial_blur_peak.max(
                    feel.as_ref().map_or(0.0, |f| f.last.postfx.radial_blur),
                );
                r.saw_postfx |= !postfx.is_empty();
            }
            _ => {}
        }
    }

    // Capturas en el momento concreto de cada paso (una petición por fotograma).
    if !r.foto_hecha {
        let shot: Option<(&str, f64)> = match r.paso {
            0 => Some(("01-wide", 1.0)),
            1 => Some(("02-zoom", 3.05)),
            2 => Some(("03-shot", 0.05)),
            3 => Some(("04-closing", 0.15)),
            _ => None,
        };
        if let Some((nombre, t_shot)) = shot
            && lleva >= t_shot
        {
            r.foto_hecha = true;
            foto(&mut commands, nombre);
        }
    }
    if !r.showcase_hecha {
        let showcase: Option<(&str, f64)> = match r.paso {
            0 => Some(("01-scope", 1.4)),
            4 => Some(("02-ads", 1.5)),
            5 => Some(("03-crouch", 1.1)),
            6 => Some(("04-landing", 0.06)),
            _ => None,
        };
        if let Some((nombre, t_shot)) = showcase
            && lleva >= t_shot
        {
            r.showcase_hecha = true;
            foto_showcase(&mut commands, nombre);
        }
    }

    // Al agacharse, soltar la tecla antes de terminar el paso para que la viñeta se apague.
    if r.paso == 5 && lleva >= 1.45 {
        if let Some(c) = crouching.as_deref_mut() {
            c.on = false;
        }
    }

    if lleva < dur(r.paso) {
        return;
    }

    match r.paso {
        0 => r.anota(
            r.saw_scope_active
                && r.saw_frame_active
                && r.saw_material
                && r.saw_body_hidden
                && r.saw_crosshair_hidden
                && (r.wide_fov_deg - 60.0).abs() < 2.5,
            &format!(
                "mira abierta: activa={}, visor={}, cuerpo oculto={}, mira CS oculta={}, FOV {:.1}°",
                r.saw_scope_active,
                r.saw_material,
                r.saw_body_hidden,
                r.saw_crosshair_hidden,
                r.wide_fov_deg
            ),
        ),
        1 => r.anota(
            view.zoom_norm > 0.9 && view.target_fov_rad.to_degrees() < 45.0,
            &format!(
                "rueda: zoom {:.2}, FOV {:.1}°",
                view.zoom_norm,
                view.target_fov_rad.to_degrees()
            ),
        ),
        2 => r.anota(
            r.max_kick_cross > 1.1 || r.max_kick_iris > 1.05,
            &format!(
                "disparo: cruz {:.2}, iris {:.2}",
                r.max_kick_cross, r.max_kick_iris
            ),
        ),
        3 => r.anota(
            r.saw_closing
                && !view.active
                && !view.frame.active
                && r.saw_material_gone
                && r.saw_body_restored,
            &format!(
                "fuera de la mira: activa={}, cierre={}, visor activo={}, material fuera={}, cuerpo visible={}",
                view.active,
                r.saw_closing,
                view.frame.active,
                r.saw_material_gone,
                r.saw_body_restored
            ),
        ),
        4 => r.anota(
            !view.active && r.ads_vignette > 0.05,
            &format!(
                "ADS sin mira: visor={}, viñeta {:.3}",
                view.active, r.ads_vignette
            ),
        ),
        5 => r.anota(
            r.crouch_weight > 0.9
                && (r.crouch_vignette - CROUCH_VIGNETTE).abs() < 0.02
                && (r.stance_seen - CROUCH_VIGNETTE).abs() < 0.02,
            &format!(
                "agachado: peso {:.2}, viñeta {:.3} (StanceVignette {:.3})",
                r.crouch_weight, r.crouch_vignette, r.stance_seen
            ),
        ),
        6 => r.anota(
            r.radial_blur_peak > 0.05 && r.saw_postfx,
            &format!(
                "blur radial de aterrizaje: pico {:.2}, post-FX={}",
                r.radial_blur_peak, r.saw_postfx
            ),
        ),
        7 => {
            if let Some(c) = crouching.as_deref_mut() {
                c.on = false;
            }
            let n = r.fallos;
            r.anota(n == 0, &format!("RESULTADO: {n} fallos"));
            salir.write(AppExit::Success);
            return;
        }
        _ => {}
    }
    r.paso += 1;
    r.t = ahora;
    r.entered = false;
}
