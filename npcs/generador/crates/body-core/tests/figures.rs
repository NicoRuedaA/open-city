//! Players from head to toe: joined at the neck, dressed, and of their size.

use std::collections::HashMap;

use body_core::{BodyGenerator, Clothes, Figure, Look, Material, Pose};
use face_core::{Detail, Expression, FaceGenerator, Gaze, Measure, Presentation, Profile};

fn profiles(count: u32) -> Vec<Profile> {
    let kinds = [
        Presentation::Masculine,
        Presentation::Feminine,
        Presentation::Neutral,
    ];
    (0..count)
        .map(|seed| Profile::new(seed, 16 + (seed * 2) as u8, kinds[seed as usize % 3]))
        .chain([Profile::classic(3, 25, Presentation::Neutral)])
        .collect()
}

/// People of every age who are not players.
fn citizens(count: u32) -> Vec<Profile> {
    let kinds = [Presentation::Masculine, Presentation::Feminine];
    let ages = [6, 8, 10, 12, 14, 17, 40, 65, 85];
    (0..count)
        .map(|seed| {
            let age = ages[seed as usize % ages.len()];
            Profile::citizen(seed * 31 + 2, age, kinds[seed as usize % 2])
        })
        .collect()
}

fn look(profile: &Profile, clothes: Clothes, pose: Pose) -> Look {
    Look {
        expression: Expression::of(profile),
        gaze: Gaze::of(profile),
        clothes,
        pose,
        moment: None,
        turn: 0,
        bust: false,
        detail: Detail::Reduced,
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

#[test]
fn the_neck_joins_the_body() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let topology = faces.topology();
    let skin = topology.parts.skin.start as usize..topology.parts.skin.end as usize;
    for profile in profiles(24).into_iter().chain(citizens(18)) {
        let look = look(&profile, Clothes::Kit, Pose::Standing);
        let figure = bodies.generate_with(&faces, &profile, look);
        // Without the hat, which nobody wears in a match and presses the ears.
        let plain = faces.generate(&profile.on_the_pitch(), Detail::Reduced);
        // From the jaw up it is the face of the portraits.
        let both = figure.face.positions.iter().zip(&plain.positions);
        for (vertex, (a, b)) in both.enumerate() {
            if topology.template[vertex][1] > 0.24 {
                assert_eq!(a, b, "{profile}");
            }
        }
        // No crease in what the collar leaves bare: neighboring triangles of
        // the neck point nearly the same way.
        let mut sides: HashMap<(u32, u32), [f64; 3]> = HashMap::new();
        for corners in topology.indices[skin.clone()].as_chunks::<3>().0 {
            let [a, b, c] = corners.map(|v| topology.sources[v as usize]);
            let corner = corners.map(|v| figure.face.positions[v as usize].map(f64::from));
            if corner
                .iter()
                .any(|&p| p[1] > 0.18 || figure.face.bust.above_collar(p) < 0.0)
            {
                continue;
            }
            let side =
                |k: usize| -> [f64; 3] { std::array::from_fn(|n| corner[k][n] - corner[0][n]) };
            let (u, v) = (side(1), side(2));
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let size = cross.iter().map(|k| k * k).sum::<f64>().sqrt();
            let normal = cross.map(|k| k / size);
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if let Some(other) = sides.insert((from.min(to), from.max(to)), normal) {
                    let cosine: f64 = (0..3).map(|k| normal[k] * other[k]).sum();
                    let angle = cosine.clamp(-1.0, 1.0).acos().to_degrees();
                    assert!(angle < 35.0, "{angle:.1} at {:.3?}: {profile}", corner[0]);
                }
            }
        }
        assert!(!sides.is_empty());
    }
}

/// Vertices made of a material.
fn made_of(figure: &Figure, material: Material) -> impl Iterator<Item = usize> {
    let surface = figure.body.surface.iter().enumerate();
    surface
        .filter(move |(_, surface)| surface[0] == f32::from(material as u8))
        .map(|(v, _)| v)
}

