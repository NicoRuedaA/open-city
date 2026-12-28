//! Presentación de la destrucción (Nico, 2026-12-20): fragmentos con el
//! color de la fachada que rompen y bordes irregulares, polvo al
//! desprenderse/caer/impactar, crujido previo al colapso, montículo
//! asentado, marca de quemado y grietas en lo que queda en pie.
//!
//! Todo es presentación: observa `city_stream`/`city_physics` sin tocar el
//! estado autoritativo. Mallas y materiales se reutilizan (plantillas de
//! fragmento por variante+color, materiales de polvo por color+alfa), y el
//! número de partículas vivas tiene techo.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::pbr::Material;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use city_stream::{
    Collapsing, Crumb, DamageMark, Debris, ParcelOf, RubbleHit, RubbleMound, Shard, StructActive, StructMesh, ShardKind,
};
use crate::rubble::{RubbleMaterial, Surface};
use std::collections::HashMap;

/// Partículas vivas a la vez, como mucho.
#[derive(Resource, Debug, Clone)]
pub struct FxLimits {
    /// Bocanadas de humo y polvo.
    pub max_puffs: usize,
    /// Bocanadas grandes de la nube de derrumbe (aparte de las anteriores).
    pub max_cloud: usize,
    /// Cascotes diminutos, solo visuales.
    pub max_crumbs: usize,
}

impl Default for FxLimits {
    fn default() -> Self {
        Self { max_puffs: 340, max_cloud: 80, max_crumbs: 600 }
    }
}

/// Partícula blanda (polvo, humo o fogonazo): billboard con textura radial
/// suave. La crea quien sea (arma, escombros, montículo) y la anima este
/// módulo; `color` sRGB, `alpha` inicial, `size` diámetro inicial (m).
#[derive(Component, Debug, Clone, Copy)]
pub struct Puff {
    pub vel: Vec3,
    pub size: f32,
    pub grow: f32,
    pub life: f32,
    pub color: [f32; 3],
    pub alpha: f32,
    /// Frenado exponencial (1/s) y empuje vertical (m/s², humo que sube).
    pub drag: f32,
    pub rise: f32,
    /// Retardo antes de aparecer (s): la bola de humo no nace de golpe.
    pub delay: f32,
    /// Giro del billboard (rad/s) y semilla: variante de textura y ángulo
    /// inicial, para que no se vean discos idénticos repetidos.
    pub spin: f32,
    pub seed: u32,
    /// Fuego/fogonazo: mezcla aditiva, brilla sobre la fachada clara.
    pub additive: bool,
    /// Bocanada fina: se ve también de cerca. Las demás se apagan a 5 m de la cámara para no taparla.
    pub thin: bool,
    /// Exponente de salida del alfa: bajo = humo que aguanta y luego se va.
    pub fade_exp: f32,
    age: f32,
}

impl Puff {
    pub fn new(vel: Vec3, size: f32, grow: f32, life: f32, color: [f32; 3], alpha: f32) -> Self {
        Self {
            vel, size, grow, life, color, alpha,
            drag: 1.6, rise: 0.0, delay: 0.0, spin: 0.0, seed: 0,
            additive: false, thin: false, fade_exp: 1.35, age: 0.0,
        }
    }
    /// Ya formada: sin la entrada gradual, que a cámara lenta se hace eterna.
    pub fn formed(self) -> Self {
        Self { age: self.life / 7.0, ..self }
    }
    pub fn dust(pos: Vec3, vel: Vec3, size: f32, tint: [f32; 3]) -> (Self, Transform) {
        // Polvo de obra: gris cálido teñido por el material que rompe.
        let grey = (tint[0] + tint[1] + tint[2]) / 3.0;
        let tint = mix([grey; 3], tint, 0.45);
        let color = [
            tint[0] * 0.45 + 0.40,
            tint[1] * 0.45 + 0.375,
            tint[2] * 0.45 + 0.345,
        ];
        let seed = ((pos.x * 73.0) as i32 ^ (pos.z * 149.0) as i32 ^ (pos.y * 31.0) as i32) as u32;
        (
            Self {
                drag: 1.1,
                rise: 0.25,
                seed,
                spin: ((seed % 100) as f32 / 100.0 - 0.5) * 0.7,
                fade_exp: 1.1,
                ..Self::new(vel, size, size * 1.7, 1.9, color, 0.5)
            },
            Transform::from_translation(pos),
        )
    }
}

/// Material de humo, polvo y fuego (`puff.wesl`).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct PuffMaterial {
    #[uniform(0)]
    pub color: LinearRgba,
    /// Fundido con el fondo (m), fundido con la cámara (m), 1 = lo ilumina
    /// la escena, 1 = aditivo.
    #[uniform(0)]
    pub params: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub texture: Handle<Image>,
}

impl Material for PuffMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/puff.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.params.w > 0.5 { AlphaMode::Add } else { AlphaMode::Blend }
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        // El anillo de polvo del suelo se ve también desde abajo.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Bocanada de la nube que levanta un derrumbe: avanza a ras de suelo.
#[derive(Component)]
pub struct DustCloud;

/// Marca de quemado: disco oscuro irregular sobre una superficie. El
/// transform de la entidad fija posición y orientación (+Z = normal).
#[derive(Component, Debug, Clone, Copy)]
pub struct Scorch {
    pub radius_m: f32,
    pub seed: u32,
    pub strength: f32,
    /// Color sRGB: quemado casi negro o polvo asentado gris parduzco.
    pub color: [f32; 3],
}

/// Grietas radiales sobre un nodo dañado que sigue en pie. El transform fija
/// el centro y la orientación (+Z = normal de la fachada); lleva además
/// [`DamageMark`] para desaparecer si el nodo acaba colapsando.
#[derive(Component, Debug, Clone, Copy)]
pub struct Cracks {
    pub radius_m: f32,
    pub seed: u32,
}

/// Onda de choque por el suelo: anillo de polvo que se expande y se apaga
/// en menos de un segundo. El transform fija el centro (ya girado plano).
#[derive(Component, Debug, Clone, Copy)]
pub struct Shockwave {
    pub delay: f32,
    pub life: f32,
    pub max_radius: f32,
    pub alpha: f32,
    pub color: [f32; 3],
    age: f32,
}

impl Shockwave {
    pub fn new(delay: f32, life: f32, max_radius: f32, alpha: f32, color: [f32; 3]) -> Self {
        Self { delay, life, max_radius, alpha, color, age: 0.0 }
    }
}

/// Primer tipo de bocanada fina.
const THIN_KIND: u8 = 16;

/// Recursos gráficos compartidos del FX, creados a la primera necesidad.
#[derive(Resource, Default)]
pub struct FxAssets {
    quad: Option<Handle<Mesh>>,
    /// Cuatro variantes de grumo: sin esto cada bocanada es el mismo disco.
    puff_textures: [Option<Handle<Image>>; 4],
    scorch_texture: Option<Handle<Image>>,
    ring_texture: Option<Handle<Image>>,
    /// Materiales de partícula por (color, alfa en pasos, tipo): tipo
    /// 0-3 variante normal, 4 quemado, 8-11 variante aditiva, 12 anillo, 16-19 fina ([`THIN_KIND`]).
    puff_materials: HashMap<([u8; 3], u8, u8), Handle<PuffMaterial>>,
    scorch_materials: HashMap<([u8; 3], u8), Handle<StandardMaterial>>,
    /// Material común de escombros y bordes rotos; vacío si no hay gráfica.
    pub chunk_material: Handle<RubbleMaterial>,
    /// Cristales rotos: se ve a través.
    pub glass_material: Handle<StandardMaterial>,
    /// Hoja y ramita, y sus colores.
    leaf: Option<([Handle<Mesh>; 2], Vec<Handle<StandardMaterial>>)>,
    /// Plantillas de fragmento por (variante, color cuantizado).
    chunk_meshes: HashMap<(u8, [u8; 3]), Handle<Mesh>>,
    crack_material: Option<Handle<StandardMaterial>>,
}

fn quantize(c: [f32; 3]) -> [u8; 3] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Ruido suave de varias escalas en [0, 1].
fn cloud_noise(mut p: Vec2) -> f32 {
    let cell = |c: Vec2| {
        let h = (c.x * 127.1 + c.y * 311.7).sin() * 43_758.547;
        h - h.floor()
    };
    let (mut sum, mut amp, mut total) = (0.0, 0.5, 0.0);
    for _ in 0..5 {
        let (c, f) = (p.floor(), p - p.floor());
        let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
        let row = |y: f32| cell(c + Vec2::new(0.0, y)).lerp(cell(c + Vec2::new(1.0, y)), f.x);
        sum += amp * row(0.0).lerp(row(1.0), f.y);
        total += amp;
        amp *= 0.55;
        p = p * 2.03 + Vec2::new(17.3, 9.1);
    }
    sum / total
}

