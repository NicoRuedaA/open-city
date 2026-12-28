//! Every mesh must match what the JavaScript original builds.

use std::collections::BTreeMap;

use face_core::{Detail, FaceGenerator, Mesh, Profile, StrandMesh};
use serde_json::Value;

struct Recording {
    values: Vec<f32>,
    /// Largest difference per array over all faces.
    worst: BTreeMap<String, (f64, String)>,
    samples: usize,
    strays: usize,
}

impl Recording {
    fn note(&mut self, name: &str, id: &str, difference: f64) {
        let entry = self.worst.entry(name.to_owned()).or_default();
        if difference.is_nan() || difference > entry.0 {
            *entry = (difference, id.to_owned());
        }
    }

    fn check<const N: usize>(&mut self, id: &str, name: &str, spec: &Value, ours: &[[f32; N]]) {
        let read = |key: &str| spec[key].as_u64().unwrap() as usize;
        assert_eq!(read("width"), N, "{id} {name}: width");
        if read("rows") != ours.len() {
            println!(
                "{id} {name}: {} rows instead of {}",
                ours.len(),
                read("rows")
            );
            self.note(name, id, f64::INFINITY);
            return;
        }
        let rows = ours.len().div_ceil(read("step"));
        let expected = self.values[read("offset")..][..rows * N]
            .as_chunks::<N>()
            .0
            .to_vec();
        for (ours, theirs) in ours.iter().step_by(read("step")).zip(expected) {
            // Rounding decides whether a few strands touch the skin.
            self.samples += 1;
            let far = |limit: f32| ours.iter().zip(theirs).any(|(a, b)| (a - b).abs() > limit);
            if name.ends_with("positions") && far(5e-5) && !far(5e-3) {
                self.strays += 1;
                continue;
            }
            // The original leaves the sign at the ends of the tear film to rounding.
            let flip = name == "tear line normals"
                && ours.iter().zip(theirs).map(|(a, b)| a * b).sum::<f32>() < 0.0;
            let theirs = theirs.map(|value| if flip { -value } else { value });
            for (a, b) in ours.iter().zip(theirs) {
                self.note(name, id, f64::from((a - b).abs()));
            }
        }
    }

    fn numbers(&mut self, id: &str, name: &str, expected: &Value, ours: &[f64]) {
        let expected = expected.as_array().unwrap();
        assert_eq!(expected.len(), ours.len(), "{id} {name}");
        for (ours, theirs) in ours.iter().zip(expected) {
            self.note(name, id, (ours - theirs.as_f64().unwrap()).abs());
        }
    }

    fn mesh(&mut self, id: &str, name: &str, spec: &Value, mesh: &Mesh) {
        self.check(
            id,
            &format!("{name} positions"),
            &spec["positions"],
            &mesh.positions,
        );
        self.check(
            id,
            &format!("{name} normals"),
            &spec["normals"],
            &mesh.normals,
        );
        self.check(id, &format!("{name} uvs"), &spec["uvs"], &mesh.uvs);
        self.indices(id, name, spec, &mesh.indices);
    }

    fn indices(&mut self, id: &str, name: &str, spec: &Value, indices: &[u32]) {
        let indices: Vec<[f32; 3]> = indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|vertex| vertex as f32))
            .collect();
        self.check(id, &format!("{name} indices"), &spec["indices"], &indices);
    }

    fn strands(&mut self, id: &str, name: &str, spec: &Value, mesh: &StrandMesh) {
        let v = &mesh.vertices;
        let column = |read: fn(&face_core::StrandVertex) -> [f32; 3]| -> Vec<[f32; 3]> {
            v.iter().map(read).collect()
        };
        self.check(
            id,
            &format!("{name} positions"),
            &spec["positions"],
            &column(|v| v.position),
        );
        self.check(
            id,
            &format!("{name} tangents"),
            &spec["normals"],
            &column(|v| v.tangent),
        );
        if !v.is_empty() {
            self.check(id, &format!("{name} uvs"), &spec["uvs"], &column(|v| v.uv));
        }
        let surface: Vec<[f32; 4]> = v.iter().map(|v| v.surface).collect();
        self.check(id, &format!("{name} surface"), &spec["surface"], &surface);
        let roots: Vec<[f32; 1]> = v.iter().map(|v| [v.root as f32]).collect();
        self.check(id, &format!("{name} roots"), &spec["roots"], &roots);
        self.indices(id, name, spec, &mesh.indices);
        let tiers = [
            mesh.strand_count,
            mesh.reduced_indices,
            mesh.occluder_indices,
        ];
        self.numbers(
            id,
            &format!("{name} tiers"),
            &spec["tiers"],
            &tiers.map(|n| n as f64),
        );
        if !v.is_empty() {
            self.note(
                &format!("{name} tip fade"),
                id,
                (mesh.tip_fade - spec["tipFade"].as_f64().unwrap()).abs(),
            );
        }
    }
}

