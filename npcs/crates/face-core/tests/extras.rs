//! Later options: codes, frequencies, kits and squads.

use std::collections::{BTreeMap, BTreeSet};

use face_core::{CodeError, Extra, Feature, Presentation, Profile, Strip, Team, hash_seed};

const PRESENTATIONS: [Presentation; 3] = [
    Presentation::Masculine,
    Presentation::Feminine,
    Presentation::Neutral,
];

/// Many new players of one presentation, of 16 to 40 years.
fn crowd(presentation: Presentation, count: u32) -> Vec<Profile> {
    let seed = |index: u32| hash_seed(&format!("crowd {index}"));
    let age = |index: u32| 16 + (seed(index) >> 7) as u8 % 25;
    (0..count)
        .map(|index| Profile::new(seed(index), age(index), presentation))
        .collect()
}

/// Options as usual as each other that would repeat as much.
fn effective<K: Ord>(values: impl Iterator<Item = K>) -> f64 {
    let mut counts = BTreeMap::new();
    let mut total = 0.0;
    for value in values {
        *counts.entry(value).or_insert(0.0) += 1.0;
        total += 1.0;
    }
    total * total / counts.values().map(|n: &f64| n * n).sum::<f64>()
}

fn share<'a>(
    players: impl IntoIterator<Item = &'a Profile>,
    test: impl Fn(&Profile) -> bool,
) -> f64 {
    let (mut yes, mut all) = (0.0, 0.0);
    for player in players {
        yes += f64::from(u8::from(test(player)));
        all += 1.0;
    }
    100.0 * yes / all
}

fn tattooed(player: &Profile) -> bool {
    Extra::TATTOOS.iter().any(|&item| player.extra(item) > 0)
}

#[test]
fn every_option_is_kept_in_the_code() {
    let mut player = Profile::new(7, 30, Presentation::Neutral).with(Feature::Scar, 1);
    player = player.with(Feature::HairVisible, 1);
    for &item in Extra::ALL {
        for value in 0..item.count() {
            let other = player.with_extra(item, value);
            let code = other.to_string();
            assert_eq!(code.parse(), Ok(other), "{code}");
            assert!(code.len() + 4 <= 255, "too long for a file name");
        }
        assert_eq!(
            player
                .with_extra(item, 255)
                .to_string()
                .parse::<Profile>()
                .map(|_| ()),
            Ok(())
        );
        assert!(!item.label(1).is_empty());
    }
}

#[test]
fn options_can_be_added_to_older_faces() {
    let code = "SF3~sports/default-v2~5sjnfn~w0~8c~o~f~be123c~0f172a~48460d0e51253f002a222d203c19263a3a2a472841~1smrnjo";
    let old: Profile = code.parse().unwrap();
    let marked = old.with_extra(Extra::TattooLeft, 9);
    let text = marked.to_string();
    assert!(text.starts_with("SF7~"));
    assert_eq!(text.parse(), Ok(marked));
    // Without it, the player is the one from before, with the code from before.
    let back = marked.with_extra(Extra::TattooLeft, 0);
    assert_eq!(back, old);
    assert!(back.to_string().starts_with("SF3~"));
    // The same with a body of its own.
    let own = marked.with_physique(marked.physique());
    assert!(own.to_string().starts_with("SF5~"));
    assert_eq!(own.to_string().parse(), Ok(own));
}

/// Touches by hand are only on faces that somebody touched, and codes from
/// before them say the same.
#[test]
fn nobody_has_a_touched_face_by_chance() {
    let touches = || {
        let first = [Extra::Average, Extra::EyeSize];
        first.into_iter().chain(Extra::measures().iter().copied())
    };
    assert_eq!(touches().count(), 21);
    for seed in 0..2_000 {
        for person in [
            Profile::new(seed, 30, Presentation::Neutral),
            Profile::someone(seed),
        ] {
            assert!(touches().all(|item| person.extra(item) == 0), "{person}");
            let touched = touches().fold(person, |own, item| own.with_extra(item, 9));
            let back = touches().fold(touched, |own, item| own.with_extra(item, 0));
            assert_eq!(back.to_string(), person.to_string());
        }
    }
    assert_eq!(Extra::NoseWidth.label(1), "-1.9");
    assert_eq!(Extra::NoseWidth.label(39), "+1.9");
    assert_eq!(Extra::NoseWidth.count(), 40);
}

#[test]
fn wrong_options_are_rejected() {
    let code = Profile::new(7, 30, Presentation::Neutral).to_string();
    for (index, letter) in code.char_indices().skip(4) {
        let other = if letter == '1' { "2" } else { "1" };
        let mut damaged = code.clone();
        damaged.replace_range(index..=index, other);
        assert!(damaged.parse::<Profile>().is_err(), "{damaged}");
    }
    assert_eq!("SF7~".parse::<Profile>(), Err(CodeError::Unrecognized));
}

