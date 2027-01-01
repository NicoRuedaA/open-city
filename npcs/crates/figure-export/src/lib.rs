//! Generated players as models that game engines and 3D programs open: one GLB
//! file with the skin, the clothes and the hair on a skeleton, the pictures
//! that they need, a face that moves and some animations.
//!
//! ```no_run
//! use body_core::BodyGenerator;
//! use face_core::{FaceGenerator, Presentation, Profile};
//! use face_render::{Renderer, headless};
//! use figure_export::{Exporter, Options};
//!
//! let faces = FaceGenerator::new();
//! let bodies = BodyGenerator::new(&faces);
//! let (device, queue) = headless().unwrap();
//! let renderer = Renderer::new(&device, &queue, faces.topology());
//! let exporter = Exporter::new(&faces, &bodies, &renderer);
//! let person = Profile::citizen(7, 30, Presentation::Feminine);
//! let model = exporter.model(&person, &Options::default(), &[]).unwrap();
//! std::fs::write("person.glb", model).unwrap();
//! ```

mod brows;
mod glb;
mod hair;
mod locks;
mod paint;
mod pieces;
mod shape;
mod skeleton;
mod things;

use body_core::{
    BodyGenerator, Clip, Clothes, FRAMES_PER_SECOND, Figure, Garment, GarmentKind, Look, Mimic,
    Motion, Pose, Rig,
};
use face_core::{Detail, Expression, Face, FaceGenerator, FaceMove, Gaze, Movement, Profile};
use face_render::{Atlas, AtlasPart, Component, Renderer};
use glam::{DVec3, Quat, Vec3};
use meshopt::SimplifyVertex;
use serde_json::{Value, json};

use glb::Writer;
use hair::{Cards, Hair, Tones};
use locks::Locks;
use pieces::{Cover, Pieces, is_shoe, material, spot, worn};
use shape::{Part, Shape, Vertex, Weights, strongest};
use skeleton::{CHEST, HEAD, Skeleton, Track};
use things::{Channel, Things};

/// How many triangles a model has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Quality {
    /// Some 60 000, for close shots.
    #[default]
    High,
    /// Some 20 000, for games with many people.
    Game,
    /// Some 8 000, for those who are far away.
    Far,
}

impl Quality {
    pub const ALL: [Self; 3] = [Self::High, Self::Game, Self::Far];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Game => "game",
            Self::Far => "far",
        }
    }

    fn budget(self) -> Budget {
        match self {
            Self::High => Budget {
                face: 14_000,
                eyes: 1_400,
                teeth: 3_000,
                tongue: 400,
                body: 26_000,
                hair: 2_200,
                locks: Locks {
                    triangles: 21_000,
                    rings: (14, 26.0),
                    sides: 8,
                    wide: 1.15,
                },
                pieces: 12,
                beard: 2_600,
                lashes: 420,
                short: (4.0, 0.22),
            },
            Self::Game => Budget {
                face: 5_000,
                eyes: 360,
                teeth: 700,
                tongue: 120,
                body: 8_500,
                hair: 700,
                locks: Locks {
                    triangles: 6_200,
                    rings: (10, 16.0),
                    sides: 6,
                    wide: 1.56,
                },
                pieces: 6,
                beard: 700,
                lashes: 210,
                short: (4.0, 0.22),
            },
            Self::Far => Budget {
                face: 2_000,
                eyes: 120,
                teeth: 200,
                tongue: 40,
                body: 3_400,
                hair: 200,
                locks: Locks {
                    triangles: 2_200,
                    rings: (7, 8.0),
                    sides: 6,
                    wide: 2.1,
                },
                pieces: 3,
                beard: 120,
                // The skin is dark enough where they grow.
                lashes: 0,
                short: (2.0, 0.5),
            },
        }
    }
}

/// Part of the strips that there still are where there are locks.
const FILLING: f32 = 0.4;

/// Triangles of every kind of piece, and strips of hair.
struct Budget {
    face: usize,
    eyes: usize,
    teeth: usize,
    tongue: usize,
    body: usize,
    hair: usize,
    locks: Locks,
    pieces: usize,
    beard: usize,
    lashes: usize,
    /// See [`Cards::short`].
    short: (f32, f32),
}

/// What the hair of the head is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HairShape {
    /// Flat strips with hairs painted on them.
    #[default]
    Strips,
    /// Closed locks with a thickness, and fewer strips between them. Braids,
    /// curls and what is shorter than 3.5 cm only have strips.
    Locks,
}

impl HairShape {
    pub const ALL: [Self; 2] = [Self::Strips, Self::Locks];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Strips => "strips",
            Self::Locks => "locks",
        }
    }
}

/// What a model has.
#[derive(Clone, Debug)]
pub struct Options {
    pub quality: Quality,
    pub hair: HairShape,
    /// Side of the pictures (pixels), a power of two from 256 to 4096.
    pub texture: u32,
    pub clothes: Option<Clothes>,
    pub motions: Vec<Motion>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            quality: Quality::High,
            hair: HairShape::Strips,
            texture: 2048,
            clothes: None,
            motions: Motion::USUAL.to_vec(),
        }
    }
}

