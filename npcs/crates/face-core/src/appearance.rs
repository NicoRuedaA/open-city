//! Colors and styles derived from a [`Profile`].

use crate::math::{Vec3, lerp, linear_to_srgb, luminance, round_to, smoothstep, srgb_to_linear};
use crate::random::{Randomizer, hash_seed};
use crate::{Extra, Feature, Presentation, Profile, Rgb, Strip, Trait, Variation};

const SKIN_TONES: [u32; 8] = [
    0xe6bc9e, 0xdba684, 0xcc9570, 0xb67e5e, 0x9b6546, 0x7c4c33, 0x5e3a27, 0x44291d,
];
const IRIS_COLORS: [u32; 4] = [0x4a2c1a, 0x7a5a31, 0x4b7fae, 0x4e7c55];
const HAIR_COLORS: [u32; 8] = [
    0x1b1612, 0x33231a, 0x4f3524, 0x7a5a3e, 0xbca076, 0xa47b48, 0x743a27, 0x8c8984,
];
/// In the order of [`Extra::HighlightColor`].
const DYES: [u32; 7] = [
    0xc9a566, 0xe4dcc8, 0xb5622c, 0xa01d22, 0x2b55b5, 0xd4689a, 0x2f8f55,
];
const GREY_HAIR: u32 = 0xbdbab3;

/// sRGB channels in 0..1.
pub(crate) fn color(hex: u32) -> Vec3 {
    Rgb(hex)
        .channels()
        .map(|channel| f64::from(channel) / 255.0)
}

/// Color of a ramp at `position`, which may lie between two entries or
/// slightly beyond the ends.
fn ramp(colors: &[u32], position: f64) -> Vec3 {
    let first = (position.floor().max(0.0) as usize).min(colors.len() - 2);
    let t = position - first as f64;
    let (a, b) = (color(colors[first]), color(colors[first + 1]));
    [0, 1, 2].map(|k| lerp(a[k], b[k], t).clamp(0.0, 1.0))
}

/// Change the brightness and add a tint that keeps it.
fn shaded(base: Vec3, brightness: f64, tint: Vec3) -> Vec3 {
    [0, 1, 2].map(|k| (base[k] * brightness * (1.0 + tint[k])).clamp(0.0, 1.0))
}

/// Skin before the small variation that every seed has.
fn skin_tone(profile: &Profile) -> Vec3 {
    let tone = profile.get(Feature::Skin);
    let Some(variation) = profile.variation() else {
        return color(SKIN_TONES[tone as usize]);
    };
    let position = f64::from(tone) + variation.offset(Trait::SkinShade) * 0.5;
    let golden = variation.offset(Trait::SkinUndertone);
    let tint = [-0.008, 0.006, -0.032].map(|channel| channel * golden);
    let tone = ramp(&SKIN_TONES, position.max(0.1));
    // Blood shows through fair skin: without it a face looks like a mask.
    let fair = (1.0 - position / 2.5).clamp(0.0, 1.0);
    let rosy = [0.0, -0.045, -0.040].map(|channel| channel * fair);
    shaded(
        tone,
        1.0 - 0.03 * fair,
        [0, 1, 2].map(|k| tint[k] + rosy[k]),
    )
}

fn iris_color(profile: &Profile) -> Vec3 {
    let base = color(IRIS_COLORS[profile.get(Feature::EyeColor) as usize]);
    let Some(variation) = profile.variation() else {
        return base;
    };
    let brightness = 1.45f64.powf(variation.offset(Trait::EyeShade));
    let warmth = variation.offset(Trait::EyeWarmth);
    let grey = luminance(base);
    let target = if warmth < 0.0 {
        [grey * 0.92, grey, grey * 1.1]
    } else {
        [grey * 1.45, grey * 0.98, grey * 0.4]
    };
    let mixed = [0, 1, 2].map(|k| lerp(base[k], target[k], warmth.abs() * 0.55));
    shaded(mixed, brightness, [0.0; 3])
}

