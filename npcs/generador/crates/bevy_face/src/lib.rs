//! Player portraits for Bevy games, of the head or the whole body: give a face
//! code, get an image.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_face::{FacePlugin, Portrait, Portraits};
//!
//! fn show(mut portraits: ResMut<Portraits>, mut images: ResMut<Assets<Image>>) {
//!     let profile = "SF2~...".parse().unwrap();
//!     // Usable at once; the picture appears in it a moment later.
//!     let image: Handle<Image> = portraits.request(&mut images, Portrait::new(profile));
//! }
//!
//! App::new().add_plugins((DefaultPlugins, FacePlugin)).add_systems(Startup, show);
//! ```
//!
//! [`Profile::someone`] is one of the people of a Spanish town, from 6 to 85
//! years, for the characters of a game; [`Profile::is_minor`] tells who is a
//! child, and [`Profile::working_as`] puts somebody in a uniform. [`Team`] makes a squad with one kit, and [`Profile::with_extra`] sets haircuts,
//! tattoos, numbers and the other options of [`Extra`].
//!
//! Faces are generated on background threads and drawn with the graphics
//! device the game already uses, at most one per frame. Dropping the handle
//! cancels the work. The images are display-ready and opaque.

use std::sync::{Arc, OnceLock};

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use body_core::{BodyGenerator, Garment};
use face_core::{Detail, Face, FaceGenerator, Mesh, Sheet};
use face_render::{FaceModel, Framing, Readback, Renderer, View};

pub use body_core::{self, Clothes, Pose};
pub use face_core::{
    self, Expression, Extra, Feature, Gaze, Kit, Measure, Muscles, Physique, Presentation, Profile,
    Rgb, Strip, Team, Trait, Variation,
};
pub use face_render::{self, Camera, Lighting};

/// Faces generated at the same time.
const PARALLEL: usize = 4;

/// Adds the [`Portraits`] resource.
pub struct FacePlugin;

impl Plugin for FacePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Portraits>()
            .add_message::<PortraitReady>()
            .add_systems(PreUpdate, advance);
    }
}

/// How a player shows from head to toe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stance {
    pub clothes: Clothes,
    pub pose: Pose,
    /// Made elsewhere, over the street clothes.
    pub garments: Garments,
}

/// Which of the garments given to [`Portraits::stock`] somebody wears, by their
/// place in that list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Garments(u64);

impl Garments {
    /// Only the first 64 garments can be worn.
    #[must_use]
    pub fn with(self, index: usize) -> Self {
        Self(self.0 | 1u64.checked_shl(index as u32).unwrap_or(0))
    }

    #[must_use]
    pub fn without(self, index: usize) -> Self {
        Self(self.0 & !1u64.checked_shl(index as u32).unwrap_or(0))
    }

    pub fn has(self, index: usize) -> bool {
        self != self.without(index)
    }
}

/// How to take a portrait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Portrait {
    pub profile: Profile,
    pub expression: Expression,
    pub gaze: Gaze,
    pub camera: Camera,
    pub lighting: Lighting,
    /// The whole player instead of head and shoulders.
    pub stance: Option<Stance>,
    /// Head and shoulders in the clothes of the player, instead of a plain
    /// shirt that takes a third of the time. Pictures of up to 320 pixels and
    /// codes from before [`Variation`] always have the plain shirt.
    pub dressed: bool,
    /// How far (degrees) the shoulders are turned under the head when dressed.
    pub trunk: i8,
    /// Pixels.
    pub width: u32,
    pub height: u32,
}

impl Portrait {
    /// 512x512, with the usual expression and angle, looking into the camera.
    pub fn new(profile: Profile) -> Self {
        let camera = Camera::usual(&profile);
        Self {
            profile,
            expression: Expression::of(&profile),
            gaze: Self::usual_gaze(&profile, camera),
            camera,
            lighting: Lighting::default(),
            stance: None,
            dressed: true,
            trunk: camera.trunk(),
            width: 512,
            height: 512,
        }
    }

