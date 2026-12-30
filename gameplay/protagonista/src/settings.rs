//! Los ajustes de quien juega. Dónde se guardan lo sabe el juego.

use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};
use city_crosshair::{ReticleBehaviour, ReticleColors};
use city_feel::DriveCamIntensity;
use serde_json::{json, Value};
use std::ops::RangeInclusive;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    /// Como se escribe en el archivo de ajustes y en `OC_CALIDAD`.
    pub fn key(self) -> &'static str {
        ["baja", "media", "alta"][self as usize]
    }

    pub fn from_key(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.key() == s)
    }

    pub fn label(self) -> &'static str {
        ["Baja", "Media", "Alta"][self as usize]
    }

    pub fn describe(self) -> &'static str {
        match self {
            Quality::Low => "La más fluida: sin reflejos ni efectos, y sombras sencillas.",
            Quality::Medium => "Sin reflejos ni desenfoque, y con sombras algo más cortas.",
            Quality::High => "La imagen completa. Pide una tarjeta gráfica potente.",
        }
    }
}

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

    /// Lo que hay que escribir: `stored` con lo que se ha cambiado desde `start`.
    pub fn to_store(self, start: Self, stored: Self) -> Self {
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
