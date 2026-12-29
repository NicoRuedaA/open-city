//! The people of a town: who they are, what they may have, and their codes.

use std::ops::RangeInclusive;

use face_core::{
    ADULT, CITIZEN_AGES, Detail, Extra, FaceGenerator, Feature, Measure, Presentation, Profile,
};

fn town(count: u32) -> impl Iterator<Item = Profile> {
    (0..count).map(Profile::someone)
}

fn share(people: &[Profile], is: impl Fn(&Profile) -> bool) -> f64 {
    people.iter().filter(|person| is(person)).count() as f64 / people.len() as f64 * 100.0
}

/// Everything that nobody under 18 may have, whatever is asked for.
fn check_minor(person: &Profile) {
    assert!(person.is_minor());
    assert_eq!(person.extra(Extra::Trade), 0, "{person}");
    for item in Extra::TATTOOS {
        assert_eq!(person.extra(item), 0, "{} {person}", item.key());
    }
    if person.age() < 16 {
        assert_eq!(person.get(Feature::Beard), 0, "{person}");
        assert_eq!(person.extra(Extra::Baldness), 0, "{person}");
        assert_eq!(person.extra(Extra::Sideburns), 0, "{person}");
    }
}

#[test]
fn codes_bring_the_same_person_back() {
    for person in town(3000) {
        let code = person.to_string();
        assert_eq!(code.parse::<Profile>().as_ref(), Ok(&person), "{code}");
        assert!(person.is_citizen());
        assert!(CITIZEN_AGES.contains(&person.age()));
    }
    // With a body and a trade of their own as well.
    let person = Profile::citizen(4, 40, Presentation::Feminine).working_as(3);
    let body = person.physique().with(Measure::Height, 171);
    let person = person.with_physique(body);
    assert_eq!(person.to_string().parse(), Ok(person));
    // Every age, also with other choices.
    for age in CITIZEN_AGES {
        let person = Profile::citizen(9, age, Presentation::Neutral);
        assert_eq!(person.age(), age);
        assert_eq!(person.to_string().parse(), Ok(person));
    }
}

#[test]
fn players_are_still_from_16_to_60() {
    for (asked, age) in [(6, 16), (16, 16), (60, 60), (85, 60)] {
        let player = Profile::new(3, asked, Presentation::Masculine);
        assert_eq!(player.age(), age);
        assert!(!player.is_citizen());
    }
}

#[test]
fn minors_have_nothing_of_adults() {
    for person in town(20_000).filter(Profile::is_minor) {
        check_minor(&person);
    }
    for seed in 0..40 {
        for age in *CITIZEN_AGES.start()..ADULT {
            let mut child = Profile::citizen(seed, age, Presentation::Masculine);
            for &item in Extra::ALL {
                child = child.with_extra(item, 1 + (seed % 4) as u8);
            }
            child = child.with(Feature::Beard, 3).working_as(1);
            check_minor(&child);
            // Neither when the adult gets younger.
            let adult = Profile::citizen(seed, 45, Presentation::Masculine).working_as(4);
            check_minor(&adult.with(Feature::Beard, 3).with_age(age));
        }
    }
}

#[test]
fn a_town_has_the_people_of_spain() {
    let people: Vec<_> = town(40_000).collect();
    let aged = |ages: RangeInclusive<u8>| share(&people, |person| ages.contains(&person.age()));
    // INE, 1 January 2026, of those from 6 to 84 years.
    for (ages, wanted) in [
        (6..=14, 9.0),
        (15..=29, 18.1),
        (30..=64, 53.7),
        (65..=84, 19.2),
    ] {
        let own = aged(ages.clone());
        assert!((own - wanted).abs() < 0.8, "{ages:?}: {own:.1} %");
    }
    let women = share(&people, |p| p.presentation() == Presentation::Feminine);
    assert!((women - 50.4).abs() < 1.2, "{women:.1} %");
    let adults: Vec<_> = people.iter().copied().filter(|p| !p.is_minor()).collect();
    let workers = share(&adults, |p| p.extra(Extra::Trade) != 0);
    assert!((7.0..13.0).contains(&workers), "{workers:.1} %");
    // Severi et al. 2003.
    let men = |ages: RangeInclusive<u8>| -> Vec<Profile> {
        let own = people.iter().copied();
        own.filter(|p| ages.contains(&p.age()) && p.presentation() == Presentation::Masculine)
            // A shaved head does not tell.
            .filter(|p| p.get(Feature::HairVisible) == 1)
            .collect()
    };
    let bald = share(&men(40..=55), |p| p.extra(Extra::Baldness) != 0);
    assert!((bald - 31.0).abs() < 4.0, "{bald:.1} %");
    let bald = share(&men(65..=69), |p| p.extra(Extra::Baldness) != 0);
    assert!((bald - 53.0).abs() < 5.0, "{bald:.1} %");
}

#[test]
fn faces_grow_as_measured() {
    let faces = FaceGenerator::new();
    // Breadth of the head, and sellion to chin, of the same 24 people (m).
    let measure = |age: u8| {
        let own = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..4)
                .map(|part| {
                    let faces = &faces;
                    scope.spawn(move || {
                        let mut sum = [0.0; 2];
                        for seed in (part..24).step_by(4) {
                            let kinds = [Presentation::Masculine, Presentation::Feminine];
                            let person =
                                Profile::citizen(seed * 71, 30, kinds[seed as usize / 4 % 2]);
                            let person = person.with_age(age);
                            let face = faces.generate(&person, Detail::Reduced);
                            let [top, low] = [27, 8].map(|k| face.landmarks[k]);
                            let long: f64 = (0..3).map(|k| (top[k] - low[k]).powi(2)).sum();
                            let skin = &faces.topology().parts.skin;
                            let skin = skin.start as usize..skin.end as usize;
                            let above = top[1] as f32 + 0.035..top[1] as f32 + 0.06;
                            let wide = (faces.topology().indices[skin].iter())
                                .map(|&v| face.positions[v as usize])
                                .filter(|point| above.contains(&point[1]))
                                .fold(0.0, |most: f32, point| most.max(point[0].abs()));
                            sum[0] += 2.0 * f64::from(wide) * person.head_growth();
                            sum[1] += long.sqrt() * person.head_growth();
                        }
                        sum
                    })
                })
                .collect();
            let parts = threads.into_iter().map(|thread| thread.join().unwrap());
            parts.fold([0.0; 2], |a, b| [a[0] + b[0], a[1] + b[1]])
        });
        own.map(|sum| sum / 24.0)
    };
    let adult = measure(18);
    // Snyder et al. 1977, compared with 17.5 to 19 years.
    for (age, wanted) in [
        (6, [0.921, 0.794]),
        (10, [0.951, 0.877]),
        (14, [0.977, 0.952]),
    ] {
        let own = measure(age);
        for k in 0..2 {
            let ratio = own[k] / adult[k];
            assert!((ratio / wanted[k] - 1.0).abs() < 0.03, "{age}: {ratio:.3}");
        }
    }
}
