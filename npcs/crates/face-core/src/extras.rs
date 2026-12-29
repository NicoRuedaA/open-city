//! Options that came after the first catalogs: later haircuts, marks, team
//! kits and street clothes. Every one is 0 on faces from before them.

use crate::feature::Feature;
use crate::profile::{Presentation, Profile, Rgb};
use crate::random::{Randomizer, hash_seed};

macro_rules! extras {
    ($($(#[$note:meta])* $name:ident $key:literal [$($value:literal),* $(,)?])+) => {
        /// An option with a list of values. 0 is what faces had before it.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Extra { $($(#[$note])* $name),+ }

        impl Extra {
            /// Every option, in the order of the codes. New ones go at the end.
            pub const ALL: &'static [Extra] = &[$(Extra::$name),+];

            /// Stable textual key.
            pub const fn key(self) -> &'static str {
                match self { $(Extra::$name => $key),+ }
            }

            /// Names of the values; none for numbers.
            pub const fn names(self) -> &'static [&'static str] {
                match self { $(Extra::$name => &[$($value),*]),+ }
            }
        }
    };
}

// The order of options and values is a frozen format: saved codes depend on it.
extras! {
    /// Number on the shirt; 0 for none.
    Number "number" []
    Sleeves "sleeves" ["short", "long", "undershirt"]
    Role "role" ["player", "captain", "goalkeeper", "goalkeeper-captain"]
    /// Pattern of the shirt.
    Design "design" ["plain", "wide-stripes", "pinstripes", "hoops", "sash", "halves", "quarters", "centre-band", "chest-band", "checks", "sleeves", "shoulders"]
    Shorts "shorts" ["second-color", "first-color", "neutral", "keeper-trousers"]
    Socks "socks" ["first-color", "second-color", "neutral"]
    /// Outline of the crest.
    Crest "crest" ["none", "shield", "round", "pointed", "square", "oval", "hexagon", "swallowtail", "diamond"]
    CrestParts "crestParts" ["plain", "halves", "quarters", "band", "sash", "stripes"]
    CrestSymbol "crestSymbol" ["star", "tower", "anchor", "tree", "sun", "waves", "mountain", "key", "crown", "wheel", "leaf", "bird", "fish", "flame", "bridge", "arrow"]
    StreetTop "streetTop" ["usual", "t-shirt", "sweatshirt", "hoodie", "shirt", "polo", "track-jacket"]
    StreetBottom "streetBottom" ["usual", "jeans", "chinos", "shorts", "slim-jeans", "joggers", "skirt", "dress"]
    StreetShoes "streetShoes" ["usual", "court", "runner", "ankle-boot", "high-top"]
    StreetColor "streetColor" ["usual", "chalk", "ink", "slate", "brick", "navy", "olive", "sand", "mist", "black", "white", "burgundy", "forest", "sky", "mustard", "rose", "lilac", "teal", "rust", "charcoal", "cream"]
    StreetPattern "streetPattern" ["plain", "stripes", "checks"]
    BottomColor "bottomColor" ["usual", "indigo", "washed-blue", "black", "khaki", "graphite", "moss", "midnight", "stone", "wine"]
    /// Haircut that takes the place of the one in [`Feature::Hair`].
    Cut "cut" ["catalog", "hair/undercut-01", "hair/fringe-01", "hair/curtains-01", "hair/curly-fade-01", "hair/long-curls-01", "hair/cornrows-01", "hair/high-top-01", "hair/mohawk-01", "hair/locs-01", "hair/locs-02", "hair/twists-01", "hair/box-braids-01", "hair/ponytail-01", "hair/ponytail-02", "hair/half-up-01", "hair/two-braids-01"]
    Sideburns "sideburns" ["cut", "short", "medium", "long"]
    /// Beard that takes the place of the one in [`Feature::Beard`].
    BeardCut "beardCut" ["catalog", "beard/soul-patch", "beard/faded", "beard/long-moustache", "beard/anchor"]
    BeardTone "beardTone" ["hair", "lighter", "darker", "redder"]
    Earrings "earrings" ["none", "stud-right", "stud-left", "studs", "ring-right", "ring-left", "rings"]
    Headband "headband" ["none", "thin", "wide"]
    Lenses "lenses" ["clear", "dark"]
    Highlights "highlights" ["none", "tips", "streaks", "fade", "grey-temples"]
    HighlightColor "highlightColor" ["blond", "platinum", "copper", "red", "blue", "pink", "green"]
    /// Thinning in the Norwood scale.
    Baldness "baldness" ["none", "norwood-3-vertex", "norwood-4", "norwood-5", "norwood-6"]
    TattooRight "tattooRight" ["none", "bands", "chevrons", "triangles", "mandala", "hexagons", "compass", "dots", "spiral", "rose", "branch", "fern", "lotus", "tree", "laurel", "swallow", "fish", "snake", "butterfly", "feather", "waves", "sun", "moon", "anchor", "mountains", "sleeve-flowers", "sleeve-geometric", "sleeve-water", "sleeve-mixed"]
    TattooLeft "tattooLeft" ["none", "bands", "chevrons", "triangles", "mandala", "hexagons", "compass", "dots", "spiral", "rose", "branch", "fern", "lotus", "tree", "laurel", "swallow", "fish", "snake", "butterfly", "feather", "waves", "sun", "moon", "anchor", "mountains", "sleeve-flowers", "sleeve-geometric", "sleeve-water", "sleeve-mixed"]
    /// On a calf: the right one with an odd value, the left one with an even one.
    TattooLeg "tattooLeg" ["none", "bands", "chevrons", "triangles", "mandala", "hexagons", "compass", "dots", "spiral", "rose", "branch", "fern", "lotus", "tree", "laurel", "swallow", "fish", "snake", "butterfly", "feather", "waves", "sun", "moon", "anchor", "mountains"]
    TattooNeck "tattooNeck" ["none", "bands", "chevrons", "triangles", "mandala", "hexagons", "compass", "dots", "spiral", "rose", "branch", "fern", "lotus", "tree", "laurel", "swallow", "fish", "snake", "butterfly", "feather", "waves", "sun", "moon", "anchor", "mountains"]
    TattooInk "tattooInk" ["black", "color"]
    ScarPlace "scarPlace" ["usual", "brow", "cheekbone", "forehead", "lip", "chin"]
    Vitiligo "vitiligo" ["none", "light", "medium", "wide"]
    /// Uniform for the street instead of clothes of their own.
    Trade "trade" ["none", "police", "nurse", "paramedic", "builder", "waiter", "courier", "street-cleaner", "mechanic", "cook", "guard"]
    /// How much of what makes a face its own is taken away (%): 100 is a face
    /// that only has its labels.
    Average "average" []
    /// How much larger the eyes are, lids and all (%).
    EyeSize "eyeSize" []
    /// From here on, measures of the face that somebody chose, instead of those
    /// that it has by chance: see [`Extra::measure`].
    FaceWidth "faceWidth" []
    FaceHeight "faceHeight" []
    ForeheadHeight "foreheadHeight" []
    JawWidth "jawWidth" []
    ChinWidth "chinWidth" []
    EyeWidth "eyeWidth" []
    EyeOpening "eyeOpening" []
    EyeDepth "eyeDepth" []
    CanthalTilt "canthalTilt" []
    BrowHeight "browHeight" []
    NoseLength "noseLength" []
    NoseWidth "noseWidth" []
    NoseProjection "noseProjection" []
    BridgeHeight "bridgeHeight" []
    MouthWidth "mouthWidth" []
    LipThickness "lipThickness" []
    MouthCornerLift "mouthCornerLift" []
    EarHeight "earHeight" []
    EarProjection "earProjection" []
}

