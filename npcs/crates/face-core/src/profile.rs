use std::ops::RangeInclusive;

use crate::casual::Casual;
use crate::extras::{Extra, Extras, natural_extras};
use crate::feature::{Domain, Feature};
use crate::growth::{ADULT, CITIZEN_AGES};
use crate::physique::{Measure, Physique};
use crate::random::{Randomizer, hash_seed};
use crate::variation::{Trait, Variation, natural_values};

pub const MIN_AGE: u8 = 16;
pub const MAX_AGE: u8 = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Presentation {
    Masculine,
    Feminine,
    #[default]
    Neutral,
}

impl Presentation {
    fn key(self) -> &'static str {
        match self {
            Self::Masculine => "masculine",
            Self::Feminine => "feminine",
            Self::Neutral => "neutral",
        }
    }
}

/// 8-bit sRGB color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub u32);

impl Rgb {
    pub const fn channels(self) -> [u8; 3] {
        [(self.0 >> 16) as u8, (self.0 >> 8) as u8, self.0 as u8]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Kit {
    pub primary: Rgb,
    pub secondary: Rgb,
}

const KITS: [(u32, u32); 8] = [
    (0xb91c1c, 0xf8fafc),
    (0x1d4ed8, 0xfacc15),
    (0x166534, 0xf8fafc),
    (0x7e22ce, 0xf8fafc),
    (0x111827, 0xf97316),
    (0xf8fafc, 0x111827),
    (0x0f766e, 0xfacc15),
    (0xbe123c, 0x0f172a),
];

/// What a face with traits kept from the version of the program that made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Edition {
    /// `SF3`: only the first shapes of the head model.
    First,
    /// `SF4`: every shape of the head model.
    Broad,
    /// `SF6`: also the usual build of a football player.
    Athletic,
    /// `SF8`: people of any age, with the build of the whole population.
    Citizen,
}

impl Edition {
    /// Number in the code.
    pub(crate) const fn version(self) -> u8 {
        match self {
            Self::First => 3,
            Self::Broad => 4,
            Self::Athletic => 6,
            Self::Citizen => 8,
        }
    }
}

/// Complete, always-canonical description of one player's face.
///
/// Every constructor and edit re-applies the compatibility rules, so equal
/// faces always compare equal and produce the same code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Profile {
    pub(crate) seed: u32,
    pub(crate) identity: u32,
    pub(crate) appearance: u32,
    pub(crate) age: u8,
    pub(crate) presentation: Presentation,
    pub(crate) kit: Kit,
    /// `None` for classic faces, which look like those of the original project.
    pub(crate) variation: Option<Variation>,
    /// The version that made a face with traits.
    pub(crate) edition: Edition,
    /// `None` for the body that goes with the rest.
    pub(crate) physique: Option<Physique>,
    /// `None` when every [`Extra`] is 0, as on faces from before them.
    pub(crate) extras: Option<Extras>,
}

impl Profile {
    /// Generate a face. Ages outside 16..=60 are clamped.
    pub fn new(seed: u32, age: u8, presentation: Presentation) -> Self {
        let mut face = Self::classic(seed, age, presentation);
        face.variation = Some(Variation::random(&face));
        face.edition = Edition::Athletic;
        for (feature, value) in natural_values(&face) {
            face.write(feature, value);
        }
        face.dress_up(None);
        face.canonical()
    }

    /// Someone in the streets of a Spanish town: age, sex and complexion are as
    /// usual as in its population.
    pub fn someone(seed: u32) -> Self {
        let (age, presentation) = crate::population::someone(seed);
        Self::citizen(seed, age, presentation)
    }