/// Chapa quemada: hollín, ceniza clara y óxido a manchas.
pub fn burnt_metal(images: &mut Assets<Image>) -> StandardMaterial {
    const N: u32 = 256;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            // Se mezcla consigo misma en el borde para poder repetirla.
            let p = Vec2::new(x as f32, y as f32) / N as f32;
            let tiled = |f: f32, o: f32| {
                let n = |q: Vec2| cloud_noise(q * f + o);
                let (a, b) = (n(p).lerp(n(p - Vec2::X), p.x), n(p - Vec2::Y).lerp(n(p - Vec2::ONE), p.x));
                a.lerp(b, p.y)
            };
            let (rust, ash) = (smooth(0.50, 0.64, tiled(3.0, 7.0)), smooth(0.56, 0.68, tiled(5.0, 31.0)));
            let grain = 0.8 + 0.4 * tiled(19.0, 3.0);
            let c = mix(mix([0.075, 0.068, 0.064], [0.36, 0.17, 0.085], rust * 0.85), [0.42, 0.40, 0.38], ash * 0.7);
            data.extend(c.map(|v| (v * grain * 255.0).min(255.0) as u8));
            data.push(255);
        }
    }
    let mut image = Image::new(
        Extent3d { width: N, height: N, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        ..bevy::image::ImageSamplerDescriptor::linear()
    });
    StandardMaterial { base_color_texture: Some(images.add(image)), perceptual_roughness: 0.88, metallic: 0.3, cull_mode: None, double_sided: true, ..default() }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Bocanada: grumos de nube que se comen el borde del disco, con zonas más
/// claras y más oscuras para que tenga volumen.
fn radial_texture(images: &mut Assets<Image>, variant: u8, scorch: bool) -> Handle<Image> {
    const N: u32 = 256;
    let seed = Vec2::new(variant as f32 * 23.7 + 3.1, variant as f32 * 11.9 + if scorch { 57.0 } else { 0.0 });
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let r = d.length();
            let n = cloud_noise(d * 2.6 + seed);
            let fine = cloud_noise(d * 6.5 + seed * 1.7);
            let body = 1.0 - r - (0.62 - n) * 0.85 * (0.35 + r);
            let edge = (body * if scorch { 1.6 } else { 2.3 }).clamp(0.0, 1.0);
            // Nunca toca el canto del cuadrado.
            let rim = ((1.0 - r) * 6.0).clamp(0.0, 1.0);
            let a = edge * edge * (3.0 - 2.0 * edge) * rim * if scorch { 0.75 + 0.25 * fine } else { 1.0 };
            let shade = if scorch { 255 } else { ((0.62 + 0.55 * (n * 0.6 + fine * 0.4)).min(1.0) * 255.0) as u8 };
            data.extend_from_slice(&[shade, shade, shade, (a * 255.0) as u8]);
        }
    }
    images.add(Image::new(
        Extent3d { width: N, height: N, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

fn ring_texture(images: &mut Assets<Image>) -> Handle<Image> {
    // Anillo de polvo de la onda: alfa con pico en r≈0,8 y grumo angular.
    const N: u32 = 256;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = ((x as f32 + 0.5) / N as f32 * 2.0 - 1.0, (y as f32 + 0.5) / N as f32 * 2.0 - 1.0);
            let r = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx);
            let blotch = 0.82 + 0.18 * (ang * 7.0 + 1.1).sin() + 0.10 * (ang * 13.0).sin();
            let band = (-((r - 0.80) / 0.15).powi(2)).exp();
            let a = (band * blotch).clamp(0.0, 1.0);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    images.add(Image::new(
        Extent3d { width: N, height: N, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

impl FxAssets {
    /// Dibuja humo, anillo y quemadura al arrancar: hacerlo en la primera
    /// explosión costaba un tirón de 0,1 s.
    pub fn prepare(&mut self, images: &mut Assets<Image>) {
        for (v, slot) in self.puff_textures.iter_mut().enumerate() {
            slot.get_or_insert_with(|| radial_texture(images, v as u8, false));
        }
        self.scorch_texture.get_or_insert_with(|| radial_texture(images, 0, true));
        self.ring_texture.get_or_insert_with(|| ring_texture(images));
    }

    /// Material de partícula por color, opacidad y tipo (0-3 humo, 8-11
    /// fuego, 12 anillo de polvo del suelo).
    fn puff_material(
        &mut self,
        materials: &mut Assets<PuffMaterial>,
        images: &mut Assets<Image>,
        color: [f32; 3],
        alpha: f32,
        kind: u8,
    ) -> Handle<PuffMaterial> {
        let step = (alpha.clamp(0.0, 1.0) * 32.0).round() as u8;
        let key = (quantize(color), step, kind);
        if let Some(h) = self.puff_materials.get(&key) {
            return h.clone();
        }
        let texture = if kind == 12 {
            self.ring_texture.get_or_insert_with(|| ring_texture(images)).clone()
        } else {
            let v = (kind % 4) as usize;
            self.puff_textures[v]
                .get_or_insert_with(|| radial_texture(images, v as u8, false))
                .clone()
        };
        let fire = (8..12).contains(&kind);
        // Lo naranja vivo (bola de fuego sin sumar) también brilla solo.
        let hot = fire || color[0] - color[2] > 0.5;
        let h = materials.add(PuffMaterial {
            color: Color::srgba(color[0], color[1], color[2], step as f32 / 32.0).into(),
            params: Vec4::new(
                if kind == 12 { 0.10 } else if hot { 0.35 } else { 0.9 },
                if hot || kind == 12 { 0.0 } else if kind >= THIN_KIND { 1.8 } else { 5.0 },
                if hot { 0.0 } else { 1.0 },
                if fire { 1.0 } else { 0.0 },
            ),
            texture,
        });
        self.puff_materials.insert(key, h.clone());
        h
    }

    /// Marca pegada al suelo o a la pared: recibe la luz de la escena.
    fn scorch_material(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        images: &mut Assets<Image>,
        color: [f32; 3],
        alpha: f32,
    ) -> Handle<StandardMaterial> {
        let step = (alpha.clamp(0.0, 1.0) * 32.0).round() as u8;
        let texture = self.scorch_texture.get_or_insert_with(|| radial_texture(images, 0, true)).clone();
        self.scorch_materials
            .entry((quantize(color), step))
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: Color::srgba(color[0], color[1], color[2], step as f32 / 32.0),
                    base_color_texture: Some(texture),
                    alpha_mode: AlphaMode::Blend,
                    perceptual_roughness: 1.0,
                    reflectance: 0.05,
                    cull_mode: None,
                    depth_bias: 2.0,
                    ..default()
                })
            })
            .clone()
    }

    fn quad(&mut self, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.quad
            .get_or_insert_with(|| meshes.add(Rectangle::new(1.0, 1.0)))
            .clone()
    }

    fn chunk(&mut self, meshes: &mut Assets<Mesh>, variant: u8, color: [f32; 3]) -> (Handle<Mesh>, Handle<RubbleMaterial>) {
        let key = (variant % 24, quantize(color));
        let mesh = self
            .chunk_meshes
            .entry(key)
            .or_insert_with(|| meshes.add(chunk_mesh(key.0, color)))
            .clone();
        (mesh, self.chunk_material.clone())
    }
}

/// RNG determinista (xorshift32), igual que en `city_physics::debris`.
pub(crate) struct Rng(pub u32);
impl Rng {
    fn next(&mut self) -> u32 {
        let mut x = if self.0 == 0 { 0x9e37_79b9 } else { self.0 };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    pub(crate) fn f32(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1 << 24) as f32
    }
    pub(crate) fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
}

/// Color del vértice; el alfa lleva la capa del material.
fn srgb_to_linear(c: [f32; 3], of: Surface) -> [f32; 4] {
    let l = Color::srgb(c[0], c[1], c[2]).to_linear();
    [l.red, l.green, l.blue, of as u8 as f32]
}

/// Dónde empieza la textura de un trozo, según su semilla.
fn shift(seed: u32) -> Vec2 {
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9) | 1);
    Vec2::new(rng.f32(), rng.f32())
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Fragmento irregular de tamaño unidad: caja con vértices desplazados y una
/// esquina desportillada. La cara +Z lleva el color de la primitiva de
/// origen (fachada/persiana/balcón); las demás, color de fractura (mortero
/// pálido teñido) y la trasera tono de interior.
fn chunk_mesh(variant: u8, color: [f32; 3]) -> Mesh {
    // La plantilla mide 1 m y luego se encoge: la textura, para un trozo medio.
    let mut buf = MeshBuf { zoom: 0.3, ..default() };
    buf.add_chunk(variant, color, &Transform::IDENTITY);
    buf.into_mesh(RenderAssetUsages::default())
}

/// Lo que mide la textura de los escombros.
const GRAIN_M: f32 = 1.4;

/// Cuerpo macizo de unos paneles que caen: las capas del edificio son hojas
/// sin grueso y, sueltas en el aire, se veían como planos.
pub fn slab_mesh(panels: &[(Transform, Vec3)]) -> Mesh {
    let mut buf = MeshBuf::default();
    for (i, (tf, size)) in panels.iter().enumerate() {
        let (turn, dims) = crate::jagged::panel_frame(*size);
        let h = dims.truncate() / 2.0 * 0.97;
        let side = if city_stream::is_concrete(size.to_array()) { city_stream::CONCRETE } else { city_stream::BRICK };
        let shard = Shard {
            outline: [-h, Vec2::new(h.x, -h.y), h, Vec2::new(-h.x, h.y)].map(|p| p.to_array()).to_vec(),
            thick: (dims.z - 0.05).max(0.05),
            front: side,
            back: side,
            side, kind: ShardKind::Wall };
        buf.add_shard(&shard, &Transform { rotation: tf.rotation * turn, ..*tf }, i as u32 * 71 + 5);
    }
    buf.into_mesh(RenderAssetUsages::RENDER_WORLD)
}

/// Hoja o ramita suelta de un seto roto: cae revoloteando y se queda un rato
/// en el suelo.
#[derive(Component, Debug, Clone, Copy)]
pub struct Leaf {
    pub vel: Vec3,
    pub size: f32,
    pub twig: bool,
    pub seed: u32,
    pub age: f32,
}

/// Hojas a la vez, como mucho.
const MAX_LEAVES: usize = 900;

pub fn add_leaf_visuals(
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    q: Query<(Entity, &Leaf), Added<Leaf>>,
) {
    if q.is_empty() {
        return;
    }
    let (shapes, colors) = fx.leaf.get_or_insert_with(|| {
        // Dos hojas cruzadas, dobladas por el nervio.
        let mut buf = MeshBuf::default();
        for turn in [0.0f32, 1.9] {
            let tf = Transform::from_rotation(Quat::from_rotation_y(turn));
            let (stem, tip) = (Vec3::ZERO, Vec3::new(1.0, 0.10, 0.0));
            for side in [-1.0f32, 1.0] {
                let edge = Vec3::new(0.48, 0.16, 0.30 * side);
                let t = if side > 0.0 { [stem, edge, tip] } else { [stem, tip, edge] };
                buf.tri(&tf, t, [1.0; 3]);
            }
        }
        let leaf = meshes.add(buf.into_mesh(RenderAssetUsages::RENDER_WORLD));
        let twig = meshes.add(Cuboid::new(1.6, 0.07, 0.07));
        let mut color = |r, g, b| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(r, g, b),
                perceptual_roughness: 0.8,
                cull_mode: None,
                double_sided: true,
                ..default()
            })
        };
        ([leaf, twig], [(0.22, 0.36, 0.12), (0.30, 0.44, 0.16), (0.16, 0.28, 0.10), (0.42, 0.50, 0.24), (0.30, 0.21, 0.13)].map(|(r, g, b)| color(r, g, b)).to_vec())
    });
    for (e, l) in &q {
        let mat = if l.twig { 4 } else { l.seed as usize % 4 };
        commands.entity(e).insert((Mesh3d(shapes[usize::from(l.twig)].clone()), MeshMaterial3d(colors[mat].clone()), bevy::light::NotShadowCaster));
    }
}

