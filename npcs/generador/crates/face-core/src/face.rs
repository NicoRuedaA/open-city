//! Assembles every visible part of a player.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::accessories::{Cover, Hat, Wearer, earrings, press_all};
use crate::appearance::{Appearance, SkinRegions};
use crate::extras::Extra;
use crate::eyes::{EyeTopology, EyeballVertices, Eyes};
use crate::facial_hair::{FacialFields, FacialHair, Skin, beard_underlay, brow_underlay};
use crate::feature::Feature;
use crate::hair::{self, Part, Scalp, ScalpFields, Tie};
use crate::math::{
    Vec3, add, dot, length, lerp3, luminance, normalize_or, scale, smoothstep, sub, wide,
};
use crate::mesh::{Detail, Mesh, StrandMesh};
use crate::model::{Model, smooth_normals};
use crate::outfit::{BUST_SEGMENTS, Bun, Bust, Glasses};
use crate::variation::Trait;
use crate::{Expression, Gaze, Muscles, Presentation, Profile, Randomizer, hash_seed};

/// Neighbors averaged per vertex when smoothing ambient occlusion.
pub const NEIGHBORS: usize = 8;
/// Appearance fields stored per head vertex.
pub const FIELD_COUNT: usize = 20;

/// Index ranges of the head parts.
#[derive(Clone, Debug)]
pub struct HeadParts {
    pub skin: Range<u32>,
    pub eyes: Range<u32>,
    pub teeth: Range<u32>,
    pub tongue: Range<u32>,
    pub cornea: Range<u32>,
    /// Scalp triangles of the solid hair envelope.
    pub envelope: Range<u32>,
}

/// Everything about the head mesh that is the same for every player.
#[derive(Clone, Debug)]
pub struct HeadTopology {
    pub vertex_count: usize,
    pub uvs: Vec<[f32; 2]>,
    /// Vertices of the average head.
    pub template: Vec<[f32; 3]>,
    /// Encoded appearance fields; see [`Self::field_ranges`].
    pub fields: Vec<[u8; FIELD_COUNT]>,
    /// Decoded value of 0 and 255 per field.
    pub field_ranges: [(f64, f64); FIELD_COUNT],
    /// Lash-line darkening and wet lid margin.
    pub eye_masks: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub parts: HeadParts,
    /// Vertices joined by an edge, seams included; -1 where there are fewer.
    pub neighbors: Vec<[i32; NEIGHBORS]>,
    /// Nose tip, alae, lower lids, mouth, chin and brow centers of the average head.
    pub region_anchors: [[f64; 3]; 8],
    /// How thick the average head is behind each vertex (m).
    pub thickness: Vec<f32>,
    /// Point of the surface of each vertex: vertices along texture seams share one.
    pub sources: Vec<u32>,
    /// First vertex of each point of the surface.
    pub points: Vec<u32>,
}

/// Neck of a body, for heads that are joined to one. Both lists have a value
/// for each of [`HeadTopology::points`].
#[derive(Clone, Debug)]
pub struct Neck {
    /// Place on the body (m).
    pub positions: Vec<[f32; 3]>,
    /// How much of the own shape stays: 0 at the seam, 1 from the jaw up.
    pub share: Vec<f32>,
}

impl Neck {
    /// Moves the points over to the body, and says how far the body has to
    /// move to meet them: heads differ in where they carry their neck.
    fn join(&self, points: &mut [Vec3]) -> Vec3 {
        let (mut shift, mut total) = ([0.0; 3], 0.0);
        for ((point, &place), &share) in points.iter().zip(&self.positions).zip(&self.share) {
            // The most in the middle of the transition.
            let weight = f64::from(share * (1.0 - share));
            let gap = sub(*point, wide(place));
            shift = add(shift, scale(gap, weight));
            total += weight;
        }
        // Sideways both are in the middle already.
        let shift = [0.0, shift[1] / total, shift[2] / total];
        for ((point, &place), &share) in points.iter_mut().zip(&self.positions).zip(&self.share) {
            if share < 1.0 {
                *point = lerp3(add(wide(place), shift), *point, share.into());
            }
        }
        shift
    }
}

/// Roots of the hair painted on the skin.
#[derive(Clone, Copy, Debug)]
pub struct Underlay {
    pub beard_tint: f64,
    pub beard_follicles: f64,
    pub brow_tint: f64,
}