/// Years from which somebody may have the moves that are [for
/// adults](Motion::for_adults).
pub const ADULT: u8 = 18;

/// Writes models. The generators and the renderer are shared.
pub struct Exporter<'a> {
    faces: &'a FaceGenerator,
    bodies: &'a BodyGenerator,
    renderer: &'a Renderer,
}

/// The three pictures of a material.
struct Pictures {
    color: Vec<u8>,
    normal: Vec<u8>,
    /// Shade, roughness and metal.
    surface: Vec<u8>,
}

/// Vertices with one material, ready to write.
struct Drawn<'a> {
    name: &'static str,
    material: usize,
    shape: &'a Shape,
    colors: Option<&'a [[f32; 4]]>,
    /// Whether it moves with the face.
    moves: bool,
}

impl<'a> Exporter<'a> {
    /// The renderer has to be for the topology of these faces.
    pub fn new(
        faces: &'a FaceGenerator,
        bodies: &'a BodyGenerator,
        renderer: &'a Renderer,
    ) -> Self {
        Self {
            faces,
            bodies,
            renderer,
        }
    }

    /// The GLB file of somebody. Garments are worn as in
    /// [`BodyGenerator::wearing`].
    pub fn model(
        &self,
        profile: &Profile,
        options: &Options,
        garments: &[&Garment],
    ) -> Result<Vec<u8>, String> {
        if !profile.has_extras() || profile.variation().is_none() {
            return Err(format!(
                "only faces with a code of version 7 become models: {profile}"
            ));
        }
        if !options.texture.is_power_of_two() || !(256..=4096).contains(&options.texture) {
            return Err("pictures have sides of 256, 512, 1024, 2048 or 4096".into());
        }
        if let Some(motion) = options.motions.iter().find(|own| own.for_adults())
            && profile.age() < ADULT
        {
            return Err(format!("only adults do {}: {profile}", motion.key()));
        }
        let look = Look {
            expression: Expression::Neutral,
            gaze: Gaze::Ahead,
            clothes: options.clothes.unwrap_or(Clothes::usual(profile)),
            pose: Pose::Standing,
            moment: None,
            turn: 0,
            bust: false,
            detail: Detail::Full,
        };
        let (figure, rig) = (self.bodies).rigged_wearing(self.faces, profile, look, garments);
        let topology = self.faces.topology();
        let budget = options.quality.budget();
        // Meters, over the ground, with the hips in the middle.
        let base = DVec3::new(rig.joints[0][0], figure.ground, rig.joints[0][2]);
        let place = |point: DVec3| (point - base) * figure.scale;
        let mut skeleton = Skeleton::new(&rig, &place);
        for (eye, own) in [6, 7].into_iter().zip(&figure.face.eyes.rigs) {
            skeleton.bones[eye].place = place(DVec3::from(own.ball.center));
        }
        let binder = Binder::new(&figure, &rig, &skeleton, &place);

        let Pieces {
            mut face,
            mut mouth,
            mut body,
            cover,
        } = pieces::cut(topology, &figure, &place);
        self.reduce_face(&mut face, budget.face);
        for part in &mut mouth {
            let target = match part.component {
                Component::Eye => budget.eyes,
                Component::Teeth => budget.teeth,
                _ => budget.tongue,
            };
            part.shape = part.shape.simplified(target, |_| SimplifyVertex::None);
        }
        let all: usize = body.iter().map(|part| part.shape.triangles()).sum();
        for part in &mut body {
            // Small pieces keep more of themselves.
            let share = (part.shape.triangles() as f64 / all as f64).powf(0.75);
            let target = (budget.body as f64 * share) as usize;
            part.shape = part.shape.simplified(target, |_| SimplifyVertex::None);
        }
        let of_mouth = mouth.len();
        let mut parts = mouth;
        parts.extend(body);
        shape::unfold(&mut parts, options.texture);

        face.find_tangents();
        for vertex in &mut face.vertices {
            let point = topology.sources[vertex.source as usize] as usize;
            vertex.weights = strongest(skeleton.skin(&rig, point, vertex.position.as_dvec3()));
        }
        std::thread::scope(|scope| {
            for part in &mut parts {
                part.shape.find_tangents();
                let (binder, cover) = (&binder, &cover);
                scope.spawn(move || binder.bind(part, cover));
            }
        });

        let pictures = self.pictures(&figure, &face, &parts, &place, options.texture as usize)?;
        let (mut on_face, mut on_body) = (Shape::default(), Shape::default());
        for (k, part) in parts.iter().enumerate() {
            let shape = if k < of_mouth {
                &mut on_face
            } else {
                &mut on_body
            };
            shape.append(&part.shape);
        }
        let [scalp, facial, locks] = self.hair(&figure, &skeleton, (&budget, options.hair), &place);
        let has_locks = !locks.shape.indices.is_empty();
        let drawn = [
            Drawn {
                name: "Face",
                material: 0,
                shape: &face,
                colors: None,
                moves: true,
            },
            Drawn {
                name: "EyesAndMouth",
                material: 1,
                shape: &on_face,
                colors: None,
                moves: true,
            },
            Drawn {
                name: "Body",
                material: 1,
                shape: &on_body,
                colors: None,
                moves: false,
            },
            Drawn {
                name: "Hair",
                material: 2,
                shape: &scalp.shape,
                colors: Some(&scalp.colors),
                moves: false,
            },
            Drawn {
                name: "FacialHair",
                material: 2,
                shape: &facial.shape,
                colors: Some(&facial.colors),
                moves: true,
            },
            Drawn {
                name: "HairLocks",
                material: 3,
                shape: &locks.shape,
                colors: Some(&locks.colors),
                moves: false,
            },
        ];
        let tracks = options.motions.iter().map(|&motion| {
            let clip = motion.clip(&figure, &rig, profile);
            (skeleton.track(&rig, &clip, &place), clip)
        });
        let tracks: Vec<_> = tracks.collect();
        let movements = self.faces.moves(profile, &rig.share);
        let document = Document {
            profile,
            face: &figure.face,
            base,
            scale: figure.scale as f32,
            skeleton: &skeleton,
            movements: &movements,
            pictures: &pictures,
            fine: options.quality == Quality::High,
            has_locks,
        };
        Ok(document.write(&drawn, &tracks))
    }