/// Hair pigment without any grey strands.
pub(crate) fn hair_color(profile: &Profile) -> Vec3 {
    let index = profile.get(Feature::HairColor) as usize;
    let Some(variation) = profile.variation() else {
        return color(HAIR_COLORS[index]);
    };
    let shade = variation.offset(Trait::HairShade);
    let base = if index < 5 {
        // Black to blond is one natural scale.
        ramp(&HAIR_COLORS[..5], (index as f64 + shade * 0.5).max(-0.2))
    } else {
        shaded(color(HAIR_COLORS[index]), 1.25f64.powf(shade), [0.0; 3])
    };
    let warmth = variation.offset(Trait::HairWarmth);
    let hair = shaded(
        base,
        1.0,
        [0.12, 0.0, -0.16].map(|channel| channel * warmth),
    );
    copper(hair)
}

/// The same hair, but not redder than hair is. Light goes through many hairs:
/// what is a warm red on one of them would be the red of blood where they are
/// dense. Red hair is copper and brown.
fn copper(hair: Vec3) -> Vec3 {
    let [r, g, b] = hair.map(srgb_to_linear);
    let limited = [r, g.max(0.36 * r), b.max(0.16 * r)];
    let level = luminance([r, g, b]) / luminance(limited);
    limited.map(|channel| linear_to_srgb(channel * level.powf(0.6)))
}

/// Share of the usual hairs that a density stands for: 1 in the middle.
pub(crate) fn fill(variation: &Variation, density: Trait) -> f64 {
    let offset = variation.offset(density);
    1.0 + offset * if offset > 0.0 { 0.8 } else { 0.75 }
}

/// Eyebrows keep their own color when the hair is bleached, dyed or fair:
/// they are hardly ever lighter than light brown, and black on dark skin.
fn brow_color(profile: &Profile, hair: Vec3, skin: Vec3) -> Vec3 {
    let mut random = Randomizer::new(hash_seed(&format!("{}:brow-color", profile.seed())));
    let fair = smoothstep(0.35, 0.72, luminance(skin));
    let natural = ramp(&HAIR_COLORS[..5], fair * (1.9 + 1.1 * random.next_f64()));
    let excess = luminance(hair) - luminance(natural);
    let own = smoothstep(0.0, 0.16, excess) * 0.85;
    [0, 1, 2].map(|k| {
        let color = lerp(hair[k], natural[k], own);
        // Fine hairs over skin look less red than a whole head of hair.
        lerp(
            color,
            luminance([hair, natural][usize::from(own > 0.5)]),
            0.15,
        )
    })
}

/// When the hair of someone turns grey, and how fast. The mean and the spread
/// are those that give what 4,192 people from 45 to 65 years had: 74 % some grey
/// hair, 27 % of it on average, men a bit more; 6 to 23 % at least half of it at
/// 50 (Panhard et al. 2012, *Br J Dermatol* 167:865-73).
#[derive(Clone, Copy, Debug)]
struct Greying {
    /// Age of the first grey hairs.
    from: f64,
    /// Share of the hair for each of the first years; later there are more.
    rate: f64,
}

impl Greying {
    fn of(profile: &Profile) -> Self {
        let mut random = Randomizer::new(hash_seed(&format!("{}:greying", profile.seed())));
        let bell: f64 = (0..12).map(|_| random.next_f64()).sum::<f64>() - 6.0;
        let sex = match profile.presentation() {
            Presentation::Masculine => -1.0,
            Presentation::Feminine => 1.0,
            Presentation::Neutral => 0.0,
        };
        // Later in people of African origin.
        let dark = 3.0 * f64::from(profile.get(Feature::Skin).saturating_sub(4)).min(1.0);
        Self {
            from: (46.0 + sex + dark + 11.0 * bell).max(22.0),
            rate: 0.003 + 0.014 * random.next_f64(),
        }
    }

