//! Los gestos de la cara: parpadear, mirar a un lado, abrir la boca, sonreír…
//!
//! Se añaden al modelo de cerca **ya guardado**, sin rehacer a la persona: su cabeza conserva los puntos del
//! generador, que sabe cuánto mueve cada músculo a cada uno. Los ojos, la barba y el interior de la boca van
//! con ella en una malla aparte, `cara`, para que el resto del cuerpo no cargue con los gestos.
//!
//! Los nombres y el orden son los de «Personas 3D de España», y los que espera el juego
//! (`gameplay/protagonista/src/moves.rs`).

use crate::glb::{Glb, Writer};
use crate::malla::{Near, Shape, Vertex};
use crate::modelo::{self, Moved, Piece};
use face_core::{Detail, Expression, FaceGenerator, Gaze, Profile};
use glam::Vec3;
use meshopt::SimplifyVertex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

/// Cada gesto y los músculos que lo hacen.
pub const GESTURES: [(&str, &[(&str, f32)]); 16] = [
    ("parpadeo", &[("eyes_closed", 1.0)]),
    ("entornar", &[("lid_tightener", 1.0), ("cheek_raiser", 0.3)]),
    ("ojos_abiertos", &[("upper_lid_raiser", 1.0)]),
    ("mira_izq", &[("eyes_look_left", 1.0)]),
    ("mira_der", &[("eyes_look_right", 1.0)]),
    ("mira_arriba", &[("eyes_look_up", 1.0)]),
    ("mira_abajo", &[("eyes_look_down", 1.0)]),
    ("abrir", &[("jaw_drop", 0.8)]),
    (
        "sonrisa",
        &[
            ("lip_corner_puller", 0.85),
            ("cheek_raiser", 0.6),
            ("dimpler", 0.2),
        ],
    ),
    ("labios_o", &[("lip_funneler", 0.5), ("lip_pucker", 0.5)]),
    ("labios_anchos", &[("lip_stretcher", 0.8)]),
    ("labio_alto", &[("upper_lip_raiser", 0.8)]),
    ("labio_bajo", &[("lower_lip_depressor", 0.8)]),
    (
        "cejas_altas",
        &[("inner_brow_raiser", 1.0), ("outer_brow_raiser", 1.0)],
    ),
    ("cejas_bajas", &[("brow_lowerer", 1.0)]),
    (
        "disgusto",
        &[
            ("lip_corner_depressor", 0.8),
            ("nose_wrinkler", 0.5),
            ("upper_lip_raiser", 0.25),
            ("brow_lowerer", 0.3),
        ],
    ),
];

/// Cómo se llama la malla que gesticula.
pub const MESH: &str = "cara";

/// Triángulos de la boca por dentro: hueco, dientes y lengua.
const MOUTH: [usize; 3] = [170, 260, 70];

/// Lo que se le ha añadido a un modelo.
#[derive(Default)]
pub struct Added {
    pub triangles: usize,
    pub vertices: usize,
    pub pieces: usize,
}

/// Los trozos de un modelo de esta fábrica, por el final del nombre de su material.
fn shapes(glb: &Glb) -> HashMap<String, (usize, Shape)> {
    let mut list: HashMap<String, (usize, Shape)> = HashMap::new();
    let meshes = glb.json["meshes"].as_array().unwrap().iter();
    for primitive in meshes.flat_map(|mesh| mesh["primitives"].as_array().unwrap()) {
        let material = primitive["material"].as_u64().unwrap() as usize;
        let name = glb.json["materials"][material]["name"].as_str().unwrap();
        let kind = name.rsplit('_').next().unwrap();
        let own = &primitive["attributes"];
        let floats = |name: &str| match own[name].is_null() {
            true => vec![],
            false => glb.floats(&own[name]),
        };
        let [places, normals, uvs, tangents, shares] =
            ["POSITION", "NORMAL", "TEXCOORD_0", "TANGENT", "WEIGHTS_0"].map(floats);
        let bones = glb.whole(&own["JOINTS_0"]);
        let mut shape = Shape {
            vertices: vec![],
            indices: glb.whole(&primitive["indices"]),
        };
        for v in 0..places.len() / 3 {
            let four = |list: &[f32]| <[f32; 4]>::try_from(&list[v * 4..v * 4 + 4]).unwrap();
            shape.vertices.push(Vertex {
                position: Vec3::from_slice(&places[v * 3..]),
                normal: Vec3::from_slice(&normals[v * 3..]),
                uv: [uvs[v * 2], uvs[v * 2 + 1]],
                tangent: match tangents.is_empty() {
                    true => [1.0, 0.0, 0.0, 1.0],
                    false => four(&tangents),
                },
                source: 0,
                weights: ([0, 1, 2, 3].map(|k| bones[v * 4 + k] as u8), four(&shares)),
            });
        }
        let entry = list.entry(kind.to_owned());
        entry
            .or_insert_with(|| (material, Shape::default()))
            .1
            .append(&shape);
    }
    list
}

