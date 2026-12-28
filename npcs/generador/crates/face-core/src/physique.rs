//! Size and build of a player's body.
//!
//! Stature: mean at 19 in Spain (NCD Risk Factor Collaboration, *Lancet* 2020,
//! 396:1511-24) with the deviations of ANSUR II (Gordon et al. 2014,
//! NATICK/TR-15/007), whose girths by age also set the usual weight. Newer
//! players have the build of professional football: a body mass index of 23.3
//! for men and 21.8 for women (Petri et al. 2024, *Sports* 12(3):69). People who
//! are not players follow [`crate::growth`].

use std::ops::RangeInclusive;

use crate::growth;
use crate::profile::{Edition, Presentation, Profile};
use crate::random::{Randomizer, hash_seed};
use crate::variation::Trait;

/// One measure of a [`Physique`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Measure {
    /// Stature in centimeters, without hair and shoes. Only children have less
    /// than 140.
    Height,
    /// Lean to heavy.
    Weight,
    /// Slight to muscular.
    Muscle,
    /// Narrow to broad.
    Shoulders,
    /// Narrow to wide, for the same weight.
    Waist,
    /// Short to long, for the same height.
    Legs,
}

impl Measure {
    /// Every measure, in the order of the codes.
    pub const ALL: [Self; 6] = [
        Self::Height,
        Self::Weight,
        Self::Muscle,
        Self::Shoulders,
        Self::Waist,
        Self::Legs,
    ];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Height => "height",
            Self::Weight => "weight",
            Self::Muscle => "muscle",
            Self::Shoulders => "shoulders",
            Self::Waist => "waist",
            Self::Legs => "legs",
        }
    }

    /// Centimeters for the height; the others are levels with the average at 50.
    pub const fn range(self) -> RangeInclusive<u8> {
        match self {
            Self::Height => 100..=210,
            _ => 0..=100,
        }
    }
}

/// Size and build of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Physique([u8; Measure::ALL.len()]);

/// Usual weight and muscle of a football player, man and woman, in deviations
/// from the average of ANSUR II.
const LEAN: [(f64, f64); 2] = [(-1.48, 0.4), (-0.95, 0.3)];

impl Physique {
    /// The body that a player has by default; the same one always gets the same.
    pub fn of(profile: &Profile) -> Self {
        // Deviations from the average, as good as never more than 2.5.
        let deviation = |measure: Measure| {
            let text = format!("{}:body:{}", profile.seed(), measure.key());
            let mut random = Randomizer::new(hash_seed(&text));
            let sum: f64 = (0..12).map(|_| random.next_f64()).sum();
            (sum - 6.0).clamp(-2.5, 2.5)
        };
        let (mean, spread) = match profile.presentation() {
            Presentation::Masculine => (176.1, 6.9),
            Presentation::Feminine => (162.0, 6.4),
            Presentation::Neutral => (169.0, 7.5),
        };
        // Full cheeks go with a full body.
        let own = deviation(Measure::Weight);
        let weight = profile.variation().map_or(own, |variation| {
            let cheeks = (f64::from(variation.get(Trait::Fullness)) / 100.0 - 0.45) / 0.217;
            0.6 * cheeks + 0.8 * own
        });
        // Waists grow by about 0.9 deviations from the twenties to the fifties.
        let age = f64::from(profile.age());
        let mut weight = weight + ((age - 25.0) / 20.0).clamp(-0.2, 1.2) * 0.75 - 0.23;
        let mut muscle = deviation(Measure::Muscle);
        if profile.edition == Edition::Athletic {
            let (lean, strong) = match profile.presentation() {
                Presentation::Masculine => LEAN[0],
                Presentation::Feminine => LEAN[1],
                Presentation::Neutral => {
                    ((LEAN[0].0 + LEAN[1].0) / 2.0, (LEAN[0].1 + LEAN[1].1) / 2.0)
                }
            };
            weight = lean + 0.35 * weight;
            muscle = strong + 0.6 * muscle;
        }
        let level = |deviations: f64| 50.0 + 20.0 * deviations;
        if profile.edition == Edition::Citizen {
            return Self::of_citizen(profile, deviation);
        }
        Measure::ALL
            .into_iter()
            .fold(Self([50; 6]), |body, measure| {
                let value = match measure {
                    Measure::Height => mean + spread * deviation(measure),
                    Measure::Weight => level(weight),
                    Measure::Muscle => level(muscle),
                    _ => level(deviation(measure)),
                };
                body.with(measure, value.round().clamp(0.0, 255.0) as u8)
            })
    }

    /// The body of someone who is not a player.
    fn of_citizen(profile: &Profile, deviation: impl Fn(Measure) -> f64) -> Self {
        let (age, presentation) = (profile.age(), profile.presentation());
        let (mean, spread) = growth::stature(age, presentation);
        let height = mean + spread * deviation(Measure::Height);
        // Full cheeks go with a full body.
        let own = deviation(Measure::Weight);
        let cheeks = profile.variation().map_or(own, |variation| {
            (f64::from(variation.get(Trait::Fullness)) / 100.0 - 0.45) / 0.217
        });
        let mass = growth::body_mass(age, presentation, 0.6 * cheeks + 0.8 * own);
        // Fewer muscles in children and in old people.
        let grown = growth::maturity(age, presentation);
        let weaker = 0.7 * ((f64::from(age) - 45.0) / 35.0).clamp(0.0, 1.0);
        let muscle = 0.7 * deviation(Measure::Muscle) * grown - weaker;
        let level = |deviations: f64| 50.0 + 20.0 * deviations;
        let body = [
            (Measure::Height, height),
            (Measure::Weight, growth::weight(mass, age, presentation)),
            (Measure::Muscle, level(muscle)),
            (Measure::Shoulders, level(deviation(Measure::Shoulders))),
            (Measure::Waist, level(deviation(Measure::Waist))),
            (Measure::Legs, level(deviation(Measure::Legs))),
        ];
        body.into_iter()
            .fold(Self([50; 6]), |body, (measure, value)| {
                body.with(measure, value.round().clamp(0.0, 255.0) as u8)
            })
    }

    pub fn get(&self, measure: Measure) -> u8 {
        self.0[measure as usize]
    }

    /// Set a measure, clamped to its range.
    #[must_use]
    pub fn with(mut self, measure: Measure, value: u8) -> Self {
        let range = measure.range();
        self.0[measure as usize] = value.clamp(*range.start(), *range.end());
        self
    }

    /// Distance to the average in -1..1; not for the height.
    pub fn offset(&self, measure: Measure) -> f64 {
        f64::from(self.get(measure)) / 50.0 - 1.0
    }

    pub(crate) fn encode(&self) -> String {
        self.0.iter().map(|value| format!("{value:02x}")).collect()
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        if text.len() != 2 * Measure::ALL.len() || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let mut body = Self([0; 6]);
        for measure in Measure::ALL {
            let value = u8::from_str_radix(&text[measure as usize * 2..][..2], 16).ok()?;
            if !measure.range().contains(&value) {
                return None;
            }
            body.0[measure as usize] = value;
        }
        Some(body)
    }
}
