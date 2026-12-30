//! Curvas normalizadas de game feel (port de `FeelCurvePresets.cs`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeelCurveKind {
    CustomCurve = 0,
    SpringDamped = 1,
    FovKick = 2,
    RadialKick = 3,
    UpwardsKick = 4,
    RadialBlur = 5,
    OvershootSnap = 6,
    PunchDecay = 7,
    AnticipationDip = 8,
    DoublePulse = 9,
    HitStopFreeze = 10,
    RecoilKick = 11,
    EaseOutExpo = 12,
    SineBell = 13,
    ConcussionMuffle = 14,
}

/// Sustituto de `Curve` de Godot: muestras horneadas equiespaciadas en [0, 1].
#[derive(Debug, Clone, PartialEq)]
pub struct BakedCurve {
    pub samples: Vec<f32>,
}

impl BakedCurve {
    pub fn from_fn(count: usize, mut f: impl FnMut(f32) -> f32) -> Self {
        let n = count.max(5);
        let samples = (0..n).map(|i| f(i as f32 / (n - 1) as f32)).collect();
        Self { samples }
    }

    pub fn preset(kind: FeelCurveKind, spring_freq_hz: f32, spring_damping: f32) -> Self {
        Self::from_fn(33, |t| {
            eval_curve(kind, t, None, spring_freq_hz, spring_damping)
        })
    }

    /// Muestreo lineal (equivalente a `SampleBaked`).
    pub fn sample(&self, t: f32) -> f32 {
        let len = self.samples.len();
        if len == 0 {
            return 0.0;
        }
        if len == 1 {
            return self.samples[0];
        }
        let x = t.clamp(0.0, 1.0) * (len - 1) as f32;
        let i = (x.floor() as usize).min(len - 2);
        let f = x - i as f32;
        self.samples[i] + (self.samples[i + 1] - self.samples[i]) * f
    }
}

pub fn eval_curve(
    kind: FeelCurveKind,
    t: f32,
    custom: Option<&BakedCurve>,
    spring_freq_hz: f32,
    spring_damping: f32,
) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match kind {
        FeelCurveKind::CustomCurve => custom.map_or_else(|| punch_decay(t), |c| c.sample(t)),
        FeelCurveKind::SpringDamped => spring_normalized(t, spring_freq_hz, spring_damping),
        FeelCurveKind::FovKick => {
            if t < 0.14 {
                (t / 0.14 * (std::f32::consts::PI * 0.5)).sin()
            } else {
                let u = (t - 0.14) / 0.86;
                (-5.2 * u).exp() * (u * std::f32::consts::PI * 1.35).cos()
            }
        }
        FeelCurveKind::RadialKick => {
            if t < 0.08 {
                (t / 0.08).powf(0.6)
            } else {
                let u = (t - 0.08) / 0.92;
                (-6.5 * u).exp() * (1.0 - 0.18 * (u * std::f32::consts::TAU).sin())
            }
        }
        FeelCurveKind::UpwardsKick => {
            if t < 0.18 {
                1.0 - (1.0 - t / 0.18).powi(3)
            } else {
                let u = (t - 0.18) / 0.82;
                (1.0 - u).powf(1.65) * (1.0 - 0.12 * u)
            }
        }
        FeelCurveKind::RadialBlur => {
            if t < 0.06 {
                t / 0.06
            } else {
                let inv = 1.0 - (t - 0.06) / 0.94;
                inv * inv
            }
        }
        FeelCurveKind::OvershootSnap => {
            const C1: f32 = 1.70158;
            const C3: f32 = C1 + 1.0;
            let p = t - 1.0;
            1.0 + C3 * p * p * p + C1 * p * p
        }
        FeelCurveKind::PunchDecay => punch_decay(t),
        FeelCurveKind::AnticipationDip => {
            if t < 0.25 {
                -0.25 * (t / 0.25 * std::f32::consts::PI).sin()
            } else {
                let u = (t - 0.25) / 0.75;
                (u * std::f32::consts::PI).sin() * (-2.2 * u).exp()
            }
        }
        FeelCurveKind::DoublePulse => {
            let p1 = (-((t - 0.18) / 0.09).powi(2)).exp();
            let p2 = 0.68 * (-((t - 0.48) / 0.12).powi(2)).exp();
            (p1 + p2).clamp(0.0, 1.0)
        }
        FeelCurveKind::HitStopFreeze => {
            if t < 0.65 {
                1.0
            } else {
                let u = (t - 0.65) / 0.35;
                1.0 - u * u
            }
        }
        FeelCurveKind::RecoilKick => {
            if t < 0.05 {
                t / 0.05
            } else {
                let u = (t - 0.05) / 0.95;
                (-7.0 * u).exp() * (u * std::f32::consts::PI * 1.1).cos()
            }
        }
        FeelCurveKind::EaseOutExpo => {
            if t >= 1.0 {
                0.0
            } else {
                1.0 - 2.0_f32.powf(-10.0 * (1.0 - t))
            }
        }
        FeelCurveKind::SineBell => (t * std::f32::consts::PI).sin(),
        FeelCurveKind::ConcussionMuffle => {
            if t < 0.04 {
                t / 0.04
            } else {
                (1.0 - (t - 0.04) / 0.96).powf(2.2)
            }
        }
    }
}

fn punch_decay(t: f32) -> f32 {
    (-6.0 * t).exp() * (1.0 - t)
}

fn spring_normalized(t: f32, frequency_hz: f32, damping_ratio: f32) -> f32 {
    let zeta = damping_ratio.clamp(0.08, 1.5);
    let omega = std::f32::consts::TAU * frequency_hz.max(0.5);
    let decay = (-zeta * omega * t).exp();
    if zeta < 0.99 {
        let wd = omega * (1.0 - zeta * zeta).sqrt();
        (decay * (wd * t).sin() * 1.35).clamp(-1.0, 1.25)
    } else {
        decay * omega * t * std::f32::consts::E
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_curves_are_finite_and_bounded() {
        use FeelCurveKind::*;
        for kind in [
            CustomCurve,
            SpringDamped,
            FovKick,
            RadialKick,
            UpwardsKick,
            RadialBlur,
            OvershootSnap,
            PunchDecay,
            AnticipationDip,
            DoublePulse,
            HitStopFreeze,
            RecoilKick,
            EaseOutExpo,
            SineBell,
            ConcussionMuffle,
        ] {
            for i in 0..=100 {
                let v = eval_curve(kind, i as f32 / 100.0, None, 5.5, 0.45);
                assert!(v.is_finite() && v.abs() <= 1.3, "{kind:?} en {i}: {v}");
            }
        }
        assert_eq!(
            eval_curve(FeelCurveKind::FovKick, 0.14, None, 5.5, 0.45),
            1.0
        );
        assert_eq!(
            eval_curve(FeelCurveKind::EaseOutExpo, 1.0, None, 5.5, 0.45),
            0.0
        );
    }
}
