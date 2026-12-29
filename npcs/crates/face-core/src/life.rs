//! Faces that live: they blink, look around a little and speak.

use crate::math::{lerp, smoothstep};
use crate::moves::Muscles;
use crate::{Expression, Profile, Randomizer, hash_seed};

/// Where a blink is between open (0) and closed (1): lids fall in less than a
/// tenth of a second and take twice as long to rise again.
fn blink(seconds: f64) -> f64 {
    const DOWN: f64 = 0.08;
    const CLOSED: f64 = 0.03;
    const UP: f64 = 0.19;
    if !(0.0..DOWN + CLOSED + UP).contains(&seconds) {
        0.0
    } else if seconds < DOWN + CLOSED {
        smoothstep(0.0, DOWN, seconds)
    } else {
        let rising = 1.0 - (seconds - DOWN - CLOSED) / UP;
        // Fast at first, and slower as the eye opens.
        rising * rising * (1.5 - 0.5 * rising)
    }
}

/// Shapes of the mouth for some sounds.
const OPEN: &[(&str, f64)] = &[
    ("jaw_drop", 0.30),
    ("lower_lip_depressor", 0.25),
    ("upper_lip_raiser", 0.12),
];
const WIDE: &[(&str, f64)] = &[
    ("jaw_drop", 0.13),
    ("lip_stretcher", 0.35),
    ("lower_lip_depressor", 0.35),
    ("upper_lip_raiser", 0.15),
];
const ROUND: &[(&str, f64)] = &[
    ("jaw_drop", 0.18),
    ("lip_pucker", 0.35),
    ("lip_funneler", 0.35),
];
const TIGHT: &[(&str, f64)] = &[("jaw_drop", 0.08), ("lip_pucker", 0.7)];
const TEETH: &[(&str, f64)] = &[
    ("jaw_drop", 0.04),
    ("lower_lip_depressor", 0.35),
    ("upper_lip_raiser", 0.2),
    ("lip_stretcher", 0.2),
];
const TONGUE: &[(&str, f64)] = &[
    ("jaw_drop", 0.14),
    ("tongue_up", 0.5),
    ("lower_lip_depressor", 0.25),
    ("upper_lip_raiser", 0.1),
];
const BITE: &[(&str, f64)] = &[
    ("jaw_drop", 0.05),
    ("lip_suck_lb", 0.35),
    ("lip_suck_rb", 0.35),
    ("upper_lip_raiser", 0.2),
];
const CLOSED: &[(&str, f64)] = &[("lip_pressor", 0.3)];

impl Expression {
    /// This expression after some time (s): the eyes blink as often as those of
    /// people do, 17 times a minute, or 26 when they speak (Bentivoglio et al.
    /// 1997, *Mov Disord* 12), and the brows and corners of the mouth are never
    /// quite still. Those who are [`Expression::Talking`] speak. The same
    /// person always does the same at the same time.
    pub fn alive(self, profile: &Profile, seconds: f64) -> Self {
        let speaks = self == Self::Talking;
        let mut muscles = if speaks {
            Self::Neutral.muscles()
        } else {
            self.muscles()
        };
        let random = |what: &str, number: i64| {
            let text = format!("{}:{what}:{number}", profile.seed());
            Randomizer::new(hash_seed(&text))
        };
        // Something slow and small between -1 and 1.
        let drift = |what: &str, every: f64| {
            let at = seconds / every;
            let value = |k: f64| random(what, k as i64).next_f64() * 2.0 - 1.0;
            let (k, t) = (at.floor(), at - at.floor());
            lerp(value(k), value(k + 1.0), smoothstep(0.0, 1.0, t))
        };
        let more = |all: &mut Muscles, name: &str, by: f64| {
            let now = Muscles::find(name).fold(*all, |all, (index, _)| {
                all.with_index(index, all.amount(index) + by)
            });
            *all = now;
        };

        let mut brows = 0.03 * drift("brows", 1.7);
        if speaks {
            for (parts, share) in Self::sounds(seconds, |what, number| random(what, number)) {
                for &(name, amount) in parts {
                    more(&mut muscles, name, amount * share);
                }
            }
            // Eyebrows stress what is said.
            brows += 0.3 * smoothstep(0.3, 0.9, drift("stress", 0.6));
            more(&mut muscles, "lip_corner_puller", 0.10);
        }
        more(&mut muscles, "inner_brow_raiser", brows.max(0.0) * 0.8);
        more(&mut muscles, "outer_brow_raiser", brows.max(0.0));
        more(&mut muscles, "brow_lowerer", (-brows).max(0.0));
        let corners = 0.02 * drift("corners", 2.3);
        more(&mut muscles, "lip_corner_puller", corners.max(0.0));

        // One blink somewhere in every stretch of time.
        let every = if speaks { 60.0 / 26.0 } else { 60.0 / 17.0 };
        let now = (seconds / every).floor();
        let lids = [now - 1.0, now]
            .map(|k| {
                let begins = (k + 0.15 + 0.7 * random("blink", k as i64).next_f64()) * every;
                blink(seconds - begins)
            })
            .into_iter()
            .fold(0.0, f64::max);
        for (index, _) in Muscles::find("eyes_closed") {
            let own = muscles.amount(index);
            muscles = muscles.with_index(index, lerp(own, 1.0, lids));
        }
        Self::Own(muscles)
    }

