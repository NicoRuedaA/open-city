//! Street clothes of players with the options of [`Extra`].

use crate::extras::Extra;
use crate::profile::{Profile, Rgb};
use crate::random::{Randomizer, hash_seed};
use crate::strip::lightness;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CasualTop {
    TShirt,
    Sweatshirt,
    Hoodie,
    Shirt,
    Polo,
    TrackJacket,
    /// Of a dress; the skirt goes with it.
    Dress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CasualBottom {
    Jeans,
    Chinos,
    Shorts,
    SlimJeans,
    Joggers,
    /// To the knee, also that of a dress.
    Skirt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CasualShoes {
    Court,
    Runner,
    AnkleBoot,
    HighTop,
}

/// What is drawn on the clothes of some trades. None of it is that of a real
/// organization. The values must match `garmentColor` in `mesh.frag`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Print {
    #[default]
    None,
    /// A band of squares around the chest.
    Squares,
    /// Reflective bands on trunk, sleeves and legs.
    Bands,
    /// A vest with reflective bands over the shirt.
    Vest,
    /// Two rows of buttons.
    Buttons,
    /// Shoulders in another color.
    Yoke,
}

/// What a player wears in the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Casual {
    pub top: CasualTop,
    pub bottom: CasualBottom,
    pub shoes: CasualShoes,
    pub color: Rgb,
    /// Color of stripes, checks and other details of the top.
    pub trim: Rgb,
    /// Value of [`Extra::StreetPattern`].
    pub pattern: u8,
    pub bottom_color: Rgb,
    pub shoe_color: Rgb,
    pub print: Print,
    pub apron: Option<Rgb>,
    /// How far (mm) below the collar a shirt, polo or jacket is open in front.
    pub open: u8,
    /// Of the hat that belongs to a uniform.
    pub hat_color: Option<Rgb>,
}

/// In the order of [`Extra::StreetColor`], without the first value.
const COLORS: [u32; 20] = [
    0xe9e7e1, 0x23262b, 0x5a6470, 0x7a2f2b, 0x33475f, 0x4d5b41, 0xb9a58a, 0x9aa3ab, 0x141416,
    0xf6f6f4, 0x470f1e, 0x12291d, 0x8fb8d6, 0xc99a2e, 0xc98a93, 0xa79ac4, 0x124a4d, 0xa4502c,
    0x3b3d42, 0xe6dcc3,
];

/// In the order of [`Extra::BottomColor`], without the first value.
const BOTTOMS: [u32; 9] = [
    0x2f4159, 0x4a617d, 0x20252d, 0x8c7a5e, 0x33363b, 0x4b5040, 0x2a3040, 0xb8ad98, 0x4d2230,
];

const TRIMS: [u32; 6] = [0xf1efe9, 0x1f2937, 0x7a2f2b, 0x2f4a72, 0xc08a2e, 0x24503c];

/// Many leave a button or two undone, but not in a uniform.
fn undone(top: CasualTop, profile: &Profile) -> u8 {
    let mut random = Randomizer::new(hash_seed(&format!("{}:undone", profile.seed())));
    let (share, least, most) = match top {
        CasualTop::Shirt => (0.72, 58, 100),
        CasualTop::Polo => (0.80, 55, 95),
        CasualTop::TrackJacket => (0.65, 45, 120),
        _ => return 0,
    };
    if !random.chance(share) {
        return 0;
    }
    let most = if profile.is_minor() { least } else { most };
    least + random.below(u32::from(most - least) + 1) as u8
}

impl Casual {
    const ITEMS: [Extra; 6] = [
        Extra::StreetTop,
        Extra::StreetBottom,
        Extra::StreetShoes,
        Extra::StreetColor,
        Extra::StreetPattern,
        Extra::BottomColor,
    ];

