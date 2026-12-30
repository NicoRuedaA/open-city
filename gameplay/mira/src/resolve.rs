//! Resolución de un fotograma de mira: qué se ve, forma, apertura, colores y hitmarker,
//! con la regla de open-city (solo ADS) y la apertura CS:GO por píxeles de referencia.

use crate::hit::HitKind;
use crate::spread::movement_gap_px;
use crate::style::{
    REFERENCE_HEIGHT, RESOLUTION_SCALE_MAX, RESOLUTION_SCALE_MIN, ReticleBehaviour, ReticleSettings,
    ReticleShape, ReticleStyle, ReticleTarget,
};

/// Cuánto se exagera la dispersión real (grados) al pasarla a apertura visible.
pub const SPREAD_GAIN: f32 = 6.0;
/// Lo máximo que la apertura suma al `gap` (px de referencia).
pub const MAX_SPREAD_GAP: f32 = 24.0;
/// Radio del punto cuando no hay arma.
pub const UNARMED_DOT_RADIUS: f32 = 2.0;
/// Los brazos nunca quedan más cerca del borde de la apertura que esto.
pub const MIN_ARM_MARGIN: f32 = 6.0;

pub const NO_OUTLINE: [f32; 4] = [0.0, 0.0, 0.0, 0.0];

/// Píxeles de referencia a píxeles de pantalla.
pub fn resolution_scale(viewport_height: f32) -> f32 {
    if viewport_height.is_finite() && viewport_height > 0.0 {
        (viewport_height / REFERENCE_HEIGHT).clamp(RESOLUTION_SCALE_MIN, RESOLUTION_SCALE_MAX)
    } else {
        1.0
    }
}

/// Anchura aparente de un ángulo en píxeles de referencia, con la misma conversión que el
/// rayo de puntería: tangente del ángulo por la focal de la cámara.
pub fn degrees_to_reference_pixels(
    degrees: f32,
    viewport_width: f32,
    viewport_height: f32,
    field_of_view_degrees: f32,
) -> f32 {
    if degrees <= 0.0
        || viewport_width <= 0.0
        || viewport_height <= 0.0
        || field_of_view_degrees <= 1.0
        || field_of_view_degrees >= 179.0
    {
        return 0.0;
    }
    let focal_pixels = viewport_width * 0.5 / (field_of_view_degrees.to_radians() * 0.5).tan();
    degrees.to_radians().tan() * focal_pixels / resolution_scale(viewport_height)
}

/// Convierte una dispersión en grados a apertura en px de referencia (con ganancia y tope).
pub fn spread_from_degrees(
    degrees: f32,
    viewport_width: f32,
    viewport_height: f32,
    field_of_view_degrees: f32,
) -> f32 {
    (SPREAD_GAIN
        * degrees_to_reference_pixels(degrees, viewport_width, viewport_height, field_of_view_degrees))
        .min(MAX_SPREAD_GAP)
}

/// Lo que el juego sabe de la puntería en un fotograma.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReticleState {
    /// Hay un arma equipada (no manos vacías).
    pub armed: bool,
    /// Apuntando (ADS, botón derecho / R). La mira solo se enseña apuntando.
    pub aiming: bool,
    /// Menú, pausa, cámara libre u otro modo que tapa la mira.
    pub suppressed: bool,
    /// Mira por un visor que dibuja su propia imagen.
    pub scoped: bool,
    pub interactable: bool,
    pub enemy_in_range: bool,
    pub locked: bool,
    /// Apertura acumulada por disparos (px de referencia).
    pub fire_bloom_px: f32,
    /// Velocidad horizontal del jugador (m/s).
    pub movement_speed_ms: f32,
    pub airborne: bool,
    /// Fuerza del destello de acierto (0..1).
    pub hit_marker: f32,
    pub hit_kind: HitKind,
}

/// Todo lo que se dibuja en un fotograma (tamaños en px de referencia salvo `scale`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReticleFrame {
    /// La cruz se ve (apuntando, armado y sin nada que la tape).
    pub visible: bool,
    pub shape: ReticleShape,
    pub target: ReticleTarget,
    /// Píxeles de referencia a píxeles de pantalla.
    pub scale: f32,
    pub gap: f32,
    pub arm_length: f32,
    pub thickness: f32,
    pub dot_radius: f32,
    pub radius: f32,
    pub star_points: u32,
    pub star_inner: f32,
    /// Cero si el borde oscuro está apagado.
    pub outline_width: f32,
    pub fill: [f32; 4],
    pub outline: [f32; 4],
    /// Fuerza del hitmarker (0..1); se dibuja aunque la cruz no se vea (disparo desde cadera).
    pub hit_marker: f32,
    pub hit_color: [f32; 4],
    pub hit_inner: f32,
    pub hit_length: f32,
    pub hit_thickness: f32,
    pub hit_kick: f32,
    /// Opacidad de la cruz (1 apuntando; 0 si solo se dibuja el hitmarker).
    pub base_alpha: f32,
    /// Mitad del lado del quad en px de referencia (el shader mapea UV a ±extent).
    pub extent: f32,
}