const COUNT: usize = Extra::ALL.len();
/// Highest number on a shirt.
const MOST: u8 = 99;
/// Most that eyes grow (%).
const LARGEST_EYES: u8 = 40;
/// Steps of a measure from the average to either end, of a tenth of a standard
/// deviation.
const STEPS: u8 = 19;

impl Extra {
    /// How many values it has.
    pub const fn count(self) -> u8 {
        match self {
            Self::Number => MOST + 1,
            Self::Average => 100 + 1,
            Self::EyeSize => LARGEST_EYES + 1,
            _ if self.is_measure() => 2 * STEPS + 2,
            _ => self.names().len() as u8,
        }
    }

    /// Whether it is a measure of the face.
    pub const fn is_measure(self) -> bool {
        self as usize >= Self::FaceWidth as usize
    }

    /// The measures of the face.
    pub fn measures() -> &'static [Self] {
        &Self::ALL[Self::FaceWidth as usize..]
    }

    /// What a value of a measure means, in standard deviations from the average
    /// face: from -1.9 to 1.9. `None` for 0, which leaves it to chance, and for
    /// the other options.
    pub fn measure(self, value: u8) -> Option<f64> {
        let steps = f64::from(value) - f64::from(STEPS + 1);
        (self.is_measure() && value != 0).then_some(steps / 10.0)
    }

    /// The value of a measure for some standard deviations from the average.
    pub fn of_measure(deviations: f64) -> u8 {
        let most = f64::from(STEPS);
        ((deviations * 10.0).round().clamp(-most, most) + most + 1.0) as u8
    }

    /// Places for a tattoo.
    pub const TATTOOS: [Self; 4] = [
        Self::TattooRight,
        Self::TattooLeft,
        Self::TattooLeg,
        Self::TattooNeck,
    ];

    /// Whether it goes with the presentation, and changes with it. Marks and
    /// the team stay.
    pub(crate) const fn is_styling(self) -> bool {
        matches!(
            self,
            Self::Cut
                | Self::Sideburns
                | Self::BeardCut
                | Self::BeardTone
                | Self::Earrings
                | Self::Headband
                | Self::Highlights
                | Self::HighlightColor
                | Self::Baldness
                | Self::StreetTop
                | Self::StreetBottom
                | Self::BottomColor
        )
    }

    /// Name of a value, for lists.
    pub fn label(self, value: u8) -> String {
        if let Some(deviations) = self.measure(value) {
            return format!("{deviations:+.1}");
        }
        match self.names().get(usize::from(value)) {
            Some(name) => (*name).to_owned(),
            None if value == 0 => "none".to_owned(),
            None => value.to_string(),
        }
    }
}

