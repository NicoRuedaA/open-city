//! Faces with continuous traits, and their codes.

use std::collections::HashMap;

use face_core::{
    CodeError, Detail, Expression, FaceGenerator, Feature, Gaze, Muscles, Presentation, Profile,
    SkinDetail, SkinRegions, Trait, Variation,
};

const PRESENTATIONS: [Presentation; 3] = [
    Presentation::Masculine,
    Presentation::Feminine,
    Presentation::Neutral,
];

#[test]
fn codes_keep_every_trait() {
    for seed in 0..3000 {
        let age = 16 + (seed % 45) as u8;
        let profile = Profile::new(seed, age, PRESENTATIONS[seed as usize % 3]);
        let code = profile.to_string();
        assert!(code.starts_with("SF7~"));
        assert_eq!(code.parse(), Ok(profile), "{code}");
    }
}

#[test]
fn codes_from_before_distinctiveness_keep_their_face() {
    let code = "SF3~sports/default-v2~5sjnfn~w0~8c~o~f~be123c~0f172a~48460d0e51253f002a222d203c19263a3a2a472841~1smrnjo";
    let profile: Profile = code.parse().unwrap();
    let variation = profile.variation().unwrap();
    assert_eq!(variation.get(Trait::Asymmetry), 0x41);
    assert_eq!(variation.get(Trait::Distinctiveness), 0);
    assert_eq!(profile.to_string().parse(), Ok(profile));
    // It keeps the head shape, and the code, of its version.
    assert!(profile.to_string().starts_with("SF3~"));
    let changed = profile.with_trait(Trait::Moles, 3).with_age(40);
    assert!(changed.to_string().starts_with("SF3~"));
}

#[test]
fn new_faces_use_more_head_shapes() {
    let generator = FaceGenerator::new();
    let positions = |profile: &Profile| {
        generator
            .generate_with(profile, Expression::Neutral, Gaze::Ahead, Detail::Reduced)
            .positions
    };
    let broad = Profile::new(7, 30, Presentation::Neutral);
    let narrow = Profile::classic(7, 30, Presentation::Neutral).enriched();
    assert!(broad.to_string().starts_with("SF7~"));
    assert!(narrow.to_string().starts_with("SF3~"));
    let (a, b) = (positions(&broad), positions(&narrow));
    let farthest = a
        .iter()
        .zip(&b)
        .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt())
        .fold(0.0, f32::max);
    // Different, but still a head.
    assert!((0.002..0.03).contains(&farthest), "{farthest} m");
}

#[test]
fn distinctiveness_moves_faces_apart() {
    let generator = FaceGenerator::new();
    let spread = |level| {
        let faces: Vec<_> = (0..6)
            .map(|seed| {
                let profile = Profile::new(seed, 30, Presentation::Neutral)
                    .with_trait(Trait::Distinctiveness, level);
                let detail = Detail::Reduced;
                generator
                    .generate_with(&profile, Expression::Neutral, Gaze::Ahead, detail)
                    .positions
            })
            .collect();
        let mut total = 0.0;
        for (index, a) in faces.iter().enumerate() {
            for b in &faces[..index] {
                let pairs = a.as_flattened().iter().zip(b.as_flattened());
                total += pairs.map(|(a, b)| f64::from(a - b).powi(2)).sum::<f64>();
            }
        }
        total
    };
    let (average, striking) = (spread(0), spread(100));
    assert!(striking > average * 1.05, "{average} {striking}");
}

#[test]
fn every_trait_changes_the_code() {
    let profile = Profile::new(7, 30, Presentation::Neutral);
    for &item in Trait::ALL {
        let level = profile.variation().unwrap().get(item);
        let other = profile.with_trait(item, (level + 50) % 100);
        assert_ne!(other.to_string(), profile.to_string(), "{}", item.key());
        let clamped = profile.with_trait(item, 255);
        assert_eq!(clamped.variation().unwrap().get(item), Trait::MAX);
    }
}

#[test]
fn damaged_codes_are_rejected() {
    let code = Profile::new(7, 30, Presentation::Neutral).to_string();
    for (index, letter) in code.char_indices().skip(4) {
        let other = if letter == '1' { "2" } else { "1" };
        let mut damaged = code.clone();
        damaged.replace_range(index..=index, other);
        assert!(damaged.parse::<Profile>().is_err(), "{damaged}");
        assert!(code[..index].parse::<Profile>().is_err());
    }
    assert_eq!("SF3~".parse::<Profile>(), Err(CodeError::Unrecognized));
}

