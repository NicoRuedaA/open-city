//! Material UI de la mira (`reticle.wesl`): un solo `MaterialNode` dibuja la cruz SDF
//! con su borde oscuro y el hitmarker de cuatro trazos. Sin CEF ni texturas: todo es
//! distancia con signo en el fragment shader, con antialiasing de un píxel de pantalla
//! pasado como uniforme (`1 / scale`), sin `fwidth()`.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui_render::ui_material::UiMaterial;

/// Uniforme de la mira. Todo `Vec4` para que el diseño coincida con `reticle.wesl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct ReticleUniform {
    /// x: forma (0..6), y: `gap`, z: `arm_length`, w: grosor.
    pub geometry: Vec4,
    /// x: radio del punto, y: radio de anillo/estrella/etc., z: puntas de estrella, w: `star_inner`.
    pub geometry2: Vec4,
    /// x: ancho del borde, y: mitad del quad en px de referencia, z: alfa base, w: px de referencia por px de pantalla.
    pub metrics: Vec4,
    /// RGBA lineal del relleno.
    pub fill: Vec4,
    /// RGBA lineal del borde oscuro.
    pub outline_color: Vec4,
    /// x: fuerza del hitmarker (0..1), y: inicio del trazo, z: largo, w: grosor.
    pub hit_a: Vec4,
    /// x: empuje hacia fuera del hitmarker.
    pub hit_b: Vec4,
    /// RGBA lineal del hitmarker.
    pub hit_color: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct ReticleMaterial {
    #[uniform(0)]
    pub params: ReticleUniform,
}

impl UiMaterial for ReticleMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/reticle.wesl".into()
    }
}
