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
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use city_stream::{Collapsing, DamageMark, Debris, RubbleMound, StructActive, StructMesh};
use std::collections::HashMap;

/// Techo de partículas de polvo/humo/fuego vivas a la vez.
pub const MAX_PUFFS: usize = 170;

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
    age: f32,
}

impl Puff {
    pub fn new(vel: Vec3, size: f32, grow: f32, life: f32, color: [f32; 3], alpha: f32) -> Self {
        Self { vel, size, grow, life, color, alpha, drag: 1.6, rise: 0.0, age: 0.0 }
    }
    pub fn dust(pos: Vec3, vel: Vec3, size: f32, tint: [f32; 3]) -> (Self, Transform) {
        // Polvo de obra: gris cálido teñido por el material que rompe.
        let color = [
            tint[0] * 0.45 + 0.42,
            tint[1] * 0.45 + 0.38,
            tint[2] * 0.45 + 0.33,
        ];
        (
            Self { drag: 1.1, rise: 0.25, ..Self::new(vel, size, size * 1.7, 1.9, color, 0.5) },
            Transform::from_translation(pos),
        )
    }
}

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

/// Recursos gráficos compartidos del FX, creados a la primera necesidad.
#[derive(Resource, Default)]
pub struct FxAssets {
    quad: Option<Handle<Mesh>>,
    puff_texture: Option<Handle<Image>>,
    scorch_texture: Option<Handle<Image>>,
    /// Materiales de partícula por (color, alfa en pasos, textura).
    puff_materials: HashMap<([u8; 3], u8, bool), Handle<StandardMaterial>>,
    chunk_material: Option<Handle<StandardMaterial>>,
    /// Plantillas de fragmento por (variante, color cuantizado).
    chunk_meshes: HashMap<(u8, [u8; 3]), Handle<Mesh>>,
    mound_meshes: HashMap<(u8, [u8; 3]), Handle<Mesh>>,
    crack_material: Option<Handle<StandardMaterial>>,
}

fn quantize(c: [f32; 3]) -> [u8; 3] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn radial_texture(images: &mut Assets<Image>, scorch: bool) -> Handle<Image> {
    // 256 px y grumo suave de baja frecuencia (v7): a 96 px con ruido
    // angular agudo salían manchas negras pixeladas (Nico, 2026-12-20).
    const N: u32 = 256;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = ((x as f32 + 0.5) / N as f32 * 2.0 - 1.0, (y as f32 + 0.5) / N as f32 * 2.0 - 1.0);
            let r = (dx * dx + dy * dy).sqrt();
            let blotch = 0.86
                + 0.08 * (dx * 3.1 + dy * 1.7).sin()
                + 0.06 * (dx * 5.3 - dy * 4.1 + 1.3).sin()
                + 0.04 * (dx * 8.7 + dy * 6.9 + 2.1).sin();
            let edge = (1.0 - r * blotch).clamp(0.0, 1.0);
            let smooth = edge * edge * (3.0 - 2.0 * edge);
            let a = if scorch { smooth.powf(1.5) } else { smooth.powf(1.25) };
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
    fn puff_material(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        images: &mut Assets<Image>,
        color: [f32; 3],
        alpha: f32,
        scorch: bool,
    ) -> Handle<StandardMaterial> {
        let step = (alpha.clamp(0.0, 1.0) * 32.0).round() as u8;
        let key = (quantize(color), step, scorch);
        if let Some(h) = self.puff_materials.get(&key) {
            return h.clone();
        }
        let texture = if scorch {
            self.scorch_texture
                .get_or_insert_with(|| radial_texture(images, true))
                .clone()
        } else {
            self.puff_texture
                .get_or_insert_with(|| radial_texture(images, false))
                .clone()
        };
        let h = materials.add(StandardMaterial {
            base_color: Color::srgba(color[0], color[1], color[2], step as f32 / 32.0),
            base_color_texture: Some(texture),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            depth_bias: if scorch { 2.0 } else { 0.0 },
            ..default()
        });
        self.puff_materials.insert(key, h.clone());
        h
    }

    fn quad(&mut self, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.quad
            .get_or_insert_with(|| meshes.add(Rectangle::new(1.0, 1.0)))
            .clone()
    }

    fn chunk(
        &mut self,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        variant: u8,
        color: [f32; 3],
    ) -> (Handle<Mesh>, Handle<StandardMaterial>) {
        let mat = self
            .chunk_material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: Color::WHITE,
                    perceptual_roughness: 0.96,
                    ..default()
                })
            })
            .clone();
        let key = (variant % 12, quantize(color));
        let mesh = self
            .chunk_meshes
            .entry(key)
            .or_insert_with(|| meshes.add(chunk_mesh(key.0, color)))
            .clone();
        (mesh, mat)
    }
}