/// Altura del suelo bajo las bocanadas ([`crate::PuffPlugin`]).
#[derive(Resource, Clone, Copy)]
pub struct PuffGround(pub fn(Vec3) -> f32);

/// Altura del suelo de la calle bajo `p`.
pub(crate) fn ground(p: Vec3) -> f32 {
    city_proto::city::current().ground_near(p.x, p.y, p.z)
}

/// Giro para tumbar sobre la cuesta algo hecho para un suelo llano.
fn tilt(p: Vec3) -> Quat {
    let [east, south] = city_proto::city::current().slope_near(p.x, p.y, p.z);
    Quat::from_rotation_arc(Vec3::Y, Vec3::new(-east, 1.0, -south).normalize())
}

/// Punto del suelo de la calle.
pub(crate) fn on_ground(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, city_proto::city::ground(x, z), z)
}

pub fn step_leaves(time: Res<Time>, mut commands: Commands, cam: Query<&GlobalTransform, With<Camera3d>>, mut q: Query<(Entity, &mut Leaf, &mut Transform)>) {
    let dt = time.delta_secs();
    let eye = cam.iter().next().map(|c| c.translation());
    let extra = q.iter().count().saturating_sub(MAX_LEAVES);
    for (i, (e, mut l, mut t)) in q.iter_mut().enumerate() {
        l.age += dt;
        let life = 9.0 + (l.seed % 70) as f32 / 10.0;
        if l.age > life || i < extra {
            commands.entity(e).despawn();
            continue;
        }
        // Pegada a la cámara taparía media pantalla: encoge hasta desaparecer.
        let near = eye.map_or(1.0, |e| ((e.distance(t.translation) - 1.5) / 3.5).clamp(0.0, 1.0));
        t.scale = Vec3::splat(l.size * near * ((life - l.age) / 1.5).clamp(0.02, 1.0));
        if t.translation.y <= ground(t.translation) + 0.03 && l.vel.y <= 0.0 {
            continue;
        }
        l.vel.y -= 9.81 * dt;
        let drag: f32 = if l.twig { 0.5 } else { 3.6 };
        l.vel *= (-drag * dt).exp();
        let phase = l.age * 6.0 + l.seed as f32;
        let sway = if l.twig { Vec3::ZERO } else { Vec3::new(phase.sin(), 0.0, (phase * 0.8).cos()) * 0.5 };
        t.translation += (l.vel + sway) * dt;
        let k = l.vel.length().min(5.0) * dt;
        t.rotation = (Quat::from_scaled_axis(Vec3::new(1.3, 2.1, 0.9) * k) * t.rotation).normalize();
        let floor = ground(t.translation) + 0.03;
        if t.translation.y < floor {
            t.translation.y = floor;
            l.vel = Vec3::ZERO;
            // Tumbada en el suelo.
            t.rotation = Quat::from_rotation_y(phase);
        }
    }
}

/// Cristal suelto: el tono y la transparencia van en cada vértice, ya
/// multiplicados. Refleja menos que una luna entera: tirado en el suelo de un
/// local reflejaría el cielo, que allí no se ve.
pub fn broken_glass() -> StandardMaterial {
    StandardMaterial { alpha_mode: AlphaMode::Premultiplied, perceptual_roughness: 0.12, reflectance: 0.2, ..default() }
}

/// Vértices de varias piezas para una sola malla.
pub(crate) struct MeshBuf {
    /// De qué son las caras que se añadan a partir de ahora.
    pub(crate) of: Surface,
    /// Metros de textura por metro de pieza.
    zoom: f32,
    /// Corre la textura para que dos trozos no enseñen el mismo dibujo.
    shift: Vec2,
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Default for MeshBuf {
    fn default() -> Self {
        Self { of: Surface::Plain, zoom: 1.0, shift: Vec2::ZERO, pos: vec![], nor: vec![], col: vec![], uv: vec![], idx: vec![] }
    }
}

impl MeshBuf {
    /// Añade un vértice de una pieza colocada con `tf`. La normal se divide
    /// por la escala para que siga siendo perpendicular a la cara.
    fn vertex(&mut self, tf: &Transform, p: Vec3, n: Vec3, c: [f32; 4]) {
        self.pos.push(tf.transform_point(p).to_array());
        self.nor.push((tf.rotation * (n / tf.scale)).normalize_or_zero().to_array());
        self.col.push(c);
        // Textura proyectada por la cara que más se ve, en metros.
        let (q, m) = (p * tf.scale, n.abs());
        let uv = if m.x > m.y && m.x > m.z { q.zy() } else if m.y > m.z { q.xz() } else { q.xy() };
        self.uv.push((uv * self.zoom / GRAIN_M + self.shift).to_array());
    }

