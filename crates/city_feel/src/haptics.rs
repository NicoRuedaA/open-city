//! Patrones de vibración de mando (port de `FeelHaptics.cs`: tabla de cues, patrones por familia
//! de mando, ritmo mínimo y atenuación por distancia). `weak` = motor agudo, `strong` = motor grave.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HapticPrimitive {
    Click,
    Thud,
    Spin,
    QuickRise,
    SlowRise,
    QuickFall,
    Tick,
    LowTick,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HapticStep {
    pub delay_sec: f32,
    pub duration_sec: f32,
    pub weak: f32,
    pub strong: f32,
    pub primitive: HapticPrimitive,
    pub scale: f32,
}

impl HapticStep {
    pub const fn st(
        delay: f32,
        dur: f32,
        weak: f32,
        strong: f32,
        primitive: HapticPrimitive,
        scale: f32,
    ) -> Self {
        Self {
            delay_sec: delay,
            duration_sec: dur,
            weak,
            strong,
            primitive,
            scale,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadFamily {
    Generic,
    PlayStation,
    Switch,
}

impl PadFamily {
    pub fn from_name(name: &str) -> Self {
        let n = name.to_ascii_lowercase();
        if n.contains("dualsense")
            || n.contains("ps5")
            || n.contains("wireless controller")
            || n.contains("dualshock")
        {
            Self::PlayStation
        } else if n.contains("switch")
            || n.contains("joy-con")
            || n.contains("joycon")
            || n.contains("pro controller")
        {
            Self::Switch
        } else {
            Self::Generic
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HapticCue {
    UiHover,
    UiTick,
    UiConfirm,
    UiBack,
    UiError,
    BladeSnap,
    HotbarSnap,
    HotbarSelect,
    TouchJump,
    TouchVerb,
    TouchSecondary,
    ShotLight,
    ShotHeavy,
    Impact,
    Explosion,
    Land,
    HarvestTick,
    HarvestPerfect,
    HarvestMiss,
    PunchHit,
    OrbCollect,
    LumenLevelUp,
}

impl HapticCue {
    pub const COUNT: usize = 22;

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HapticCueSpec {
    pub weak: f32,
    pub strong: f32,
    pub pad_sec: f32,
    pub min_interval_sec: f32,
    pub trigger_resistance: f32,
    pub pad_steps: &'static [HapticStep],
}

pub fn haptic_spec(cue: HapticCue) -> &'static HapticCueSpec {
    &TABLE[cue.index()]
}

/// Construye la secuencia de pasos adaptada a la familia de mando, con intensidad y atenuación aplicadas.
pub fn build_pad_pattern(spec: &HapticCueSpec, k: f32, family: PadFamily) -> Vec<HapticStep> {
    use HapticPrimitive::*;
    let source: Vec<HapticStep> = if spec.pad_steps.is_empty() {
        vec![HapticStep::st(
            0.0,
            spec.pad_sec,
            spec.weak,
            spec.strong,
            Click,
            1.0,
        )]
    } else {
        spec.pad_steps.to_vec()
    };
    let mut list = Vec::with_capacity(source.len());
    for st in source {
        let mut weak = (st.weak * k * st.scale).clamp(0.0, 1.0);
        let mut strong = (st.strong * k * st.scale).clamp(0.0, 1.0);
        let delay = st.delay_sec.max(0.0);
        let mut dur = st.duration_sec.max(0.012);
        match family {
            PadFamily::PlayStation => {
                if matches!(st.primitive, Tick | Click | Spin) {
                    weak = (weak * 1.18 + 0.04).clamp(0.0, 1.0);
                    strong *= 0.75;
                } else if st.primitive == Thud {
                    strong *= 0.96;
                    weak = (weak + 0.06).clamp(0.0, 1.0);
                }
                dur *= 0.86;
            }
            PadFamily::Switch => {
                if st.primitive == Thud && dur > 0.05 {
                    list.push(HapticStep::st(
                        delay,
                        dur * 0.42,
                        (weak * 1.05).clamp(0.0, 1.0),
                        (strong * 0.92).clamp(0.0, 1.0),
                        st.primitive,
                        1.0,
                    ));
                    list.push(HapticStep::st(
                        delay + dur * 0.50,
                        dur * 0.42,
                        (weak * 0.65).clamp(0.0, 1.0),
                        (strong * 0.70).clamp(0.0, 1.0),
                        st.primitive,
                        1.0,
                    ));
                    continue;
                }
                if matches!(st.primitive, Tick | Click | Spin) {
                    weak = (weak * 1.10).clamp(0.0, 1.0);
                    strong *= 0.55;
                }
                dur *= 0.78;
            }
            PadFamily::Generic => {
                if matches!(st.primitive, Tick | Click | Spin) {
                    strong *= 0.35;
                }
            }
        }
        list.push(HapticStep {
            delay_sec: delay,
            duration_sec: dur,
            weak,
            strong,
            primitive: st.primitive,
            scale: 1.0,
        });
    }
    list
}

pub fn distance_falloff(world_pos: Option<glam::Vec3>, cam_pos: Option<glam::Vec3>) -> f32 {
    let (Some(p), Some(c)) = (world_pos, cam_pos) else {
        return 1.0;
    };
    let d = p.distance(c);
    let t = ((d - 4.0) / (40.0 - 4.0)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

use HapticPrimitive::{Click, LowTick, QuickFall as Fall, QuickRise as Rise, Spin, Thud, Tick};

static TABLE: [HapticCueSpec; 22] = [
    HapticCueSpec {
        weak: 0.10,
        strong: 0.00,
        pad_sec: 0.032,
        min_interval_sec: 0.040,
        trigger_resistance: 0.0,
        pad_steps: &[HapticStep::st(0.0, 0.032, 0.10, 0.0, Tick, 1.0)],
    },
    HapticCueSpec {
        weak: 0.18,
        strong: 0.00,
        pad_sec: 0.030,
        min_interval_sec: 0.035,
        trigger_resistance: 0.0,
        pad_steps: &[HapticStep::st(0.0, 0.030, 0.18, 0.0, Tick, 1.0)],
    },
    HapticCueSpec {
        weak: 0.30,
        strong: 0.20,
        pad_sec: 0.070,
        min_interval_sec: 0.060,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.034, 0.30, 0.12, Click, 1.0),
            HapticStep::st(0.036, 0.045, 0.16, 0.20, LowTick, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.20,
        strong: 0.08,
        pad_sec: 0.050,
        min_interval_sec: 0.060,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.028, 0.20, 0.04, Tick, 1.0),
            HapticStep::st(0.026, 0.036, 0.10, 0.08, LowTick, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.25,
        strong: 0.45,
        pad_sec: 0.140,
        min_interval_sec: 0.200,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.05, 0.25, 0.35, LowTick, 1.0),
            HapticStep::st(0.06, 0.07, 0.25, 0.45, LowTick, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.22,
        strong: 0.12,
        pad_sec: 0.060,
        min_interval_sec: 0.080,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.026, 0.22, 0.08, Click, 1.0),
            HapticStep::st(0.030, 0.034, 0.12, 0.12, Tick, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.15,
        strong: 0.00,
        pad_sec: 0.030,
        min_interval_sec: 0.030,
        trigger_resistance: 0.0,
        pad_steps: &[HapticStep::st(0.0, 0.028, 0.15, 0.0, Tick, 1.0)],
    },
    HapticCueSpec {
        weak: 0.22,
        strong: 0.05,
        pad_sec: 0.040,
        min_interval_sec: 0.050,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.026, 0.22, 0.02, Tick, 1.0),
            HapticStep::st(0.022, 0.028, 0.14, 0.05, Click, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.20,
        strong: 0.25,
        pad_sec: 0.060,
        min_interval_sec: 0.080,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.035, 0.20, 0.10, Rise, 1.0),
            HapticStep::st(0.04, 0.055, 0.12, 0.25, Thud, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.25,
        strong: 0.15,
        pad_sec: 0.050,
        min_interval_sec: 0.060,
        trigger_resistance: 0.0,
        pad_steps: &[HapticStep::st(0.0, 0.034, 0.22, 0.08, Click, 1.0)],
    },
    HapticCueSpec {
        weak: 0.15,
        strong: 0.05,
        pad_sec: 0.040,
        min_interval_sec: 0.050,
        trigger_resistance: 0.0,
        pad_steps: &[HapticStep::st(0.0, 0.030, 0.15, 0.03, Tick, 1.0)],
    },
    HapticCueSpec {
        weak: 0.35,
        strong: 0.10,
        pad_sec: 0.050,
        min_interval_sec: 0.040,
        trigger_resistance: 0.25,
        pad_steps: &[
            HapticStep::st(0.0, 0.028, 0.35, 0.06, Click, 1.0),
            HapticStep::st(0.030, 0.038, 0.18, 0.10, Fall, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.45,
        strong: 0.70,
        pad_sec: 0.120,
        min_interval_sec: 0.090,
        trigger_resistance: 0.60,
        pad_steps: &[
            HapticStep::st(0.0, 0.045, 0.35, 0.70, Thud, 1.0),
            HapticStep::st(0.018, 0.026, 0.45, 0.30, Click, 1.0),
            HapticStep::st(0.050, 0.055, 0.20, 0.45, LowTick, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.30,
        strong: 0.55,
        pad_sec: 0.100,
        min_interval_sec: 0.070,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.040, 0.25, 0.55, Thud, 1.0),
            HapticStep::st(0.034, 0.036, 0.30, 0.18, Tick, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.50,
        strong: 1.00,
        pad_sec: 0.350,
        min_interval_sec: 0.150,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.10, 0.40, 1.0, Thud, 1.0),
            HapticStep::st(0.09, 0.09, 0.30, 0.65, LowTick, 1.0),
            HapticStep::st(0.15, 0.12, 0.18, 0.42, LowTick, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.15,
        strong: 0.40,
        pad_sec: 0.080,
        min_interval_sec: 0.150,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.046, 0.15, 0.40, Thud, 1.0),
            HapticStep::st(0.040, 0.040, 0.08, 0.18, Fall, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.22,
        strong: 0.05,
        pad_sec: 0.040,
        min_interval_sec: 0.045,
        trigger_resistance: 0.0,
        pad_steps: &[HapticStep::st(0.0, 0.028, 0.20, 0.03, Tick, 1.0)],
    },
    HapticCueSpec {
        weak: 0.38,
        strong: 0.35,
        pad_sec: 0.090,
        min_interval_sec: 0.070,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.034, 0.32, 0.24, Click, 1.0),
            HapticStep::st(0.036, 0.044, 0.26, 0.28, Rise, 1.0),
            HapticStep::st(0.052, 0.040, 0.16, 0.08, Tick, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.18,
        strong: 0.28,
        pad_sec: 0.070,
        min_interval_sec: 0.070,
        trigger_resistance: 0.0,
        pad_steps: &[HapticStep::st(0.0, 0.05, 0.12, 0.28, LowTick, 1.0)],
    },
    HapticCueSpec {
        weak: 0.40,
        strong: 0.55,
        pad_sec: 0.095,
        min_interval_sec: 0.060,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.040, 0.28, 0.55, Thud, 1.0),
            HapticStep::st(0.024, 0.030, 0.32, 0.16, Click, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.20,
        strong: 0.15,
        pad_sec: 0.055,
        min_interval_sec: 0.050,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.036, 0.20, 0.08, Spin, 1.0),
            HapticStep::st(0.032, 0.026, 0.16, 0.06, Tick, 1.0),
        ],
    },
    HapticCueSpec {
        weak: 0.42,
        strong: 0.48,
        pad_sec: 0.120,
        min_interval_sec: 0.240,
        trigger_resistance: 0.0,
        pad_steps: &[
            HapticStep::st(0.0, 0.046, 0.28, 0.30, Rise, 1.0),
            HapticStep::st(0.050, 0.062, 0.26, 0.36, Spin, 1.0),
            HapticStep::st(0.080, 0.045, 0.20, 0.16, Click, 1.0),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_families_change_envelope() {
        let spec = haptic_spec(HapticCue::ShotHeavy);
        let generic = build_pad_pattern(spec, 1.0, PadFamily::Generic);
        let ps = build_pad_pattern(spec, 1.0, PadFamily::PlayStation);
        let sw = build_pad_pattern(haptic_spec(HapticCue::Explosion), 1.0, PadFamily::Switch);
        assert_eq!(generic.len(), spec.pad_steps.len());
        assert!(ps[0].weak > generic[0].weak, "DualSense realza el agudo");
        assert!(sw.len() > 3, "Switch parte los thud largos en dos");
        assert!(
            (distance_falloff(Some(glam::Vec3::ZERO), Some(glam::Vec3::new(2.0, 0.0, 0.0))) - 1.0)
                .abs()
                < 1e-5
        );
        assert_eq!(
            distance_falloff(
                Some(glam::Vec3::ZERO),
                Some(glam::Vec3::new(50.0, 0.0, 0.0))
            ),
            0.0
        );
    }
}