    /// Fewer triangles, but not around eyes, nose and mouth.
    fn reduce_face(&self, face: &mut Shape, target: usize) {
        let topology = self.faces.topology();
        let border = face.border();
        *face = face.simplified(target, |vertex| {
            let [x, y, z] = topology.template[vertex.source as usize];
            let shown = z > 0.03 && (0.19..0.33).contains(&y) && x.abs() < 0.05;
            // The line between the lips opens later.
            let lips = z > 0.075 && (0.216..0.247).contains(&y) && x.abs() < 0.033;
            if border.contains(&vertex.source) || lips {
                SimplifyVertex::Lock
            } else if shown {
                SimplifyVertex::Priority
            } else {
                SimplifyVertex::None
            }
        });
    }

    fn pictures(
        &self,
        figure: &Figure,
        face: &Shape,
        parts: &[Part],
        place: &dyn Fn(DVec3) -> DVec3,
        size: usize,
    ) -> Result<[Pictures; 2], String> {
        let topology = self.faces.topology();
        let sheets: Vec<_> = figure.worn.iter().map(|worn| &*worn.sheet).collect();
        let model = (self.renderer).load_wearing(&figure.face, &figure.body, figure.scale, &sheets);
        // Drawn at twice the size: four samples for each pixel.
        let bake = |parts: &[(Component, &Shape)]| {
            let lists: Vec<_> = parts.iter().map(|(_, shape)| lists(shape)).collect();
            let parts: Vec<_> = (parts.iter().zip(&lists))
                .map(
                    |(&(component, shape), (vertices, places, tangents))| AtlasPart {
                        component,
                        vertices,
                        places,
                        tangents,
                        indices: &shape.indices,
                    },
                )
                .collect();
            let size = size as u32 * 2;
            (self.renderer).bake(topology, &model, &figure.face, &figure.body, size, &parts)
        };
        let mut skin = bake(&[(Component::Skin, face)]);
        let brows = hair::strands(&figure.face.brows, place);
        let tones = Tones::new(&figure.face.appearance.brow, None);
        brows::paint(&mut skin, size * 2, face, &brows, &tones);
        let skin = pack(skin, size)?;
        let rest: Vec<_> = (parts.iter())
            .map(|part| (part.component, &part.shape))
            .collect();
        Ok([skin, pack(bake(&rest), size)?])
    }