/// Geometry and colors of one player, ready to draw.
#[derive(Clone, Debug)]
pub struct Face {
    pub profile: Profile,
    pub expression: Expression,
    pub appearance: Appearance,
    pub skin_regions: SkinRegions,
    pub landmarks: Vec<[f64; 3]>,
    /// Head vertices, in [`HeadTopology`] order.
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Crease depth (0..1) and curvature (1/mm).
    pub surface: Vec<[f32; 2]>,
    /// Beard and eyebrow root density.
    pub facial_density: Vec<[f32; 2]>,
    pub underlay: Underlay,
    /// Solid hair envelope: head vertices pushed out to the hair surface.
    pub envelope_positions: Vec<[f32; 3]>,
    pub envelope_normals: Vec<[f32; 3]>,
    pub hair: StrandMesh,
    pub part: Option<Part>,
    pub beard: StrandMesh,
    pub brows: StrandMesh,
    pub bust: Bust,
    pub bun: Option<Mesh>,
    pub glasses: Option<Glasses>,
    pub hat: Option<Hat>,
    pub earrings: Option<Mesh>,
    /// Ends of a scar that is not in the usual place.
    pub scar: Option<[[f64; 3]; 2]>,
    pub eyes: Eyes,
}

/// What a muscle does to a head when it goes all the way.
#[derive(Clone, Debug)]
pub struct FaceShape {
    /// One of [`Muscles::names`].
    pub name: &'static str,
    /// Points of the surface of the head that move, and how far (m). They move
    /// all vertices that have their number in [`HeadTopology::sources`].
    pub moved: Vec<(u32, [f32; 3])>,
}

/// Generates faces. Building one takes a moment, so share it.
pub struct FaceGenerator {
    model: Model,
    topology: HeadTopology,
    /// Triangles over model vertices: the whole head and its skin.
    all: Vec<[u32; 3]>,
    skin: Vec<[u32; 3]>,
    is_skin: Vec<bool>,
    /// Model vertices of the ears.
    is_ear: Vec<bool>,
    scalp_height: Vec<f32>,
    scalp_front: Vec<f32>,
    neck: Vec<usize>,
    /// Model vertices where each haircut is tied.
    ties: Vec<[Option<usize>; 2]>,
    /// First render vertex of each model vertex.
    representative: Vec<u32>,
    eyes: EyeTopology,
    scalp: Scalp,
    facial_hair: FacialHair,
}

impl Default for FaceGenerator {
    fn default() -> Self {
        Self::new()
    }
}

fn triangles(indices: &[u32]) -> &[[u32; 3]] {
    indices.as_chunks::<3>().0
}

impl Face {
    /// How deep the skin folds: on the forehead, between the brows, next to the
    /// eyes and on the cheeks, by the expression and the years; and in the fine
    /// lines that only old skin has: around the lips, on the cheeks, under the
    /// eyes, and on chin and forehead.
    pub fn wrinkles(&self) -> [[f64; 4]; 2] {
        let age = f64::from(self.profile.age());
        let Some(variation) = self.profile.variation() else {
            return [self.expression.wrinkles(age), [0.0; 4]];
        };
        // Some look older than others of the same age.
        let own = variation.amount(Trait::Wrinkles) - 0.5;
        let looks = age + 0.45 * own * (age - 24.0).max(0.0);
        let old = ((looks - 46.0) / 38.0).clamp(0.0, 1.2);
        let old = old * old * (2.2 - 1.1 * old);
        // Skin that grows a beard is thicker there, and a smile pulls it flat.
        let lips = match self.profile.presentation() {
            Presentation::Masculine => 0.7,
            Presentation::Feminine => 1.25,
            Presentation::Neutral => 1.0,
        } * (1.0 - 0.7 * self.expression.smiling()[0]);
        [
            self.expression.wrinkles(looks),
            [3.2 * lips, 2.4, 1.8, 1.7].map(|most| most * old),
        ]
    }
}

