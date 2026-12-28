//! What people of a town look like and wear, on top of what players get.
//!
//! Thinning hair: grades with a bare crown in 31 % of men from 40 to 55 and
//! 53 % from 65 to 69 (Severi et al. 2003, *Br J Dermatol* 149:1207-13).
//! Tattoos: 12 % of Europeans, 30 % from 16 to 34 (JRC 2016, EUR 27947). How
//! usual clothes, jewels and trades are has no source.

use crate::Extra;
use crate::extras::{CATALOG, NaturalExtras, natural_cut, too_high_for_hats};
use crate::feature::Feature;
use crate::growth::ADULT;
use crate::math::{lerp, smoothstep};
use crate::profile::{MIN_AGE, Presentation, Profile};
use crate::random::{Randomizer, hash_seed};

/// Share of people of working age in a uniform.
const WORKING: f64 = 0.12;
/// Values of [`Extra::Trade`] with how many people have them.
const TRADES: [(u32, f64); 10] = [
    (1, 0.12),
    (2, 0.12),
    (3, 0.05),
    (4, 0.18),
    (5, 0.17),
    (6, 0.12),
    (7, 0.08),
    (8, 0.06),
    (9, 0.05),
    (10, 0.05),
];

/// Hat (a value of [`Feature::Headwear`]) that goes with a trade.
pub(crate) fn trade_hat(trade: u8, seed: u32) -> u32 {
    const CAP: u32 = 1;
    const HELMET: u32 = 6;
    let (hat, chance) = match trade {
        1 => (CAP, 0.7),
        4 => (HELMET, 0.85),
        6 => (CAP, 0.5),
        7 => (CAP, 0.4),
        10 => (CAP, 0.3),
        _ => return 0,
    };
    let mut random = Randomizer::new(hash_seed(&format!("{seed}:citizen:trade-hat")));
    if random.chance(chance) { hat } else { 0 }
}

/// How usual a haircut is at an age, compared with players.
fn cut_for(age: u8, feminine: bool) -> impl Fn(u32) -> f64 {
    move |cut| match age {
        ..MIN_AGE if feminine => match cut {
            7 | 8 | 20 => 1.6,
            28..=31 => 1.8,
            5 | 6 | 11 | 15 | 17 | 27 => 1.0,
            4 => 0.5,
            _ => 0.03,
        },
        ..MIN_AGE => match cut {
            0..=3 => 1.3,
            4 | 6 | 17 => 1.0,
            5 | 9 | 12 | 15 | 18 | 19 => 0.45,
            _ => 0.04,
        },
        MIN_AGE..45 => 1.0,
        45..65 => match cut {
            16 | 19 | 22..=26 | 31 => 0.12,
            9 | 14 | 17 | 18 | 21 => 0.35,
            _ => 1.0,
        },
        _ => match cut {
            0..=3 | 13 => 1.4,
            // Short and medium hair for most women as well.
            4 => 2.6,
            5 | 6 | 15 => 1.2,
            11 if feminine => 0.8,
            7 | 8 | 28 if feminine => 0.12,
            _ => 0.02,
        },
    }
}

/// Chance that a man has a bare crown.
fn baldness_chance(profile: &Profile) -> f64 {
    let share = match profile.presentation() {
        Presentation::Masculine => 1.0,
        Presentation::Feminine => 0.0,
        Presentation::Neutral => 0.5,
    };
    let age = f64::from(profile.age());
    let usual = match profile.age() {
        ..ADULT => 0.0,
        ADULT..30 => 0.014,
        30..40 => 0.129,
        40.. => lerp(0.24, 0.53, smoothstep(36.0, 69.0, age)),
    };
    share * usual
}

/// Clothes for the street at an age: top, bottom and shoes.
fn clothes(age: u8, feminine: bool, random: &mut Randomizer) -> [u32; 3] {
    // T-shirt, sweatshirt, hoodie, shirt, polo, track jacket.
    let tops: [f64; 6] = match age {
        ..MIN_AGE => [0.38, 0.22, 0.18, 0.04, 0.06, 0.12],
        MIN_AGE..30 => [0.34, 0.18, 0.24, 0.10, 0.05, 0.09],
        30..60 => [0.26, 0.17, 0.09, 0.28, 0.14, 0.06],
        _ => [0.12, 0.20, 0.01, 0.42, 0.24, 0.01],
    };
    // Jeans, chinos, shorts, slim jeans, joggers, skirt, dress.
    let skirts = match age {
        _ if !feminine => 0.0,
        ..MIN_AGE => 0.12,
        MIN_AGE..60 => 0.10,
        _ => 0.17,
    };
    let bottoms: [f64; 7] = match age {
        ..MIN_AGE => [0.30, 0.08, 0.24, 0.10, 0.28, skirts, skirts],
        MIN_AGE..30 => [0.28, 0.12, 0.14, 0.26, 0.20, skirts, skirts],
        30..60 => [0.36, 0.26, 0.12, 0.20, 0.06, skirts, skirts],
        _ => [0.20, 0.70, 0.06, 0.02, 0.02, skirts, skirts * 1.6],
    };
    // Court, runner, ankle boot, high-top.
    let shoes: [f64; 4] = match age {
        ..MIN_AGE => [0.42, 0.42, 0.02, 0.14],
        MIN_AGE..30 => [0.36, 0.32, 0.12, 0.20],
        30..60 => [0.38, 0.30, 0.25, 0.07],
        _ => [0.34, 0.34, 0.32, 0.0],
    };
    let mut pick = |chances: &[f64]| {
        let choices: Vec<_> = (1..).zip(chances.iter().copied()).collect();
        random.weighted(&choices)
    };
    [pick(&tops), pick(&bottoms), pick(&shoes)]
}