    /// Someone of a town instead of a player, from 6 to 85 years. The clothes
    /// for them are those for the street. Ages out of [`CITIZEN_AGES`] are
    /// clamped.
    pub fn citizen(seed: u32, age: u8, presentation: Presentation) -> Self {
        let mut face = Self::classic(seed, age, presentation);
        face.edition = Edition::Citizen;
        face.age = age.clamp(*CITIZEN_AGES.start(), *CITIZEN_AGES.end());
        let (skin, colors) = crate::population::complexion(&face);
        face.identity = Feature::Skin.store(face.identity, skin);
        face.variation = Some(Variation::random(&face));
        for (feature, value) in natural_values(&face) {
            face.write(feature, value);
        }
        for (feature, value) in colors.into_iter().flatten() {
            face.write(feature, value);
        }
        face.settle_down();
        face.dress_up(None);
        face.canonical().in_own_colors()
    }

    /// The shirt of portraits in the color of the clothes for the street.
    fn in_own_colors(mut self) -> Self {
        if let Some(casual) = Casual::of(&self) {
            self.kit = Kit {
                primary: casual.color,
                secondary: casual.color,
            };
        }
        self
    }

    /// What depends on the age of citizens, and does not of players.
    fn settle_down(&mut self) {
        let stream =
            |name: &str| Randomizer::new(hash_seed(&format!("{}:citizen:{name}", self.seed)));
        let feminine = self.presentation == Presentation::Feminine;
        let hair = match self.age {
            _ if feminine => 0.995,
            ..ADULT => 0.99,
            ADULT..43 => 0.95,
            _ => 0.88,
        };
        let hair = stream("hair").chance(hair);
        let older = f64::from(self.age.saturating_sub(25));
        let glasses = stream("glasses").chance(0.1 + 0.006 * older);
        self.write(Feature::HairVisible, hair.into());
        self.write(Feature::Glasses, glasses.into());
    }

    /// Take the usual [`Extra`]s of this face, except those to `keep`.
    fn dress_up(&mut self, keep: Option<Extras>) {
        let natural = natural_extras(self);
        self.write(Feature::Hair, natural.hair);
        self.write(Feature::Headwear, natural.headwear);
        let mut extras = natural.extras;
        match keep {
            Some(old) => {
                for &item in Extra::ALL.iter().filter(|item| !item.is_styling()) {
                    extras.set(item, old.get(item));
                }
            }
            None => {
                let (primary, secondary) = natural.colors;
                self.kit = Kit { primary, secondary };
            }
        }
        self.extras = Some(extras);
    }

    /// Generate the face that the original project gives, without the
    /// continuous [`Trait`]s.
    pub fn classic(seed: u32, age: u8, presentation: Presentation) -> Self {
        let age = age.clamp(MIN_AGE, MAX_AGE);
        let kit = Randomizer::for_feature(seed, "profile", "kit").below(KITS.len() as u32);
        let (primary, secondary) = KITS[kit as usize];
        Self {
            seed,
            identity: random_identity(seed),
            appearance: random_appearance(seed, age, presentation),
            age,
            presentation,
            kit: Kit {
                primary: Rgb(primary),
                secondary: Rgb(secondary),
            },
            variation: None,
            edition: Edition::First,
            physique: None,
            extras: None,
        }
        .canonical()
    }

    /// Generate a face from any text, such as a player's name.
    pub fn from_text(seed: &str, age: u8, presentation: Presentation) -> Self {
        Self::new(hash_seed(seed), age, presentation)
    }

    /// Add believable [`Trait`]s to a classic face, which keeps its head shape.
    /// Other faces stay the same.
    #[must_use]
    pub fn enriched(self) -> Self {
        match self.variation {
            Some(_) => self,
            None => self.varied(Variation::random(&self)),
        }
    }

    /// Give a classic face its first traits.
    fn varied(mut self, variation: Variation) -> Self {
        self.variation = Some(variation);
        // Old codes can have anything where the hat goes.
        self.write(Feature::Headwear, 0);
        self
    }

    /// Levels of the continuous traits; `None` for classic faces.
    pub fn variation(&self) -> Option<&Variation> {
        self.variation.as_ref()
    }

