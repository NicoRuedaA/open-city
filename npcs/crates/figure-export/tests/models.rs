//! Models open in other programs, and move without coming apart.

use body_core::{BodyGenerator, Motion};
use face_core::{Extra, FaceGenerator, FaceMove, Presentation, Profile};
use face_render::{Renderer, headless};
use figure_export::{Exporter, HairShape, Options, Quality};
use glam::{Mat4, Quat, Vec3};

struct Model {
    document: gltf::Document,
    buffers: Vec<gltf::buffer::Data>,
}

struct Mesh {
    name: String,
    positions: Vec<Vec3>,
    joints: Vec<[u8; 4]>,
    weights: Vec<[f32; 4]>,
    indices: Vec<u32>,
    targets: usize,
}

impl Model {
    fn open(bytes: &[u8]) -> Self {
        let (document, buffers, images) = gltf::import_slice(bytes).expect("a valid file");
        // Locks have a picture of their own.
        let locks = document
            .meshes()
            .any(|mesh| mesh.name() == Some("HairLocks"));
        assert_eq!(images.len(), 7 + usize::from(locks));
        Self { document, buffers }
    }

    fn meshes(&self) -> Vec<Mesh> {
        let read = |mesh: gltf::Mesh| {
            let primitive = mesh.primitives().next().unwrap();
            let reader = primitive.reader(|buffer| Some(&self.buffers[buffer.index()]));
            let Some(gltf::mesh::util::ReadJoints::U8(joints)) = reader.read_joints(0) else {
                panic!("joints of {:?}", mesh.name());
            };
            Mesh {
                name: mesh.name().unwrap().to_owned(),
                positions: reader.read_positions().unwrap().map(Vec3::from).collect(),
                joints: joints.collect(),
                weights: reader.read_weights(0).unwrap().into_f32().collect(),
                indices: reader.read_indices().unwrap().into_u32().collect(),
                targets: primitive.morph_targets().len(),
            }
        };
        // What they hold is not on the skeleton.
        let nodes = self.document.nodes().filter(|node| node.skin().is_some());
        nodes.filter_map(|node| node.mesh()).map(read).collect()
    }

    /// Where the bones take their vertices at a moment of an animation, from 0
    /// to 1.
    fn bones(&self, animation: &gltf::Animation, moment: f32) -> Vec<Mat4> {
        use gltf::animation::util::ReadOutputs;
        let nodes: Vec<_> = self.document.nodes().collect();
        let own = |node: &gltf::Node| {
            let (place, turn, _) = node.transform().decomposed();
            (Vec3::from(place), Quat::from_array(turn))
        };
        let mut local: Vec<_> = nodes.iter().map(own).collect();
        for channel in animation.channels() {
            let node = channel.target().node().index();
            let reader = channel.reader(|buffer| Some(&self.buffers[buffer.index()]));
            let pick = |count: usize| (moment * (count - 1) as f32).round() as usize;
            match reader.read_outputs().unwrap() {
                ReadOutputs::Rotations(turns) => {
                    let turns: Vec<_> = turns.into_f32().collect();
                    local[node].1 = Quat::from_array(turns[pick(turns.len())]);
                }
                ReadOutputs::Translations(places) => {
                    let places: Vec<_> = places.collect();
                    local[node].0 = Vec3::from(places[pick(places.len())]);
                }
                _ => {}
            }
        }
        let skin = self.document.skins().next().unwrap();
        let mut parents = vec![None; nodes.len()];
        for node in &nodes {
            for child in node.children() {
                parents[child.index()] = Some(node.index());
            }
        }
        let world = |joint: gltf::Node| {
            let mut at = Some(joint.index());
            let mut whole = Mat4::IDENTITY;
            while let Some(node) = at {
                let (place, turn) = local[node];
                whole = Mat4::from_rotation_translation(turn, place) * whole;
                at = parents[node];
            }
            whole
        };
        let reader = skin.reader(|buffer| Some(&self.buffers[buffer.index()]));
        let binds = reader.read_inverse_bind_matrices().unwrap();
        (skin.joints().zip(binds))
            .map(|(joint, bind)| world(joint) * Mat4::from_cols_array_2d(&bind))
            .collect()
    }
}

