//! A face loaded into graphics memory.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use face_core::{
    CONTACT_SAMPLES, Casual, Extra, EyeRig, FIELD_COUNT, Face, HairPattern, HeadTopology, Mesh,
    NEIGHBORS, Number, Parting, Pigment, Presentation, REDUCED_FRACTION, Randomizer, Rgb,
    StrandMesh, StrandVertex, bust_neighbors, cloth_color, hash_seed, srgb_to_linear,
};
use glam::DVec3;
use wgpu::util::DeviceExt;

use crate::camera::Extent;
use crate::lighting::Volume;
use crate::uniforms::{Layout, Uniforms};

/// Vertex of every mesh except hair; unused values are zero.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub fields: [u8; FIELD_COUNT],
    /// Head: crease, curvature and eyelid masks. Lashes: strand shape. Body:
    /// material first, distance to the collar third.
    pub surface: [f32; 4],
    /// Position on the average head. Body: color of the clothes.
    pub template: [f32; 3],
    /// Lashes and tear line: head vertex they grow from. Head: its thickness
    /// (m). Body: how far to the front it is before the pose.
    pub root: f32,
    /// Body: how far to the left and up it is before the pose.
    pub facial_density: [f32; 2],
}

/// Hair vertex, packed: a head of hair has about a million of them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PackedStrand {
    pub position: [f32; 3],
    /// Unit direction from root to tip; extra width of hanging hair over four.
    pub tangent: [i16; 4],
    /// Ribbon side and distance along the strand.
    pub uv: [u16; 2],
    /// Half-width (m) and per-strand random, as 16-bit floats.
    pub shape: [u16; 2],
    /// Head vertex under the root (21 bits), kind (3 bits) and visibility
    /// inside the volume (8 bits).
    pub root: u32,
}

impl From<&StrandVertex> for PackedStrand {
    fn from(vertex: &StrandVertex) -> Self {
        let signed = |value: f32| (value.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let unsigned = |value: f32| (value.clamp(0.0, 1.0) * 65535.0).round() as u16;
        let [x, y, z] = vertex.tangent;
        let [side, along, boost] = vertex.uv;
        let [half_width, random, visibility, kind] = vertex.surface;
        let visibility = (visibility.clamp(0.0, 1.0) * 255.0).round() as u32;
        Self {
            position: vertex.position,
            tangent: [x, y, z, boost / 4.0].map(signed),
            uv: [side, along].map(unsigned),
            shape: [half_width, random].map(half_float),
            root: vertex.root | (kind as u32) << 21 | visibility << 24,
        }
    }
}

/// Nearest 16-bit float of a number from 0 to 1.
fn half_float(value: f32) -> u16 {
    const SMALLEST_NORMAL: f32 = 1.0 / 16384.0;
    if value < SMALLEST_NORMAL {
        return (value * 16_777_216.0).round() as u16;
    }
    let bits = value.to_bits();
    let rounded = (bits + 0x0fff + ((bits >> 13) & 1)) >> 13;
    (rounded - (112 << 10)) as u16
}

fn buffer(device: &wgpu::Device, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("face geometry"),
        contents: bytes,
        usage,
    })
}

fn vertex_buffer<T: Pod>(device: &wgpu::Device, vertices: &[T]) -> wgpu::Buffer {
    buffer(
        device,
        bytemuck::cast_slice(vertices),
        wgpu::BufferUsages::VERTEX,
    )
}

pub fn index_buffer(device: &wgpu::Device, indices: &[u32]) -> wgpu::Buffer {
    buffer(
        device,
        bytemuck::cast_slice(indices),
        wgpu::BufferUsages::INDEX,
    )
}

pub fn solid_vertices(mesh: &Mesh) -> Vec<MeshVertex> {
    (0..mesh.positions.len())
        .map(|vertex| {
            let position = mesh.positions[vertex];
            let root = mesh.roots.get(vertex).map_or(0.0, |&root| root as f32);
            let [x, y, z] = match mesh.rests.is_empty() {
                true => [0.0, 0.0, root],
                false => mesh.rests.get(vertex).copied().unwrap_or(position),
            };
            MeshVertex {
                position,
                normal: mesh.normals[vertex],
                uv: mesh.uvs[vertex],
                surface: mesh.surface.get(vertex).copied().unwrap_or_default(),
                template: mesh.colors.get(vertex).copied().unwrap_or_default(),
                root: z,
                facial_density: [x, y],
                ..Default::default()
            }
        })
        .collect()
}

/// Mesh ready to draw.
pub struct Solid {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub vertex_count: u32,
    pub index_count: u32,
}

impl Solid {
    fn new(device: &wgpu::Device, mesh: &Mesh) -> Self {
        let vertices = solid_vertices(mesh);
        Self {
            vertices: vertex_buffer(device, &vertices),
            indices: index_buffer(device, &mesh.indices),
            vertex_count: vertices.len() as u32,
            index_count: mesh.indices.len() as u32,
        }
    }
}