#[test]
fn classic_faces_stay_classic_until_enriched() {
    let classic = Profile::classic(7, 30, Presentation::Masculine);
    assert!(classic.variation().is_none());
    assert_eq!(classic.choices(Feature::Hair).len(), 12);
    // Values of later styles are not available.
    assert_eq!(classic.with(Feature::Hair, 15).get(Feature::Hair), 11);

    let enriched = classic.enriched();
    assert_eq!(enriched.choices(Feature::Hair).len(), 16);
    assert_eq!(enriched.enriched(), enriched);
    for &feature in Feature::ALL {
        assert_eq!(enriched.get(feature), classic.get(feature));
    }
    assert_eq!(
        classic.with_trait(Trait::Moles, 0).variation(),
        Some(&Variation::NEUTRAL)
    );
}

#[test]
fn neutral_traits_leave_the_classic_shape_and_colors() {
    let generator = FaceGenerator::new();
    let classic = Profile::classic(11, 24, Presentation::Neutral);
    let neutral = classic.with_trait(Trait::Moles, 0);
    // New faces have stronger expressions, close their lips without one and
    // have folds of their own over the eyes.
    let [a, b] = [classic, neutral].map(|profile| {
        generator.generate_with(&profile, Expression::Neutral, Gaze::Ahead, Detail::Reduced)
    });
    let mouth = a.landmarks[62];
    let eyes = [36, 42].map(|first| {
        let corners = [a.landmarks[first], a.landmarks[first + 3]];
        [0, 1].map(|axis| (corners[0][axis] + corners[1][axis]) / 2.0)
    });
    let (mut compared, mut moved) = (0u32, 0.0f32);
    for (a, b) in a.positions.iter().zip(&b.positions) {
        let [x, y] = [0, 1].map(|axis| (f64::from(a[axis]) - mouth[axis]).abs());
        let lid = eyes.iter().any(|eye| {
            let [x, y] = [0, 1].map(|axis| (f64::from(a[axis]) - eye[axis]).abs());
            x < 0.036 && y < 0.030
        });
        if !lid && (x > 0.05 || y > 0.036) {
            // What moves the lips and the lids fades out within 5 micrometers.
            assert!(
                (0..3).all(|axis| (a[axis] - b[axis]).abs() < 5e-6),
                "{a:?} {b:?}"
            );
            compared += 1;
        }
        moved = (0..3).fold(moved, |most, axis| most.max((a[axis] - b[axis]).abs()));
    }
    let share = f64::from(compared) / a.positions.len() as f64;
    // Most vertices of the head are around the eyes and the mouth.
    assert!(share > 0.3, "only {share:.3} compared");
    // Lids and lips settle, and teeth and gums stay behind them.
    assert!(moved < 0.011, "{moved}");
    // Fair skin is rosier in new faces.
    for (a, b, tolerance) in [
        (a.appearance.skin, b.appearance.skin, 0.05),
        (a.appearance.iris, b.appearance.iris, 1e-9),
        (a.appearance.hair.base, b.appearance.hair.base, 1e-9),
    ] {
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < tolerance));
    }
}

#[test]
fn extreme_traits_give_sound_geometry() {
    let generator = FaceGenerator::new();
    for level in [0, Trait::MAX] {
        for style in 0..16 {
            let mut profile = Profile::new(style, 60, PRESENTATIONS[style as usize % 3])
                .with(Feature::HairVisible, 1)
                .with(Feature::Hair, style)
                .with(Feature::Beard, style % 8);
            for &item in Trait::ALL {
                profile = profile.with_trait(item, level);
            }
            assert_eq!(profile.get(Feature::Hair), style);
            let face = generator.generate(&profile, Detail::Reduced);
            let finite = |points: &[[f32; 3]]| points.as_flattened().iter().all(|x| x.is_finite());
            assert!(finite(&face.positions) && finite(&face.normals));
            assert!(!face.hair.vertices.is_empty());
            assert!(
                face.hair
                    .vertices
                    .iter()
                    .chain(&face.beard.vertices)
                    .all(|vertex| vertex.position.iter().all(|x| x.is_finite()))
            );
        }
    }
}

