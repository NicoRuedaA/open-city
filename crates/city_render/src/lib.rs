//! Render (documento 02 §3, regla 7): observa el estado autoritativo sin mutarlo.

pub mod roads;

use bevy::prelude::*;
use city_stream::{LayerShown, StructActive, StructMesh, StructSyncSet};

pub struct CityRenderPlugin;

impl Plugin for CityRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, apply_struct_mesh_visibility.after(StructSyncSet).before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate));
    }
}

/// Visible = nodo no `Collapsed` y capa seleccionada. Un nodo `Collapsed` queda oculto en todas
/// las capas (LOD0, LOD1, interior) con independencia del LOD.
pub fn apply_struct_mesh_visibility(
    mut q: Query<
        (&StructActive, Option<&LayerShown>, &mut Visibility),
        (With<StructMesh>, Or<(Changed<StructActive>, Changed<LayerShown>)>),
    >,
) {
    for (active, shown, mut vis) in &mut q {
        let show = active.0 && shown.is_none_or(|s| s.0);
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}
