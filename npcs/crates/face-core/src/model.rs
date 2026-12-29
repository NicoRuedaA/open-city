//! The statistical head model: turns a [`Profile`] into head vertices.
//!
//! The data derives from Google's GNM Head v3.0 (Apache-2.0, see `data/LICENSE-GNM.txt`).

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::appearance::LidCrease;
use crate::eyes::Eyeball;
use crate::math::{
    Vec3, add, cross, dot, length, lerp, lerp3, narrow, normalize, scale, smoothstep, sub, wide,
};
use crate::moves::Movement;
use crate::profile::Edition;
use crate::random::{Randomizer, hash_seed};
use crate::table::Table;
use crate::{Expression, Extra, Feature, Presentation, Profile, Trait};

const METADATA: &str = include_str!("../data/gnm-player-generator.json");
const PAYLOAD: &[u8] = include_bytes!("../data/gnm-player-generator.bin");
/// More expressions of the same model; see `tools/build_expressions.py`.
const EXPRESSIONS: &[u8] = include_bytes!("../data/gnm-expressions.bin");
/// The head shapes after the first ones; see `tools/build_identities.py`.
const IDENTITIES: &[u8] = include_bytes!("../data/gnm-identities.bin");
/// How a head differs at 10 years; see `tools/build_childhood.py`.
const CHILDHOOD: &[u8] = include_bytes!("../data/childhood.bin");
/// Up to [`THICKEST`], a byte per render vertex; see `tools/build_thickness.py`.
pub(crate) const THICKNESS: &[u8] = include_bytes!("../data/gnm-thickness.bin");
pub(crate) const THICKEST: f32 = 0.03;
const HEAD: &[u8] = include_bytes!("../data/gnm-official-head-render.glb");

/// Standard deviation of the noise around each label's target.
const TARGET_TAU: f64 = 0.3;
/// The same for a measure that somebody chose. With none at all, measures that
/// contradict each other would bend the head.
const CHOSEN_TAU: f64 = 0.06;
const TARGET_LIMIT: f64 = 2.0;
const PRIOR_LIMIT: f64 = 3.0;
/// Largest z-score of a measured feature in `SF4` faces.
const MEASURE_LIMIT: f64 = 1.9;

type Targets = &'static [(&'static str, f64)];

/// Target z-scores of measured features per label value.
fn label_targets(feature: Feature, value: u32) -> Targets {
    let table: &[Targets] = match feature {
        Feature::Head => &[
            &[],
            &[("faceWidth", 1.3), ("jawWidth", 0.6)],
            &[("faceHeight", 1.3), ("faceWidth", -0.5)],
            &[("jawWidth", 1.3), ("chinWidth", 1.0)],
            &[("faceWidth", 0.9), ("faceHeight", -0.9), ("chinWidth", 0.4)],
            &[("jawWidth", -1.3), ("chinWidth", -1.1), ("faceWidth", 0.4)],
        ],
        Feature::Eyes => &[
            &[("eyeWidth", 0.8), ("eyeOpening", -0.4)],
            &[("eyeOpening", 1.4), ("eyeWidth", -0.3)],
            &[("eyeDepth", 1.4)],
            &[("eyeOpening", -1.4)],
            &[("canthalTilt", 1.4)],
            &[("canthalTilt", -1.4)],
        ],
        Feature::Nose => &[
            &[],
            &[("noseWidth", 1.4)],
            &[("noseWidth", -1.4)],
            &[("noseLength", -1.4)],
            &[("noseLength", 1.4)],
            &[("bridgeHeight", 1.3), ("noseProjection", 0.8)],
            &[("noseWidth", 0.7), ("noseProjection", 0.3)],
            &[("bridgeHeight", -1.4), ("noseProjection", -0.6)],
        ],
        Feature::Mouth => &[
            &[],
            &[("mouthWidth", 1.4)],
            &[("mouthWidth", -1.4)],
            &[("lipThickness", 1.4)],
            &[("lipThickness", -1.4)],
            &[("mouthCornerLift", 1.4)],
            &[("mouthCornerLift", -1.4)],
        ],
        Feature::EarShape => &[
            &[],
            &[("earHeight", -1.4)],
            &[("earHeight", 1.4)],
            &[("earProjection", 1.6)],
        ],
        Feature::Jaw => &[
            &[("jawWidth", -1.6)],
            &[("jawWidth", -0.8)],
            &[],
            &[("jawWidth", 0.8)],
            &[("jawWidth", 1.6)],
            &[("chinWidth", 0.9), ("jawWidth", 0.4)],
        ],
        Feature::FaceProportion => &[
            &[("faceHeight", -1.4)],
            &[("faceHeight", -0.7)],
            &[],
            &[("faceHeight", 0.7)],
            &[("faceHeight", 1.4)],
            &[("foreheadHeight", 1.5)],
        ],
        _ => &[],
    };
    table.get(value as usize).copied().unwrap_or(&[])
}

/// Typical differences between the faces of men and women, as z-scores.
/// Move every proportion away from the average, differently for each face.
fn distinguish(profile: &Profile, targets: &mut Vec<Target>) {
    // Feature, spread, and shift that opens the eyes of most faces.
    const SPREADS: [(&str, f64, f64); 17] = [
        ("faceWidth", 0.7, 0.0),
        ("jawWidth", 0.7, 0.0),
        ("chinWidth", 1.1, 0.0),
        ("faceHeight", 0.9, 0.0),
        ("foreheadHeight", 1.1, 0.0),
        ("noseLength", 1.4, 0.0),
        ("noseWidth", 1.4, 0.0),
        ("noseProjection", 1.4, 0.0),
        ("bridgeHeight", 1.5, 0.0),
        ("mouthWidth", 1.3, 0.0),
        ("lipThickness", 1.4, 0.0),
        ("eyeWidth", 1.1, 0.0),
        ("eyeOpening", 0.9, 1.1),
        ("canthalTilt", 1.3, 0.0),
        ("eyeDepth", 1.2, 0.0),
        ("browHeight", 1.1, 0.0),
        ("earProjection", 0.4, 0.0),
    ];
    let amount = profile
        .variation()
        .map_or(0.0, |variation| variation.amount(Trait::Distinctiveness));
    if amount == 0.0 {
        return;
    }
    for (feature, spread, shift) in SPREADS {
        let source = format!("distinctiveness:{}:{feature}", profile.seed());
        let draw = normal(&mut Randomizer::new(hash_seed(&source)));
        let z = (draw * spread + shift) * amount;
        if let Some(target) = targets.iter_mut().find(|t| t.feature == feature) {
            target.value = (target.value + z).clamp(-TARGET_LIMIT, TARGET_LIMIT);
        } else {
            targets.push(Target {
                feature,
                value: z,
                added: true,
                sources: source,
            });
        }
    }
}

/// Measures that somebody chose go before all others.
fn choose(profile: &Profile, targets: &mut Vec<Target>) {
    for &item in Extra::measures() {
        if let Some(value) = item.measure(profile.extra(item)) {
            targets.retain(|target| target.feature != item.key());
            targets.push(Target {
                feature: item.key(),
                value,
                added: false,
                sources: String::new(),
            });
        }
    }
}

fn presentation_targets(presentation: Presentation) -> Targets {
    match presentation {
        Presentation::Masculine => &[
            ("jawWidth", 0.55),
            ("chinWidth", 0.6),
            ("faceHeight", 0.3),
            ("eyeDepth", 0.8),
            ("browHeight", -0.6),
            ("noseWidth", 0.25),
            ("noseProjection", 0.2),
            ("eyeOpening", -0.3),
        ],
        Presentation::Feminine => &[
            ("faceWidth", -0.35),
            ("jawWidth", -0.85),
            ("chinWidth", -0.9),
            ("faceHeight", -0.45),
            ("eyeDepth", -0.9),
            ("browHeight", 0.7),
            ("lipThickness", 0.7),
            ("noseWidth", -0.6),
            ("noseProjection", -0.35),
            ("noseLength", -0.4),
            ("eyeOpening", 0.6),
            ("earHeight", -0.5),
        ],
        Presentation::Neutral => &[],
    }
}

/// Conditioned coefficients of the head model.
#[derive(Clone, Debug)]
pub struct Identity {
    pub coefficients: Vec<f64>,
    pub feature_weights: Vec<f64>,
    /// Strength of the later head shapes; empty before `SF4`.
    more: Vec<f64>,
}