    /// Set a continuous trait. A classic face gets the neutral levels of the others.
    #[must_use]
    pub fn with_trait(mut self, item: Trait, level: u8) -> Self {
        match self.variation {
            Some(variation) => {
                self.variation = Some(variation.with(item, level));
                self
            }
            None => self.varied(Variation::NEUTRAL.with(item, level)),
        }
    }

    /// Value of an option; 0 on faces from before them.
    pub fn extra(&self, item: Extra) -> u8 {
        self.extras.map_or(0, |extras| extras.get(item))
    }

    /// The same player without what is not worn in a match: jewels (Law 4 of
    /// the game), sunglasses, and hats other than a goalkeeper's cap.
    pub fn on_the_pitch(&self) -> Self {
        let mut face = *self;
        if let Some(extras) = &mut face.extras {
            extras.set(Extra::Earrings, 0);
            extras.set(Extra::Lenses, 0);
            let keeper = extras.get(Extra::Role) >= 2;
            let allowed = if keeper { 1..=2 } else { 0..=0 };
            if !allowed.contains(&face.get(Feature::Headwear)) {
                face.write(Feature::Headwear, 0);
            }
        }
        face
    }

    /// Whether it uses any [`Extra`]. Faces without them are drawn as before.
    pub fn has_extras(&self) -> bool {
        self.extras.is_some()
    }

    /// In the uniform of a trade, a value of [`Extra::Trade`], with the hat that
    /// goes with it. Minors have none.
    #[must_use]
    pub fn working_as(self, trade: u8) -> Self {
        let face = self.with_extra(Extra::Trade, trade);
        let hat = crate::citizen::trade_hat(face.extra(Extra::Trade), face.seed);
        face.with(Feature::Headwear, hat).in_own_colors()
    }

    /// Set an option, clamped to its last valid value. A classic face also
    /// gets neutral traits; others keep everything else.
    #[must_use]
    pub fn with_extra(self, item: Extra, value: u8) -> Self {
        let mut face = match self.variation {
            Some(_) => self,
            None => self.varied(Variation::NEUTRAL),
        };
        let mut extras = face.extras.unwrap_or(Extras::NEUTRAL);
        extras.set(item, value);
        face.extras = Some(extras);
        face.canonical()
    }

    /// Haircut among all of them: those of [`Feature::Hair`], and then those
    /// of [`Extra::Cut`]. `None` for shaved heads.
    pub fn haircut(&self) -> Option<usize> {
        let first = Feature::Hair.assets().len();
        (self.get(Feature::HairVisible) == 1).then(|| match self.extra(Extra::Cut) {
            0 => self.get(Feature::Hair) as usize,
            cut => first + usize::from(cut) - 1,
        })
    }