impl FaceGenerator {
    pub fn new() -> Self {
        let model = Model::load();
        let head = &model.head;
        let count = head.positions.len();
        let sources = &head.sources;
        let part = |name: &str| {
            let part = head.parts.iter().find(|part| part.name == name);
            triangles(&part.expect("head part").indices)
        };
        let decode = |name: &str| -> Vec<f32> {
            sources
                .iter()
                .map(|&source| model.field(name, source as usize) as f32)
                .collect()
        };
        let to_sources = |list: &[[u32; 3]]| -> Vec<[u32; 3]> {
            list.iter()
                .map(|t| t.map(|vertex| sources[vertex as usize]))
                .collect()
        };
        let [scalp_height, scalp_front] = ["scalpHeight", "scalpFront"].map(decode);
        let [ear, eye_socket, mouth_sock, lip] =
            ["ear", "eyeSocket", "mouthSock", "lip"].map(decode);
        let glass = decode("cornea");

        let skin = part("skin");
        let (cornea, eyeballs): (Vec<[u32; 3]>, Vec<_>) = ["left_eye", "right_eye"]
            .into_iter()
            .flat_map(part)
            .partition(|triangle| triangle.iter().all(|&vertex| glass[vertex as usize] >= 0.5));
        let envelope = skin.iter().copied().filter(|triangle| {
            triangle.iter().map(|&vertex| vertex as usize).all(|v| {
                scalp_height[v] > -62.0
                    && ear[v] < 0.5
                    && eye_socket[v] < 0.5
                    && mouth_sock[v] < 0.5
            })
        });
        let mut indices: Vec<[u32; 3]> = Vec::new();
        let mut range = |list: Vec<[u32; 3]>| {
            let start = indices.len() as u32 * 3;
            indices.extend(list);
            start..indices.len() as u32 * 3
        };
        let parts = HeadParts {
            skin: range(skin.to_vec()),
            eyes: range(eyeballs),
            teeth: range([part("upper_teeth_and_gums"), part("lower_teeth_and_gums")].concat()),
            tongue: range(part("tongue").to_vec()),
            cornea: range(cornea.clone()),
            envelope: range(envelope.collect()),
        };

        let mut representative = vec![0u32; model.vertex_count];
        for (vertex, &source) in sources.iter().enumerate().rev() {
            representative[source as usize] = vertex as u32;
        }
        let all: Vec<[u32; 3]> = head
            .parts
            .iter()
            .flat_map(|part| to_sources(triangles(&part.indices)))
            .collect();
        let source_skin = to_sources(skin);
        let mut is_ear = vec![false; model.vertex_count];
        for (&source, &ear) in sources.iter().zip(&ear) {
            is_ear[source as usize] |= ear > 0.3;
        }
        let mut is_skin = vec![false; count];
        for &vertex in skin.as_flattened() {
            is_skin[vertex as usize] = true;
        }
        let template: Vec<Vec3> = model.template.iter().map(|&point| wide(point)).collect();
        let landmarks = model.landmarks(&template);
        let average = |list: &[usize]| {
            let sum = |axis: usize| list.iter().map(|&k| landmarks[k][axis]).sum::<f64>();
            [0, 1, 2].map(|axis| sum(axis) / list.len() as f64)
        };
        let region_anchors: [&[usize]; 8] = [
            &[30],
            &[31],
            &[35],
            &[40, 41],
            &[46, 47],
            &[48, 54],
            &[8],
            &[21, 22],
        ];

        let balls = ["right_eye", "left_eye"].map(|name| {
            let (mut interior, mut cornea) = (BTreeSet::new(), BTreeSet::new());
            for &vertex in part(name).as_flattened() {
                let vertex = vertex as usize;
                let set = if glass[vertex] >= 0.5 {
                    &mut cornea
                } else {
                    &mut interior
                };
                set.insert(sources[vertex] as usize);
            }
            EyeballVertices { interior, cornea }
        });
        let eyes = EyeTopology::build(&model, &source_skin, balls);
        let eye_masks = eyes.surface_masks(&model);
        let scalp = Scalp::build(
            &head.positions,
            skin,
            &cornea,
            &ScalpFields {
                scalp: &scalp_height,
                front: &scalp_front,
                ear: &ear,
                eye_socket: &eye_socket,
                mouth_sock: &mouth_sock,
                lip: &lip,
            },
            model.anchors.forehead_top,
            model.anchors.ear_top,
        );
        let fields = FacialFields {
            brow_t: decode("browT"),
            brow_d: decode("browD"),
            beard_upper: decode("beardUpper"),
            beard_lower: decode("beardLower"),
            mouth_dx: decode("mouthDX"),
            mouth_dy: decode("mouthDY"),
            scalp: scalp_height.clone(),
            scalp_front: scalp_front.clone(),
            lip,
            mouth_sock,
            ear,
            eye_socket,
        };
        let facial_hair = FacialHair::build(&head.positions, sources, skin, fields, &landmarks);
        let topology = HeadTopology {
            vertex_count: count,
            uvs: head.uvs.clone(),
            template: head.positions.clone(),
            fields: sources
                .iter()
                .map(|&source| {
                    std::array::from_fn(|k| {
                        model.field_data[k * model.vertex_count + source as usize]
                    })
                })
                .collect(),
            field_ranges: std::array::from_fn(|k| (model.fields[k].min, model.fields[k].max)),
            eye_masks: sources
                .iter()
                .map(|&source| eye_masks[source as usize])
                .collect(),
            indices: indices.into_flattened(),
            parts,
            neighbors: neighbors(&all, sources, &representative),
            region_anchors: region_anchors.map(average),
            thickness: crate::model::THICKNESS
                .iter()
                .map(|&value| f32::from(value) / 255.0 * crate::model::THICKEST)
                .collect(),
            sources: sources.clone(),
            points: representative.clone(),
        };
        Self {
            neck: neck_loop(&source_skin, &template),
            ties: (0..hair::count())
                .map(|cut| match hair::tie(cut) {
                    None => [None; 2],
                    Some(Tie { place, .. }) => {
                        let at = |side: f64| {
                            let place = [place[0] * side, place[1], place[2]];
                            Some(tie_anchor(&model, &source_skin, &template, place))
                        };
                        // The right side of the head is at -x.
                        if place[0] == 0.0 {
                            [at(1.0), None]
                        } else {
                            [at(-1.0), at(1.0)]
                        }
                    }
                })
                .collect(),
            topology,
            all,
            skin: source_skin,
            is_skin,
            is_ear,
            scalp_height,
            scalp_front,
            representative,
            eyes,
            scalp,
            facial_hair,
            model,
        }
    }

