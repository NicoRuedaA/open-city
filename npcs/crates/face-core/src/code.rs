//! Text codes: `SF8` for people who are not players, `SF6` for players, `SF7` for
//! any of them with an [`crate::Extra`] (it says inside which one it is), `SF5`
//! for a chosen body in front of the others, `SF4` with an average build, `SF3`
//! with fewer head shapes, `SF2` for classic faces, and the older `SF1` (read only).

use std::fmt;
use std::str::FromStr;

use crate::extras::Extras;
use crate::feature::Feature;
use crate::growth::CITIZEN_AGES;
use crate::physique::Physique;
use crate::profile::{
    Edition, Kit, MAX_AGE, MIN_AGE, Presentation, Profile, Rgb, random_appearance, random_identity,
};
use crate::random::hash_seed;
use crate::variation::Variation;

/// The only registered catalog style.
pub const STYLE: &str = "sports/default-v2";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeError {
    /// Not one of the codes SF1 to SF8.
    Unrecognized,
    /// The checksum does not match: mistyped or truncated.
    Damaged,
    UnknownStyle,
    /// A field is malformed or out of range.
    InvalidField(&'static str),
}

impl fmt::Display for CodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unrecognized => f.write_str("unrecognized face code"),
            Self::Damaged => f.write_str("face code is damaged or incomplete"),
            Self::UnknownStyle => f.write_str("unknown face style"),
            Self::InvalidField(name) => write!(f, "invalid {name} in face code"),
        }
    }
}

impl std::error::Error for CodeError {}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let presentation = match self.presentation {
            Presentation::Masculine => "m",
            Presentation::Feminine => "f",
            Presentation::Neutral => "n",
        };
        // Classic faces keep the code of the original project.
        let made = self.variation.map_or(2, |_| self.edition.version());
        // Extras come after the version that they were added to.
        let version = if self.extras.is_some() { 7 } else { made };
        let mut payload = format!(
            "SF{version}~{STYLE}~{}~{}~{}~{}~{presentation}~{:06x}~{:06x}",
            base36(self.identity),
            base36(self.appearance),
            base36(self.seed),
            base36(self.age.into()),
            self.kit.primary.0 & 0xff_ffff,
            self.kit.secondary.0 & 0xff_ffff,
        );
        if let Some(variation) = &self.variation {
            payload = format!("{payload}~{}", variation.encode());
        }
        if let Some(extras) = &self.extras {
            payload = format!("{payload}~{made}{}", extras.encode());
        }
        if let Some(physique) = &self.physique {
            // The code of the face, whose version goes in front of the body.
            payload.replace_range(..3, "SF5");
            payload = format!("{payload}~{version}{}", physique.encode());
        }
        write!(f, "{payload}~{}", checksum(&payload))
    }
}

impl FromStr for Profile {
    type Err = CodeError;

    fn from_str(code: &str) -> Result<Self, CodeError> {
        let code = code.trim();
        if code.starts_with("SF5~") {
            parse_with_body(code)
        } else if code.starts_with("SF7~") {
            parse_with_extras(code)
        } else if code.starts_with("SF3~") {
            parse_varied(code, Edition::First)
        } else if code.starts_with("SF4~") {
            parse_varied(code, Edition::Broad)
        } else if code.starts_with("SF6~") {
            parse_varied(code, Edition::Athletic)
        } else if code.starts_with("SF8~") {
            parse_varied(code, Edition::Citizen)
        } else if code.starts_with("SF2~") {
            if code.split('~').count() != 10 {
                return Err(CodeError::Unrecognized);
            }
            verify_checksum(code, '~')?;
            parse_fields(code, None, Edition::First)
        } else if code.starts_with("SF1-") {
            parse_v1(code)
        } else {
            Err(CodeError::Unrecognized)
        }
    }
}

/// The code of a face with its body as last field.
fn parse_with_body(code: &str) -> Result<Profile, CodeError> {
    let split = code
        .rsplit_once('~')
        .and_then(|(payload, _)| payload.rsplit_once('~'));
    let (face, body) = split.ok_or(CodeError::Unrecognized)?;
    verify_checksum(code, '~')?;
    let version = body
        .get(..1)
        .filter(|version| ["2", "3", "4", "6", "7", "8"].contains(version));
    let version = version.ok_or(CodeError::InvalidField("body"))?;
    let physique = Physique::decode(&body[1..]).ok_or(CodeError::InvalidField("body"))?;
    let face = format!("SF{version}{}", &face[3..]);
    let face: Profile = format!("{face}~{}", checksum(&face)).parse()?;
    Ok(face.with_physique(physique))
}

/// The code of a face with its extras as last field.
fn parse_with_extras(code: &str) -> Result<Profile, CodeError> {
    const WRONG: CodeError = CodeError::InvalidField("extras");
    let split = code
        .rsplit_once('~')
        .and_then(|(payload, _)| payload.rsplit_once('~'));
    let (face, extras) = split.ok_or(CodeError::Unrecognized)?;
    verify_checksum(code, '~')?;
    let made = extras
        .get(..1)
        .filter(|made| ["3", "4", "6", "8"].contains(made));
    let made = made.ok_or(WRONG)?;
    let extras = Extras::decode(&extras[1..]).ok_or(WRONG)?;
    let face = format!("SF{made}{}", &face[3..]);
    let mut face: Profile = format!("{face}~{}", checksum(&face)).parse()?;
    face.extras = Some(extras);
    Ok(face.canonical())
}

