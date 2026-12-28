//! What a face expresses and where it looks.

use crate::Profile;
use crate::math::smoothstep;
use crate::moves::Muscles;
use crate::random::{Randomizer, hash_seed};

/// Facial expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Expression {
    Neutral,
    Alert,
    Soft,
    Focused,
    Smile,
    Angry,
    Sad,
    Tired,
    /// A broad smile with an open mouth, as after a goal.
    Joyful,
    /// In the middle of a word.
    Talking,
    /// Any other face, muscle by muscle.
    Own(Muscles),
}

impl Expression {
    /// Those with a name.
    pub const ALL: [Self; 10] = [
        Self::Neutral,
        Self::Alert,
        Self::Soft,
        Self::Focused,
        Self::Smile,
        Self::Angry,
        Self::Sad,
        Self::Tired,
        Self::Joyful,
        Self::Talking,
    ];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Alert => "alert",
            Self::Soft => "soft",
            Self::Focused => "focused",
            Self::Smile => "smile",
            Self::Angry => "angry",
            Self::Sad => "sad",
            Self::Tired => "tired",
            Self::Joyful => "joyful",
            Self::Talking => "talking",
            Self::Own(_) => "own",
        }
    }

    /// The expression a player shows by default, chosen by the seed.
    pub fn of(profile: &Profile) -> Self {
        if profile.variation().is_none() {
            return Self::ALL[profile.seed() as usize % 4];
        }
        let mut random = Randomizer::new(hash_seed(&format!("{}:expression", profile.seed())));
        // Children look at the world in a better mood.
        let chances = match profile.childhood() > 0.3 {
            true => [0.34, 0.08, 0.27, 0.05, 0.23, 0.01, 0.01, 0.01],
            false => [0.3, 0.07, 0.2, 0.13, 0.17, 0.05, 0.03, 0.05],
        };
        let choices: Vec<_> = (0..).zip(chances).collect();
        Self::ALL[random.weighted(&choices) as usize]
    }

    /// The muscles that make the expression, and how far each one goes; see
    /// [`crate::moves`].
    const fn made_of(self) -> &'static [(&'static str, f64)] {
        match self {
            Self::Neutral => &[],
            Self::Alert => &[
                ("inner_brow_raiser", 0.6),
                ("outer_brow_raiser", 0.7),
                ("upper_lid_raiser", 0.5),
                ("jaw_drop", 0.12),
            ],
            Self::Soft => &[
                ("lip_corner_puller", 0.3),
                ("cheek_raiser", 0.4),
                ("dimpler", 0.2),
            ],
            Self::Focused => &[
                ("brow_lowerer", 0.5),
                ("lid_tightener", 0.45),
                ("lip_pressor", 0.3),
            ],
            Self::Smile => &[
                ("lip_corner_puller", 0.85),
                ("cheek_raiser", 0.9),
                ("lid_tightener", 0.15),
                ("upper_lip_raiser", 0.2),
                ("lower_lip_depressor", 0.1),
                ("jaw_drop", 0.05),
            ],
            Self::Angry => &[
                ("brow_lowerer", 0.95),
                ("lid_tightener", 0.6),
                ("nose_wrinkler", 0.25),
                ("lip_tightener", 0.35),
                ("lip_pressor", 0.4),
            ],
            Self::Sad => &[
                ("inner_brow_raiser", 0.75),
                ("brow_lowerer", 0.3),
                ("lip_corner_depressor", 0.5),
                ("chin_raiser", 0.3),
                ("eyes_closed", 0.1),
            ],
            Self::Tired => &[
                ("eyes_closed", 0.26),
                ("lip_corner_depressor", 0.18),
                ("jaw_drop", 0.02),
            ],
            Self::Joyful => &[
                ("lip_corner_puller", 0.8),
                ("cheek_raiser", 1.0),
                ("lid_tightener", 0.2),
                ("upper_lip_raiser", 0.35),
                ("lower_lip_depressor", 0.3),
                ("outer_brow_raiser", 0.2),
                ("jaw_drop", 0.42),
            ],
            Self::Talking => &[
                ("jaw_drop", 0.2),
                ("lip_funneler", 0.12),
                ("lower_lip_depressor", 0.25),
                ("lip_corner_puller", 0.12),
                ("outer_brow_raiser", 0.25),
                ("inner_brow_raiser", 0.15),
            ],
            Self::Own(_) => &[],
        }
    }

    /// The muscles of the expression, and how far each one goes.
    pub fn muscles(self) -> Muscles {
        if let Self::Own(muscles) = self {
            return muscles;
        }
        let parts = self.made_of().iter();
        parts.fold(Muscles::default(), |all, &(name, amount)| {
            all.with(name, amount).expect("a muscle that exists")
        })
    }

    /// Movements of the head model and their strength in classic faces: those of
    /// the original project, and of the later expressions.
    pub(crate) fn presets(self) -> &'static [(&'static str, f64)] {
        match self {
            Self::Neutral => &[],
            Self::Alert => &[("surprise", 0.35)],
            Self::Soft => &[("happy", 0.24)],
            Self::Focused => &[("squint", 0.42)],
            Self::Smile => &[("smile", 0.5), ("happy", 0.22), ("squint", 0.12)],
            Self::Angry => &[("snarl", 0.3), ("squint", 0.5), ("surprise", -0.25)],
            Self::Sad => &[("cornersDown", 1.15), ("squint", 0.08)],
            Self::Tired => &[("surprise", -0.45), ("cornersDown", 0.12)],
            Self::Joyful => &[("smile", 0.8), ("happy", 0.35), ("squint", 0.2)],
            Self::Talking => &[("surprise", 0.3)],
            // Classic faces have no muscles of their own.
            Self::Own(_) => &[],
        }
    }

    /// How deep the skin of forehead, brows, eyes and cheeks folds at an age:
    /// the muscles press it together, and with time some of it stays.
    pub fn wrinkles(self, age: f64) -> [f64; 4] {
        let pressed = match self {
            Self::Neutral => [0.0, 0.0, 0.0, 0.0],
            Self::Alert => [1.0, 0.0, 0.0, 0.0],
            Self::Soft => [0.0, 0.0, 0.3, 0.35],
            Self::Focused => [0.05, 0.75, 0.5, 0.05],
            Self::Smile => [0.0, 0.0, 1.0, 0.9],
            Self::Angry => [0.0, 1.1, 0.5, 0.4],
            Self::Sad => [0.7, 0.45, 0.1, 0.4],
            Self::Tired => [0.25, 0.0, 0.1, 0.2],
            Self::Joyful => [0.1, 0.0, 1.1, 1.0],
            Self::Talking => [0.3, 0.0, 0.1, 0.15],
            Self::Own(muscles) => {
                let raised = [
                    muscles.get("inner_brow_raiser"),
                    muscles.get("outer_brow_raiser"),
                ];
                [
                    raised[0].max(raised[1]) * 1.4,
                    muscles.get("brow_lowerer") * 1.15,
                    muscles
                        .get("cheek_raiser")
                        .max(muscles.get("lid_tightener"))
                        * 1.1,
                    muscles.get("lip_corner_puller") * 1.1,
                ]
                .map(|fold| fold.clamp(0.0, 1.1))
            }
        };
        let old = ((age - 24.0) / 44.0).clamp(0.0, 1.3);
        let late = ((age - 60.0) / 20.0).clamp(0.0, 1.25);
        let stays = [0.62, 0.5, 0.7, 0.6].map(|most| most * old * (1.0 + 0.9 * late));
        let depth = 0.38 + 0.62 * old.sqrt();
        [0, 1, 2, 3].map(|k| (stays[k] + depth * pressed[k]).min(1.25 + 0.9 * late))
    }

    /// Whether the lips part.
    pub fn opens_mouth(self) -> bool {
        self.opening() > 0.5
    }

    /// How far the lips are apart, from 0 to 1, where the teeth can be seen.
    pub fn opening(self) -> f64 {
        match self {
            Self::Alert | Self::Smile | Self::Joyful | Self::Talking => 1.0,
            Self::Own(muscles) => {
                let parts = ["jaw_drop", "lower_lip_depressor", "upper_lip_raiser"];
                let apart: f64 = parts.iter().map(|name| muscles.get(name)).sum();
                (apart / 0.1).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }

    /// How much of a broad smile it is, and how much of one with closed teeth,
    /// which hides the lower ones.
    pub(crate) fn smiling(self) -> [f64; 2] {
        match self {
            Self::Smile => [1.0, 1.0],
            Self::Joyful => [1.0, 0.0],
            Self::Own(muscles) => {
                let broad = smoothstep(0.35, 0.8, muscles.get("lip_corner_puller"));
                let teeth = 1.0 - smoothstep(0.08, 0.3, muscles.get("jaw_drop"));
                [broad, broad * teeth]
            }
            _ => [0.0, 0.0],
        }
    }
}

/// Where the eyes look, seen by the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Gaze {
    #[default]
    Ahead,
    Left,
    Right,
    Up,
    Down,
    /// At something: degrees to the left of the player (positive x) and up.
    Toward([i8; 2]),
}