/// Hair, beard or eyebrows ready to draw.
pub struct Strands {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub full: u32,
    pub reduced: u32,
    pub occluders: u32,
    /// Shader values that never change: pigment, opacity, roots.
    pub look: Uniforms,
}

/// Level of detail of all strands in one image.
#[derive(Clone, Copy)]
pub struct StrandDetail {
    pub reduced: bool,
}

impl StrandDetail {
    /// Small pictures need fewer, wider strands.
    pub fn for_size(width: u32, height: u32) -> Self {
        Self {
            reduced: width.max(height) <= 320,
        }
    }

    pub fn width_scale(self) -> f64 {
        if self.reduced { 1.35 } else { 1.0 }
    }

    pub fn index_count(self, strands: &Strands) -> u32 {
        if self.reduced {
            strands.reduced
        } else {
            strands.full
        }
    }
}

/// Width that makes the occluding strands stand in for all of them.
pub const OCCLUDER_WIDTH: f64 = 3.0 / REDUCED_FRACTION;

/// First ambient occlusion value of each mesh.
#[derive(Clone, Copy, Default)]
pub struct OcclusionBlocks {
    pub envelope: u32,
    pub bust: u32,
    pub bun: u32,
    pub frames: u32,
    pub hat: u32,
    pub total: u32,
}

/// The space that a whole player takes up.
#[derive(Clone, Copy)]
pub(crate) struct Standing {
    /// Around head and body.
    pub volume: Volume,
    /// From the ground to the highest point.
    pub extent: Extent,
    /// Middle of each shoe on the floor, its half-length and turn, and how
    /// high it is lifted (m).
    pub feet: [[f64; 5]; 2],
}

impl Standing {
    fn of(body: &Mesh, scale: f64) -> Self {
        // The top of the highest hair.
        let (mut low, mut high) = (DVec3::new(-0.13, 0.0, -0.13), DVec3::new(0.13, 0.5, 0.13));
        for point in &body.positions {
            let point = DVec3::from(point.map(f64::from));
            low = low.min(point);
            high = high.max(point);
        }
        let ground = low.y;
        // The shoes come one after the other, with equally many vertices.
        let shoe = |v: &usize| [4.0, 8.0, 9.0].contains(&body.surface[*v][0]);
        let shoes: Vec<usize> = (0..body.positions.len()).filter(shoe).collect();
        let feet = [0, 1].map(|side| {
            let half = shoes.len() / 2;
            let points = shoes[side * half..][..half]
                .iter()
                .map(|&v| (body.positions[v].map(f64::from), f64::from(body.uvs[v][0])));
            let mean = |keep: &dyn Fn(f64) -> bool| {
                let kept = points.clone().filter(|&(_, along)| keep(along));
                let (sum, count) = kept.fold((DVec3::ZERO, 0.0), |(sum, count), (point, _)| {
                    (sum + DVec3::from(point), count + 1.0)
                });
                sum / f64::max(count, 1.0)
            };
            let (heel, toe) = (mean(&|along| along < 0.3), mean(&|along| along > 0.7));
            let way = DVec3::new(toe.x - heel.x, 0.0, toe.z - heel.z).normalize_or(DVec3::Z);
            let lowest = points
                .clone()
                .map(|(point, _)| point[1])
                .fold(f64::MAX, f64::min);
            // Only the part of the sole that is down.
            let (mut back, mut front) = (f64::MAX, f64::MIN);
            for (point, _) in points.filter(|(point, _)| point[1] < lowest + 0.02) {
                let along = (DVec3::from(point) - heel).dot(way);
                back = back.min(along);
                front = front.max(along);
            }
            let middle = heel + way * (back + front) / 2.0;
            [
                middle.x,
                middle.z,
                ((front - back) / 2.0).max(0.04),
                way.x.atan2(way.z),
                lowest - ground,
            ]
        });
        Self {
            volume: Volume {
                center: (low + high) / 2.0,
                radius: (high - low).length() / 2.0,
            },
            extent: Extent {
                ground,
                top: high.y,
                scale,
            },
            feet,
        }
    }
}

pub(crate) struct FaceData {
    pub head: wgpu::Buffer,
    /// Solid stand-in for the hair, for soft shadows.
    pub envelope: Option<wgpu::Buffer>,
    /// The jersey, or everything below the collar of a player with a body.
    pub bust: Solid,
    pub bust_neighbors: Option<wgpu::Buffer>,
    /// Has a body instead of a bust.
    pub standing: Option<Standing>,
    pub bun: Option<Solid>,
    pub frames: Option<Solid>,
    pub hat: Option<Solid>,
    pub lenses: Option<Solid>,
    pub lashes: Solid,
    pub tear_line: Solid,
    pub hair: Option<Strands>,
    pub beard: Option<Strands>,
    pub brows: Option<Strands>,
    pub blocks: OcclusionBlocks,
    /// Shader values of the skin, eyes and clothes.
    pub look: Uniforms,
    /// Hue of the skin, luminance 1.
    pub skin_hue: [f64; 3],
    /// Light on the side away from the lamp, compared with the usual one:
    /// photographers move the reflector closer to dark skin.
    pub fill: f64,
    /// Light that the camera lets in, compared with the usual: whoever takes a
    /// portrait measures it on the face.
    pub exposure: f64,
    pub paper: [f64; 3],
    pub collar: [f64; 2],
    /// How the clothes are turned (sine, cosine) and around what place.
    pub collar_turn: [f64; 4],
    pub eye_apexes: [DVec3; 2],
    pub seed: u32,
    /// Not a classic face.
    pub varied: bool,
    /// Has some of the options of [`Extra`].
    pub styled: bool,
}

