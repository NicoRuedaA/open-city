//! Compares portraits with pictures taken with the original program, and checks
//! the atlases. Needs a graphics card.

use std::path::Path;

use face_core::{Detail, FaceGenerator, Feature, Mesh, Presentation, Profile};
use face_render::{Atlas, AtlasPart, Component, Renderer, View, headless};

const SIZE: u32 = 512;
/// Mean difference per channel, of 255. Graphics cards differ in where single
/// hairs land, so faces with a lot of hair differ the most.
const TOLERANCE: f64 = 2.0;

fn read_png(path: &Path) -> (Vec<u8>, usize) {
    let file = std::fs::File::open(path).unwrap();
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (SIZE, SIZE));
    (pixels, info.color_type.samples())
}

#[test]
fn portraits_match_the_original() {
    let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference");
    let faces = std::fs::read_to_string(reference.join("faces.json")).unwrap();
    let faces: Vec<serde_json::Value> = serde_json::from_str(&faces).unwrap();
    let (device, queue) = headless().unwrap();
    let generator = FaceGenerator::new();
    let mut renderer = Renderer::new(&device, &queue, generator.topology());
    let mut worst: (f64, &str) = (0.0, "");
    for face in &faces {
        let id = face["id"].as_str().unwrap();
        let profile: Profile = face["code"].as_str().unwrap().parse().unwrap();
        let model = renderer.load(&generator.generate(&profile, Detail::Full));
        let portrait = renderer.draw(&model, View::square(SIZE));
        let pixels = renderer.read(&portrait).wait(&device).unwrap();
        let (expected, channels) = read_png(&reference.join(format!("images/{id}.png")));
        let sum: u64 = pixels
            .chunks(4)
            .zip(expected.chunks(channels))
            .flat_map(|(a, b)| (0..3).map(|k| u64::from(a[k].abs_diff(b[k]))))
            .sum();
        let difference = sum as f64 / f64::from(SIZE * SIZE * 3);
        if difference > worst.0 {
            worst = (difference, id);
        }
    }
    println!(
        "worst mean difference: {:.3} of 255 (face {})",
        worst.0, worst.1
    );
    assert!(
        worst.0 < TOLERANCE,
        "face {} differs by {:.3}",
        worst.1,
        worst.0
    );
}

#[test]
fn atlases_hold_the_look_of_the_skin() {
    const SIDE: u32 = 256;
    let (device, queue) = headless().unwrap();
    let generator = FaceGenerator::new();
    let topology = generator.topology();
    let renderer = Renderer::new(&device, &queue, topology);
    let vertices: Vec<u32> = (0..topology.vertex_count as u32).collect();
    let skin = topology.parts.skin.start as usize..topology.parts.skin.end as usize;
    // On the left half only, so that the rest must stay empty.
    let places: Vec<[f32; 2]> = (topology.uvs.iter())
        .map(|&[x, y]| [x.rem_euclid(1.0) * 0.5, y.rem_euclid(1.0)])
        .collect();
    let bake = |tone: u32| {
        let profile = Profile::citizen(7, 30, Presentation::Feminine).with(Feature::Skin, tone);
        let face = generator.generate(&profile, Detail::Reduced);
        let tangents: Vec<[f32; 4]> = (face.normals.iter())
            .map(|&[x, _, z]| {
                let size = x.hypot(z).max(1e-6);
                [z / size, 0.0, -x / size, 1.0]
            })
            .collect();
        let part = AtlasPart {
            component: Component::Skin,
            vertices: &vertices,
            places: &places,
            tangents: &tangents,
            indices: &topology.indices[skin.clone()],
        };
        let model = renderer.load(&face);
        renderer.bake(topology, &model, &face, &Mesh::default(), SIDE, &[part])
    };
    let light = |atlas: &Atlas| {
        let covered: Vec<_> = atlas.color.iter().filter(|own| own[3] > 0.0).collect();
        let sum: f32 = covered.iter().map(|own| own[0] + own[1] + own[2]).sum();
        sum / (covered.len() * 3) as f32
    };
    let [pale, dark] = [0, 7].map(bake);
    for atlas in [&pale, &dark] {
        assert_eq!(atlas.color.len(), (SIDE * SIDE) as usize);
        assert_eq!(atlas.relief.len(), (SIDE * SIDE) as usize);
        let mut covered = 0;
        for (k, (own, relief)) in atlas.color.iter().zip(&atlas.relief).enumerate() {
            if own[3] == 0.0 {
                continue;
            }
            covered += 1;
            assert!(k as u32 % SIDE <= SIDE / 2, "color outside of its place");
            assert!((1.0..=2.0).contains(&own[3]));
            assert!(own[..3].iter().all(|value| (0.0..=1.0).contains(value)));
            let [x, y, roughness, shade] = *relief;
            assert!(x.hypot(y) <= 1.001);
            assert!((0.0..=1.0).contains(&roughness) && (0.0..=1.0).contains(&shade));
        }
        assert!(covered > SIDE * SIDE / 8, "only {covered} pixels");
    }
    println!("mean color: {:.3} and {:.3}", light(&pale), light(&dark));
    assert!(light(&pale) > light(&dark) * 1.5);
}
