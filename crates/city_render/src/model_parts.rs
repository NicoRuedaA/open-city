//! Lo que un modelo de la ciudad dice en los nombres de sus nodos: qué es cada pieza y de qué color. A cuántos
//! metros se ve lo decide el motor (`data/detalle.toml`), no el modelo.
//!
//! - `balcón@pequeno`: pieza que deja de verse de lejos según su tamaño ([`Parts`]).
//! - `arbol#rrggbbaa@completo`, `…@ligero`, `…@lejos`: las versiones de un árbol, con su tono.
//! - `tono#rrggbbaa…`: pieza repetida con su propio color.
//! - `balcón@150m`: a esos metros. Es lo de antes; en los modelos nuevos se dice el tamaño.

use bevy::camera::visibility::{VisibilityRange, VisibilitySystems};
use bevy::gltf::GltfMaterialName;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use city_proto::data::{detail, Detail};

/// Más lejos que esto no se ve nada (m).
const FOREVER_M: f32 = 9999.0;

pub(crate) fn plugin(app: &mut App) {
    // El modelo se pone entre `Update` y `PostUpdate`: así no se ve ni un fotograma de más.
    app.add_systems(PostUpdate, read_names.before(VisibilitySystems::CheckVisibility));
}

/// Entre qué distancias se ve el árbol, y su tono.
fn tree(name: &str, detail: &Detail) -> Option<(u32, f32, f32)> {
    let (tag, version) = name.strip_prefix("arbol#")?.split_at_checked(8)?;
    let (full, light) = (detail.trees.full, detail.trees.light);
    let (from, to) = match version {
        "@completo" => (0.0, full),
        "@ligero" => (full, light),
        "@lejos" => (full, FOREVER_M),
        _ => return None,
    };
    Some((hex(tag)?, from, to))
}

fn tint(name: &str) -> Option<u32> {
    hex(name.strip_prefix("tono#")?.get(..8)?)
}

fn hex(tag: &str) -> Option<u32> {
    u32::from_str_radix(tag, 16).ok().map(u32::swap_bytes)
}

/// Metros a los que deja de verse una pieza, si su nombre lo dice.
fn reach(name: &str, detail: &Detail) -> Option<f32> {
    let size = name.rsplit_once('@')?.1;
    let parts = &detail.parts;
    match size {
        "menudo" => Some(parts.tiny),
        "pequeno" => Some(parts.small),
        "mediano" => Some(parts.medium),
        "grande" => Some(parts.large),
        _ => size.strip_suffix('m')?.parse().ok().filter(|m| *m > 0.0),
    }
}

fn read_names(mut commands: Commands, fresh: Query<(Entity, &ChildOf), Added<GltfMaterialName>>, names: Query<&Name>) {
    for (e, parent) in &fresh {
        let Ok(name) = names.get(parent.parent()) else { continue };
        if let Some((tag, from, to)) = tree(name, detail()) {
            commands.entity(e).insert((MeshTag::new(tag), VisibilityRange::abrupt(from, to)));
            continue;
        }
        if let Some(tag) = tint(name) {
            commands.entity(e).insert(MeshTag::new(tag));
        }
        if let Some(m) = reach(name, detail()) {
            commands.entity(e).insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: m..m + 10.0, use_aabb: true });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_says_its_version_and_the_engine_how_far() {
        let d = detail();
        assert_eq!(tree("arbol#010203ff@completo", d), Some((0xff03_0201, 0.0, d.trees.full)));
        assert_eq!(tree("arbol#010203ff@ligero", d), Some((0xff03_0201, d.trees.full, d.trees.light)));
        assert_eq!(tree("arbol#010203ff@lejos", d), Some((0xff03_0201, d.trees.full, FOREVER_M)));
        assert_eq!((tree("arbol#010203ff@45m", d), tree("c1,2@grande", d)), (None, None));
    }

    #[test]
    fn a_piece_says_its_size_or_the_old_metres() {
        let d = detail();
        assert_eq!(["c-3,4@menudo", "n@grande", "rejas@150m", "n", "n@nada"].map(|n| reach(n, d)), [Some(d.parts.tiny), Some(d.parts.large), Some(150.0), None, None]);
        assert_eq!((tint("tono#010203ff@menudo"), tint("n@menudo")), (Some(0xff03_0201), None));
    }

    #[test]
    fn parts_with_a_distance_in_their_name_hide_from_afar() {
        assert_eq!(reach("medio 0_1@280m", detail()), Some(280.0));
        for name in ["cuerpo 0_1", "ventanas@noche", "@m", "x@-3m"] {
            assert_eq!(reach(name, detail()), None, "{name}");
        }
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_systems(PostUpdate, read_names);
        let [near, always] = ["rejas@150m", "muro"].map(|n| {
            let node = app.world_mut().spawn(Name::new(n)).id();
            app.world_mut().spawn((GltfMaterialName("piedra".into()), ChildOf(node))).id()
        });
        app.update();
        assert_eq!(app.world().get::<VisibilityRange>(near).unwrap().end_margin, 150.0..160.0);
        assert!(app.world().get::<VisibilityRange>(always).is_none());
    }
}