    /// Asset name of the haircut, such as `hair/locs-01`; `None` for shaved heads.
    pub fn haircut_name(&self) -> Option<&'static str> {
        let catalog = Feature::Hair.assets().iter();
        let all = catalog.chain(&Extra::Cut.names()[1..]);
        self.haircut().and_then(|cut| all.copied().nth(cut))
    }

    /// Whether an option does something on this player: a tattoo does not
    /// before 18, nor a haircut on a shaved head.
    pub fn is_extra_active(&self, item: Extra) -> bool {
        self.with_extra(item, 1).extra(item) == 1
    }

    /// Beard among all of them: those of [`Feature::Beard`], and then those of
    /// [`Extra::BeardCut`].
    pub fn beard_cut(&self) -> usize {
        let first = Feature::Beard.assets().len();
        match self.extra(Extra::BeardCut) {
            0 => self.get(Feature::Beard) as usize,
            cut => first + usize::from(cut) - 1,
        }
    }

    /// Size and build of the body.
    pub fn physique(&self) -> Physique {
        self.physique.unwrap_or_else(|| Physique::of(self))
    }

    /// Choose the body, which the code then keeps (`SF5`). The face stays the same.
    #[must_use]
    pub fn with_physique(mut self, physique: Physique) -> Self {
        self.physique = Some(physique);
        self.canonical()
    }

    /// Whether the body was chosen instead of the one that goes with the rest.
    pub fn has_own_physique(&self) -> bool {
        self.physique.is_some()
    }

    /// Back to the body that goes with the rest.
    #[must_use]
    pub fn with_usual_physique(mut self) -> Self {
        self.physique = None;
        self
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    pub fn age(&self) -> u8 {
        self.age
    }

    /// Ages that this one can have: players from 16 to 60, others from 6 to 85.
    pub fn ages(&self) -> RangeInclusive<u8> {
        match self.edition {
            Edition::Citizen => CITIZEN_AGES,
            _ => MIN_AGE..=MAX_AGE,
        }
    }

    /// Whether it is under 18.
    pub fn is_minor(&self) -> bool {
        self.age < ADULT
    }

    /// How much of its head is still that of a child: 1 at 10 years, 0 for
    /// adults and for players.
    pub fn childhood(&self) -> f64 {
        match self.edition {
            Edition::Citizen => crate::growth::childhood(self.age, self.presentation),
            _ => 0.0,
        }
    }

    /// How much men and women differ at this age, 0 to 1.
    pub fn maturity(&self) -> f64 {
        match self.edition {
            Edition::Citizen => crate::growth::maturity(self.age, self.presentation),
            _ => 1.0,
        }
    }

    /// Years after 24 or so, 1 at 60; citizens go on from there.
    pub(crate) fn years_since(&self, start: f64, span: f64) -> f64 {
        let most = if self.is_citizen() { 1.5 } else { 1.0 };
        ((f64::from(self.age) - start) / span).clamp(0.0, most)
    }

    /// How much of the way from the body of an adult to that of a child of 10
    /// years it is; smaller children are beyond that.
    pub fn young_body(&self) -> f64 {
        match self.edition {
            Edition::Citizen => crate::growth::young_body(self.age, self.presentation),
            _ => 0.0,
        }
    }

    /// Mean stature (cm) of people like this one.
    pub fn usual_height(&self) -> f64 {
        crate::growth::stature(self.age, self.presentation).0
    }

    /// Breadth of the head compared with the same person at 18.
    pub fn head_growth(&self) -> f64 {
        match self.edition {
            Edition::Citizen => crate::growth::head_breadth(self.age),
            _ => 1.0,
        }
    }

    /// Whether it comes from [`Self::citizen`] instead of being a player.
    pub fn is_citizen(&self) -> bool {
        self.edition == Edition::Citizen
    }

    pub fn presentation(&self) -> Presentation {
        self.presentation
    }

    pub fn kit(&self) -> Kit {
        self.kit
    }

    /// Permanent traits, packed.
    pub fn identity_bits(&self) -> u32 {
        self.identity
    }

    /// Styling and marks, packed.
    pub fn appearance_bits(&self) -> u32 {
        self.appearance
    }

    pub fn get(&self, feature: Feature) -> u32 {
        if !self.has(feature) {
            return 0;
        }
        feature.read(match feature.spec().domain {
            Domain::Identity => self.identity,
            Domain::Appearance => self.appearance,
        })
    }

    /// Classic faces have no hats: the original does not use those bits and
    /// keeps them in its codes.
    fn has(&self, feature: Feature) -> bool {
        self.variation.is_some() || feature != Feature::Headwear
    }

    /// Stable logical asset id of the selected value.
    pub fn asset(&self, feature: Feature) -> &'static str {
        feature.assets()[self.get(feature) as usize]
    }

    /// Asset ids that this face can choose from, one per value.
    pub fn choices(&self, feature: Feature) -> &'static [&'static str] {
        match self.variation {
            Some(_) => feature.assets(),
            None => &feature.assets()[..feature.classic_count() as usize],
        }
    }

    fn count(&self, feature: Feature) -> u32 {
        self.choices(feature).len() as u32
    }

    /// Whether the feature has any effect on this face.
    pub fn is_active(&self, feature: Feature) -> bool {
        let hair = self.get(Feature::HairVisible) == 1;
        match feature {
            Feature::Hair => hair,
            // A bald player's beard still needs a color.
            Feature::HairColor => hair || self.beard_cut() != 0,
            _ => true,
        }
    }

    /// Select a value, clamped to the last valid one.
    #[must_use]
    pub fn with(mut self, feature: Feature, value: u32) -> Self {
        self.write(feature, value);
        // A cut from the catalog replaces a later one.
        if let Some(extras) = &mut self.extras {
            match feature {
                Feature::Hair => extras.set(Extra::Cut, 0),
                Feature::Beard => extras.set(Extra::BeardCut, 0),
                _ => {}
            }
        }
        self.canonical()
    }

    /// Step through a feature's values, wrapping at both ends.
    #[must_use]
    pub fn cycled(self, feature: Feature, delta: i32) -> Self {
        let value = i64::from(self.get(feature)) + i64::from(delta);
        self.with(
            feature,
            value.rem_euclid(i64::from(self.count(feature))) as u32,
        )
    }

    /// Change age only; those out of [`Self::ages`] are clamped.
    #[must_use]
    pub fn with_age(mut self, age: u8) -> Self {
        self.age = age;
        self.canonical()
    }

    /// Change presentation and regenerate the styling to match.
    #[must_use]
    pub fn with_presentation(mut self, presentation: Presentation) -> Self {
        self.presentation = presentation;
        self.appearance = random_appearance(self.seed, self.age, presentation);
        if self.variation.is_some() {
            for (feature, value) in natural_values(&self) {
                if feature.spec().domain == Domain::Appearance {
                    self.write(feature, value);
                }
            }
            if self.is_citizen() {
                self.settle_down();
            }
        }
        if self.extras.is_some() {
            self.dress_up(self.extras);
        }
        self.canonical()
    }

    #[must_use]
    pub fn with_kit(mut self, kit: Kit) -> Self {
        self.kit = kit;
        self
    }

    fn write(&mut self, feature: Feature, value: u32) {
        if !self.has(feature) {
            return;
        }
        let value = value.min(self.count(feature) - 1);
        let word = match feature.spec().domain {
            Domain::Identity => &mut self.identity,
            Domain::Appearance => &mut self.appearance,
        };
        *word = feature.store(*word, value);
    }

    pub(crate) fn canonical(mut self) -> Self {
        let ages = self.ages();
        self.age = self.age.clamp(*ages.start(), *ages.end());
        for &feature in Feature::ALL {
            let raw = self.get(feature);
            let count = self.count(feature);
            if raw >= count {
                self.write(feature, raw * count / (feature.mask() + 1));
            }
        }
        if self.age < ADULT {
            let most = if self.age < MIN_AGE { 0 } else { 2 };
            self.write(Feature::Beard, self.get(Feature::Beard).min(most));
        }
        if let Some(body) = self.physique {
            // Only children are smaller than that.
            let least = if self.age < MIN_AGE { 0 } else { 140 };
            let height = body.get(Measure::Height).max(least);
            self.physique = Some(body.with(Measure::Height, height));
        }
        if let Some(mut extras) = self.extras {
            let shaved = self.get(Feature::HairVisible) == 0;
            let off = |item: Extra, extras: &Extras| match item {
                // Shaved heads have no cut; nobody has tattoos or a trade
                // before 18.
                Extra::Cut | Extra::Highlights => shaved,
                Extra::Baldness | Extra::Sideburns => shaved || self.age < MIN_AGE,
                Extra::HighlightColor => matches!(extras.get(Extra::Highlights), 0 | 4),
                Extra::TattooRight
                | Extra::TattooLeft
                | Extra::TattooLeg
                | Extra::TattooNeck
                | Extra::Trade => self.age < ADULT,
                Extra::TattooInk => Extra::TATTOOS.iter().all(|&item| extras.get(item) == 0),
                Extra::BeardCut => self.age < ADULT,
                Extra::ScarPlace => self.get(Feature::Scar) == 0,
                Extra::CrestParts | Extra::CrestSymbol => extras.get(Extra::Crest) == 0,
                _ => false,
            };
            for &item in Extra::ALL {
                if off(item, &extras) {
                    extras.set(item, 0);
                }
            }
            if extras.get(Extra::Cut) != 0 {
                self.write(Feature::Hair, 0);
            }
            self.extras = (extras != Extras::NEUTRAL).then_some(extras);
        }
        for feature in [Feature::Hair, Feature::HairColor] {
            if !self.is_active(feature) {
                self.write(feature, 0);
            }
        }
        self
    }
}