impl Gaze {
    /// The ones to choose from, by their names.
    pub const ALL: [Self; 5] = [Self::Ahead, Self::Left, Self::Right, Self::Up, Self::Down];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Ahead => "ahead",
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "up",
            Self::Down => "down",
            Self::Toward(_) => "toward",
        }
    }

    /// Where a player looks by default, chosen by the seed.
    pub fn of(profile: &Profile) -> Self {
        if profile.variation().is_none() {
            return Self::Ahead;
        }
        let mut random = Randomizer::new(hash_seed(&format!("{}:gaze", profile.seed())));
        let choices = [(0, 0.86), (1, 0.07), (2, 0.07)];
        Self::ALL[random.weighted(&choices) as usize]
    }

    /// Turn of the eyeballs to the side (positive x) and up, in degrees.
    pub(crate) fn angles(self) -> [f64; 2] {
        match self {
            Self::Ahead => [0.0, 0.0],
            Self::Left => [19.0, 0.0],
            Self::Right => [-19.0, 0.0],
            Self::Up => [0.0, 7.0],
            Self::Down => [0.0, -8.0],
            // Nobody looks farther out of the corners of the eyes without
            // turning the head.
            Self::Toward([side, up]) => [
                f64::from(side).clamp(-24.0, 24.0),
                f64::from(up).clamp(-12.0, 9.0),
            ],
        }
    }
}
