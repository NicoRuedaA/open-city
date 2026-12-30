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

use crate::quality::Quality;
use crate::save_files;
use crate::shake::CameraShake;
use crate::sound::SoundBank;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};
use city_crosshair::{ReticleBehaviour, ReticleColors};
use city_feel::DriveCamIntensity;
use serde_json::{json, Value};
use std::ops::RangeInclusive;
use std::path::PathBuf;

pub const FILE: &str = "ajustes.json";
/// Multiplica la velocidad normal del ratón.
pub const MOUSE_RANGE: RangeInclusive<f32> = 0.2..=3.0;

#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub quality: Quality,
    pub fullscreen: bool,
    pub volume: f32,
    pub muted: bool,
    pub mouse: f32,
    pub invert_y: bool,
    pub shake: bool,
    /// Cámara de acción al conducir (si no, la cámara de conducción clásica).
    pub action_camera: bool,
    /// Intensidad de la cámara de acción (suave / normal / marcada).
    pub action_camera_intensity: DriveCamIntensity,
    /// Posición en la paleta de `ReticleColors` (tecla `O`).
    pub crosshair_color: usize,
    /// Borde oscuro alrededor de la mira.
    pub crosshair_outline: bool,
    /// Modo de apertura de la mira (tecla `N`).
    pub crosshair_style: ReticleBehaviour,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: Quality::High,
            fullscreen: false,
            volume: crate::sound::DEFAULT_VOLUME,
            muted: false,
            mouse: 1.0,
            invert_y: false,
            shake: true,
            action_camera: true,
            action_camera_intensity: DriveCamIntensity::Normal,
            crosshair_color: ReticleColors::DEFAULT_INDEX,
            crosshair_outline: true,
            crosshair_style: ReticleBehaviour::Dynamic,
        }
    }
}

impl Settings {
    pub fn to_json(&self) -> Value {
        // Dos decimales: 0,7 no debe salir como 0,699999988.
        let short = |x: f32| (x as f64 * 100.0).round() / 100.0;
        json!({
            "version": 1,
            "calidad": self.quality.key(),
            "pantalla_completa": self.fullscreen,
            "volumen": short(self.volume),
            "silencio": self.muted,
            "raton": short(self.mouse),
            "invertir_vertical": self.invert_y,
            "sacudida": self.shake,
            "camara_accion": self.action_camera,
            "camara_accion_intensidad": self.action_camera_intensity.key(),
            "crosshair_color": ReticleColors::key(self.crosshair_color),
            "crosshair_outline": self.crosshair_outline,
            "crosshair_style": self.crosshair_style.key(),
        })
    }