impl Mesh {
    fn moved(&self, bones: &[Mat4]) -> Vec<Vec3> {
        (self.positions.iter().zip(&self.joints).zip(&self.weights))
            .map(|((&position, joints), weights)| {
                let parts = joints.iter().zip(weights);
                let own = parts.map(|(&joint, &share)| {
                    bones[usize::from(joint)].transform_point3(position) * share
                });
                own.sum()
            })
            .collect()
    }
}

fn check(model: &Model, quality: Quality, motions: &[Motion]) {
    let meshes = model.meshes();
    let names: Vec<_> = meshes.iter().map(|mesh| mesh.name.as_str()).collect();
    for wanted in ["Face", "EyesAndMouth", "Body", "FacialHair"] {
        // Far away there are no lashes, and not everybody has a beard.
        let needed = quality != Quality::Far || wanted != "FacialHair";
        assert!(!needed || names.contains(&wanted), "{wanted} is missing");
    }
    let skin = model.document.skins().next().unwrap();
    let bones = skin.joints().count();
    let named = |name: &str| skin.joints().position(|joint| joint.name() == Some(name));
    let feet = ["RightFoot", "LeftFoot"].map(|name| named(name).unwrap());
    let triangles: usize = meshes.iter().map(|mesh| mesh.indices.len() / 3).sum();
    let usual = match quality {
        Quality::High => 40_000..160_000,
        Quality::Game => 14_000..45_000,
        Quality::Far => 5_000..11_000,
    };
    let each: Vec<_> = (meshes.iter())
        .map(|mesh| (mesh.name.as_str(), mesh.indices.len() / 3))
        .collect();
    assert!(
        usual.contains(&triangles),
        "{quality:?} has {triangles} triangles: {each:?}"
    );
    for mesh in &meshes {
        let count = mesh.positions.len() as u32;
        assert!(mesh.indices.iter().all(|&index| index < count));
        for (joints, weights) in mesh.joints.iter().zip(&mesh.weights) {
            let sum: f32 = weights.iter().sum();
            assert!(
                (sum - 1.0).abs() < 1e-4,
                "{}: weights add up to {sum}",
                mesh.name
            );
            assert!(joints.iter().all(|&joint| usize::from(joint) < bones));
        }
        let moves = ["Face", "EyesAndMouth", "FacialHair"].contains(&mesh.name.as_str());
        let wanted = if moves { FaceMove::ALL.len() } else { 0 };
        assert_eq!(mesh.targets, wanted, "{}", mesh.name);
    }
    // It stands on the ground.
    let all = || meshes.iter().flat_map(|mesh| &mesh.positions);
    let lowest = all().map(|p| p.y).fold(f32::MAX, f32::min);
    let highest = all().map(|p| p.y).fold(f32::MIN, f32::max);
    assert!(lowest.abs() < 0.01, "the lowest point is at {lowest} m");
    assert!((1.0..2.3).contains(&highest), "{highest} m tall");

    assert_eq!(model.document.animations().count(), motions.len());
    for animation in model.document.animations() {
        let name = animation.name().unwrap();
        let motion = Motion::ALL.into_iter().find(|motion| motion.key() == name);
        let ends = [0.0, 1.0].map(|moment| model.bones(&animation, moment));
        for mesh in &meshes {
            let [first, last] = ends.each_ref().map(|bones| mesh.moved(bones));
            if motion.unwrap().repeats() {
                let gaps = first.iter().zip(&last).map(|(a, b)| a.distance(*b));
                let gap = gaps.fold(0.0, f32::max);
                assert!(gap < 0.002, "{name} jumps {gap} m when it starts again");
            }
            for moment in [0.0, 0.2, 0.45, 0.7] {
                let moved = mesh.moved(&model.bones(&animation, moment));
                assert!(moved.iter().all(|p| p.is_finite() && p.length() < 9.0));
                // Skin and cloth stretch, but do not come apart.
                let long = mesh.indices.as_chunks::<3>().0.iter().filter(|triangle| {
                    let [a, b, c] = triangle.map(|v| v as usize);
                    [(a, b), (b, c), (c, a)].iter().any(|&(a, b)| {
                        let still = mesh.positions[a].distance(mesh.positions[b]);
                        moved[a].distance(moved[b]) > still * 3.0 + 0.03
                    })
                });
                let (long, all) = (long.count(), mesh.indices.len() / 3);
                // Those that stretch are a line around the armpits: with larger
                // triangles they are fewer, but a larger part of all.
                // Arms go over the head to climb and to fall, and farther than
                // in any other move.
                let one_of = match quality {
                    _ if motion.is_some_and(Motion::is_action) => 100,
                    Quality::Far => 200,
                    _ => 500,
                };
                assert!(
                    long * one_of <= all,
                    "{name}: {long} of {all} triangles of {} come apart",
                    mesh.name
                );
                let climbs = ["jump", "climb-wall", "climb-down"].contains(&name);
                if mesh.name == "Body" && !climbs {
                    let near = (mesh.joints.iter().zip(&moved))
                        .filter(|(joints, _)| feet.contains(&usize::from(joints[0])));
                    let low = near.map(|(_, p)| p.y).fold(f32::MAX, f32::min);
                    assert!(low > -0.035, "{name}: a foot is {low} m under the ground");
                }
            }
        }
    }
}