fn linear(color: [f64; 3]) -> [f64; 3] {
    color.map(srgb_to_linear)
}

fn luminance([r, g, b]: [f64; 3]) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Skin as it reflects light. The catalog tones come from pictures, where the
/// light has already made them more orange and brighter; `lightness` is 0..1.
fn living_skin(tone: [f64; 3], lightness: f64) -> [f64; 3] {
    let level = luminance(tone);
    // The film takes color out of what is bright: fair skin needs its own.
    let chroma = 0.72 + 0.26 * lightness.powi(2) + 0.16 * (1.0 - lightness).powi(4);
    let muted = tone.map(|value| level * (value / level).powf(chroma));
    let scale = (1.0 - 0.25 * lightness * lightness) * level / luminance(muted);
    muted.map(|value| value * scale)
}

/// Hair (sRGB) as it scatters light: hundreds of strands on top of each other
/// turn the catalog browns olive, unlike black, fair and grey hair.
fn living_hair(color: [f64; 3]) -> [f64; 3] {
    let level = luminance(color);
    let [low, high] = [f64::min, f64::max].map(|pick| color.into_iter().reduce(pick).unwrap());
    let step = |from: f64, to: f64, value: f64| ((value - from) / (to - from)).clamp(0.0, 1.0);
    let brown = step(0.08, 0.2, level)
        * (1.0 - step(0.55, 0.8, level))
        * step(0.1, 0.3, (high - low) / high.max(1e-6));
    let shift = [0.03, -0.035, 0.0];
    [0, 1, 2].map(|k| color[k] * (1.0 + shift[k] * brown))
}

/// Studio paper in a muted shade of the jersey color.
fn paper(kit: [f64; 3]) -> [f64; 3] {
    let kit = linear(kit);
    let level = luminance(kit);
    let target = level.clamp(0.015, 0.06);
    let tinted = kit.map(|value| level + (value - level) * 0.25);
    let tinted_level = luminance(tinted);
    if tinted_level < 1e-5 {
        return [target; 3];
    }
    tinted.map(|value| (value * target / tinted_level).max(0.0))
}

struct StrandStyle {
    tip_lightening: f64,
    opacity: [f64; 2],
    min_pixels: f64,
    block: u32,
    /// Close the edges of dense hair; classic faces keep their haze.
    dither: f64,
    /// 1 for the softer light of new faces.
    real: f64,
    /// Share of the light around that reaches it. The reflector in front of
    /// dark skin is for the face: black hair would turn grey in its light.
    surroundings: f64,
    /// See [`face_core::Appearance::dye`].
    dye: Option<(u8, [f64; 3])>,
}

/// Scars, tattoos and other things on the skin that not everybody has.
fn marks(look: &mut Uniforms, face: &Face) {
    let get = |item| f64::from(face.profile.extra(item));
    let scar = face.scar.map(|ends| {
        let [[ax, ay, az], [bx, by, bz]] = ends;
        [ax, ay, az, 0.0011, bx, by, bz, 0.0]
    });
    let mut random = Randomizer::new(hash_seed(&format!("{}:tattoos", face.profile.seed())));
    let mut between = |low: f64, high: f64| low + (high - low) * random.next_f64();
    let places = [
        between(-0.5, 0.9),
        between(0.325, 0.375),
        between(-0.5, 0.9),
        between(0.325, 0.375),
    ];
    let casual = Casual::of(&face.profile);
    let [r, g, b] = casual.map_or([0.0; 3], |casual| shade(casual.color));
    let pattern = casual.map_or(0.0, |casual| f64::from(casual.pattern));
    let [x, y, z] = casual.map_or([0.0; 3], |casual| shade(casual.trim));
    let print = casual.map_or(0.0, |casual| casual.print as u8 as f64);
    look.set("uGarment", &[r, g, b, pattern])
        .set("uGarmentTrim", &[x, y, z, print]);
    look.set("uScar", &scar.unwrap_or([0.0; 8]))
        .set("uTattoos", &Extra::TATTOOS.map(get))
        .set("uTattooPlaces", &places)
        .set(
            "uWorn",
            &[
                get(Extra::TattooInk),
                get(Extra::Vitiligo),
                get(Extra::Lenses),
                f64::from(face.profile.seed() % 997),
            ],
        );
}