struct Target {
    feature: &'static str,
    value: f64,
    /// Added to the natural value of the face instead of replacing it.
    added: bool,
    sources: String,
}

impl Target {
    /// Whether somebody chose it: only labels and chance have sources.
    fn is_chosen(&self) -> bool {
        self.sources.is_empty()
    }
}

pub(crate) struct Part {
    pub name: String,
    /// Render-vertex triangles.
    pub indices: Vec<u32>,
}

/// Head mesh as authored: render vertices split at texture seams.
pub(crate) struct HeadMesh {
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Model vertex of each render vertex.
    pub sources: Vec<u32>,
    pub parts: Vec<Part>,
}

pub(crate) struct Field {
    offset: usize,
    pub min: f64,
    pub max: f64,
}

pub(crate) struct Anchors {
    pub ear_center_z: f64,
    pub ear_top: f64,
    pub forehead_top: f64,
}

pub(crate) struct Model {
    pub vertex_count: usize,
    prior_count: usize,
    head_count: usize,
    scales: Vec<f64>,
    vectors: Vec<i16>,
    /// Head shapes after the first `prior_count`, for `SF4` faces.
    more_scales: Vec<f64>,
    pub field_data: Vec<u8>,
    pub fields: Vec<Field>,
    field_index: HashMap<String, usize>,
    gradients: Vec<f64>,
    features: HashMap<String, usize>,
    presets: HashMap<String, usize>,
    /// What single muscles of the face do.
    pub moves: Vec<Movement>,
    landmarks: Vec<[(usize, f64); 3]>,
    fixed: HashMap<String, usize>,
    pub anchors: Anchors,
    pub head: HeadMesh,
    /// Average head, per model vertex.
    pub template: Vec<[f32; 3]>,
    /// What takes every vertex from a head at 25 to one at 10 years (m).
    childhood: Vec<Vec3>,
    /// What has to stay in the mouth; see [`Model::inside_of_mouth`].
    inside: Vec<Inner>,
}

/// A vertex in the mouth.
struct Inner {
    vertex: usize,
    /// How deep (m) under the skin it has to be at least.
    depth: f64,
    /// Upper (0) or lower (1) teeth with their gums, or neither: the inside of
    /// the lips and the cheeks.
    row: Option<usize>,
    tooth: bool,
}

/// Skin around the mouth, without its inside, to look up by place.
struct Outside {
    cells: Table<[i32; 3], Vec<[Vec3; 3]>>,
}

impl Outside {
    const CELL: f64 = 0.004;
    /// Nothing comes out farther (m): it is over the other lip instead.
    const MOST: f64 = 0.004;

    fn cell(point: Vec3) -> [i32; 3] {
        point.map(|value| (value / Self::CELL).floor() as i32)
    }

    fn new(model: &Model, positions: &[Vec3]) -> Self {
        let mut cells: Table<_, Vec<_>> = Table::default();
        let skin = model.head.parts.iter().filter(|part| part.name == "skin");
        for triangle in skin.flat_map(|part| part.indices.as_chunks::<3>().0) {
            let triangle = triangle.map(|vertex| model.head.sources[vertex as usize] as usize);
            // Chin, lips and cheeks, without the nose.
            let near = triangle.iter().all(|&vertex| {
                let [x, y, z] = wide(model.template[vertex]);
                (0.17..0.262).contains(&y)
                    && x.abs() < 0.07
                    && z > 0.03
                    && model.field("mouthSock", vertex) < 0.05
            });
            if near {
                let ends = triangle.map(|vertex| positions[vertex]);
                let middle = scale(add(add(ends[0], ends[1]), ends[2]), 1.0 / 3.0);
                cells.entry(Self::cell(middle)).or_default().push(ends);
            }
        }
        Self { cells }
    }

    /// How far (m) a point is outside of the nearest triangle that it lies over
    /// or under, and where that one looks.
    fn over(&self, point: Vec3) -> Option<(f64, Vec3)> {
        let [i, j, k] = Self::cell(point);
        let mut nearest: Option<(f64, Vec3)> = None;
        for n in 0..125 {
            let near = [i + n % 5 - 2, j + n / 5 % 5 - 2, k + n / 25 - 2];
            for &[a, b, c] in self.cells.get(&near).into_iter().flatten() {
                let normal = cross(sub(b, a), sub(c, a));
                let area = length(normal);
                if area < 1e-12 {
                    continue;
                }
                let normal = scale(normal, 1.0 / area);
                let out = dot(sub(point, a), normal);
                let foot = sub(point, scale(normal, out));
                let side = |from: Vec3, to: Vec3| {
                    dot(cross(sub(to, from), sub(foot, from)), normal) > -0.15 * area
                };
                let over = side(a, b) && side(b, c) && side(c, a);
                let near = nearest.is_none_or(|(least, _)| out.abs() < least.abs());
                if over && near && out < Self::MOST {
                    nearest = Some((out, normal));
                }
            }
        }
        nearest
    }

    /// Whether nothing lies in front of a point on its way out: between the
    /// lips there is the other lip, or the far side of the mouth.
    fn in_sight(&self, point: Vec3, way: Vec3) -> bool {
        !self.cells.values().flatten().any(|&[a, b, c]| {
            let (u, v) = (sub(b, a), sub(c, a));
            let across = cross(way, v);
            let area = dot(u, across);
            if area.abs() < 1e-12 {
                return false;
            }
            let from = sub(point, a);
            let first = dot(from, across) / area;
            let turned = cross(from, u);
            let second = dot(way, turned) / area;
            let far = dot(v, turned) / area;
            first >= 0.0 && second >= 0.0 && first + second <= 1.0 && far > 1e-5
        })
    }
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("head metadata number")
}

fn index(value: &Value) -> usize {
    value.as_u64().expect("head metadata index") as usize
}

fn list(value: &Value) -> &[Value] {
    value.as_array().expect("head metadata list")
}

fn key(value: &Value) -> String {
    value["key"].as_str().expect("head metadata key").to_owned()
}

fn words<const N: usize, T>(bytes: &[u8], read: impl Fn([u8; N]) -> T) -> Vec<T> {
    bytes
        .as_chunks::<N>()
        .0
        .iter()
        .map(|chunk| read(*chunk))
        .collect()
}

fn triples<T: Copy>(values: &[T]) -> Vec<[T; 3]> {
    values.as_chunks::<3>().0.to_vec()
}

fn load_head() -> HeadMesh {
    let word = |offset: usize| {
        u32::from_le_bytes(HEAD[offset..offset + 4].try_into().expect("head header")) as usize
    };
    let json_length = word(12);
    let json: Value = serde_json::from_slice(&HEAD[20..20 + json_length]).expect("head JSON");
    let binary = &HEAD[20 + json_length + 8..];
    let bytes = |accessor: &Value, item_size: usize| {
        let accessor = &json["accessors"][index(accessor)];
        let view = &json["bufferViews"][index(&accessor["bufferView"])];
        let offset = view["byteOffset"].as_u64().unwrap_or(0) as usize
            + accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        (
            &binary[offset..offset + index(&accessor["count"]) * item_size],
            accessor.clone(),
        )
    };
    let mut head = HeadMesh {
        positions: Vec::new(),
        uvs: Vec::new(),
        sources: Vec::new(),
        parts: Vec::new(),
    };
    for primitive in list(&json["meshes"][0]["primitives"]) {
        let base = head.positions.len() as u32;
        let positions = words(
            bytes(&primitive["attributes"]["POSITION"], 12).0,
            f32::from_le_bytes,
        );
        let uvs = words(
            bytes(&primitive["attributes"]["TEXCOORD_0"], 8).0,
            f32::from_le_bytes,
        );
        head.positions.extend(triples(&positions));
        head.uvs.extend_from_slice(uvs.as_chunks::<2>().0);
        let extras = &primitive["extras"];
        head.sources.extend(words(
            bytes(&extras["sourceVertexIndicesAccessor"], 4).0,
            u32::from_le_bytes,
        ));
        const UNSIGNED_SHORT: u64 = 5123;
        let component = &json["accessors"][index(&primitive["indices"])]["componentType"];
        let indices: Vec<u32> = if component.as_u64() == Some(UNSIGNED_SHORT) {
            words(bytes(&primitive["indices"], 2).0, |b| {
                u16::from_le_bytes(b).into()
            })
        } else {
            words(bytes(&primitive["indices"], 4).0, u32::from_le_bytes)
        };
        head.parts.push(Part {
            name: extras["componentName"]
                .as_str()
                .expect("head part name")
                .to_owned(),
            indices: indices.into_iter().map(|vertex| vertex + base).collect(),
        });
    }
    head
}