    pub(crate) fn into_mesh(self, usage: RenderAssetUsages) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, usage);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        mesh.insert_indices(Indices::U32(self.idx));
        mesh
    }

    /// Caja que lo encierra todo: hay que darla aparte, porque la malla no
    /// se guarda en memoria.
    pub(crate) fn bounds(&self) -> Aabb {
        Aabb::enclosing(self.pos.iter().map(|p| Vec3::from_array(*p))).unwrap_or_default()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    /// Triángulo con su propia normal: caras planas, sin suavizar.
    pub(crate) fn tri(&mut self, tf: &Transform, p: [Vec3; 3], c: [f32; 3]) {
        self.tri_raw(tf, p, srgb_to_linear(c.map(|x| x.clamp(0.0, 1.0)), self.of));
    }

    /// Lo mismo con el color tal cual va en el vértice.
    fn tri_raw(&mut self, tf: &Transform, p: [Vec3; 3], c: [f32; 4]) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let base = self.pos.len() as u32;
        for v in p {
            self.vertex(tf, v, n, c);
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// Trozo de muro: cara de fuera, cara de dentro y canto de ladrillo u
    /// hormigón quebrado a media altura (nada de cortes lisos).
    pub(crate) fn add_shard(&mut self, s: &Shard, tf: &Transform, seed: u32) {
        if s.kind == ShardKind::Rock {
            return self.add_rock(s, tf, seed);
        }
        if s.kind == ShardKind::Glass {
            return self.add_glass(s, tf);
        }
        self.shift = shift(seed);
        let core = Surface::core(s.side);
        // Si la cara es del color del interior, es que ya estaba roto.
        let skin = |c: [f32; 3]| if c == s.side { core } else { Surface::Plaster };
        let (front, back, side) = match s.kind {
            ShardKind::Roof => (Surface::Tile, Surface::Board, Surface::Concrete),
            ShardKind::Masonry => (Surface::Rock, Surface::Plaster, Surface::Rock),
            ShardKind::Metal => (Surface::Plain, Surface::Plain, Surface::Plain),
            _ => (skin(s.front), skin(s.back), core),
        };
        let mut rng = Rng(seed ^ 0x5a4d);
        let n = s.outline.len();
        let half = s.thick / 2.0;
        let shrink = rng.range(0.90, 0.99);
        let ring: Vec<[Vec3; 3]> = s
            .outline
            .iter()
            .map(|p| {
                let p = Vec2::from_array(*p);
                [
                    (p * 0.985).extend(half),
                    (p * rng.range(0.88, 1.0)).extend(half * rng.range(-0.45, 0.45)),
                    (p * shrink).extend(-half),
                ]
            })
            .collect();
        for k in 1..n - 1 {
            self.of = front;
            self.tri(tf, [ring[0][0], ring[k][0], ring[k + 1][0]], s.front);
            self.of = back;
            self.tri(tf, [ring[0][2], ring[k + 1][2], ring[k][2]], s.back);
        }
        self.of = side;
        for k in 0..n {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            for l in 0..2 {
                let shade = 0.78 + 0.36 * rng.f32();
                let c = s.side.map(|x| x * shade);
                self.tri(tf, [a[l], a[l + 1], b[l + 1]], c);
                self.tri(tf, [a[l], b[l + 1], b[l]], c.map(|x| x * 0.95));
            }
        }
    }

    /// Trozo de luna para [`FxAssets::glass_material`]: las caras apenas tiñen y
    /// el canto, donde se junta la luz, es verdoso.
    fn add_glass(&mut self, s: &Shard, tf: &Transform) {
        const FACE: [f32; 4] = [0.060, 0.090, 0.082, 0.24];
        const EDGE: [f32; 4] = [0.26, 0.45, 0.38, 0.85];
        const RIM: [f32; 4] = [0.55, 0.72, 0.66, 0.55];
        let half = s.thick / 2.0;
        let ring: Vec<[Vec3; 2]> = s.outline.iter().map(|p| [Vec2::from_array(*p).extend(half), Vec2::from_array(*p).extend(-half)]).collect();
        let n = ring.len();
        // El borde de cada trozo brilla: de frente, el canto no se ve y la luna parecía esfumarse.
        let inner: Vec<[Vec3; 2]> = ring.iter().map(|p| p.map(|p| (p.truncate() * (1.0 - 0.018 / p.truncate().length().max(0.036))).extend(p.z))).collect();
        for k in 1..n - 1 {
            self.tri_raw(tf, [inner[0][0], inner[k][0], inner[k + 1][0]], FACE);
            self.tri_raw(tf, [inner[0][1], inner[k + 1][1], inner[k][1]], FACE);
        }
        for k in 0..n {
            let j = (k + 1) % n;
            for (side, [a, b]) in [(0, [k, j]), (1, [j, k])] {
                self.tri_raw(tf, [ring[a][side], ring[b][side], inner[b][side]], RIM);
                self.tri_raw(tf, [ring[a][side], inner[b][side], inner[a][side]], RIM);
            }
        }
        for k in 0..n {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            self.tri_raw(tf, [a[0], a[1], b[1]], EDGE);
            self.tri_raw(tf, [a[0], b[1], b[0]], EDGE);
        }
    }

    /// Cascote de piedra: cantos mordidos, caras abombadas a golpes y vetas
    /// más claras donde ha roto.
    fn add_rock(&mut self, s: &Shard, tf: &Transform, seed: u32) {
        self.of = Surface::Rock;
        self.shift = shift(seed);
        let mut rng = Rng(seed ^ 0x70c5);
        let half = s.thick / 2.0;
        // Contorno con el doble de puntos, algo mellado.
        let n = s.outline.len() * 2;
        let outline: Vec<Vec2> = (0..n)
            .map(|i| {
                let (a, b) = (Vec2::from_array(s.outline[i / 2]), Vec2::from_array(s.outline[(i / 2 + 1) % s.outline.len()]));
                if i % 2 == 0 { a * rng.range(0.90, 0.98) } else { a.lerp(b, rng.range(0.35, 0.65)) * rng.range(0.90, 1.01) }
            })
            .collect();
        // Anillos de cara a cara: (encogido, altura).
        const RINGS: [(f32, f32); 6] = [(0.45, 1.0), (0.80, 0.94), (0.98, 0.52), (1.0, -0.12), (0.93, -0.66), (0.62, -0.98)];
        let points: Vec<Vec<Vec3>> = RINGS
            .iter()
            .map(|(k, h)| outline.iter().map(|p| (*p * k * rng.range(0.93, 1.04)).extend(half * (h + rng.range(-0.13, 0.05)))).collect())
            .collect();
        let mut paint = |base: [f32; 3]| {
            let worn = rng.range(0.80, 1.10);
            let c = base.map(|x| x * worn);
            // Rotura reciente: más pálida y gris.
            if rng.f32() < 0.22 { mix(c, [0.74, 0.71, 0.66], 0.45) } else { c }
        };
        let ends = [Vec3::Z * half * 0.98, Vec3::Z * -half * 0.95];
        for k in 0..n {
            let j = (k + 1) % n;
            self.tri(tf, [ends[0], points[0][k], points[0][j]], paint(s.front));
            self.tri(tf, [ends[1], points[5][j], points[5][k]], paint(s.back));
            for r in 0..RINGS.len() - 1 {
                let c = paint(if r < 2 { s.front } else { s.side });
                let (a, b) = (&points[r], &points[r + 1]);
                self.tri(tf, [a[k], b[k], b[j]], c);
                self.tri(tf, [a[k], b[j], a[j]], c.map(|x| x * 0.97));
            }
        }
    }

    /// Hierro doblado: varilla de dos tramos de sección triangular.
    pub(crate) fn add_rod(&mut self, tf: &Transform, pts: [Vec3; 3], radius: f32) {
        self.of = Surface::Plain;
        for w in pts.windows(2) {
            let dir = (w[1] - w[0]).normalize_or(Vec3::X);
            let (u, v) = dir.any_orthonormal_pair();
            let at = |k: usize| {
                let a = k as f32 * std::f32::consts::TAU / 3.0;
                (u * a.cos() + v * a.sin()) * radius
            };
            for k in 0..3 {
                let (a, b) = (at(k), at((k + 1) % 3));
                self.tri(tf, [w[0] + a, w[0] + b, w[1] + b], [0.30, 0.18, 0.12]);
                self.tri(tf, [w[0] + a, w[1] + b, w[1] + a], [0.26, 0.16, 0.11]);
            }
        }
    }

    /// Cascote suelto. De tierra si `of` es tierra; si no, de obra.
    pub(crate) fn add_chunk(&mut self, variant: u8, color: [f32; 3], tf: &Transform) {
        let earth = self.of == Surface::Earth;
        self.shift = shift(variant as u32 * 7919 + 3);
        let mut rng = Rng(0x1234_5678 ^ (variant as u32).wrapping_mul(0x9e37_79b9));
        // 8 esquinas desplazadas con más mano que en v7 (±0,13) y una esquina
        // desportillada hacia el centro: silueta de cascote, no de caja. Las
        // cuñas de v6 venían de escalar fino, no del desplazamiento; el grosor
        // mínimo lo garantiza ahora `city_physics::debris`.
        let mut corner = [[0.0f32; 3]; 8];
        for (i, c) in corner.iter_mut().enumerate() {
            for (axis, v) in c.iter_mut().enumerate() {
                let base = if (i >> axis) & 1 == 1 { 0.5 } else { -0.5 };
                *v = base + rng.range(-0.10, 0.10);
            }
        }
        let chip = 4 + (variant as usize % 4);
        for v in &mut corner[chip] {
            *v *= 0.74;
        }
        corner[chip][2] -= 0.12;
        // Segunda muesca menor en otra esquina, según variante.
        let chip2 = (variant as usize * 3 + 1) % 8;
        if chip2 != chip {
            for v in &mut corner[chip2] {
                *v *= 0.86;
            }
        }

        // Caras de fractura oscuras y con material propio por cara: mortero,
        // ladrillo visto y hormigón gris, rotados por variante. En v7 cinco de
        // seis caras eran crema casi idéntica: «caja crema» (Nico, 2026-12-20).
        let fracture = mix(color, [0.38, 0.33, 0.27], 0.62);
        let inner = mix(color, [0.64, 0.56, 0.45], 0.45);
        let side = [
            mix(color, fracture, 0.35),
            mix(color, [0.52, 0.37, 0.29], 0.30),
            fracture,
            mix(fracture, [0.42, 0.41, 0.40], 0.45),
        ];
        let rot = variant as usize % 4;
        // Caras (índices de esquina, color): +Z exterior, −Z interior, resto fractura.
        const INSIDE: [Surface; 4] = [Surface::Plaster, Surface::Brick, Surface::Concrete, Surface::Concrete];
        let cut = |quad, k: usize| (quad, side[(rot + k) % 4], INSIDE[(rot + k) % 4]);
        let faces: [([usize; 4], [f32; 3], Surface); 6] = [
            ([4, 5, 7, 6], color, Surface::Plaster),
            ([1, 0, 2, 3], inner, Surface::Plaster),
            cut([5, 1, 3, 7], 0),
            cut([0, 4, 6, 2], 1),
            cut([6, 7, 3, 2], 2),
            cut([0, 1, 5, 4], 3),
        ];
        for (quad, face_color, of) in faces {
            let of = if earth { Surface::Earth } else { of };
            let p: Vec<Vec3> = quad.iter().map(|&i| Vec3::from_array(corner[i])).collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            // Rotura: la cara se reparte en una rejilla con los puntos de dentro algo hundidos o
            // salidos, y la luz pasa suave de uno a otro. Con una luz por triángulo parecía papel doblado.
            const CUTS: usize = 4;
            let mut grid = [[Vec3::ZERO; CUTS + 1]; CUTS + 1];
            for (i, row) in grid.iter_mut().enumerate() {
                for (k, g) in row.iter_mut().enumerate() {
                    let (u, v) = (i as f32 / CUTS as f32, k as f32 / CUTS as f32);
                    let inside = i % CUTS != 0 && k % CUTS != 0;
                    let depth = if inside { rng.range(-0.022, 0.014) } else { 0.0 };
                    *g = p[0].lerp(p[1], u).lerp(p[3].lerp(p[2], u), v) + n * depth;
                }
            }
            let base = self.pos.len() as u32;
            for i in 0..=CUTS {
                for k in 0..=CUTS {
                    let du = grid[(i + 1).min(CUTS)][k] - grid[i.saturating_sub(1)][k];
                    let dv = grid[i][(k + 1).min(CUTS)] - grid[i][k.saturating_sub(1)];
                    let shade = rng.range(0.94, 1.04);
                    let c = face_color.map(|x| (x * shade).clamp(0.0, 1.0));
                    self.vertex(tf, grid[i][k], du.cross(dv).normalize_or(n), srgb_to_linear(c, of));
                }
            }
            let at = |i: usize, k: usize| base + (i * (CUTS + 1) + k) as u32;
            for i in 0..CUTS {
                for k in 0..CUTS {
                    let (a, b, c, d) = (at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1));
                    self.idx.extend_from_slice(&[a, b, c, a, c, d]);
                }
            }
        }
    }
}