    #[must_use]
    pub fn sized(self, width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            ..self
        }
    }

    fn usual_gaze(profile: &Profile, camera: Camera) -> Gaze {
        match profile.variation() {
            Some(_) => camera.met(),
            None => Gaze::of(profile),
        }
    }

    /// Players who look into the camera go on doing so.
    #[must_use]
    pub fn from_camera(self, camera: Camera) -> Self {
        let follows = self.gaze == Self::usual_gaze(&self.profile, self.camera);
        Self {
            gaze: match follows {
                true => Self::usual_gaze(&self.profile, camera),
                false => self.gaze,
            },
            trunk: match self.trunk == self.camera.trunk() {
                true => camera.trunk(),
                false => self.trunk,
            },
            camera,
            ..self
        }
    }

    #[must_use]
    pub fn in_light(self, lighting: Lighting) -> Self {
        Self { lighting, ..self }
    }

    #[must_use]
    pub fn with_expression(self, expression: Expression) -> Self {
        Self { expression, ..self }
    }

    #[must_use]
    pub fn looking(self, gaze: Gaze) -> Self {
        Self { gaze, ..self }
    }

    /// The plain shirt instead of the clothes of the player, which is faster.
    #[must_use]
    pub fn plain(self) -> Self {
        Self {
            dressed: false,
            ..self
        }
    }

    /// Show the whole player. Pictures twice as high as wide fit most poses.
    /// Without an expression of its own, the face goes with the pose.
    #[must_use]
    pub fn standing(self, clothes: Clothes, pose: Pose) -> Self {
        let stance = Some(Stance {
            clothes,
            pose,
            garments: Garments::default(),
        });
        let expression = match self.expression == Expression::of(&self.profile) {
            true => pose.expression(&self.profile),
            false => self.expression,
        };
        let whole = Self {
            stance,
            expression,
            ..self
        };
        // The trunk of a whole player is not turned: the camera is.
        match self.camera == Camera::usual(&self.profile) {
            true => whole.from_camera(Camera::default()),
            false => whole,
        }
    }

    fn shape(&self) -> Shape {
        // Small pictures never draw the fine hairs.
        let small = self.width.max(self.height) <= 320;
        let detail = if small { Detail::Reduced } else { Detail::Full };
        let dressed = self.dressed && !small && self.profile.variation().is_some();
        Shape {
            trunk: (dressed && self.stance.is_none()).then_some(self.trunk),
            profile: self.profile,
            expression: self.expression,
            gaze: self.gaze,
            stance: self.stance,
            detail,
        }
    }
}

/// Everything the geometry of a face depends on.
#[derive(Clone, Copy, PartialEq)]
struct Shape {
    profile: Profile,
    expression: Expression,
    gaze: Gaze,
    stance: Option<Stance>,
    /// Turn of the shoulders of a portrait with clothes.
    trunk: Option<i8>,
    detail: Detail,
}

/// A face, and the body of a whole player with its scale and the pictures of
/// what they wear.
struct Player {
    face: Face,
    body: Option<(Mesh, f64, Vec<Arc<Sheet>>)>,
}

impl Shape {
    fn generate(
        &self,
        faces: &FaceGenerator,
        bodies: &OnceLock<BodyGenerator>,
        stock: &[Garment],
    ) -> Player {
        let bust = self.trunk.map(|_| Stance {
            clothes: Clothes::usual(&self.profile),
            ..Stance::default()
        });
        let Some(Stance {
            clothes,
            pose,
            garments,
        }) = self.stance.or(bust)
        else {
            let face = faces.generate_with(&self.profile, self.expression, self.gaze, self.detail);
            return Player { face, body: None };
        };
        let look = body_core::Look {
            expression: self.expression,
            gaze: self.gaze,
            clothes,
            pose,
            moment: None,
            turn: self.trunk.unwrap_or(0),
            bust: self.trunk.is_some(),
            detail: self.detail,
        };
        let bodies = bodies.get_or_init(|| BodyGenerator::new(faces));
        let own: Vec<&Garment> = (stock.iter().enumerate())
            .filter(|(index, garment)| garments.has(*index) && garment.suits(&self.profile))
            .map(|(_, garment)| garment)
            .collect();
        let figure = bodies.wearing(faces, &self.profile, look, &own);
        let sheets = figure.worn.into_iter().map(|worn| worn.sheet).collect();
        Player {
            face: figure.face,
            body: Some((figure.body, figure.scale, sheets)),
        }
    }
}