    fn at(self, age: f64) -> f64 {
        let years = (age - self.from).max(0.0);
        (years * self.rate * (1.0 + 0.06 * years)).min(1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HairPattern {
    Plain,
    Curly,
    Braids,
    Bun,
    SidePart,
    CenterPart,
}

/// Hair region and volume, in millimeters around the hairline.
#[derive(Clone, Copy, Debug)]
pub struct HairStyle {
    /// See [`Profile::haircut`].
    pub index: usize,
    pub hairline: f64,
    pub thickness: f64,
    pub top: f64,
    pub fade: f64,
    pub back: f64,
    pub texture: f64,
    pub pattern: HairPattern,
    /// Length and volume compared with the catalog.
    pub(crate) length_scale: f64,
    pub(crate) volume_scale: f64,
    /// Untidiness, 0..1.
    pub(crate) mess: f64,
    /// How far (mm) the hairline goes back at the temples, and how far its
    /// middle comes forward.
    pub(crate) recession: f64,
    pub(crate) peak: f64,
    /// Height (mm on the average head) that the sideburns come down to.
    pub(crate) sideburn: f64,
    /// How much single hairs stray from their lock, 0..1.
    pub(crate) frizz: f64,
    /// From straight to wavy, 0..1.
    pub(crate) waviness: f64,
    /// Radius (m) of the part of the crown without hair.
    pub(crate) bare_crown: f64,
    /// Some locks are dyed.
    pub(crate) streaked: bool,
    /// Height (m) of the crown of this head, half of its width, and how far
    /// it goes to the front and to the back of its center.
    pub(crate) extent: [f64; 4],
    /// Styled by continuous traits, not as in the original project.
    pub(crate) varied: bool,
}

impl HairStyle {
    fn catalog(index: usize) -> Self {
        use HairPattern::{Braids, Bun, CenterPart, Curly, Plain, SidePart};
        // hairline, thickness, top, fade, back, texture
        let (values, pattern) = [
            ([0.0, 0.8, 0.4, 0.0, 0.0, 0.25], Plain),
            ([-2.0, 2.0, 11.0, 0.8, 0.0, 0.3], Plain),
            ([-8.0, 3.0, 4.0, 0.35, 2.0, 0.2], Plain),
            ([0.0, 3.0, 27.0, 0.85, 3.0, 0.4], SidePart),
            ([-3.0, 9.0, 8.0, 0.0, -12.0, 0.35], Plain),
            ([-4.0, 11.0, 19.0, 0.0, -18.0, 0.4], CenterPart),
            ([-3.0, 16.0, 20.0, 0.0, -8.0, 1.0], Curly),
            ([-3.0, 12.0, 9.0, 0.0, -42.0, 0.4], Plain),
            ([-4.0, 14.0, 10.0, 0.0, -54.0, 0.45], Plain),
            ([0.0, 1.5, 19.0, 1.0, 4.0, 0.3], Plain),
            ([-1.0, 6.0, 4.0, 0.0, -16.0, 0.5], Braids),
            ([-1.0, 4.0, 3.0, 0.0, -6.0, 0.3], Bun),
            ([-1.0, 22.0, 17.0, 0.0, -6.0, 1.0], Curly),
            ([0.0, 5.0, 9.0, 0.0, -10.0, 0.2], Plain),
            ([-2.0, 4.0, 11.0, 0.45, -34.0, 0.4], Plain),
            ([-4.0, 13.0, 14.0, 0.0, -34.0, 0.5], CenterPart),
            ([0.0, 1.5, 17.0, 1.0, 3.0, 0.3], Plain),
            ([-4.0, 12.0, 9.0, 0.0, -30.0, 0.3], Plain),
            ([-3.0, 8.0, 16.0, 0.0, -10.0, 0.35], CenterPart),
            ([-1.0, 2.5, 22.0, 0.9, 2.0, 1.0], Curly),
            ([-3.0, 20.0, 16.0, 0.0, -34.0, 1.0], Curly),
            ([-1.0, 5.0, 2.0, 0.0, -12.0, 0.5], Braids),
            ([-1.0, 3.0, 3.0, 0.55, 0.0, 1.0], Curly),
            ([-1.0, 1.4, 3.0, 0.85, 0.0, 0.5], Plain),
            ([-1.0, 11.0, 10.0, 0.0, -10.0, 0.6], Plain),
            ([-1.0, 11.0, 7.0, 0.0, -30.0, 0.6], Plain),
            ([-1.0, 11.0, 11.0, 0.0, -8.0, 0.6], Plain),
            ([-1.0, 10.0, 6.0, 0.0, -30.0, 0.5], Plain),
            ([-1.0, 4.0, 3.0, 0.0, -14.0, 0.3], Bun),
            ([-1.0, 4.0, 3.0, 0.0, -26.0, 0.3], Bun),
            ([-3.0, 11.0, 8.0, 0.0, -42.0, 0.4], Plain),
            ([-1.0, 5.0, 3.0, 0.0, -26.0, 0.3], Bun),
        ][index];
        let [hairline, thickness, top, fade, back, texture] = values;
        Self {
            index,
            hairline,
            thickness,
            top,
            fade,
            back,
            texture,
            pattern,
            length_scale: 1.0,
            volume_scale: 1.0,
            mess: 0.0,
            recession: 0.0,
            peak: 0.0,
            sideburn: 300.0,
            frizz: 0.0,
            waviness: 0.0,
            bare_crown: 0.0,
            streaked: false,
            extent: [0.405, 0.075, 0.09, 0.1],
            varied: false,
        }
    }

    fn vary(&mut self, profile: &Profile, variation: &Variation) {
        let mut random = Randomizer::new(hash_seed(&format!("{}:hairline", profile.seed())));
        let (recession, older) = match profile.presentation() {
            Presentation::Masculine => (7.0, 9.0),
            Presentation::Feminine => (3.0, 1.0),
            Presentation::Neutral => (5.0, 4.0),
        };
        let age = ((f64::from(profile.age()) - 22.0) / 25.0).clamp(0.0, 1.0);
        // The hairline of children is low and round; temples come with puberty.
        let child = profile.childhood().min(1.0);
        self.recession = (recession + older * age) * (0.5 + random.next_f64());
        self.recession = lerp(self.recession, -2.0, child);
        self.peak = 5.0 * random.next_f64().powi(2) * (1.0 - 0.7 * child);
        self.waviness = random.next_f64();
        let sideburn = match profile.presentation() {
            Presentation::Masculine => 280.0,
            Presentation::Feminine => 288.0,
            Presentation::Neutral => 284.0,
        };
        self.sideburn = lerp(sideburn + 8.0 * (random.next_f64() - 0.5), 300.0, child);
        if matches!(self.index, 8 | 15) {
            // Wavy cuts of the catalog.
            self.waviness = 0.5 + 0.5 * self.waviness;
        }
        self.waviness = (self.waviness + variation.offset(Trait::HairWaves)).clamp(0.0, 1.0);
        // Grades of the Norwood scale: hairline (mm), temples (mm), crown (m).
        let [hairline, temples, crown] = [
            [0.0; 3],
            [1.0, 4.0, 0.030],
            [9.0, 9.0, 0.036],
            [22.0, 11.0, 0.050],
            [40.0, 8.0, 0.072],
        ][usize::from(profile.extra(Extra::Baldness))];
        self.hairline += hairline - 2.0 * child;
        self.recession += temples;
        self.bare_crown = crown;
        if crown > 0.0 {
            self.peak *= 0.4;
        }
        self.streaked = profile.extra(Extra::Highlights) == 2;
        self.frizz = variation.amount(Trait::HairFrizz);
        self.length_scale = 1.6f64.powf(variation.offset(Trait::HairLength));
        self.volume_scale = 1.5f64.powf(variation.offset(Trait::HairVolume));
        self.varied = true;
        self.mess = variation.amount(Trait::HairMess);
        self.thickness *= self.volume_scale;
        self.top *= self.volume_scale;
    }
}

/// Eyebrow shape, in millimeters across the brow.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BrowStyle {
    pub index: usize,
    pub thickness: f64,
    pub arch: f64,
    pub peak: f64,
    pub length: f64,
    pub density: f64,
    pub offset: f64,
    pub angular: bool,
    /// Modelled eyebrow of new faces, and the height (mm) added to its arch.
    pub model: usize,
    pub lift: f64,
    /// Hairs compared with the modelled eyebrow.
    pub fill: f64,
    /// Groomed like a real brow, not as in the original project.
    pub varied: bool,
}

impl BrowStyle {
    fn catalog(index: usize) -> Self {
        // thickness, arch, peak, length, density, offset
        let [thickness, arch, peak, length, density, offset] = [
            [5.0, 1.6, 0.55, 1.0, 0.8, 0.0],
            [5.0, 0.2, 0.55, 1.0, 0.85, 0.0],
            [4.4, 3.6, 0.55, 1.0, 0.85, 0.0],
            [7.5, 1.4, 0.55, 1.05, 0.95, 0.0],
            [5.0, 1.0, 0.5, 0.75, 0.85, 0.0],
            [5.0, 3.2, 0.68, 1.0, 0.9, 0.0],
            [5.2, 1.2, 0.55, 1.0, 0.85, -3.0],
            [4.8, 2.0, 0.55, 1.0, 0.8, 3.0],
        ][index];
        let angular = index == 5;
        Self {
            index,
            thickness,
            arch,
            peak,
            length,
            density,
            offset,
            angular,
            model: 0,
            lift: 0.0,
            fill: 1.0,
            varied: false,
        }
    }

    /// No two pairs of eyebrows are the same.
    fn vary(&mut self, profile: &Profile) {
        let mut random = Randomizer::new(hash_seed(&format!("{}:brows", profile.seed())));
        let mut around = |spread: f64| (random.next_f64() + random.next_f64() - 1.0) * spread;
        let sex = match profile.presentation() {
            Presentation::Masculine => 1.0,
            Presentation::Feminine => -1.0,
            Presentation::Neutral => 0.0,
        };
        self.varied = true;
        self.thickness *= 0.94 + 0.14 * sex + around(0.3);
        self.arch = (self.arch * 0.8 - 0.2 * sex + around(1.1)).max(0.0);
        self.peak += 0.03 + around(0.09);
        self.length *= 1.0 + around(0.09);
        self.density = (self.density * (0.95 + around(0.25))).min(1.0);
        self.offset = self.offset * 0.7 + around(1.2);
        // Flatter than the modelled ones, which arch like drawn eyebrows.
        self.lift = around(1.1) - 1.3;
        // Modelled eyebrows (from 0) that look like each catalog value.
        const MODELS: [&[usize]; 8] = [
            &[3, 11, 2, 8],
            &[3, 2, 7, 4],
            &[8, 11, 0, 10],
            &[4, 6, 10, 13, 5],
            &[2, 11, 3],
            &[9, 8, 10],
            &[5, 7, 12, 3],
            &[1, 8, 11],
        ];
        let choices = MODELS[self.index];
        let model = choices[random.next_u32() as usize % choices.len()];
        self.model = match (profile.presentation(), model) {
            // Bushy ones for men, thin ones for women.
            (Presentation::Feminine, 4 | 6) => 13,
            (Presentation::Feminine, 7 | 12) => 11,
            // The two thinnest arches look pencilled on.
            (Presentation::Masculine, 0 | 1) => 11,
            (_, 0) => 8,
            (_, 1) => 9,
            (_, model) => model,
        };
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BeardStyle {
    /// See [`Profile::beard_cut`].
    pub index: usize,
    /// Length compared with the catalog.
    pub length_scale: f64,
    /// 0..1.
    pub patchiness: f64,
    /// Places the bare patches.
    pub seed: u32,
    /// Groomed like a real beard, not as in the original project.
    pub varied: bool,
    /// Height (mm) over the mouth where the sideburns end.
    pub sideburns: Option<f64>,
    /// How far the beard is from that of a grown man: 1 at 16 years, 0 from 22.
    pub youth: f64,
}

/// Hair pigment; aging replaces a fraction of the strands with grey ones.
#[derive(Clone, Copy, Debug)]
pub struct Pigment {
    pub base: Vec3,
    pub grey: Vec3,
    pub grey_fraction: f64,
}

impl Pigment {
    /// Average color over all strands.
    pub fn mean(&self) -> Vec3 {
        [0, 1, 2].map(|k| self.base[k] + (self.grey[k] - self.base[k]) * self.grey_fraction)
    }
}

/// Colors are sRGB in 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Appearance {
    pub skin: Vec3,
    pub lip: Vec3,
    pub iris: Vec3,
    pub hair: Pigment,
    pub beard: Pigment,
    pub brow: Pigment,
    /// Dyed hair: the value of [`Extra::Highlights`] and the color.
    pub dye: Option<(u8, Vec3)>,
    pub hair_style: Option<HairStyle>,
    pub(crate) beard_style: BeardStyle,
    pub(crate) brow_style: BrowStyle,
    pub freckles: bool,
    pub scar: bool,
    pub glasses: bool,
    /// Wrinkle strength, 0..1.
    pub age_shading: f64,
    /// Colors, number and crest of the clothes for a match.
    pub strip: Strip,
    pub kit_primary: Vec3,
    pub kit_secondary: Vec3,
}

impl Appearance {
    pub fn of(profile: &Profile) -> Self {
        let seed = profile.seed();
        let age = f64::from(profile.age());
        let get = |feature| profile.get(feature) as usize;

        let tone = get(Feature::Skin);
        let mut random = Randomizer::new(hash_seed(&format!("gnm-player:skin:{tone}:{seed}")));
        let tint = 1.0 + (random.next_f64() - 0.5) * 0.06;
        let warmth = (random.next_f64() - 0.5) * 0.04;
        let base = skin_tone(profile);
        let skin = [
            base[0] * tint + warmth,
            base[1] * tint,
            base[2] * tint - warmth,
        ]
        .map(|channel| channel.clamp(0.0, 1.0));

        let strip = Strip::of(profile);
        let variation = profile.variation();
        let hair = hair_color(profile);
        let own_grey = variation.map(|_| Greying::of(profile));
        // Beards turn grey a little earlier than hair, and brows much later.
        let pigment = |shade: f64, start: f64, years: f64, limit: f64, later: f64| Pigment {
            base: hair.map(|channel| channel * shade),
            grey: color(GREY_HAIR),
            grey_fraction: match own_grey {
                Some(grey) => grey.at(age - later).min(limit + 0.15),
                None => ((age - start) / years).clamp(0.0, limit),
            },
        };
        let hair_style = profile.haircut().map(|cut| {
            let mut style = HairStyle::catalog(cut);
            let recession = if seed.is_multiple_of(3) { 9.0 } else { 3.0 };
            style.hairline += ((age - 30.0) / 30.0).clamp(0.0, 1.0) * recession;
            if let Some(variation) = variation {
                style.vary(profile, variation);
            }
            style
        });
        const LIP: Vec3 = [0.62, 0.30, 0.30];
        let mut brow_style = BrowStyle::catalog(get(Feature::Brows));
        if let Some(variation) = variation {
            brow_style.vary(profile);
            brow_style.fill = fill(variation, Trait::BrowDensity);
            // Brows fill out in the teens.
            brow_style.fill *= 1.0 - 0.3 * profile.childhood().min(1.0);
        }
        let feminine = profile.presentation() == Presentation::Feminine;
        let lip = match variation {
            Some(_) if feminine => 0.48,
            Some(_) => 0.32,
            None => 0.38,
        };
        // The pigment of dark skin also colors its lips.
        const BROWN_LIP: Vec3 = [0.93, 0.8, 0.86];
        let brown = match variation {
            Some(_) => 1.0 - smoothstep(0.28, 0.62, luminance(skin)),
            None => 0.0,
        };
        Self {
            skin,
            lip: [0, 1, 2].map(|k| {
                let rosy = skin[k] + (LIP[k] - skin[k]) * lip;
                lerp(rosy, skin[k] * BROWN_LIP[k], brown)
            }),
            iris: iris_color(profile),
            hair: pigment(1.0, 34.0, 30.0, 0.75, 0.0),
            beard: {
                let beard = pigment(0.86, 30.0, 32.0, 0.8, -4.0);
                let tone = match profile.extra(Extra::BeardTone) {
                    1 => [1.75, 1.5, 1.3],
                    2 => [0.55, 0.55, 0.58],
                    // Black hair has red to show as well.
                    3 => [1.75, 1.05, 0.8],
                    _ => [1.0; 3],
                };
                let base = [0, 1, 2].map(|k| (beard.base[k] * tone[k]).min(0.85));
                let base = if variation.is_some() {
                    copper(base)
                } else {
                    base
                };
                Pigment { base, ..beard }
            },
            dye: match profile.extra(Extra::Highlights) {
                0 => None,
                kind => {
                    let shade = DYES[usize::from(profile.extra(Extra::HighlightColor))];
                    Some((kind, color(shade)))
                }
            },
            brow: match variation {
                Some(_) => Pigment {
                    base: brow_color(profile, hair, skin).map(|channel| channel * 0.86),
                    ..pigment(1.0, 46.0, 30.0, 0.5, 12.0)
                },
                None => pigment(0.68, 46.0, 30.0, 0.5, 12.0),
            },
            hair_style,
            beard_style: BeardStyle {
                index: profile.beard_cut(),
                length_scale: variation.map_or(1.0, |variation| {
                    1.8f64.powf(variation.offset(Trait::BeardLength))
                }),
                patchiness: variation
                    .map_or(0.0, |variation| variation.amount(Trait::BeardPatchiness)),
                seed,
                varied: variation.is_some(),
                sideburns: match profile.extra(Extra::Sideburns) {
                    1 => Some(38.0),
                    2 => Some(20.0),
                    3 => Some(2.0),
                    _ => None,
                },
                youth: variation.map_or(0.0, |_| 1.0 - smoothstep(15.0, 22.0, age)),
            },
            brow_style,
            freckles: get(Feature::Freckles) == 1,
            scar: get(Feature::Scar) == 1,
            glasses: get(Feature::Glasses) == 1,
            age_shading: profile.years_since(28.0, 32.0)
                * variation.map_or(1.0, |variation| 2.0 * variation.amount(Trait::Wrinkles)),
            strip,
            kit_primary: color(strip.shirt.0),
            kit_secondary: color(strip.detail.0),
        }
    }
}

/// Seed-stable regional skin variation.
#[derive(Clone, Copy, Debug)]
pub struct SkinRegions {
    pub lightness: f64,
    pub redness: f64,
    pub periorbital: f64,
    pub beard_shadow: f64,
    pub oiliness: f64,
    pub mottle_offset: Vec3,
    /// `None` for classic faces.
    pub detail: Option<SkinDetail>,
}

/// Amounts (0..1) of the finer skin detail.
#[derive(Clone, Copy, Debug)]
pub struct SkinDetail {
    pub pores: f64,
    /// Whose pores: one of [`SkinDetail::PEOPLE`], or `None` for those that
    /// only depend on the age.
    pub person: Option<u8>,
    pub blemishes: f64,
    pub moles: f64,
    pub veins: f64,
    /// Brown spots that come with age.
    pub age_spots: f64,
    pub dark_circles: f64,
    pub lid: LidCrease,
}

impl SkinDetail {
    /// People with pores of their own; the second half has large ones.
    pub const PEOPLE: u8 = 4;

    fn person(profile: &Profile, pores: f64) -> Option<u8> {
        let mut random = Randomizer::new(hash_seed(&format!("{}:pores-of", profile.seed())));
        let [own, large, which] = [(); 3].map(|()| random.next_f64());
        let half = Self::PEOPLE / 2;
        (own < 0.8).then(|| half * u8::from(large < pores) + u8::from(which < 0.5))
    }
}

/// Fold of the upper eyelid; no two people have the same one.
#[derive(Clone, Copy, Debug)]
pub struct LidCrease {
    /// Height over the lashes in the middle of the eye (mm).
    pub height: f64,
    /// 0 is a single lid without a fold.
    pub depth: f64,
    /// Height at the inner corner compared with the middle.
    pub inner: f64,
    /// How much the skin above hangs over the fold.
    pub hood: f64,
}

impl LidCrease {
    pub(crate) fn of(profile: &Profile) -> Self {
        let mut random = Randomizer::new(hash_seed(&format!("{}:lid-crease", profile.seed())));
        let mut next = || random.next_f64();
        let age = profile.years_since(25.0, 35.0).min(1.3);
        let child = profile.childhood().min(1.0);
        let height = 2.4 + 2.8 * (next() + next()) * 0.5;
        // Some lids have a faint fold or none.
        let depth = smoothstep(0.08, 0.4, next()) * (0.6 + 0.4 * next());
        Self {
            height: height * (1.0 - 0.2 * age),
            depth,
            inner: 0.35 + 0.6 * next(),
            hood: (0.7 * next() + 0.4 * age).min(1.0) * (1.0 - 0.6 * child),
        }
    }
}

impl SkinRegions {
    pub fn of(profile: &Profile) -> Self {
        let tone = skin_tone(profile).map(srgb_to_linear);
        let lightness = ((luminance(tone).cbrt() - 0.28) / (0.8 - 0.28)).clamp(0.0, 1.0);
        let mut random = Randomizer::new(hash_seed(&format!(
            "gnm-player:skin-regions:{}",
            profile.seed()
        )));
        let mut jitter = || random.next_f64() * 2.0 - 1.0;
        let age = ((f64::from(profile.age()) - 16.0) / 44.0).clamp(0.0, 1.0);
        let (redness, periorbital, beard, oil) = (jitter(), jitter(), jitter(), jitter());
        let mottle_offset = [jitter(), jitter(), jitter()].map(|value| round_to(value * 50.0, 3));
        let beard_shadow = if profile.presentation() == Presentation::Masculine {
            let grown = match profile.age() {
                ..14 => 0.0,
                14..18 => 0.35,
                _ => 1.0,
            };
            (0.7 + 0.2 * beard) * grown
        } else {
            0.0
        };
        let level = |value: f64, limit: f64| round_to(value.clamp(0.0, limit), 4);
        let variation = profile.variation();
        // Children have even skin with small pores; spots come with puberty and
        // moles one by one.
        let child = profile.childhood().min(1.0);
        let detail = variation.map(|variation| SkinDetail {
            pores: variation.amount(Trait::Pores) * (1.0 - 0.7 * child),
            person: SkinDetail::person(profile, variation.amount(Trait::Pores)),
            blemishes: variation.amount(Trait::Blemishes) * (1.0 - child),
            moles: variation.amount(Trait::Moles) * (1.0 - 0.5 * child),
            veins: variation.amount(Trait::Redness) * (1.0 - 0.5 * child),
            age_spots: profile.years_since(34.0, 26.0),
            dark_circles: variation.amount(Trait::DarkCircles) * (1.0 - 0.6 * child),
            lid: LidCrease::of(profile),
        });
        let shine = variation.map_or(0.0, |variation| variation.offset(Trait::Shine));
        Self {
            lightness: round_to(lightness, 4),
            redness: level(
                (0.8 + 0.18 * redness + 0.15 * age) * (0.3 + 0.7 * lightness),
                1.2,
            ),
            periorbital: level(0.55 + 0.15 * periorbital + 0.3 * age - 0.25 * child, 1.0),
            beard_shadow: level(beard_shadow, 1.0),
            oiliness: level(
                0.55 + 0.3 * oil - 0.2 * age + 0.6 * shine - 0.2 * child,
                1.0,
            ),
            mottle_offset,
            detail,
        }
    }
}