    pub fn from_json(s: &str) -> Self {
        let v: Value = serde_json::from_str(s).unwrap_or(Value::Null);
        let d = Self::default();
        let flag = |k: &str, or: bool| v.get(k).and_then(Value::as_bool).unwrap_or(or);
        let number = |k: &str, range: RangeInclusive<f32>, or: f32| v.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| range.contains(x)).unwrap_or(or);
        let crosshair_color = match v.get("crosshair_color") {
            Some(Value::String(s)) => ReticleColors::index_from_key(s).unwrap_or(d.crosshair_color),
            Some(Value::Number(n)) => n.as_u64().map_or(d.crosshair_color, |i| (i as usize).min(ReticleColors::COUNT - 1)),
            _ => d.crosshair_color,
        };
        Self {
            quality: v.get("calidad").and_then(Value::as_str).and_then(Quality::from_key).unwrap_or(d.quality),
            fullscreen: flag("pantalla_completa", d.fullscreen),
            volume: number("volumen", 0.0..=1.0, d.volume),
            muted: flag("silencio", d.muted),
            mouse: number("raton", MOUSE_RANGE, d.mouse),
            invert_y: flag("invertir_vertical", d.invert_y),
            shake: flag("sacudida", d.shake),
            action_camera: flag("camara_accion", d.action_camera),
            action_camera_intensity: v
                .get("camara_accion_intensidad")
                .and_then(Value::as_str)
                .and_then(DriveCamIntensity::from_key)
                .unwrap_or(d.action_camera_intensity),
            crosshair_color,
            crosshair_outline: flag("crosshair_outline", d.crosshair_outline),
            crosshair_style: v.get("crosshair_style").and_then(Value::as_str).and_then(ReticleBehaviour::from_key).unwrap_or(d.crosshair_style),
        }
    }

    /// Los de este arranque, antes de que exista la ventana.
    pub fn load_for_window() -> Self {
        Self::load().start
    }

    /// Los guardados y los de este arranque, que pueden llevar algo fijado con variables.
    fn load() -> Files {
        let path = (!crate::modes::automatic() || std::env::var_os("OC_SAVES").is_some()).then(|| save_files::folder().join(FILE));
        let stored = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).map_or(Self::default(), |s| Self::from_json(&s));
        let env = |k: &str| std::env::var(k).ok();
        let start = Self {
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

    /// Lo que hay que escribir: `stored` con lo que se ha cambiado desde `start`.
    fn to_store(self, start: Self, stored: Self) -> Self {
        fn pick<T: PartialEq>(now: T, start: T, stored: T) -> T {
            if now == start { stored } else { now }
        }
        Self {
            quality: pick(self.quality, start.quality, stored.quality),
            fullscreen: self.fullscreen,
            volume: pick(self.volume, start.volume, stored.volume),
            muted: pick(self.muted, start.muted, stored.muted),
            mouse: self.mouse,
            invert_y: self.invert_y,
            shake: pick(self.shake, start.shake, stored.shake),
            action_camera: pick(self.action_camera, start.action_camera, stored.action_camera),
            action_camera_intensity: pick(self.action_camera_intensity, start.action_camera_intensity, stored.action_camera_intensity),
            crosshair_color: pick(self.crosshair_color, start.crosshair_color, stored.crosshair_color),
            crosshair_outline: pick(self.crosshair_outline, start.crosshair_outline, stored.crosshair_outline),
            crosshair_style: pick(self.crosshair_style, start.crosshair_style, stored.crosshair_style),
        }
    }

    /// Modo de ventana que toca.
    pub fn window_mode(&self) -> WindowMode {
        if self.fullscreen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed }
    }

    /// Giro de la cámara (rad) para un movimiento del ratón (px): horizontal y vertical.
    pub fn look(&self, motion: Vec2) -> Vec2 {
        const RAD_PER_PX: f32 = 0.003;
        let v = motion * RAD_PER_PX * self.mouse;
        if self.invert_y { v.with_y(-v.y) } else { v }
    }
}

/// Dónde se guardan y con qué se arrancó.
#[derive(Resource, Debug, Clone)]
struct Files {
    /// `None`: no se guardan (modos automáticos).
    path: Option<PathBuf>,
    stored: Settings,
    start: Settings,
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        // Aquí y no en `folder`: la ventana lee los ajustes antes de que haya registro.
        info!("partidas y ajustes en {}", save_files::folder().display());
        let files = Settings::load();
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

#[cfg(test)]
mod tests {
    use super::*;

    const ODD: Settings = Settings {
        quality: Quality::Low,
        fullscreen: true,
        volume: 0.35,
        muted: true,
        mouse: 1.7,
        invert_y: true,
        shake: false,
        action_camera: false,
        action_camera_intensity: DriveCamIntensity::Marked,
        crosshair_color: 3,
        crosshair_outline: false,
        crosshair_style: ReticleBehaviour::Hybrid,
    };

    #[test]
    fn roundtrip() {
        assert_eq!(Settings::from_json(&ODD.to_json().to_string()), ODD);
        assert_eq!(Settings::from_json(&Settings::default().to_json().to_string()), Settings::default());
    }