/// Lleva los puntos del generador a los del modelo: tamaño y sitio.
struct Place {
    scale: f32,
    from: Vec3,
    to: Vec3,
}

impl Place {
    /// La que mejor junta las parejas, sin contar las que no casan.
    fn between(pairs: &[(Vec3, Vec3)]) -> Self {
        let mut kept: Vec<(Vec3, Vec3)> = pairs.to_vec();
        let mut best = Self::through(&kept);
        for _ in 0..3 {
            let mut gaps: Vec<f32> = pairs
                .iter()
                .map(|(a, b)| best.at(*a).distance(*b))
                .collect();
            let limit = {
                let mut sorted = gaps.clone();
                sorted.sort_by(f32::total_cmp);
                sorted[sorted.len() / 2] * 3.0 + 1e-5
            };
            kept = pairs
                .iter()
                .zip(gaps.drain(..))
                .filter(|(_, gap)| *gap <= limit)
                .map(|(pair, _)| *pair)
                .collect();
            best = Self::through(&kept);
        }
        best
    }

    fn through(pairs: &[(Vec3, Vec3)]) -> Self {
        let count = pairs.len() as f32;
        let from = pairs.iter().map(|p| p.0).sum::<Vec3>() / count;
        let to = pairs.iter().map(|p| p.1).sum::<Vec3>() / count;
        let top: f32 = pairs.iter().map(|p| (p.0 - from).dot(p.1 - to)).sum();
        let low: f32 = pairs.iter().map(|p| (p.0 - from).length_squared()).sum();
        Self {
            scale: top / low,
            from,
            to,
        }
    }

    fn at(&self, point: Vec3) -> Vec3 {
        (point - self.from) * self.scale + self.to
    }
}

/// Hacia dónde mira cada punto de una superficie.
fn normals(places: &[Vec3], triangles: &[[u32; 3]]) -> Vec<Vec3> {
    let mut sums = vec![Vec3::ZERO; places.len()];
    for t in triangles {
        let [a, b, c] = t.map(|v| places[v as usize]);
        let out = (b - a).cross(c - a);
        for &v in t {
            sums[v as usize] += out;
        }
    }
    sums.into_iter().map(Vec3::normalize_or_zero).collect()
}

