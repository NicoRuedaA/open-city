//! Post-FX de game feel (`feel_postfx.wesl`, port de `arch_feel_postfx.gdshader`):
//! desenfoque radial por calidad, aberración cromática, viñeta, destello de impacto y arco
//! direccional de daño. Se cuelga de la cámara solo mientras algún valor sea distinto de cero;
//! corre después de [`crate::speed_blur::SpeedBlur`] y antes del revelado (`tonemapping`).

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

#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct FeelPostFx {
    /// x: desenfoque radial [0,1], y/z: centro UV, w: aberración cromática [0,1].
    pub blur: Vec4,
    /// x: viñeta [0,1], y: daño direccional [0,1], z/w: vector de pantalla.
    pub vignette: Vec4,
    /// RGBA del destello (lineal, alpha ya recortado).
    pub flash: Vec4,
    /// RGB del arco direccional.
    pub dir_color: Vec4,
    /// x: nivel de calidad (0 baja, 1 media, 2 alta, 3 épica), y: multiplicador global de calidad.
    pub quality: Vec4,
}

impl FullscreenMaterial for FeelPostFx {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/feel_postfx.wesl".into()
    }

    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system
            .in_set(Core3dSystems::PostProcess)
            .after(fullscreen_material_system::<crate::speed_blur::SpeedBlur>)
            .before(tonemapping)
    }
}
