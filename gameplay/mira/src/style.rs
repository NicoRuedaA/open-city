//! Formas, modos de apertura, opciones del jugador y estilo de la mira.

use crate::colors::PRESETS;

/// Altura de pantalla para la que están escritos los tamaños (px de referencia).
pub const REFERENCE_HEIGHT: f32 = 1080.0;
pub const RESOLUTION_SCALE_MIN: f32 = 0.5;
pub const RESOLUTION_SCALE_MAX: f32 = 3.0;

/// Qué forma dibuja la mira. Los seis primeros son las formas clásicas (cruz con punto,
/// punto, anillo, estrella, chevrones y corchetes); `Cross` (sin punto) es la de CS:GO.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReticleShape {
    CrossWithDot = 0,
    Dot = 1,
    Ring = 2,
    Star = 3,
    Chevrons = 4,
    Brackets = 5,
    #[default]
    Cross = 6,
}

impl ReticleShape {
    /// Índice que entiende el shader (`if shape == ...`).
    pub fn glyph_index(self) -> u32 {
        self as u32
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::CrossWithDot => "cross_with_dot",
            Self::Dot => "dot",
            Self::Ring => "ring",
            Self::Star => "star",
            Self::Chevrons => "chevrons",
            Self::Brackets => "brackets",
            Self::Cross => "cross",
        }
    }
}

/// A qué apunta la mira. Un valor más alto gana sobre uno más bajo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReticleTarget {
    #[default]
    None,
    Interactable,
    EnemyInRange,
    Locked,
}

/// Cómo se abre la mira con la dispersión. El orden es el del menú de opciones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReticleBehaviour {
    ClassicStatic,
    #[default]
    Dynamic,
    Hybrid,
    DotOnly,
}

impl ReticleBehaviour {
    /// Clave para `ajustes.json`.
    pub fn key(self) -> &'static str {
        match self {
            Self::ClassicStatic => "classic_static",
            Self::Dynamic => "dynamic",
            Self::Hybrid => "hybrid",
            Self::DotOnly => "dot_only",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "classic_static" | "classic" | "static" | "clasica" | "fija" => Some(Self::ClassicStatic),
            "dynamic" | "dinamica" => Some(Self::Dynamic),
            "hybrid" | "hibrida" => Some(Self::Hybrid),
            "dot_only" | "dot" | "punto" | "solo_punto" => Some(Self::DotOnly),
            _ => None,
        }
    }

    /// Nombre para el aviso en pantalla (tecla `N`).
    pub fn label(self) -> &'static str {
        match self {
            Self::ClassicStatic => "Clásica fija",
            Self::Dynamic => "Dinámica",
            Self::Hybrid => "Híbrida",
            Self::DotOnly => "Solo punto",
        }
    }

    /// Siguiente modo al pulsar `N`.
    pub fn next(self) -> Self {
        match self {
            Self::Dynamic => Self::ClassicStatic,
            Self::ClassicStatic => Self::Hybrid,
            Self::Hybrid => Self::DotOnly,
            Self::DotOnly => Self::Dynamic,
        }
    }

    /// Modo anterior (flecha izquierda en Ajustes).
    pub fn previous(self) -> Self {
        match self {
            Self::Dynamic => Self::DotOnly,
            Self::ClassicStatic => Self::Dynamic,
            Self::Hybrid => Self::ClassicStatic,
            Self::DotOnly => Self::Hybrid,
        }
    }
}

/// Opciones de quien juega que afectan a la mira.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReticleSettings {
    pub behaviour: ReticleBehaviour,
    pub outline: bool,
    /// Sustituye al color del estilo cuando está puesto (paleta del jugador).
    pub fill_color: Option<[f32; 4]>,
}

impl Default for ReticleSettings {
    fn default() -> Self {
        Self { behaviour: ReticleBehaviour::Dynamic, outline: true, fill_color: None }
    }
}

/// Aspecto de la mira. Tamaños en píxeles de referencia (pantalla de 1080 líneas);
/// [`crate::resolution_scale`] los pasa a píxeles de pantalla.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReticleStyle {
    pub shape: ReticleShape,
    /// Distancia del centro al inicio de cada brazo.
    pub gap: f32,
    /// Distancia del centro al final de cada brazo.
    pub arm_length: f32,
    pub thickness: f32,
    pub dot_radius: f32,
    /// Radio de anillo, estrella, chevrones y corchetes.
    pub radius: f32,
    pub star_points: u32,
    pub star_inner: f32,
    /// Ancho del borde oscuro alrededor de la forma.
    pub outline_width: f32,
    pub fill_color: [f32; 4],
    pub outline_color: [f32; 4],
    pub enemy_color: [f32; 4],
    pub locked_color: [f32; 4],
    pub interactable_color: [f32; 4],
    pub hit_color: [f32; 4],
    pub headshot_color: [f32; 4],
    pub heavy_color: [f32; 4],
    // Geometría del hitmarker de cuatro trazos (px de referencia).
    pub hit_inner: f32,
    pub hit_length: f32,
    pub hit_thickness: f32,
    pub hit_kick: f32,
}

impl Default for ReticleStyle {
    fn default() -> Self {
        Self::csgo()
    }
}

impl ReticleStyle {
    /// Mira de CS:GO: cruz fina de cuatro brazos sin punto central, borde oscuro y
    /// un hitmarker de cuatro trazos diagonales.
    pub const fn csgo() -> Self {
        Self {
            shape: ReticleShape::Cross,
            gap: 2.5,
            arm_length: 9.0,
            thickness: 1.8,
            dot_radius: 1.6,
            radius: 10.0,
            star_points: 5,
            star_inner: 0.45,
            outline_width: 1.3,
            fill_color: PRESETS[0].rgba,
            outline_color: [0.031, 0.071, 0.110, 1.0],
            enemy_color: [1.0, 0.47, 0.40, 0.98],
            locked_color: [1.0, 0.80, 0.33, 1.0],
            interactable_color: [1.0, 1.0, 1.0, 0.98],
            hit_color: [1.0, 1.0, 1.0, 0.95],
            headshot_color: [1.0, 0.90, 0.35, 0.95],
            heavy_color: [1.0, 0.27, 0.30, 0.95],
            hit_inner: 3.6,
            hit_length: 5.6,
            hit_thickness: 1.8,
            hit_kick: 2.4,
        }
    }
}