/// The values of every [`Extra`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Extras([u8; COUNT]);

impl Extras {
    pub const NEUTRAL: Self = Self([0; COUNT]);

    pub fn get(&self, item: Extra) -> u8 {
        self.0[item as usize]
    }

    /// Set a value, clamped to the last valid one.
    pub fn set(&mut self, item: Extra, value: u8) {
        self.0[item as usize] = value.min(item.count() - 1);
    }

    /// Two hexadecimal digits per option, without the last ones that are 0:
    /// options added later leave the codes from before them as they are.
    pub fn encode(&self) -> String {
        let used = (0..COUNT).rev().find(|&index| self.0[index] != 0);
        let used = used.map_or(1, |index| index + 1);
        let values = &self.0[..used];
        values.iter().map(|value| format!("{value:02x}")).collect()
    }

    pub fn decode(text: &str) -> Option<Self> {
        let count = text.len() / 2;
        let complete = text.len().is_multiple_of(2) && (1..=COUNT).contains(&count);
        if !complete || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let mut extras = Self::NEUTRAL;
        for (&item, index) in Extra::ALL.iter().zip(0..count) {
            let value = u8::from_str_radix(&text[index * 2..][..2], 16).ok()?;
            if value >= item.count() {
                return None;
            }
            extras.0[index] = value;
        }
        Some(extras)
    }
}

/// Haircuts of the first catalog, before those of [`Extra::Cut`].
pub(crate) const CATALOG: u8 = 16;

/// How usual each haircut is for men and for women, and how much more on dark
/// skin than on fair skin (1 is the same).
const CUTS: [[f64; 3]; 32] = [
    [1.0, 0.4, 1.0],
    [1.0, 0.3, 1.0],
    [1.0, 0.1, 1.0],
    [1.0, 0.3, 0.6],
    [0.9, 0.8, 0.5],
    [0.35, 1.3, 0.6],
    [1.0, 1.2, 1.4],
    [0.4, 1.3, 0.6],
    [0.45, 1.3, 0.6],
    [1.0, 0.15, 0.8],
    [0.9, 1.0, 1.7],
    [0.7, 1.2, 0.9],
    [1.0, 1.0, 1.8],
    [1.0, 0.5, 0.5],
    [0.9, 0.3, 0.5],
    [0.6, 1.3, 0.6],
    [1.0, 0.5, 0.6],
    [0.8, 1.1, 0.5],
    [1.0, 0.5, 0.5],
    [1.0, 0.2, 1.5],
    [0.8, 1.2, 1.2],
    [1.0, 0.8, 1.7],
    [1.0, 0.1, 1.9],
    [0.9, 0.2, 1.0],
    [1.0, 0.6, 1.8],
    [0.9, 0.9, 1.7],
    [1.0, 0.8, 1.8],
    [0.8, 1.1, 1.8],
    [0.35, 1.3, 0.9],
    [0.6, 1.3, 0.8],
    [0.7, 1.1, 0.7],
    [0.35, 1.1, 0.8],
];