/// Visual de cada fragmento: hijo escalado con plantilla reutilizada (el
/// cuerpo físico no lleva escala, para no duplicarla en el colisionador).
pub fn add_debris_visuals(
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    q: Query<(Entity, &Debris, Option<&Shard>), Added<Debris>>,
    crumbs: Query<(Entity, &Crumb), Added<Crumb>>,
) {
    let Some(meshes) = meshes.as_deref_mut() else { return };
    for (e, c) in &crumbs {
        let (mesh, mat) = fx.chunk(meshes, (c.seed % 24) as u8, c.color);
        commands.entity(e).insert((Mesh3d(mesh), MeshMaterial3d(mat)));
    }
    for (e, d, shard) in &q {
        if let Some(shard) = shard {
            // Trozo con forma propia: su malla se libera al retirarlo.
            let mut buf = MeshBuf::default();
            buf.add_shard(shard, &Transform::IDENTITY, d.seed);
            let mesh = Mesh3d(meshes.add(buf.into_mesh(RenderAssetUsages::RENDER_WORLD)));
            if shard.kind == ShardKind::Glass {
                commands.entity(e).insert((mesh, MeshMaterial3d(fx.glass_material.clone()), bevy::light::NotShadowCaster));
            } else {
                commands.entity(e).insert((mesh, MeshMaterial3d(fx.chunk_material.clone())));
            }
            continue;
        }
        let (mesh, mat) = fx.chunk(meshes, (d.seed % 24) as u8, d.color);
        commands.spawn((
            Name::new("fragmento"),
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_scale(Vec3::from_array(d.size)),
            ChildOf(e),
        ));
    }
}


/// Caída de los cascotes diminutos: gravedad, un bote y se encogen.
pub fn step_crumbs(limits: Res<FxLimits>, time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Crumb, &mut Transform)>) {
    let dt = time.delta_secs();
    let extra = q.iter().count().saturating_sub(limits.max_crumbs);
    for (i, (e, mut c, mut t)) in q.iter_mut().enumerate() {
        c.age += dt;
        let life = 7.0 + (c.seed % 50) as f32 / 10.0;
        if c.age > life || i < extra {
            commands.entity(e).despawn();
            continue;
        }
        let floor = ground(t.translation) + c.size * 0.35;
        let mut vel = Vec3::from_array(c.vel);
        if t.translation.y > floor || vel.y > 0.0 {
            vel.y -= 9.81 * dt;
            t.translation += vel * dt;
            let spin = Vec3::from_array(c.spin) * dt;
            t.rotation = (Quat::from_scaled_axis(spin) * t.rotation).normalize();
        }
        let floor = ground(t.translation) + c.size * 0.35;
        if t.translation.y <= floor && vel.y < 0.0 {
            t.translation.y = floor;
            vel = if vel.y < -2.0 { Vec3::new(vel.x * 0.4, -vel.y * 0.22, vel.z * 0.4) } else { Vec3::ZERO };
            c.spin = c.spin.map(|x| x * 0.4);
        }
        c.vel = vel.to_array();
        t.scale = Vec3::splat(c.size * ((life - c.age) / 0.8).clamp(0.02, 1.0));
    }
}

/// Crujido previo por paño, no bloque rígido: cada nodo se hunde
/// acelerando (cae, no se inclina entero), deriva en una dirección propia
/// según su semilla y sus primitivas se desprenden a distinto ritmo —las
/// finas horizontales (losa de balcón, barandilla, forjado) caen antes y
/// más que el paño de fachada—, así que el tramo se abre por partes antes
/// de fragmentarse en escombros. Si la cola del presupuesto de escombros
/// lo retrasa pasado su retardo, sigue cayendo en vez de quedarse
/// congelado inclinado con los balcones intactos (Nico, 2026-12-20).
#[allow(clippy::too_many_arguments)]
pub fn animate_collapsing(
    limits: Res<FxLimits>,
    time: Res<Time>,
    mut commands: Commands,
    mut dusted: Local<std::collections::HashSet<Entity>>,
    mut prim_base: Local<HashMap<Entity, Vec3>>,
    puffs: Query<(), With<Puff>>,
    mut q: Query<(Entity, &Collapsing, &Children, &mut Transform)>,
    mut prims: Query<(&Aabb, &mut Transform), Without<Collapsing>>,
) {
    let mut puff_budget = limits.max_puffs.saturating_sub(puffs.iter().count());
    for (e, col, children, mut tf) in &mut q {
        let u_raw = col.age / col.delay.max(0.01);
        let u = u_raw.clamp(0.0, 1.0);
        // Exceso sobre el retardo (cola de escombros): sigue cayendo.
        let over = (u_raw - 1.0).clamp(0.0, 1.0);
        let mut rng = Rng(col.seed);
        let axis = Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0)).normalize_or_zero();
        let drift_dir = Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0))
            .normalize_or_zero();
        let drift_amt = rng.range(0.05, 0.20);
        let shudder = (time.elapsed_secs() * 47.0 + col.seed as f32).sin() * 0.0035 * u;
        // Inclinación mínima: el paño cede hundiéndose, no basculando como
        // una losa rígida con todo el edificio.
        let tilt = Quat::from_axis_angle(axis, 0.012 * u * u + 0.010 * over + shudder);
        let base_rot = Quat::from_array(col.base_rot);
        let rot = tilt * base_rot;
        // Rotar sobre el centroide del nodo, no sobre el origen de parcela.
        let pivot = Vec3::from_array(col.pivot);
        let sink = drift_dir * (drift_amt * u * u + 0.08 * over)
            + Vec3::Y * (-(0.22 * u.powi(3) + 0.35 * over * over) + shudder * 2.0);
        tf.rotation = rot;
        tf.translation = Vec3::from_array(col.base_pos) + base_rot * pivot - rot * pivot + sink;
        // Desprendimiento por primitivas: cada color del paño (fachada,
        // persiana, balcón, cristal; en el interior losa, tabique y
        // muebles) empieza a caer en un momento distinto; las piezas
        // finas y horizontales se sueltan antes. Solo traslación: el
        // origen de la primitiva es el de la parcela y rotarla la
        // desplazaría metros.
        for (idx, child) in children.iter().enumerate() {
            let Ok((aabb, mut ptf)) = prims.get_mut(child) else { continue };
            let base = *prim_base.entry(child).or_insert(ptf.translation);
            let half_y = Vec3::from(aabb.half_extents).y.max(0.02);
            let thin = (0.16 / half_y).clamp(0.0, 1.0);
            let mut prng = Rng(col.seed ^ (idx as u32).wrapping_mul(0x9e37_79b9));
            let start = (0.40 + 0.35 * prng.f32() - 0.25 * thin).clamp(0.05, 0.85);
            let v = ((u - start) / (1.0 - start)).clamp(0.0, 1.0);
            let drop = (0.08 + 0.26 * thin + 0.08 * prng.f32()) * v * v
                + 0.22 * over * over * (0.5 + thin);
            let lat = Vec3::new(prng.range(-1.0, 1.0), 0.0, prng.range(-1.0, 1.0))
                .normalize_or_zero()
                * (0.04 + 0.09 * thin)
                * v;
            ptf.translation = base + lat + Vec3::Y * (-drop);
        }
        // Polvo al empezar a ceder, en la base del nodo. `pivot_world` ya
        // es mundo: sumarle el transform de la entidad lo desplazaba a
        // otra parcela.
        if u > 0.25 && puff_budget > 0 && dusted.insert(e) {
            let base = Vec3::from_array(col.pivot_world);
            for i in 0..3 {
                if puff_budget == 0 {
                    break;
                }
                puff_budget -= 1;
                let mut r = Rng(col.seed ^ (i * 7919));
                // Polvillo que suelta la junta al ceder. El polvo del suelo
                // sale al chocar los trozos, no antes.
                let pos = base + Vec3::new(r.range(-1.2, 1.2), r.range(-0.8, 0.4), r.range(-1.2, 1.2));
                let (mut puff, tf) = Puff::dust(pos, Vec3::Y * -0.3, r.range(0.5, 0.9), [0.75, 0.68, 0.58]);
                puff.rise = -0.6;
                puff.life = 1.1;
                puff.alpha = 0.3;
                commands.spawn((puff, tf, Visibility::default()));
            }
        }
    }
    dusted.retain(|e| q.get(*e).is_ok());
    prim_base.retain(|e, _| prims.contains(*e));
}

