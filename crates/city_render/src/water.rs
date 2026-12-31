//! Agua del estanque del monumento: material propio y salpicaduras.

use crate::destruction::Puff;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use city_proto::city::WaterLook;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Altura de la lámina de agua.
pub const LEVEL_M: f32 = 0.30;

pub type WaterMaterial = ExtendedMaterial<StandardMaterial, Water>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Water {
    /// Últimas cosas que han caído: x, z, instante y fuerza.
    #[uniform(100)]
    pub drops: [Vec4; 16],
    /// Qué agua es (0 estanque, 1 fuente, 2 río) y la noche, de 0 a 1.
    #[uniform(103)]
    pub look: Vec4,
    /// Color propio de un río, lineal; con w = 0, el de siempre.
    #[uniform(104)]
    pub tint: Vec4,
    #[texture(101)]
    #[sampler(102)]
    pub waves: Handle<Image>,
}

impl MaterialExtension for Water {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/water.wesl".into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://city_render/water.wesl".into()
    }
}

/// Lámina de agua que aún no tiene su material.
#[derive(Component)]
pub struct Pool {
    /// Altura de la superficie.
    pub level: f32,
    /// Sin nada, el estanque del monumento.
    pub look: Option<WaterLook>,
    pub color: Option<[f32; 3]>,
}

/// Algo ha caído al agua.
#[derive(Message, Debug, Clone, Copy)]
pub struct Splash {
    /// Dónde, a la altura del agua.
    pub pos: Vec3,
    /// 1 = un bloque de piedra; 0,1 = una zancada.
    pub strength: f32,
}

pub fn dress_pool(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    amb: Res<crate::weather::Ambience>,
    q: Query<(Entity, &Pool), Without<MeshMaterial3d<WaterMaterial>>>,
) {
    for (e, pool) in &q {
        let kind = match pool.look {
            None => 0.0,
            Some(WaterLook::Fountain) => 1.0,
            Some(WaterLook::Pool) => 1.25,
            Some(WaterLook::River) => 2.0,
        };
        let mat = materials.add(WaterMaterial {
            base: StandardMaterial { perceptual_roughness: 0.07, reflectance: 0.5, ..default() },
            extension: Water { drops: [Vec4::ZERO; 16], look: Vec4::new(kind, if pool.look == Some(WaterLook::Pool) { 0.0 } else { amb.night }, 0.0, 0.0), tint: pool.color.map_or(Vec4::ZERO, |c| Vec3::from(c).extend(1.0)), waves: crate::facade_materials::polyhaven_texture(&assets, "agua_nor", false) },
        });
        commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(mat));
    }
}

/// De noche los focos del fondo alumbran las fuentes.
pub fn light_pools(amb: Res<crate::weather::Ambience>, mut materials: ResMut<Assets<WaterMaterial>>, mut shown: Local<i32>) {
    let step = (amb.night * 48.0).round() as i32;
    if step == *shown {
        return;
    }
    *shown = step;
    let fountains: Vec<_> = materials.iter().filter(|(_, m)| m.extension.look.x == 1.0).map(|(id, _)| id).collect();
    for id in fountains {
        if let Some(mut m) = materials.get_mut(id) {
            m.extension.look.y = step as f32 / 48.0;
        }
    }
}

/// Ondas en la superficie y gotas en el aire.
pub fn splash(
    mut commands: Commands,
    time: Res<Time>,
    mut next: Local<usize>,
    mut events: MessageReader<Splash>,
    pools: Query<(&Pool, &MeshMaterial3d<WaterMaterial>)>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    if events.is_empty() {
        return;
    }
    // Como mucho unas pocas por fotograma: un derrumbe tira cientos.
    for s in events.read().take(6) {
        for (_, mat) in pools.iter().filter(|(p, _)| (p.level - s.pos.y).abs() < 0.5) {
            if let Some(mut mat) = materials.get_mut(&mat.0) {
                mat.extension.drops[*next] = Vec4::new(s.pos.x, s.pos.z, time.elapsed_secs_wrapped(), s.strength.min(1.2));
            }
        }
        *next = (*next + 1) % 16;
        if s.strength < 0.2 {
            continue;
        }
        let k = s.strength.min(1.2);
        for i in 0..(3.0 + 7.0 * k) as u32 {
            let a = i as f32 * 2.4 + s.pos.x * 7.0;
            let r = crate::shape::chance((s.pos.x * 91.0) as i32 as u32 ^ ((s.pos.z * 57.0) as i32 as u32) << 8 ^ i);
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let vel = out * (0.5 + 1.3 * r) * (0.6 + k) + Vec3::Y * (1.8 + 3.6 * r) * (0.5 + 0.7 * k);
            let mut puff = Puff::new(vel, 0.16 + 0.32 * k * r, 0.5 + 0.9 * k, 0.55 + 0.35 * r, [0.86, 0.92, 0.94], 0.62);
            // Cae como agua, no sube como humo.
            puff.rise = -7.5;
            puff.drag = 0.4;
            puff.seed = i * 97 + (r * 1000.0) as u32;
            commands.spawn((puff, Transform::from_translation((s.pos + Vec3::Y * 0.05) + out * 0.2 * k), Visibility::default()));
        }
    }
}