/// Pone los gestos al modelo `path`. Se puede repetir sobre uno que ya los tenga.
pub fn add(path: &Path, id: &str, faces: &FaceGenerator, profile: &Profile) -> Added {
    let glb = Glb::read(path);
    let mut own = shapes(&glb);
    own.remove("boca");
    let (head_material, mut head) = own.remove("head").expect("una cabeza");
    let (body_material, body) = own.remove("body").expect("un cuerpo");
    let strips = own.remove("opacity");

    let topology = faces.topology();
    let face = faces.generate_with(profile, Expression::Neutral, Gaze::Ahead, Detail::Full);
    let source = |v: u32| topology.sources[v as usize];

    // Cada punto de la cabeza es uno del generador: el del mismo sitio en la textura.
    let mut twins: HashMap<[u32; 2], Vec<u32>> = HashMap::new();
    let range = |range: &std::ops::Range<u32>| {
        topology.indices[range.start as usize..range.end as usize]
            .as_chunks::<3>()
            .0
    };
    for &v in range(&topology.parts.skin).as_flattened() {
        let list = twins
            .entry(topology.uvs[v as usize].map(f32::to_bits))
            .or_default();
        if !list.contains(&v) {
            list.push(v);
        }
    }
    let raw = |v: u32| Vec3::from(face.positions[v as usize]);
    // El cuello es del cuerpo: para encajarlas cuenta de la barbilla para arriba.
    let pairs: Vec<(Vec3, Vec3)> = (head.vertices.iter())
        .filter_map(|vertex| match twins.get(&vertex.uv.map(f32::to_bits)) {
            Some(list) if list.len() == 1 => Some((raw(list[0]), vertex.position)),
            _ => None,
        })
        .filter(|(from, _)| from.y > 0.2)
        .collect();
    assert!(pairs.len() > 300, "{id}: la cabeza no es del generador");
    let fit = Place::between(&pairs);
    let at = |v: u32| fit.at(raw(v));

    let points = topology.points.len();
    let mut still = vec![Vec3::ZERO; points];
    for (point, &v) in topology.points.iter().enumerate() {
        still[point] = at(v);
    }
    let parts = &topology.parts;
    let solid: Vec<[u32; 3]> = [&parts.skin, &parts.eyes, &parts.teeth, &parts.tongue]
        .into_iter()
        .flat_map(|part| range(part))
        .map(|t| t.map(source))
        .collect();
    let calm = normals(&still, &solid);
    let muscles = faces.shapes(profile);
    let gestures: Vec<Moved> = (GESTURES.iter())
        .map(|(name, made_of)| {
            let mut steps = vec![Vec3::ZERO; points];
            for &(muscle, amount) in *made_of {
                let mut found = false;
                for shape in &muscles {
                    let rest = shape.name.strip_prefix(muscle);
                    if rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('_')) {
                        found = true;
                        for &(point, step) in &shape.moved {
                            steps[point as usize] += Vec3::from(step) * amount * fit.scale;
                        }
                    }
                }
                assert!(found, "{name}: no hay ningún músculo {muscle}");
            }
            let places: Vec<Vec3> = still.iter().zip(&steps).map(|(a, b)| *a + *b).collect();
            let turned = normals(&places, &solid);
            Moved {
                normals: turned.iter().zip(&calm).map(|(a, b)| *a - *b).collect(),
                places: steps,
            }
        })
        .collect();
    // Los de una malla cuyos puntos llevan apuntado en `source` el del generador.
    let of = |shape: &Shape| -> Vec<Moved> {
        let pick = |list: &[Vec3]| {
            let own = shape.vertices.iter();
            own.map(|v| list[v.source as usize]).collect::<Vec<_>>()
        };
        (gestures.iter())
            .map(|own| Moved {
                places: pick(&own.places),
                normals: pick(&own.normals),
            })
            .collect()
    };

    let near = Near::new(
        range(&parts.skin)
            .as_flattened()
            .iter()
            .map(|&v| (v, at(v))),
        0.01,
    );
    for vertex in &mut head.vertices {
        let place = vertex.position;
        let gap = |v: &u32| at(*v).distance(place);
        let twin = twins.get(&vertex.uv.map(f32::to_bits)).and_then(|list| {
            let list = list.iter().copied();
            list.min_by(|a, b| gap(a).total_cmp(&gap(b)))
        });
        // El cuello baja más que la cabeza del generador: ahí no se mueve nada.
        let other = || {
            let best = near.best(place, 6, |v| gap(&v));
            best.map_or(topology.points[0], |(v, _)| v)
        };
        vertex.source = source(twin.unwrap_or_else(other));
    }

    // Los ojos están con la ropa: se reconocen por su sitio.
    let eyes = Near::new(
        range(&parts.eyes)
            .as_flattened()
            .iter()
            .map(|&v| (v, at(v))),
        0.002,
    );
    let ball: Vec<Option<u32>> = (body.vertices.iter())
        .map(|vertex| {
            let best = eyes.best(vertex.position, 2, |v| at(v).distance(vertex.position));
            best.filter(|(_, gap)| *gap < 0.0012).map(|(v, _)| v)
        })
        .collect();
    let (seeing, rest): (Vec<[u32; 3]>, Vec<[u32; 3]>) = (body.indices.as_chunks::<3>().0.iter())
        .partition(|t| t.iter().all(|&v| ball[v as usize].is_some()));
    let mut sight = body.only(seeing.as_flattened());
    let body = body.only(rest.as_flattened());
    for vertex in &mut sight.vertices {
        let best = eyes.best(vertex.position, 2, |v| at(v).distance(vertex.position));
        vertex.source = source(best.unwrap().0);
    }
    assert!(sight.triangles() > 40, "{id}: no se encuentran los ojos");

    // La boca por dentro.
    let bone = (head.vertices.iter())
        .max_by(|a, b| a.position.y.total_cmp(&b.position.y))
        .unwrap()
        .weights
        .0[0];
    let field = |v: u32, k: usize| {
        let (low, high) = topology.field_ranges[k];
        low + (high - low) * f64::from(topology.fields[v as usize][k]) / 255.0
    };
    let cut = |triangles: Vec<[u32; 3]>, budget: usize, flip: bool| {
        // Un solo punto por sitio, sin los cortes del dibujo.
        let one = |t: [u32; 3]| t.map(|v| topology.points[source(v) as usize]);
        let mut shape = Shape::cut(triangles.into_iter().map(one), |v| {
            let normal = calm[source(v) as usize];
            (at(v).as_dvec3(), normal.to_array(), [0.0; 2])
        });
        let border = shape.border();
        shape = shape.simplified(budget, |vertex| match border.contains(&vertex.source) {
            true => SimplifyVertex::Lock,
            false => SimplifyVertex::None,
        });
        if flip {
            for t in shape.indices.as_chunks_mut::<3>().0 {
                t.swap(1, 2);
            }
        }
        shape
    };
    let hollow = (range(&parts.skin).iter().copied())
        .filter(|t| t.iter().all(|&v| field(v, 1) >= 0.75))
        .collect();
    let mut mouth = Shape::default();
    let mut tints: Vec<[f32; 4]> = Vec::new();
    let made = [
        cut(hollow, MOUTH[0], false),
        cut(range(&parts.teeth).to_vec(), MOUTH[1], false),
        cut(range(&parts.tongue).to_vec(), MOUTH[2], false),
    ];
    let front = (made[1].vertices.iter())
        .map(|v| v.position.z)
        .fold(f32::MIN, f32::max);
    for (kind, mut shape) in made.into_iter().enumerate() {
        for vertex in &mut shape.vertices {
            let tooth = field(vertex.source, 2) as f32;
            // Dentro casi no entra luz, y el juego no lo sabe.
            let light = (1.0 - (front - vertex.position.z) / 0.05).clamp(0.12, 1.0);
            let [gum, enamel] = [[0.2, 0.045, 0.035], [0.46, 0.37, 0.25]];
            let color = match kind {
                0 => [0.075, 0.016, 0.014],
                1 => [0, 1, 2].map(|k| gum[k] + (enamel[k] - gum[k]) * tooth.clamp(0.0, 1.0)),
                _ => [0.24, 0.07, 0.06],
            };
            let [r, g, b] = color.map(|value: f32| value * light);
            tints.push([r, g, b, 1.0]);
            vertex.source = source(vertex.source);
            vertex.weights = ([bone, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
        }
        mouth.append(&shape);
    }
    let added = Added {
        triangles: mouth.triangles(),
        vertices: mouth.vertices.len(),
        pieces: 2,
    };

    let mut materials = glb.json["materials"].as_array().unwrap().clone();
    let name = format!("{id}_boca");
    materials.retain(|own| own["name"] != name.as_str());
    let number = {
        materials.push(json!({
            "name": name, "doubleSided": true,
            "pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": 0.8},
            // Sin reflejos: ahí dentro no llega el cielo.
            "extensions": {"KHR_materials_specular": {"specularFactor": 0.1}},
        }));
        materials.len() - 1
    };
    let moving = |shape: Shape, material, relief| Piece {
        gestures: of(&shape),
        ..Piece::plain(shape, material, relief)
    };
    // Con tan pocos triángulos el párpado cerrado corta el ojo por dentro: el ojo se mete un poco.
    let mut sight = moving(sight, body_material, true);
    for step in &mut sight.gestures[0].places {
        step.z -= 0.003;
    }
    let mut still_pieces = vec![Piece::plain(body, body_material, true)];
    let mut face_pieces = vec![
        moving(head, head_material, true),
        sight,
        Piece {
            tints,
            ..moving(mouth, number, false)
        },
    ];
    if let Some((material, mut strips)) = strips {
        // Una barba en tiras va con la mandíbula; el pelo se queda quieto.
        let mut shares = Vec::new();
        for vertex in &mut strips.vertices {
            let best = near.best(vertex.position, 5, |v| at(v).distance(vertex.position));
            let (v, gap) = best.unwrap_or((topology.points[0], f32::MAX));
            vertex.source = source(v);
            shares.push(1.0 - ((gap - 0.02) / 0.03).clamp(0.0, 1.0));
        }
        let mut own = of(&strips);
        for moved in &mut own {
            for (k, share) in shares.iter().enumerate() {
                moved.places[k] *= *share;
                moved.normals[k] = Vec3::ZERO;
            }
        }
        let open = GESTURES.iter().position(|own| own.0 == "abrir").unwrap();
        let most = own[open].places.iter().map(|step| step.length());
        let mut piece = Piece::plain(strips, material, false);
        if most.fold(0.0, f32::max) > 0.004 {
            piece.gestures = own;
            face_pieces.push(piece);
        } else {
            still_pieces.push(piece);
        }
    }

    // El mismo modelo con otras mallas: huesos y animaciones se copian como están.
    let mut data = Writer::default();
    let mut json = glb.json.clone();
    let main = json["meshes"][0]["name"].as_str().unwrap().to_owned();
    json["meshes"] = json!([
        modelo::mesh(&mut data, &main, &still_pieces),
        modelo::mesh(&mut data, MESH, &face_pieces),
    ]);
    json["materials"] = json!(materials);
    json["extensionsUsed"] = json!(["KHR_materials_specular"]);
    let mut known: HashMap<u64, usize> = HashMap::new();
    let mut copy = |value: &mut Value| {
        let old = value.as_u64().unwrap();
        *value = json!(*known.entry(old).or_insert_with(|| data.copy(&glb, value)));
    };
    copy(&mut json["skins"][0]["inverseBindMatrices"]);
    for clip in json["animations"].as_array_mut().unwrap() {
        for sampler in clip["samplers"].as_array_mut().unwrap() {
            copy(&mut sampler["input"]);
            copy(&mut sampler["output"]);
        }
    }
    let nodes = json["nodes"].as_array_mut().unwrap();
    if !nodes.iter().any(|node| node["name"] == MESH) {
        nodes.push(json!({"name": MESH, "mesh": 1, "skin": 0}));
        let last = nodes.len() - 1;
        nodes[0]["children"]
            .as_array_mut()
            .unwrap()
            .push(json!(last));
    }
    data.write(json, path);
    added
}

