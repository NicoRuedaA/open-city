//! Continuous traits that classic (`SF1`, `SF2`) faces do not have.

use crate::feature::Feature;
use crate::profile::{Presentation, Profile};
use crate::random::{Randomizer, hash_seed};

macro_rules! traits {
    ($($(#[$doc:meta])* $name:ident $key:literal $neutral:literal)+) => {
        /// A trait with a level from 0 to [`Trait::MAX`].
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Trait { $($(#[$doc])* $name),+ }

        impl Trait {
            /// Every trait, in the order of the codes.
            pub const ALL: &'static [Trait] = &[$(Trait::$name),+];

            /// Stable textual key.
            pub const fn key(self) -> &'static str {
                match self { $(Trait::$name => $key),+ }
            }

            /// Level that looks like a classic face.
            pub const fn neutral(self) -> u8 {
                match self { $(Trait::$name => $neutral),+ }
            }
        }
    };
}

// The order is a frozen format: saved codes depend on it.
traits! {
    /// Lighter or darker than the skin tone, up to halfway to the next one.
    SkinShade "skinShade" 50
    /// Rosy to golden skin.
    SkinUndertone "skinUndertone" 50
    /// Dark to light irises.
    EyeShade "eyeShade" 50
    /// Greyish to amber irises.
    EyeWarmth "eyeWarmth" 50
    /// Darker or lighter than the hair color, up to halfway to the next one.
    HairShade "hairShade" 50
    /// Ashy to coppery hair.
    HairWarmth "hairWarmth" 50
    Pores "pores" 0
    Blemishes "blemishes" 0
    Moles "moles" 0
    /// Uneven redness and fine veins.
    Redness "redness" 0
    DarkCircles "darkCircles" 0
    /// Matte to shiny skin.
    Shine "shine" 50
    HairLength "hairLength" 50
    HairVolume "hairVolume" 50
    HairMess "hairMess" 0
    BeardLength "beardLength" 50
    BeardPatchiness "beardPatchiness" 0
    /// How strongly age pulls the face down: lids, bags, jowls.
    Sagging "sagging" 0
    Wrinkles "wrinkles" 50
    /// Lean to full cheeks and chin.
    Fullness "fullness" 50
    /// How much the two halves of the face differ.
    Asymmetry "asymmetry" 0
    /// Average to striking proportions of the eyes, nose, mouth and head.
    Distinctiveness "distinctiveness" 0
    /// Straighter or wavier than the haircut.
    HairWaves "hairWaves" 50
    HairFrizz "hairFrizz" 0
    BrowDensity "browDensity" 50
    LashDensity "lashDensity" 50
}

impl Trait {
    pub const MAX: u8 = 100;
}

const COUNT: usize = Trait::ALL.len();
/// Traits of the first `SF3` codes; later ones are neutral in them.
const FIRST_COUNT: usize = 21;
/// Traits of the first `SF4` codes.
const SECOND_COUNT: usize = 22;

/// Levels of all [`Trait`]s of one face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Variation([u8; COUNT]);

impl Variation {
    /// Looks like a classic face.
    pub const NEUTRAL: Self = {
        let mut levels = [0; COUNT];
        let mut index = 0;
        while index < COUNT {
            levels[index] = Trait::ALL[index].neutral();
            index += 1;
        }
        Self(levels)
    };

    /// Believable levels for a face; the same face always gets the same ones.
    pub fn random(profile: &Profile) -> Self {
        let mut variation = Self::NEUTRAL;
        for &item in Trait::ALL {
            let text = format!("{}:variation:{}", profile.seed(), item.key());
            let mut random = Randomizer::new(hash_seed(&text));
            // Three uniforms: most faces are near the middle, few are extreme.
            let bell = (random.next_f64() + random.next_f64() + random.next_f64()) / 3.0;
            let rare = random.next_f64().powi(3);
            let feminine = profile.presentation() == Presentation::Feminine;
            let young = f64::from(30u8.saturating_sub(profile.age().max(16))) / 14.0;
            let level = match item {
                // Neighboring shades meet, so every tone in between is as likely.
                Trait::SkinShade | Trait::EyeShade | Trait::HairShade => random.next_f64(),
                Trait::SkinUndertone | Trait::EyeWarmth | Trait::HairWarmth | Trait::HairVolume => {
                    0.5 + (bell - 0.5) * 1.4
                }
                Trait::Pores => 0.25 + 0.75 * bell - if feminine { 0.2 } else { 0.0 },
                Trait::Blemishes => rare * (0.45 + 0.55 * young),
                Trait::Moles => 0.1 + 0.7 * bell * random.next_f64(),
                Trait::Redness => bell * 0.8,
                Trait::DarkCircles => 0.1 + bell * 0.75 - if feminine { 0.1 } else { 0.0 },
                Trait::Shine => bell,
                Trait::HairLength => 0.5 + (bell - 0.5) * 1.5,
                Trait::HairMess => bell * 0.8,
                Trait::BeardLength => 0.5 + (bell - 0.5) * 1.5,
                Trait::BeardPatchiness => 0.1 + bell * 0.6 + 0.3 * young.min(1.0),
                Trait::Sagging | Trait::Wrinkles => bell,
                Trait::Fullness => 0.45 + (bell - 0.5) * 1.3,
                Trait::Asymmetry => 0.15 + bell * 0.7,
                Trait::Distinctiveness => 0.35 + bell * 0.6,
                Trait::HairWaves => bell,
                Trait::HairFrizz => rare * 0.6,
                Trait::BrowDensity => bell,
                Trait::LashDensity => bell + if feminine { 0.12 } else { 0.0 },
            };
            variation = variation.with(item, (level * f64::from(Trait::MAX)).round() as u8);
        }
        variation
    }

    pub fn get(&self, item: Trait) -> u8 {
        self.0[item as usize]
    }

    /// Set a level, clamped to [`Trait::MAX`].
    #[must_use]
    pub fn with(mut self, item: Trait, level: u8) -> Self {
        self.0[item as usize] = level.min(Trait::MAX);
        self
    }

    /// Level in 0..1.
    pub(crate) fn amount(&self, item: Trait) -> f64 {
        f64::from(self.get(item)) / f64::from(Trait::MAX)
    }

    /// Distance to the middle, in -1..1.
    pub(crate) fn offset(&self, item: Trait) -> f64 {
        self.amount(item) * 2.0 - 1.0
    }

    /// Two hexadecimal digits per trait, without the later ones when all that
    /// follow are neutral: codes from before them stay the same.
    pub(crate) fn encode(&self) -> String {
        let Self(neutral) = Self::NEUTRAL;
        let used = (SECOND_COUNT..COUNT)
            .rev()
            .find(|&index| self.0[index] != neutral[index])
            .map_or(SECOND_COUNT, |index| index + 1);
        let levels = &self.0[..used];
        levels.iter().map(|level| format!("{level:02x}")).collect()
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        let count = text.len() / 2;
        let complete = text.len().is_multiple_of(2) && (FIRST_COUNT..=COUNT).contains(&count);
        if !complete || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let Self(mut levels) = Self::NEUTRAL;
        for (index, level) in levels.iter_mut().take(count).enumerate() {
            *level = u8::from_str_radix(&text[index * 2..][..2], 16).ok()?;
            if *level > Trait::MAX {
                return None;
            }
        }
        Some(Self(levels))
    }
}

/// Eye, hair and freckle values that go together with a skin tone, and a
/// haircut and beard from the whole catalog.
pub(crate) fn natural_values(profile: &Profile) -> Vec<(Feature, u32)> {
    let stream = |feature: Feature| {
        Randomizer::new(hash_seed(&format!(
            "{}:natural:{}",
            profile.seed(),
            feature.key()
        )))
    };
    // Chances of brown, hazel, blue and green eyes; of the hair colors in
    // catalog order without grey; and of freckles.
    let (eyes, hair, freckles) = match profile.get(Feature::Skin) {
        0 | 1 => (
            [0.34, 0.2, 0.3, 0.16],
            [0.06, 0.24, 0.27, 0.19, 0.11, 0.06, 0.07],
            0.3,
        ),
        2 => (
            [0.62, 0.2, 0.09, 0.09],
            [0.24, 0.42, 0.24, 0.06, 0.01, 0.01, 0.02],
            0.16,
        ),
        3 | 4 => (
            [0.86, 0.12, 0.0, 0.02],
            [0.55, 0.37, 0.07, 0.0, 0.0, 0.0, 0.01],
            0.06,
        ),
        _ => (
            [0.97, 0.03, 0.0, 0.0],
            [0.82, 0.17, 0.01, 0.0, 0.0, 0.0, 0.0],
            0.02,
        ),
    };
    let pick = |feature: Feature, chances: &[f64]| {
        let choices: Vec<_> = (0..).zip(chances.iter().copied()).collect();
        (feature, stream(feature).weighted(&choices))
    };
    let mut random = stream(Feature::HairColor);
    let hair_color = if random.chance(0.03) {
        // Bleached, whatever the skin.
        (Feature::HairColor, 4 + random.below(2))
    } else {
        pick(Feature::HairColor, &hair)
    };
    let mut values = vec![
        pick(Feature::EyeColor, &eyes),
        hair_color,
        (
            Feature::Freckles,
            stream(Feature::Freckles).chance(freckles).into(),
        ),
    ];
    // Some faces trade their classic style for one of the later ones.
    let mut random = stream(Feature::Hair);
    if random.chance(0.28) {
        let dark = profile.get(Feature::Skin) >= 4;
        let feminine = profile.presentation() == Presentation::Feminine;
        // Afro, slicked back, mullet, waves.
        let chances = [
            (12, if dark { 0.7 } else { 0.05 }),
            (13, if feminine { 0.1 } else { 0.35 }),
            (14, if feminine { 0.05 } else { 0.3 }),
            (15, if feminine { 0.6 } else { 0.15 }),
        ];
        values.push((Feature::Hair, random.weighted(&chances)));
    }
    let mut random = stream(Feature::Headwear);
    // Hats do not go over an afro or a bun.
    let hair = (values.iter().rev()).find(|(feature, _)| *feature == Feature::Hair);
    let hair = hair.map_or(profile.get(Feature::Hair), |&(_, value)| value);
    let fits = profile.get(Feature::HairVisible) == 0 || !matches!(hair, 11 | 12);
    if random.chance(0.14) && fits {
        let old = f64::from(profile.age().saturating_sub(16)) / 44.0;
        let chances = [
            (1, 0.34),
            (2, 0.16 * (1.0 - old)),
            (3, 0.3),
            (4, 0.12),
            (5, 0.04 + 0.12 * old),
        ];
        values.push((Feature::Headwear, random.weighted(&chances)));
    }
    let beard = profile.get(Feature::Beard);
    let mut random = stream(Feature::Beard);
    if beard >= 3 && random.chance(0.3) {
        values.push((Feature::Beard, 6 + random.below(2)));
    }
    values
}
