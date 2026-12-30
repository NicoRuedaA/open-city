//! Post-FX de la mira de francotirador (`rifle_scope.wesl`): bisel, iris, lente, retícula y
//! cruz roja. Se cuelga de la cámara solo mientras la mira es visible; corre después de
//! [`super::feel_postfx::FeelPostFx`] y antes del revelado (`tonemapping`).

use bevy::core_pipeline::{
    Core3dSystems,
    fullscreen_material::{FullscreenMaterial, fullscreen_material_system},
    tonemapping::tonemapping,
};
use bevy::ecs::{
    schedule::{IntoScheduleConfigs, ScheduleConfigs},
    system::BoxedSystem,
};
use bevy::prelude::*;
use bevy::render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType};
use bevy::shader::ShaderRef;

/// Uniformes de la mira empaquetados en tres `Vec4` para el shader:
/// - `a = (centro.x, centro.y, aspecto, radio_interior)`
/// - `b = (radio_exterior, opacidad_viñeta, eyebox.x, eyebox.y)`
/// - `c = (desenfoque_con_signo, iris, escala_cruz, lite 0/1)`
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct RifleScope {
    pub a: Vec4,
    pub b: Vec4,
    pub c: Vec4,
}

impl FullscreenMaterial for RifleScope {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/rifle_scope.wesl".into()
    }

    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system
            .in_set(Core3dSystems::PostProcess)
            .after(fullscreen_material_system::<crate::feel_postfx::FeelPostFx>)
            .before(tonemapping)
    }
}