/// Pone los gestos a quien ya está hecho, sin rehacerlo.
pub fn add_all(faces: &FaceGenerator, people: &[crate::Person], out: &Path) {
    let list = out.join("manifiesto.json");
    let text = std::fs::read_to_string(&list).expect("manifiesto.json");
    let mut manifest: Value = serde_json::from_str(&text).expect("manifiesto.json");
    for person in people {
        let identities = manifest["identities"].as_array_mut().unwrap();
        let Some(own) = identities
            .iter_mut()
            .find(|own| own["id"] == person.id.as_str())
        else {
            println!("{} no está en la lista", person.id);
            continue;
        };
        let path = out.join(&person.id).join("lod0.glb");
        let added = add(&path, &person.id, faces, &person.profile);
        let glb = Glb::read(&path);
        let meshes = glb.json["meshes"].as_array().unwrap().iter();
        let all: Vec<&Value> = meshes
            .flat_map(|mesh| mesh["primitives"].as_array().unwrap())
            .collect();
        let count = |f: &dyn Fn(&Value) -> &Value| -> u64 {
            let accessors = &glb.json["accessors"];
            let of = |one: &&Value| {
                accessors[f(one).as_u64().unwrap() as usize]["count"]
                    .as_u64()
                    .unwrap()
            };
            all.iter().map(of).sum()
        };
        let level = &mut own["lods"][0];
        level["bytes"] = json!(std::fs::metadata(&path).unwrap().len());
        level["tris"] = json!(count(&|one| &one["indices"]) / 3);
        level["verts"] = json!(count(&|one| &one["attributes"]["POSITION"]));
        level["prims"] = json!(all.len());
        println!(
            "{}: {} triángulos, {} de la boca",
            person.id, level["tris"], added.triangles
        );
    }
    let text = serde_json::to_string_pretty(&manifest).unwrap() + "\n";
    std::fs::write(list, text).unwrap();
}