    /// The uniform of a trade, a value of [`Extra::Trade`].
    fn uniform(trade: u8, seed: u32) -> Self {
        use CasualBottom::{Chinos, Shorts};
        use CasualShoes::{AnkleBoot, Court, Runner};
        use CasualTop::{Polo, Shirt, Sweatshirt, TShirt};
        const BLACK: u32 = 0x17181b;
        const YELLOW: u32 = 0xd3e23a;
        const ORANGE: u32 = 0xf2661b;
        // Those who work for the same company look alike.
        let mut random = Randomizer::new(hash_seed(&format!("{}:company:{trade}", seed % 97)));
        let mut pick = |colors: &[u32]| colors[random.below(colors.len() as u32) as usize];
        let (top, bottom, shoes) = match trade {
            1 => (Polo, Chinos, AnkleBoot),
            2 => (TShirt, Chinos, Runner),
            3 => (Sweatshirt, Chinos, AnkleBoot),
            4 => (TShirt, Chinos, AnkleBoot),
            5 => (Shirt, Chinos, Court),
            6 => (Polo, [Chinos, Shorts][seed as usize / 97 % 2], Runner),
            7 => (TShirt, Chinos, AnkleBoot),
            9 => (Shirt, Chinos, Court),
            _ => (Shirt, Chinos, AnkleBoot),
        };
        let (color, trim, below, print) = match trade {
            1 => (0x1b2a47, 0xe6ebf0, 0x151b29, Print::Squares),
            2 => {
                let color = pick(&[0x5fa39c, 0x3b78a8, 0xe9eded, 0x86ad92]);
                (color, color, color, Print::None)
            }
            3 => (pick(&[YELLOW, ORANGE]), 0x1c2b4a, 0x1c2b4a, Print::Bands),
            4 => (
                pick(&[0x5b6470, 0x2c3a55, 0xb9bdc1]),
                pick(&[ORANGE, YELLOW]),
                pick(&[0x3b3f45, 0x2c3a55, 0x857457]),
                Print::Vest,
            ),
            5 => (pick(&[0xf2f1ee, BLACK]), BLACK, BLACK, Print::None),
            6 => {
                let color = pick(&[0xb3262d, 0x14706a, 0xd9741c, 0x4c3a86, 0x2563a8]);
                (color, 0x23262b, 0x23262b, Print::Yoke)
            }
            7 => (YELLOW, 0x24503c, 0x24503c, Print::Bands),
            8 => {
                let color = pick(&[0x27457a, 0x474d56, 0x6e2a2a]);
                (color, color, color, Print::None)
            }
            9 => (0xf4f4f1, BLACK, 0x2a2d32, Print::Buttons),
            _ => (pick(&[0x4e4336, 0x5d6672]), BLACK, BLACK, Print::Yoke),
        };
        let shoe = match (trade, shoes) {
            (4, _) => 0x8a6a45,
            (2, _) => 0xe6e5e1,
            _ => BLACK,
        };
        Self {
            top,
            bottom,
            shoes,
            color: Rgb(color),
            trim: Rgb(trim),
            pattern: 0,
            bottom_color: Rgb(below),
            shoe_color: Rgb(shoe),
            print,
            apron: match trade {
                5 => Some(Rgb(pick(&[BLACK, 0x4a1a20, 0x2f3b34]))),
                9 => Some(Rgb(0xeeeeea)),
                _ => None,
            },
            open: 0,
            hat_color: match trade {
                1 | 10 => Some(Rgb(below)),
                4 => Some(Rgb(pick(&[0xf1f1ee, 0xf2c417, 0x2563a8, ORANGE]))),
                _ => Some(Rgb(trim)),
            },
        }
    }

