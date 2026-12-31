//! The garments of the project on people.

use std::path::Path;

use body_core::{BodyGenerator, Clothes, Figure, Garment, GarmentKind, Look, Material, Pose};
use closet::Closet;
use face_core::{Detail, Expression, FaceGenerator, Gaze, Presentation, Profile};

const LOOK: Look = Look {
    expression: Expression::Neutral,
    gaze: Gaze::Ahead,
    clothes: Clothes::Street,
    pose: Pose::Standing,
    moment: None,
    turn: 0,
    bust: false,
    detail: Detail::Full,
};

fn closet() -> Closet {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../garments");
    Closet::in_folders(&[folder]).unwrap()
}

/// Somebody that a garment is made for.
fn wearer(garment: &Garment) -> Profile {
    let sex = garment.presentation.unwrap_or(Presentation::Masculine);
    let age = garment.ages.0.max(30).min(garment.ages.1);
    let profile = (1..200).map(|seed| Profile::citizen(seed, age, sex));
    let mut profile = profile.map(|own| match garment.trade {
        0 => own,
        trade => own.working_as(trade),
    });
    profile.find(|p| garment.suits(p)).unwrap()
}

fn made(figure: &Figure) -> usize {
    let number = Material::Made as i32;
    let surface = figure.body.surface.iter();
    surface.filter(|own| own[0] as i32 == number).count()
}

#[test]
fn every_garment_fits_somebody() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let closet = closet();
    assert!(closet.garments().len() >= 13);
    for garment in closet.garments() {
        let id = &garment.id;
        let figure = bodies.wearing(&faces, &wearer(garment), LOOK, &[garment]);
        assert_eq!(figure.worn.len(), 1, "{id}");
        let own = figure.worn[0].vertices.clone();
        assert_eq!(own.len(), made(&figure), "{id}");
        let points = &figure.body.positions[own.start as usize..own.end as usize];
        assert!(points.iter().flatten().all(|v| v.is_finite()), "{id}");
        let count = figure.body.positions.len() as u32;
        assert!(figure.body.indices.iter().all(|&v| v < count), "{id}");
        let kept = figure.body.indices.as_chunks::<3>().0.iter();
        let kept = kept.filter(|t| own.contains(&t[0])).count();
        let all = garment.shape.indices.len() / 3;
        assert!(
            kept * 10 >= all * 9,
            "{id} lost {} of {all} triangles",
            all - kept
        );
        // Nobody floats nor sinks: what they wear is around them.
        for axis in 0..3 {
            let far = points.iter().map(|p| p[axis].abs()).fold(0.0, f32::max);
            assert!(far < 1.8, "{id} reaches {far} m");
        }
    }
}

#[test]
fn who_wears_none_is_as_before() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let profile = Profile::citizen(7, 40, Presentation::Feminine);
    let plain = bodies.generate_with(&faces, &profile, LOOK);
    let dressed = bodies.wearing(&faces, &profile, LOOK, &[]);
    assert_eq!(plain.body.positions, dressed.body.positions);
    assert_eq!(plain.body.surface, dressed.body.surface);
    assert_eq!(made(&plain), 0);
}

#[test]
fn minors_and_players_wear_none() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let closet = closet();
    let all: Vec<&Garment> = closet.garments().iter().collect();
    let kid = Profile::citizen(676, 11, Presentation::Feminine);
    assert!(all.iter().all(|garment| !garment.suits(&kid)));
    assert!(bodies.wearing(&faces, &kid, LOOK, &all).worn.is_empty());
    let kit = Look {
        clothes: Clothes::Kit,
        ..LOOK
    };
    let adult = Profile::citizen(7, 30, Presentation::Feminine);
    assert!(bodies.wearing(&faces, &adult, kit, &all).worn.is_empty());
}

#[test]
fn a_uniform_is_only_for_its_trade() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let closet = closet();
    let all = closet.garments().iter();
    let (uniform, own): (Vec<&Garment>, Vec<&Garment>) = all.partition(|own| own.trade != 0);
    for sex in [Presentation::Feminine, Presentation::Masculine] {
        let citizen = Profile::citizen(7, 40, sex);
        let officer = citizen.working_as(1);
        assert!(uniform.iter().all(|garment| !garment.suits(&citizen)));
        assert!(own.iter().all(|garment| !garment.suits(&officer)));
        let whole: Vec<&Garment> = (uniform.iter().copied())
            .filter(|garment| garment.suits(&officer))
            .collect();
        let figure = bodies.wearing(&faces, &officer, LOOK, &whole);
        // Shirt, trousers, boots, belt and cap, which is the only one.
        assert_eq!(figure.worn.len(), 5);
        assert!(figure.face.hat.is_none());
    }
}

#[test]
fn heels_raise_the_wearer_but_not_the_moves() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let closet = closet();
    let heels = closet.find("high-heels").unwrap();
    assert_eq!(heels.kind, GarmentKind::Shoes);
    let profile = wearer(heels);
    let (flat, before) = bodies.rigged(&faces, &profile, LOOK);
    let (high, after) = bodies.rigged_wearing(&faces, &profile, LOOK, &[heels]);
    let raised = (flat.ground - high.ground) * flat.scale;
    assert!((0.03..0.11).contains(&raised), "{raised} m higher");
    assert_eq!(before.turns, after.turns);
}