#[test]
fn meshes_match_the_recorded_reference() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../reference/");
    let read = |name: &str| std::fs::read(format!("{root}{name}")).unwrap();
    let faces: Value = serde_json::from_slice(&read("faces.json")).unwrap();
    let meshes: Value = serde_json::from_slice(&read("meshes.json")).unwrap();
    let values = read("meshes.f32");
    let values = values
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&bytes| f32::from_le_bytes(bytes))
        .collect();
    let mut recording = Recording {
        values,
        worst: BTreeMap::new(),
        samples: 0,
        strays: 0,
    };
    let r = &mut recording;
    let generator = FaceGenerator::new();
    for (face, spec) in faces
        .as_array()
        .unwrap()
        .iter()
        .zip(meshes.as_array().unwrap())
    {
        let id = spec["id"].as_str().unwrap();
        let profile: Profile = face["code"].as_str().unwrap().parse().unwrap();
        let ours = generator.generate(&profile, Detail::Full);
        let part = |k: usize| -> Vec<[f32; 1]> { ours.surface.iter().map(|s| [s[k]]).collect() };
        r.check(id, "normals", &spec["normals"], &ours.normals);
        r.check(id, "cavity", &spec["cavity"], &part(0));
        r.check(id, "curvature", &spec["curvature"], &part(1));
        r.check(id, "facial density", &spec["facial"], &ours.facial_density);
        r.check(id, "envelope", &spec["envelope"], &ours.envelope_positions);
        r.check(
            id,
            "envelope normals",
            &spec["envelopeNormals"],
            &ours.envelope_normals,
        );
        r.mesh(id, "bust", &spec["bust"], &ours.bust.mesh);
        r.numbers(
            id,
            "collar",
            &spec["collar"],
            &[ours.bust.collar_height, ours.bust.collar_z],
        );
        assert_eq!(
            ours.glasses.is_some(),
            !spec["frames"].is_null(),
            "{id} glasses"
        );
        if let Some(glasses) = &ours.glasses {
            r.mesh(id, "frames", &spec["frames"], &glasses.frames);
            r.mesh(id, "lenses", &spec["lenses"], &glasses.lenses);
        }
        assert_eq!(ours.bun.is_some(), !spec["bun"].is_null(), "{id} bun");
        if let Some(bun) = &ours.bun {
            r.mesh(id, "bun", &spec["bun"], bun);
        }
        r.mesh(id, "lashes", &spec["lashes"], &ours.eyes.lashes);
        r.check(
            id,
            "lash surface",
            &spec["lashes"]["surface"],
            &ours.eyes.lashes.surface,
        );
        r.mesh(id, "tear line", &spec["tearLine"], &ours.eyes.tear_line);

        let rigs = &ours.eyes.rigs;
        let eyes = &spec["eyes"];
        let pack = |read: &dyn Fn(&face_core::EyeRig) -> Vec<f64>| {
            rigs.iter().flat_map(read).collect::<Vec<_>>()
        };
        let sphere = |s: &face_core::Sphere| [&s.center[..], &[s.radius]].concat();
        r.numbers(
            id,
            "eye balls",
            &eyes["centers"],
            &pack(&|e| sphere(&e.ball)),
        );
        r.numbers(
            id,
            "eye corneas",
            &eyes["corneas"],
            &pack(&|e| sphere(&e.cornea)),
        );
        r.numbers(
            id,
            "eye axes",
            &eyes["axes"],
            &pack(&|e| [&e.axis[..], &[0.0]].concat()),
        );
        r.numbers(id, "eye ups", &eyes["ups"], &pack(&|e| e.up.to_vec()));
        r.numbers(
            id,
            "iris centers",
            &eyes["irisCenters"],
            &pack(&|e| e.iris_center.to_vec()),
        );
        r.numbers(
            id,
            "iris normals",
            &eyes["irisNormals"],
            &pack(&|e| [&e.iris_normal[..], &[e.iris_radius]].concat()),
        );
        r.numbers(
            id,
            "eye corners",
            &eyes["innerCanthi"],
            &pack(&|e| e.inner_corner.to_vec()),
        );
        r.numbers(
            id,
            "lid contact",
            &eyes["contact"],
            &pack(&|e| e.lid_contact.map(f64::from).to_vec()),
        );

        r.strands(id, "hair", &spec["hair"], &ours.hair);
        r.strands(id, "beard", &spec["beard"], &ours.beard);
        r.strands(id, "brows", &spec["brows"], &ours.brows);
    }
    let mut failed = false;
    for (name, (worst, id)) in &recording.worst {
        // Meters, or unit vectors and fractions.
        let tolerance = if name.ends_with("positions") {
            5e-5
        } else {
            5e-2
        };
        let bad = worst.is_nan() || *worst > tolerance;
        failed |= bad;
        println!(
            "{} {name}: {worst:.3e} (face {id})",
            if bad { "BAD" } else { "ok " }
        );
    }
    println!(
        "{} of {} samples stray",
        recording.strays, recording.samples
    );
    assert!(
        recording.strays < recording.samples / 5000,
        "too many strays"
    );
    assert!(!failed, "some meshes differ from the original");
}