    /// Shapes of the mouth at a moment of speech without words, and how much of
    /// each: about five syllables a second, with a breath now and then.
    fn sounds(
        seconds: f64,
        random: impl Fn(&str, i64) -> Randomizer,
    ) -> [(&'static [(&'static str, f64)], f64); 2] {
        const SYLLABLE: f64 = 0.21;
        /// Syllables of a phrase and of the pause after it.
        const PHRASE: i64 = 13;
        const PAUSE: i64 = 2;
        // A consonant and a vowel for every syllable.
        let half = seconds / (SYLLABLE / 2.0);
        let shape = |number: i64| -> (&'static [(&'static str, f64)], f64) {
            let syllable = number.div_euclid(2);
            if syllable.rem_euclid(PHRASE) >= PHRASE - PAUSE {
                return (&[], 0.0);
            }
            let mut random = random("sound", number);
            let parts = if number.rem_euclid(2) == 0 {
                [CLOSED, TEETH, TONGUE, TONGUE, BITE, TEETH][random.below(6) as usize]
            } else {
                [OPEN, OPEN, WIDE, WIDE, ROUND, TIGHT][random.below(6) as usize]
            };
            // Hardly anybody pronounces every sound.
            (parts, 0.55 + 0.45 * random.next_f64())
        };
        let number = half.floor();
        let t = smoothstep(0.0, 1.0, half - number);
        let [(a, before), (b, after)] = [shape(number as i64), shape(number as i64 + 1)];
        [(a, before * (1.0 - t)), (b, after * t)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Presentation;

    #[test]
    fn faces_blink_and_speak_without_jumps() {
        let profile = Profile::new(7, 30, Presentation::Feminine);
        for expression in [Expression::Neutral, Expression::Smile, Expression::Talking] {
            let muscles = |ms: u32| expression.alive(&profile, f64::from(ms) / 1000.0).muscles();
            let mut closed = 0;
            let mut before = muscles(0);
            for ms in 1..60_000 {
                let now = muscles(ms);
                for name in Muscles::names() {
                    let step = (now.get(name) - before.get(name)).abs();
                    assert!(step < 0.03, "{name} jumps {step} after {ms} ms");
                }
                let lids = [before, now].map(|muscles| muscles.get("eyes_closed"));
                closed += u32::from(lids[0] < 0.9 && lids[1] >= 0.9);
                before = now;
            }
            let wanted = if expression == Expression::Talking {
                24..=28
            } else {
                15..=19
            };
            assert!(wanted.contains(&closed), "{closed} blinks in a minute");
        }
    }
}