fn shade(color: Rgb) -> [f64; 3] {
    color.channels().map(|channel| f64::from(channel) / 255.0)
}

pub fn head_vertices(topology: &HeadTopology, face: &Face) -> Vec<MeshVertex> {
    (0..topology.vertex_count)
        .map(|vertex| {
            let ([crease, curvature], [lash, wet]) =
                (face.surface[vertex], topology.eye_masks[vertex]);
            MeshVertex {
                position: face.positions[vertex],
                normal: face.normals[vertex],
                uv: topology.uvs[vertex],
                fields: topology.fields[vertex],
                surface: [crease, curvature, lash, wet],
                template: topology.template[vertex],
                root: topology.thickness[vertex],
                facial_density: face.facial_density[vertex],
            }
        })
        .collect()
}

/// Static inputs shared by every face.
pub struct Loader<'a> {
    pub device: &'a wgpu::Device,
    pub topology: &'a HeadTopology,
    pub mesh_layout: &'a Arc<Layout>,
    pub hair_layout: &'a Arc<Layout>,
}

impl Loader<'_> {
    pub fn load(&self, face: &Face, figure: Option<(&Mesh, f64)>) -> FaceData {
        let body = figure.map(|(body, _)| body);
        let device = self.device;
        let appearance = &face.appearance;
        let count = self.topology.vertex_count as u32;
        let solid = |mesh: &Mesh| Solid::new(device, mesh);
        let bust = solid(body.unwrap_or(&face.bust.mesh));
        let bun = face.bun.as_ref().map(solid);
        // Earrings are of metal, too.
        let worn = [
            face.glasses.as_ref().map(|glasses| &glasses.frames),
            face.earrings.as_ref(),
        ];
        let frames = match worn {
            [Some(frames), Some(earrings)] => {
                let mut both = frames.clone();
                both.extend(earrings);
                Some(solid(&both))
            }
            [frames, earrings] => frames.or(earrings).map(solid),
        };
        let mut blocks = OcclusionBlocks {
            envelope: count,
            ..Default::default()
        };
        blocks.bust = count
            * if appearance.hair_style.is_some() {
                2
            } else {
                1
            };
        blocks.bun = blocks.bust + bust.vertex_count;
        blocks.frames = blocks.bun + bun.as_ref().map_or(0, |mesh| mesh.vertex_count);
        blocks.hat = blocks.frames + frames.as_ref().map_or(0, |mesh| mesh.vertex_count);
        let hat = face.hat.as_ref().map(|hat| solid(&hat.mesh));
        blocks.total = blocks.hat + hat.as_ref().map_or(0, |mesh| mesh.vertex_count);

        let strands = |mesh: &StrandMesh, pigment: &Pigment, style: StrandStyle| {
            (mesh.strand_count > 0).then(|| self.strands(mesh, pigment, style))
        };
        let rigs = &face.eyes.rigs;
        let varied = face.profile.variation().is_some();
        let dark = 1.0 - face.skin_regions.lightness.clamp(0.0, 1.0);
        let fill = if varied { 1.0 + 0.7 * dark } else { 1.0 };
        FaceData {
            head: vertex_buffer(device, &self.head(face)),
            envelope: appearance
                .hair_style
                .map(|_| vertex_buffer(device, &envelope(face))),
            bust_neighbors: Some(match body {
                Some(body) => neighbor_buffer(device, &beside(body)),
                None => neighbor_buffer(device, &bust_neighbors(face.bust.mesh.positions.len())),
            }),
            standing: figure.map(|(body, scale)| Standing::of(body, scale)),
            lenses: face.glasses.as_ref().map(|glasses| solid(&glasses.lenses)),
            lashes: solid(&face.eyes.lashes),
            tear_line: solid(&face.eyes.tear_line),
            hair: strands(
                &face.hair,
                &appearance.hair,
                StrandStyle {
                    tip_lightening: 0.45,
                    opacity: if varied { [0.86, 0.35] } else { [0.9, 0.35] },
                    min_pixels: 0.6,
                    block: blocks.envelope,
                    dither: if varied { 0.5 } else { 0.0 },
                    real: if varied { 1.0 } else { 0.0 },
                    surroundings: 1.0 / fill,
                    dye: appearance.dye.map(|(kind, dye)| {
                        let tied = appearance.hair_style.is_some_and(|style| style.is_tied());
                        (kind + 5 * u8::from(tied), dye)
                    }),
                },
            ),
            beard: strands(
                &face.beard,
                &appearance.beard,
                StrandStyle {
                    tip_lightening: 0.25,
                    opacity: [0.66, 0.3],
                    min_pixels: 0.5,
                    block: 0,
                    dither: if varied { 0.6 } else { 0.0 },
                    real: 0.0,
                    surroundings: 1.0,
                    dye: None,
                },
            ),
            brows: strands(
                &face.brows,
                &appearance.brow,
                StrandStyle {
                    tip_lightening: 0.12,
                    opacity: if varied { [0.62, 0.25] } else { [0.7, 0.3] },
                    min_pixels: 0.55,
                    block: 0,
                    dither: if varied { 0.22 } else { 0.0 },
                    real: if varied { 0.25 } else { 0.0 },
                    surroundings: 1.0,
                    dye: None,
                },
            ),
            look: {
                let mut look = self.look(face, figure.map_or(1.0, |(_, scale)| scale));
                look.set("uShoulders", &body.map_or([0.0; 4], shoulders));
                look
            },
            skin_hue: {
                let skin = living_skin(linear(appearance.skin), face.skin_regions.lightness);
                skin.map(|value| value / luminance(skin))
            },
            fill,
            exposure: if varied {
                1.0 + 0.42 * dark * dark
            } else {
                1.0
            },
            paper: paper(appearance.kit_primary),
            collar: [face.bust.collar_height, face.bust.collar_z],
            collar_turn: collar_turn(face),
            eye_apexes: [0, 1].map(|side| DVec3::from(rigs[side].apex)),
            seed: face.profile.seed(),
            varied,
            styled: face.profile.has_extras(),
            bust,
            bun,
            frames,
            hat,
            blocks,
        }
    }

    fn head(&self, face: &Face) -> Vec<MeshVertex> {
        head_vertices(self.topology, face)
    }

    fn strands(&self, mesh: &StrandMesh, pigment: &Pigment, style: StrandStyle) -> Strands {
        let base = linear(if style.real > 0.5 {
            living_hair(pigment.base)
        } else {
            pigment.base
        });
        // The sun bleaches the tips of light hair.
        let light = ((luminance(base) - 0.02) / 0.23).clamp(0.0, 1.0);
        let tips = style.tip_lightening * light * light * (3.0 - 2.0 * light);
        let mut look = Uniforms::new(self.hair_layout);
        let [r, g, b, kind] = style.dye.map_or([0.0; 4], |(kind, dye)| {
            let [r, g, b] = linear(dye);
            [r, g, b, kind.into()]
        });
        look.set("uHairDye", &[r, g, b, kind])
            .set("uHairPigment", &base)
            .set("uHairGrey", &linear(pigment.grey))
            .set(
                "uHairFibre",
                &[tips, pigment.grey_fraction, mesh.roughness, mesh.tip_fade],
            )
            .set("uHairCenter", &face_core::HEAD_CENTER)
            .set("uStrandReal", &[style.real])
            .set("uStrandDither", &[style.dither])
            .set("uSurroundings", &[style.surroundings])
            .set("uStrandOpacity", &style.opacity)
            .set("uStrandMinPixels", &[style.min_pixels])
            .set_int("uAoBase", &[style.block as i32]);
        let vertices: Vec<_> = mesh.vertices.iter().map(PackedStrand::from).collect();
        Strands {
            vertices: vertex_buffer(self.device, &vertices),
            indices: index_buffer(self.device, &mesh.indices),
            full: mesh.indices.len() as u32,
            reduced: mesh.reduced_indices as u32,
            occluders: mesh.occluder_indices as u32,
            look,
        }
    }

    /// Pattern, number and crest of the clothes.
    fn strip(&self, look: &mut Uniforms, face: &Face, scale: f64) {
        let strip = &face.appearance.strip;
        let cloth = |of: Rgb| cloth_color(shade(of));
        let with = |[r, g, b]: [f64; 3], last: f64| [r, g, b, last];
        let on = if face.profile.has_extras() { 1.0 } else { 0.0 };
        look.set(
            "uStrip",
            &[strip.design.into(), strip.sleeves.into(), scale, on],
        );
        let number = strip.number.map(|number| {
            let (tens, ones) = (number.value / 10, number.value % 10);
            // Ones are narrower.
            let narrow = [tens, ones].iter().filter(|&&digit| digit == 1).count();
            let apart = [0.935, 0.80, 0.66][narrow] / 2.0;
            let (tens, apart) = match tens {
                0 => (-1.0, 0.0),
                _ => (f64::from(tens), apart),
            };
            (number, [tens, ones.into(), apart, 1.0])
        });
        let ink = |number: &Number| {
            let on_patch = if number.patch.is_some() { 1.0 } else { 0.0 };
            with(cloth(number.color), on_patch)
        };
        look.set("uNumber", &number.map_or([0.0; 4], |(_, digits)| digits))
            .set(
                "uNumberInk",
                &number.map_or([0.0; 4], |(number, _)| ink(&number)),
            )
            .set(
                "uNumberPatch",
                &number
                    .and_then(|(number, _)| number.patch)
                    .map_or([0.0; 3], cloth),
            )
            .set(
                "uNumberSize",
                &number.map_or([0.0; 3], |(number, _)| {
                    number.heights.map(|height| f64::from(height) / 100.0)
                }),
            );
        let crest = strip.crest;
        look.set(
            "uCrest",
            &crest.map_or([0.0; 4], |crest| {
                let [outline, parts, symbol] =
                    [crest.outline, crest.parts, crest.symbol].map(f64::from);
                [outline, parts, symbol, crest.half_side()]
            }),
        )
        .set(
            "uCrestColors",
            crest
                .map_or([[0.0; 3]; 2], |crest| crest.colors.map(cloth))
                .as_flattened(),
        )
        .set(
            "uCrestInk",
            &crest.map_or([0.0; 3], |crest| cloth(crest.ink)),
        )
        .set(
            "uArmband",
            &strip
                .armband
                .map_or([0.0; 4], |band| with(cloth(band), 1.0)),
        );
    }

    /// `scale` has the meters for each unit of the clothes.
    fn look(&self, face: &Face, scale: f64) -> Uniforms {
        let topology = self.topology;
        let appearance = &face.appearance;
        let flag = |value: bool| if value { 1.0 } else { 0.0 };
        let mut look = Uniforms::new(self.mesh_layout);

        // Field ranges come in groups of four, padded to whole vectors.
        look.set("uFieldMin", &topology.field_ranges.map(|(low, _)| low))
            .set("uFieldMax", &topology.field_ranges.map(|(_, high)| high))
            .set("uRegionAnchors", topology.region_anchors.as_flattened());

        let regions = &face.skin_regions;
        let detail = &regions.detail;
        let darker = |color: [f64; 3]| linear(color).map(|value| value * 0.62);
        let (mut skin, mut lip) = (linear(appearance.skin), linear(appearance.lip));
        if detail.is_some() {
            skin = living_skin(skin, regions.lightness);
            lip = living_skin(lip, regions.lightness);
        }
        let cloth = |color| match detail {
            Some(_) => cloth_color(color),
            None => linear(color),
        };
        look.set("uSkin", &skin)
            .set("uLip", &lip)
            .set("uIris", &linear(appearance.iris))
            .set("uHair", &linear(appearance.hair.mean()))
            .set("uBeardRoot", &darker(appearance.beard.mean()))
            .set("uBrowRoot", &darker(appearance.brow.mean()))
            .set("uKitPrimary", &cloth(appearance.kit_primary))
            .set("uKitSecondary", &cloth(appearance.kit_secondary))
            .set("uKitHem", &cloth(shade(appearance.strip.hem)))
            .set("uKitRings", &cloth(shade(appearance.strip.rings)))
            .set(
                "uSkinRegions",
                &[
                    regions.redness,
                    regions.periorbital,
                    regions.beard_shadow,
                    regions.oiliness,
                ],
            )
            .set("uSkinLightness", &[regions.lightness])
            .set("uSkinMottleOffset", &regions.mottle_offset)
            .set(
                "uSkinDetail",
                &detail.map_or([0.0; 4], |d| [d.pores, d.blemishes, d.moles, d.veins]),
            )
            .set(
                "uSkinDetail2",
                &detail.map_or([0.0; 4], |d| {
                    let closed = 1.0 - face.expression.opening();
                    [d.age_spots, d.dark_circles, 1.0, closed]
                }),
            )
            .set(
                "uLidCrease",
                &detail.map_or([0.0; 4], |d| {
                    [d.lid.height * 0.001, d.lid.depth, d.lid.inner, d.lid.hood]
                }),
            )
            .set(
                "uFrame",
                &face.glasses.as_ref().map_or([0.0; 4], |glasses| {
                    let [r, g, b] = glasses.color;
                    [r, g, b, glasses.metal]
                }),
            )
            .set(
                "uFrameTips",
                &face
                    .glasses
                    .as_ref()
                    .map_or([0.0; 3], |glasses| glasses.tips),
            )
            .set(
                "uHat",
                &face.hat.as_ref().map_or([0.0; 4], |hat| {
                    let [r, g, b] = hat.color;
                    [r, g, b, hat.cloth as f64]
                }),
            )
            .set(
                "uHatRibbon",
                &[face.hat.as_ref().map_or(1.0, |hat| hat.ribbon)],
            )
            .set(
                "uSkinAge",
                &detail.map_or([0.0; 4], |_| {
                    let seed = face.profile.seed() / 2;
                    let female = match face.profile.presentation() {
                        Presentation::Masculine => 0.0,
                        Presentation::Feminine => 1.0,
                        Presentation::Neutral => f64::from(seed % 2),
                    };
                    let light = 6.0 + 6.0 * f64::from(seed / 2 % 2) + 3.0 * female;
                    // The pictures are of about 22, 45 and 70 years.
                    let age = (f64::from(face.profile.age()) - 22.0) / 24.0;
                    [light, 3.0 * female, age.clamp(0.0, 2.0), 0.65]
                }),
            )
            .set(
                "uSkinMicroAge",
                &crate::scan::micro_layers(f64::from(face.profile.age())),
            )
            .set(
                "uSkinPerson",
                &crate::scan::micro_person(
                    detail.and_then(|d| d.person),
                    f64::from(face.profile.age()),
                ),
            )
            .set(
                "uSkinScan",
                &detail.map_or([1.0, 0.0, 0.0, 0.0], |d| {
                    let side = if face.profile.seed().is_multiple_of(2) {
                        1.0
                    } else {
                        -1.0
                    };
                    let young = 1.0 - (f64::from(face.profile.age()) - 16.0) / 30.0;
                    let relief = 0.7 + 0.8 * d.pores - 0.25 * young.clamp(0.0, 1.0);
                    let relief = relief * (1.0 - 0.45 * face.profile.childhood().min(1.0));
                    [side, relief * 0.001, 0.75, 1.0]
                }),
            )
            .set(
                "uFlags",
                &[
                    flag(appearance.freckles),
                    flag(appearance.scar),
                    appearance.age_shading,
                    // How deep the middle of the upper lip dips.
                    0.25 + 0.5 * f64::from(face.profile.seed() / 2 % 101) / 100.0,
                ],
            )
            .set("uWrinkles", &face.wrinkles()[0])
            .set("uWrinklesAge", &face.wrinkles()[1])
            .set("uSkinOwn", &{
                let mut random =
                    Randomizer::new(hash_seed(&format!("{}:pores", face.profile.seed())));
                [1.0, 1.0, 64.0, 64.0].map(|size| random.next_f64() * size)
            })
            .set(
                "uFacialUnderlay",
                &[
                    face.underlay.beard_tint,
                    face.underlay.beard_follicles,
                    face.underlay.brow_tint,
                    0.0,
                ],
            )
            .set(
                "uCollarPlane",
                &[face.bust.collar_height, face.bust.collar_z],
            )
            .set("uCollarTurn", &collar_turn(face));

        self.strip(&mut look, face, scale);
        marks(&mut look, face);
        let (mut region, mut volume, mut softness, mut tint) = ([0.0; 4], [0.0; 4], 1.0, 0.0);
        let (mut shape, mut bare) = ([0.0; 4], 0.0);
        if let Some(style) = &appearance.hair_style {
            let pattern = match style.pattern {
                HairPattern::Plain | HairPattern::CenterPart => 0.0,
                HairPattern::Curly => 1.0,
                HairPattern::Braids => 2.0,
                HairPattern::Bun => 3.0,
                HairPattern::SidePart => 4.0,
            };
            region = [style.hairline, style.back, style.fade, style.thickness];
            volume = [style.top, style.texture, pattern, 1.0];
            let [temples, middle, sideburn] = style.hairline_personality();
            shape = [temples, middle, sideburn, style.strip()];
            bare = style.bare_crown();
            softness = style.hairline_softness();
            tint = style.scalp_tint();
        } else if face.profile.variation().is_some() {
            // Some shaved their head this morning, others days ago. With the
            // years less hair grows on top.
            let mut random = Randomizer::new(hash_seed(&format!("{}:shaved", face.profile.seed())));
            let age = f64::from(face.profile.age());
            tint = 0.45 + 0.65 * random.next_f64();
            bare = ((age - 24.0) / 34.0).clamp(0.0, 1.0) * (0.2 + 0.8 * random.next_f64());
            shape = [
                4.0 + 8.0 * random.next_f64(),
                3.0 * random.next_f64(),
                0.0,
                0.0,
            ];
        }
        let part = face.part.map_or([0.0; 3], |part| {
            let kind = match part.kind {
                Parting::None => 0.0,
                Parting::Side => 1.0,
                Parting::Center | Parting::Natural => 2.0,
            };
            [kind, part.x0, part.slope]
        });
        look.set("uHairStyle", &region)
            .set("uHairStyle2", &volume)
            .set("uHairlineShape", &shape)
            .set("uBareCrown", &[bare])
            .set("uHairlineSoftness", &[softness])
            .set("uHairPart", &[part[0], part[1], part[2], tint]);

        let average = |points: &[usize]| {
            [0, 1, 2].map(|axis| {
                let sum: f64 = points.iter().map(|&k| face.landmarks[k][axis]).sum();
                sum / points.len() as f64
            })
        };
        let anchors: [&[usize]; 9] = [
            &[19, 24],
            &[36],
            &[45],
            &[40, 41],
            &[46, 47],
            &[31],
            &[35],
            &[48],
            &[54],
        ];
        look.set("uAgeAnchors", anchors.map(average).as_flattened());

        let eyes = &face.eyes;
        let rigs = |read: &dyn Fn(&EyeRig) -> Vec<f64>| -> Vec<f64> {
            eyes.rigs.iter().flat_map(read).collect()
        };
        let with = |point: [f64; 3], w: f64| [point.as_slice(), &[w]].concat();
        let iris = &eyes.iris;
        look.set(
            "uEyeCenters",
            &rigs(&|eye| with(eye.ball.center, eye.ball.radius)),
        )
        .set("uEyeAxes", &rigs(&|eye| with(eye.axis, 0.0)))
        .set("uEyeUps", &rigs(&|eye| eye.up.to_vec()))
        .set("uIrisCenters", &rigs(&|eye| eye.iris_center.to_vec()))
        .set(
            "uIrisNormals",
            &rigs(&|eye| with(eye.iris_normal, eye.iris_radius)),
        )
        .set(
            "uCorneas",
            &rigs(&|eye| with(eye.cornea.center, eye.cornea.radius)),
        )
        .set("uInnerCanthi", &rigs(&|eye| eye.inner_corner.to_vec()))
        .set(
            "uLidContact",
            &rigs(&|eye| {
                const { assert!(CONTACT_SAMPLES == 32) };
                eye.lid_contact.iter().map(|&angle| angle.into()).collect()
            }),
        )
        .set(
            "uIrisDetail",
            &[
                iris.pupil,
                iris.collarette,
                iris.fiber_contrast,
                iris.crypts,
            ],
        )
        .set(
            "uIrisDetail2",
            &[
                iris.limbal_ring,
                iris.central_tint,
                iris.vessels,
                iris_pattern(
                    iris.offset[1],
                    linear(face.appearance.iris),
                    face.profile.has_extras(),
                ),
            ],
        )
        .set("uIrisOffset", &iris.offset)
        .set("uLashRoot", &linear(eyes.lash_root))
        .set("uLashTip", &linear(eyes.lash_tip));
        look
    }
}