impl Model {
    /// Parse the embedded data. It is fixed at build time, so malformed data is a packaging bug.
    pub fn load() -> Self {
        let metadata: Value = serde_json::from_str(METADATA).expect("head metadata");
        assert_eq!(&PAYLOAD[..8], b"SFGNMPL1", "head payload format");
        let header = words(&PAYLOAD[8..60], u32::from_le_bytes);
        let [
            _,
            _,
            vertex_count,
            prior_count,
            feature_count,
            expression_count,
            ..,
        ] = header[..]
            .iter()
            .map(|&value| value as usize)
            .collect::<Vec<_>>()[..]
        else {
            panic!("head payload header");
        };
        let (scale_offset, vector_offset) = (header[7] as usize, header[8] as usize);
        let (vector_bytes, field_offset) = (header[9] as usize, header[10] as usize);
        let vector_count = prior_count + feature_count + expression_count;

        let keyed = |name: &str, position: &dyn Fn(usize, &Value) -> usize| {
            list(&metadata[name])
                .iter()
                .enumerate()
                .map(|(row, item)| (key(item), position(row, item)))
                .collect::<HashMap<_, _>>()
        };
        let head = load_head();
        let mut template = vec![[0.0; 3]; vertex_count];
        // Reversed so the first render vertex of each model vertex wins.
        for (vertex, &source) in head.sources.iter().enumerate().rev() {
            template[source as usize] = head.positions[vertex];
        }
        let anchor = |name: &str| number(&metadata["fieldAnchors"][name]) / 1000.0;
        let mut scales: Vec<f64> = words(
            &PAYLOAD[scale_offset..scale_offset + vector_count * 4],
            |bytes| f32::from_le_bytes(bytes).into(),
        );
        let mut vectors = words(
            &PAYLOAD[vector_offset..vector_offset + vector_bytes],
            i16::from_le_bytes,
        );
        let mut presets = keyed("expressionPresets", &|_, item| index(&item["vectorIndex"]));
        let more = EXPRESSIONS[4..].chunks_exact(4 + vertex_count * 6);
        for (name, chunk) in ["smile", "cornersDown", "snarl"].into_iter().zip(more) {
            presets.insert(name.to_owned(), scales.len());
            let (scale, values) = chunk.split_at(4);
            scales.push(f32::from_le_bytes(scale.try_into().expect("four bytes")).into());
            vectors.extend(words(values, i16::from_le_bytes));
        }
        let head_count = index(&metadata["dimensions"]["headIdentityCount"]);
        let more_count = head_count - prior_count;
        let size = 8 + more_count * (4 + vertex_count * 3);
        assert_eq!(IDENTITIES.len(), size, "head shapes");
        let mut model = Self {
            vertex_count,
            prior_count,
            more_scales: words(&IDENTITIES[8..8 + more_count * 4], |bytes| {
                f32::from_le_bytes(bytes).into()
            }),
            head_count,
            scales,
            vectors,
            field_data: PAYLOAD[field_offset..].to_vec(),
            fields: list(&metadata["fields"])
                .iter()
                .enumerate()
                .map(|(row, field)| Field {
                    offset: row * vertex_count,
                    min: number(&field["min"]),
                    max: number(&field["max"]),
                })
                .collect(),
            field_index: keyed("fields", &|row, _| row),
            gradients: list(&metadata["features"])
                .iter()
                .flat_map(|feature| list(&feature["normalizedGradient"]))
                .map(|value| f64::from(number(value) as f32))
                .collect(),
            features: keyed("features", &|row, _| row),
            presets,
            moves: Movement::load(vertex_count),
            landmarks: list(&metadata["landmarks"]["definitions"])
                .iter()
                .map(|row| [0, 1, 2].map(|k| (index(&row[k * 2]), number(&row[k * 2 + 1]))))
                .collect(),
            fixed: metadata["fixedVertices"]
                .as_object()
                .expect("fixed vertices")
                .iter()
                .map(|(name, vertex)| (name.clone(), index(vertex)))
                .collect(),
            anchors: Anchors {
                ear_center_z: anchor("earCenterZmm"),
                ear_top: anchor("earTopMm"),
                forehead_top: anchor("foreheadTopMm"),
            },
            head,
            template,
            childhood: {
                assert_eq!(&CHILDHOOD[..8], b"SFCHLD01", "childhood format");
                assert_eq!(CHILDHOOD.len(), 16 + vertex_count * 6, "childhood size");
                let step = f32::from_le_bytes([12, 13, 14, 15].map(|k| CHILDHOOD[k]));
                let steps = words(&CHILDHOOD[16..], i16::from_le_bytes);
                let steps = steps.as_chunks::<3>().0.iter();
                steps
                    .map(|by| by.map(|by| f64::from(by) * f64::from(step)))
                    .collect()
            },
            inside: Vec::new(),
        };
        model.inside = model.inside_of_mouth();
        model
    }

    pub fn fixed_vertex(&self, name: &str) -> usize {
        self.fixed[name]
    }

    /// Value of an appearance field at a model vertex.
    pub fn field(&self, name: &str, vertex: usize) -> f64 {
        let field = &self.fields[self.field_index[name]];
        let raw = f64::from(self.field_data[field.offset + vertex]);
        field.min + raw / 255.0 * (field.max - field.min)
    }

    /// The right and the left eyeball.
    fn eyeballs(&self) -> [Eyeball; 2] {
        ["right_eye", "left_eye"].map(|name| {
            let part = self.head.parts.iter().find(|part| part.name == name);
            let vertices = &part.expect("eyeball").indices;
            let ball: std::collections::BTreeSet<usize> = (vertices.iter())
                .map(|&v| self.head.sources[v as usize] as usize)
                .collect();
            let ball: Vec<usize> = ball.into_iter().collect();
            let inner = |low: f64, high: f64| -> Vec<usize> {
                let own = ball.iter().copied().filter(|&v| {
                    self.field("cornea", v) < 0.5
                        && (low..high).contains(&self.field("irisAngle", v))
                });
                own.collect()
            };
            let (sclera, pupil) = (inner(26.0, 100.0), inner(-1.0, 7.5));
            Eyeball {
                ball,
                sclera,
                pupil,
            }
        })
    }

    /// Point of an eyeball in front of its pupil.
    fn pupil(&self, name: &str) -> usize {
        let part = self.head.parts.iter().find(|part| part.name == name);
        let vertices = &part.expect("eyeball").indices;
        let sources = vertices.iter().map(|&v| self.head.sources[v as usize]);
        sources
            .map(|vertex| vertex as usize)
            .max_by(|&a, &b| self.template[a][2].total_cmp(&self.template[b][2]))
            .expect("eyeballs have points")
    }

    /// The 68 standard facial landmarks, in meters.
    pub fn landmarks(&self, positions: &[Vec3]) -> Vec<Vec3> {
        self.landmarks
            .iter()
            .map(|corners| {
                [0, 1, 2].map(|axis| {
                    corners
                        .iter()
                        .map(|&(vertex, weight)| weight * positions[vertex][axis])
                        .sum()
                })
            })
            .collect()
    }

    fn gradient(&self, feature: usize) -> &[f64] {
        &self.gradients[feature * self.head_count..][..self.head_count]
    }