#[test]
fn all_clothes_and_poses_work() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let some: Vec<_> = profiles(5).into_iter().chain(citizens(6)).collect();
    for (number, pose) in Pose::ALL.into_iter().enumerate() {
        for clothes in Clothes::ALL {
            let profile = &some[(number + clothes as usize) % some.len()];
            let look = look(profile, clothes, pose);
            let figure = bodies.generate_with(&faces, profile, look);
            let case = format!("{} {}: {profile}", clothes.key(), pose.key());
            let mesh = &figure.body;
            let count = mesh.positions.len();
            assert!(mesh.indices.iter().all(|&v| (v as usize) < count));
            for length in [
                mesh.normals.len(),
                mesh.uvs.len(),
                mesh.surface.len(),
                mesh.colors.len(),
            ] {
                assert_eq!(length, count);
            }
            let numbers = mesh
                .positions
                .iter()
                .chain(&mesh.normals)
                .chain(&mesh.colors);
            assert!(numbers.flatten().all(|value| value.is_finite()), "{case}");
            // It stands on the ground with its shoes, or jumps.
            let shoe = match clothes {
                Clothes::Kit => [Material::Boot; 4],
                Clothes::Street => [
                    Material::Sneaker,
                    Material::Runner,
                    Material::HighTop,
                    Material::AnkleBoot,
                ],
            };
            let sole = shoe.into_iter().flat_map(|shoe| made_of(&figure, shoe));
            let sole = sole.map(|v| mesh.positions[v][1]);
            let sole = f64::from(sole.fold(f32::MAX, f32::min));
            let over = (sole - figure.ground) * figure.scale;
            let highest = match pose {
                Pose::Jumping => 0.27,
                Pose::Running | Pose::Sprinting => 0.12,
                _ => 0.03,
            };
            assert!((-0.03..highest).contains(&over), "{case}: {over} m");
            // Bare arms start under the sleeves.
            let tops = match clothes {
                Clothes::Kit => vec![Material::Jersey],
                Clothes::Street => vec![
                    Material::Cotton,
                    Material::TShirt,
                    Material::Sweatshirt,
                    Material::Hoodie,
                    Material::Shirt,
                    Material::Polo,
                    Material::TrackJacket,
                ],
            };
            let cloth = tops.into_iter().flat_map(|top| made_of(&figure, top));
            let cloth: Vec<_> = cloth.map(|v| mesh.positions[v]).collect();
            for v in made_of(&figure, Material::Skin) {
                let along = mesh.uvs[v][0];
                if along > 0.0 && along < 0.05 {
                    let near = cloth
                        .iter()
                        .map(|&point| distance(point, mesh.positions[v]));
                    let near = near.fold(f32::MAX, f32::min);
                    assert!(near < 0.06, "{case}: {near} at {:?}", mesh.positions[v]);
                }
            }
            // Nothing is torn or stretched out.
            for triangle in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = triangle.map(|v| mesh.positions[v as usize]);
                let longest = distance(a, b).max(distance(b, c)).max(distance(c, a));
                assert!(longest < 0.13, "{case}: {longest} at {a:?}");
            }
            if number == 0 {
                let again = bodies.generate_with(&faces, profile, look);
                assert_eq!(again.body.positions, mesh.positions, "{case}");
            }
        }
    }
}

#[test]
fn players_are_as_tall_as_they_say() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let profile = Profile::new(9, 28, Presentation::Masculine);
    let skin = &faces.topology().parts.skin;
    let skin = &faces.topology().indices[skin.start as usize..skin.end as usize];
    // From the soles to the top of the head (m).
    let tall = |height: u8| {
        let body = profile.physique().with(Measure::Height, height);
        let profile = profile.with_physique(body);
        let look = look(&profile, Clothes::Kit, Pose::Standing);
        let figure = bodies.generate_with(&faces, &profile, look);
        let points = skin.iter().map(|&v| figure.face.positions[v as usize][1]);
        (f64::from(points.fold(f32::MIN, f32::max)) - figure.ground) * figure.scale
    };
    let [short, middle, tall] = [150, 175, 200].map(tall);
    println!("{short:.3} {middle:.3} {tall:.3}");
    assert!((middle - short - 0.25).abs() < 0.01, "{short} {middle}");
    assert!((tall - middle - 0.25).abs() < 0.01, "{middle} {tall}");
}