    /// Strips for the head, and for beard and lashes, and locks for the head.
    fn hair(
        &self,
        figure: &Figure,
        skeleton: &Skeleton,
        (budget, kind): (&Budget, HairShape),
        place: &dyn Fn(DVec3) -> DVec3,
    ) -> [Hair; 3] {
        let face = &figure.face;
        let own = &face.appearance;
        let head = skeleton.bones[HEAD].place.as_vec3();
        let center = place(DVec3::from(face_core::HEAD_CENTER)).as_vec3();
        let [mut scalp, mut facial, mut of_locks] = [(); 3].map(|()| Hair::default());
        let tones = Tones::new(&own.hair, own.dye);
        let strands = hair::strands(&face.hair, place);
        let mut strips = budget.hair;
        if kind == HairShape::Locks {
            let long: Vec<_> = strands.iter().filter(|own| locks::has_way(own)).collect();
            // Some long hairs in a haircut of curls are no reason for locks.
            if long.len() * 2 > strands.len() {
                let hat = face.hat.iter().flat_map(|hat| &hat.mesh.positions);
                let hat: Vec<_> = hat
                    .map(|own| place(Vec3::from(*own).as_dvec3()).as_vec3())
                    .collect();
                let head = locks::Head {
                    center,
                    hat: &hat,
                    weights: &|point| skeleton.hair(point),
                };
                locks::add(&mut of_locks, &long, &tones, &head, budget.locks);
                // Thin hairs fill what is left between the locks.
                strips = (budget.hair as f32 * FILLING) as usize;
            }
        }
        scalp.add(
            &strands,
            &tones,
            center,
            Cards {
                count: strips,
                pieces: budget.pieces,
                width: 0.0105 * (2_200.0 / budget.hair as f32).sqrt(),
                short: budget.short,
                single: false,
            },
            &|point| skeleton.hair(point),
        );
        let on_head = |_: Vec3| -> Weights { ([HEAD as u8, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]) };
        // Beards grow away from the middle of the jaw.
        let jaw = Vec3::new(center.x, head.y + 0.02, center.z + 0.01);
        facial.add(
            &hair::strands(&face.beard, place),
            &Tones::new(&own.beard, None),
            jaw,
            Cards {
                count: budget.beard,
                pieces: 3,
                width: 0.0028 * (2_600.0 / budget.beard as f32).sqrt(),
                short: budget.short,
                single: false,
            },
            &on_head,
        );
        let few = budget.beard as f32 / 2_600.0;
        facial.add(
            &hair::lashes(&face.eyes.lashes, place),
            &Tones::plain(face.eyes.lash_root),
            center,
            Cards {
                count: budget.lashes,
                pieces: 4,
                width: 0.000_17 / few.sqrt(),
                short: budget.short,
                single: true,
            },
            &on_head,
        );
        [scalp, facial, of_locks]
    }
}

type Lists = (Vec<u32>, Vec<[f32; 2]>, Vec<[f32; 4]>);

fn lists(shape: &Shape) -> Lists {
    let of = |vertex: &Vertex| (vertex.source, (vertex.uv, vertex.tangent));
    let (sources, (places, tangents)) = shape.vertices.iter().map(of).unzip();
    (sources, places, tangents)
}

/// Pictures of half the side from what the renderer wrote down.
fn pack(atlas: Atlas, size: usize) -> Result<Pictures, String> {
    let from = size * 2;
    let cover: Vec<f32> = atlas.color.iter().map(|own| own[3].min(1.0)).collect();
    let error = |error: png::EncodingError| error.to_string();
    std::thread::scope(|scope| {
        let color = scope.spawn(|| {
            let color = atlas.color.iter().map(|&[r, g, b, _]| [r, g, b]);
            let mut color: Vec<[f32; 3]> = color.collect();
            paint::fill(from, &mut color, &cover);
            paint::png(
                size,
                &paint::color_bytes(&paint::reduce(from, &color, size)),
            )
        });
        let mut relief: Vec<[f32; 5]> = (atlas.relief.iter().zip(&atlas.color))
            .map(|(&[x, y, rough, shade], own)| {
                [x, y, shade, rough, (own[3] - 1.0).clamp(0.0, 1.0)]
            })
            .collect();
        paint::fill(from, &mut relief, &cover);
        let relief = paint::reduce(from, &relief, size);
        let normal: Vec<[f32; 2]> = relief.iter().map(|&[x, y, ..]| [x, y]).collect();
        let normal = scope.spawn(move || paint::png(size, &paint::relief_bytes(&normal)));
        // Shade and roughness change slowly: half the side is enough.
        let half = paint::reduce(size, &relief, size / 2);
        let surface: Vec<[f32; 3]> = half.iter().map(|&[_, _, s, r, m]| [s, r, m]).collect();
        let surface = paint::png(size / 2, &paint::plain_bytes(&surface)).map_err(error)?;
        Ok(Pictures {
            color: color.join().expect("the colors").map_err(error)?,
            normal: normal.join().expect("the relief").map_err(error)?,
            surface,
        })
    })
}

/// Ties the vertices of a figure to its bones.
struct Binder<'a> {
    figure: &'a Figure,
    rig: &'a Rig,
    skeleton: &'a Skeleton,
    /// Points of the skin (m) that follow the body.
    skin: Vec<(usize, Vec3)>,
}

impl<'a> Binder<'a> {
    fn new(
        figure: &'a Figure,
        rig: &'a Rig,
        skeleton: &'a Skeleton,
        place: &dyn Fn(DVec3) -> DVec3,
    ) -> Self {
        let own = rig.points.iter().enumerate();
        let skin = own
            .filter(|(point, _)| !rig.follows[*point].is_empty())
            .map(|(number, &point)| (number, place(DVec3::from(point)).as_vec3()))
            .collect();
        Self {
            figure,
            rig,
            skeleton,
            skin,
        }
    }