    /// Stable random head conditioned on the label targets (Matheron's rule).
    fn condition(&self, profile: &Profile, targets: &[Target]) -> Identity {
        let seed = profile.seed();
        let mut random = Randomizer::new(hash_seed(&format!("gnm-player:base:{seed}")));
        let mut coefficients: Vec<f64> = (0..self.prior_count)
            .map(|_| normal(&mut random).clamp(-PRIOR_LIMIT, PRIOR_LIMIT))
            .collect();
        if profile.edition >= Edition::Broad {
            // The first shapes stay the same as in a face without the others.
            let mut random = Randomizer::new(hash_seed(&format!("gnm-player:more:{seed}")));
            let more = (self.prior_count..self.head_count)
                .map(|_| normal(&mut random).clamp(-PRIOR_LIMIT, PRIOR_LIMIT));
            coefficients.extend(more);
        }
        // How much of what is only of this face there still is.
        let own = 1.0 - f64::from(profile.extra(Extra::Average)) / 100.0;
        if own < 1.0 {
            coefficients.iter_mut().for_each(|value| *value *= own);
        }
        let prior = coefficients.clone();
        coefficients.resize(self.head_count, 0.0);

        let active: Vec<usize> = targets.iter().map(|t| self.features[t.feature]).collect();
        let product = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let gram: Vec<Vec<f64>> = active
            .iter()
            .enumerate()
            .map(|(row, &a)| {
                let entry = |(column, &b): (usize, &usize)| {
                    let noise = match row == column {
                        true if targets[row].is_chosen() => CHOSEN_TAU * CHOSEN_TAU,
                        true => TARGET_TAU * TARGET_TAU,
                        false => 0.0,
                    };
                    product(self.gradient(a), self.gradient(b)) + noise
                };
                active.iter().enumerate().map(entry).collect()
            })
            .collect();
        let rhs: Vec<f64> = targets
            .iter()
            .zip(&active)
            .map(|(target, &a)| {
                let text = format!("gnm-player:target:{}:{}", target.feature, target.sources);
                let noise = normal(&mut Randomizer::new(hash_seed(&text)));
                let natural = product(self.gradient(a), &prior);
                if target.added {
                    let limit = natural.abs().max(TARGET_LIMIT);
                    return (natural + target.value).clamp(-limit, limit) - natural;
                }
                let noise = if target.is_chosen() { 0.0 } else { noise * own };
                target.value + TARGET_TAU * noise - natural
            })
            .collect();
        let mut feature_weights = vec![0.0; self.features.len()];
        for (weight, &a) in solve(gram, rhs).into_iter().zip(&active) {
            feature_weights[a] = weight;
            for (coefficient, gradient) in coefficients.iter_mut().zip(self.gradient(a)) {
                *coefficient += weight * gradient;
            }
        }
        if profile.edition >= Edition::Broad {
            // Chance and labels may add up to measures that hardly anyone has.
            // Those that somebody chose stay where they are meanwhile.
            let mut limits = vec![[-MEASURE_LIMIT, MEASURE_LIMIT]; feature_weights.len()];
            let mut rounds = 4;
            for (target, &row) in targets.iter().zip(&active) {
                if target.is_chosen() {
                    limits[row] = [target.value; 2];
                    rounds = 16;
                }
            }
            for _ in 0..rounds {
                for (row, weight) in feature_weights.iter_mut().enumerate() {
                    let gradient = self.gradient(row);
                    let measure = product(gradient, &coefficients);
                    let excess = measure - measure.clamp(limits[row][0], limits[row][1]);
                    if excess != 0.0 {
                        let step = excess / product(gradient, gradient);
                        *weight -= step;
                        for (coefficient, slope) in coefficients.iter_mut().zip(gradient) {
                            *coefficient -= step * slope;
                        }
                    }
                }
            }
        }
        Identity {
            coefficients,
            feature_weights,
            more: prior.get(self.prior_count..).unwrap_or(&[]).to_vec(),
        }
    }

    /// Broad head identity plus one conditioned variant per locally edited region.
    fn identities(&self, profile: &Profile) -> (Identity, Vec<(Feature, Identity)>) {
        let build = |local: Option<Feature>| {
            let mut targets: Vec<Target> = Vec::new();
            let global = [Feature::Head, Feature::Jaw, Feature::FaceProportion];
            let labels = global.into_iter().chain(local).map(|trait_| {
                let value = profile.get(trait_);
                let source = format!("{}:{value}", trait_.key());
                (source, label_targets(trait_, value), 1.0)
            });
            let presentation = profile.variation().map(|_| {
                let presentation = profile.presentation();
                let source = format!("presentation:{presentation:?}");
                let grown = profile.maturity();
                (source, presentation_targets(presentation), grown)
            });
            for (source, targets_, share) in labels.chain(presentation) {
                for &(feature, z) in targets_ {
                    let z = z * share;
                    if let Some(target) = targets.iter_mut().find(|t| t.feature == feature) {
                        target.value = (target.value + z).clamp(-TARGET_LIMIT, TARGET_LIMIT);
                        target.sources = format!("{},{source}", target.sources);
                    } else {
                        let sources = source.clone();
                        targets.push(Target {
                            feature,
                            value: z,
                            added: false,
                            sources,
                        });
                    }
                }
            }
            distinguish(profile, &mut targets);
            choose(profile, &mut targets);
            self.condition(profile, &targets)
        };
        let local = [
            Feature::Eyes,
            Feature::Nose,
            Feature::Mouth,
            Feature::EarShape,
        ]
        .into_iter()
        .filter(|&feature| !label_targets(feature, profile.get(feature)).is_empty())
        .map(|feature| (feature, build(Some(feature))))
        .collect();
        (build(None), local)
    }

    #[cfg(test)]
    pub fn identity(&self, profile: &Profile) -> Identity {
        self.identities(profile).0
    }

    fn add_vector(&self, positions: &mut [Vec3], vector: usize, coefficient: f64) {
        if coefficient == 0.0 {
            return;
        }
        let factor = coefficient * self.scales[vector];
        let size = self.vertex_count * 3;
        let deltas = self.vectors[vector * size..][..size].as_chunks::<3>().0;
        for (position, delta) in positions.iter_mut().zip(deltas) {
            for axis in 0..3 {
                position[axis] += factor * f64::from(delta[axis]);
            }
        }
    }

    fn reconstruct(&self, identity: &Identity) -> Vec<Vec3> {
        let mut positions: Vec<Vec3> = self.template.iter().map(|&p| wide(p)).collect();
        for k in 0..self.prior_count {
            self.add_vector(&mut positions, k, identity.coefficients[k]);
        }
        let deltas = &IDENTITIES[8 + self.more_scales.len() * 4..];
        let shapes = deltas.chunks_exact(self.vertex_count * 3);
        for ((weight, scale), shape) in identity.more.iter().zip(&self.more_scales).zip(shapes) {
            let factor = weight * scale;
            for (position, delta) in positions.iter_mut().zip(shape.as_chunks::<3>().0) {
                for axis in 0..3 {
                    position[axis] += factor * f64::from(delta[axis] as i8);
                }
            }
        }
        for (feature, &weight) in identity.feature_weights.iter().enumerate() {
            self.add_vector(&mut positions, self.prior_count + feature, weight);
        }
        positions
    }

    /// The head of a child in the place of that of the adult it will be.
    fn grow_younger(&self, profile: &Profile, positions: &mut [Vec3]) {
        let amount = profile.childhood();
        if amount == 0.0 {
            return;
        }
        // What tells people apart grows with them.
        let own = 1.0 - 0.35 * amount.min(1.0);
        for ((position, &usual), change) in
            (positions.iter_mut().zip(&self.template)).zip(&self.childhood)
        {
            for axis in 0..3 {
                let middle = f64::from(usual[axis]);
                position[axis] = middle + (position[axis] - middle) * own + amount * change[axis];
            }
        }
    }