#[test]
fn nobody_under_18_has_tattoos() {
    for seed in 0..2000 {
        let player = Profile::new(seed, 17, PRESENTATIONS[seed as usize % 3]);
        assert!(!tattooed(&player));
        assert!(!tattooed(&player.with_extra(Extra::TattooLeft, 5)));
        assert!(!tattooed(
            &Profile::new(seed, 25, player.presentation()).with_age(16)
        ));
    }
}

#[test]
fn few_players_repeat() {
    for (presentation, cuts, together) in [
        (Presentation::Masculine, 28.0, 15.0),
        (Presentation::Feminine, 18.0, 19.0),
    ] {
        let players = crowd(presentation, 20_000);
        let found = effective(players.iter().map(Profile::haircut));
        let shared: usize = (players.as_chunks::<25>().0.iter())
            .map(|team| {
                let cuts: Vec<_> = team.iter().map(Profile::haircut).collect();
                let twins = |cut| cuts.iter().filter(|&other| *other == cut).count() > 1;
                cuts.iter().filter(|&&cut| twins(cut)).count()
            })
            .sum();
        let shared = shared as f64 / 800.0;
        let kits = effective(players.iter().map(|player| {
            let kit = player.kit();
            let look = [Extra::Design, Extra::Shorts, Extra::Socks].map(|item| player.extra(item));
            (kit.primary.0, kit.secondary.0, look)
        }));
        let street = effective(players.iter().map(|player| {
            [
                Extra::StreetTop,
                Extra::StreetBottom,
                Extra::StreetShoes,
                Extra::StreetColor,
                Extra::BottomColor,
            ]
            .map(|item| player.extra(item))
        }));
        let marked = |player: &Profile, body: bool| {
            let hat = player.get(Feature::Headwear) != 0;
            player.get(Feature::Scar) == 1
                || player.get(Feature::Freckles) == 1
                || player.get(Feature::Glasses) == 1
                || (!body && player.extra(Extra::Earrings) > 0)
                || (!body && hat)
                || player.extra(Extra::Headband) > 0
                || player.extra(Extra::Vitiligo) > 0
                || player.extra(Extra::TattooNeck) > 0
                || (body && tattooed(player))
                || (body && player.extra(Extra::Role) > 0)
                || (body && player.extra(Extra::Sleeves) > 0)
        };
        let plain = |body| 100.0 - share(&players, |player| marked(player, body));
        println!(
            "{presentation:?}: {found:.1} cuts, {shared:.1} of 25 share one, {kits:.0} kits, \
             {street:.0} street clothes, without marks {:.1} % (head) {:.1} % (body)",
            plain(false),
            plain(true),
        );
        assert!(found >= cuts && shared <= together && kits >= 100.0);
        assert!(plain(false) <= 55.0 && plain(true) <= 42.0);
    }
}

#[test]
fn frequencies_follow_their_sources() {
    let all: Vec<Profile> = PRESENTATIONS
        .iter()
        .flat_map(|&presentation| crowd(presentation, 20_000))
        .collect();
    let adults: Vec<&Profile> = all.iter().filter(|player| player.age() >= 18).collect();
    let near = |name: &str, found: f64, wanted: f64, within: f64| {
        println!("{name}: {found:.2} % ({wanted} %)");
        assert!((found - wanted).abs() <= within, "{name}: {found}");
    };
    let any = |item: Extra| move |player: &Profile| player.extra(item) > 0;
    near(
        "tattoos",
        share(adults.iter().copied(), tattooed),
        34.0,
        1.0,
    );
    let marked: Vec<&Profile> = adults.iter().copied().filter(|p| tattooed(p)).collect();
    let arms = |p: &Profile| p.extra(Extra::TattooRight) + p.extra(Extra::TattooLeft) > 0;
    near("on arms", share(marked.iter().copied(), arms), 99.0, 1.0);
    near(
        "on legs",
        share(marked.iter().copied(), any(Extra::TattooLeg)),
        18.5,
        1.5,
    );
    near(
        "on the neck",
        share(marked.iter().copied(), any(Extra::TattooNeck)),
        12.0,
        1.0,
    );
    near(
        "in color",
        share(marked.iter().copied(), any(Extra::TattooInk)),
        17.0,
        1.0,
    );
    near("vitiligo", share(&all, any(Extra::Vitiligo)), 0.67, 0.15);
    near(
        "goalkeepers",
        share(&all, |p| p.extra(Extra::Role) >= 2),
        8.0,
        1.0,
    );
    near("earrings", share(&all, any(Extra::Earrings)), 12.0, 1.0);
    near("headbands", share(&all, any(Extra::Headband)), 4.0, 1.0);
    near("highlights", share(&all, any(Extra::Highlights)), 8.0, 1.0);
    near("sleeves", share(&all, any(Extra::Sleeves)), 25.0, 1.0);
    near("sunglasses", share(&all, any(Extra::Lenses)), 6.0, 1.0);
    near(
        "scars",
        share(&all, |p| p.get(Feature::Scar) == 1),
        7.0,
        1.0,
    );
    let skirts = |p: &Profile| p.extra(Extra::StreetBottom) >= 6;
    let women = all
        .iter()
        .filter(|p| p.presentation() == Presentation::Feminine);
    near("skirts and dresses", share(women, skirts), 25.0, 1.0);

    let men = |age: u8| -> Vec<Profile> {
        (0..20_000)
            .map(|k| Profile::new(hash_seed(&format!("man {k}")), age, Presentation::Masculine))
            .collect()
    };
    near(
        "bald at 35",
        share(&men(35), any(Extra::Baldness)),
        12.9,
        1.0,
    );
    near(
        "bald at 50",
        share(&men(50), any(Extra::Baldness)),
        12.9,
        1.0,
    );
    near(
        "bald at 24",
        share(&men(24), any(Extra::Baldness)),
        1.4,
        0.4,
    );
}