    pub(crate) fn model(&self) -> &Model {
        &self.model
    }

    pub(crate) fn eyelids(&self) -> &EyeTopology {
        &self.eyes
    }

    /// Triangles of the whole head over the points of its surface.
    pub(crate) fn triangles(&self) -> &[[u32; 3]] {
        &self.all
    }

    pub fn topology(&self) -> &HeadTopology {
        &self.topology
    }

    /// The face of a player with its default expression and gaze.
    pub fn generate(&self, profile: &Profile, detail: Detail) -> Face {
        self.generate_with(profile, Expression::of(profile), Gaze::of(profile), detail)
    }

    pub fn generate_with(
        &self,
        profile: &Profile,
        expression: Expression,
        gaze: Gaze,
        detail: Detail,
    ) -> Face {
        self.build(profile, expression, gaze, detail, None).0
    }

    /// What every muscle does to the head of a player, from a neutral face: the
    /// shapes that a game mixes so that somebody blinks, speaks or laughs. The
    /// lids of everybody close as far as their eyes are open.
    pub fn shapes(&self, profile: &Profile) -> Vec<FaceShape> {
        let still = (self.model).positions(profile, Expression::Own(Muscles::default()));
        let shape = |name: &'static str| {
            if profile.variation().is_none() {
                // Classic faces have only the expressions of the original.
                let mut moves = self.model.moves.iter();
                let movement = moves.find(|one| one.name == name);
                let steps = movement.into_iter().flat_map(|one| one.steps());
                let moved = steps.map(|(v, step)| (v as u32, crate::math::narrow(step)));
                return FaceShape {
                    name,
                    moved: moved.collect(),
                };
            }
            let muscles = Muscles::default().with(name, 1.0);
            let own = Expression::Own(muscles.expect("a muscle that exists"));
            let points = self.model.positions(profile, own);
            let moved = points.iter().zip(&still).enumerate();
            let moved = moved.map(|(v, (&now, &before))| (v as u32, sub(now, before)));
            FaceShape {
                name,
                moved: (moved.filter(|(_, step)| dot(*step, *step) > 1e-10))
                    .map(|(v, step)| (v, crate::math::narrow(step)))
                    .collect(),
            }
        };
        let names = Muscles::names();
        let workers = std::thread::available_parallelism().map_or(4, usize::from);
        std::thread::scope(|scope| {
            let shape = &shape;
            let parts: Vec<_> = (names.chunks(names.len().div_ceil(workers)))
                .map(|names| {
                    scope.spawn(move || names.iter().map(|name| shape(name)).collect::<Vec<_>>())
                })
                .collect();
            parts
                .into_iter()
                .flat_map(|part| part.join().expect("shapes of a face"))
                .collect()
        })
    }

    /// From the chin to the top of the head (m), without the hair.
    pub fn head_height(&self, profile: &Profile) -> f64 {
        let [chin, top] = self.head_ends(profile);
        top - chin
    }

    /// Where (m) the chin and the top of the head are.
    pub fn head_ends(&self, profile: &Profile) -> [f64; 2] {
        let points = self.model.positions(profile, Expression::Neutral);
        let heights = self.skin.iter().flatten().map(|&v| points[v as usize][1]);
        let top = heights.fold(f64::MIN, f64::max);
        [self.model.landmarks(&points)[8][1], top]
    }

    /// A face whose neck goes over into that of a body, and how far (m) the
    /// body moves to meet it.
    pub fn generate_on(
        &self,
        neck: &Neck,
        profile: &Profile,
        expression: Expression,
        gaze: Gaze,
        detail: Detail,
    ) -> (Face, [f64; 3]) {
        self.build(profile, expression, gaze, detail, Some(neck))
    }

    fn build(
        &self,
        profile: &Profile,
        expression: Expression,
        gaze: Gaze,
        detail: Detail,
        neck: Option<&Neck>,
    ) -> (Face, Vec3) {
        let mut appearance = Appearance::of(profile);
        let sources = &self.model.head.sources;
        let mut points = self.model.positions(profile, expression);
        if gaze != Gaze::Ahead {
            self.eyes.turn(&mut points, gaze.angles());
            if profile.variation().is_some() {
                self.model.follow_gaze(gaze.angles()[1], &mut points);
                self.model.cover_eyes(expression, &mut points);
            }
        }
        let shift = neck.map_or([0.0; 3], |neck| neck.join(&mut points));
        let points: Vec<Vec3> = points
            .into_iter()
            .map(|point| wide(crate::math::narrow(point)))
            .collect();
        let varied = profile.variation().is_some();
        let surface = |points: &[Vec3]| {
            let point_normals = smooth_normals(points, &self.all);
            let terms = surface_terms(points, &point_normals, &self.all, varied);
            let positions: Vec<[f32; 3]> = sources
                .iter()
                .map(|&s| crate::math::narrow(points[s as usize]))
                .collect();
            let normals: Vec<[f32; 3]> =
                sources.iter().map(|&s| point_normals[s as usize]).collect();
            (point_normals, terms, positions, normals)
        };
        let (point_normals, terms, positions, normals) = surface(&points);
        let landmarks = self.model.landmarks(&points);

        let wearer = Wearer {
            points: &points,
            skin: &self.skin,
            is_ear: &self.is_ear,
            landmarks: &landmarks,
            ear_tops: ["rightEarTop", "leftEarTop"]
                .map(|name| points[self.model.fixed_vertex(name)]),
        };
        let choice = |name: &str| hash_seed(&format!("{}:{name}", profile.seed()));
        let kind = profile.get(Feature::Headwear) as usize;
        let (hat, cover) = (kind > 0)
            .then(|| {
                let kit = [appearance.kit_primary, appearance.kit_secondary]
                    .map(|color| color.map(crate::math::srgb_to_linear));
                let hairy = appearance.hair_style.is_some();
                let own = crate::Casual::of(profile).and_then(|casual| casual.hat_color);
                let own = own.map(|hat| crate::cloth_color(crate::appearance::color(hat.0)));
                Hat::wear(&wearer, kind, choice("headwear"), (kit, own), hairy)
            })
            .or_else(|| {
                // Match clothes: in the color of the shirt, or black.
                let width =
                    [0.007, 0.026][usize::from(profile.extra(Extra::Headband)).checked_sub(1)?];
                let color = match choice("headband") % 3 {
                    0 => appearance.kit_primary.map(crate::math::srgb_to_linear),
                    1 => [0.55, 0.55, 0.54],
                    _ => [0.012, 0.012, 0.013],
                };
                let hairy = appearance.hair_style.is_some();
                Some(Hat::band(&wearer, width, color, hairy))
            })
            .unzip();
        let cover = cover.as_ref();
        // Long hair under a hat presses the ears down.
        let covered = appearance.hair_style.as_ref();
        let tucked = cover.filter(|_| covered.is_some_and(|style| style.covers_ears()));
        let tucked = tucked.map(|cover| -> Vec<Vec3> {
            let ears = points.iter().zip(&self.is_ear);
            ears.map(|(&point, &ear)| if ear { cover.tuck(point) } else { point })
                .collect()
        });
        let (point_normals, terms, positions, normals) = match &tucked {
            Some(points) => surface(points),
            None => (point_normals, terms, positions, normals),
        };
        let points = tucked.as_deref().unwrap_or(&points);
        let scar = scar(profile, &landmarks);
        if let Some(style) = &mut appearance.hair_style {
            let on_top = (0..positions.len())
                .filter(|&v| self.is_skin[v] && self.scalp_height[v] > 20.0)
                .map(|v| wide(positions[v]));
            let mut extent = [0.0; 4];
            for [x, y, z] in on_top {
                let depth = z - hair::HEAD_CENTER[2];
                for (most, value) in extent.iter_mut().zip([y, x.abs(), depth, -depth]) {
                    *most = f64::max(*most, value);
                }
            }
            style.extent = extent;
        }
        let (envelope_positions, envelope_normals) =
            self.envelope(&appearance, points, &positions, &normals, cover);
        let bust = Bust::fit(&self.neck, points, &self.skin, profile);
        let skin = Skin {
            positions: &positions,
            normals: &normals,
            seed: profile.seed(),
            detail,
        };
        let brows = self
            .facial_hair
            .brows(&appearance.brow_style, &skin, scar.as_ref());
        let beard = self
            .facial_hair
            .beard(&appearance.beard_style, &skin, &bust);
        let knots = match &appearance.hair_style {
            Some(style) => self.ties[style.index].map(|anchor| {
                // A hat takes its place.
                let anchor = anchor
                    .filter(|&anchor| cover.is_none_or(|cover| !cover.hides(points[anchor])))?;
                let normal = wide(point_normals[anchor]);
                let normal = normalize_or(normal, normal);
                let radius = style.tie()?.radius;
                let root = self.representative[anchor];
                Some(Bun::seat(points[anchor], normal, root, radius))
            }),
            None => [None; 2],
        };
        let head = hair::Head {
            positions: &positions,
            normals: &normals,
            bust: &bust,
            knots,
            cover,
            brow_top: landmarks[17..27]
                .iter()
                .map(|p| p[1])
                .fold(f64::NEG_INFINITY, f64::max),
        };
        let (hair, part) = match &appearance.hair_style {
            Some(style) => {
                let (hair, part) = hair::grow(&self.scalp, style, &head, profile.seed(), detail);
                (hair, Some(part))
            }
            None => (StrandMesh::default(), None),
        };
        let [mut beard_tint, beard_follicles] = beard_underlay(&appearance.beard_style);
        if profile.variation().is_some() {
            // White and blond hair casts no shade through the skin.
            let light = luminance(appearance.beard.mean().map(crate::math::srgb_to_linear));
            let light = smoothstep(0.07, 0.26, light);
            beard_tint *= 1.0 - 0.75 * light.max(appearance.beard.grey_fraction);
        }
        let face = Face {
            expression,
            skin_regions: SkinRegions::of(profile),
            surface: sources
                .iter()
                .map(|&source| terms[source as usize])
                .collect(),
            facial_density: self.facial_hair.underlay(&appearance, positions.len()),
            underlay: Underlay {
                beard_tint,
                beard_follicles,
                brow_tint: brow_underlay(&appearance.brow_style),
            },
            glasses: appearance.glasses.then(|| {
                if profile.variation().is_some() {
                    Glasses::wear(&wearer, choice("glasses"))
                } else {
                    Glasses::fit(&self.model, points, &landmarks)
                }
            }),
            hat,
            earrings: (profile.extra(Extra::Earrings) > 0)
                .then(|| earrings(&wearer, profile.extra(Extra::Earrings), choice("earrings"))),
            scar,
            eyes: Eyes::fit(
                &self.eyes,
                profile,
                points,
                &point_normals,
                &self.representative,
            ),
            profile: *profile,
            bun: knots
                .iter()
                .flatten()
                .map(Bun::core)
                .reduce(|mut all, core| {
                    all.append(core);
                    all
                }),
            appearance,
            landmarks,
            positions,
            normals,
            envelope_positions,
            envelope_normals,
            hair,
            part,
            beard,
            brows,
            bust,
        };
        (face, shift)
    }

    fn envelope(
        &self,
        appearance: &Appearance,
        points: &[Vec3],
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        cover: Option<&Cover>,
    ) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
        let mut raised = positions.to_vec();
        if let Some(style) = &appearance.hair_style {
            for vertex in (0..raised.len()).filter(|&vertex| self.is_skin[vertex]) {
                let thickness = style.envelope_mm(
                    self.scalp_height[vertex].into(),
                    self.scalp_front[vertex].into(),
                    wide(positions[vertex]),
                ) / 1000.0;
                if thickness > 0.0 {
                    for axis in 0..3 {
                        let offset = f64::from(normals[vertex][axis]) * thickness;
                        raised[vertex][axis] = (f64::from(raised[vertex][axis]) + offset) as f32;
                    }
                }
            }
        }
        if let Some(cover) = cover {
            press_all(cover, &mut raised);
        }
        // Vertices duplicated along texture seams share one normal.
        let sources = &self.model.head.sources;
        let mut welded = points.to_vec();
        for (&source, &point) in sources.iter().zip(&raised) {
            welded[source as usize] = wide(point);
        }
        let welded = smooth_normals(&welded, &self.skin);
        (
            raised,
            sources
                .iter()
                .map(|&source| welded[source as usize])
                .collect(),
        )
    }
}