/// An `SF2` code with the continuous traits as last field.
fn parse_varied(code: &str, edition: Edition) -> Result<Profile, CodeError> {
    let split = code
        .rsplit_once('~')
        .and_then(|(payload, _)| payload.rsplit_once('~'));
    let (fields, traits) = split.ok_or(CodeError::Unrecognized)?;
    verify_checksum(code, '~')?;
    let variation = Variation::decode(traits).ok_or(CodeError::InvalidField("traits"))?;
    parse_fields(&format!("{fields}~"), Some(variation), edition)
}

/// The fields that `SF2` and later codes share, up to the checksum.
fn parse_fields(
    code: &str,
    variation: Option<Variation>,
    edition: Edition,
) -> Result<Profile, CodeError> {
    let parts: Vec<&str> = code.split('~').collect();
    let [
        _,
        style,
        identity,
        appearance,
        seed,
        age,
        presentation,
        primary,
        secondary,
        _,
    ] = parts[..]
    else {
        return Err(CodeError::Unrecognized);
    };
    if style != STYLE {
        return Err(CodeError::UnknownStyle);
    }
    Ok(Profile {
        identity: parse_u32(identity, "identity")?,
        appearance: parse_u32(appearance, "appearance")?,
        seed: parse_u32(seed, "seed")?,
        age: parse_age(age, edition)?,
        presentation: match presentation {
            "m" => Presentation::Masculine,
            "f" => Presentation::Feminine,
            "n" => Presentation::Neutral,
            _ => return Err(CodeError::InvalidField("presentation")),
        },
        kit: parse_kit(primary, secondary)?,
        variation,
        edition,
        physique: None,
        extras: None,
    }
    .canonical())
}

fn parse_v1(code: &str) -> Result<Profile, CodeError> {
    let parts: Vec<&str> = code.split('-').collect();
    let [_, face, seed, age, presentation, primary, secondary, _] = parts[..] else {
        return Err(CodeError::Unrecognized);
    };
    verify_checksum(code, '-')?;
    let face = parse_u32(face, "face")?;
    let seed = parse_u32(seed, "seed")?;
    let age = parse_age(age, Edition::First)?;
    let presentation = match presentation {
        "m" => Presentation::Masculine,
        "f" => Presentation::Feminine,
        _ => Presentation::Neutral,
    };

    // Traits that SF1 did not store are generated from its seed.
    let mut identity = random_identity(seed);
    let mut appearance = random_appearance(seed, age, presentation);
    for (feature, offset) in [
        (Feature::Head, 0),
        (Feature::Skin, 3),
        (Feature::Eyes, 6),
        (Feature::Brows, 9),
        (Feature::Nose, 12),
        (Feature::Mouth, 15),
        (Feature::Freckles, 29),
    ] {
        identity = feature.write(identity, (face >> offset) & feature.mask());
    }
    for (feature, offset) in [
        (Feature::Hair, 18),
        (Feature::Beard, 22),
        (Feature::HairColor, 25),
        (Feature::Glasses, 28),
        (Feature::HairVisible, 30),
        (Feature::Scar, 31),
    ] {
        appearance = feature.write(appearance, (face >> offset) & feature.mask());
    }
    Ok(Profile {
        seed,
        identity,
        appearance,
        age,
        presentation,
        kit: parse_kit(primary, secondary)?,
        variation: None,
        edition: Edition::First,
        physique: None,
        extras: None,
    }
    .canonical())
}

fn verify_checksum(code: &str, separator: char) -> Result<(), CodeError> {
    match code.rsplit_once(separator) {
        Some((payload, sum)) if checksum(payload) == sum => Ok(()),
        _ => Err(CodeError::Damaged),
    }
}

fn checksum(payload: &str) -> String {
    format!("{:0>7}", base36(hash_seed(payload)))
}

fn base36(mut value: u32) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit(value % 36, 36).unwrap_or('0'));
        value /= 36;
        if value == 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}

fn parse_u32(text: &str, field: &'static str) -> Result<u32, CodeError> {
    // `from_str_radix` alone would accept a leading sign.
    if !text.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(CodeError::InvalidField(field));
    }
    u32::from_str_radix(text, 36).map_err(|_| CodeError::InvalidField(field))
}

fn parse_age(text: &str, edition: Edition) -> Result<u8, CodeError> {
    let ages = match edition {
        Edition::Citizen => CITIZEN_AGES,
        _ => MIN_AGE..=MAX_AGE,
    };
    u8::try_from(parse_u32(text, "age")?)
        .ok()
        .filter(|age| ages.contains(age))
        .ok_or(CodeError::InvalidField("age"))
}

fn parse_kit(primary: &str, secondary: &str) -> Result<Kit, CodeError> {
    let color = |text: &str| {
        let text = text.trim();
        let text = text.strip_prefix('#').unwrap_or(text);
        if text.len() != 6 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(CodeError::InvalidField("kit color"));
        }
        u32::from_str_radix(text, 16)
            .map(Rgb)
            .map_err(|_| CodeError::InvalidField("kit color"))
    };
    Ok(Kit {
        primary: color(primary)?,
        secondary: color(secondary)?,
    })
}