/// Adjunta visual a partículas nuevas y las anima (billboard a cámara).
#[allow(clippy::too_many_arguments)]
pub fn step_puffs(
    ground: Res<PuffGround>,
    time: Res<Time>,
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<PuffMaterial>>>,
    mut images: Option<ResMut<Assets<Image>>>,
    camera: Query<&GlobalTransform, With<Camera3d>>,
    mut q: Query<(Entity, &mut Puff, &mut Transform, Option<&mut MeshMaterial3d<PuffMaterial>>)>,
) {
    let (Some(meshes), Some(materials), Some(images)) =
        (meshes.as_deref_mut(), materials.as_deref_mut(), images.as_deref_mut())
    else {
        return;
    };
    let cam_rot = camera.single().map(|gt| gt.rotation()).unwrap_or_default();
    let dt = time.delta_secs();
    for (e, mut puff, mut tf, material) in &mut q {
        puff.age += dt;
        if puff.age < puff.delay {
            tf.scale = Vec3::ZERO;
            continue;
        }
        let age = puff.age - puff.delay;
        if age >= puff.life {
            commands.entity(e).despawn();
            continue;
        }
        let u = age / puff.life;
        let drag = (-puff.drag * dt).exp();
        puff.vel *= drag;
        puff.vel.y += puff.rise * dt;
        tf.translation += puff.vel * dt;
        let size = puff.size + puff.grow * u;
        tf.translation.y = tf.translation.y.max((ground.0)(tf.translation) + 0.25 + size * 0.18);
        tf.scale = Vec3::splat(size);
        // Ángulo propio + giro lento: ningún disco repite orientación.
        tf.rotation = cam_rot
            * Quat::from_rotation_z(puff.seed as f32 * 0.618_034 + puff.spin * age);
        // Alfa: entra rápido, sale según `fade_exp`. Material por pasos.
        let fade = (u * 7.0).min(1.0) * (1.0 - u).powf(puff.fade_exp);
        let kind = (puff.seed % 4) as u8 + if puff.additive { 8 } else if puff.thin { THIN_KIND } else { 0 };
        let mat = fx.puff_material(materials, images, puff.color, puff.alpha * fade, kind);
        match material {
            Some(mut m) => {
                if m.0 != mat {
                    m.0 = mat;
                }
            }
            None => {
                let quad = fx.quad(meshes);
                commands.entity(e).insert((Mesh3d(quad), MeshMaterial3d(mat), bevy::light::NotShadowCaster));
            }
        }
    }
}

/// Anima la onda de choque: se expande frenando y se apaga.
#[allow(clippy::too_many_arguments)]
pub fn step_shockwaves(
    time: Res<Time>,
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<PuffMaterial>>>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut q: Query<(Entity, &mut Shockwave, &mut Transform, Option<&mut MeshMaterial3d<PuffMaterial>>)>,
) {
    let (Some(meshes), Some(materials), Some(images)) =
        (meshes.as_deref_mut(), materials.as_deref_mut(), images.as_deref_mut())
    else {
        return;
    };
    let dt = time.delta_secs();
    for (e, mut wave, mut tf, material) in &mut q {
        wave.age += dt;
        if wave.age < wave.delay {
            tf.scale = Vec3::ZERO;
            continue;
        }
        let u = (wave.age - wave.delay) / wave.life;
        if u >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        // Expansión rápida que frena, como el frente de polvo real.
        let radius = wave.max_radius * (1.0 - (1.0 - u).powi(3));
        tf.scale = Vec3::splat((radius * 2.0).max(0.01));
        let fade = (u * 9.0).min(1.0) * (1.0 - u).powf(1.3);
        let mat = fx.puff_material(materials, images, wave.color, wave.alpha * fade, 12);
        match material {
            Some(mut m) => {
                if m.0 != mat {
                    m.0 = mat;
                }
            }
            None => {
                let quad = fx.quad(meshes);
                commands.entity(e).insert((Mesh3d(quad), MeshMaterial3d(mat), bevy::light::NotShadowCaster));
            }
        }
    }
}

/// Golpes de los trozos contra el suelo o la pila: los detecta por el frenazo
/// (este crate no depende de Avian) y los publica para el polvo y el sonido.
pub fn rubble_hits(
    time: Res<Time>,
    mut seen: Local<HashMap<Entity, (Vec3, f32)>>,
    mut hits: MessageWriter<RubbleHit>,
    debris: Query<(Entity, Ref<Transform>, Option<&Shard>, &Debris)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (e, tf, shard, d) in &debris {
        if !tf.is_changed() {
            seen.remove(&e);
            continue;
        }
        let pos = tf.translation;
        let Some((prev, before)) = seen.insert(e, (pos, 0.0)) else { continue };
        let vy = (pos.y - prev.y) / dt;
        seen.insert(e, (pos, vy));
        if before < -2.5 && vy > before * 0.4 {
            let volume = shard.map_or(d.size[0] * d.size[1] * d.size[2], |s| {
                s.outline.iter().zip(s.outline.iter().cycle().skip(1)).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f32>().abs() * 0.5 * s.thick
            });
            hits.write(RubbleHit { pos: pos.to_array(), speed: -before, mass_kg: volume * 1500.0, color: d.color, whole: false });
        }
    }
    seen.retain(|e, _| debris.contains(*e));
}

/// Polvo donde chocan los trozos y, si cae mucho material, una nube que
/// avanza por la calle y se disipa. Con techo por fotograma y total.
pub fn debris_dust(
    limits: Res<FxLimits>,
    time: Res<Time>,
    mut commands: Commands,
    mut hits: MessageReader<RubbleHit>,
    mut recent: Local<Vec<(Vec3, f32)>>,
    mut middle: Local<Option<Vec3>>,
    puffs: Query<Has<DustCloud>, With<Puff>>,
) {
    let now = time.elapsed_secs();
    let clouds = puffs.iter().filter(|c| *c).count();
    let mut budget = limits.max_puffs.saturating_sub(puffs.iter().count() - clouds).min(8);
    let mut cloud_budget = limits.max_cloud.saturating_sub(clouds);
    recent.retain(|(_, t)| now - t < 0.9);
    let mut rng = Rng((now * 6101.0) as u32 | 1);
    for h in hits.read() {
        let pos = Vec3::from_array(h.pos);
        // Centro del derrumbe: la nube se aleja de él.
        let mid = middle.get_or_insert(pos);
        *mid = if mid.distance(pos) > 40.0 { pos } else { mid.lerp(pos, 0.05) };
        let energy = h.mass_kg * h.speed * h.speed * 0.5;
        let size = (energy / 400.0).powf(0.25).clamp(0.5, 3.0);
        if budget > 0 && (h.whole || rng.f32() < size * 0.4) {
            budget -= 1;
            let side = Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0));
            let (mut puff, tf) = Puff::dust(pos, side * size * 0.7 + Vec3::Y * 0.4, size * 0.8, h.color);
            puff.life = 1.6 + size * 0.7;
            puff.alpha = 0.55;
            commands.spawn((puff, tf, Visibility::default()));
        }
        if h.whole && cloud_budget > 0 && energy > 8000.0 && recent.iter().all(|(p, _)| p.distance(pos) > 1.9) {
            cloud_budget -= 1;
            recent.push((pos, now));
            let mut out = (pos - *mid).with_y(0.0).normalize_or_zero();
            let turn = Quat::from_rotation_y(rng.range(-0.9, 0.9));
            if out == Vec3::ZERO {
                out = Vec3::X;
            }
            let (mut puff, tf) = Puff::dust(
                pos.with_y(pos.y.min(ground(pos) + 2.0)),
                turn * out * rng.range(2.5, 5.0) + Vec3::Y * rng.range(0.2, 0.9),
                rng.range(2.8, 4.2),
                h.color,
            );
            puff.grow = rng.range(6.0, 9.0);
            puff.life = rng.range(6.0, 9.5);
            puff.drag = 0.32;
            puff.rise = 0.05;
            puff.alpha = 0.72;
            puff.spin *= 0.4;
            puff.fade_exp = 1.5;
            commands.spawn((puff, tf, DustCloud, Visibility::default()));
        }
    }
}

