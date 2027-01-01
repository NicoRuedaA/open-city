//! Bocanadas de humo, polvo y fuego. También las usa el juego, para todo lo que echa humo.

use bevy::asset::RenderAssetUsages;
use bevy::pbr::Material;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use std::collections::HashMap;

/// Dibuja las bocanadas ([`Puff`]).
pub struct PuffPlugin {
    /// Altura del suelo bajo un punto: ninguna baja de ahí.
    pub ground: fn(Vec3) -> f32,
}

impl Plugin for PuffPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PuffAssets>().insert_resource(PuffGround(self.ground));
        // En los tests no hay gráfica: sin ella no se registra el material.
        if app.is_plugin_added::<bevy::pbr::PbrPlugin>() {
            bevy::asset::embedded_asset!(app, "puff.wesl");
            app.add_plugins(MaterialPlugin::<PuffMaterial>::default());
        }
        app.add_systems(Update, step_puffs).add_systems(
            Startup,
            (|mut images: ResMut<Assets<Image>>, mut own: ResMut<PuffAssets>| own.prepare(&mut images)).run_if(resource_exists::<Assets<Image>>),
        );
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
        "embedded://car_effects/puff.wesl".into()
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

/// Altura del suelo bajo las bocanadas ([`PuffPlugin`]).
#[derive(Resource, Clone, Copy)]
struct PuffGround(fn(Vec3) -> f32);

/// Tipo de bocanada: anillo de polvo que corre por el suelo.
pub const RING: u8 = 12;

/// Primer tipo de bocanada fina.
const THIN_KIND: u8 = 16;

/// Lo que comparten las bocanadas, creado a la primera necesidad.
#[derive(Resource, Default)]
pub struct PuffAssets {
    quad: Option<Handle<Mesh>>,
    /// Cuatro variantes de grumo: sin esto cada bocanada es el mismo disco.
    textures: [Option<Handle<Image>>; 4],
    ring_texture: Option<Handle<Image>>,
    /// Materiales por (color, alfa en pasos, tipo): tipo 0-3 variante normal, 8-11 variante aditiva,
    /// 12 anillo ([`RING`]), 16-19 fina ([`THIN_KIND`]).
    materials: HashMap<([u8; 3], u8, u8), Handle<PuffMaterial>>,
}

impl PuffAssets {
    /// Dibuja humo y anillo al arrancar: hacerlo en la primera explosión costaba un tirón de 0,1 s.
    fn prepare(&mut self, images: &mut Assets<Image>) {
        for (v, slot) in self.textures.iter_mut().enumerate() {
            slot.get_or_insert_with(|| radial_texture(images, v as u8, false));
        }
        self.ring_texture.get_or_insert_with(|| ring_texture(images));
    }

    /// Material de partícula por color, opacidad y tipo (0-3 humo, 8-11
    /// fuego, 12 anillo de polvo del suelo).
    pub fn material(
        &mut self,
        materials: &mut Assets<PuffMaterial>,
        images: &mut Assets<Image>,
        color: [f32; 3],
        alpha: f32,
        kind: u8,
    ) -> Handle<PuffMaterial> {
        let step = (alpha.clamp(0.0, 1.0) * 32.0).round() as u8;
        let key = (quantize(color), step, kind);
        if let Some(h) = self.materials.get(&key) {
            return h.clone();
        }
        let texture = if kind == RING {
            self.ring_texture.get_or_insert_with(|| ring_texture(images)).clone()
        } else {
            let v = (kind % 4) as usize;
            self.textures[v]
                .get_or_insert_with(|| radial_texture(images, v as u8, false))
                .clone()
        };
        let fire = (8..12).contains(&kind);
        // Lo naranja vivo (bola de fuego sin sumar) también brilla solo.
        let hot = fire || color[0] - color[2] > 0.5;
        let h = materials.add(PuffMaterial {
            color: Color::srgba(color[0], color[1], color[2], step as f32 / 32.0).into(),
            params: Vec4::new(
                if kind == RING { 0.10 } else if hot { 0.35 } else { 0.9 },
                if hot || kind == RING { 0.0 } else if kind >= THIN_KIND { 1.8 } else { 5.0 },
                if hot { 0.0 } else { 1.0 },
                if fire { 1.0 } else { 0.0 },
            ),
            texture,
        });
        self.materials.insert(key, h.clone());
        h
    }

    /// El cuadrado de un metro en el que se pintan.
    pub fn quad(&mut self, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.quad
            .get_or_insert_with(|| meshes.add(Rectangle::new(1.0, 1.0)))
            .clone()
    }
}

/// Un color sRGB en pasos de 256.
pub fn quantize(c: [f32; 3]) -> [u8; 3] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Ruido suave de varias escalas en [0, 1].
pub fn cloud_noise(mut p: Vec2) -> f32 {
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

/// Mezcla de dos colores.
pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Bocanada: grumos de nube que se comen el borde del disco, con zonas más
/// claras y más oscuras para que tenga volumen. Con `scorch`, una mancha quemada.
pub fn radial_texture(images: &mut Assets<Image>, variant: u8, scorch: bool) -> Handle<Image> {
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

/// Adjunta visual a partículas nuevas y las anima (billboard a cámara).
#[allow(clippy::too_many_arguments)]
fn step_puffs(
    ground: Res<PuffGround>,
    time: Res<Time>,
    mut commands: Commands,
    mut own: ResMut<PuffAssets>,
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
        let mat = own.material(materials, images, puff.color, puff.alpha * fade, kind);
        match material {
            Some(mut m) => {
                if m.0 != mat {
                    m.0 = mat;
                }
            }
            None => {
                let quad = own.quad(meshes);
                commands.entity(e).insert((Mesh3d(quad), MeshMaterial3d(mat), bevy::light::NotShadowCaster));
            }
        }
    }
}