#[test]
fn builds_change_the_girth() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let profile = Profile::new(21, 28, Presentation::Feminine);
    let width = |measure: Measure, value: u8| {
        let profile = profile.with_physique(profile.physique().with(measure, value));
        let look = look(&profile, Clothes::Kit, Pose::Standing);
        let figure = bodies.generate_with(&faces, &profile, look);
        let across = made_of(&figure, Material::Jersey)
            .filter(|&v| {
                let [along, height] = figure.body.uvs[v];
                along < 0.0 && (0.98..1.08).contains(&height)
            })
            .map(|v| figure.body.positions[v][0]);
        // The hips can stand to one side, so both ends count.
        let ends = across.fold((f32::MAX, f32::MIN), |(low, high), x| {
            (low.min(x), high.max(x))
        });
        f64::from(ends.1 - ends.0) * figure.scale
    };
    println!(
        "{:?}",
        [0, 100].map(|weight| width(Measure::Weight, weight))
    );
    assert!(width(Measure::Weight, 100) > width(Measure::Weight, 0) + 0.07);
    assert!(width(Measure::Waist, 100) > width(Measure::Waist, 0));
}

#[test]
fn rigs_fit_their_figures() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let topology = faces.topology();
    let gap = |a: [f64; 3], b: [f64; 3]| {
        let sum: f64 = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum();
        sum.sqrt()
    };
    for profile in profiles(6).into_iter().chain(citizens(9)) {
        let walking = look(&profile, Clothes::Street, Pose::Walking);
        let standing = look(&profile, Clothes::Street, Pose::Standing);
        let (figure, rig) = bodies.rigged(&faces, &profile, walking);
        // The pose of the look does not matter.
        let (other, _) = bodies.rigged(&faces, &profile, standing);
        assert_eq!(figure.body.positions, other.body.positions, "{profile}");

        let joints = rig.parents.len();
        assert_eq!(rig.rest.len(), joints);
        assert_eq!(rig.joints.len(), joints);
        assert_eq!(rig.turns.len(), joints);
        assert_eq!(rig.points.len(), rig.follows.len());
        assert_eq!(rig.points.len(), rig.places.len());
        assert_eq!(rig.share.len(), topology.points.len());
        // Bones turn, but keep their length.
        for (joint, parent) in rig.parents.iter().enumerate() {
            if let Some(parent) = *parent {
                let before = gap(rig.rest[joint], rig.rest[parent]);
                let after = gap(rig.joints[joint], rig.joints[parent]);
                assert!((before - after).abs() < 1e-6, "bone {joint}: {profile}");
            }
        }
        for turn in &rig.turns {
            let size: f32 = turn.iter().map(|k| k * k).sum();
            assert!((size - 1.0).abs() < 1e-3, "{profile}");
        }
        for (point, follows) in rig.follows.iter().enumerate() {
            assert!(follows.iter().all(|&(joint, _)| joint < joints));
            let sum: f32 = follows.iter().map(|(_, share)| share).sum();
            // Only the head has points without a joint.
            assert!(
                (sum - 1.0).abs() < 0.02 || (follows.is_empty() && point < rig.share.len()),
                "point {point} follows {sum}: {profile}"
            );
        }
        // The parts add nothing but the twist, and follow from the joints.
        let parts = rig.parts_at(&rig.turns);
        assert_eq!(parts.len(), rig.parts.len());
        for (own, wanted) in parts.iter().zip(&rig.part_turns) {
            let same: f32 = own.iter().zip(wanted).map(|(a, b)| a * b).sum();
            let apart = 2.0 * same.abs().min(1.0).acos().to_degrees();
            assert!(apart < 7.0, "{apart} degrees apart: {profile}");
        }
        for (joints, parts) in rig.follows.iter().zip(&rig.follows_parts) {
            let above = parts
                .iter()
                .map(|&(part, share)| (rig.parts[part].joint, share));
            assert!(above.eq(joints.iter().copied()));
        }
        let shift = |k: usize| rig.joints[0][k] - rig.rest[0][k];
        for (own, wanted) in rig.joints_at(&rig.turns).iter().zip(&rig.joints) {
            let own = std::array::from_fn(|k| own[k] + shift(k));
            assert!(gap(own, *wanted) < 1e-5, "{profile}");
        }
        // The points of the head are those of the face.
        for (&vertex, &point) in topology.points.iter().zip(&rig.points) {
            let own = figure.face.positions[vertex as usize].map(f64::from);
            assert!(gap(own, point) < 1e-6, "{profile}");
        }
    }
}