#[test]
fn expressions_and_gazes_change_the_face_and_stay_finite() {
    let generator = FaceGenerator::new();
    for seed in 0..4 {
        let profile = Profile::new(seed, 30, PRESENTATIONS[seed as usize % 3]);
        let face = |expression, gaze| {
            let face = generator.generate_with(&profile, expression, gaze, Detail::Reduced);
            assert!(face.positions.iter().flatten().all(|v| v.is_finite()));
            face.positions
        };
        let still = face(Expression::Neutral, Gaze::Ahead);
        for expression in Expression::ALL.into_iter().skip(1) {
            assert!(face(expression, Gaze::Ahead) != still, "{expression:?}");
        }
        for gaze in Gaze::ALL.into_iter().skip(1) {
            assert!(face(Expression::Neutral, gaze) != still, "{gaze:?}");
        }
    }
}

#[test]
fn default_expressions_are_varied_and_classic_ones_unchanged() {
    let mut seen = std::collections::HashSet::new();
    let mut aside = 0;
    for seed in 0..1000 {
        let profile = Profile::new(seed, 25, Presentation::Neutral);
        seen.insert(Expression::of(&profile));
        aside += usize::from(Gaze::of(&profile) != Gaze::Ahead);
        let classic = Profile::classic(seed, 25, Presentation::Neutral);
        assert_eq!(Expression::of(&classic), Expression::ALL[seed as usize % 4]);
        assert_eq!(Gaze::of(&classic), Gaze::Ahead);
    }
    // Nobody laughs or speaks without a reason, such as a pose.
    assert_eq!(seen.len(), Expression::ALL.len() - 2);
    assert!(!seen.contains(&Expression::Joyful) && !seen.contains(&Expression::Talking));
    assert!((80..220).contains(&aside), "{aside}");
}

#[test]
fn presentation_shapes_new_faces() {
    let generator = FaceGenerator::new();
    let positions = |profile: Profile| {
        generator
            .generate_with(&profile, Expression::Neutral, Gaze::Ahead, Detail::Reduced)
            .positions
    };
    let new = |presentation| positions(Profile::new(5, 25, presentation));
    assert!(new(Presentation::Masculine) != new(Presentation::Feminine));
}

#[test]
fn every_hairstyle_grows_in_every_expression() {
    let generator = FaceGenerator::new();
    for style in 0..16 {
        let profile = Profile::new(40 + style, 45, PRESENTATIONS[style as usize % 3])
            .with(Feature::HairVisible, 1)
            .with(Feature::Hair, style);
        let expression = Expression::ALL[style as usize % Expression::ALL.len()];
        let face = generator.generate_with(&profile, expression, Gaze::Ahead, Detail::Reduced);
        assert!(face.hair.vertices.len() > 1000, "style {style}");
        let finite = |point: &[f32; 3]| point.iter().all(|x| x.is_finite());
        assert!(face.hair.vertices.iter().all(|v| finite(&v.position)));
    }
}

#[test]
fn codes_from_before_the_hair_traits_stay_the_same() {
    let code = "SF4~sports/default-v2~6bbq4y~13b~1g~q~f~111827~f97316~3340585c0f3f3308132d303b331f32282f26201c3539~0jo5stj";
    let profile: Profile = code.parse().unwrap();
    assert_eq!(profile.to_string(), code);
    for item in [
        Trait::HairWaves,
        Trait::HairFrizz,
        Trait::BrowDensity,
        Trait::LashDensity,
    ] {
        let variation = profile.variation().unwrap();
        assert_eq!(variation.get(item), Variation::NEUTRAL.get(item));
        let changed = profile.with_trait(item, 80);
        assert_eq!(changed.to_string().parse(), Ok(changed));
    }
}

#[test]
fn only_new_faces_wear_hats() {
    let generator = FaceGenerator::new();
    let classic = Profile::classic(11, 24, Presentation::Neutral);
    assert_eq!(classic.with(Feature::Headwear, 3), classic);
    let plain = classic.enriched();
    assert_eq!(plain.get(Feature::Headwear), 0);
    for value in 1..plain.choices(Feature::Headwear).len() as u32 {
        let profile = plain.with(Feature::Headwear, value);
        assert_eq!(profile.to_string().parse(), Ok(profile));
        let face = generator.generate(&profile, Detail::Reduced);
        let hat = face.hat.expect("a hat").mesh;
        assert!(
            hat.positions
                .iter()
                .flatten()
                .all(|value| value.is_finite())
        );
        // It sits on the head: over the eyes, and not higher than a top hat.
        let eyes = face.landmarks[37][1] as f32;
        let top = hat.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!(
            (0.08..0.2).contains(&(top - eyes)),
            "{value}: {}",
            top - eyes
        );
        // The hair stays under it.
        assert!(
            face.hair
                .vertices
                .iter()
                .all(|vertex| vertex.position[1] < top + 0.002)
        );
    }
}

