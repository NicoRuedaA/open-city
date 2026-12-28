//! Models open in other programs, and move without coming apart.

use body_core::{BodyGenerator, Motion};
use face_core::{FaceGenerator, FaceMove, Presentation, Profile};
use face_render::{Renderer, headless};
use figure_export::{Exporter, Options, Quality};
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
        assert_eq!(images.len(), 7);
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
        self.document.meshes().map(read).collect()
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

fn check(model: &Model, quality: Quality) {
    let meshes = model.meshes();
    let names: Vec<_> = meshes.iter().map(|mesh| mesh.name.as_str()).collect();
    for wanted in ["Face", "EyesAndMouth", "Body", "FacialHair"] {
        assert!(names.contains(&wanted), "{wanted} is missing");
    }
    let skin = model.document.skins().next().unwrap();
    let bones = skin.joints().count();
    let named = |name: &str| skin.joints().position(|joint| joint.name() == Some(name));
    let feet = ["RightFoot", "LeftFoot"].map(|name| named(name).unwrap());
    let triangles: usize = meshes.iter().map(|mesh| mesh.indices.len() / 3).sum();
    let most = match quality {
        Quality::High => 160_000,
        Quality::Game => 45_000,
    };
    assert!((10_000..most).contains(&triangles), "{triangles} triangles");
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

    assert_eq!(model.document.animations().count(), Motion::ALL.len());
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
                assert!(moved.iter().all(|p| p.is_finite() && p.length() < 4.0));
                // Skin and cloth stretch, but do not come apart.
                let long = mesh.indices.as_chunks::<3>().0.iter().filter(|triangle| {
                    let [a, b, c] = triangle.map(|v| v as usize);
                    [(a, b), (b, c), (c, a)].iter().any(|&(a, b)| {
                        let still = mesh.positions[a].distance(mesh.positions[b]);
                        moved[a].distance(moved[b]) > still * 3.0 + 0.03
                    })
                });
                let (long, all) = (long.count(), mesh.indices.len() / 3);
                assert!(
                    long * 500 <= all,
                    "{name}: {long} of {all} triangles of {} come apart",
                    mesh.name
                );
                if mesh.name == "Body" && name != "jump" {
                    let near = (mesh.joints.iter().zip(&moved))
                        .filter(|(joints, _)| feet.contains(&usize::from(joints[0])));
                    let low = near.map(|(_, p)| p.y).fold(f32::MAX, f32::min);
                    assert!(low > -0.035, "{name}: a foot is {low} m under the ground");
                }
            }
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
        ),
        (
            Profile::citizen(6, 9, Presentation::Masculine),
            Quality::Game,
        ),
    ];
    std::thread::scope(|scope| {
        for (person, quality) in &people {
            let exporter = &exporter;
            scope.spawn(move || {
                let options = Options {
                    quality: *quality,
                    texture: 256,
                    ..Options::default()
                };
                let bytes = exporter.model(person, &options, &[]).unwrap();
                check(&Model::open(&bytes), *quality);
            });
        }
    });
    let still = Options {
        texture: 300,
        ..Options::default()
    };
    assert!(exporter.model(&people[0].0, &still, &[]).is_err());
    let older = "SF3~sports/default-v2~5sjnfn~w0~8c~o~f~be123c~0f172a~48460d0e51253f002a222d203c19263a3a2a472841~1smrnjo";
    let older: Profile = older.parse().unwrap();
    assert!(exporter.model(&older, &Options::default(), &[]).is_err());
}