pub(crate) fn adapt(profile: &Profile, natural: NaturalExtras) -> NaturalExtras {
    let seed = profile.seed();
    let stream = |name: &str| Randomizer::new(hash_seed(&format!("{seed}:citizen:{name}")));
    let age = profile.age();
    let feminine = profile.presentation() == Presentation::Feminine;
    let visible = profile.get(Feature::HairVisible) == 1;
    let NaturalExtras {
        mut extras,
        mut headwear,
        colors,
        ..
    } = natural;

    // Hair.
    let mut cut = natural_cut(profile, &mut stream("cut"), cut_for(age, feminine));
    let mut random = stream("baldness");
    let mut grade = 0;
    if visible && random.chance(baldness_chance(profile)) {
        let older = smoothstep(35.0, 70.0, age.into());
        grade = random.weighted(&[
            (1, 0.4 - 0.2 * older),
            (2, 0.3),
            (3, 0.2),
            (4, 0.1 + 0.2 * older),
        ]);
        cut = random.weighted(&[(0, 0.45), (2, 0.35), (1, 0.2)]);
    }
    extras.set(Extra::Baldness, grade as u8);
    let catalog = u32::from(CATALOG);
    let later = if cut >= catalog { cut - catalog + 1 } else { 0 };
    extras.set(Extra::Cut, later as u8);
    if !(MIN_AGE..=60).contains(&age) || grade > 0 {
        extras.set(Extra::Highlights, 0);
        extras.set(Extra::HighlightColor, 0);
    }
    if age < MIN_AGE {
        extras.set(Extra::Sideburns, 0);
    }

    // Marks and jewels.
    let mut random = stream("tattoos");
    let tattooed = match age {
        ..ADULT => 0.0,
        ADULT..35 => 0.30,
        35..60 => 0.10,
        _ => 0.02,
    };
    // The players' share of it is 34 %.
    if !random.chance(tattooed / 0.34) {
        for item in Extra::TATTOOS {
            extras.set(item, 0);
        }
        extras.set(Extra::TattooInk, 0);
    }
    let mut random = stream("earrings");
    let earrings = if feminine {
        if random.chance(0.4) {
            // Rings are for older girls and women.
            let rings = age >= 12 && random.chance(0.4);
            if rings { 6 } else { 3 }
        } else {
            0
        }
    } else if (MIN_AGE..50).contains(&age) && random.chance(0.06) {
        1 + random.below(3)
    } else {
        0
    };
    extras.set(Extra::Earrings, earrings as u8);
    // Nothing of a team.
    for item in [
        Extra::Design,
        Extra::Sleeves,
        Extra::Role,
        Extra::Number,
        Extra::Crest,
        Extra::CrestParts,
        Extra::CrestSymbol,
    ] {
        extras.set(item, 0);
    }
    // Shorts and socks for sports in black or white.
    extras.set(Extra::Shorts, 2);
    extras.set(Extra::Socks, 2);
    let mut random = stream("headband");
    if !random.chance(if feminine && age < 40 { 0.5 } else { 0.1 }) {
        extras.set(Extra::Headband, 0);
    }

    // Clothes.
    let mut random = stream("clothes");
    let [top, bottom, shoes] = clothes(age, feminine, &mut random);
    extras.set(Extra::StreetTop, top as u8);
    extras.set(Extra::StreetBottom, bottom as u8);
    extras.set(Extra::StreetShoes, shoes as u8);
    let below = match bottom {
        1 | 4 => 1 + random.below(3),
        _ => 3 + random.below(7),
    };
    extras.set(Extra::BottomColor, below as u8);
    // Hats that suit an age: none backwards and no trilbies on children, no
    // caps backwards after 40.
    let mut random = stream("hat");
    headwear = match age {
        ..MIN_AGE => random.weighted(&[(0, 0.91), (1, 0.05), (3, 0.03), (4, 0.01)]),
        MIN_AGE..40 => headwear,
        40..65 if headwear == 2 => 1,
        40..65 => headwear,
        _ if feminine => random.weighted(&[(0, 0.96), (4, 0.03), (3, 0.01)]),
        _ => random.weighted(&[(0, 0.82), (1, 0.09), (5, 0.07), (4, 0.02)]),
    };
    let mut random = stream("trade");
    if (ADULT..67).contains(&age) && random.chance(WORKING) {
        let trade = random.weighted(&TRADES) as u8;
        extras.set(Extra::Trade, trade);
        headwear = trade_hat(trade, seed);
        extras.set(Extra::Headband, 0);
        extras.set(Extra::Lenses, 0);
    }
    if (visible && too_high_for_hats(cut)) || extras.get(Extra::Headband) != 0 {
        headwear = 0;
    }
    NaturalExtras {
        extras,
        hair: if cut < catalog { cut } else { 0 },
        headwear,
        colors,
    }
}
