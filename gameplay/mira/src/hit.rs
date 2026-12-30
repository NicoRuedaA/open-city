//! Destello de acierto (cuatro trazos CS) y el sonido de tick sintetizado.

/// Intervalo mínimo entre ticks de acierto (s), para que una ráfaga no ensordezca.
pub const HIT_SOUND_RATE_LIMIT_S: f32 = 0.028;
/// Frecuencia de muestreo del tick (Hz).
pub const TICK_SAMPLE_RATE: f32 = 44_100.0;

/// Qué confirmó el golpe: cuerpo, cabeza o un golpe fuerte (derribo).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HitKind {
    #[default]
    Normal,
    Headshot,
    Heavy,
}

impl HitKind {
    pub fn duration_s(self) -> f32 {
        match self {
            Self::Normal => 0.20,
            Self::Headshot => 0.24,
            Self::Heavy => 0.26,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Normal => 0,
            Self::Headshot => 1,
            Self::Heavy => 2,
        }
    }

    /// Duración del tick de audio (s).
    pub fn tick_duration_s(self) -> f32 {
        match self {
            Self::Normal => 0.055,
            Self::Headshot => 0.070,
            Self::Heavy => 0.080,
        }
    }
}

/// Cuenta atrás del destello de acierto. La fuerza (0..1) es la que consume el shader:
/// con ella se dibuja el golpe hacia fuera y se desvanece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitMarker {
    timer_s: f32,
    duration_s: f32,
    kind: HitKind,
}

impl Default for HitMarker {
    fn default() -> Self {
        Self { timer_s: 0.0, duration_s: HitKind::Normal.duration_s(), kind: HitKind::Normal }
    }
}

impl HitMarker {
    pub fn trigger(&mut self, kind: HitKind) {
        self.kind = kind;
        self.duration_s = kind.duration_s();
        self.timer_s = self.duration_s;
    }

    pub fn step(&mut self, dt: f32) {
        self.timer_s = (self.timer_s - dt.max(0.0)).max(0.0);
    }

    /// 1 justo al acertar, 0 cuando ya se apagó.
    pub fn strength(&self) -> f32 {
        if self.timer_s <= 0.0 || self.duration_s <= 0.0 {
            0.0
        } else {
            (self.timer_s / self.duration_s).clamp(0.0, 1.0)
        }
    }

    pub fn active_kind(&self) -> HitKind {
        self.kind
    }

    pub fn timer_s(&self) -> f32 {
        self.timer_s
    }

    pub fn clear(&mut self) {
        self.timer_s = 0.0;
    }
}

/// Muestras del tick de acierto (mono, 44,1 kHz): un clic metálico corto con dos
/// parciales y caída exponencial. Más agudo en cabeza, más grave y seco en golpe fuerte.
pub fn tick_samples(kind: HitKind) -> Vec<f32> {
    let (base_hz, partial_hz, decay, partial_mix) = match kind {
        HitKind::Normal => (1750.0, 2610.0, 95.0, 0.30),
        HitKind::Headshot => (2350.0, 3520.0, 82.0, 0.38),
        HitKind::Heavy => (1180.0, 1770.0, 70.0, 0.42),
    };
    let n = (TICK_SAMPLE_RATE * kind.tick_duration_s()) as usize;
    let tau = std::f32::consts::TAU;
    (0..n)
        .map(|i| {
            let t = i as f32 / TICK_SAMPLE_RATE;
            let attack = (t * 1500.0).min(1.0);
            let env = attack * (-t * decay).exp();
            let partial_env = (-t * decay * 1.6).exp();
            let tone = (t * tau * base_hz).sin() * (1.0 - partial_mix)
                + (t * tau * partial_hz).sin() * partial_mix * partial_env;
            (tone * env * 0.55).clamp(-1.0, 1.0)
        })
        .collect()
}
