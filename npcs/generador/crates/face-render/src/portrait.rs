//! Taking the picture.

use std::sync::OnceLock;

use face_core::{Face, HeadTopology, Mesh, Sheet};
use glam::{DMat4, DVec3};
use wgpu::{BindingResource, Color, LoadOp, StoreOp, TextureFormat, TextureUsages, TextureView};

use crate::PORTRAIT_FORMAT;
use crate::camera::{Camera, Framing, Lens, View};
use crate::casters::{Casters, Draw, Stage, StrandCaster, solid};
use crate::lighting::{
    Lighting, SKIN_TABLE, Volume, all_harmonics, light_matrix, place_harmonics, scatter_kernel,
    skin_table,
};
use crate::model::{FaceData, Loader, StrandDetail, index_buffer, neighbor_buffer};
use crate::occlusion::{color_pass, depth_attachment, shadow_pass};
use crate::pipelines::{DEPTH_FORMAT, DISTANCE_FORMAT, Pipelines, SAMPLES, SCENE_FORMAT};
use crate::places::Place;
use crate::readback::Readback;
use crate::scan::{self, SkinScan};
use crate::shaders::{Program, Programs};
use crate::uniforms::{Arena, Uniforms};

/// Materials of the mesh shader.
mod material {
    pub const SKIN: i32 = 0;
    pub const EYE: i32 = 1;
    pub const TEETH: i32 = 2;
    pub const TONGUE: i32 = 3;
    pub const CORNEA: i32 = 5;
    pub const JERSEY: i32 = 6;
    pub const FRAME: i32 = 7;
    pub const LENS: i32 = 8;
    pub const BUN: i32 = 9;
    pub const LASH: i32 = 13;
    pub const TEAR_LINE: i32 = 14;
    pub const HAT: i32 = 15;
    pub const BODY: i32 = 16;
}

/// Occlusion comes from the vertex under the root of the lash.
const OCCLUSION_AT_ROOT: i32 = -1;
const NO_OCCLUSION: i32 = -2;

/// Largest pixel (m) at which eyelashes are still visible.
const LASH_PIXEL: f64 = 0.0009;

/// Shortest side (pixels) up to which pictures stay sharp and are drawn once.
const SMALL: u32 = 320;
/// Longest side (pixels) up to which pictures are taken at twice the size.
const TWICE: u32 = 1100;

/// How far (pixels) each take of a picture is moved. Thin hairs only ever
/// cover the first samples of a pixel, so these have to reach all of it.
// Off the quarter grid of the four samples in a pixel, so that all sixteen lie
// in different columns and rows.
const TAKES: [[f64; 2]; 4] = [
    [-0.34375, -0.03125],
    [0.09375, -0.34375],
    [0.28125, 0.09375],
    [-0.03125, 0.28125],
];
/// Longest side (pixels) up to which two takes are enough: at twice the size
/// they already are thirty-two samples of every pixel.
const QUICK: u32 = 512;
const FEW_TAKES: [[f64; 2]; 2] = [[-0.21875, -0.15625], [0.21875, 0.15625]];

pub(crate) struct Samplers {
    pub nearest: wgpu::Sampler,
    pub linear: wgpu::Sampler,
    pub compare: wgpu::Sampler,
    /// For pictures whose left and right ends meet.
    pub around: wgpu::Sampler,
    /// For pictures that repeat in both directions.
    pub tiles: wgpu::Sampler,
}

/// A photographed place with its light.
pub(crate) struct Surroundings {
    pub(crate) place: Place,
    pub(crate) diffuse: [f64; 27],
    pub(crate) brightness: f64,
}

/// Images whose size depends on the portrait.
struct Targets {
    /// Made for whole players.
    figure: bool,
    width: u32,
    height: u32,
    key_shadow: wgpu::Texture,
    rim_shadow: wgpu::Texture,
    scene: TextureView,
    /// Light on the skin, see `scatter.frag`.
    scene_skin: TextureView,
    scene_depth: TextureView,
    color: TextureView,
    skin: TextureView,
    /// Sums of the takes of one picture.
    sums: [TextureView; 2],
    spread: TextureView,
    distance: TextureView,
    blur: wgpu::Texture,
    /// What shines, at a quarter of the size, and the same spread out.
    glow: [wgpu::Texture; 2],
}