/// Cuts that a hat does not fit over.
pub(crate) fn too_high_for_hats(cut: u32) -> bool {
    matches!(cut, 11 | 12 | 22 | 23 | 25 | 28 | 30)
}

/// Kit colors of new players: the first eight are those of older ones.
const KITS: [(u32, u32); 24] = [
    (0xb91c1c, 0xf8fafc),
    (0x1d4ed8, 0xfacc15),
    (0x166534, 0xf8fafc),
    (0x7e22ce, 0xf8fafc),
    (0x111827, 0xf97316),
    (0xf8fafc, 0x111827),
    (0x0f766e, 0xfacc15),
    (0xbe123c, 0x0f172a),
    (0x7dd3fc, 0xf8fafc),
    (0xfacc15, 0x14532d),
    (0xf97316, 0x1e293b),
    (0x7f1d1d, 0x93c5fd),
    (0x0f172a, 0xfacc15),
    (0xf8fafc, 0xb91c1c),
    (0xf8fafc, 0x1d4ed8),
    (0x1e3a8a, 0xf8fafc),
    (0x15803d, 0x111827),
    (0xdb2777, 0x111827),
    (0x111827, 0xf8fafc),
    (0xb91c1c, 0x1e3a8a),
    (0x0369a1, 0xb91c1c),
    (0x4d7c0f, 0xf8fafc),
    (0xe2e8f0, 0x7e22ce),
    (0x78350f, 0xfde68a),
];

/// Kit colors and options of a team, which all its players share.
pub(crate) fn team_look(seed: u32) -> ((Rgb, Rgb), [(Extra, u8); 6]) {
    let mut random = Randomizer::new(hash_seed(&format!("{seed}:team")));
    let (primary, secondary) = KITS[random.below(KITS.len() as u32) as usize];
    // One in four shirts is plain.
    let design = match random.chance(0.25) {
        true => 0,
        false => 1 + random.below(u32::from(Extra::Design.count()) - 1) as u8,
    };
    let mut pick = |item: Extra, first: u32| {
        // Long trousers are only for goalkeepers.
        let count = match item {
            Extra::Shorts => 3,
            _ => u32::from(item.count()),
        } - first;
        (item, (first + random.below(count)) as u8)
    };
    let look = [
        (Extra::Design, design),
        pick(Extra::Shorts, 0),
        pick(Extra::Socks, 0),
        pick(Extra::Crest, 1),
        pick(Extra::CrestParts, 0),
        pick(Extra::CrestSymbol, 0),
    ];
    ((Rgb(primary), Rgb(secondary)), look)
}

/// Whether a goalkeeper prefers long trousers ("Goalkeepers may wear tracksuit
/// bottoms", Laws of the Game, Law 4).
pub(crate) fn long_trousers(seed: u32) -> bool {
    Randomizer::new(hash_seed(&format!("{seed}:extra:trousers"))).chance(0.2)
}

/// Haircut (up to 31) that goes with a face; `fits` says how usual it is at its
/// age.
pub(crate) fn natural_cut(
    profile: &Profile,
    random: &mut Randomizer,
    fits: impl Fn(u32) -> f64,
) -> u32 {
    let dark = profile.get(Feature::Skin) >= 4;
    let choices: Vec<(u32, f64)> = (0..)
        .zip(CUTS)
        .map(|(cut, [men, women, on_dark])| {
            let usual = match profile.presentation() {
                Presentation::Masculine => men,
                Presentation::Feminine => women,
                Presentation::Neutral => (men + women) / 2.0,
            };
            let usual = usual * if dark { on_dark } else { 2.0 - on_dark };
            (cut, usual * fits(cut))
        })
        .collect();
    random.weighted(&choices)
}

