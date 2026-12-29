//! What a player wears in a match: colors, number and crest.

use crate::appearance::color;
use crate::extras::Extra;
use crate::math::srgb_to_linear;
use crate::profile::{Presentation, Profile, Rgb};

/// Goalkeepers wear one of these: the one least like the team's colors.
const KEEPERS: [u32; 8] = [
    0xf59e0b, 0x22c55e, 0xfde047, 0x06b6d4, 0x1f2937, 0xa855f7, 0xf472b6, 0x9ca3af,
];
const WHITE: Rgb = Rgb(0xf4f5f7);
const BLACK: Rgb = Rgb(0x14161a);
const YELLOW: Rgb = Rgb(0xfde047);

/// Least difference in lightness (L*) between a number and what is behind it,
/// and most between two colors behind one without a patch: UEFA Equipment
/// Regulations (2024), article 54.
const LEGIBLE: f64 = 30.0;
const EVEN: f64 = 25.0;

/// Number on the shirt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Number {
    pub value: u8,
    pub color: Rgb,
    /// One color behind it, where the pattern of the shirt would hide it.
    pub patch: Option<Rgb>,
    /// Height (cm) on the back, on the chest and on the shorts.
    pub heights: [u8; 3],
}

/// Badge on the chest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crest {
    /// Value of [`Extra::Crest`].
    pub outline: u8,
    /// Value of [`Extra::CrestParts`].
    pub parts: u8,
    /// Value of [`Extra::CrestSymbol`].
    pub symbol: u8,
    /// Those of the team; the symbol is on the first.
    pub colors: [Rgb; 2],
    /// Edge and symbol.
    pub ink: Rgb,
}

impl Crest {
    /// Surface (cm²): at most 100 are allowed on a shirt, by article 14 of the
    /// UEFA Equipment Regulations (2024).
    pub const SURFACE: f64 = 60.0;

    /// Half the side (m) of the square that the outline is drawn in.
    pub fn half_side(&self) -> f64 {
        // Surface of each outline for a half of 1, from `tools/build_marks.py`.
        const SURFACES: [f64; 8] = [2.040, 2.219, 1.977, 2.276, 1.926, 2.022, 2.040, 1.441];
        let own = SURFACES[usize::from(self.outline.clamp(1, 8)) - 1];
        (Self::SURFACE / own).sqrt() / 100.0
    }
}

/// Clothes of one player in a match. Players from before the options wear the
/// first kit: a plain shirt in the first color and shorts in the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip {
    pub shirt: Rgb,
    /// Collar, cuffs and pattern of the shirt.
    pub detail: Rgb,
    pub shorts: Rgb,
    /// Stripe at the hem of the shorts.
    pub hem: Rgb,
    pub socks: Rgb,
    /// Rings of the socks.
    pub rings: Rgb,
    /// Value of [`Extra::Design`].
    pub design: u8,
    /// Value of [`Extra::Sleeves`].
    pub sleeves: u8,
    pub number: Option<Number>,
    pub crest: Option<Crest>,
    /// Color of the armband of a captain.
    pub armband: Option<Rgb>,
    /// Gloves.
    pub goalkeeper: bool,
    /// Long trousers, which only goalkeepers may wear (Law 4 of the game).
    pub trousers: bool,
}

/// CIE L*, a* and b* of a color (D65).
fn lab(rgb: Rgb) -> [f64; 3] {
    let [r, g, b] = color(rgb.0).map(srgb_to_linear);
    let f = |t: f64| {
        if t > 216.0 / 24389.0 {
            t.cbrt()
        } else {
            (24389.0 / 27.0 * t + 16.0) / 116.0
        }
    };
    let x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047);
    let y = f(0.2126 * r + 0.7152 * g + 0.0722 * b);
    let z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

pub(crate) fn lightness(rgb: Rgb) -> f64 {
    lab(rgb)[0]
}