/// Ring neighbors of the jersey, for smoothing ambient occlusion.
pub fn bust_neighbors(vertex_count: usize) -> Vec<[i32; NEIGHBORS]> {
    let count = vertex_count as i32;
    let segments = BUST_SEGMENTS as i32;
    (0..count)
        .map(|vertex| {
            let (ring, segment) = (vertex - vertex % segments, vertex % segments);
            let up = if vertex >= segments {
                vertex - segments
            } else {
                -1
            };
            let down = if vertex + segments < count {
                vertex + segments
            } else {
                -1
            };
            let next = ring + (segment + 1) % segments;
            let previous = ring + (segment + segments - 1) % segments;
            [next, previous, up, down, -1, -1, -1, -1]
        })
        .collect()
}

fn edges(triangles: &[[u32; 3]]) -> impl Iterator<Item = (usize, usize)> {
    triangles
        .iter()
        .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)].map(|(a, b)| (a as usize, b as usize)))
}

fn neighbors(
    triangles: &[[u32; 3]],
    sources: &[u32],
    representative: &[u32],
) -> Vec<[i32; NEIGHBORS]> {
    let mut adjacent: Vec<Vec<usize>> = vec![Vec::new(); representative.len()];
    for (a, b) in edges(triangles).filter(|(a, b)| a != b) {
        for (from, to) in [(a, b), (b, a)] {
            if !adjacent[from].contains(&to) {
                adjacent[from].push(to);
            }
        }
    }
    sources
        .iter()
        .map(|&source| {
            let around = &adjacent[source as usize];
            std::array::from_fn(|slot| {
                around
                    .get(slot)
                    .map_or(-1, |&other| representative[other] as i32)
            })
        })
        .collect()
}