    /// Head vertices in meters, per model vertex.
    pub fn positions(&self, profile: &Profile, expression: Expression) -> Vec<Vec3> {
        let (identity, local) = self.identities(profile);
        let base = self.reconstruct(&identity);
        let mut positions = base.clone();
        for (feature, identity) in local {
            let edited = self.reconstruct(&identity);
            for vertex in 0..self.vertex_count {
                let mask = local_mask(feature, wide(self.template[vertex]));
                if mask != 0.0 {
                    for axis in 0..3 {
                        positions[vertex][axis] +=
                            mask * (edited[vertex][axis] - base[vertex][axis]);
                    }
                }
            }
        }
        self.grow_younger(profile, &mut positions);
        let still = self.landmarks(&positions);
        if profile.variation().is_none() {
            for &(preset, weight) in expression.presets() {
                self.add_vector(&mut positions, self.presets[preset], weight);
            }
        } else {
            self.express(profile, expression, &mut positions);
            let moved = self.landmarks(&positions).into_iter().zip(still);
            let moved: Vec<Vec3> = moved.map(|(now, still)| sub(now, still)).collect();
            let template: Vec<Vec3> = self.template.iter().map(|&p| wide(p)).collect();
            let landmarks = self.landmarks(&template);
            let eyes = self.eyeballs();
            let shapes = eyes.each_ref().map(|eye| {
                eye.look_ahead(&mut positions);
                eye.shape(&positions)
            });
            crate::aging::reshape(profile, &template, &landmarks, &mut positions);
            let lid = LidCrease::of(profile);
            crate::aging::fold_lids(&lid, &landmarks, &template, &mut positions);
            for (eye, shape) in eyes.iter().zip(&shapes) {
                eye.restore(shape, true, &mut positions);
            }
            let settled = eyes.each_ref().map(|eye| eye.shape(&positions));
            crate::aging::settle(
                expression,
                (profile.age(), profile.childhood()),
                &moved,
                |points| self.landmarks(points),
                ["right_eye", "left_eye"].map(|name| self.pupil(name)),
                [&landmarks, &template],
                &mut positions,
            );
            for (eye, shape) in eyes.iter().zip(&settled) {
                eye.restore(shape, false, &mut positions);
            }
            self.cover_eyes(expression, &mut positions);
            if profile.edition >= Edition::Broad {
                // A smile may stretch the mouth further.
                let most = lerp(1.12, 1.3, expression.smiling()[0]);
                let own = self.landmarks(&positions);
                crate::aging::limit_mouth(most, &own, &landmarks, &template, &mut positions);
            }
            let [_, hidden] = expression.smiling();
            if hidden > 0.0 {
                self.hide_lower_teeth(hidden, &mut positions);
            }
            let opening = expression.opening();
            let mut closed = (opening < 1.0).then(|| positions.clone());
            if let Some(closed) = &mut closed {
                self.close_mouth(&template, &landmarks, closed);
            }
            if opening > 0.0 {
                self.even_teeth(&template, &mut positions);
            }
            // Lips part and close bit by bit.
            for (position, closed) in positions.iter_mut().zip(closed.into_iter().flatten()) {
                *position = lerp3(closed, *position, opening);
            }
            let young = (2.2 * profile.childhood()).min(1.0);
            if young * expression.smiling()[0] > 0.0 {
                let amount = young * expression.smiling()[0];
                self.fill_cheeks(amount, &template, &landmarks, &mut positions);
            }
            self.keep_inside(&mut positions);
            self.enlarge_eyes(profile, &mut positions);
        }
        positions
    }

    /// Larger eyes: balls, lids and lashes at the same time, less and less
    /// towards the cheeks, the brows and the middle of the nose. Balls stay
    /// round, and come forward half of what they grow.
    fn enlarge_eyes(&self, profile: &Profile, positions: &mut [Vec3]) {
        let more = f64::from(profile.extra(Extra::EyeSize)) / 100.0;
        if more == 0.0 {
            return;
        }
        for eye in self.eyeballs() {
            let middle = |place: &dyn Fn(usize) -> Vec3| {
                let sum = (eye.ball.iter()).fold([0.0; 3], |sum, &v| add(sum, place(v)));
                scale(sum, 1.0 / eye.ball.len() as f64)
            };
            let usual = middle(&|v| wide(self.template[v]));
            let now = middle(&|v| positions[v]);
            let far = |sum: f64, &v: &usize| sum + length(sub(positions[v], now));
            let radius = eye.ball.iter().fold(0.0, far) / eye.ball.len() as f64;
            // Half of it goes away from the nose, which has to fit between them.
            let kept = [-0.5 * radius * now[0].signum(), 0.0, 0.5 * radius];
            for (position, &place) in positions.iter_mut().zip(&self.template) {
                let away = length(sub(wide(place), usual));
                let side = smoothstep(0.0, 0.012, f64::from(place[0]).abs());
                let grow = more * side * (1.0 - smoothstep(0.016, 0.042, away));
                let step = sub(sub(*position, now), kept);
                *position = add(*position, scale(step, grow));
            }
        }
    }
}

impl Model {
    /// Lay lids that are closed over the eyeballs, wherever these look.
    pub fn cover_eyes(&self, expression: Expression, positions: &mut [Vec3]) {
        let Expression::Own(muscles) = expression else {
            return;
        };
        for (eye, name) in (self.eyeballs().iter()).zip(["eyes_closed_r", "eyes_closed_l"]) {
            let closed = smoothstep(0.55, 0.95, muscles.get(name));
            if closed > 0.0 {
                eye.cover(closed, &self.lids(eye), positions);
            }
        }
    }

    /// Points of the skin in front of an eyeball, and how far (m) from it they
    /// stay: the lining of the lids touches it.
    fn lids(&self, eye: &Eyeball) -> Vec<(usize, f64)> {
        let own: HashSet<usize> = eye.ball.iter().copied().collect();
        let template: Vec<Vec3> = self.template.iter().map(|&p| wide(p)).collect();
        let sum = (eye.pupil.iter()).fold([0.0; 3], |sum, &v| add(sum, template[v]));
        let pupil = scale(sum, 1.0 / eye.pupil.len().max(1) as f64);
        (0..self.vertex_count)
            .filter(|v| length(sub(template[*v], pupil)) < 0.022 && !own.contains(v))
            .map(|v| (v, lerp(0.001_4, 0.000_3, self.field("eyeSocket", v))))
            .collect()
    }

    /// Pull at the muscles of an expression, a bit more on one side of the face
    /// than on the other, as everybody does.
    fn express(&self, profile: &Profile, expression: Expression, positions: &mut [Vec3]) {
        let mut random = Randomizer::new(hash_seed(&format!("{}:muscles", profile.seed())));
        let mut around = |range: f64| (random.next_f64() + random.next_f64() - 1.0) * range;
        // The brows and the mouth of one face do not lean the same way.
        let (above, below) = (around(0.24), around(0.24));
        let muscles = expression.muscles();
        for (index, movement) in self.moves.iter().enumerate() {
            let side = match movement.name.rsplit_once('_') {
                // Both eyes close all the way.
                Some(("eyes_closed", _)) => 0.0,
                Some((_, "l" | "lb" | "lt")) => 1.0,
                Some((_, "r" | "rb" | "rt")) => -1.0,
                _ => 0.0,
            };
            let brow = movement.name.contains("brow");
            let lean = if brow { above } else { below };
            movement.apply(muscles.amount(index) * (1.0 + lean * side), positions);
        }
    }

    /// Children have full cheeks: a smile leaves no pit next to the corners of
    /// their mouths. What lies deeper there than the skin around it comes out.
    fn fill_cheeks(
        &self,
        amount: f64,
        template: &[Vec3],
        landmarks: &[Vec3],
        positions: &mut [Vec3],
    ) {
        let share = |vertex: usize| {
            let sides = [(48, -1.0), (54, 1.0)].map(|(corner, side)| {
                let way = sub(template[vertex], landmarks[corner]);
                let out = way[0] * side;
                let near = ((out - 0.010) / 0.015).powi(2)
                    + ((way[1] - 0.003) / 0.017).powi(2)
                    + (way[2] / 0.030).powi(2);
                // The lips stay as they are.
                (-near).exp() * smoothstep(0.0, 0.006, out)
            });
            amount * sides[0].max(sides[1])
        };
        let mut around: std::collections::BTreeMap<usize, (f64, Vec<usize>)> = Default::default();
        let skin = self.head.parts.iter().filter(|part| part.name == "skin");
        let mut own = Vec::new();
        for triangle in skin.flat_map(|part| part.indices.as_chunks::<3>().0) {
            let ends = triangle.map(|vertex| self.head.sources[vertex as usize]);
            let shares = ends.map(|vertex| share(vertex as usize));
            if shares.iter().all(|&share| share < 0.02)
                || self.field("mouthSock", ends[0] as usize) >= 0.05
            {
                continue;
            }
            own.push(ends);
            for k in 0..3 {
                let entry = around.entry(ends[k] as usize).or_default();
                entry.0 = shares[k];
                entry
                    .1
                    .extend([ends[(k + 1) % 3], ends[(k + 2) % 3]].map(|v| v as usize));
            }
        }
        let normals = smooth_normals(positions, &own);
        for _ in 0..50 {
            let moves: Vec<(usize, Vec3)> = (around.iter())
                .filter(|(_, (share, _))| *share >= 0.02)
                .map(|(&vertex, (share, beside))| {
                    let sum = beside
                        .iter()
                        .fold([0.0; 3], |sum, &v| add(sum, positions[v]));
                    let middle = scale(sum, 1.0 / beside.len() as f64);
                    let out = wide(normals[vertex]);
                    let deep = dot(sub(middle, positions[vertex]), out).max(0.0);
                    (vertex, scale(out, deep * share))
                })
                .collect();
            for (vertex, way) in moves {
                positions[vertex] = add(positions[vertex], way);
            }
        }
    }

