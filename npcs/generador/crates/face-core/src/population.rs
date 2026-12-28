//! The people of a town in Spain.
//!
//! Ages, sexes and countries of birth: Estadística Continua de Población of the
//! INE, 1 January 2026, table 56937. Of the skin tones in every group only
//! those of Spain start from a source (phototypes of 1,474 adults,
//! PMC9137353); the others, and the colors of eyes and hair, are assumptions.

use crate::feature::Feature;
use crate::profile::{Presentation, Profile};
use crate::random::{Randomizer, hash_seed};

/// People (%) in bands of five years from 5 to 84, and men among them (%).
#[expect(clippy::approx_constant, reason = "6.28 % of the people, not a circle")]
const BANDS: [(f64, f64); 16] = [
    // The first one starts at 6 here.
    (4.49 * 0.8, 51.3),
    (5.33, 51.5),
    (5.92, 51.9),
    (5.99, 51.8),
    (6.02, 51.6),
    (6.28, 51.0),
    (6.64, 50.3),
    (7.47, 49.9),
    (8.76, 50.2),
    (8.68, 50.1),
    (8.04, 49.4),
    (7.34, 48.5),
    (6.35, 47.6),
    (5.11, 46.3),
    (4.34, 44.4),
    (3.23, 41.8),
];

/// Where people were born.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Spain,
    /// Also North America and Oceania.
    Europe,
    Maghreb,
    WestAfrica,
    SouthAsia,
    EastAsia,
    Caribbean,
    /// From Mexico to Bolivia and Brazil.
    Americas,
    SouthernCone,
}

impl Origin {
    const ALL: [Self; 9] = [
        Self::Spain,
        Self::Europe,
        Self::Maghreb,
        Self::WestAfrica,
        Self::SouthAsia,
        Self::EastAsia,
        Self::Caribbean,
        Self::Americas,
        Self::SouthernCone,
    ];

    /// Share (%) of every one in bands of ten years from 5 to 84.
    const SHARES: [[f64; 9]; 8] = [
        [86.3, 3.2, 1.9, 0.4, 0.4, 0.5, 0.5, 5.9, 0.8],
        [80.6, 3.5, 2.8, 1.3, 0.8, 1.0, 0.9, 8.3, 0.9],
        [64.4, 6.0, 4.9, 1.7, 1.4, 1.3, 1.6, 16.4, 2.4],
        [67.6, 7.4, 4.8, 1.4, 1.0, 1.4, 1.5, 12.9, 2.1],
        [76.2, 6.6, 3.3, 1.0, 0.5, 1.0, 1.1, 8.8, 1.6],
        [82.0, 6.3, 2.1, 0.5, 0.2, 0.7, 1.1, 6.0, 1.1],
        [88.0, 4.6, 1.4, 0.2, 0.1, 0.4, 0.7, 3.5, 1.0],
        [92.7, 3.6, 0.7, 0.1, 0.0, 0.2, 0.5, 1.5, 0.7],
    ];

    /// How usual every skin tone is, from fair to dark.
    const fn tones(self) -> [f64; 8] {
        match self {
            Self::Spain => [0.16, 0.36, 0.33, 0.13, 0.02, 0.0, 0.0, 0.0],
            Self::Europe => [0.36, 0.42, 0.18, 0.04, 0.0, 0.0, 0.0, 0.0],
            Self::Maghreb => [0.0, 0.12, 0.32, 0.36, 0.16, 0.04, 0.0, 0.0],
            Self::WestAfrica => [0.0, 0.0, 0.0, 0.0, 0.02, 0.15, 0.43, 0.4],
            Self::SouthAsia => [0.0, 0.0, 0.06, 0.26, 0.4, 0.23, 0.05, 0.0],
            Self::EastAsia => [0.16, 0.42, 0.3, 0.12, 0.0, 0.0, 0.0, 0.0],
            Self::Caribbean => [0.0, 0.08, 0.17, 0.25, 0.23, 0.17, 0.1, 0.0],
            Self::Americas => [0.02, 0.12, 0.3, 0.36, 0.17, 0.03, 0.0, 0.0],
            Self::SouthernCone => [0.16, 0.42, 0.32, 0.1, 0.0, 0.0, 0.0, 0.0],
        }
    }

    /// Whether the usual colors for the skin have too many blue eyes and fair
    /// hair.
    const fn is_darker_haired(self) -> bool {
        !matches!(self, Self::Europe)
    }
}

fn stream(seed: u32, name: &str) -> Randomizer {
    Randomizer::new(hash_seed(&format!("{seed}:citizen:{name}")))
}

fn pick(random: &mut Randomizer, chances: impl IntoIterator<Item = f64>) -> u32 {
    let choices: Vec<_> = (0..).zip(chances).collect();
    random.weighted(&choices)
}

/// Age and sex of someone in the street.
pub(crate) fn someone(seed: u32) -> (u8, Presentation) {
    let mut random = stream(seed, "age");
    let band = pick(&mut random, BANDS.map(|(people, _)| people)) as u8;
    let age = 5 + 5 * band + random.below(5) as u8;
    let men = BANDS[usize::from(band)].1 / 100.0;
    let presentation = match random.chance(men) {
        true => Presentation::Masculine,
        false => Presentation::Feminine,
    };
    (age.max(6), presentation)
}

/// Skin, eyes and hair of a citizen; the last two go with the skin already.
pub(crate) fn complexion(profile: &Profile) -> (u32, Option<[(Feature, u32); 2]>) {
    let seed = profile.seed();
    let mut random = stream(seed, "origin");
    let band = usize::from((profile.age() - 5) / 10).min(Origin::SHARES.len() - 1);
    let origin = Origin::ALL[pick(&mut random, Origin::SHARES[band]) as usize];
    let skin = pick(&mut random, origin.tones());
    let own = (skin <= 1 && origin.is_darker_haired()).then(|| {
        let [eyes, hair]: [&[f64]; 2] = if origin == Origin::EastAsia {
            [&[1.0], &[0.86, 0.14]]
        } else {
            [
                &[0.54, 0.2, 0.15, 0.11],
                &[0.13, 0.38, 0.29, 0.12, 0.03, 0.03, 0.02],
            ]
        };
        [
            (Feature::EyeColor, pick(&mut random, eyes.iter().copied())),
            (Feature::HairColor, pick(&mut random, hair.iter().copied())),
        ]
    });
    (skin, own)
}
