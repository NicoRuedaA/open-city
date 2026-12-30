//! Definición de feedbacks temporizados estilo MMF (`FeelFeedback.cs`, `FeelStandardFeedbacks.cs`,
//! `FeelExtraFeedbacks.cs`) y secuencias (`FeelPlayer` sin depender de nodos de Godot).

use glam::{Vec2, Vec3};

use crate::curves::FeelCurveKind;

#[derive(Debug, Clone)]
pub struct FeelPlayContext {
    pub world_position: Option<Vec3>,
    pub intensity: f32,
}

impl Default for FeelPlayContext {
    fn default() -> Self {
        Self {
            world_position: None,
            intensity: 1.0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum FeelFeedbackKind {
    FovKick {
        kick_deg: f32,
        use_spring: bool,
        spring_freq_hz: f32,
        spring_damping: f32,
    },
    RadialKick {
        radial_distance_m: f32,
        coupled_radial_blur: f32,
    },
    UpwardsKick {
        upwards_m: f32,
        pitch_kick_deg: f32,
        use_spring: bool,
        spring_freq_hz: f32,
        spring_damping: f32,
    },
    RadialBlur {
        max_blur: f32,
        screen_center: Vec2,
    },
    CameraShake {
        trauma_amount: f32,
        decay_per_sec: f32,
        freq_hz: f32,
        max_pos_m: f32,
        max_rot_deg: f32,
    },
    TimeScale {
        target_scale: f32,
        priority: i32,
    },
    ChromaticFlash {
        chromatic: f32,
        vignette: f32,
        flash_color: [f32; 4],
    },
    Haptics {
        weak_motor: f32,
        strong_motor: f32,
    },
    Shockwave {
        max_radius_m: f32,
        speed_mps: f32,
        max_rigid_impulse: f32,
        max_char_hop_speed: f32,
        vertical_loft: f32,
        require_los: bool,
        spawn_ring_vfx: bool,
        ring_color: [f32; 4],
    },
    DirectionalFlinch {
        source_world_pos: Vec3,
        roll_deg: f32,
        edge_pulse: f32,
        edge_color: [f32; 4],
    },
    AudioConcussion {
        min_cutoff_hz: f32,
    },
}

impl FeelFeedbackKind {
    pub fn default_curve(&self) -> FeelCurveKind {
        match self {
            Self::FovKick { .. } => FeelCurveKind::FovKick,
            Self::RadialKick { .. } => FeelCurveKind::RadialKick,
            Self::UpwardsKick { .. } => FeelCurveKind::UpwardsKick,
            Self::RadialBlur { .. } => FeelCurveKind::RadialBlur,
            Self::TimeScale { .. } => FeelCurveKind::HitStopFreeze,
            Self::AudioConcussion { .. } => FeelCurveKind::ConcussionMuffle,
            _ => FeelCurveKind::PunchDecay,
        }
    }

    pub fn default_duration(&self) -> f32 {
        match self {
            Self::FovKick { .. } => 0.22,
            Self::RadialKick { .. } => 0.18,
            Self::UpwardsKick { .. } => 0.26,
            Self::RadialBlur { .. } => 0.25,
            Self::CameraShake { .. } => 0.05,
            Self::TimeScale { .. } => 0.12,
            Self::ChromaticFlash { .. } => 0.25,
            Self::Haptics { .. } => 0.15,
            Self::Shockwave { .. } => 0.6,
            Self::DirectionalFlinch { .. } => 0.3,
            Self::AudioConcussion { .. } => 1.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FeelFeedback {
    pub active: bool,
    pub label: String,
    pub initial_delay_sec: f32,
    pub duration_sec: f32,
    pub unscaled_time: bool,
    pub intensity_multiplier: f32,
    pub chance: f32,
    pub cooldown_sec: f32,
    pub use_distance_attenuation: bool,
    pub max_range_meters: f32,
    pub curve_kind: FeelCurveKind,
    pub custom_curve: Option<crate::curves::BakedCurve>,
    pub spring_freq_hz: f32,
    pub spring_damping: f32,
    pub kind: FeelFeedbackKind,
    pub(crate) last_played_sec: f64,
}

impl FeelFeedback {
    pub fn new(kind: FeelFeedbackKind) -> Self {
        let curve_kind = kind.default_curve();
        let duration_sec = kind.default_duration();
        Self {
            active: true,
            label: String::new(),
            initial_delay_sec: 0.0,
            duration_sec,
            unscaled_time: true,
            intensity_multiplier: 1.0,
            chance: 1.0,
            cooldown_sec: 0.0,
            use_distance_attenuation: false,
            max_range_meters: 35.0,
            curve_kind,
            custom_curve: None,
            spring_freq_hz: 5.5,
            spring_damping: 0.45,
            kind,
            last_played_sec: f64::NEG_INFINITY,
        }
    }

    pub fn with_curve(mut self, curve: FeelCurveKind) -> Self {
        self.curve_kind = curve;
        self
    }

    pub fn with_duration(mut self, dur: f32) -> Self {
        self.duration_sec = dur;
        self
    }

    pub fn with_delay(mut self, delay_sec: f32) -> Self {
        self.initial_delay_sec = delay_sec;
        self
    }

    pub fn with_cooldown(mut self, cooldown_sec: f32) -> Self {
        self.cooldown_sec = cooldown_sec;
        self
    }

    pub fn with_distance_attenuation(mut self, max_range_m: f32) -> Self {
        self.use_distance_attenuation = true;
        self.max_range_meters = max_range_m;
        self
    }

    pub(crate) fn can_trigger(&self, now_sec: f64) -> bool {
        if !self.active {
            return false;
        }
        if self.cooldown_sec > 0.0 && now_sec - self.last_played_sec < self.cooldown_sec as f64 {
            return false;
        }
        true
    }

    pub(crate) fn compute_intensity(&self, ctx: &FeelPlayContext, cam_pos: Option<Vec3>) -> f32 {
        let mut gain = self.intensity_multiplier * ctx.intensity;
        if self.use_distance_attenuation
            && let (Some(pos), Some(cam)) = (ctx.world_position, cam_pos)
        {
            let att = 1.0 - (pos.distance(cam) / self.max_range_meters.max(0.1)).clamp(0.0, 1.0);
            gain *= att * att;
        }
        gain.max(0.0)
    }
}

/// Equivalente sin escena de `FeelPlayer`: una pila de feedbacks con intensidad propia.
#[derive(Debug, Clone, Default)]
pub struct FeelSequence {
    pub label: String,
    pub feedbacks: Vec<FeelFeedback>,
    pub intensity: f32,
    pub(crate) active_keys: Vec<u64>,
}

impl FeelSequence {
    pub fn new(label: &str, feedbacks: Vec<FeelFeedback>) -> Self {
        Self {
            label: label.into(),
            feedbacks,
            intensity: 1.0,
            active_keys: Vec::new(),
        }
    }
}

/// Nombres de presets incorporados (`FeelPlayer.TriggerPreset` más extras de prueba).
pub const PRESET_NAMES: &[&str] = &[
    "heavy_hit",
    "recoil",
    "explosion",
    "dash_blur",
    "landing",
    "heavy_shotgun",
    "concussion",
    "punch",
    "shockwave",
];