    /// The lids go up and down with the eyes.
    pub fn follow_gaze(&self, up: f64, positions: &mut [Vec3]) {
        let template: Vec<Vec3> = self.template.iter().map(|&p| wide(p)).collect();
        let landmarks = self.landmarks(&template);
        let drop = -up * if up < 0.0 { 0.2 } else { 0.1 };
        let eyes = self.eyeballs();
        let shapes = eyes.each_ref().map(|eye| eye.shape(positions));
        crate::aging::drop_lids([drop; 2], &landmarks, &template, positions);
        crate::aging::move_lower_lids([up * 0.05; 2], &landmarks, &template, positions);
        for (eye, shape) in eyes.iter().zip(&shapes) {
            eye.restore(shape, false, positions);
        }
    }

    /// A smile shows the upper teeth; the lower ones stay behind the lip.
    fn hide_lower_teeth(&self, share: f64, positions: &mut [Vec3]) {
        let parts = self.head.parts.iter();
        let lower: HashSet<u32> = parts
            .filter(|part| part.name == "lower_teeth_and_gums")
            .flat_map(|part| &part.indices)
            .map(|&vertex| self.head.sources[vertex as usize])
            .collect();
        for vertex in lower {
            let position = &mut positions[vertex as usize];
            position[1] -= 0.0055 * share;
            position[2] -= 0.003 * share;
        }
    }

    /// Let the upper teeth end on one gentle curve instead of in steps.
    fn even_teeth(&self, template: &[Vec3], positions: &mut [Vec3]) {
        // Outer edge (m) of every tooth, from the middle, and how much
        // higher than the first one it ends.
        const TEETH: [[f64; 2]; 6] = [
            [0.0084, 0.0],
            [0.0146, 0.000_5],
            [0.0204, 0.000_3],
            [0.0239, 0.001],
            [0.0274, 0.001_5],
            [0.0309, 0.002],
        ];
        let parts = self.head.parts.iter();
        let upper: HashSet<usize> = parts
            .filter(|part| part.name == "upper_teeth_and_gums")
            .flat_map(|part| &part.indices)
            .map(|&vertex| self.head.sources[vertex as usize] as usize)
            .filter(|&vertex| self.field("teeth", vertex) > 0.5)
            .collect();
        let tooth = |[x, _, _]: Vec3| {
            let index = TEETH.iter().position(|[edge, _]| x.abs() < *edge)?;
            Some((index, usize::from(x > 0.0)))
        };
        let mut ends = [[[f64::MAX, f64::MIN]; 2]; TEETH.len()];
        for &vertex in &upper {
            if let Some((index, side)) = tooth(template[vertex]) {
                let [low, high] = &mut ends[index][side];
                *low = low.min(template[vertex][1]);
                *high = high.max(template[vertex][1]);
            }
        }
        let first = ends[0][0][0].min(ends[0][1][0]);
        for &vertex in &upper {
            let Some((index, side)) = tooth(template[vertex]) else {
                continue;
            };
            let [low, high] = ends[index][side];
            let missing = (low - first - TEETH[index][1]).clamp(-0.001_5, 0.002_5);
            // The neck of the tooth stays in the gum.
            let depth = (high - template[vertex][1]) / (high - low).max(1e-6);
            positions[vertex][1] -= missing * depth.clamp(0.0, 1.0);
        }
    }

    /// The inside of the mouth does not move with the skin, which may come to lie
    /// behind it: take teeth, gums and the inside of the lips back under it.
    fn keep_inside(&self, positions: &mut [Vec3]) {
        /// Width (m) of the slices of a row of teeth, and how many there are.
        const SLICE: f64 = 0.003;
        const SLICES: usize = 25;
        const FARTHEST: f64 = 0.003;
        let around = Outside::new(self, positions);
        let slice = |vertex: usize| {
            let from_first = f64::from(self.template[vertex][0]) / SLICE;
            (from_first + (SLICES / 2) as f64).clamp(0.0, (SLICES - 1) as f64)
        };
        // Teeth are hard: a row goes back as a whole, farther where it has to.
        let mut back = [[0.0f64; SLICES]; 2];
        for inner in self.inside.iter().filter(|inner| inner.tooth) {
            if let Some(row) = inner.row
                && let Some((out, normal)) = around.over(positions[inner.vertex])
                && out > -inner.depth
            {
                let own = (out + inner.depth) / normal[2].max(0.4);
                let most = &mut back[row][slice(inner.vertex).round() as usize];
                *most = most.max(own.min(0.006));
            }
        }
        for row in &mut back {
            // As far as the next ones, less those that are farther away.
            let own = *row;
            for (k, back) in row.iter_mut().enumerate() {
                for (other, far) in own.iter().enumerate() {
                    let apart = k.abs_diff(other) as f64;
                    *back = back.max(far * (1.0 - (apart / 5.0).powi(2)).max(0.0));
                }
            }
        }
        for inner in &self.inside {
            let place = &mut positions[inner.vertex];
            if let Some(row) = inner.row {
                let at = slice(inner.vertex);
                let row = &back[row];
                let next = (at as usize + 1).min(SLICES - 1);
                place[2] -= lerp(row[at as usize], row[next], at.fract());
            }
            if inner.tooth {
                continue;
            }
            // In a fold, the way back leads to the skin on its other side.
            let before = *place;
            for _ in 0..4 {
                match around.over(*place) {
                    Some((out, normal)) if out > -inner.depth + 1e-6 => {
                        *place = sub(*place, scale(normal, out + inner.depth));
                    }
                    _ => break,
                }
            }
            // Next to the corners it may lead right across the open mouth.
            if length(sub(*place, before)) > FARTHEST
                && !(around.over(before)).is_some_and(|(_, way)| around.in_sight(before, way))
            {
                *place = before;
            }
        }
    }

    /// What has to stay under the skin: not deeper than on the average head.
    fn inside_of_mouth(&self) -> Vec<Inner> {
        const TEETH: f64 = 0.000_4;
        const GUMS: f64 = 0.001_2;
        // Next to the edge of the lips.
        const EDGE: f64 = 0.000_3;
        let template: Vec<Vec3> = self.template.iter().map(|&p| wide(p)).collect();
        let around = Outside::new(self, &template);
        let mut inner = Vec::new();
        for part in &self.head.parts {
            let row = match part.name.as_str() {
                "upper_teeth_and_gums" => Some(0),
                "lower_teeth_and_gums" => Some(1),
                "skin" => None,
                _ => continue,
            };
            let vertices = part.indices.iter();
            let vertices = vertices.map(|&vertex| self.head.sources[vertex as usize] as usize);
            let own: HashSet<usize> = vertices
                .filter(|&vertex| row.is_some() || self.field("mouthSock", vertex) >= 0.5)
                .collect();
            inner.extend(own.into_iter().map(|vertex| {
                let tooth = self.field("teeth", vertex).clamp(0.0, 1.0);
                let own = match around.over(template[vertex]) {
                    Some((out, _)) => (-0.6 * out).max(0.0),
                    None => EDGE,
                };
                Inner {
                    vertex,
                    depth: lerp(GUMS, TEETH, tooth).min(own),
                    row,
                    tooth: row.is_some() && tooth > 0.02,
                }
            }));
        }
        inner.sort_unstable_by_key(|inner| inner.vertex);
        inner
    }