/// The JSON of a file.
fn text(bytes: &[u8]) -> serde_json::Value {
    let size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + size]).unwrap()
}

/// What programs read about the moves, and the things that they use.
fn check_uses(bytes: &[u8], motions: &[Motion]) {
    let text = text(bytes);
    let nodes = text["nodes"].as_array().unwrap();
    let things: Vec<usize> = (0..nodes.len())
        .filter(|&node| nodes[node]["scale"] == serde_json::json!([0.0, 0.0, 0.0]))
        .collect();
    let named = |name: &str| nodes.iter().position(|node| node["name"] == name);
    let figure = named("Figure").unwrap();
    let goes = motions.iter().any(|own| own.is_change() || own.is_action());
    for (own, motion) in text["animations"].as_array().unwrap().iter().zip(motions) {
        let name = motion.key();
        assert_eq!(own["name"], name);
        let count = |node: usize, path: &str| {
            let channels = own["channels"].as_array().unwrap().iter();
            let wanted = serde_json::json!({"node": node, "path": path});
            channels
                .filter(|channel| channel["target"] == wanted)
                .count()
        };
        // Every move hides what it does not use, and takes the figure back.
        for &thing in &things {
            assert_eq!(count(thing, "scale"), 1, "{name}");
        }
        assert_eq!(count(figure, "translation"), usize::from(goes), "{name}");
        let used = things
            .iter()
            .filter(|&&thing| count(thing, "rotation") == 1);
        let used: Vec<_> = used
            .map(|&thing| nodes[thing]["name"].as_str().unwrap())
            .collect();
        let has = |thing: &str| used.iter().any(|own| own.starts_with(thing));
        match motion {
            Motion::Text | Motion::Photo => assert!(has("Phone"), "{used:?}"),
            Motion::Drink => assert_eq!(used, ["CupRightHand"]),
            Motion::Note => assert_eq!(used, ["NotebookLeftHand", "PenRightHand"]),
            Motion::DrawGun => assert!(has("PistolRightHand") && has("Holster"), "{used:?}"),
            Motion::Walk | Motion::Cross => assert!(used.is_empty(), "{used:?}"),
            _ => {}
        }
        let extras = &own["extras"];
        assert_eq!(extras["loops"], motion.repeats(), "{name}");
        if let Some([before, after]) = motion.ends() {
            assert_eq!(extras["from"]["motion"], before.key());
            assert_eq!(extras["to"]["motion"], after.key());
            assert!(extras["speeds"][0].is_number(), "{name}");
        }
        if let Some(partner) = extras["partner"]["motion"].as_str() {
            assert!(Motion::ALL.iter().any(|motion| motion.key() == partner));
        }
        match motion {
            Motion::Cross => assert_eq!(extras["hits"].as_array().unwrap().len(), 1),
            Motion::VaultFence => assert_eq!(extras["obstacle"]["kind"], "fence"),
            Motion::ClimbWall => assert_eq!(extras["obstacle"]["kind"], "wall"),
            _ => {}
        }
    }
}