/// Which photographed iris (row of `irises.png`) suits a color: the first
/// three are light, the last two have the deep openings of dark ones.
///
/// Faces without extras keep the parts of two rows that they always had.
fn iris_pattern(draw: f64, color: [f64; 3], more: bool) -> f64 {
    let light = luminance(color) > 0.1;
    if more {
        // From the fourth on, rows of `irises-more.png`.
        let rows = if light { [0, 1, 2, 4] } else { [2, 3, 5, 6] };
        return f64::from(rows[draw as usize % rows.len()]);
    }
    if light { draw % 3.0 } else { 2.0 + draw % 2.0 }
}

/// Top of the shoulders of a garment, see `uShoulders`.
fn shoulders(body: &Mesh) -> [f64; 4] {
    // The highest point of every centimeter from the neck to the arm.
    const MANY: usize = 10;
    let mut top = [[f64::INFINITY, 0.0, 0.0]; MANY];
    let worn = body.surface.iter().zip(&body.uvs).zip(&body.colors);
    for ((&[material, height, _, front], &[along, _]), &[aside, ..]) in worn {
        let x = f64::from(aside.abs()) - 0.07;
        let down = -f64::from(height);
        let top_part = (12.0..18.0).contains(&material) && along < 0.0 && down.abs() < 0.1;
        if top_part && (0.0..0.01 * MANY as f64).contains(&x) {
            let top = &mut top[(x * 100.0) as usize];
            if down < top[0] {
                *top = [down, x, front.into()];
            }
        }
    }
    let top: Vec<_> = top.into_iter().filter(|top| top[0].is_finite()).collect();
    if top.len() < 4 {
        return [0.0; 4];
    }
    // Least squares.
    let mean = |of: &dyn Fn(&[f64; 3]) -> f64| top.iter().map(of).sum::<f64>() / top.len() as f64;
    let (x, y) = (mean(&|at| at[1]), mean(&|at| at[0]));
    let steep = mean(&|at| (at[1] - x) * (at[0] - y)) / mean(&|at| (at[1] - x).powi(2)).max(1e-9);
    [y - steep * x, steep, mean(&|at| at[2]), 0.0]
}