    /// Bring the lips together where the shape of the face leaves them apart.
    fn close_mouth(&self, template: &[Vec3], landmarks: &[Vec3], positions: &mut [Vec3]) {
        // Closed lips press on the teeth, which would show through them.
        for (vertex, position) in positions.iter_mut().enumerate() {
            position[2] -= 0.0055 * self.field("teeth", vertex);
        }
        // Pairs of points on the inner edges of the lips, from side to side.
        const PAIRS: [[usize; 2]; 3] = [[61, 67], [62, 66], [63, 65]];
        const REST: f64 = 0.000_1;
        let knots: [Vec3; 5] = [[48, 48], [61, 67], [62, 66], [63, 65], [54, 54]].map(|[a, b]| {
            let (a, b) = (landmarks[a], landmarks[b]);
            crate::math::lerp3(a, b, 0.5)
        });
        // Nor may the inside of one lip come out through the other.
        for (position, &[x, y, z]) in positions.iter_mut().zip(template) {
            let Some(next) = knots.iter().position(|knot| x < knot[0]).filter(|&k| k > 0) else {
                continue;
            };
            let (left, right) = (knots[next - 1], knots[next]);
            let line = crate::math::lerp3(left, right, (x - left[0]) / (right[0] - left[0]));
            let near = (1.0 - smoothstep(0.014, 0.022, x.abs()))
                * (1.0 - smoothstep(0.003, 0.007, (y - line[1]).abs()));
            // The nape is as high as the mouth and also behind it.
            let behind = line[2] - z;
            let inside = smoothstep(0.001, 0.003, behind) * (1.0 - smoothstep(0.045, 0.07, behind));
            position[2] -= 0.003 * near * inside;
        }
        // The lips move less than the push where it already fades.
        for _ in 0..4 {
            let lips = self.landmarks(positions);
            let gaps = PAIRS.map(|[a, b]| lips[a][1] - lips[b][1] - REST);
            if gaps.iter().all(|gap| gap.abs() < 0.000_05) {
                break;
            }
            let open = [0.0, gaps[0], gaps[1], gaps[2], 0.0];
            for (position, &[x, y, z]) in positions.iter_mut().zip(template) {
                let Some(next) = knots.iter().position(|knot| x < knot[0]).filter(|&k| k > 0)
                else {
                    continue;
                };
                let (left, right) = (knots[next - 1], knots[next]);
                let t = (x - left[0]) / (right[0] - left[0]);
                let open = open[next - 1] + (open[next] - open[next - 1]) * t;
                let deep = smoothstep(-0.05, -0.02, z - landmarks[62][2]);
                let height = y - (left[1] + (right[1] - left[1]) * t);
                let push = if height > 0.0 {
                    -0.35 * (1.0 - smoothstep(0.003, 0.014, height))
                } else {
                    0.65 * (1.0 - smoothstep(0.006, 0.026, -height))
                };
                position[1] += open * push * deep;
                if height <= 0.0 {
                    // The lower lip comes up in front of the inside of the upper one.
                    position[2] += 0.45 * open.max(0.0) * push * deep;
                }
            }
        }
    }
}

/// Region a local edit may move, on the average head: never the skull or the collar.
fn local_mask(feature: Feature, [x, y, z]: Vec3) -> f64 {
    let region = |offset: Vec3, size: Vec3| {
        let fade = |k: usize| 1.0 - smoothstep(0.68, 1.0, (offset[k] / size[k]).abs());
        fade(0) * fade(1) * fade(2)
    };
    match feature {
        Feature::Eyes => region(
            [x.abs() - 0.0311, y - 0.2995, z - 0.108],
            [0.025, 0.021, 0.04],
        ),
        Feature::Nose => region([x, y - 0.280, z - 0.132], [0.034, 0.040, 0.04]),
        Feature::Mouth => region([x, y - 0.231, z - 0.119], [0.041, 0.031, 0.046]),
        Feature::EarShape => region(
            [x.abs() - 0.084, y - 0.271, z - 0.018],
            [0.026, 0.044, 0.038],
        ),
        _ => 0.0,
    }
}

/// Approximately normal draw (sum of twelve uniforms).
fn normal(random: &mut Randomizer) -> f64 {
    (0..12).fold(0.0, |sum, _| sum + random.next_f64()) - 6.0
}

/// Solve a symmetric positive definite system by Cholesky decomposition.
fn solve(matrix: Vec<Vec<f64>>, mut x: Vec<f64>) -> Vec<f64> {
    let size = x.len();
    let mut lower = vec![vec![0.0; size]; size];
    for row in 0..size {
        for column in 0..=row {
            let known: f64 = (0..column).map(|k| lower[row][k] * lower[column][k]).sum();
            let rest = matrix[row][column] - known;
            lower[row][column] = if row == column {
                rest.sqrt()
            } else {
                rest / lower[column][column]
            };
        }
    }
    for row in 0..size {
        let known: f64 = (0..row).map(|k| lower[row][k] * x[k]).sum();
        x[row] = (x[row] - known) / lower[row][row];
    }
    for row in (0..size).rev() {
        let known: f64 = (row + 1..size).map(|k| lower[k][row] * x[k]).sum();
        x[row] = (x[row] - known) / lower[row][row];
    }
    x
}