/// Ordered open edge of the skin around the neck, over model vertices.
fn neck_loop(skin: &[[u32; 3]], template: &[Vec3]) -> Vec<usize> {
    let mut uses: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    for (a, b) in edges(skin) {
        *uses.entry((a.min(b), a.max(b))).or_default() += 1;
    }
    let mut next: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for ((a, b), _) in uses.into_iter().filter(|&(_, count)| count == 1) {
        next.entry(a).or_default().push(b);
        next.entry(b).or_default().push(a);
    }
    let lowest = *next
        .keys()
        .min_by(|&&a, &&b| template[a][1].total_cmp(&template[b][1]))
        .expect("the skin is open at the neck");
    let mut path = vec![lowest];
    let (mut previous, mut current) = (usize::MAX, lowest);
    while let Some(&vertex) = next[&current].iter().find(|&&vertex| vertex != previous) {
        if vertex == lowest || path.len() > next.len() {
            break;
        }
        path.push(vertex);
        (previous, current) = (current, vertex);
    }
    path
}

/// Vertex nearest to a place measured from over the ears.
fn tie_anchor(model: &Model, skin: &[[u32; 3]], template: &[Vec3], place: Vec3) -> usize {
    let [aside, up, back] = place;
    let target = [
        aside,
        model.anchors.ear_top + up,
        model.anchors.ear_center_z + back,
    ];
    let gap = |vertex: usize| length(sub(template[vertex], target));
    skin.as_flattened()
        .iter()
        .map(|&vertex| vertex as usize)
        .filter(|&v| (template[v][0] - aside).abs() <= 0.006 && model.field("scalpHeight", v) > 0.0)
        .min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
        .expect("the scalp covers the back of the head")
}

