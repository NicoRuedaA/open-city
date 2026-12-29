//! El revelado de las ciudades con `[sky]` (`reveal.wesl`), en vez de la curva del motor. Va en la cámara, que lleva
//! entonces `Tonemapping::None`.

use bevy::core_pipeline::fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin};
use bevy::core_pipeline::{tonemapping::tonemapping, Core3dSystems};
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::BoxedSystem;
use bevy::post_process::bloom::bloom;
use bevy::prelude::*;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::ShaderType;
use bevy::render::RenderApp;
use bevy::shader::ShaderRef;

#[derive(Component, ExtractComponent, ShaderType, Clone, Copy, Debug, PartialEq)]
#[extract_app(RenderApp)]
pub struct Reveal {
    /// Contraste, saturación, esquinas y tono cálido.
    pub look: Vec4,
}

impl Default for Reveal {
    fn default() -> Self {
        Self { look: Vec4::new(1.22, 1.18, 0.38, 1.0) }
    }
}

impl FullscreenMaterial for Reveal {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/reveal.wesl".into()
    }

    /// Con el resplandor ya puesto, y antes de suavizar los bordes.
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system.in_set(Core3dSystems::PostProcess).after(bloom).before(tonemapping)
    }
}

pub(crate) fn plugin(app: &mut App) {
    bevy::asset::embedded_asset!(app, "reveal.wesl");
    app.add_plugins(FullscreenMaterialPlugin::<Reveal>::default());
}
