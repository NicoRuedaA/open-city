//! Bodies: usual ones, chosen ones and their codes.

use face_core::{CodeError, Measure, Physique, Presentation, Profile};

#[test]
fn usual_bodies_follow_the_statistics() {
    for (presentation, mean, spread) in [
        (Presentation::Masculine, 176.1, 6.9),
        (Presentation::Feminine, 162.0, 6.4),
    ] {
        let heights: Vec<f64> = (0..4000)
            .map(|seed| Profile::new(seed, 25, presentation).physique())
            .map(|body| f64::from(body.get(Measure::Height)))
            .collect();
        let count = heights.len() as f64;
        let found = heights.iter().sum::<f64>() / count;
        let squares = heights.iter().map(|h| (h - found).powi(2)).sum::<f64>();
        assert!((found - mean).abs() < 0.5, "mean {found}");
        assert!(((squares / count).sqrt() - spread).abs() < 0.4);
    }
    // Players put on weight with the years.
    let weight = |age| {
        let bodies = (0..500).map(|seed| Profile::new(seed, age, Presentation::Masculine));
        let sum: u32 = bodies
            .map(|p| u32::from(p.physique().get(Measure::Weight)))
            .sum();
        f64::from(sum) / 500.0
    };
    assert!(weight(50) > weight(25) + 5.0);
}

#[test]
fn only_chosen_bodies_change_the_code() {
    let varied = Profile::new(11, 30, Presentation::Feminine);
    for profile in [varied, Profile::classic(11, 30, Presentation::Feminine)] {
        let plain = profile.to_string();
        assert!(!plain.starts_with("SF5"));
        assert_eq!(plain.parse(), Ok(profile));

        let body = profile
            .physique()
            .with(Measure::Height, 201)
            .with(Measure::Waist, 0);
        let chosen = profile.with_physique(body);
        let code = chosen.to_string();
        assert!(code.starts_with("SF5~"), "{code}");
        assert_eq!(code.parse(), Ok(chosen));
        assert_eq!(code.parse::<Profile>().unwrap().physique(), body);
        assert_eq!(chosen.with_usual_physique().to_string(), plain);

        let mistyped = code.replace("c9", "c8");
        assert_ne!(mistyped, code);
        assert_eq!(mistyped.parse::<Profile>(), Err(CodeError::Damaged));
    }
    for broken in ["SF5~", "SF5~a", "SF5~a~b", "SF5~é~b", "SF5~a~é~b"] {
        assert!(broken.parse::<Profile>().is_err(), "{broken}");
    }
}

#[test]
fn measures_stay_in_their_range() {
    let body = Physique::of(&Profile::new(5, 20, Presentation::Neutral));
    assert_eq!(body.with(Measure::Height, 255).get(Measure::Height), 210);
    assert_eq!(body.with(Measure::Height, 0).get(Measure::Height), 100);
    assert_eq!(body.with(Measure::Legs, 101).get(Measure::Legs), 100);
}