fn distance(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (lab(a), lab(b));
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// White or black, whichever stands out more.
fn neutral_on(background: Rgb) -> Rgb {
    let gap = |ink: Rgb| (lightness(ink) - lightness(background)).abs();
    if gap(WHITE) >= gap(BLACK) {
        WHITE
    } else {
        BLACK
    }
}

/// Colors of the sleeves: twice the same one if they have no pattern.
fn sleeves(shirt: Rgb, detail: Rgb, design: u8) -> [Rgb; 2] {
    match design {
        1..=3 | 9 | 11 => [shirt, detail],
        10 => [detail; 2],
        _ => [shirt; 2],
    }
}

/// White or black, or yellow on sleeves that have both a light and a dark color.
fn armband_on(first: Rgb, second: Rgb) -> Rgb {
    let gap = |band: Rgb| distance(band, first).min(distance(band, second));
    let neutral = if gap(WHITE) >= gap(BLACK) {
        WHITE
    } else {
        BLACK
    };
    if gap(neutral) < LEGIBLE && gap(YELLOW) > gap(neutral) {
        YELLOW
    } else {
        neutral
    }
}

impl Strip {
    pub fn of(profile: &Profile) -> Self {
        let get = |item| profile.extra(item);
        let kit = profile.kit();
        let goalkeeper = get(Extra::Role) >= 2;
        let team = [kit.primary, kit.secondary];
        let (shirt, detail, design) = if goalkeeper {
            let apart = |keeper: &Rgb| {
                let gap = |&color: &Rgb| distance(*keeper, color);
                team.iter().map(gap).fold(f64::INFINITY, f64::min)
            };
            let keepers = KEEPERS.map(Rgb);
            let best = keepers
                .iter()
                .max_by(|a, b| apart(a).total_cmp(&apart(b)))
                .copied();
            let shirt = best.unwrap_or(WHITE);
            // Shoulders in the other color, or plain.
            let design = if get(Extra::Design) % 2 == 1 { 11 } else { 0 };
            (shirt, neutral_on(shirt), design)
        } else {
            (kit.primary, kit.secondary, get(Extra::Design))
        };
        let shorts = match (goalkeeper, get(Extra::Shorts)) {
            (true, 0 | 1) => shirt,
            (true, _) => BLACK,
            (_, 0) => detail,
            (_, 1) => shirt,
            _ => neutral_on(shirt),
        };
        let socks = match (goalkeeper, get(Extra::Socks)) {
            (true, _) => shirt,
            (_, 0) => shirt,
            (_, 1) => detail,
            _ => neutral_on(shirt),
        };
        // The other color of the team, if it can be seen on this one.
        let other = |of: Rgb| {
            let color = if of == detail { shirt } else { detail };
            let gap = (lightness(color) - lightness(of)).abs();
            // The first kit stays as it was before the options.
            if gap >= LEGIBLE + 10.0 || !profile.has_extras() {
                color
            } else {
                neutral_on(of)
            }
        };
        let number = (get(Extra::Number) > 0).then(|| {
            // Collar, sleeves and shoulders are away from the number.
            let mixed =
                (1..=9).contains(&design) && (lightness(shirt) - lightness(detail)).abs() > EVEN;
            let behind: &[Rgb] = match design {
                1..=9 if !mixed => &[shirt, detail],
                _ => &[shirt],
            };
            let gap = |ink: Rgb| {
                let gaps = behind.iter().map(|&b| lightness(ink) - lightness(b));
                gaps.map(f64::abs).fold(f64::INFINITY, f64::min)
            };
            // The team's own color if it can be read, or the clearer neutral.
            let ink = if behind.len() == 1 && gap(detail) >= LEGIBLE + 10.0 {
                detail
            } else if gap(WHITE) >= gap(BLACK) {
                WHITE
            } else {
                BLACK
            };
            let back = match profile.presentation() {
                Presentation::Feminine => 25,
                _ => 28,
            };
            Number {
                value: get(Extra::Number),
                color: ink,
                patch: mixed.then_some(shirt),
                heights: [back, 12, 10],
            }
        });
        let crest = (get(Extra::Crest) > 0).then(|| {
            // The symbol stands on the color that shows it best.
            let gap = |of: Rgb| (lightness(neutral_on(of)) - lightness(of)).abs();
            let [first, second] = team;
            let colors = if gap(second) > gap(first) + 5.0 {
                [second, first]
            } else {
                team
            };
            Crest {
                outline: get(Extra::Crest),
                parts: get(Extra::CrestParts),
                symbol: get(Extra::CrestSymbol),
                colors,
                ink: neutral_on(colors[0]),
            }
        });
        Self {
            shirt,
            detail,
            shorts,
            hem: other(shorts),
            socks,
            rings: other(socks),
            design,
            sleeves: get(Extra::Sleeves),
            number,
            crest,
            armband: (get(Extra::Role) % 2 == 1).then(|| {
                let [first, second] = sleeves(shirt, detail, design);
                armband_on(first, second)
            }),
            goalkeeper,
            trousers: goalkeeper && get(Extra::Shorts) == 3,
        }
    }

    /// Difference (in L*a*b*) between the armband and the nearest color of the sleeve.
    pub fn armband_contrast(&self) -> Option<f64> {
        let band = self.armband?;
        let behind = sleeves(self.shirt, self.detail, self.design);
        Some(distance(band, behind[0]).min(distance(band, behind[1])))
    }

    /// Lightness (L*) between the number and the least different color behind it.
    pub fn contrast(&self) -> Option<f64> {
        let number = self.number?;
        let behind = match (number.patch, self.design) {
            (Some(patch), _) => vec![patch],
            (None, 1..=9) => vec![self.shirt, self.detail],
            _ => vec![self.shirt],
        };
        let gaps = behind
            .into_iter()
            .map(|b| (lightness(number.color) - lightness(b)).abs());
        gaps.min_by(f64::total_cmp)
    }
}
