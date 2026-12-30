//! Ajustes de quien juega: calidad, pantalla completa, volumen, ratón, sacudida, cámara de acción y mira.
//!
//! Se guardan en `ajustes.json`, junto a las partidas (`crate::save_files::folder`), un momento
//! después de cambiarlos. Lo que falte, esté mal escrito o se salga de lo permitido vuelve a su
//! valor de fábrica sin tocar lo demás. Los modos automáticos (`crate::modes`) ni los leen ni los
//! escriben, salvo que se les dé una carpeta con `OC_SAVES`. Lo que se fije con una variable (`OC_VOLUME`, `OC_MUTE`, `OC_SACUDIDA`, `OC_CALIDAD`, `OC_CAMARA_ACCION`, `OC_CAMARA_INTENSIDAD`)
//! vale para esa vez y no se guarda, salvo que se cambie jugando.
//!
//! El volumen y la sacudida viven donde siempre ([`SoundBank`], [`CameraShake`]) porque también se
//! cambian con M, +/− y K; aquí se copian para guardarlos.

pub use gameplay::settings::{MOUSE_RANGE, Settings};
use crate::quality::Quality;
use crate::save_files;
use crate::shake::CameraShake;
use crate::sound::SoundBank;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use city_feel::DriveCamIntensity;
use std::path::PathBuf;

pub const FILE: &str = "ajustes.json";

/// Dónde se guardan y con qué se arrancó.
#[derive(Resource, Debug, Clone)]
struct Files {
    /// `None`: no se guardan (modos automáticos).
    path: Option<PathBuf>,
    stored: Settings,
    start: Settings,
}

/// Los de este arranque, antes de que exista la ventana.
pub fn load_for_window() -> Settings {
    load().start
}

/// Los guardados y los de este arranque, que pueden llevar algo fijado con variables.
fn load() -> Files {
    let path = (!crate::modes::automatic() || std::env::var_os("OC_SAVES").is_some()).then(|| save_files::folder().join(FILE));
    let stored = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).map_or(Settings::default(), |s| Settings::from_json(&s));
    let env = |k: &str| std::env::var(k).ok();
    let start = Settings {
        quality: env("OC_CALIDAD").and_then(|v| Quality::from_key(&v)).unwrap_or(stored.quality),
        volume: env("OC_VOLUME").and_then(|v| v.parse::<f32>().ok()).map_or(stored.volume, |v| v.clamp(0.0, 1.0)),
        muted: stored.muted || std::env::var_os("OC_MUTE").is_some(),
        shake: env("OC_SACUDIDA").map_or(stored.shake, |v| v != "0"),
        action_camera: env("OC_CAMARA_ACCION").map_or(stored.action_camera, |v| v != "0"),
        action_camera_intensity: env("OC_CAMARA_INTENSIDAD")
            .and_then(|v| DriveCamIntensity::from_key(&v))
            .unwrap_or(stored.action_camera_intensity),
        ..stored
    };
    Files { path, stored, start }
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        // Aquí y no en `folder`: la ventana lee los ajustes antes de que haya registro.
        info!("partidas y ajustes en {}", save_files::folder().display());
        let files = load();
        app.insert_resource(files.start)
            .insert_resource(files)
            .add_systems(PostStartup, hand_out)
            .add_systems(PreUpdate, toggle_fullscreen.after(bevy::input::InputSystems))
            .add_systems(PostUpdate, (collect, show_window).chain())
            .add_systems(Last, store);
    }
}

/// Reparte al arrancar lo que vive en otros sitios.
fn hand_out(settings: Res<Settings>, bank: Option<ResMut<SoundBank>>, shake: Option<ResMut<CameraShake>>) {
    if let Some(mut bank) = bank {
        bank.set_volume(settings.volume, settings.muted);
    }
    if let Some(mut shake) = shake {
        shake.enabled = settings.shake;
    }
}

/// Recoge lo que se cambia con M, +/− y K.
fn collect(mut settings: ResMut<Settings>, bank: Option<Res<SoundBank>>, shake: Option<Res<CameraShake>>) {
    let mut now = *settings;
    if let Some(b) = bank {
        (now.volume, now.muted) = b.volume();
    }
    if let Some(s) = shake {
        now.shake = s.enabled;
    }
    settings.set_if_neq(now);
}

fn toggle_fullscreen(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<Settings>) {
    if keys.just_pressed(KeyCode::F11) {
        settings.fullscreen = !settings.fullscreen;
    }
}

fn show_window(settings: Res<Settings>, mut last: Local<Option<bool>>, mut window: Query<&mut Window, With<PrimaryWindow>>) {
    // La ventana ya nace como toca: aquí solo los cambios.
    if last.replace(settings.fullscreen).is_some_and(|l| l != settings.fullscreen)
        && let Ok(mut w) = window.single_mut()
    {
        w.mode = settings.window_mode();
    }
}

/// Escribe el archivo medio segundo después del último cambio, o al salir.
fn store(settings: Res<Settings>, mut files: ResMut<Files>, time: Res<Time<Real>>, mut exit: MessageReader<AppExit>, mut seen: Local<Option<(Settings, f32)>>) {
    if files.path.is_none() {
        return;
    }
    let now = settings.to_store(files.start, files.stored);
    let waited = match &mut *seen {
        Some((s, t)) if *s == now => {
            *t += time.delta_secs();
            *t
        }
        _ => {
            *seen = Some((now, 0.0));
            0.0
        }
    };
    if now == files.stored || (waited < 0.5 && exit.read().count() == 0) {
        return;
    }
    let Some(path) = &files.path else { return };
    let text = serde_json::to_string_pretty(&now.to_json()).unwrap_or_default();
    let result = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| save_files::write_safely(path, text.as_bytes()));
    match result {
        Ok(()) => info!("ajustes guardados"),
        Err(e) => warn!("no se pudieron guardar los ajustes en {}: {e}", path.display()),
    }
    // Si ha fallado no se insiste cada fotograma: se probará con el próximo cambio.
    files.stored = now;
    files.start = *settings;
}
