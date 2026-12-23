//! Bordes borrosos al ir deprisa (`speed_blur.wesl`). Se cuelga de la cámara;
//! sin el componente no cuesta nada.

use bevy::core_pipeline::fullscreen_material::FullscreenMaterial;
use bevy::prelude::*;
use bevy::render::{extract_component::ExtractComponent, render_resource::ShaderType, RenderApp};
use bevy::shader::ShaderRef;

#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct SpeedBlur {
    /// x: fuerza [0, 1].
    pub params: Vec4,
}

impl FullscreenMaterial for SpeedBlur {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/speed_blur.wesl".into()
    }
}
