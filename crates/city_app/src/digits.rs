//! Cifras gordas con borde negro del marcador (`tools/ui/dibuja.py`): cada
//! carácter es un trozo de `assets/ui/cifras.png`, teñido del color que toque.

use bevy::prelude::*;
use std::collections::HashMap;

/// Alto de la imagen y grueso del borde negro, en sus píxeles.
const CELL_H: f32 = 98.0;
const EDGE: f32 = 7.0;

/// Texto con estas cifras. Cambiarlo lo repinta.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Digits {
    pub text: String,
    pub color: Color,
}

impl Digits {
    /// Cambia el texto y el color solo si son otros: repintar cuesta.
    pub fn show(this: &mut Mut<Self>, text: &str, color: Color) {
        if this.text != text || this.color != color {
            this.text = text.into();
            this.color = color;
        }
    }
}

#[derive(Component)]
struct Glyph(usize);

/// Dónde está cada carácter en la imagen: x y ancho.
#[derive(Resource)]
struct Glyphs(HashMap<char, (f32, f32)>);

fn glyphs() -> HashMap<char, (f32, f32)> {
    let table = include_str!("../../../assets/ui/cifras.txt");
    table
        .lines()
        .filter_map(|line| {
            let mut part = line.split(' ');
            let ch = part.next()?.chars().next()?;
            Some((if ch == '_' { ' ' } else { ch }, (part.next()?.parse().ok()?, part.next()?.parse().ok()?)))
        })
        .collect()
}

/// Texto suelto en el mundo, de `height` metros de alto, centrado y con la cara hacia +Z. Va con
/// `assets/ui/cifras.png` de textura.
pub fn flat(text: &str, height: f32) -> Mesh {
    static TABLE: std::sync::LazyLock<(HashMap<char, (f32, f32)>, f32)> = std::sync::LazyLock::new(|| {
        let table = glyphs();
        // Tras cada carácter la imagen deja 4 píxeles.
        let wide = table.values().map(|(x, w)| x + w + 4.0).fold(0.0, f32::max);
        (table, wide)
    });
    let k = height / CELL_H;
    let shown: Vec<(f32, f32)> = text.chars().filter_map(|c| TABLE.0.get(&c).copied()).collect();
    let total: f32 = shown.iter().map(|(_, w)| w - EDGE).sum::<f32>() + EDGE;
    let (mut pos, mut uv, mut index) = (Vec::new(), Vec::new(), Vec::new());
    let mut left = -total / 2.0;
    for (i, (x, w)) in shown.into_iter().enumerate() {
        for (cx, cy) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            // Un pelo hacia delante cada una: los bordes se montan.
            pos.push([(left + cx * w) * k, (cy - 0.5) * height, i as f32 * 0.002]);
            uv.push([(x + cx * w) / TABLE.1, 1.0 - cy]);
        }
        index.extend([0, 1, 2, 0, 2, 3].map(|v| v + i as u32 * 4));
        left += w - EDGE;
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 0.0, 1.0]; pos.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(index))
}

pub struct DigitsPlugin;

impl Plugin for DigitsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Glyphs(glyphs())).add_systems(PostUpdate, paint.before(bevy::ui::UiSystems::Prepare));
    }
}

/// Crea un texto de hasta `max` caracteres y `height` píxeles de alto.
pub fn spawn_digits<'a>(parent: &'a mut ChildSpawnerCommands, assets: &AssetServer, extra: impl Bundle, height: f32, max: usize) -> EntityCommands<'a> {
    let mut row = parent.spawn((extra, Digits { text: String::new(), color: Color::WHITE }, Node { height: Val::Px(height), flex_shrink: 0.0, ..default() }));
    row.with_children(|p| {
        for i in 0..max {
            p.spawn((
                Glyph(i),
                ImageNode::new(assets.load("ui/cifras.png")),
                Node { height: Val::Px(height), flex_shrink: 0.0, display: Display::None, ..default() },
            ));
        }
    });
    row
}

fn paint(table: Res<Glyphs>, texts: Query<(&Digits, &Node, &Children), Changed<Digits>>, mut cells: Query<(&Glyph, &mut ImageNode, &mut Node), Without<Digits>>) {
    for (digits, row, children) in &texts {
        let Val::Px(height) = row.height else { continue };
        let k = height / CELL_H;
        let shown: Vec<(f32, f32)> = digits.text.chars().filter_map(|c| table.0.get(&c).copied()).collect();
        for child in children {
            let Ok((glyph, mut image, mut node)) = cells.get_mut(*child) else { continue };
            let Some(&(x, w)) = shown.get(glyph.0) else {
                node.display = Display::None;
                continue;
            };
            image.rect = Some(Rect::new(x, 0.0, x + w, CELL_H));
            image.color = digits.color;
            node.display = Display::Flex;
            node.width = Val::Px(w * k);
            // Los bordes de dos vecinos se montan, para que no queden dobles.
            node.margin.left = Val::Px(if glyph.0 == 0 { 0.0 } else { -EDGE * k });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_of_the_hud_has_its_drawing() {
        let table = glyphs();
        for c in "0123456789$:/∞apmkh +".chars() {
            assert!(table.contains_key(&c), "falta {c:?}");
        }
    }
}