/// Sent when an image has received its newest portrait.
#[derive(Message, Clone, Copy, Debug)]
pub struct PortraitReady(pub AssetId<Image>);

struct Job {
    image: AssetId<Image>,
    wanted: Portrait,
    /// Keep the face in graphics memory for more pictures.
    live: bool,
    /// Newest state drawn as a draft.
    drafted: Option<Portrait>,
    generation: Option<(Shape, Task<Player>)>,
    model: Option<(Shape, FaceModel)>,
    /// Newest portrait that was drawn.
    drawn: Option<Portrait>,
    readback: Option<(Portrait, Readback)>,
}

/// Takes portraits in the background.
#[derive(Resource)]
pub struct Portraits {
    generator: Arc<FaceGenerator>,
    /// Made for the first player with clothes.
    bodies: Arc<OnceLock<BodyGenerator>>,
    stock: Arc<[Garment]>,
    renderer: Option<Renderer>,
    jobs: Vec<Job>,
}

impl Default for Portraits {
    fn default() -> Self {
        Self {
            generator: Arc::new(FaceGenerator::new()),
            bodies: Arc::default(),
            stock: Arc::default(),
            renderer: None,
            jobs: Vec::new(),
        }
    }
}

impl Portraits {
    /// The garments that people can wear, for [`Stance::garments`]. Give them
    /// before asking for portraits: those already taken stay as they are.
    pub fn stock(&mut self, garments: impl IntoIterator<Item = Garment>) {
        self.stock = garments.into_iter().collect();
    }

    /// Take one portrait. The image is transparent until it is ready.
    pub fn request(&mut self, images: &mut Assets<Image>, portrait: Portrait) -> Handle<Image> {
        self.add(images, portrait, false)
    }

    /// Take a portrait that can be changed afterwards with [`Self::update`].
    /// The face stays in graphics memory for as long as the handle exists.
    pub fn request_live(
        &mut self,
        images: &mut Assets<Image>,
        portrait: Portrait,
    ) -> Handle<Image> {
        self.add(images, portrait, true)
    }

    /// Change a live portrait. The image keeps its old contents until the new
    /// picture is ready; when changes come faster than pictures, only the
    /// newest one counts.
    ///
    /// Returns whether the image belongs to a live portrait.
    pub fn update(&mut self, image: impl Into<AssetId<Image>>, portrait: Portrait) -> bool {
        let image = image.into();
        let job = self
            .jobs
            .iter_mut()
            .find(|job| job.live && job.image == image);
        job.map(|job| job.wanted = portrait).is_some()
    }

    /// Whether an image is still waiting for its newest picture.
    pub fn is_pending(&self, image: impl Into<AssetId<Image>>) -> bool {
        let image = image.into();
        self.jobs
            .iter()
            .any(|job| job.image == image && !job.is_finished())
    }

    fn add(&mut self, images: &mut Assets<Image>, portrait: Portrait, live: bool) -> Handle<Image> {
        let size = (portrait.width.max(1) * portrait.height.max(1) * 4) as usize;
        let handle = images.add(image(&portrait, vec![0; size]));
        self.jobs.push(Job {
            image: handle.id(),
            wanted: portrait,
            live,
            drafted: None,
            generation: None,
            model: None,
            drawn: None,
            readback: None,
        });
        handle
    }
}

impl Job {
    fn is_finished(&self) -> bool {
        self.readback.is_none() && self.drawn == Some(self.wanted)
    }

    /// Store a picture that has arrived. Returns whether it has.
    fn receive(&mut self, images: &mut Assets<Image>) -> bool {
        let Some(result) = self
            .readback
            .as_ref()
            .and_then(|(_, readback)| readback.try_take())
        else {
            return false;
        };
        let (portrait, _) = self.readback.take().expect("a picture has arrived");
        match result {
            Ok(pixels) => {
                if let Some(mut target) = images.get_mut(self.image) {
                    *target = image(&portrait, pixels);
                }
            }
            Err(error) => error!("portrait lost: {error}"),
        }
        true
    }