    /// Clothes follow the skin under them. The way along the arm keeps sleeves
    /// from following the side of the trunk.
    fn cloth(&self, position: Vec3, along: Option<f32>) -> Weights {
        let mut best = [(f32::MAX, 0usize, Vec3::ZERO); 5];
        for &(point, skin) in &self.skin {
            let mut gap = skin.distance_squared(position);
            if gap >= best[4].0 {
                continue;
            }
            if let Some(along) = along {
                let own = self.rig.places[point][0].max(0.0) - along.max(0.0);
                gap += own * own * 2.0;
            }
            if gap < best[4].0 {
                best[4] = (gap, point, skin);
                best.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
        }
        let list = best.iter().flat_map(|&(gap, point, skin)| {
            let share = 1.0 / (gap + 1e-5);
            let own = self.skeleton.skin(self.rig, point, skin.as_dvec3());
            own.into_iter().map(move |(bone, own)| (bone, own * share))
        });
        strongest(list.collect())
    }

    fn bind(&self, part: &mut Part, cover: &Cover) {
        let one = |bone: usize| -> Weights { ([bone as u8, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]) };
        match part.component {
            Component::Body => {}
            Component::Eye => {
                for vertex in &mut part.shape.vertices {
                    vertex.weights = one(if vertex.position.x < 0.0 { 6 } else { 7 });
                }
                return;
            }
            _ => {
                for vertex in &mut part.shape.vertices {
                    vertex.weights = one(HEAD);
                }
                return;
            }
        }
        let figure = self.figure;
        for vertex in &mut part.shape.vertices {
            let own = material(figure, vertex.source);
            let made = worn(figure, vertex.source).map(|worn| worn.kind);
            let shoe = is_shoe(own) || made == Some(GarmentKind::Shoes);
            let [along, height] = spot(figure, vertex.source);
            let weights = self.cloth(vertex.position, (!shoe).then_some(along));
            vertex.position -= vertex.normal * cover.depth(own, [along, height]);
            // What does not bend goes with its bone as one piece.
            let rigid = |bone: usize| {
                let stiff = figure.body.colors[vertex.source as usize][2];
                let soft = (weights.0.into_iter().zip(weights.1))
                    .map(|(bone, share)| (usize::from(bone), share * (1.0 - stiff)));
                strongest(soft.chain([(bone, stiff)]).collect())
            };
            let trunk = along < 0.0;
            vertex.weights = match (own, made) {
                (_, Some(GarmentKind::Hand)) => one(35),
                (_, Some(GarmentKind::Back)) => rigid(CHEST),
                (_, Some(GarmentKind::Waist | GarmentKind::Belt)) => rigid(0),
                (_, Some(GarmentKind::Head)) => one(HEAD),
                (_, Some(GarmentKind::Top | GarmentKind::Dress | GarmentKind::Jacket))
                | (1 | 5 | 12..=17 | 19 | 20, _)
                    if trunk =>
                {
                    self.skeleton.hang(vertex.position, weights, 0.6)
                }
                _ => weights,
            };
        }
        // Not the skin: fingers would go soft. And only from the waist up, where
        // sleeves and sides meet.
        let first = part
            .shape
            .vertices
            .first()
            .map_or(0, |vertex| vertex.source);
        let whole = worn(figure, first).is_some_and(|own| {
            matches!(
                own.kind,
                GarmentKind::Hand | GarmentKind::Back | GarmentKind::Head
            )
        });
        if material(figure, first) != 0 && !whole {
            let hips = self.skeleton.bones[0].place.y as f32;
            part.shape.blend_weights(7, hips + 0.12);
        }
    }
}

/// How strong every movement of the face is at a moment.
/// `up` says how far (degrees) the eyes look up from the head.
fn strengths(mimic: &Mimic, up: f64) -> [f32; FaceMove::ALL.len()] {
    /// How far eyes look up and down when their lids go all the way.
    const FAR: [f64; 2] = [12.0, 15.0];
    FaceMove::ALL.map(|kind| {
        let value = match kind {
            // A smile already narrows the eyes.
            FaceMove::BlinkRight | FaceMove::BlinkLeft => mimic.blink * (1.0 - 0.15 * mimic.smile),
            FaceMove::JawOpen => mimic.jaw,
            FaceMove::Pucker => mimic.pucker,
            FaceMove::BrowsUp => mimic.brows,
            FaceMove::Smile => mimic.smile,
            FaceMove::BrowsDown => mimic.brows_down,
            FaceMove::Squint => mimic.squint * (1.0 - mimic.blink),
            FaceMove::WideEyes => mimic.wide * (1.0 - mimic.blink),
            FaceMove::UpperLipUp => mimic.upper_lip,
            FaceMove::LowerLipDown => mimic.lower_lip,
            // Closed lids have no way left to go.
            FaceMove::LookUp => (up / FAR[0]).clamp(0.0, 1.0) * (1.0 - mimic.blink),
            FaceMove::LookDown => (-up / FAR[1]).clamp(0.0, 1.0) * (1.0 - mimic.blink),
            _ => 0.0,
        };
        value as f32
    })
}

/// Whether a move takes the figure somewhere.
fn travels(clip: &Clip) -> bool {
    clip.frames.iter().any(|frame| frame.gone != [0.0; 2])
}

/// Only the first moment and the last one of what stays as it is.
fn shorter<const N: usize>(all: usize, ends: usize, own: Vec<[f32; N]>) -> (usize, Vec<[f32; N]>) {
    let first = own[0];
    let still = own.iter().all(|other| {
        let gaps = other.iter().zip(first);
        gaps.fold(0.0f32, |most, (a, b)| most.max((a - b).abs())) < 1e-6
    });
    if still {
        (ends, vec![first; 2])
    } else {
        (all, own)
    }
}

/// Nodes that a move changes, besides the bones.
struct Moved<'a> {
    face: &'a [usize],
    /// The one over the bones, if there are moves that go somewhere.
    figure: Option<usize>,
    things: &'a Things,
}

