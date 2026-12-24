//! Material de los escombros: cada cara rota enseña lo que hay dentro.
//!
//! Un solo material para todos los trozos (así se dibujan juntos). El color
//! de cada vértice tiñe la textura y su alfa dice qué capa toca.

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

pub type RubbleMaterial = ExtendedMaterial<StandardMaterial, Rubble>;

/// De qué está hecha una cara. Las siete primeras son las capas de
/// `escombro_*.ktx2` (tools/materials/generate_realista.py); el resto no
/// lleva textura.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Surface {
    Plaster = 0,
    Concrete = 1,
    Brick = 2,
    Rock = 3,
    Earth = 4,
    Tile = 5,
    /// Tablazón de un tejado, por debajo.
    Board = 6,
    Glass = 7,
    /// Color liso: raíces, hierros, huecos.
    #[default]
    Plain = 8,
}

impl Surface {
    /// Interior de un muro según su color: el barro es rojizo.
    pub fn core(c: [f32; 3]) -> Self {
        if c[0] > c[2] * 1.7 { Self::Brick } else { Self::Concrete }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Rubble {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub albedo: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    pub relief: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    pub arm: Handle<Image>,
}

impl MaterialExtension for Rubble {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/rubble.wesl".into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://city_render/rubble.wesl".into()
    }
}

pub fn material(assets: &AssetServer) -> RubbleMaterial {
    let load = |map: &str, srgb| crate::facade_materials::own_texture(assets, &format!("escombro_{map}"), srgb);
    RubbleMaterial {
        base: StandardMaterial { perceptual_roughness: 0.96, ..default() },
        extension: Rubble { albedo: load("albedo", true), relief: load("nor", false), arm: load("arm", false) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_core_of_a_wall_is_told_by_its_color() {
        for shade in [0.7, 1.0, 1.1] {
            assert_eq!(Surface::core(city_stream::BRICK.map(|x| x * shade)), Surface::Brick);
            assert_eq!(Surface::core(city_stream::CONCRETE.map(|x| x * shade)), Surface::Concrete);
        }
    }
}