fn collar_turn(face: &Face) -> [f64; 4] {
    let (sin, cos) = face.bust.turn.sin_cos();
    [sin, cos, face.bust.axis[0], face.bust.axis[1]]
}

fn envelope(face: &Face) -> Vec<MeshVertex> {
    face.envelope_positions
        .iter()
        .zip(&face.envelope_normals)
        .map(|(&position, &normal)| MeshVertex {
            position,
            normal,
            ..Default::default()
        })
        .collect()
}

/// Up to [`NEIGHBORS`] vertices beside every vertex of a mesh.
fn beside(mesh: &Mesh) -> Vec<[i32; NEIGHBORS]> {
    let mut result = vec![[-1; NEIGHBORS]; mesh.positions.len()];
    for &[a, b, c] in mesh.indices.as_chunks::<3>().0 {
        for (from, to) in [(a, b), (b, c), (c, a), (b, a), (c, b), (a, c)] {
            let row = &mut result[from as usize];
            if let Some(place) = row.iter().position(|&n| n == -1 || n == to as i32) {
                row[place] = to as i32;
            }
        }
    }
    result
}

pub fn neighbor_buffer(device: &wgpu::Device, neighbors: &[[i32; NEIGHBORS]]) -> wgpu::Buffer {
    vertex_buffer(device, neighbors)
}
