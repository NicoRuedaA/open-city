//! Sitios señalados de la ciudad: un aro de luz en el suelo y una letra en el minimapa. Los usan
//! las tiendas (`crate::shop`) y los encargos (`crate::missions`).

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

const SIDES: u32 = 40;
/// Alto del aro de luz (m).
const HEIGHT_M: f32 = 1.5;

/// Su letra en el minimapa.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Blip {
    pub letter: char,
    pub tint: Color,
    /// Fuera del mapa se queda en el borde, para saber hacia dónde ir.
    pub guide: bool,
}

/// Aro de luz, de radio en metros.
#[derive(Component, Debug, Clone, Copy)]
pub struct Marker(pub f32);

impl Marker {
    /// ¿Está `p` dentro del aro de `t`?
    pub fn holds(&self, t: &Transform, p: Vec3) -> bool {
        (p - t.translation).with_y(0.0).length() < self.0 && (p.y - t.translation.y).abs() < 4.0
    }
}

/// Pared de luz sin tapas: opaca abajo y transparente arriba.
fn wall(radius: f32) -> Mesh {
    let (mut pos, mut normal, mut color, mut index) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..=SIDES {
        let (sin, cos) = (i as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        for (y, a) in [(0.0, 0.85), (0.12, 0.42), (HEIGHT_M, 0.0)] {
            pos.push([cos * radius, y, sin * radius]);
            normal.push([cos, 0.0, sin]);
            color.push([1.0, 1.0, 1.0, a]);
        }
    }
    for i in 0..SIDES {
        for k in 0..2 {
            let a = i * 3 + k;
            index.extend([a, a + 1, a + 3, a + 1, a + 4, a + 3]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index))
}

pub fn spawn_marker(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, at: Vec3, radius: f32, blip: Blip) -> Entity {
    let material = StandardMaterial { base_color: blip.tint, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, double_sided: true, ..default() };
    commands
        .spawn((Name::new(format!("marcador {}", blip.letter)), Marker(radius), blip, Mesh3d(meshes.add(wall(radius))), MeshMaterial3d(materials.add(material)), NotShadowCaster, Transform::from_translation(at), Visibility::default()))
        .id()
}

/// Luz del aro con la noche cerrada: la misma que de día deslumbraría.
const AT_NIGHT: f32 = 0.22;

/// Laten despacio para que se distingan de la calle, y de noche brillan menos.
pub fn pulse(
    time: Res<Time>,
    amb: Option<Res<city_render::weather::Ambience>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut markers: Query<(&mut Transform, &Blip, &MeshMaterial3d<StandardMaterial>, Ref<Marker>)>,
    mut shown: Local<i32>,
) {
    let beat = 1.0 + 0.10 * (time.elapsed_secs() * 2.4).sin();
    let step = (amb.map_or(0.0, |a| a.night) * 16.0).round() as i32;
    let moved = step != *shown;
    *shown = step;
    let k = 1.0 - (1.0 - AT_NIGHT) * step as f32 / 16.0;
    let mut materials = materials;
    for (mut t, blip, mat, marker) in &mut markers {
        t.scale.y = beat;
        if (moved || marker.is_added()) && let Some(mut m) = materials.as_mut().and_then(|a| a.get_mut(&mat.0)) {
            let c = blip.tint.to_linear();
            m.base_color = LinearRgba::new(c.red * k, c.green * k, c.blue * k, c.alpha).into();
        }
    }
}