#[test]
fn numbers_can_be_read_on_every_kit() {
    let mut lowest = f64::INFINITY;
    for seed in 0..10_000u32 {
        let seed = hash_seed(&format!("kit {seed}"));
        let player = Profile::new(seed, 25, PRESENTATIONS[seed as usize % 3]);
        let strip = Strip::of(&player);
        let number = strip.number.unwrap();
        // Number 1 is a goalkeeper's.
        assert!(number.value != 1 || strip.goalkeeper);
        assert!((1..=99).contains(&number.value));
        assert!((20..=35).contains(&number.heights[0]));
        lowest = lowest.min(strip.contrast().unwrap());
    }
    println!("lowest contrast: {lowest:.1} L*");
    assert!(lowest >= 30.0);
}

#[test]
fn armbands_can_be_seen_on_every_sleeve() {
    let mut lowest = f64::INFINITY;
    for seed in 0..10_000u32 {
        let seed = hash_seed(&format!("kit {seed}"));
        let captain = Profile::new(seed, 25, Presentation::Neutral).with_extra(Extra::Role, 1);
        lowest = lowest.min(Strip::of(&captain).armband_contrast().unwrap());
    }
    println!("lowest difference of an armband: {lowest:.1}");
    assert!(lowest >= 30.0);
}

#[test]
fn goalkeepers_do_not_look_like_the_team() {
    for seed in 0..3000 {
        let player = Profile::new(seed, 25, Presentation::Neutral);
        let keeper = Strip::of(&player.with_extra(Extra::Role, 2));
        let other = Strip::of(&player.with_extra(Extra::Role, 0));
        assert!(![other.shirt, other.detail].contains(&keeper.shirt));
    }
}

#[test]
fn squads_have_what_the_rules_ask_for() {
    for seed in 0..if cfg!(debug_assertions) { 50 } else { 1000 } {
        let team = Team::new(seed, PRESENTATIONS[seed as usize % 3]);
        let players = team.profiles();
        assert_eq!(players.len(), 25);
        assert_eq!(players, team.profiles(), "always the same");
        let number = |player: &Profile| player.extra(Extra::Number);
        let numbers: BTreeSet<u8> = players.iter().map(number).collect();
        assert_eq!(numbers.len(), 25, "every number once");
        let captains = players.iter().filter(|p| p.extra(Extra::Role) % 2 == 1);
        assert_eq!(captains.count(), 1);
        let keepers = |p: &&Profile| p.extra(Extra::Role) >= 2;
        assert_eq!(players.iter().filter(keepers).count(), 3);
        assert!((players.iter().filter(|p| number(p) == 1)).all(|p| keepers(&p)));
        let mut looks = BTreeSet::new();
        let mut cuts = BTreeMap::new();
        for player in &players {
            assert_eq!(player.kit(), players[0].kit());
            assert_eq!(player.to_string().parse(), Ok(*player));
            *cuts.entry(player.haircut()).or_insert(0) += 1;
            let color = player.get(Feature::HairColor);
            assert!(looks.insert((player.haircut(), color, player.beard_cut())));
        }
        assert!(cuts.values().all(|&count| count <= 2));
    }
}