/// Chance that a man has lost hair at the crown: grades IV to VI.
/// 12.9 % from 30 years on (Krupa Shankar et al., 2009), and 1.4 % before
/// (Salman et al., 2017).
fn baldness_chance(profile: &Profile) -> f64 {
    let share = match profile.presentation() {
        Presentation::Masculine => 1.0,
        Presentation::Feminine => 0.0,
        Presentation::Neutral => 0.5,
    };
    let usual = match profile.age() {
        ..18 => 0.0,
        18..30 => 0.014,
        30.. => 0.129,
    };
    // Shaved heads show none.
    let visible = if profile.age() > 42 { 0.78 } else { 0.96 };
    share * usual / visible
}

/// Everything that a new player gets on top of the older traits.
pub(crate) fn natural_extras(profile: &Profile) -> NaturalExtras {
    let seed = profile.seed();
    let stream = |item: Extra| Randomizer::new(hash_seed(&format!("{seed}:extra:{}", item.key())));
    let age = profile.age();
    let adult = age >= 18;
    let (feminine, masculine) = (
        profile.presentation() == Presentation::Feminine,
        profile.presentation() == Presentation::Masculine,
    );
    let bearded = profile.get(Feature::Beard) != 0;
    let mut extras = Extras::NEUTRAL;

    // Hair.
    let visible = profile.get(Feature::HairVisible) == 1;
    let mut cut = natural_cut(profile, &mut stream(Extra::Cut), |_| 1.0);
    let mut random = stream(Extra::Baldness);
    if visible && random.chance(baldness_chance(profile)) {
        let grade = random.weighted(&[(2, 0.5), (3, 0.3), (4, 0.2)]);
        extras.set(Extra::Baldness, grade as u8);
        // Short cuts: long ones are combed from places without hair.
        cut = random.weighted(&[(0, 0.45), (2, 0.35), (1, 0.2)]);
    }
    let bald = extras.get(Extra::Baldness) != 0;
    if cut >= u32::from(CATALOG) {
        extras.set(Extra::Cut, cut as u8 - CATALOG + 1);
    }
    let mut random = stream(Extra::Highlights);
    if random.chance(0.08) && visible && !bald && cut != 0 {
        let kind = if age > 40 { 4 } else { 1 + random.below(3) };
        extras.set(Extra::Highlights, kind as u8);
        let colors = [
            (0, 0.42),
            (1, 0.2),
            (2, 0.16),
            (3, 0.08),
            (4, 0.06),
            (5, 0.05),
            (6, 0.03),
        ];
        if kind != 4 {
            extras.set(Extra::HighlightColor, random.weighted(&colors) as u8);
        }
    }
    let mut random = stream(Extra::Sideburns);
    if visible && !feminine && random.chance(if masculine { 0.55 } else { 0.25 }) {
        extras.set(Extra::Sideburns, 1 + random.below(3) as u8);
    }

    // Beard.
    let mut random = stream(Extra::BeardCut);
    if bearded && adult && random.chance(0.33) {
        extras.set(Extra::BeardCut, 1 + random.below(4) as u8);
    }
    let mut random = stream(Extra::BeardTone);
    if bearded && random.chance(0.45) {
        extras.set(Extra::BeardTone, 1 + random.below(3) as u8);
    }

    // Marks. Visible tattoos: 34 % of professional players, and among them
    // arms 99 %, legs 18.5 %, neck 12 %, black ink 83 % (Kluger and Ahava, 2021).
    let mut random = stream(Extra::TattooRight);
    if adult && random.chance(0.34) {
        let arm = |random: &mut Randomizer| {
            if random.chance(0.3) {
                25 + random.below(4) as u8
            } else {
                1 + random.below(24) as u8
            }
        };
        let arms = random.chance(0.99);
        let which = random.next_f64();
        let (right, left) = (arm(&mut random), arm(&mut random));
        if arms && which < 0.7 {
            extras.set(Extra::TattooRight, right);
        }
        if arms && which > 0.4 {
            extras.set(Extra::TattooLeft, left);
        }
        if random.chance(0.185) || !arms {
            extras.set(Extra::TattooLeg, 1 + random.below(24) as u8);
        }
        if random.chance(0.12) {
            extras.set(Extra::TattooNeck, 1 + random.below(24) as u8);
        }
        extras.set(Extra::TattooInk, random.chance(0.17).into());
    }
    // 0.67 % of adults (Akl et al., 2024).
    let mut random = stream(Extra::Vitiligo);
    if random.chance(0.0067) {
        extras.set(Extra::Vitiligo, 1 + random.below(3) as u8);
    }
    if profile.get(Feature::Scar) == 1 {
        let place = 1 + stream(Extra::ScarPlace).below(5) as u8;
        extras.set(Extra::ScarPlace, place);
    }

    // Accessories.
    let mut random = stream(Extra::Earrings);
    let chance = match profile.presentation() {
        Presentation::Masculine => 0.09,
        Presentation::Feminine => 0.17,
        Presentation::Neutral => 0.1,
    };
    if random.chance(chance) {
        let pair = random.chance(if feminine { 0.9 } else { 0.45 });
        let one = 1 + random.below(2) as u8;
        let kind = 3 * random.below(2) as u8;
        extras.set(Extra::Earrings, kind + if pair { 3 } else { one });
    }
    let mut headwear = profile.get(Feature::Headwear);
    if visible && too_high_for_hats(cut) {
        headwear = 0;
    }
    let mut random = stream(Extra::Headband);
    if headwear == 0 && visible && !bald && random.chance(0.046) {
        extras.set(Extra::Headband, 1 + random.below(2) as u8);
    }
    extras.set(Extra::Lenses, stream(Extra::Lenses).chance(0.06).into());

    // Team and place in it.
    let (colors, look) = team_look(seed);
    for (item, value) in look {
        extras.set(item, value);
    }
    let mut random = stream(Extra::Role);
    let role = random.weighted(&[(0, 0.88), (1, 0.04), (2, 0.08)]) as u8;
    extras.set(Extra::Role, role);
    if role >= 2 && long_trousers(seed) {
        extras.set(Extra::Shorts, 3);
    }
    let mut random = stream(Extra::Number);
    let number = match role {
        // Number 1 is for goalkeepers only (UEFA Equipment Regulations, 10).
        2 => [1, 1, 1, 12, 13, 25, 30, 40][random.below(8) as usize],
        _ if random.chance(0.7) => 2 + random.below(22) as u8,
        _ => 24 + random.below(76) as u8,
    };
    extras.set(Extra::Number, number);
    let mut random = stream(Extra::Sleeves);
    if random.chance(0.25) {
        extras.set(Extra::Sleeves, 1 + random.below(2) as u8);
    }

    // Street clothes.
    let mut random = stream(Extra::StreetTop);
    extras.set(Extra::StreetTop, 1 + random.below(6) as u8);
    let mut random = stream(Extra::StreetBottom);
    let bottom = if feminine && random.chance(0.25) {
        6 + random.below(2)
    } else {
        1 + random.below(5)
    };
    extras.set(Extra::StreetBottom, bottom as u8);
    let mut random = stream(Extra::StreetShoes);
    extras.set(Extra::StreetShoes, 1 + random.below(4) as u8);
    let mut random = stream(Extra::StreetColor);
    extras.set(Extra::StreetColor, 1 + random.below(20) as u8);
    let mut random = stream(Extra::StreetPattern);
    if random.chance(0.3) {
        extras.set(Extra::StreetPattern, 1 + random.below(2) as u8);
    }
    let mut random = stream(Extra::BottomColor);
    let colors_below = match bottom {
        // Denim is blue or black.
        1 | 4 => 1 + random.below(3),
        _ => 3 + random.below(7),
    };
    extras.set(Extra::BottomColor, colors_below as u8);

    let natural = NaturalExtras {
        extras,
        // Codes of new players keep a catalog value even when it is not used.
        hair: if cut < u32::from(CATALOG) { cut } else { 0 },
        headwear,
        colors,
    };
    if profile.is_citizen() {
        crate::citizen::adapt(profile, natural)
    } else {
        natural
    }
}

pub(crate) struct NaturalExtras {
    pub extras: Extras,
    pub hair: u32,
    pub headwear: u32,
    pub colors: (Rgb, Rgb),
}