/// Montículo: crece en ~1,4 s con polvo y piedras sueltas encima; queda
/// asentado como resto del derrumbe.
#[derive(Component)]
pub struct MoundFx {
    age: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn add_mound_visuals(
    limits: Res<FxLimits>,
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    q: Query<(Entity, &RubbleMound, &Transform), Added<RubbleMound>>,
    puffs: Query<(), With<Puff>>,
) {
    let Some(meshes) = meshes.as_deref_mut() else { return };
    let mut puff_budget = limits.max_puffs.saturating_sub(puffs.iter().count());
    for (e, mound, tf) in &q {
        let variant = (mound.seed % 8) as u8;
        let (_, mat) = fx.chunk(meshes, 0, mound.color);
        // Base y piedras van en una sola malla: con una entidad por piedra,
        // dos edificios derribados dejaban unas 27.000 entidades para siempre.
        let mut buf = MeshBuf::default();
        mound_mesh(
            &mut buf,
            variant,
            mound.color,
            &Transform::from_scale(Vec3::new(mound.extent[0] * 0.5, mound.height_m, mound.extent[1] * 0.5)),
        );
        // Piedras sueltas sobre la superficie: muchas, de tamaños muy
        // dispares y tonos mezclados (fachada, mortero, ladrillo, gris),
        // no un montículo de cajas crema casi idénticas (Nico, 2026-12-20).
        let mut rng = Rng(mound.seed ^ 0x77aa);
        for _ in 0..72 {
            let (a, r) = (rng.range(0.0, std::f32::consts::TAU), rng.f32().sqrt() * 0.92);
            let (x, z) = (a.cos() * r, a.sin() * r);
            let y = mound_height(r) * mound.height_m;
            let roll = rng.f32();
            let tint = if roll < 0.32 {
                let shade = rng.range(0.62, 1.02);
                mound.color.map(|c| (c * shade).min(1.0))
            } else if roll < 0.58 {
                mix(mound.color, [0.48, 0.44, 0.38], 0.6)
            } else if roll < 0.80 {
                mix(mound.color, [0.56, 0.32, 0.22], 0.55)
            } else {
                mix(mound.color, [0.36, 0.35, 0.34], 0.6)
            };
            let stone = (rng.next() % 24) as u8;
            // Muchos cascotes pequeños, pocos bloques grandes.
            let s = 0.05 + rng.f32().powi(2) * 0.36;
            let stone_tf = Transform::from_xyz(x * mound.extent[0] * 0.5, y + s * 0.2, z * mound.extent[1] * 0.5)
                .with_rotation(Quat::from_euler(
                    EulerRot::XYZ,
                    rng.range(0.0, 3.0),
                    rng.range(0.0, 3.0),
                    rng.range(0.0, 3.0),
                ))
                .with_scale(Vec3::new(s * rng.range(0.7, 1.6), s * rng.range(0.35, 0.8), s * rng.range(0.6, 1.3)));
            buf.add_chunk(stone, tint, &stone_tf);
        }
        // Solo la usa la gráfica: no se guarda copia en memoria, y por eso
        // la caja envolvente se calcula aquí.
        let aabb = buf.bounds();
        let mesh = buf.into_mesh(RenderAssetUsages::RENDER_WORLD);
        commands.spawn((
            Name::new("montículo"),
            MoundFx { age: 0.0 },
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat),
            aabb,
            Transform::from_scale(Vec3::new(1.0, 0.08, 1.0)),
            ChildOf(e),
        ));
        // Polvo asentado: velo claro sobre el suelo alrededor del
        // montículo, como queda tras un derrumbe (v7).
        commands.spawn((
            Name::new("polvo asentado"),
            Scorch {
                radius_m: mound.extent[0].max(mound.extent[1]) * 0.72,
                seed: mound.seed,
                strength: 0.50,
                color: [0.60, 0.54, 0.45],
            },
            Transform::from_translation(on_ground(tf.translation.x, tf.translation.z) + Vec3::Y * 0.02)
                .with_rotation(tilt(tf.translation) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            Visibility::default(),
        ));
        // Polvo del asentamiento, en el borde del montículo.
        for i in 0..6 {
            if puff_budget == 0 {
                break;
            }
            puff_budget -= 1;
            let a = i as f32 / 6.0 * std::f32::consts::TAU + rng.range(-0.3, 0.3);
            let pos = tf.translation
                + Vec3::new(
                    a.cos() * mound.extent[0] * 0.42,
                    0.45,
                    a.sin() * mound.extent[1] * 0.42,
                );
            let (puff, ptf) = Puff::dust(
                pos,
                Vec3::new(a.cos() * 0.9, 0.35, a.sin() * 0.9),
                rng.range(1.8, 2.8),
                mound.color,
            );
            commands.spawn((puff, ptf, Visibility::default()));
        }
    }
}

fn mound_height(r: f32) -> f32 {
    (1.0 - r * r).max(0.0).powf(0.75)
}

/// Montículo unidad (radio 1, altura 1) con ruido y faldón bajo el suelo
/// para que el borde no flote ni recorte contra el pavimento.
fn mound_mesh(buf: &mut MeshBuf, variant: u8, color: [f32; 3], tf: &Transform) {
    let mut rng = Rng(0x51ab ^ (variant as u32).wrapping_mul(0x9e37_79b9));
    const SEG: usize = 30;
    const RINGS: usize = 6;
    let mut heights = vec![vec![0.0f32; SEG]; RINGS + 1];
    for (ring, row) in heights.iter_mut().enumerate() {
        let r = ring as f32 / RINGS as f32;
        for (seg, h) in row.iter_mut().enumerate() {
            let a = seg as f32 / SEG as f32 * std::f32::consts::TAU;
            let noise = 0.82
                + 0.20 * (a * 5.0 + variant as f32).sin()
                + 0.12 * (a * 11.0 - r * 6.0).sin();
            *h = mound_height(r) * noise;
        }
    }
    let point = |ring: usize, seg: usize| -> Vec3 {
        let r = ring as f32 / RINGS as f32;
        let a = (seg % SEG) as f32 / SEG as f32 * std::f32::consts::TAU;
        Vec3::new(a.cos() * r, heights[ring][seg % SEG], a.sin() * r)
    };
    let mut quad = |p: [Vec3; 4], shade: f32, tint: [f32; 3], of: Surface| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let base = buf.pos.len() as u32;
        for v in p {
            buf.vertex(tf, v, n, srgb_to_linear(tint.map(|x| (x * shade).clamp(0.0, 1.0)), of));
        }
        buf.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    for ring in 0..RINGS {
        for seg in 0..SEG {
            let roll = rng.f32();
            let (tint, of) = if roll < 0.42 {
                (color, Surface::Concrete)
            } else if roll < 0.66 {
                (mix(color, [0.52, 0.47, 0.40], 0.65), Surface::Concrete)
            } else if roll < 0.84 {
                (mix(color, [0.55, 0.33, 0.23], 0.5), Surface::Brick)
            } else {
                (mix(color, [0.38, 0.37, 0.36], 0.6), Surface::Concrete)
            };
            quad(
                [
                    point(ring, seg),
                    point(ring, seg + 1),
                    point(ring + 1, seg + 1),
                    point(ring + 1, seg),
                ],
                rng.range(0.60, 1.02),
                tint,
                of,
            );
        }
    }
    // Faldón: del borde (r=1, y=0) hacia fuera y bajo el suelo.
    for seg in 0..SEG {
        let a0 = seg as f32 / SEG as f32 * std::f32::consts::TAU;
        let a1 = (seg + 1) as f32 / SEG as f32 * std::f32::consts::TAU;
        quad(
            [
                Vec3::new(a0.cos(), 0.0, a0.sin()),
                Vec3::new(a1.cos(), 0.0, a1.sin()),
                Vec3::new(a1.cos() * 1.18, -0.10, a1.sin() * 1.18),
                Vec3::new(a0.cos() * 1.18, -0.10, a0.sin() * 1.18),
            ],
            rng.range(0.7, 0.9),
            mix(color, [0.5, 0.46, 0.4], 0.5),
            Surface::Concrete,
        );
    }
}

pub fn grow_mounds(time: Res<Time>, mut q: Query<(&mut MoundFx, &mut Transform)>) {
    for (mut fx, mut tf) in &mut q {
        if fx.age >= 1.4 {
            continue;
        }
        fx.age += time.delta_secs();
        let u = (fx.age / 1.4).clamp(0.0, 1.0);
        tf.scale.y = 0.08 + 0.92 * (1.0 - (1.0 - u).powi(3));
    }
}

/// Visual de la marca de quemado (disco con textura irregular).
pub fn add_scorch_visuals(
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut images: Option<ResMut<Assets<Image>>>,
    q: Query<(Entity, &Scorch), Added<Scorch>>,
) {
    let (Some(meshes), Some(materials), Some(images)) =
        (meshes.as_deref_mut(), materials.as_deref_mut(), images.as_deref_mut())
    else {
        return;
    };
    for (e, scorch) in &q {
        let quad = fx.quad(meshes);
        let mat = fx.scorch_material(materials, images, scorch.color, scorch.strength);
        commands.spawn((
            Name::new("quemado"),
            crate::decal::NoMarks,
            bevy::light::NotShadowCaster,
            Mesh3d(quad),
            MeshMaterial3d(mat),
            Transform::from_rotation(Quat::from_rotation_z(
                (scorch.seed % 628) as f32 / 100.0,
            ))
            .with_scale(Vec3::splat(scorch.radius_m * 2.0)),
            ChildOf(e),
        ));
    }
}

/// Grietas: ramas quebradas desde el centro del impacto, cintas oscuras
/// pegadas a la fachada (+Z local) con un velo de hollín detrás.
pub fn add_crack_visuals(
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut images: Option<ResMut<Assets<Image>>>,
    q: Query<(Entity, &Cracks), Added<Cracks>>,
) {
    let (Some(meshes), Some(materials), Some(images)) =
        (meshes.as_deref_mut(), materials.as_deref_mut(), images.as_deref_mut())
    else {
        return;
    };
    for (e, cracks) in &q {
        // Sin velo de hollín (v7): era la mancha negra pixelada que
        // quedaba flotando donde explotó, sin disiparse nunca
        // (Nico, 2026-12-20). Solo cintas de grieta finas.
        let _ = images;
        // Cintas de grieta.
        let mat = fx
            .crack_material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: Color::srgba(0.10, 0.085, 0.07, 0.40),
                    alpha_mode: AlphaMode::Blend,
                    perceptual_roughness: 1.0,
                    cull_mode: None,
                    depth_bias: 3.0,
                    ..default()
                })
            })
            .clone();
        let mesh = meshes.add(crack_mesh(cracks.seed, cracks.radius_m));
        commands.spawn((bevy::light::NotShadowCaster, Mesh3d(mesh), MeshMaterial3d(mat), ChildOf(e)));
    }
}

