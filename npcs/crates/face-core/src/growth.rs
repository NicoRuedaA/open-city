//! What growing up and growing old do to people from 6 to 85 years.
//!
//! - Stature and body mass index until 19: medians and deviations of the WHO
//!   growth reference for 5-19 years.
//! - Stature of adults: mean at 18 of those born in Spain every ten years (NCD
//!   Risk Factor Collaboration 2016, *eLife* 5:e13410).
//! - Body mass index of adults: Encuesta de Salud de España 2023 (INE), as the
//!   log-normal distribution that has the same shares under 25 and under 30.
//! - Size and shape of the head: Snyder et al. 1977, *Anthropometry of Infants,
//!   Children, and Youths to Age 18*, UM-HSRI-77-17.

use std::ops::RangeInclusive;

use crate::math::{lerp, smoothstep};
use crate::profile::Presentation;

/// Ages of [`crate::Profile::citizen`].
pub const CITIZEN_AGES: RangeInclusive<u8> = 6..=85;
/// First age of adults.
pub const ADULT: u8 = 18;

/// The year that people of each age were born in counts from here.
const NOW: f64 = 2026.0;

/// Value of a table with one entry per year, half a year after a birthday:
/// people of an age are on average that old.
fn at<const N: usize>(table: &[f64; N], first: u8, age: u8) -> f64 {
    let place = (f64::from(age) + 0.5 - f64::from(first)).clamp(0.0, (N - 1) as f64);
    let k = (place as usize).min(N - 2);
    lerp(table[k], table[k + 1], place - k as f64)
}

/// Something of a man, a woman, or between both.
fn of_sex(presentation: Presentation, value: impl Fn(usize) -> f64) -> f64 {
    match presentation {
        Presentation::Masculine => value(0),
        Presentation::Feminine => value(1),
        Presentation::Neutral => (value(0) + value(1)) / 2.0,
    }
}

/// Mean and standard deviation (cm) of the stature.
pub(crate) fn stature(age: u8, presentation: Presentation) -> (f64, f64) {
    /// From 6 to 19 years, boys and girls.
    const MEDIANS: [[f64; 14]; 2] = [
        [
            116.0, 121.7, 127.3, 132.6, 137.8, 143.1, 149.1, 156.0, 163.2, 169.0, 172.9, 175.2,
            176.1, 176.5,
        ],
        [
            115.1, 120.8, 126.6, 132.5, 138.6, 145.0, 151.2, 156.4, 159.8, 161.7, 162.5, 162.9,
            163.1, 163.2,
        ],
    ];
    const DEVIATIONS: [[f64; 14]; 2] = [
        [
            4.9, 5.3, 5.6, 6.0, 6.4, 6.7, 7.1, 7.5, 7.7, 7.8, 7.8, 7.6, 7.5, 7.3,
        ],
        [
            5.1, 5.5, 5.8, 6.1, 6.4, 6.6, 6.9, 6.9, 6.9, 6.8, 6.8, 6.7, 6.6, 6.5,
        ],
    ];
    /// Born from 1940 to 2000.
    const ADULTS: [[f64; 7]; 2] = [
        [168.1, 170.2, 172.4, 174.3, 175.7, 176.3, 176.6],
        [157.0, 158.5, 160.2, 161.8, 162.7, 163.2, 163.4],
    ];
    let mean = of_sex(presentation, |sex| {
        if age < 19 {
            return at(&MEDIANS[sex], 6, age);
        }
        let place = ((NOW - f64::from(age) - 1940.0) / 10.0).clamp(0.0, 6.0);
        let k = (place as usize).min(5);
        lerp(ADULTS[sex][k], ADULTS[sex][k + 1], place - k as f64)
    });
    let spread = of_sex(presentation, |sex| at(&DEVIATIONS[sex], 6, age));
    (mean, spread)
}