    /// Draw the newest state if the face for it is loaded. Returns whether
    /// the graphics card got work to do.
    fn draw(&mut self, renderer: &mut Renderer) -> bool {
        let mut worked = false;
        if let Some((_, task)) = &mut self.generation
            && let Some(player) = block_on(poll_once(task))
        {
            let (shape, _) = self.generation.take().expect("a face was being generated");
            let model = match &player.body {
                Some((body, scale, sheets)) => {
                    let sheets: Vec<_> = sheets.iter().map(|sheet| &**sheet).collect();
                    renderer.load_wearing(&player.face, body, *scale, &sheets)
                }
                None => renderer.load(&player.face),
            };
            self.model = Some((shape, model));
            worked = true;
        }
        if self.readback.is_some() || self.drawn == Some(self.wanted) {
            return worked;
        }
        let Some((shape, model)) = &self.model else {
            return worked;
        };
        // A face that is already outdated is still worth showing once: it is
        // what makes dragging a slider look alive.
        if *shape != self.wanted.shape() && !worked {
            return false;
        }
        let portrait = Portrait {
            profile: shape.profile,
            expression: shape.expression,
            gaze: shape.gaze,
            stance: shape.stance,
            ..self.wanted
        };
        // Quick while it changes, and again in full once it stays the same.
        let draft = self.live && self.drafted != Some(self.wanted);
        self.drafted = Some(self.wanted);
        let view = View {
            camera: portrait.camera,
            lighting: portrait.lighting,
            framing: match portrait.stance {
                Some(_) => Framing::Figure,
                None => Framing::Portrait,
            },
            width: portrait.width.max(1),
            height: portrait.height.max(1),
            draft,
        };
        let texture = renderer.draw(model, view);
        self.readback = Some((portrait, renderer.read(&texture)));
        if !draft && *shape == self.wanted.shape() {
            self.drawn = Some(self.wanted);
        }
        true
    }
}

fn image(portrait: &Portrait, pixels: Vec<u8>) -> Image {
    let size = Extent3d {
        width: portrait.width.max(1),
        height: portrait.height.max(1),
        depth_or_array_layers: 1,
    };
    let format = TextureFormat::Rgba8UnormSrgb;
    Image::new(
        size,
        TextureDimension::D2,
        pixels,
        format,
        RenderAssetUsages::default(),
    )
}

fn advance(
    mut portraits: ResMut<Portraits>,
    mut images: ResMut<Assets<Image>>,
    mut ready: MessageWriter<PortraitReady>,
    device: Option<Res<RenderDevice>>,
    queue: Option<Res<RenderQueue>>,
) {
    if portraits.jobs.is_empty() {
        return;
    }
    let Portraits {
        generator,
        bodies,
        stock,
        renderer,
        jobs,
    } = &mut *portraits;
    // Nobody can see the picture anymore.
    jobs.retain(|job| images.contains(job.image));

    // Without a graphics device, such as on a dedicated server, images stay empty.
    let (Some(device), Some(queue)) = (device, queue) else {
        return;
    };
    let device = device.wgpu_device();
    let renderer =
        renderer.get_or_insert_with(|| Renderer::new(device, &queue, generator.topology()));
    if let Err(error) = device.poll(face_render::wgpu::PollType::Poll) {
        error!("the graphics card cannot be polled: {error}");
    }

    let mut generating = jobs.iter().filter(|job| job.generation.is_some()).count();
    let mut drawn = false;
    for job in jobs.iter_mut() {
        if job.receive(&mut images) && job.is_finished() {
            ready.write(PortraitReady(job.image));
        }
        // One face per frame keeps the game smooth.
        if !drawn {
            drawn = job.draw(renderer);
        }
        let shape = job.wanted.shape();
        let loaded = job.model.as_ref().is_some_and(|(model, _)| *model == shape);
        if !loaded && job.generation.is_none() && generating < PARALLEL {
            let (generator, bodies) = (generator.clone(), bodies.clone());
            let stock = stock.clone();
            let task = AsyncComputeTaskPool::get()
                .spawn(async move { shape.generate(&generator, &bodies, &stock) });
            job.generation = Some((shape, task));
            generating += 1;
        }
    }
    jobs.retain(|job| job.live || !job.is_finished());
}
