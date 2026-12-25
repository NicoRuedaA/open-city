//! Aura que rodea a los que combaten en la plaza (`city_app::aura`): material de la llamarada
//! y de las ondas del suelo (aura.wesl).

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct AuraMaterial {
    /// Color y fuerza: 0 apagada, 1 normal, más al rematar.
    #[uniform(0)]
    pub color: LinearRgba,
    /// 1 si son las ondas del suelo, destello (0 a 1), semilla y noche (0 a 1).
    #[uniform(0)]
    pub params: Vec4,
}

impl Material for AuraMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/aura.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &bevy::pbr::MaterialPipeline, d: &mut bevy::render::render_resource::RenderPipelineDescriptor, _: &bevy::mesh::MeshVertexBufferLayoutRef, _: bevy::pbr::MaterialPipelineKey<Self>) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

pub(crate) fn plugin(app: &mut App) {
    bevy::asset::embedded_asset!(app, "aura.wesl");
    app.add_plugins(MaterialPlugin::<AuraMaterial>::default());
}