/// Ends of the scar of a player, if it is not in the usual place.
fn scar(profile: &Profile, landmarks: &[Vec3]) -> Option<[Vec3; 2]> {
    let place = profile.extra(Extra::ScarPlace);
    if place == 0 {
        return None;
    }
    let mut random = Randomizer::new(hash_seed(&format!("{}:scar", profile.seed())));
    let left = random.chance(0.5);
    // The landmarks of one half have their partners in the other.
    let at = |right: usize, partner: usize| landmarks[if left { partner } else { right }];
    let out = if left { 1.0 } else { -1.0 };
    let (middle, way): (Vec3, [f64; 2]) = match place {
        // Across the outer half of the eyebrow.
        1 => (lerp3(at(18, 25), at(19, 24), 0.35), [0.35, -1.0]),
        2 => (add(at(36, 45), [out * 0.004, -0.027, 0.0]), [1.0, 0.55]),
        3 => (add(at(20, 23), [out * 0.004, 0.030, 0.0]), [0.45, -1.0]),
        // From the edge of the upper lip to the nose.
        4 => (add(at(50, 52), [out * 0.003, 0.0045, 0.0]), [0.35, 1.0]),
        _ => (
            add(
                lerp3(landmarks[57], landmarks[8], 0.55),
                [out * 0.008, 0.0, 0.0],
            ),
            [1.0, -0.4],
        ),
    };
    let long = [0.017, 0.024, 0.026, 0.012, 0.015][usize::from(place) - 1];
    let long = long * (0.8 + 0.4 * random.next_f64());
    let half = scale(
        [way[0] * out, way[1], 0.0],
        long / 2.0 / way[0].hypot(way[1]),
    );
    Some([sub(middle, half), add(middle, half)])
}