#[test]
fn players_have_the_pores_of_different_people() {
    let count = 4000;
    for (presentation, large) in [
        (Presentation::Masculine, 0.3..0.55),
        (Presentation::Feminine, 0.15..0.45),
    ] {
        let mut people = [0; SkinDetail::PEOPLE as usize + 1];
        for seed in 0..count {
            let profile = Profile::new(seed, 26, presentation);
            let detail = SkinRegions::of(&profile).detail.expect("new faces");
            people[detail.person.map_or(4, usize::from)] += 1;
        }
        let share = |of: &[u32]| f64::from(of.iter().sum::<u32>()) / f64::from(count);
        assert!((share(&people[4..]) - 0.2).abs() < 0.03, "{people:?}");
        // Large pores are more common where the pores are more visible.
        assert!(large.contains(&share(&people[2..4])), "{people:?}");
        assert!(people.iter().all(|&of| of > count / 20), "{people:?}");
    }
}

#[test]
fn eyes_look_where_they_are_told() {
    let generator = FaceGenerator::new();
    for seed in 0..12 {
        let age = [17, 28, 45, 60][seed as usize % 4];
        let profile = Profile::new(seed * 71, age, PRESENTATIONS[seed as usize % 3]);
        let expression = Expression::ALL[seed as usize % 8];
        for (gaze, side, up) in [
            (Gaze::Ahead, 0.0, 0.0),
            (Gaze::Toward([12, -4]), 12.0, -4.0),
        ] {
            let face = generator.generate_with(&profile, expression, gaze, Detail::Reduced);
            for rig in &face.eyes.rigs {
                let [x, y, z] = rig.axis.map(f64::from);
                let now = [x.atan2(z), y.atan2(x.hypot(z))].map(f64::to_degrees);
                let off = (now[0] - side).hypot(now[1] - up);
                // Those of the model looked up by up to ten degrees.
                assert!(off < 1.0, "{profile} {expression:?} {gaze:?}: {now:?}");
            }
        }
    }
}

/// A game mixes the shapes itself, without this library.
#[test]
fn shapes_mix_into_expressions() {
    let generator = FaceGenerator::new();
    let topology = generator.topology();
    for profile in [
        Profile::new(5, 24, Presentation::Feminine),
        Profile::citizen(9, 71, Presentation::Masculine),
    ] {
        let shapes = generator.shapes(&profile);
        assert!(
            shapes
                .iter()
                .map(|shape| shape.name)
                .eq(Muscles::names().iter().copied())
        );
        let face = |muscles: Muscles| {
            let own = Expression::Own(muscles);
            let face = generator.generate_with(&profile, own, Gaze::Ahead, Detail::Full);
            face.positions
        };
        let still = face(Muscles::default());
        for (name, amount) in [
            ("lip_corner_puller", 0.5),
            ("jaw_drop", 0.5),
            ("eyes_closed", 1.0),
        ] {
            let muscles = Muscles::default().with(name, amount).expect("a muscle");
            let wanted = face(muscles);
            let mut mixed = still.clone();
            for shape in &shapes {
                let share = muscles.get(shape.name) as f32;
                if share == 0.0 {
                    continue;
                }
                let steps: HashMap<u32, [f32; 3]> = shape.moved.iter().copied().collect();
                for (point, source) in mixed.iter_mut().zip(&topology.sources) {
                    if let Some(step) = steps.get(source) {
                        point
                            .iter_mut()
                            .zip(step)
                            .for_each(|(own, step)| *own += step * share);
                    }
                }
            }
            // Teeth, tongue and the inside of the lips make way for each other,
            // which no mix does.
            let skin = &topology.indices[topology.parts.skin.start as usize..];
            let skin = &skin[..topology.parts.skin.len()];
            let farthest = |a: &[[f32; 3]]| {
                let gap = |&v: &u32| {
                    let (a, b) = (a[v as usize], wanted[v as usize]);
                    let square: f32 = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum();
                    square.sqrt()
                };
                // The second field: how much a vertex belongs to the mouth inside.
                let outside = |&&v: &&u32| topology.fields[v as usize][1] < 13;
                skin.iter().filter(outside).map(gap).fold(0.0, f32::max)
            };
            let (left, whole) = (farthest(&mixed), farthest(&still));
            println!("{name}: {left} of {whole} m");
            assert!(whole > 0.003, "{name}: only {whole} m: {profile}");
            assert!(left < 0.002, "{name}: {left} of {whole} m: {profile}");
        }
    }
}