pub(crate) fn texture(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    format: TextureFormat,
    samples: u32,
    usage: TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("face image"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

impl Targets {
    fn new(device: &wgpu::Device, width: u32, height: u32, figure: bool) -> Self {
        let make = |size, format, samples| {
            texture(
                device,
                size,
                format,
                samples,
                TextureUsages::TEXTURE_BINDING,
            )
        };
        let view = |texture: wgpu::Texture| texture.create_view(&Default::default());
        let full = [width, height];
        let samples = || {
            let usage = TextureUsages::empty();
            texture(device, full, SCENE_FORMAT, SAMPLES, usage)
        };
        // A whole player is four times as large as a head, and its face still
        // needs shadows of its own.
        let shadow = match (width.max(height) <= 320, figure) {
            (true, false) => 1024,
            (false, true) => 4096,
            _ => 2048,
        };
        Self {
            figure,
            width,
            height,
            key_shadow: make([shadow; 2], DEPTH_FORMAT, 1),
            rim_shadow: make([shadow / 2; 2], DEPTH_FORMAT, 1),
            scene: view(samples()),
            scene_skin: view(samples()),
            scene_depth: view(make(full, DEPTH_FORMAT, SAMPLES)),
            color: view(make(full, SCENE_FORMAT, 1)),
            skin: view(make(full, SCENE_FORMAT, 1)),
            sums: [(); 2].map(|()| view(make(full, SCENE_FORMAT, 1))),
            spread: view(make(full, SCENE_FORMAT, 1)),
            distance: view(make(full, DISTANCE_FORMAT, 1)),
            blur: make(full.map(|side| side.div_ceil(2)), SCENE_FORMAT, 1),
            glow: [(); 2].map(|()| make(full.map(|side| side.div_ceil(4)), SCENE_FORMAT, 1)),
        }
    }
}

/// Draws portraits on one graphics device.
pub struct Renderer {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) topology: HeadTopology,
    pub(crate) programs: Programs,
    pub(crate) pipelines: Pipelines,
    pub(crate) samplers: Samplers,
    pub(crate) head_indices: wgpu::Buffer,
    pub(crate) head_neighbors: wgpu::Buffer,
    pub(crate) occlusion_depths: [wgpu::Texture; 2],
    pub(crate) skin_table: TextureView,
    scatter_kernel: Vec<f64>,
    pub(crate) skin_scan: SkinScan,
    /// Diffuse surroundings of every [`Lighting`].
    pub(crate) diffuse: [[f64; 27]; Lighting::ALL.len()],
    /// Loaded when a portrait is first taken there.
    pub(crate) surroundings: [OnceLock<Surroundings>; Lighting::ALL.len()],
    targets: Option<Targets>,
}

/// A face in graphics memory, ready to be drawn from any side.
pub struct FaceModel {
    pub(crate) face: FaceData,
    pub(crate) occlusion: TextureView,
    /// Pictures on its garments, if it has any.
    pub(crate) garments: Option<TextureView>,
}

/// Focus distance, blur strength and lash visibility for one view.
struct Focus {
    distance: f64,
    /// Size of one pixel at the eyes (m).
    eye_pixel: f64,
}

impl Focus {
    /// Focus on the nearer eye, or on the head when seen from behind.
    fn new(face: &FaceData, lens: &Lens, height: u32) -> Self {
        let [a, b] = face.eye_apexes.map(|apex| lens.depth(apex));
        let (near, far) = (a.min(b), a.max(b));
        let eyes = near + (far - near) * 0.35;
        let center = lens.depth(DVec3::from(face_core::HEAD_CENTER));
        let behind = ((eyes - center) / 0.05).clamp(0.0, 1.0);
        let behind = behind * behind * (3.0 - 2.0 * behind);
        let distance = eyes + (center - 0.06 - eyes) * behind;
        let eye_pixel = 2.0 * distance * (lens.field_of_view / 2.0).tan() / f64::from(height);
        Self {
            distance,
            eye_pixel,
        }
    }
}

fn hash(value: u32) -> u32 {
    let state = value.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// Film grain that is the same every time the same picture is taken.
fn grain_seed(seed: u32, camera: Camera) -> u32 {
    [camera.yaw, camera.pitch, camera.distance]
        .iter()
        .fold(hash(seed), |state, value| {
            hash(state ^ (value * 10_000.0).round() as i32 as u32)
        })
}

impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, topology: &HeadTopology) -> Self {
        let programs = Programs::new(device);
        let sampler = |filter, compare| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("face sampler"),
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: match filter {
                    wgpu::FilterMode::Linear => wgpu::MipmapFilterMode::Linear,
                    wgpu::FilterMode::Nearest => wgpu::MipmapFilterMode::Nearest,
                },
                compare,
                ..Default::default()
            })
        };
        let skin = texture(
            device,
            [SKIN_TABLE as u32; 2],
            TextureFormat::Rgba8Unorm,
            1,
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        );
        queue.write_texture(
            skin.as_image_copy(),
            &skin_table(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SKIN_TABLE as u32 * 4),
                rows_per_image: None,
            },
            skin.size(),
        );
        Self {
            pipelines: Pipelines::new(device, &programs),
            samplers: Samplers {
                nearest: sampler(wgpu::FilterMode::Nearest, None),
                linear: sampler(wgpu::FilterMode::Linear, None),
                compare: sampler(
                    wgpu::FilterMode::Linear,
                    Some(wgpu::CompareFunction::LessEqual),
                ),
                around: device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("face place sampler"),
                    address_mode_u: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    ..Default::default()
                }),
                tiles: device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("face skin sampler"),
                    address_mode_u: wgpu::AddressMode::Repeat,
                    address_mode_v: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    ..Default::default()
                }),
            },
            head_indices: index_buffer(device, &topology.indices),
            head_neighbors: neighbor_buffer(device, &topology.neighbors),
            occlusion_depths: Self::occlusion_depths(device),
            skin_table: skin.create_view(&Default::default()),
            scatter_kernel: scatter_kernel(),
            skin_scan: SkinScan::new(device, queue),
            diffuse: all_harmonics(),
            surroundings: Default::default(),
            targets: None,
            topology: topology.clone(),
            programs,
            device: device.clone(),
            queue: queue.clone(),
        }
    }

    /// Move a face to graphics memory and work out its soft shadows.
    pub fn load(&self, face: &Face) -> FaceModel {
        self.load_with(face, None)
    }

    /// The same with a whole body, made by `body-core`, in place of the bust.
    /// The scale is that of the figure: meters for each unit of its positions.
    pub fn load_figure(&self, face: &Face, body: &Mesh, scale: f64) -> FaceModel {
        self.load_with(face, Some((body, scale)))
    }

    /// The same with garments that were made elsewhere: their pictures, in the
    /// order of the figure's list.
    pub fn load_wearing(
        &self,
        face: &Face,
        body: &Mesh,
        scale: f64,
        sheets: &[&Sheet],
    ) -> FaceModel {
        let mut model = self.load_figure(face, body, scale);
        if !sheets.is_empty() {
            model.garments = Some(scan::garments(&self.device, &self.queue, sheets));
        }
        model
    }

    fn load_with(&self, face: &Face, body: Option<(&Mesh, f64)>) -> FaceModel {
        let loader = Loader {
            device: &self.device,
            topology: &self.topology,
            mesh_layout: &self.programs.real.mesh.layout,
            hair_layout: &self.programs.real.hair.layout,
        };
        let face = loader.load(face, body);
        let occlusion = self.bake_occlusion(&face);
        FaceModel {
            face,
            occlusion,
            garments: None,
        }
    }

    /// Bind group with uniforms at binding 0 and `others` after them.
    pub(crate) fn bind(
        &self,
        layout: &wgpu::BindGroupLayout,
        program: &Program,
        uniforms: &wgpu::Buffer,
        others: &[BindingResource],
    ) -> wgpu::BindGroup {
        let uniforms = BindingResource::Buffer(wgpu::BufferBinding {
            buffer: uniforms,
            offset: 0,
            size: wgpu::BufferSize::new(program.layout.size as u64),
        });
        let entries: Vec<_> = std::iter::once(uniforms)
            .chain(others.iter().cloned())
            .enumerate()
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding: binding as u32,
                resource,
            })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("face inputs"),
            layout,
            entries: &entries,
        })
    }

    /// Take a portrait. The texture has [`PORTRAIT_FORMAT`], top row first.
    pub fn draw(&mut self, model: &FaceModel, view: View) -> wgpu::Texture {
        let limit = self.device.limits().max_texture_dimension_2d;
        let view = View {
            camera: view.camera.clamped(),
            lighting: view.lighting,
            framing: view.framing,
            width: view.width.clamp(1, limit),
            height: view.height.clamp(1, limit),
            draft: view.draft,
        };
        let figure = view.framing != Framing::Portrait && limit >= 4096;
        let (least, most) = (view.width.min(view.height), view.width.max(view.height));
        let twice =
            model.face.varied && !view.draft && least > SMALL && most <= TWICE.min(limit / 2);
        let taken = match twice {
            true => View {
                width: view.width * 2,
                height: view.height * 2,
                ..view
            },
            false => view,
        };
        let targets = match self.targets.take() {
            Some(targets)
                if (targets.width, targets.height) == (taken.width, taken.height)
                    && targets.figure == figure =>
            {
                targets
            }
            _ => Targets::new(&self.device, taken.width, taken.height, figure),
        };
        let shifts: &[[f64; 2]] = match twice && most <= QUICK {
            true => &FEW_TAKES,
            false => &TAKES,
        };
        let portrait = self.draw_into(model, taken, &targets, shifts);
        self.targets = Some(targets);
        match twice {
            true => self.shrink(&portrait, [view.width, view.height]),
            false => portrait,
        }
    }

    /// A picture taken at twice the size: hair, lashes and the edges between
    /// skin and cloth are finer than a pixel.
    fn shrink(&self, picture: &wgpu::Texture, size: [u32; 2]) -> wgpu::Texture {
        let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
        let small = texture(&self.device, size, PORTRAIT_FORMAT, 1, usage);
        let bindings = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("face shrink"),
            layout: &self.pipelines.layouts.shrink,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&picture.create_view(&Default::default())),
            }],
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let target = small.create_view(&Default::default());
        let mut pass = color_pass(&mut encoder, &target, LoadOp::Clear(Color::BLACK));
        pass.set_pipeline(&self.pipelines.shrink);
        pass.set_bind_group(0, &bindings, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.queue.submit([encoder.finish()]);
        small
    }

    /// Start copying a portrait to main memory.
    pub fn read(&self, portrait: &wgpu::Texture) -> Readback {
        Readback::start(&self.device, &self.queue, portrait)
    }

    fn draw_into(
        &self,
        model: &FaceModel,
        view: View,
        targets: &Targets,
        shifts: &[[f64; 2]],
    ) -> wgpu::Texture {
        let FaceModel {
            face,
            occlusion,
            garments,
        } = model;
        let garments = garments.as_ref().unwrap_or(&self.skin_scan.no_garments);
        let standing = face.standing.as_ref();
        let (programs, pipelines) = match (face.varied, face.styled) {
            (true, true) => (&self.programs.styled, &self.pipelines.styled),
            (true, false) => (&self.programs.real, &self.pipelines.real),
            (false, _) => (&self.programs.classic, &self.pipelines.classic),
        };
        let lens = Lens::new(&view, standing.map(|player| player.extent));
        let photographed = face.varied.then(|| view.lighting.photographed());
        let setup = photographed.as_ref().unwrap_or(view.lighting.setup());
        let focus = Focus::new(face, &lens, view.height);
        let lashes = focus.eye_pixel < LASH_PIXEL;
        let detail = StrandDetail::for_size(view.width, view.height);
        let key = lens.to_world(setup.key_direction());
        let rim = lens.to_world(setup.rim_direction());

        let volume = match (view.framing, standing) {
            (Framing::Figure | Framing::Film { .. }, Some(player)) => player.volume,
            _ => Volume::HEAD,
        };

        let mut arena = Arena::default();
        let stage = Stage {
            layout: &self.programs.depth.layout,
            indices: &self.head_indices,
            parts: &self.topology.parts,
            volume,
        };
        let casters = |strands, width, coverage| {
            Option::as_ref(strands).map(|strands| StrandCaster {
                strands,
                index_count: detail.index_count(strands),
                width_scale: detail.width_scale() * width,
                coverage,
            })
        };
        let key_casters = Casters {
            strands: [
                casters(&face.hair, 4.0, 0.9),
                casters(&face.beard, 1.5, 0.85),
                casters(&face.brows, 1.5, 0.85),
            ]
            .into_iter()
            .flatten()
            .collect(),
            lashes,
            eyes: false,
            envelope: face.hair.is_none(),
            skip_socket: true,
        };
        let rim_casters = Casters {
            strands: Vec::new(),
            lashes: false,
            eyes: false,
            envelope: true,
            skip_socket: true,
        };
        let shadows = &self.pipelines.light_shadows;
        let [key_size, rim_size] = [&targets.key_shadow, &targets.rim_shadow].map(|t| t.width());
        let key_draws = stage.casters(&mut arena, shadows, face, key, key_size, &key_casters);
        let rim_draws = stage.casters(&mut arena, shadows, face, rim, rim_size, &rim_casters);

        // Values shared by the mesh and the hair shader.
        let mut common = Uniforms::new(&programs.mesh.layout);
        common
            .set("uProjection", &lens.projection.to_cols_array())
            .set("uView", &lens.view.to_cols_array())
            .set("uCameraPosition", &lens.eye.to_array())
            .set(
                "uViewport",
                &[f64::from(view.width), f64::from(view.height)],
            )
            .set(
                "uKeyLightMatrix",
                &light_matrix(key, &volume).to_cols_array(),
            )
            .set(
                "uRimLightMatrix",
                &light_matrix(rim, &volume).to_cols_array(),
            )
            .set(
                "uShadowParams",
                &[
                    1.0,
                    1.0 / f64::from(key_size),
                    setup.key_size,
                    2.0 * volume.radius,
                ],
            )
            .set(
                "uRimShadowParams",
                &[1.0, 1.0 / f64::from(rim_size), 0.0, 2.0 * volume.radius],
            );
        let drawn = &self.diffuse[view.lighting as usize];
        let around = self.surroundings[view.lighting as usize].get_or_init(|| {
            let place = Place::load(&self.device, &self.queue, view.lighting);
            let (diffuse, brightness) = place_harmonics(view.lighting, &place, drawn);
            Surroundings {
                place,
                diffuse,
                brightness,
            }
        });
        // Classic faces keep the drawn places of the original.
        let photographed = if face.varied { 1.0 } else { 0.0 };
        let map = [
            photographed,
            around.brightness,
            f64::from(around.place.levels),
            view.lighting.blur(),
        ];
        common.set("uPlaceMap", &map);
        setup.set_lights(
            &mut common,
            &if face.varied { &around.diffuse } else { drawn }.map(|light| light * face.fill),
            // Less of a white line along the jaw.
            if face.varied { 0.6 } else { 1.0 },
        );
        setup.set_environment(&mut common);

        let mut paper = Uniforms::new(&programs.background.layout);
        paper
            .set("uPaper", &face.paper)
            .set("uAspect", &[f64::from(view.width) / f64::from(view.height)])
            .set("uPan", &[view.camera.yaw, view.camera.pitch])
            .set("uPlaceMap", &map)
            .set("uHalfView", &[(lens.field_of_view / 2.0).tan()])
            .set_int("uPlace", &[view.lighting as i32]);
        for (name, count) in [
            ("uFloor", 2),
            ("uEye", 3),
            ("uRight", 3),
            ("uUp", 3),
            ("uBack", 3),
            ("uAhead", 2),
            ("uFeet", 8),
            ("uFeetWays", 8),
            ("uDirect", 3),
            ("uFloorShadow", 3),
            ("uFloorLight", 16),
        ] {
            paper.set(name, &[0.0; 16][..count]);
        }
        if let (Framing::Figure | Framing::Film { .. }, Some(player)) = (view.framing, standing) {
            let light = if face.varied { &around.diffuse } else { drawn };
            let turn = |axis: DVec3| lens.to_world(axis).to_array();
            let ahead = match view.framing {
                Framing::Film { ahead, .. } => {
                    ahead.map(|way| f64::from(way) / 1000.0 / player.extent.scale)
                }
                _ => [0.0; 2],
            };
            let feet = player.feet.map(|[x, z, long, _, _]| [x, z, long, 0.0]);
            let ways = player
                .feet
                .map(|[_, _, _, turn, lifted]| [turn.sin(), turn.cos(), lifted, 0.0]);
            paper
                .set("uFloor", &[1.0, player.extent.ground])
                .set("uEye", &lens.eye.to_array())
                .set("uRight", &turn(DVec3::X))
                .set("uUp", &turn(DVec3::Y))
                .set("uBack", &turn(DVec3::Z))
                .set("uFeet", feet.as_flattened())
                .set("uAhead", &ahead)
                .set("uFeetWays", ways.as_flattened())
                .set("uDirect", &setup.floor_share(key, light))
                .set(
                    "uFloorShadow",
                    &[
                        1.0 / f64::from(key_size),
                        setup.key_size,
                        2.0 * volume.radius,
                    ],
                )
                .set("uFloorLight", &light_matrix(key, &volume).to_cols_array());
        }
        let paper = arena.push(&paper);

        // Small pictures stay sharp.
        let blurred = view.width.min(view.height) > SMALL;
        // Large ones of new faces are the mean of several, each moved by less
        // than a pixel: hair gets clean edges.
        let fine = face.varied && blurred;
        let takes: Vec<_> = if fine && !view.draft {
            let count = shifts.len() as f64;
            (shifts.iter().enumerate())
                .map(|(index, &[x, y])| {
                    let moved = DVec3::new(
                        2.0 * x / f64::from(view.width),
                        2.0 * y / f64::from(view.height),
                        0.0,
                    );
                    let projection = DMat4::from_translation(moved) * lens.projection;
                    let share = (index as f64 + 0.5) / count;
                    common
                        .set("uProjection", &projection.to_cols_array())
                        .set("uTake", &[share, share]);
                    self.scene(&mut arena, face, &common, key, detail, lashes)
                })
                .collect()
        } else {
            common.set("uTake", &[-1.0, 0.0]);
            vec![self.scene(&mut arena, face, &common, key, detail, lashes)]
        };

        let height = f64::from(view.height);
        // From that far away everything is in focus.
        let depth_of_field = match blurred && view.framing == Framing::Portrait {
            true if face.varied => [1.0, focus.distance, 0.010 * height, 0.004 * height],
            true => [1.0, focus.distance, 0.015 * height, 0.006 * height],
            false => [0.0; 4],
        };
        let mut blur = Uniforms::new(&self.programs.blur.layout);
        let half = [targets.blur.width(), targets.blur.height()].map(f64::from);
        blur.set("uTexel", &[1.0 / f64::from(view.width), 1.0 / height])
            .set("uOutputSize", &half)
            .set("uDof", &depth_of_field)
            .set("uClip", &lens.range);
        let blur = arena.push(&blur);
        let [spread, spread_finish] = [0.0, 1.0].map(|finish| {
            let mut scatter = Uniforms::new(&self.programs.scatter.layout);
            scatter
                .set("uKernel", &self.scatter_kernel)
                .set("uTint", &face.skin_hue)
                .set("uFinish", &[finish])
                .set("uTexel", &[1.0 / f64::from(view.width), 1.0 / height])
                .set(
                    "uPixels",
                    &[height / (2.0 * (lens.field_of_view / 2.0).tan()) / 1000.0],
                )
                .set("uClip", &lens.range);
            arena.push(&scatter)
        });
        let grain = if view.width.min(view.height) <= 320 {
            0.006
        } else {
            0.018
        };
        let quarter = [targets.glow[0].width(), targets.glow[0].height()].map(f64::from);
        let full = [f64::from(view.width), height];
        let glow = [(quarter, full), (quarter, quarter), (full, quarter)];
        let mut stage = 0.0;
        let glow = glow.map(|(size, read)| {
            let mut glow = Uniforms::new(&self.programs.glow.layout);
            glow.set("uOutputSize", &size)
                .set("uTexel", &read.map(|side| 1.0 / side))
                .set("uStage", &[stage])
                .set("uReach", &[0.02 * quarter[1]])
                .set("uStrength", &[0.10]);
            stage += 1.0;
            arena.push(&glow)
        });
        let mut finish = Uniforms::new(&programs.composite.layout);
        finish
            .set("uVignette", &[0.2, 2.4])
            .set("uGrainAmplitude", &[grain])
            .set("uOpen", &[face.exposure])
            .set_int("uGrainSeed", &[grain_seed(face.seed, view.camera) as i32])
            .set("uDof", &depth_of_field)
            .set("uClip", &lens.range);
        let finish = arena.push(&finish);

        let buffer = arena.upload(&self.device);
        let layouts = &self.pipelines.layouts;
        let shadow_bindings = self.bind(&layouts.shadow, &self.programs.depth, &buffer, &[]);
        let key_view = targets.key_shadow.create_view(&Default::default());
        let rim_view = targets.rim_shadow.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (view, draws) in [(&key_view, &key_draws), (&rim_view, &rim_draws)] {
            let mut pass = shadow_pass(&mut encoder, view);
            for draw in draws {
                draw.record(&mut pass, &shadow_bindings);
            }
        }

        let view_of = BindingResource::TextureView;
        let nearest = BindingResource::Sampler(&self.samplers.nearest);
        let linear = BindingResource::Sampler(&self.samplers.linear);
        let inputs = [
            nearest.clone(),
            linear.clone(),
            BindingResource::Sampler(&self.samplers.compare),
            view_of(occlusion),
            view_of(&key_view),
            view_of(&key_view),
            view_of(&rim_view),
            view_of(&self.skin_table),
            view_of(&self.skin_scan.relief),
            view_of(&self.skin_scan.tone),
            view_of(&around.place.texture),
            BindingResource::Sampler(&self.samplers.around),
            view_of(&self.skin_scan.ages),
            view_of(&self.skin_scan.irises),
            view_of(&self.skin_scan.micro),
            BindingResource::Sampler(&self.samplers.tiles),
            view_of(&self.skin_scan.hats),
            view_of(&self.skin_scan.wrinkles),
            view_of(&self.skin_scan.fabrics),
            view_of(&self.skin_scan.marks),
            view_of(&self.skin_scan.more_irises),
            view_of(garments),
        ];
        let [mesh_bindings, hair_bindings, paper_bindings] =
            [&programs.mesh, &programs.hair, &programs.background]
                .map(|program| self.bind(&layouts.scene, program, &buffer, &inputs));
        for (index, draws) in takes.iter().enumerate() {
            let image = |view, resolved| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: Some(resolved),
                    ops: wgpu::Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Discard,
                    },
                })
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("face scene"),
                color_attachments: &[
                    image(&targets.scene, &targets.color),
                    image(&targets.scene_skin, &targets.skin),
                ],
                depth_stencil_attachment: Some(depth_attachment(
                    &targets.scene_depth,
                    StoreOp::Store,
                )),
                ..Default::default()
            });
            pass.set_pipeline(&pipelines.background);
            pass.set_bind_group(0, &paper_bindings, &[paper]);
            pass.draw(0..3, 0..1);
            for draw in draws {
                let hair = std::ptr::eq(draw.pipeline, &pipelines.hair);
                draw.record(
                    &mut pass,
                    if hair { &hair_bindings } else { &mesh_bindings },
                );
            }
            drop(pass);
            if takes.len() > 1 {
                self.add_take(&mut encoder, targets, index == 0, takes.len());
            }
        }
        let [color, skin] = match &targets.sums {
            [color, skin] if takes.len() > 1 => [color, skin],
            _ => [&targets.color, &targets.skin],
        };

        // Without a blur pass the shader never reads the blurred image.
        let blur_view = targets.blur.create_view(&Default::default());
        if blurred {
            let copy = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("face depth copy"),
                layout: &layouts.depth_copy,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: view_of(&targets.scene_depth),
                }],
            });
            let mut pass = color_pass(&mut encoder, &targets.distance, LoadOp::Clear(Color::BLACK));
            pass.set_pipeline(&self.pipelines.depth_copy[usize::from(face.varied)]);
            pass.set_bind_group(0, &copy, &[]);
            pass.draw(0..3, 0..1);
        }
        let portrait = texture(
            &self.device,
            [view.width, view.height],
            PORTRAIT_FORMAT,
            1,
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC,
        );
        let portrait_view = portrait.create_view(&Default::default());
        let [shine, shine_spread] =
            (targets.glow.each_ref()).map(|image| image.create_view(&Default::default()));
        let mut screen = |target, load, pipeline, program, uniforms: u32, color, blur| {
            let inputs = [
                nearest.clone(),
                linear.clone(),
                view_of(color),
                view_of(&targets.distance),
                view_of(blur),
            ];
            let bindings = self.bind(&layouts.post, program, &buffer, &inputs);
            let mut pass = color_pass(&mut encoder, target, load);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bindings, &[uniforms]);
            pass.draw(0..3, 0..1);
        };
        let clear = LoadOp::Clear(Color::BLACK);
        // Shaders do not read the images they draw to; any other fills the slot.
        if fine {
            screen(
                &targets.spread,
                clear,
                &self.pipelines.scatter,
                &self.programs.scatter,
                spread,
                skin,
                color,
            );
            screen(
                color,
                LoadOp::Load,
                &self.pipelines.scatter_finish,
                &self.programs.scatter,
                spread_finish,
                skin,
                &targets.spread,
            );
        }
        if fine {
            for (target, load, pipeline, uniforms, read, other) in [
                (&shine, clear, &self.pipelines.glow, glow[0], color, skin),
                (
                    &shine_spread,
                    clear,
                    &self.pipelines.glow,
                    glow[1],
                    &shine,
                    skin,
                ),
                (
                    color,
                    LoadOp::Load,
                    &self.pipelines.glow_finish,
                    glow[2],
                    &shine_spread,
                    skin,
                ),
            ] {
                screen(
                    target,
                    load,
                    pipeline,
                    &self.programs.glow,
                    uniforms,
                    read,
                    other,
                );
            }
        }
        if blurred {
            screen(
                &blur_view,
                clear,
                &self.pipelines.blur,
                &self.programs.blur,
                blur,
                color,
                skin,
            );
        }
        screen(
            &portrait_view,
            clear,
            &pipelines.composite,
            &programs.composite,
            finish,
            color,
            &blur_view,
        );
        self.queue.submit([encoder.finish()]);
        portrait
    }

    /// Add the picture just drawn to the mean of all takes.
    fn add_take(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        targets: &Targets,
        first: bool,
        count: usize,
    ) {
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: BindingResource::TextureView(view),
        };
        let bindings = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("face takes"),
            layout: &self.pipelines.layouts.add,
            entries: &[entry(0, &targets.color), entry(1, &targets.skin)],
        });
        let sums = targets.sums.each_ref().map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: match first {
                        true => LoadOp::Clear(Color::TRANSPARENT),
                        false => LoadOp::Load,
                    },
                    store: StoreOp::Store,
                },
            })
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("face takes"),
            color_attachments: &sums,
            ..Default::default()
        });
        let share = 1.0 / count as f64;
        pass.set_pipeline(&self.pipelines.add);
        pass.set_blend_constant(Color {
            r: share,
            g: share,
            b: share,
            a: share,
        });
        pass.set_bind_group(0, &bindings, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Draw calls of the picture itself, in order.
    fn scene<'a>(
        &'a self,
        arena: &mut Arena,
        face: &'a FaceData,
        common: &Uniforms,
        key: DVec3,
        detail: StrandDetail,
        lashes: bool,
    ) -> Vec<Draw<'a>> {
        let pipelines = match (face.varied, face.styled) {
            (true, true) => &self.pipelines.styled,
            (true, false) => &self.pipelines.real,
            (false, _) => &self.pipelines.classic,
        };
        let mut look = face.look.clone();
        look.adopt(common)
            .set("uStrandRootFactor", &[0.55])
            .set("uStrandMinPixels", &[0.75])
            .set("uSkinLutCurvature", &[1.0]);
        let mut mesh = |component: i32, occlusion: i32| {
            look.set_int("uComponent", &[component])
                .set_int("uAo", &[occlusion, 1])
                .set_int("uStrand", &[(component == material::LASH).into()]);
            arena.push(&look)
        };
        let parts = &self.topology.parts;
        let head = |pipeline, range: &std::ops::Range<u32>, uniforms| Draw {
            pipeline,
            vertices: &face.head,
            indices: &self.head_indices,
            range: range.clone(),
            uniforms,
        };

        let surface = match face.standing {
            Some(_) => &pipelines.figure,
            None => &pipelines.mesh,
        };
        let mut draws = Vec::new();
        for (range, component) in [
            (&parts.skin, material::SKIN),
            (&parts.eyes, material::EYE),
            (&parts.teeth, material::TEETH),
            (&parts.tongue, material::TONGUE),
        ] {
            draws.push(head(surface, range, mesh(component, 0)));
        }
        let blocks = &face.blocks;
        let clothes = if face.standing.is_some() {
            material::BODY
        } else {
            material::JERSEY
        };
        for (part, component, block) in [
            (Some(&face.bust), clothes, blocks.bust),
            (face.bun.as_ref(), material::BUN, blocks.bun),
            (face.frames.as_ref(), material::FRAME, blocks.frames),
            (face.hat.as_ref(), material::HAT, blocks.hat),
        ] {
            if let Some(part) = part {
                draws.push(solid(surface, part, mesh(component, block as i32)));
            }
        }
        // Blended glass goes last, on top of everything it can cover.
        let lash = mesh(material::LASH, OCCLUSION_AT_ROOT);
        let cornea = mesh(material::CORNEA, 0);
        let tear_line = mesh(material::TEAR_LINE, OCCLUSION_AT_ROOT);
        let lens = mesh(material::LENS, NO_OCCLUSION);

        for strands in [&face.brows, &face.beard, &face.hair].into_iter().flatten() {
            let mut look = strands.look.clone();
            look.adopt(common)
                .set("uKeyWorld", &key.to_array())
                .set("uStrandWidthScale", &[detail.width_scale()]);
            draws.push(Draw {
                pipeline: &pipelines.hair,
                vertices: &strands.vertices,
                indices: &strands.indices,
                range: 0..detail.index_count(strands),
                uniforms: arena.push(&look),
            });
        }
        if lashes {
            draws.push(solid(&pipelines.lashes, &face.lashes, lash));
        }
        draws.push(head(&pipelines.glass, &parts.cornea, cornea));
        draws.push(solid(&pipelines.glass, &face.tear_line, tear_line));
        if let Some(lenses) = &face.lenses {
            draws.push(solid(&pipelines.glass, lenses, lens));
        }
        draws
    }
}