/// Area-weighted smooth vertex normals.
pub fn smooth_normals(positions: &[[f64; 3]], triangles: &[[u32; 3]]) -> Vec<[f32; 3]> {
    use crate::math::{add, cross, sub};
    let mut normals = vec![[0f32; 3]; positions.len()];
    for triangle in triangles {
        let [a, b, c] = triangle.map(|vertex| positions[vertex as usize]);
        let normal = cross(sub(b, a), sub(c, a));
        for &vertex in triangle {
            let sum = &mut normals[vertex as usize];
            *sum = narrow(add(wide(*sum), normal));
        }
    }
    normals
        .into_iter()
        .map(|normal| narrow(normalize(wide(normal))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::Muscles;

    /// Largest accepted distance to the JavaScript original, in millimeters.
    const TOLERANCE_MM: f64 = 0.001;

    #[test]
    fn expressions_are_made_of_muscles() {
        let model = Model::load();
        assert_eq!(model.moves.len(), 68);
        for expression in Expression::ALL {
            // Fails for a name that does not exist.
            let still = expression.muscles() == Muscles::default();
            assert_eq!(still, expression == Expression::Neutral);
        }
        let closed = Muscles::default().with("eyes_closed", 1.0).unwrap();
        assert_eq!(closed.get("eyes_closed_l"), 1.0);
        assert_eq!(closed.get("jaw_drop"), 0.0);
        assert!(closed.with("eyebrow", 1.0).is_none());
        let half = Muscles::default().towards(&closed, 0.5);
        assert_eq!(half.get("eyes_closed"), 0.5);
        // Left is the side of the player, at positive x.
        let mean = |name: &str| {
            let movement = model.moves.iter().find(|movement| movement.name == name);
            let steps = movement.unwrap().steps();
            let (sum, count) = steps.fold((0.0, 0.0), |(sum, count), (vertex, step)| {
                let far = length(step);
                (
                    sum + far * f64::from(model.template[vertex][0]),
                    count + far,
                )
            });
            sum / count
        };
        for name in ["eyes_closed", "lip_corner_puller", "outer_brow_raiser"] {
            assert!(mean(&format!("{name}_l")) > 0.01, "{name}");
            assert!(mean(&format!("{name}_r")) < -0.01, "{name}");
        }
    }

    #[test]
    fn the_inside_of_the_mouth_stays_inside() {
        let model = Model::load();
        let (mut worst, mut all) = (0, 0);
        for seed in 0..12u32 {
            let profile = Profile::someone(seed * 37 + 5);
            for expression in Expression::ALL {
                let positions = model.positions(&profile, expression);
                let around = Outside::new(&model, &positions);
                let out = model.inside.iter().filter(|inner| {
                    let place = positions[inner.vertex];
                    around.over(place).is_some_and(|(out, _)| out > 0.000_2)
                });
                let count = out.count();
                worst = worst.max(count);
                all += count;
            }
        }
        eprintln!(
            "inside of the mouth: {worst} of {} out at most, {all} in all",
            model.inside.len()
        );
        // Some are between two folds of the lips, where nobody sees them.
        assert!(worst * 250 <= model.inside.len(), "{worst}");
    }

    #[test]
    fn nothing_comes_out_at_the_corners_of_the_mouth() {
        let model = Model::load();
        let people = (0..40u32).map(|seed| Profile::someone(seed * 13 + 5));
        // The inside of the lip of this one came out next to the smile.
        let known = "SF7~sports/default-v2~ajc3x~zp~fno31s~1e~f~124a4d~124a4d~4b270155542538000c272e335234304532383b07363a41003061~8000000000202000000020402110001~03dvf1b";
        for profile in people.chain([known.parse().unwrap()]) {
            for expression in [Expression::of(&profile), Expression::Smile, Expression::Sad] {
                let positions = model.positions(&profile, expression);
                let around = Outside::new(&model, &positions);
                for inner in model.inside.iter().filter(|inner| !inner.tooth) {
                    let place = positions[inner.vertex];
                    if let Some((out, way)) = around.over(place)
                        && way[2] > 0.0
                    {
                        let hidden = out < 0.001 || !around.in_sight(place, way);
                        assert!(hidden, "{profile} {expression:?} {}", inner.vertex);
                    }
                }
            }
        }
    }

    #[test]
    fn chosen_measures_are_those_of_the_face() {
        let model = Model::load();
        let (mut worst, mut farthest) = (0f64, [0f64; 2]);
        for (seed, &item) in (0u32..).zip(Extra::measures()) {
            for wanted in [-1.5, 0.0, 1.5] {
                let person = Profile::someone(seed * 31 + 7);
                let person = person.with_extra(item, Extra::of_measure(wanted));
                assert_eq!(item.measure(person.extra(item)), Some(wanted));
                let own = model.identity(&person).coefficients;
                let gradient = model.gradient(model.features[item.key()]);
                let found: f64 = gradient.iter().zip(&own).map(|(a, b)| a * b).sum();
                worst = worst.max((found - wanted).abs());
            }
        }
        assert!(worst < 0.1, "{worst} standard deviations away");
        // Neither do those that contradict each other bend the head.
        let mut random = Randomizer::new(5);
        for seed in 0..40 {
            let person = Profile::someone(seed);
            let every = Extra::measures().iter().fold(person, |own, &item| {
                let end = if random.chance(0.5) { 1 } else { u8::MAX };
                own.with_extra(item, end)
            });
            let far = |person: &Profile| {
                let points = model.positions(person, Expression::Neutral);
                let away = points.iter().zip(&model.template);
                away.map(|(p, &usual)| length(sub(*p, wide(usual))))
                    .fold(0.0, f64::max)
            };
            for (most, person) in farthest.iter_mut().zip([&person, &every]) {
                *most = most.max(far(person));
            }
        }
        let [usual, chosen] = farthest;
        assert!(chosen < 1.25 * usual, "{chosen} m, and {usual} m by chance");
    }

    #[test]
    fn faces_get_nearer_to_the_average() {
        let model = Model::load();
        for seed in 0..12u32 {
            let person = Profile::someone(seed * 17 + 3);
            let away = |percent: u8| {
                let own = model.identity(&person.with_extra(Extra::Average, percent));
                let all = own.coefficients.iter().chain(&own.more);
                all.map(|value| value * value).sum::<f64>().sqrt()
            };
            let [usual, half, all] = [0, 55, 100].map(away);
            assert!(half < 0.75 * usual && all < half, "{usual} {half} {all}");
        }
    }

    #[test]
    fn eyes_grow_as_a_whole() {
        let model = Model::load();
        for seed in 0..8u32 {
            let person = Profile::someone(seed * 29 + 11);
            let larger = person.with_extra(Extra::EyeSize, 30);
            for expression in [Expression::Neutral, Expression::Smile] {
                let before = model.positions(&person, expression);
                let after = model.positions(&larger, expression);
                for eye in model.eyeballs() {
                    let ball = |points: &[Vec3]| {
                        let own: Vec<Vec3> = eye.ball.iter().map(|&v| points[v]).collect();
                        let front = own.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
                        let side = |low: f64, p: &Vec3| low.min(p[0]);
                        let left = own.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
                        [left - own.iter().fold(f64::MAX, side), front]
                    };
                    let ([wide, front], [wider, nearer]) = (ball(&before), ball(&after));
                    assert!((wider / wide - 1.3).abs() < 0.001, "{person}");
                    // They do not pop out.
                    assert!((0.0..0.003).contains(&(nearer - front)), "{person}");
                }
                // The rest of the face is as it was.
                let moved = (before.iter().zip(&after)).filter(|(a, b)| a != b).count();
                assert!(moved * 2 < before.len(), "{moved} of {}", before.len());
            }
        }
    }

    #[test]
    fn heads_match_the_recorded_reference() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../reference/");
        let text = std::fs::read_to_string(format!("{root}faces.json")).unwrap();
        let faces: Value = serde_json::from_str(&text).unwrap();
        let model = Model::load();
        let mut worst = 0f64;
        for face in list(&faces) {
            let id = face["id"].as_str().unwrap();
            let profile: Profile = face["code"].as_str().unwrap().parse().unwrap();
            let identity = model.identity(&profile);
            let expected = list(&face["coefficients"]).iter().map(number);
            for (ours, theirs) in identity.coefficients.iter().zip(expected) {
                assert!((ours - theirs).abs() < 1e-9, "{id}: {ours} is not {theirs}");
            }
            let positions = model.positions(&profile, Expression::of(&profile));
            let recorded = std::fs::read(format!("{root}geometry/{id}.f32")).unwrap();
            let recorded = triples(&words(&recorded, f32::from_le_bytes));
            assert_eq!(recorded.len(), positions.len());
            for (ours, theirs) in positions.iter().zip(&recorded) {
                for axis in 0..3 {
                    worst = worst.max((ours[axis] - f64::from(theirs[axis])).abs() * 1000.0);
                }
            }
            let landmarks = model.landmarks(&positions);
            let expected: Vec<f64> = list(&face["landmarks"]).iter().map(number).collect();
            for (ours, theirs) in landmarks.as_flattened().iter().zip(expected) {
                assert!(
                    (ours - theirs).abs() < 1e-5,
                    "{id}: landmark {ours} is not {theirs}"
                );
            }
        }
        println!("50 heads, worst distance {worst} mm");
        assert!(worst < TOLERANCE_MM, "worst distance {worst} mm");
    }

    /// Eyes as open and mouths as level as those of people (Rana et al. 2023:
    /// 9.3 mm with a deviation of 1.1 between 20 and 39 years).
    #[test]
    fn faces_look_awake_and_calm() {
        const PEOPLE: u32 = 90;
        let model = Model::load();
        let kinds = [
            Presentation::Masculine,
            Presentation::Feminine,
            Presentation::Neutral,
        ];
        let middle = |points: &[Vec3], a: usize, b: usize| {
            [0, 1, 2].map(|k| (points[a][k] + points[b][k]) / 2.0)
        };
        let measure = |profile: &Profile, expression: Expression| {
            let points = model.landmarks(&model.positions(profile, expression));
            let gap = |a: [usize; 2], b: [usize; 2]| {
                let way = sub(middle(&points, a[0], a[1]), middle(&points, b[0], b[1]));
                way.iter().map(|v| v * v).sum::<f64>().sqrt() * 1000.0
            };
            let open = (gap([37, 38], [40, 41]) + gap([43, 44], [46, 47])) / 2.0;
            let corners = middle(&points, 48, 54)[1] - middle(&points, 62, 66)[1];
            [open, corners * 1000.0]
        };
        let faces: Vec<Profile> = (0..PEOPLE)
            .map(|k| Profile::new(k * 13 + 5, 18 + (k % 23) as u8, kinds[k as usize % 3]))
            .collect();
        let results: Vec<Vec<[f64; 2]>> = std::thread::scope(|scope| {
            let (faces, measure) = (&faces, &measure);
            let threads = Expression::ALL.map(|expression| {
                scope.spawn(move || faces.iter().map(|f| measure(f, expression)).collect())
            });
            threads.map(|one| one.join().expect("no panic")).into()
        });
        let mut means = Vec::new();
        for (expression, all) in Expression::ALL.into_iter().zip(&results) {
            let mean = [0, 1].map(|k| all.iter().map(|v| v[k]).sum::<f64>() / all.len() as f64);
            let spread = [0, 1].map(|k| {
                let square: f64 = all.iter().map(|v| (v[k] - mean[k]).powi(2)).sum();
                (square / all.len() as f64).sqrt()
            });
            println!(
                "{}: eyes {:.2} ± {:.2} mm, corners {:.2} ± {:.2} mm",
                expression.key(),
                mean[0],
                spread[0],
                mean[1],
                spread[1]
            );
            means.push(mean);
        }
        let usual = faces.iter().enumerate();
        let number = |face: &Profile| {
            let own = Expression::of(face);
            let mut all = Expression::ALL.iter();
            all.position(|&one| one == own).expect("its number")
        };
        let usual = usual.map(|(k, face)| results[number(face)][k][0]);
        let closed = usual.filter(|&open| open < 6.1).count();
        println!("{closed} of {PEOPLE} have their eyes half closed");
        let [neutral, .., smile, _, sad, _, _, _] = means[..] else {
            panic!("ten expressions");
        };
        assert!((8.2..9.3).contains(&neutral[0]), "eyes {} mm", neutral[0]);
        assert!((0.0..1.2).contains(&neutral[1]), "mouth {} mm", neutral[1]);
        assert!(smile[1] > 3.0, "smile {} mm", smile[1]);
        assert!(neutral[1] - sad[1] > 2.0, "sad {} mm", sad[1]);
        assert!(closed * 10 < PEOPLE as usize, "{closed} faces look sleepy");
    }
}