/// Body mass index (kg/m²) of someone at `deviations` from the middle.
pub(crate) fn body_mass(age: u8, presentation: Presentation, deviations: f64) -> f64 {
    /// Median and one and two deviations over it, from 6 to 19 years.
    const YOUNG: [[[f64; 14]; 3]; 2] = [
        [
            [
                15.3, 15.5, 15.7, 16.0, 16.4, 16.9, 17.5, 18.2, 19.0, 19.8, 20.5, 21.1, 21.7, 22.2,
            ],
            [
                16.8, 17.0, 17.4, 17.9, 18.5, 19.2, 19.9, 20.8, 21.8, 22.7, 23.5, 24.3, 24.9, 25.4,
            ],
            [
                18.5, 19.0, 19.7, 20.5, 21.4, 22.5, 23.6, 24.8, 25.9, 27.0, 27.9, 28.6, 29.2, 29.7,
            ],
        ],
        [
            [
                15.3, 15.4, 15.7, 16.1, 16.6, 17.2, 18.0, 18.8, 19.6, 20.2, 20.7, 21.0, 21.3, 21.4,
            ],
            [
                17.0, 17.3, 17.7, 18.3, 19.0, 19.9, 20.8, 21.8, 22.7, 23.5, 24.1, 24.5, 24.8, 25.0,
            ],
            [
                19.2, 19.8, 20.6, 21.5, 22.6, 23.7, 25.0, 26.2, 27.3, 28.2, 28.9, 29.3, 29.5, 29.7,
            ],
        ],
    ];
    /// Median and deviation of the logarithm at 21, 30, 40 ... 80 and over.
    const ADULTS: [[[f64; 8]; 2]; 2] = [
        [
            [23.39, 25.19, 25.68, 26.54, 26.94, 27.09, 26.78, 25.76],
            [0.173, 0.140, 0.128, 0.129, 0.134, 0.123, 0.120, 0.123],
        ],
        [
            [20.70, 23.07, 24.06, 25.24, 25.50, 26.34, 26.17, 25.21],
            [0.247, 0.210, 0.187, 0.170, 0.177, 0.173, 0.153, 0.179],
        ],
    ];
    of_sex(presentation, |sex| {
        if age < ADULT {
            // Of the Spanish children from 6 to 9 years, 36.1 % are more than
            // one deviation over the reference, and 15.9 % more than two
            // (ALADINO 2023). Young adults are closer to it.
            const FROM: f64 = 0.356;
            let more = 1.0 - 0.6 * smoothstep(9.0, 18.0, age.into());
            let steps = if deviations > FROM { 1.556 } else { 1.1 };
            let heavier = 1.0 + (deviations - FROM) * steps;
            let z = lerp(deviations, heavier, more);
            let [middle, one, two] = [0, 1, 2].map(|k| at(&YOUNG[sex][k], 6, age));
            // Steps grow with every deviation.
            let up = (one / middle).ln();
            let more = (two / one).ln() - up;
            let bend = if z > 0.0 { more * 0.5 * (z - 1.0) } else { 0.0 };
            return middle * ((up + bend) * z).exp();
        }
        let place = ((f64::from(age) - 20.0) / 10.0).clamp(0.0, 7.0);
        let k = (place as usize).min(6);
        let [middle, spread] =
            [0, 1].map(|n| lerp(ADULTS[sex][n][k], ADULTS[sex][n][k + 1], place - k as f64));
        middle * (spread * deviations).exp()
    })
}

/// Level of [`crate::Measure::Weight`] that gives a body mass index: what the
/// bodies of `body-core` weigh at 0, 25, 50, 75 and 100, measured there by the
/// test `weigh`.
pub(crate) fn weight(mass: f64, age: u8, presentation: Presentation) -> f64 {
    const AGES: [f64; 9] = [6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 60.0, 80.0];
    const MASS: [[[f64; 5]; 9]; 2] = [
        [
            [11.2, 13.4, 15.9, 22.1, 29.5],
            [12.6, 14.7, 17.0, 22.8, 29.5],
            [14.6, 16.7, 19.1, 24.3, 30.2],
            [15.7, 18.3, 21.1, 26.4, 32.4],
            [17.8, 21.1, 24.7, 30.1, 36.0],
            [19.4, 23.2, 27.4, 32.8, 38.6],
            [19.8, 23.6, 27.9, 33.2, 38.9],
            [20.0, 23.9, 28.1, 33.4, 39.2],
            [19.9, 23.6, 27.8, 33.0, 38.6],
        ],
        [
            [9.9, 12.4, 15.2, 23.2, 33.5],
            [10.5, 13.0, 15.8, 23.6, 33.5],
            [13.6, 16.1, 18.9, 25.1, 32.4],
            [15.4, 18.3, 21.5, 27.1, 33.5],
            [17.1, 20.4, 23.9, 29.0, 34.5],
            [17.7, 21.0, 24.7, 29.6, 35.0],
            [17.8, 21.2, 24.8, 29.7, 34.9],
            [18.8, 22.3, 26.0, 30.9, 36.2],
            [19.5, 22.9, 26.6, 31.5, 36.8],
        ],
    ];
    let age = f64::from(age).clamp(AGES[0], AGES[8]);
    let k = AGES[1..8].iter().filter(|&&other| other <= age).count();
    let t = (age - AGES[k]) / (AGES[k + 1] - AGES[k]);
    let own: [f64; 5] = std::array::from_fn(|level| {
        of_sex(presentation, |sex| {
            lerp(MASS[sex][k][level], MASS[sex][k + 1][level], t)
        })
    });
    let step = own[1..4].iter().filter(|&&other| other <= mass).count();
    25.0 * (step as f64 + (mass - own[step]) / (own[step + 1] - own[step]))
}