/// What goes into the file.
struct Document<'a> {
    profile: &'a Profile,
    face: &'a Face,
    /// Point of the generated figure that is the origin of the model.
    base: DVec3,
    scale: f32,
    skeleton: &'a Skeleton,
    movements: &'a [Movement],
    pictures: &'a [Pictures; 2],
    /// Whether what they hold has round edges.
    fine: bool,
    has_locks: bool,
}

impl Document<'_> {
    fn write(&self, drawn: &[Drawn], tracks: &[(Track, Clip)]) -> Vec<u8> {
        let mut writer = Writer::default();
        let bones = &self.skeleton.bones;
        let mut nodes: Vec<Value> = bones
            .iter()
            .enumerate()
            .map(|(number, bone)| {
                let above = bone
                    .parent
                    .map_or(DVec3::ZERO, |parent| bones[parent].place);
                let place = (bone.place - above).as_vec3().to_array();
                let mut node = json!({"name": bone.name, "translation": place});
                let children: Vec<usize> = (0..bones.len())
                    .filter(|&other| bones[other].parent == Some(number))
                    .collect();
                if !children.is_empty() {
                    node["children"] = json!(children);
                }
                node
            })
            .collect();
        let binds: Vec<[f32; 16]> = (bones.iter())
            .map(|bone| glam::Mat4::from_translation(-bone.place.as_vec3()).to_cols_array())
            .collect();
        let binds = writer.values(&binds);
        // Only the skeleton moves meshes with bones: they are at the root.
        let figure = nodes.len();
        nodes.push(json!({"name": "Figure", "children": [0]}));
        let mut roots = vec![figure];
        let mut meshes = Vec::new();
        let mut of_face = Vec::new();
        for own in drawn.iter().filter(|own| !own.shape.indices.is_empty()) {
            let mesh = self.mesh(&mut writer, own);
            let node = nodes.len();
            nodes.push(json!({"name": own.name, "mesh": meshes.len(), "skin": 0}));
            meshes.push(mesh);
            roots.push(node);
            if own.moves {
                of_face.push(node);
            }
        }
        let names: Vec<_> = bones.iter().map(|bone| bone.name.clone()).collect();
        let (mut materials, textures, images) = self.materials(&mut writer);
        // To the edge, and over it for the locks.
        let wraps = [33071, 10497];
        let samplers = wraps[..1 + usize::from(self.has_locks)].iter();
        let samplers = samplers.map(
            |wrap| json!({"magFilter": 9729, "minFilter": 9987, "wrapS": wrap, "wrapT": wrap}),
        );
        let samplers: Vec<_> = samplers.collect();
        let things = Things::new(
            &mut writer,
            tracks.iter().map(|(_, clip)| clip),
            &names,
            self.fine,
            materials.len(),
            &mut nodes,
            &mut meshes,
        );
        materials.extend(things.materials());
        // All moves say where the figure is as soon as one of them takes it
        // somewhere: it comes back when another one begins.
        let travels = tracks.iter().any(|(_, clip)| travels(clip));
        let moved = Moved {
            face: &of_face,
            figure: travels.then_some(figure),
            things: &things,
        };
        let animations: Vec<Value> = (tracks.iter())
            .map(|(track, clip)| self.animation(&mut writer, clip, track, &moved))
            .collect();
        let mut document = json!({
            "asset": {
                "version": "2.0",
                "generator": "face-generator-rust",
                "extras": {"code": self.profile.to_string()},
            },
            "extensionsUsed": ["KHR_materials_specular"],
            "scene": 0,
            "scenes": [{"nodes": roots}],
            "nodes": nodes,
            "meshes": meshes,
            "skins": [{
                "name": "Skeleton",
                "skeleton": 0,
                "joints": (0..bones.len()).collect::<Vec<_>>(),
                "inverseBindMatrices": binds,
            }],
            "materials": materials,
            "textures": textures,
            "images": images,
            "samplers": samplers,
        });
        if !animations.is_empty() {
            document["animations"] = json!(animations);
        }
        writer.finish(document)
    }

    fn mesh(&self, writer: &mut Writer, own: &Drawn) -> Value {
        let vertices = &own.shape.vertices;
        let positions: Vec<_> = vertices.iter().map(|v| v.position.to_array()).collect();
        let normals: Vec<_> = vertices.iter().map(|v| v.normal.to_array()).collect();
        let uvs: Vec<_> = vertices.iter().map(|v| v.uv).collect();
        let joints: Vec<_> = vertices.iter().map(|v| v.weights.0).collect();
        let weights: Vec<_> = vertices.iter().map(|v| v.weights.1).collect();
        let mut attributes = json!({
            "POSITION": writer.vertices(&positions),
            "NORMAL": writer.vertices(&normals),
            "TEXCOORD_0": writer.vertices(&uvs),
            "JOINTS_0": writer.joints(&joints),
            "WEIGHTS_0": writer.vertices(&weights),
        });
        match own.colors {
            Some(colors) => attributes["COLOR_0"] = json!(writer.vertices(colors)),
            None => {
                let tangents: Vec<_> = vertices.iter().map(|v| v.tangent).collect();
                attributes["TANGENT"] = json!(writer.vertices(&tangents));
            }
        }
        let mut primitive = json!({
            "attributes": attributes,
            "indices": writer.indices(&own.shape.indices),
            "material": own.material,
        });
        let mut mesh = json!({"name": own.name});
        let colors = own.colors;
        if own.moves {
            let targets = self.movements.iter().map(|movement| {
                let moved: Vec<_> = (vertices.iter())
                    .map(|v| {
                        let own = Vec3::from(movement.positions[v.source as usize]) * self.scale;
                        let turned = match colors {
                            Some(_) => self.turned(movement, v),
                            None => Vec3::ZERO,
                        };
                        (own + turned).to_array()
                    })
                    .collect();
                let mut target = json!({"POSITION": writer.moved(&moved, 2e-6)});
                // The light on hairs changes little.
                if own.colors.is_none() {
                    let turned: Vec<_> = (vertices.iter())
                        .map(|v| movement.normals[v.source as usize])
                        .collect();
                    target["NORMAL"] = json!(writer.moved(&turned, 2e-3));
                }
                target
            });
            primitive["targets"] = json!(targets.collect::<Vec<_>>());
            mesh["weights"] = json!(vec![0.0; self.movements.len()]);
            let names = self.movements.iter().map(|own| own.kind.key());
            mesh["extras"] = json!({"targetNames": names.collect::<Vec<_>>()});
        }
        mesh["primitives"] = json!([primitive]);
        mesh
    }

    /// How far a hair goes because the skin at its root turns, as lashes do
    /// with their lid.
    fn turned(&self, movement: &Movement, vertex: &Vertex) -> Vec3 {
        let root = vertex.source as usize;
        let normal = Vec3::from(self.face.normals[root]).normalize_or(Vec3::Z);
        let now = (normal + Vec3::from(movement.normals[root])).normalize_or(normal);
        let place = DVec3::from(self.face.positions[root].map(f64::from));
        let along = vertex.position - ((place - self.base) * f64::from(self.scale)).as_vec3();
        Quat::from_rotation_arc(normal, now) * along - along
    }

    fn animation(&self, writer: &mut Writer, clip: &Clip, track: &Track, moved: &Moved) -> Value {
        let count = track.hips.len();
        let times: Vec<[f32; 1]> = (0..count)
            .map(|k| [(k as f64 / FRAMES_PER_SECOND) as f32])
            .collect();
        let all = writer.values(&times);
        // Bones that stay as they are only need their first moment and the
        // last one.
        let ends = writer.values(&[times[0], times[count - 1]]);
        let (mut samplers, mut channels) = (Vec::new(), Vec::new());
        let mut add_as = |input: usize, output: usize, node: usize, path: &str, way: &str| {
            channels.push(json!({
                "sampler": samplers.len(),
                "target": {"node": node, "path": path},
            }));
            samplers.push(json!({"input": input, "output": output, "interpolation": way}));
        };
        let mut things = Vec::new();
        (moved.things).animate(clip, f64::from(self.scale), &mut |node, channel| {
            things.push((node, channel));
        });
        for (node, channel) in things {
            match channel {
                Channel::Shown(shown) => {
                    let times: Vec<_> = shown.iter().map(|&(at, _)| [at]).collect();
                    let sizes: Vec<_> = (shown.iter())
                        .map(|&(_, is)| [if is { 1.0 } else { 0.0 }; 3])
                        .collect();
                    // Those that never change share the times of the ends.
                    let (input, output) = match sizes[..] {
                        [one] => (ends, writer.values(&[one; 2])),
                        _ => (writer.values(&times), writer.values(&sizes)),
                    };
                    add_as(input, output, node, "scale", "STEP");
                }
                Channel::Places(places) => {
                    let (input, places) = shorter(all, ends, places);
                    add_as(input, writer.values(&places), node, "translation", "LINEAR");
                }
                Channel::Turns(turns) => {
                    let (input, turns) = shorter(all, ends, turns);
                    add_as(input, writer.values(&turns), node, "rotation", "LINEAR");
                }
            }
        }
        if let Some(figure) = moved.figure {
            let gone = clip.frames.iter();
            let gone = gone.map(|frame| {
                let [left, ahead] = frame.gone.map(|own| own as f32 * self.scale);
                [left, 0.0, ahead]
            });
            let (input, gone) = shorter(all, ends, gone.collect());
            add_as(input, writer.values(&gone), figure, "translation", "LINEAR");
        }
        let mut add = |input: usize, output: usize, node: usize, path: &str| {
            add_as(input, output, node, path, "LINEAR");
        };
        for (bone, turns) in track.turns.iter().enumerate() {
            let values: Vec<[f32; 4]> = turns.iter().map(|q| q.as_quat().to_array()).collect();
            let still = turns
                .iter()
                .all(|turn| turn.dot(turns[0]).abs() > 1.0 - 1e-9);
            let (input, output) = match still {
                true => (ends, writer.values(&[values[0]; 2])),
                false => (all, writer.values(&values)),
            };
            add(input, output, bone, "rotation");
        }
        let hips: Vec<[f32; 3]> = track.hips.iter().map(|p| p.as_vec3().to_array()).collect();
        add(all, writer.values(&hips), 0, "translation");
        let face: Vec<[f32; 1]> = (track.mimics.iter().zip(&track.looks))
            .flat_map(|(mimic, &up)| strengths(mimic, up))
            .map(|value| [value])
            .collect();
        let face = writer.values(&face);
        for &node in moved.face {
            add(all, face, node, "weights");
        }
        // The program moves the figure ahead this fast (m/s).
        let mut extras = json!({"speed": clip.speed, "loops": clip.motion.repeats()});
        if let Some(seat) = clip.seat {
            extras["seat"] = json!(seat);
        }
        let meters = |own: [f64; 2]| own.map(|own| own * f64::from(self.scale));
        let last = clip.frames.len() - 1;
        if travels(clip) {
            extras["travels"] = json!(meters(clip.frames[last].gone));
        }
        if let (Some([before, after]), Some([leaves, enters])) = (clip.motion.ends(), clip.joins) {
            // How fast it goes at the beginning and at the end (m/s), and the
            // moments (s) of the moves before and after it.
            let speed = |k: usize| {
                let [from, to] = [k, k + 1].map(|k| meters(clip.frames[k].gone));
                (to[0] - from[0]).hypot(to[1] - from[1]) * FRAMES_PER_SECOND
            };
            extras["speeds"] = json!([speed(0), speed(last - 1)]);
            extras["from"] = json!({"motion": before.key(), "at": leaves});
            extras["to"] = json!({"motion": after.key(), "at": enters});
        }
        if !clip.hits.is_empty() {
            extras["hits"] = json!(clip.hits);
        }
        if let Some(partner) = &clip.partner {
            extras["partner"] = json!({
                "motion": partner.motion.key(),
                "place": partner.place,
                "turn": partner.turn,
                "later": partner.later,
            });
        }
        if let Some(obstacle) = &clip.obstacle {
            extras["obstacle"] = json!({
                "kind": obstacle.kind,
                "place": obstacle.place,
                "turn": obstacle.turn,
                "size": obstacle.size,
            });
        }
        json!({
            "name": clip.motion.key(),
            "samplers": samplers,
            "channels": channels,
            "extras": extras,
        })
    }

    fn materials(&self, writer: &mut Writer) -> (Vec<Value>, Value, Value) {
        let mut images = Vec::new();
        let mut picture = |writer: &mut Writer, name: &str, bytes: &[u8]| {
            let view = writer.picture(bytes);
            images.push(json!({"name": name, "bufferView": view, "mimeType": "image/png"}));
            images.len() - 1
        };
        let mut materials = Vec::new();
        for (name, own) in ["Skin", "Outfit"].into_iter().zip(self.pictures) {
            let color = picture(writer, &format!("{name}Color"), &own.color);
            let normal = picture(writer, &format!("{name}Normal"), &own.normal);
            let surface = picture(writer, &format!("{name}Surface"), &own.surface);
            materials.push(json!({
                "name": name,
                "doubleSided": name == "Outfit",
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": color},
                    "metallicRoughnessTexture": {"index": surface},
                },
                "normalTexture": {"index": normal},
                // The colors already have some of the shade.
                "occlusionTexture": {"index": surface, "strength": 0.5},
            }));
        }
        const SIDE: usize = 512;
        let strips = paint::png(SIDE, &hair::picture(SIDE)).expect("a picture in memory");
        let strips = picture(writer, "HairStrips", &strips);
        materials.push(json!({
            "name": "Hair",
            "doubleSided": true,
            "alphaMode": "MASK",
            "alphaCutoff": 0.35,
            "pbrMetallicRoughness": {
                "baseColorTexture": {"index": strips},
                "metallicFactor": 0.0,
                "roughnessFactor": 0.55,
            },
            // Without it, dark hair would look grey against the light.
            "extensions": {"KHR_materials_specular": {"specularFactor": 0.45}},
        }));
        if self.has_locks {
            const SIDE: usize = 256;
            let hairs = paint::png(SIDE, &locks::picture(SIDE)).expect("a picture in memory");
            let hairs = picture(writer, "HairLocks", &hairs);
            materials.push(json!({
                "name": "HairLocks",
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": hairs},
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.5,
                },
                "extensions": {"KHR_materials_specular": {"specularFactor": 0.45}},
            }));
        }
        let strips = 7;
        let textures =
            (0..images.len()).map(|k| json!({"source": k, "sampler": usize::from(k >= strips)}));
        (
            materials,
            json!(textures.collect::<Vec<_>>()),
            json!(images),
        )
    }
}