#[test]
fn people_become_models() {
    let faces = FaceGenerator::new();
    let bodies = BodyGenerator::new(&faces);
    let (device, queue) = headless().expect("a graphics card");
    let renderer = Renderer::new(&device, &queue, faces.topology());
    let exporter = Exporter::new(&faces, &bodies, &renderer);
    let people = [
        (
            Profile::citizen(9, 60, Presentation::Feminine),
            Quality::High,
            &Motion::USUAL[..],
        ),
        (
            Profile::citizen(6, 9, Presentation::Masculine),
            Quality::Game,
            &Motion::USUAL[..],
        ),
        (
            Profile::citizen(21, 40, Presentation::Masculine),
            Quality::Far,
            &Motion::ALL[Motion::USUAL.len()..],
        ),
    ];
    std::thread::scope(|scope| {
        for (person, quality, motions) in &people {
            let exporter = &exporter;
            scope.spawn(move || {
                let options = Options {
                    quality: *quality,
                    texture: 256,
                    motions: motions.to_vec(),
                    ..Options::default()
                };
                let bytes = exporter.model(person, &options, &[]).unwrap();
                check(&Model::open(&bytes), *quality, motions);
                check_uses(&bytes, motions);
            });
        }
    });
    let still = Options {
        texture: 300,
        ..Options::default()
    };
    assert!(exporter.model(&people[0].0, &still, &[]).is_err());
    let fight = Options {
        motions: vec![Motion::Cross],
        ..Options::default()
    };
    assert!(exporter.model(&people[1].0, &fight, &[]).is_err());

    // A face touched by hand.
    let touched = (Extra::measures().iter().take(6))
        .fold(people[1].0, |own, &item| own.with_extra(item, 34))
        .with_extra(Extra::Average, 55)
        .with_extra(Extra::EyeSize, 40);
    let options = Options {
        quality: Quality::Game,
        texture: 256,
        motions: vec![Motion::Idle],
        ..Options::default()
    };
    let model = exporter.model(&touched, &options, &[]).unwrap();
    check(&Model::open(&model), Quality::Game, &[Motion::Idle]);

    // Long hair as locks: they are one more mesh, and there are fewer strips.
    let long = (1..40).map(|seed| Profile::citizen(seed, 30, Presentation::Feminine));
    let own = |person: &Profile, hair: HairShape, quality: Quality| {
        let options = Options {
            quality,
            hair,
            texture: 256,
            motions: vec![Motion::Idle],
            ..Options::default()
        };
        let model = Model::open(&exporter.model(person, &options, &[]).unwrap());
        check(&model, quality, &[Motion::Idle]);
        let meshes = model.meshes();
        ["Hair", "HairLocks"].map(|name| {
            let mesh = meshes.iter().find(|mesh| mesh.name == name);
            mesh.map_or(0, |mesh| mesh.indices.len() / 3)
        })
    };
    let (person, [strips, locks]) = long
        .map(|person| {
            let own = own(&person, HairShape::Locks, Quality::Game);
            (person, own)
        })
        .find(|(_, [_, locks])| *locks > 0)
        .expect("somebody with long hair");
    assert!((3_000..=6_200).contains(&locks), "{locks} triangles");
    let [all, none] = own(&person, HairShape::Strips, Quality::Game);
    assert!(
        strips < all && none == 0,
        "{strips} of {all} strips, {none}"
    );
    let [_, far] = own(&person, HairShape::Locks, Quality::Far);
    assert!((500..=2_200).contains(&far), "{far} triangles");
    let older = "SF3~sports/default-v2~5sjnfn~w0~8c~o~f~be123c~0f172a~48460d0e51253f002a222d203c19263a3a2a472841~1smrnjo";
    let older: Profile = older.parse().unwrap();
    assert!(exporter.model(&older, &Options::default(), &[]).is_err());
}