/// How much of the way back from the head of an adult to that of a child of 10
/// years: 1 at that age, more before it and 0 for adults.
///
/// It is what the distance from sellion to chin, compared with the breadth of
/// the head, says (Snyder et al. 1977: from 0.640 at 6 to 0.750 at 18 years).
pub(crate) fn childhood(age: u8, presentation: Presentation) -> f64 {
    const AMOUNT: [f64; 13] = [
        1.60, 1.42, 1.25, 1.10, 0.95, 0.80, 0.66, 0.50, 0.34, 0.22, 0.12, 0.05, 0.0,
    ];
    if age >= ADULT {
        return 0.0;
    }
    // Girls grow up earlier: at 12 they have the share of their final stature
    // that boys have at 14.
    let ahead = of_sex(presentation, |sex| [-0.8, 0.8][sex]);
    let ahead = ahead * smoothstep(9.0, 12.0, age.into());
    let place = (f64::from(age) + 0.5 + ahead - 6.0).clamp(0.0, 12.0);
    let k = (place as usize).min(11);
    lerp(AMOUNT[k], AMOUNT[k + 1], place - k as f64)
}

/// How much of the way from the body of an adult to that of the children of
/// 1.35 m that `body-core` has: what the stature says or, once they are nearly
/// as tall as adults, what is left of puberty.
pub(crate) fn young_body(age: u8, presentation: Presentation) -> f64 {
    if age >= ADULT {
        return 0.0;
    }
    let grown = stature(30, presentation).0;
    let small = (grown - stature(age, presentation).0) / (grown - 135.0);
    small
        .max(0.8 * (1.0 - maturity(age, presentation)))
        .clamp(0.0, 1.25)
}

/// Breadth of the head compared with that at 18 years.
pub(crate) fn head_breadth(age: u8) -> f64 {
    const BREADTH: [f64; 13] = [
        13.9, 14.1, 14.2, 14.3, 14.4, 14.5, 14.6, 14.7, 14.8, 14.95, 15.1, 15.15, 15.2,
    ];
    if age >= ADULT {
        return 1.0;
    }
    at(&BREADTH, 6, age) / BREADTH[12]
}

/// How much of the difference between men and women there is: none in small
/// children, all of it in adults.
pub(crate) fn maturity(age: u8, presentation: Presentation) -> f64 {
    let starts = of_sex(presentation, |sex| [11.0, 9.5][sex]);
    smoothstep(starts, starts + 6.0, f64::from(age) + 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Presentation::{Feminine, Masculine};

    #[test]
    fn people_grow_and_then_stay() {
        for presentation in [Masculine, Feminine] {
            for age in 6..18 {
                assert!(stature(age, presentation).0 < stature(age + 1, presentation).0 + 0.05);
                assert!(childhood(age, presentation) >= childhood(age + 1, presentation));
                assert!(head_breadth(age) <= head_breadth(age + 1));
            }
            assert_eq!(childhood(18, presentation), 0.0);
            assert_eq!(maturity(40, presentation), 1.0);
            assert_eq!(maturity(8, presentation), 0.0);
        }
        // Medians of the reference at 10.5 years.
        assert!((stature(10, Masculine).0 - 140.45).abs() < 0.01);
        // Those born in 1950 are shorter than their grandchildren.
        assert!((stature(76, Masculine).0 - 170.2).abs() < 0.01);
    }

    #[test]
    fn overweight_has_the_shares_of_the_surveys() {
        // The middle of 100 equal parts of the normal distribution.
        let parts: Vec<f64> = (0..400)
            .map(|k| {
                let wanted = (f64::from(k) + 0.5) / 400.0;
                let (mut low, mut high) = (-5.0f64, 5.0f64);
                for _ in 0..50 {
                    let middle = (low + high) / 2.0;
                    // Logistic approximation of Bowling et al. (2009).
                    let below = 1.0 / (1.0 + (-0.07056 * middle.powi(3) - 1.5976 * middle).exp());
                    if below < wanted {
                        low = middle
                    } else {
                        high = middle
                    }
                }
                low
            })
            .collect();
        let share = |age, presentation, limit: f64| {
            let over = |z: &&f64| body_mass(age, presentation, **z) >= limit;
            parts.iter().filter(over).count() as f64 / 4.0
        };
        // INE 2023: overweight and obesity together, and obesity.
        assert!((share(50, Masculine, 25.0) - 67.8).abs() < 1.5);
        assert!((share(50, Masculine, 30.0) - 17.1).abs() < 1.5);
        assert!((share(70, Feminine, 25.0) - 61.8).abs() < 1.5);
        assert!((share(70, Feminine, 30.0) - 22.7).abs() < 1.5);
        // ALADINO 2023: 36.1 % and 15.9 % at 6 to 9 years. One and two
        // deviations at 7.5 years are 17.2 and 19.35 for boys.
        assert!((share(7, Masculine, 17.2) - 36.1).abs() < 2.0);
        assert!((share(7, Masculine, 19.35) - 15.9).abs() < 2.0);
    }
}
