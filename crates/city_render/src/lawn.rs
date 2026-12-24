//! Suelo de los jardines: hierba y tierra en un solo material.
//!
//! Las capas de `suelo_parque_*.ktx2` son césped y tierra pisada, en ese
//! orden (tools/materials/generate_realista.py). El color del vértice lleva
//! cuánta tierra asoma, lo seca que está la hierba y un azar suave.

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

pub type LawnMaterial = ExtendedMaterial<StandardMaterial, Lawn>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Lawn {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub albedo: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    pub relief: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    pub arm: Handle<Image>,
}

impl MaterialExtension for Lawn {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/lawn.wesl".into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://city_render/lawn.wesl".into()
    }
}

/// Malla de jardín que aún no tiene su material.
#[derive(Component)]
pub struct LawnGround;

type Undressed = (With<LawnGround>, Without<MeshMaterial3d<LawnMaterial>>);

pub fn dress_lawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut materials: ResMut<Assets<LawnMaterial>>,
    mut shared: Local<Option<Handle<LawnMaterial>>>,
    q: Query<Entity, Undressed>,
) {
    for e in &q {
        let mat = shared.get_or_insert_with(|| {
            let load = |map: &str, srgb| crate::facade_materials::own_texture(&assets, &format!("suelo_parque_{map}"), srgb);
            materials.add(LawnMaterial {
                base: StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.25, ..default() },
                extension: Lawn { albedo: load("albedo", true), relief: load("nor", false), arm: load("arm", false) },
            })
        });
        commands.entity(e).insert(MeshMaterial3d(mat.clone()));
    }
}
