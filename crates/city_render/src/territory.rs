//! Dibujo del territorio (`city_proto::territory`): las mallas de cada tesela, hechas fuera del hilo
//! principal, y los pocos materiales que comparten todas.
//!
//! Todo sale en metros desde la esquina de su tesela y con la altura de verdad: quien lo coloca solo
//! tiene que llevarlo a esa esquina.

pub mod decks;
pub mod ground;
pub mod landmarks;
pub mod props;
pub mod shells;
pub mod trees;

use crate::facade_materials::{dressed, own_texture, polyhaven_texture};
use crate::lawn::{Lawn, LawnMaterial};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;

/// De qué está hecha una malla. El color va en los vértices: así un material vale para muchas casas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Skin {
    Road,
    RoadPatchDark,
    RoadPatchLight,
    Cover,
    Grime,
    Walk,
    Flags,
    Kerb,
    Yard,
    /// Hierba, matorral, campo y bosque: el color del vértice dice cuánta tierra asoma, lo seca que está y lo clara
    /// que es la tierra.
    Lawn,
    Earth,
    Rock,
    Ballast,
    Paint,
    YellowPaint,
    Pool,
    /// Sin textura.
    Plain,
    /// Acabado de las fachadas del generador (`palma_…`), sin su tono.
    Facade(&'static str),
    /// Hojas: láminas recortadas.
    Leaves(&'static str),
    Bark,
    PalmBark,
    PalmFrond,
    Bulb,
}

impl Skin {
    /// La pintura, el desgaste a ras de suelo y los cristales van pegados a otra cosa: su sombra no se ve.
    pub fn casts_shadow(self) -> bool {
        !matches!(
            self,
            Skin::Road
                | Skin::RoadPatchDark
                | Skin::RoadPatchLight
                | Skin::Cover
                | Skin::Grime
                | Skin::Walk
                | Skin::Flags
                | Skin::Yard
                | Skin::Paint
                | Skin::YellowPaint
                | Skin::Pool
                | Skin::Bulb
        ) && !matches!(self, Skin::Facade(n) if !crate::facade_materials::casts_shadow(n))
    }
}

/// Una malla y su material.
#[derive(Debug, Clone)]
pub struct Layer {
    pub skin: Skin,
    pub mesh: Mesh,
}

/// Vértices que se van juntando.
#[derive(Debug, Default, Clone)]
pub struct Buffer {
    pub pos: Vec<[f32; 3]>,
    pub nor: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub tan: Vec<[f32; 4]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

impl Buffer {
    pub fn vertex(&mut self, pos: [f32; 3], nor: [f32; 3], uv: [f32; 2], tan: [f32; 4], col: [f32; 4]) -> u32 {
        self.pos.push(pos);
        self.nor.push(nor);
        self.uv.push(uv);
        self.tan.push(tan);
        self.col.push(col);
        self.pos.len() as u32 - 1
    }

    /// Cara plana de tres o cuatro puntos, antihoraria vista desde fuera, con la textura en metros.
    pub fn face(&mut self, p: &[Vec3], col: [f32; 4]) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let t = if n.y.abs() < 0.9 { Vec3::new(n.z, 0.0, -n.x).normalize_or(Vec3::X) } else { Vec3::X };
        let down = -n.cross(t);
        let first = self.pos.len() as u32;
        for q in p {
            self.vertex(q.to_array(), n.to_array(), [q.dot(t), q.dot(down)], [t.x, t.y, t.z, 1.0], col);
        }
        self.idx.extend((1..p.len() as u32 - 1).flat_map(|k| [first, first + k, first + k + 1]));
    }

    /// Caja girada `yaw` alrededor de su centro.
    pub fn block(&mut self, center: Vec3, size: Vec3, yaw: f32, col: [f32; 4]) {
        let turn = Quat::from_rotation_y(yaw);
        let h = size / 2.0;
        let c = |x: f32, y: f32, z: f32| center + turn * (Vec3::new(x, y, z) * h);
        for q in [
            [c(-1.0, -1.0, 1.0), c(1.0, -1.0, 1.0), c(1.0, 1.0, 1.0), c(-1.0, 1.0, 1.0)],
            [c(1.0, -1.0, -1.0), c(-1.0, -1.0, -1.0), c(-1.0, 1.0, -1.0), c(1.0, 1.0, -1.0)],
            [c(1.0, -1.0, 1.0), c(1.0, -1.0, -1.0), c(1.0, 1.0, -1.0), c(1.0, 1.0, 1.0)],
            [c(-1.0, -1.0, -1.0), c(-1.0, -1.0, 1.0), c(-1.0, 1.0, 1.0), c(-1.0, 1.0, -1.0)],
            [c(-1.0, 1.0, 1.0), c(1.0, 1.0, 1.0), c(1.0, 1.0, -1.0), c(-1.0, 1.0, -1.0)],
        ] {
            self.face(&q, col);
        }
    }

    /// Tronco de cono entre dos puntos.
    pub fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, sides: u32, col: [f32; 4]) {
        let dir = (b - a).normalize_or(Vec3::Y);
        let (x, first) = (dir.any_orthonormal_vector(), self.pos.len() as u32);
        let z = dir.cross(x);
        for (end, r, v) in [(a, ra, 0.0), (b, rb, a.distance(b))] {
            for k in 0..=sides {
                let t = k as f32 / sides as f32;
                let out = x * (t * std::f32::consts::TAU).cos() + z * (t * std::f32::consts::TAU).sin();
                self.vertex((end + out * r).to_array(), out.to_array(), [t, v / 1.4], [dir.x, dir.y, dir.z, 1.0], col);
            }
        }
        for k in 0..sides {
            let (p, q) = (first + k, first + sides + 1 + k);
            self.idx.extend([p, p + 1, q, p + 1, q + 1, q]);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tan)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Mallas que se juntan por material.
#[derive(Debug, Default)]
pub struct Layers(pub std::collections::BTreeMap<Skin, Buffer>);

impl Layers {
    pub fn of(&mut self, skin: Skin) -> &mut Buffer {
        self.0.entry(skin).or_default()
    }

    pub fn finish(self) -> Vec<Layer> {
        self.0.into_iter().filter(|(_, b)| !b.is_empty()).map(|(skin, b)| Layer { skin, mesh: b.mesh() }).collect()
    }
}

/// Los materiales del territorio, uno por [`Skin`].
#[derive(Resource)]
pub struct Skins {
    plain: HashMap<Skin, Handle<StandardMaterial>>,
    pub lawn: Handle<LawnMaterial>,
}

/// Los acabados de fachada que se usan, y cuánto brilla cada uno lo sabe [`dressed`].
pub(crate) const FACADES: [&str; 19] = [
    "palma_sillar", "palma_mares", "palma_mamposteria", "palma_teja", "palma_piedra", "palma_madera", "palma_tablas", "palma_cristal", "palma_hierro", "palma_revoco", "palma_persiana", "palma_toldo",
    "palma_rotulo_0", "palma_rotulo_1", "palma_rotulo_2", "palma_rotulo_3", "palma_rotulo_4", "palma_rotulo_5", "palma_rotulo_6",
];
const LEAVES: [&str; 3] = ["seto_verde", "seto_plata", "platano_hojas_diff"];

impl Skins {
    /// `pale_slabs`: las losas de las calles peatonales, claras y en hiladas rectas.
    pub fn new(commands: &mut Commands, materials: &mut Assets<StandardMaterial>, lawns: &mut Assets<LawnMaterial>, assets: &AssetServer, pale_slabs: bool) -> Self {
        let grey = |v: f32| Color::srgb(v, v, v);
        let ground = |set: &str, tint: Color, per_m: f32| {
            let arm = polyhaven_texture(assets, &format!("{set}_arm"), false);
            StandardMaterial {
                base_color: tint,
                base_color_texture: Some(polyhaven_texture(assets, &format!("{set}_albedo"), true)),
                normal_map_texture: Some(polyhaven_texture(assets, &format!("{set}_nor"), false)),
                metallic_roughness_texture: Some(arm.clone()),
                occlusion_texture: Some(arm),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(per_m)),
                ..default()
            }
        };
        let own = |set: &str, tint: Color, per_m: f32| {
            let arm = own_texture(assets, &format!("{set}_arm"), false);
            StandardMaterial {
                base_color_texture: Some(own_texture(assets, &format!("{set}_albedo"), true)),
                normal_map_texture: Some(own_texture(assets, &format!("{set}_nor"), false)),
                metallic_roughness_texture: Some(arm.clone()),
                occlusion_texture: Some(arm),
                uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(per_m)),
                base_color: tint,
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }
        };
        let vegetal = |name: &str, srgb: bool| crate::facade_materials::repeated_texture(assets, format!("vegetation/tex/{name}.ktx2"), srgb);
        let earth = || {
            let arm = vegetal("tierra_arm", false);
            StandardMaterial {
                base_color_texture: Some(vegetal("tierra_albedo", true)),
                normal_map_texture: Some(vegetal("tierra_nor", false)),
                metallic_roughness_texture: Some(arm.clone()),
                occlusion_texture: Some(arm),
                perceptual_roughness: 1.0,
                metallic: 0.0,
                uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(0.5)),
                ..default()
            }
        };
        let paint = |tint: Color| StandardMaterial {
            base_color: tint,
            base_color_texture: Some(polyhaven_texture(assets, "pintura_albedo", true)),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 0.75,
            uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(0.5)),
            ..default()
        };
        let mut plain: HashMap<Skin, StandardMaterial> = HashMap::from([
            (Skin::Road, ground("asfalto", Color::srgb(0.88, 0.88, 0.89), 0.25)),
            (Skin::RoadPatchDark, ground("asfalto", Color::srgb(0.70, 0.70, 0.72), 0.40)),
            (Skin::RoadPatchLight, ground("asfalto", Color::srgb(0.97, 0.96, 0.95), 0.40)),
            (
                Skin::Cover,
                StandardMaterial {
                    base_color_texture: Some(polyhaven_texture(assets, "tapa_albedo", true)),
                    normal_map_texture: Some(polyhaven_texture(assets, "tapa_nor", false)),
                    alpha_mode: AlphaMode::Mask(0.5),
                    metallic: 0.5,
                    perceptual_roughness: 0.55,
                    ..default()
                },
            ),
            (
                Skin::Grime,
                StandardMaterial {
                    base_color_texture: Some(own_texture(assets, "suciedad_albedo", true)),
                    metallic_roughness_texture: Some(own_texture(assets, "suciedad_arm", false)),
                    perceptual_roughness: 1.0,
                    alpha_mode: AlphaMode::Blend,
                    ..default()
                },
            ),
            (Skin::Walk, ground("acera", Color::srgb(0.84, 0.83, 0.82), 0.25)),
            // Losas peatonales mate en seco (piedra clara), y al llover Wettable las pule y oscurece.
            (
                Skin::Flags,
                StandardMaterial {
                    base_color: Color::srgb(1.30, 1.26, 1.18),
                    base_color_texture: Some(polyhaven_texture(assets, "losas_albedo", true)),
                    normal_map_texture: Some(polyhaven_texture(assets, "losas_nor", false)),
                    occlusion_texture: Some(polyhaven_texture(assets, "losas_arm", false)),
                    perceptual_roughness: 0.88,
                    reflectance: 0.25,
                    metallic: 0.0,
                    uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(1.0 / 4.8)),
                    ..default()
                },
            ),
            (Skin::Kerb, ground("acera", Color::srgb(1.0, 0.99, 0.97), 0.25)),
            (Skin::Yard, own("hormigon", Color::srgb(0.77, 0.72, 0.63), 0.25)),
            (Skin::Earth, earth()),
            (Skin::Ballast, StandardMaterial { base_color: grey(0.72), ..earth() }),
            (Skin::Rock, own("piedra", Color::srgb(0.90, 0.87, 0.80), 0.2)),
            (Skin::Paint, paint(Color::srgb(0.96, 0.96, 0.95))),
            (Skin::YellowPaint, paint(Color::srgb(0.95, 0.72, 0.16))),
            (
                Skin::Pool,
                StandardMaterial {
                    base_color: Color::srgb(0.16, 0.50, 0.58),
                    perceptual_roughness: 0.08,
                    normal_map_texture: Some(polyhaven_texture(assets, "agua_nor", false)),
                    uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(0.4)),
                    ..default()
                },
            ),
            (Skin::Plain, StandardMaterial { perceptual_roughness: 0.88, reflectance: 0.3, ..default() }),
            (
                Skin::Bark,
                StandardMaterial {
                    base_color_texture: Some(vegetal("platano_albedo", true)),
                    normal_map_texture: Some(vegetal("platano_nor", false)),
                    perceptual_roughness: 0.95,
                    ..default()
                },
            ),
            (
                Skin::PalmBark,
                StandardMaterial {
                    base_color_texture: Some(vegetal("palmera_tronco_diff", true)),
                    normal_map_texture: Some(vegetal("palmera_tronco_nor", false)),
                    perceptual_roughness: 0.94,
                    ..default()
                },
            ),
            (
                Skin::PalmFrond,
                StandardMaterial {
                    normal_map_texture: Some(vegetal("palmera_nor", false)),
                    perceptual_roughness: 0.84,
                    reflectance: 0.24,
                    cull_mode: None,
                    ..default()
                },
            ),
            (Skin::Bulb, StandardMaterial { base_color: Color::srgb(0.92, 0.92, 0.88), perceptual_roughness: 0.15, ..default() }),
        ]);
        if pale_slabs {
            plain.insert(Skin::Flags, StandardMaterial { reflectance: 0.25, ..own("enlosado", Color::WHITE, 0.25) });
        }
        plain.extend(FACADES.into_iter().filter_map(|n| Some((Skin::Facade(n), dressed(assets, n, Color::WHITE)?))));
        plain.extend(LEAVES.into_iter().map(|n| {
            // Las dos caras se iluminan como la copa entera, no como un papel.
            let leaf = StandardMaterial { base_color_texture: Some(vegetal(n, true)), alpha_mode: AlphaMode::Mask(0.35), perceptual_roughness: 0.72, reflectance: 0.35, cull_mode: None, ..default() };
            (Skin::Leaves(n), leaf)
        }));
        let plain: HashMap<Skin, Handle<StandardMaterial>> = plain.into_iter().map(|(k, m)| (k, materials.add(m))).collect();
        for skin in [Skin::Road, Skin::RoadPatchDark, Skin::RoadPatchLight, Skin::Walk, Skin::Flags, Skin::Kerb, Skin::Yard, Skin::Paint, Skin::YellowPaint] {
            crate::weather::Wettable::note(commands, &plain[&skin]);
        }
        crate::weather::note_bulb(commands, &plain[&Skin::Bulb], LinearRgba::BLACK, LinearRgba::rgb(9000.0, 6200.0, 3400.0));
        crate::glass::Panes::note(commands, &plain[&Skin::Facade(crate::glass::NAME)]);
        let load = |map: &str, srgb| own_texture(assets, &format!("suelo_parque_{map}"), srgb);
        let lawn = lawns.add(LawnMaterial {
            base: StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.25, ..default() },
            extension: Lawn { albedo: load("albedo", true), relief: load("nor", false), arm: load("arm", false) },
        });
        Self { plain, lawn }
    }

    /// Pone el material de `skin` a una malla.
    pub fn dress(&self, e: &mut EntityCommands, skin: Skin) {
        if skin == Skin::Lawn {
            e.insert(MeshMaterial3d(self.lawn.clone()));
        } else {
            e.insert(MeshMaterial3d(self.plain[&skin].clone()));
        }
        if !skin.casts_shadow() {
            e.insert(bevy::light::NotShadowCaster);
        }
    }

    pub fn plain(&self) -> Handle<StandardMaterial> {
        self.plain[&Skin::Plain].clone()
    }
}

/// Azar estable de una semilla y un turno, de 0 a 1.
pub(crate) fn chance(seed: u64, turn: u64) -> f32 {
    let mut x = seed ^ turn.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Color sRGB, para los vértices.
pub(crate) fn linear(r: f32, g: f32, b: f32) -> [f32; 4] {
    let c = Color::srgb(r, g, b).to_linear();
    [c.red, c.green, c.blue, 1.0]
}