/// Crease depth (0..1) and smoothed curvature (1/mm) per model vertex.
fn surface_terms(
    points: &[Vec3],
    normals: &[[f32; 3]],
    triangles: &[[u32; 3]],
    varied: bool,
) -> Vec<[f32; 2]> {
    let mut lengths = vec![0.0; points.len()];
    let mut cavity = vec![0.0; points.len()];
    let mut curvature = vec![0.0; points.len()];
    let mut weights = vec![0.0f64; points.len()];
    for (a, b) in edges(triangles) {
        let edge = sub(points[b], points[a]);
        let squared = dot(edge, edge);
        if squared < 1e-18 {
            continue;
        }
        let size = squared.sqrt();
        for (vertex, edge) in [(a, edge), (b, scale(edge, -1.0))] {
            let along = dot(edge, wide(normals[vertex]));
            cavity[vertex] += along / size;
            curvature[vertex] -= 2.0 * along / squared;
            lengths[vertex] += size;
            weights[vertex] += 1.0;
        }
    }
    for (value, weight) in curvature.iter_mut().zip(&weights) {
        *value /= weight.max(1.0);
    }
    let mut smooth = curvature.clone();
    let mut around = vec![1.0; points.len()];
    for (a, b) in edges(triangles).filter(|(a, b)| a != b) {
        for (to, from) in [(a, b), (b, a)] {
            smooth[to] += curvature[from];
            around[to] += 1.0;
        }
    }
    (0..points.len())
        .map(|vertex| {
            let mut crease = (cavity[vertex] / weights[vertex].max(1.0) - 0.015) * 3.0;
            if varied {
                // The occlusion sees what is wider than a crease already, and
                // large triangles would show.
                let size = lengths[vertex] / weights[vertex].max(1.0);
                crease *= 1.0 - smoothstep(0.0022, 0.0048, size);
            }
            let bend = (smooth[vertex] / around[vertex]).abs() / 1000.0;
            [crease.clamp(0.0, 1.0) as f32, bend.min(1.0) as f32]
        })
        .collect()
}