impl Default for ReticleFrame {
    fn default() -> Self {
        let style = ReticleStyle::csgo();
        Self {
            visible: false,
            shape: style.shape,
            target: ReticleTarget::None,
            scale: 1.0,
            gap: style.gap,
            arm_length: style.arm_length,
            thickness: style.thickness,
            dot_radius: style.dot_radius,
            radius: style.radius,
            star_points: style.star_points,
            star_inner: style.star_inner,
            outline_width: style.outline_width,
            fill: style.fill_color,
            outline: style.outline_color,
            hit_marker: 0.0,
            hit_color: style.hit_color,
            hit_inner: style.hit_inner,
            hit_length: style.hit_length,
            hit_thickness: style.hit_thickness,
            hit_kick: style.hit_kick,
            base_alpha: 0.0,
            extent: 24.0,
        }
    }
}

impl ReticleFrame {
    /// Hay que enseñar el nodo si se ve la cruz o si el hitmarker sigue vivo.
    pub fn shown(&self) -> bool {
        (self.visible && self.base_alpha > 0.0) || self.hit_marker > 0.0
    }
}

/// Apertura total del `gap` según el modo elegido (px de referencia, con tope).
pub fn spread_gap_pixels(state: &ReticleState, settings: &ReticleSettings) -> f32 {
    if !state.armed {
        return 0.0;
    }
    let fire = match settings.behaviour {
        ReticleBehaviour::Dynamic | ReticleBehaviour::Hybrid => state.fire_bloom_px.max(0.0),
        ReticleBehaviour::ClassicStatic | ReticleBehaviour::DotOnly => 0.0,
    };
    let moving = match settings.behaviour {
        ReticleBehaviour::Dynamic => movement_gap_px(state.movement_speed_ms, state.airborne),
        _ => 0.0,
    };
    (fire + moving).min(MAX_SPREAD_GAP)
}

/// Decide el fotograma completo a partir del estado, el estilo y las opciones.
pub fn resolve(
    state: &ReticleState,
    style: &ReticleStyle,
    settings: &ReticleSettings,
    _viewport_width: f32,
    viewport_height: f32,
    _field_of_view_degrees: f32,
) -> ReticleFrame {
    let target = if state.locked {
        ReticleTarget::Locked
    } else if state.enemy_in_range {
        ReticleTarget::EnemyInRange
    } else if state.interactable {
        ReticleTarget::Interactable
    } else {
        ReticleTarget::None
    };

    let visible = state.armed && state.aiming && !state.suppressed && !state.scoped;
    let shape = if !state.armed || settings.behaviour == ReticleBehaviour::DotOnly {
        ReticleShape::Dot
    } else {
        style.shape
    };
    let scale = resolution_scale(viewport_height);
    let gap = style.gap + spread_gap_pixels(state, settings);
    // Los brazos siguen viéndose por muy lejos que se abra la mira.
    let arm_length = style.arm_length.max(gap + MIN_ARM_MARGIN);
    let thickness = style.thickness;
    let dot_radius = if state.armed { style.dot_radius } else { UNARMED_DOT_RADIUS };
    let radius = style.radius;
    let star_points = style.star_points.max(3);
    let star_inner = style.star_inner;
    let outline_width = if settings.outline { style.outline_width } else { 0.0 };
    let fill = match target {
        ReticleTarget::Locked => style.locked_color,
        ReticleTarget::EnemyInRange => style.enemy_color,
        ReticleTarget::Interactable => style.interactable_color,
        ReticleTarget::None => settings.fill_color.unwrap_or(style.fill_color),
    };
    let outline = if settings.outline { style.outline_color } else { NO_OUTLINE };
    let hit_marker = state.hit_marker.clamp(0.0, 1.0);
    let hit_color = match state.hit_kind {
        HitKind::Headshot => style.headshot_color,
        HitKind::Heavy => style.heavy_color,
        HitKind::Normal => style.hit_color,
    };
    let base_alpha = if visible { 1.0 } else { 0.0 };

    let mut frame = ReticleFrame {
        visible,
        shape,
        target,
        scale,
        gap,
        arm_length,
        thickness,
        dot_radius,
        radius,
        star_points,
        star_inner,
        outline_width,
        fill,
        outline,
        hit_marker,
        hit_color,
        hit_inner: style.hit_inner,
        hit_length: style.hit_length,
        hit_thickness: style.hit_thickness,
        hit_kick: style.hit_kick,
        base_alpha,
        extent: 0.0,
    };
    frame.extent = half_extent(&frame);
    frame
}

/// Radio (px de referencia) que necesita el quad para contener la forma abierta y el
/// hitmarker, con margen para el borde y el suavizado.
pub fn half_extent(frame: &ReticleFrame) -> f32 {
    let shape_reach = match frame.shape {
        ReticleShape::Cross | ReticleShape::CrossWithDot => frame.arm_length + frame.thickness * 0.5,
        ReticleShape::Dot => frame.dot_radius + frame.thickness * 0.5,
        ReticleShape::Ring => frame.radius + frame.thickness * 0.5,
        ReticleShape::Star | ReticleShape::Chevrons | ReticleShape::Brackets => frame.radius + frame.thickness * 0.5,
    };
    let hit_reach = (frame.hit_inner + frame.hit_length + frame.hit_kick) * std::f32::consts::SQRT_2
        + frame.hit_thickness * 0.5;
    let reach = shape_reach.max(hit_reach);
    let outlined = reach + frame.outline_width + 2.0;
    // El quad siempre contiene el tope de apertura para no redimensionar de más.
    outlined.max(16.0)
}
