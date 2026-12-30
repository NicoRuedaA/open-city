//! Game feel puro (sin Bevy): trauma, hitstop, cámara lenta, curvas, feedbacks
//! temporizados, haptics y ondas de choque para Open City.
//!
//! - Estado integrado en [`FeelRuntime`]: trauma al cuadrado, hitstop, cámara lenta suave con
//!   warpeo de tono de audio, muelles de FOV y retroceso, haptics y [`FeedbackCue`] compuestos,
//!   más impulsos de explosión por lote.
//! - Curvas analíticas ([`FeelCurveKind`]) y muelle exacto independiente de los FPS ([`FloatSpring`]).
//! - Feedbacks temporizados estilo MMF ([`FeelFeedback`], [`FeelSequence`]) y presets con nombre
//!   (`FeelRuntime::trigger_preset`) orquestados por un único árbitro.

mod blast;
mod curves;
mod drive_cam;
mod feedbacks;
mod haptics;
mod runtime;
mod scope;
mod spring;

pub use blast::{
    BlastImpulse, BlastTarget, compute_falloff, eval_sphere_blast_batch, probe_height_offsets,
    radius_falloff,
};
pub use curves::{BakedCurve, FeelCurveKind, eval_curve};
pub use drive_cam::{
    DriveCamFrame, DriveCamInput, DriveCamIntensity, DriveCamera, SPEED_RUMBLE_FULL, SPEED_RUMBLE_START,
    speed_rumble_envelope,
};
pub use feedbacks::{FeelFeedback, FeelFeedbackKind, FeelPlayContext, FeelSequence, PRESET_NAMES};
pub use haptics::{
    HapticCue, HapticCueSpec, HapticPrimitive, HapticStep, PadFamily, build_pad_pattern,
    haptic_spec,
};
pub use scope::{
    MAX_FRAME_DT, ScopeFrame, ScopeSpec, ScopeState, exp_interp_to, look_sensitivity_scale,
    scope_bezel_radius_normalized, should_be_scoped, step as step_scope, step_harmonic_spring,
    step_zoom, target_fov, trigger_shot_kick, use_lite_mode,
};
pub use runtime::{
    CameraBasis, CameraFrame, FeelPostFxFrame, FeelRuntime, FeelStepOutput, ShockCandidate,
    ShockImpulseEvent, ShockQueryRequest, ShockRingFrame,
};
pub use spring::FloatSpring;

/// Cue compuesto con los campos de un solo golpe de game feel (trauma, hitstop, FOV,
/// retroceso y haptics).
#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackCue {
    pub name: String,
    pub trauma: f32,
    pub hitstop_sec: f32,
    pub hitstop_time_scale: f32,
    pub fov_kick_deg: f32,
    pub recoil_pitch_rad: f32,
    pub recoil_yaw_rad: f32,
    pub haptic_low: f32,
    pub haptic_high: f32,
    pub haptic_duration_sec: f32,
    pub trigger_resistance: f32,
}

impl Default for FeedbackCue {
    fn default() -> Self {
        Self {
            name: "DefaultCue".into(),
            trauma: 0.0,
            hitstop_sec: 0.0,
            hitstop_time_scale: 0.05,
            fov_kick_deg: 0.0,
            recoil_pitch_rad: 0.0,
            recoil_yaw_rad: 0.0,
            haptic_low: 0.0,
            haptic_high: 0.0,
            haptic_duration_sec: 0.0,
            trigger_resistance: 0.0,
        }
    }
}

impl FeedbackCue {
    /// Preset de referencia `HeavyShotgun` (prueba numérica).
    pub fn heavy_shotgun() -> Self {
        Self {
            name: "HeavyShotgun".into(),
            trauma: 0.8,
            hitstop_sec: 0.06,
            hitstop_time_scale: 0.04,
            fov_kick_deg: -4.0,
            recoil_pitch_rad: 0.12,
            recoil_yaw_rad: 0.0,
            haptic_low: 0.9,
            haptic_high: 0.6,
            haptic_duration_sec: 0.15,
            trigger_resistance: 0.7,
        }
    }
}