#[test]
fn people_move_without_jumps() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    for profile in profiles(3).into_iter().chain(citizens(4)) {
        let look = look(&profile, Clothes::Street, Pose::Standing);
        let (_, rig) = bodies.rigged(&faces, &profile, look);
        for pose in Pose::ALL {
            let (seconds, loops) = bodies.seconds(&profile, pose);
            let frames = bodies.motion(&faces, &profile, pose, 60.0);
            assert_eq!(frames.len(), (seconds * 60.0).round() as usize + 1);
            let places = |frame: &body_core::Frame| {
                let mut places = rig.joints_at(&frame.turns);
                let up = frame.hips - places[0][1];
                places.iter_mut().for_each(|place| place[1] += up);
                places
            };
            let all: Vec<_> = frames.iter().map(places).collect();
            let gap = |a: [f64; 3], b: [f64; 3]| {
                let sum: f64 = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum();
                sum.sqrt()
            };
            for pair in all.windows(2) {
                for (joint, (&a, &b)) in pair[0].iter().zip(&pair[1]).enumerate() {
                    // The feet of a sprinter are at 15 m/s when they come ahead.
                    let fast = gap(a, b) * 60.0;
                    assert!(
                        fast < 18.0,
                        "{pose:?}: joint {joint} at {fast} m/s: {profile}"
                    );
                }
            }
            if loops {
                let (first, last) = (&all[0], &all[all.len() - 1]);
                for (&a, &b) in first.iter().zip(last) {
                    assert!(gap(a, b) < 0.002, "{pose:?} jumps {}: {profile}", gap(a, b));
                }
            }
            for places in &all {
                let ankles = places[58][1].min(places[62][1]);
                // Over the ground, and near it unless they run or jump.
                assert!(ankles > 0.02, "{pose:?}: ankle at {ankles} m: {profile}");
                let flies = matches!(pose, Pose::Running | Pose::Sprinting | Pose::Jumping);
                assert!(
                    flies || ankles < 0.20,
                    "{pose:?}: ankle at {ankles} m: {profile}"
                );
            }
        }
    }
}

#[test]
fn people_walk_and_run_at_real_speeds() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    for profile in profiles(3).into_iter().chain(citizens(4)) {
        let look = look(&profile, Clothes::Street, Pose::Standing);
        let scale = bodies.wearing(&faces, &profile, look, &[]).scale;
        let speed = |pose| bodies.speed(&faces, &profile, pose) * scale;
        let [walk, run, sprint] = [Pose::Walking, Pose::Running, Pose::Sprinting].map(speed);
        println!("{walk:.2} {run:.2} {sprint:.2} m/s: {profile}");
        assert!((0.7..2.0).contains(&walk), "walks at {walk} m/s: {profile}");
        assert!((1.8..5.5).contains(&run), "runs at {run} m/s: {profile}");
        assert!(
            (3.0..9.5).contains(&sprint),
            "sprints at {sprint} m/s: {profile}"
        );
        assert_eq!(speed(Pose::Standing), 0.0);
        let frames = bodies.motion(&faces, &profile, Pose::Walking, 30.0);
        assert!(frames[0].ahead == 0.0 && frames[1].ahead > 0.0);
    }
}