    #[test]
    fn anything_wrong_goes_back_to_the_default_alone() {
        for bad in ["", "no es json", "[]", "null", "{}", "{\"volumen\":"] {
            assert_eq!(Settings::from_json(bad), Settings::default(), "{bad}");
        }
        let s = Settings::from_json(r#"{"calidad":"ultra","volumen":7,"raton":0,"silencio":"sí","invertir_vertical":true,"sacudida":3,"pantalla_completa":true}"#);
        assert_eq!(s, Settings { invert_y: true, fullscreen: true, ..default() });
        assert_eq!(Settings::from_json(r#"{"raton":-1,"volumen":-0.1}"#), Settings::default());
    }

    /// Lo fijado con una variable no se guarda; lo cambiado jugando, sí.
    #[test]
    fn only_what_the_player_changes_is_stored() {
        let stored = Settings { volume: 0.5, ..default() };
        let start = Settings { muted: true, quality: Quality::Low, ..stored };
        assert_eq!(start.to_store(start, stored), stored);
        let played = Settings { volume: 0.9, mouse: 2.0, ..start };
        assert_eq!(played.to_store(start, stored), Settings { volume: 0.9, mouse: 2.0, ..stored });
        let unmuted_and_back = Settings { muted: false, ..start };
        assert!(!unmuted_and_back.to_store(start, stored).muted);
    }

    #[test]
    fn action_camera_options_roundtrip_and_old_files_get_defaults() {
        let old = r#"{"calidad":"alta","volumen":0.7,"raton":1.0}"#;
        let s = Settings::from_json(old);
        assert!(s.action_camera);
        assert_eq!(s.action_camera_intensity, DriveCamIntensity::Normal);

        let chosen = Settings::from_json(r#"{"camara_accion":false,"camara_accion_intensidad":"marcada"}"#);
        assert!(!chosen.action_camera);
        assert_eq!(chosen.action_camera_intensity, DriveCamIntensity::Marked);

        let bad = Settings::from_json(r#"{"camara_accion":"no","camara_accion_intensidad":"brutal"}"#);
        assert!(bad.action_camera);
        assert_eq!(bad.action_camera_intensity, DriveCamIntensity::Normal);

        let stored = Settings { action_camera: false, ..default() };
        let start = Settings { action_camera_intensity: DriveCamIntensity::Soft, ..stored };
        assert_eq!(start.to_store(start, stored), stored);
        let played = Settings { action_camera: true, ..start };
        assert!(played.to_store(start, stored).action_camera);
        assert_eq!(played.to_store(start, stored).action_camera_intensity, stored.action_camera_intensity);
    }

    #[test]
    fn crosshair_options_roundtrip_and_old_files_get_defaults() {
        assert_eq!(Settings::from_json(&ODD.to_json().to_string()), ODD);
        // Un `ajustes.json` antiguo (sin claves de mira) arranca con los valores de fábrica.
        let old = r#"{"calidad":"alta","volumen":0.7,"raton":1.0}"#;
        let s = Settings::from_json(old);
        assert_eq!(s.crosshair_color, ReticleColors::DEFAULT_INDEX);
        assert!(s.crosshair_outline);
        assert_eq!(s.crosshair_style, ReticleBehaviour::Dynamic);

        let chosen = Settings::from_json(
            r#"{"crosshair_color":"mint_green","crosshair_outline":false,"crosshair_style":"classic_static"}"#,
        );
        assert_eq!(chosen.crosshair_color, 2);
        assert!(!chosen.crosshair_outline);
        assert_eq!(chosen.crosshair_style, ReticleBehaviour::ClassicStatic);

        let indexed = Settings::from_json(r#"{"crosshair_color":6,"crosshair_style":"dot_only"}"#);
        assert_eq!(indexed.crosshair_color, 6);
        assert_eq!(indexed.crosshair_style, ReticleBehaviour::DotOnly);

        let bad = Settings::from_json(
            r#"{"crosshair_color":"chartreuse","crosshair_outline":"sí","crosshair_style":"rara"}"#,
        );
        assert_eq!(bad.crosshair_color, ReticleColors::DEFAULT_INDEX);
        assert!(bad.crosshair_outline);
        assert_eq!(bad.crosshair_style, ReticleBehaviour::Dynamic);

        let clamped = Settings::from_json(r#"{"crosshair_color":99}"#);
        assert_eq!(clamped.crosshair_color, ReticleColors::COUNT - 1);
    }

    #[test]
    fn mouse_speed_and_inversion() {
        let normal = Settings::default().look(Vec2::new(10.0, 10.0));
        assert_eq!(normal, Vec2::splat(10.0 * 0.003));
        let s = Settings { mouse: 2.0, invert_y: true, ..default() };
        assert_eq!(s.look(Vec2::new(10.0, 10.0)), Vec2::new(normal.x * 2.0, -normal.y * 2.0));
    }
}