/// RNG determinista (xorshift32), igual que en `city_physics::debris`.
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        let mut x = if self.0 == 0 { 0x9e37_79b9 } else { self.0 };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    fn f32(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
}

fn srgb_to_linear(c: [f32; 3]) -> [f32; 4] {
    let l = Color::srgb(c[0], c[1], c[2]).to_linear();
    [l.red, l.green, l.blue, 1.0]
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Fragmento irregular de tamaño unidad: caja con vértices desplazados y una
/// esquina desportillada. La cara +Z lleva el color de la primitiva de
/// origen (fachada/persiana/balcón); las demás, color de fractura (mortero
/// pálido teñido) y la trasera tono de interior. Sin texturas en los
/// edificios (color plano por primitiva), este es el detalle máximo fiel.
fn chunk_mesh(variant: u8, color: [f32; 3]) -> Mesh {
    let mut rng = Rng(0x1234_5678 ^ (variant as u32).wrapping_mul(0x9e37_79b9));
    // 8 esquinas de la caja unidad, apenas desplazadas (v6): con ±0,14 y
    // el desportillado de 0,34 los fragmentos salían cuñas y pináculos
    // triangulares imposibles, sobre todo escalados finos (Nico,
    // 2026-12-20). Fragmento creíble = bloque romo con caras de fractura.
    let mut corner = [[0.0f32; 3]; 8];
    for (i, c) in corner.iter_mut().enumerate() {
        for (axis, v) in c.iter_mut().enumerate() {
            let base = if (i >> axis) & 1 == 1 { 0.5 } else { -0.5 };
            *v = base + rng.range(-0.07, 0.07);
        }
    }
    // Una esquina de la cara exterior ligeramente desportillada.
    let chip = 4 + (variant as usize % 4);
    corner[chip][2] -= 0.10;
    corner[chip][0] *= 0.80;
    corner[chip][1] *= 0.80;

    // Fractura: mortero oscuro teñido por la pieza, no crema pálida (los
    // fragmentos salían blancos porque 5 de 6 caras eran casi crema).
    let fracture = mix(color, [0.46, 0.40, 0.33], 0.58);
    let inner = mix(color, [0.78, 0.70, 0.58], 0.38);
    // Caras (índices de esquina, color): +Z exterior, −Z interior, resto fractura.
    let faces: [([usize; 4], [f32; 3]); 6] = [
        ([4, 5, 7, 6], color),
        ([1, 0, 2, 3], inner),
        ([5, 1, 3, 7], mix(color, fracture, 0.35)),
        ([0, 4, 6, 2], mix(color, fracture, 0.35)),
        ([6, 7, 3, 2], fracture),
        ([0, 1, 5, 4], mix(fracture, [0.45, 0.42, 0.38], 0.35)),
    ];
    let (mut pos, mut nor, mut col, mut uv, mut idx) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (quad, face_color) in faces {
        let p: Vec<Vec3> = quad.iter().map(|&i| Vec3::from_array(corner[i])).collect();
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let base = pos.len() as u32;
        for (j, v) in p.iter().enumerate() {
            pos.push(v.to_array());
            nor.push(n.to_array());
            // Variación leve por vértice: la fractura no es un color plano.
            let shade = 0.72 + 0.30 * rng.f32();
            let c = face_color.map(|x| (x * shade).clamp(0.0, 1.0));
            col.push(srgb_to_linear(c));
            uv.push([0.0, 0.0]);
            let _ = j;
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// Visual de cada fragmento: hijo escalado con plantilla reutilizada (el
/// cuerpo físico no lleva escala, para no duplicarla en el colisionador).
pub fn add_debris_visuals(
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    q: Query<(Entity, &Debris), Added<Debris>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_deref_mut(), materials.as_deref_mut()) else {
        return;
    };
    for (e, d) in &q {
        let (mesh, mat) = fx.chunk(meshes, materials, (d.seed % 12) as u8, d.color);
        commands.spawn((
            Name::new("fragmento"),
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_scale(Vec3::from_array(d.size)),
            ChildOf(e),
        ));
    }
}

/// Crujido previo: el nodo se hunde, se desplaza y se inclina unos grados
/// sobre su centroide mientras dura el retardo, con temblor creciente y
/// polvo en la base. Nada flota: sigue apoyado hasta romperse.
pub fn animate_collapsing(
    time: Res<Time>,
    mut commands: Commands,
    mut dusted: Local<std::collections::HashSet<Entity>>,
    puffs: Query<(), With<Puff>>,
    mut q: Query<(Entity, &Collapsing, &mut Transform, &GlobalTransform)>,
) {
    let mut puff_budget = MAX_PUFFS.saturating_sub(puffs.iter().count());
    for (e, col, mut tf, gt) in &mut q {
        let u = (col.age / col.delay.max(0.01)).clamp(0.0, 1.0);
        let ease = u * u;
        let mut rng = Rng(col.seed);
        let axis = Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0)).normalize_or_zero();
        let shudder = (time.elapsed_secs() * 47.0 + col.seed as f32).sin() * 0.0035 * u;
        let tilt = Quat::from_axis_angle(axis, 0.038 * ease + shudder);
        let base_rot = Quat::from_array(col.base_rot);
        let rot = tilt * base_rot;
        // Rotar sobre el centroide del nodo, no sobre el origen de parcela.
        let pivot = Vec3::from_array(col.pivot);
        let sink = Vec3::new(axis.z, 0.0, -axis.x) * (0.13 * ease)
            + Vec3::Y * (-0.17 * ease + shudder * 2.0);
        tf.rotation = rot;
        tf.translation = Vec3::from_array(col.base_pos) + base_rot * pivot - rot * pivot + sink;
        // Polvo al empezar a ceder, en la base del nodo.
        if u > 0.25 && puff_budget > 0 && dusted.insert(e) {
            let base = gt.translation() + Vec3::from_array(col.pivot_world);
            for i in 0..3 {
                if puff_budget == 0 {
                    break;
                }
                puff_budget -= 1;
                let mut r = Rng(col.seed ^ (i * 7919));
                let pos = base.with_y(0.5) + Vec3::new(r.range(-2.5, 2.5), 0.0, r.range(-2.5, 2.5));
                let (puff, tf) = Puff::dust(
                    pos,
                    Vec3::new(r.range(-0.5, 0.5), r.range(0.2, 0.7), r.range(-0.5, 0.5)),
                    r.range(1.6, 2.6),
                    [0.75, 0.68, 0.58],
                );
                commands.spawn((puff, tf, Visibility::default()));
            }
        }
    }
    dusted.retain(|e| q.get(*e).is_ok());
}

/// Adjunta visual a partículas nuevas y las anima (billboard a cámara).
#[allow(clippy::too_many_arguments)]
pub fn step_puffs(
    time: Res<Time>,
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut images: Option<ResMut<Assets<Image>>>,
    camera: Query<&GlobalTransform, With<Camera3d>>,
    mut q: Query<(Entity, &mut Puff, &mut Transform, Option<&mut MeshMaterial3d<StandardMaterial>>)>,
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
        if puff.age >= puff.life {
            commands.entity(e).despawn();
            continue;
        }
        let u = puff.age / puff.life;
        let drag = (-puff.drag * dt).exp();
        puff.vel *= drag;
        puff.vel.y += puff.rise * dt;
        tf.translation += puff.vel * dt;
        if tf.translation.y < 0.25 {
            tf.translation.y = 0.25;
        }
        let size = puff.size + puff.grow * u;
        tf.scale = Vec3::splat(size);
        tf.rotation = cam_rot;
        // Alfa: entra rápido, sale suave. Material compartido por pasos.
        let fade = (u * 6.0).min(1.0) * (1.0 - u).powf(1.8);
        let mat = fx.puff_material(materials, images, puff.color, puff.alpha * fade, false);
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

/// Polvo de los fragmentos: al desprenderse (recién nacidos en alto), al
/// caer rápido y al impactar contra el suelo. La velocidad se estima del
/// delta de transform (este crate no depende de Avian). Techo por fotograma
/// y total de partículas.
pub fn debris_dust(
    time: Res<Time>,
    mut commands: Commands,
    mut seen: Local<HashMap<Entity, (Vec3, f32)>>,
    puffs: Query<(), With<Puff>>,
    debris: Query<(Entity, &Debris, &Transform)>,
) {
    let dt = time.delta_secs().max(1e-4);
    let mut budget = MAX_PUFFS.saturating_sub(puffs.iter().count()).min(5);
    let mut alive = std::collections::HashSet::new();
    for (e, d, tf) in &debris {
        alive.insert(e);
        let pos = tf.translation;
        match seen.insert(e, (pos, 0.0)) {
            None => {
                // Recién desprendido en alto: una bocanada pequeña (no todos).
                if budget > 0 && pos.y > 1.2 && d.seed % 3 == 0 {
                    budget -= 1;
                    let (puff, ptf) = Puff::dust(pos, Vec3::Y * 0.2, 0.9, d.color);
                    commands.spawn((puff, ptf, Visibility::default()));
                }
            }
            Some((prev, prev_vy)) => {
                let vel = (pos - prev) / dt;
                seen.insert(e, (pos, vel.y));
                if budget == 0 {
                    continue;
                }
                // Venía cayendo y de golpe deja de caer cerca del suelo.
                let impact = pos.y < 1.5 && prev_vy < -2.5 && vel.y > -1.0;
                let falling_fast = vel.length() > 8.0 && (d.seed.wrapping_add(time.elapsed_secs() as u32 * 60) % 23 == 0);
                if impact && d.seed % 2 == 0 {
                    budget -= 1;
                    let (mut puff, ptf) = Puff::dust(
                        pos.with_y(0.35),
                        Vec3::new(vel.x * 0.25, 0.55, vel.z * 0.25),
                        1.15,
                        d.color,
                    );
                    puff.life = 1.1;
                    commands.spawn((puff, ptf, Visibility::default()));
                } else if falling_fast {
                    budget -= 1;
                    let (mut puff, ptf) = Puff::dust(pos, Vec3::Y * 0.4, 0.8, d.color);
                    puff.life = 0.9;
                    puff.alpha = 0.22;
                    commands.spawn((puff, ptf, Visibility::default()));
                }
            }
        }
    }
    seen.retain(|e, _| alive.contains(e));
}

/// Montículo: crece en ~1,4 s con polvo y piedras sueltas encima; queda
/// asentado como resto del derrumbe.
#[derive(Component)]
pub struct MoundFx {
    age: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn add_mound_visuals(
    mut commands: Commands,
    mut fx: ResMut<FxAssets>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    q: Query<(Entity, &RubbleMound, &Transform), Added<RubbleMound>>,
    puffs: Query<(), With<Puff>>,
) {
    let (Some(meshes), Some(materials)) = (meshes.as_deref_mut(), materials.as_deref_mut()) else {
        return;
    };
    let mut puff_budget = MAX_PUFFS.saturating_sub(puffs.iter().count());
    for (e, mound, tf) in &q {
        let variant = (mound.seed % 8) as u8;
        let mesh = fx
            .mound_meshes
            .entry((variant, quantize(mound.color)))
            .or_insert_with(|| meshes.add(mound_mesh(variant, mound.color)))
            .clone();
        let (_, mat) = fx.chunk(meshes, materials, 0, mound.color);
        let group = commands
            .spawn((
                Name::new("montículo"),
                MoundFx { age: 0.0 },
                Transform::from_scale(Vec3::new(1.0, 0.08, 1.0)),
                Visibility::default(),
                ChildOf(e),
            ))
            .id();
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_scale(Vec3::new(mound.extent[0] * 0.5, mound.height_m, mound.extent[1] * 0.5)),
            ChildOf(group),
        ));
        // Piedras sueltas sobre la superficie (v7): más, de tamaños muy
        // dispares y tonos mezclados (fachada, mortero, ladrillo, gris),
        // no un montículo de cajas crema casi idénticas (Nico, 2026-12-20).
        let mut rng = Rng(mound.seed ^ 0x77aa);
        for _ in 0..42 {
            let (a, r) = (rng.range(0.0, std::f32::consts::TAU), rng.f32().sqrt() * 0.92);
            let (x, z) = (a.cos() * r, a.sin() * r);
            let y = mound_height(r) * mound.height_m;
            let roll = rng.f32();
            let tint = if roll < 0.40 {
                let shade = rng.range(0.78, 1.05);
                mound.color.map(|c| (c * shade).min(1.0))
            } else if roll < 0.65 {
                mix(mound.color, [0.52, 0.48, 0.42], 0.55)
            } else if roll < 0.85 {
                mix(mound.color, [0.58, 0.34, 0.24], 0.5)
            } else {
                mix(mound.color, [0.38, 0.37, 0.36], 0.55)
            };
            let (stone_mesh, stone_mat) =
                fx.chunk(meshes, materials, (rng.next() % 12) as u8, tint);
            // Muchos cascotes pequeños, pocos bloques grandes.
            let s = 0.06 + rng.f32().powi(2) * 0.42;
            commands.spawn((
                Mesh3d(stone_mesh),
                MeshMaterial3d(stone_mat),
                Transform::from_xyz(x * mound.extent[0] * 0.5, y + s * 0.2, z * mound.extent[1] * 0.5)
                    .with_rotation(Quat::from_euler(
                        EulerRot::XYZ,
                        rng.range(0.0, 3.0),
                        rng.range(0.0, 3.0),
                        rng.range(0.0, 3.0),
                    ))
                    .with_scale(Vec3::new(s * rng.range(0.7, 1.6), s * rng.range(0.35, 0.8), s * rng.range(0.6, 1.3))),
                ChildOf(group),
            ));
        }
        // Polvo asentado: velo claro sobre el suelo alrededor del
        // montículo, como queda tras un derrumbe (v7).
        commands.spawn((
            Name::new("polvo asentado"),
            Scorch {
                radius_m: mound.extent[0].max(mound.extent[1]) * 0.62,
                seed: mound.seed,
                strength: 0.32,
                color: [0.62, 0.57, 0.49],
            },
            Transform::from_xyz(tf.translation.x, 0.02, tf.translation.z)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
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
fn mound_mesh(variant: u8, color: [f32; 3]) -> Mesh {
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
    let (mut pos, mut nor, mut col, mut uv, mut idx) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut quad = |p: [Vec3; 4], shade: f32, tint: [f32; 3]| {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let base = pos.len() as u32;
        for v in p {
            pos.push(v.to_array());
            nor.push(n.to_array());
            col.push(srgb_to_linear(tint.map(|x| (x * shade).clamp(0.0, 1.0))));
            uv.push([0.0, 0.0]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    for ring in 0..RINGS {
        for seg in 0..SEG {
            let tint = if rng.f32() < 0.3 {
                mix(color, [0.60, 0.56, 0.50], 0.65)
            } else {
                color
            };
            quad(
                [
                    point(ring, seg),
                    point(ring, seg + 1),
                    point(ring + 1, seg + 1),
                    point(ring + 1, seg),
                ],
                rng.range(0.78, 1.05),
                tint,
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
        );
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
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
        let mat = fx.puff_material(materials, images, scorch.color, scorch.strength, true);
        commands.spawn((
            Name::new("quemado"),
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

/// Si el nodo marcado acaba colapsando, su marca desaparece con él.
pub fn cleanup_damage_marks(
    mut commands: Commands,
    marks: Query<(Entity, &DamageMark)>,
    nodes: Query<(&StructMesh, &StructActive)>,
) {
    if marks.is_empty() {
        return;
    }
    let collapsed: std::collections::HashSet<(city_types::ParcelId, city_types::StructuralNodeId)> =
        nodes
            .iter()
            .filter(|(_, a)| !a.0)
            .map(|(m, _)| (m.parcel, m.node))
            .collect();
    for (e, mark) in &marks {
        if collapsed.contains(&(mark.parcel, mark.node)) {
            commands.entity(e).despawn();
        }
    }
}
