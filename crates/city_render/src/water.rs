//! Agua del estanque del monumento: material propio y salpicaduras.

use crate::destruction::Puff;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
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
pub struct Pool;

/// Algo ha caído al agua.
#[derive(Message, Debug, Clone, Copy)]
pub struct Splash {
    pub pos: Vec3,
    /// 1 = un bloque de piedra; 0,1 = una zancada.
    pub strength: f32,
}

pub fn dress_pool(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    q: Query<Entity, (With<Pool>, Without<MeshMaterial3d<WaterMaterial>>)>,
) {
    for e in &q {
        let mat = materials.add(WaterMaterial {
            base: StandardMaterial { perceptual_roughness: 0.07, reflectance: 0.5, ..default() },
            extension: Water { drops: [Vec4::ZERO; 16], waves: crate::facade_materials::polyhaven_texture(&assets, "agua_nor", false) },
        });
        commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(mat));
    }
}

/// Ondas en la superficie y gotas en el aire.
pub fn splash(
    mut commands: Commands,
    time: Res<Time>,
    mut next: Local<usize>,
    mut events: MessageReader<Splash>,
    pools: Query<&MeshMaterial3d<WaterMaterial>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    if events.is_empty() {
        return;
    }
    let Some(mut mat) = pools.iter().next().and_then(|h| materials.get_mut(&h.0)) else {
        events.clear();
        return;
    };
    // Como mucho unas pocas por fotograma: un derrumbe tira cientos.
    for s in events.read().take(6) {
        mat.extension.drops[*next] = Vec4::new(s.pos.x, s.pos.z, time.elapsed_secs_wrapped(), s.strength.min(1.2));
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
            commands.spawn((puff, Transform::from_translation(crate::destruction::on_ground(s.pos.x, s.pos.z) + Vec3::Y * (LEVEL_M + 0.05) + out * 0.2 * k), Visibility::default()));
        }
    }
}