fn crack_mesh(seed: u32, radius: f32) -> Mesh {
    // Grietas lineales quebradas, no telaraña radial (Nico, 2026-12-20):
    // pocas ramas principales con dirección propia —diagonales y hacia
    // abajo, como rompe un paño cargado—, pasos de longitud variable,
    // ancho fino que se apaga y ramitas cortas irregulares. La semilla
    // cambia número, direcciones y longitudes: sin patrón repetido.
    let mut rng = Rng(seed ^ 0xc7ac);
    let (mut pos, mut nor, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let ribbon = |pos: &mut Vec<[f32; 3]>,
                  nor: &mut Vec<[f32; 3]>,
                  uv: &mut Vec<[f32; 2]>,
                  idx: &mut Vec<u32>,
                  pts: &[(Vec2, f32)]| {
        let mut prev: Option<(Vec2, Vec2)> = None;
        for (i, &(p, w)) in pts.iter().enumerate() {
            let dir = if i + 1 < pts.len() {
                (pts[i + 1].0 - p).normalize_or_zero()
            } else {
                (p - pts[i - 1].0).normalize_or_zero()
            };
            let perp = Vec2::new(-dir.y, dir.x) * w;
            let (a, c) = (p + perp, p - perp);
            if let Some((pa, pc)) = prev {
                let base = pos.len() as u32;
                for v in [pa, pc, c, a] {
                    pos.push([v.x, v.y, 0.03]);
                    nor.push([0.0, 0.0, 1.0]);
                    uv.push([0.0, 0.0]);
                }
                idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            prev = Some((a, c));
        }
    };
    let branches = 4 + (rng.next() % 3) as usize;
    for _ in 0..branches {
        let mut angle = rng.range(-2.6, 0.6);
        if rng.f32() < 0.25 {
            angle = rng.range(0.2, 2.9);
        }
        let mut p = Vec2::new(rng.range(-0.18, 0.18), rng.range(-0.18, 0.18)) * radius;
        let length = radius * rng.range(0.7, 1.5);
        let steps = 5 + (rng.next() % 4) as usize;
        let mut pts: Vec<(Vec2, f32)> = Vec::new();
        let mut travelled = 0.0;
        for s in 0..=steps {
            let u = travelled / length;
            pts.push((p, 0.011 * (1.0 - u) + 0.002));
            if s == steps {
                break;
            }
            let step = length / steps as f32 * rng.range(0.55, 1.5);
            travelled += step;
            angle += rng.range(-0.38, 0.38);
            p += Vec2::new(angle.cos(), angle.sin()) * step;
            if rng.f32() < 0.35 {
                let side = angle + rng.range(0.5, 1.2) * if rng.f32() < 0.5 { 1.0 } else { -1.0 };
                let mid = p + Vec2::new(side.cos(), side.sin()) * length * rng.range(0.10, 0.22);
                let end = mid
                    + Vec2::new((side + rng.range(-0.4, 0.4)).cos(), (side + rng.range(-0.4, 0.4)).sin())
                        * length
                        * rng.range(0.08, 0.18);
                ribbon(&mut pos, &mut nor, &mut uv, &mut idx, &[(p, 0.005), (mid, 0.0035), (end, 0.0015)]);
            }
        }
        ribbon(&mut pos, &mut nor, &mut uv, &mut idx, &pts);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// Si el nodo marcado acaba colapsando, su marca desaparece con él. Y el
/// contenido interior suelto (marco de portal y demás nodos de
/// `interior.glb` que no son estructurales) que quede sobre un tramo
/// colapsado se retira: sin su paño no puede quedarse flotando en la
/// fachada. Los muebles y losas de las parcelas importadas van dentro
/// del nodo estructural interior y caen con él (mismo fotograma que la
/// fachada, ver `city_physics::debris::step_collapsing`); esto cubre lo
/// que no cuelga de ningún nodo.
pub fn cleanup_damage_marks(
    mut commands: Commands,
    marks: Query<(Entity, &DamageMark)>,
    nodes: Query<(&StructMesh, &StructActive, &Children)>,
    prims: Query<(&Aabb, &GlobalTransform)>,
    content: Query<(Entity, &ParcelOf, &GlobalTransform), Without<StructMesh>>,
) {
    let collapsed: std::collections::HashSet<(city_types::ParcelId, city_types::StructuralNodeId)> =
        nodes
            .iter()
            .filter(|(_, a, _)| !a.0)
            .map(|(m, _, _)| (m.parcel, m.node))
            .collect();
    for (e, mark) in &marks {
        if collapsed.contains(&(mark.parcel, mark.node)) {
            commands.entity(e).despawn();
        }
    }
    if collapsed.is_empty() || content.is_empty() {
        return;
    }
    // Cajas de mundo de los tramos colapsados, por parcela.
    let mut boxes: Vec<(city_types::ParcelId, Vec3, Vec3)> = Vec::new();
    for (m, active, children) in &nodes {
        if active.0 {
            continue;
        }
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for &child in children {
            if let Ok((aabb, gt)) = prims.get(child) {
                let c = gt.transform_point(Vec3::from(aabb.center));
                let h = Vec3::from(aabb.half_extents);
                lo = lo.min(c - h);
                hi = hi.max(c + h);
            }
        }
        if lo.x.is_finite() {
            boxes.push((m.parcel, lo, hi));
        }
    }
    for (e, of, gt) in &content {
        let p = gt.translation();
        let over_collapsed = boxes.iter().any(|(parcel, lo, hi)| {
            *parcel == of.0
                && p.x >= lo.x - 0.3
                && p.x <= hi.x + 0.3
                && p.y >= lo.y - 0.3
                && p.y <= hi.y + 0.3
                && p.z >= lo.z - 0.3
                && p.z <= hi.z + 0.3
        });
        if over_collapsed {
            // Retirar, no ocultar: la oclusión por habitación podría
            // volver a mostrarlo al cambiar `RoomVisible`.
            commands.entity(e).despawn();
        }
    }
}