    /// `None` for players without any of these options, whose clothes are as
    /// before them. The options that are not set stay like those clothes.
    pub fn of(profile: &Profile) -> Option<Self> {
        if profile.extra(Extra::Trade) != 0 {
            return Some(Self::uniform(profile.extra(Extra::Trade), profile.seed()));
        }
        if Self::ITEMS.iter().all(|&item| profile.extra(item) == 0) {
            return None;
        }
        // The same draws as body-core for players without the options.
        let mut old = Randomizer::new(hash_seed(&format!("{}:clothes", profile.seed())));
        let warm = old.chance(0.5);
        let long = warm || old.chance(0.65);
        let color = 1 + old.below(8) as u8;
        let denim = long && old.chance(0.6);
        let below = if denim {
            1 + old.below(3) as u8
        } else {
            4 + old.below(4) as u8
        };
        let mut makes = Randomizer::new(hash_seed(&format!("{}:shoes", profile.seed())));
        let runner = makes.chance(0.5);

        let or = |item, usual: u8| match profile.extra(item) {
            0 => usual,
            chosen => chosen,
        };
        let bottom = or(
            Extra::StreetBottom,
            if denim {
                1
            } else if long {
                2
            } else {
                3
            },
        );
        let top = match (bottom, or(Extra::StreetTop, if warm { 2 } else { 1 })) {
            (7, _) => CasualTop::Dress,
            (_, 1) => CasualTop::TShirt,
            (_, 2) => CasualTop::Sweatshirt,
            (_, 3) => CasualTop::Hoodie,
            (_, 4) => CasualTop::Shirt,
            (_, 5) => CasualTop::Polo,
            _ => CasualTop::TrackJacket,
        };
        let shoes = match or(Extra::StreetShoes, if runner { 2 } else { 1 }) {
            1 => CasualShoes::Court,
            2 => CasualShoes::Runner,
            3 => CasualShoes::AnkleBoot,
            _ => CasualShoes::HighTop,
        };
        let mut random = Randomizer::new(hash_seed(&format!("{}:casual", profile.seed())));
        let mut pick = |colors: &[u32]| Rgb(colors[random.below(colors.len() as u32) as usize]);
        let shoe_color = pick(match shoes {
            CasualShoes::AnkleBoot => &[0x3b2417, 0x1b1a1a, 0x6b4a2e, 0x4a2c20, 0x8a6a45],
            CasualShoes::HighTop => &[0xe6e5e1, 0x1c1d20, 0x7a1f22, 0x22345a, 0xc9b48a],
            _ => &[0xe6e5e1, 0xe6e5e1, 0x24262a, 0x6b6f75, 0x7b4a35],
        });
        let color = Rgb(COLORS[usize::from(or(Extra::StreetColor, color)) - 1]);
        let apart = |&trim: &u32| (lightness(Rgb(trim)) - lightness(color)).abs() > 32.0;
        let trims: Vec<u32> = TRIMS.into_iter().filter(apart).collect();
        Some(Self {
            top,
            bottom: match bottom {
                1 => CasualBottom::Jeans,
                2 => CasualBottom::Chinos,
                3 => CasualBottom::Shorts,
                4 => CasualBottom::SlimJeans,
                5 => CasualBottom::Joggers,
                _ => CasualBottom::Skirt,
            },
            shoes,
            color,
            trim: pick(&trims),
            pattern: profile.extra(Extra::StreetPattern),
            bottom_color: Rgb(BOTTOMS[usize::from(or(Extra::BottomColor, below)) - 1]),
            shoe_color,
            print: Print::None,
            apron: None,
            open: undone(top, profile),
            hat_color: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Presentation;

    #[test]
    fn every_option_has_a_color_and_a_visible_trim() {
        assert_eq!(COLORS.len() + 1, usize::from(Extra::StreetColor.count()));
        assert_eq!(BOTTOMS.len() + 1, usize::from(Extra::BottomColor.count()));
        for value in 1..Extra::StreetColor.count() {
            let profile = Profile::new(u32::from(value), 25, Presentation::Feminine);
            let casual = Casual::of(&profile.with_extra(Extra::StreetColor, value)).unwrap();
            assert!((lightness(casual.trim) - lightness(casual.color)).abs() > 32.0);
        }
    }
}