pub(crate) fn random_identity(seed: u32) -> u32 {
    Feature::ALL
        .iter()
        .filter(|feature| feature.spec().domain == Domain::Identity)
        .fold(0, |bits, &feature| {
            let mut random = Randomizer::for_feature(seed, "identity", feature.key());
            let mut value = random.below(feature.classic_count());
            if feature == Feature::Freckles {
                // Second draw from the same stream: part of the frozen sequence.
                value = random.chance(0.24).into();
            }
            feature.write(bits, value)
        })
}

pub(crate) fn random_appearance(seed: u32, age: u8, presentation: Presentation) -> u32 {
    use Presentation::{Feminine, Masculine, Neutral};

    let age = age.clamp(MIN_AGE, MAX_AGE);
    let stream = |feature: Feature| Randomizer::for_feature(seed, "appearance", feature.key());
    let namespace = format!("appearance:{}", presentation.key());

    let visible = stream(Feature::HairVisible).chance(if age > 42 { 0.78 } else { 0.96 });

    let mut random = Randomizer::for_feature(seed, &namespace, Feature::Hair.key());
    let mut hair = random.below(Feature::Hair.classic_count());
    if presentation == Feminine {
        hair = random.weighted(&[
            (0, 0.04),
            (2, 0.07),
            (3, 0.1),
            (4, 0.08),
            (6, 0.12),
            (7, 0.2),
            (8, 0.12),
            (10, 0.13),
            (11, 0.14),
        ]);
    }

    let youth = age < 19;
    let stage = if youth { "youth" } else { "adult" };
    let beard_weights: &[(u32, f64)] = match presentation {
        Feminine => &[(0, 0.995), (1, 0.005)],
        Masculine if youth => &[(0, 0.88), (1, 0.1), (2, 0.02)],
        Masculine => &[
            (0, 0.34),
            (1, 0.22),
            (2, 0.15),
            (3, 0.12),
            (4, 0.1),
            (5, 0.07),
        ],
        Neutral => &[
            (0, 0.68),
            (1, 0.14),
            (2, 0.08),
            (3, 0.05),
            (4, 0.03),
            (5, 0.02),
        ],
    };
    let beard =
        Randomizer::for_feature(seed, &format!("{namespace}:{stage}"), Feature::Beard.key())
            .weighted(beard_weights);

    let hair_color = stream(Feature::HairColor).below(Feature::HairColor.classic_count());
    let glasses_chance = 0.08 + f64::from(age.saturating_sub(25)) * 0.006;
    let glasses = stream(Feature::Glasses).chance(glasses_chance);
    let scar = stream(Feature::Scar).chance(0.07);

    [
        (Feature::HairVisible, visible.into()),
        (Feature::Hair, if visible { hair } else { 0 }),
        (Feature::Beard, beard),
        (Feature::HairColor, hair_color),
        (Feature::Glasses, glasses.into()),
        (Feature::Scar, scar.into()),
    ]
    .into_iter()
    .fold(0, |bits, (feature, value)| feature.write(bits, value))
}
