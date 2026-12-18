//! Render (documento 02 §3, regla 7): observa el estado autoritativo sin mutarlo.

pub mod roads;

use bevy::prelude::*;
use city_stream::{LayerShown, ParcelLayerRoot, RoomVolume, StructActive, StructMesh, StructSyncSet};

pub struct CityRenderPlugin;

impl Plugin for CityRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (apply_struct_mesh_visibility, apply_layer_visibility, hide_room_volumes)
                .after(StructSyncSet)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );
    }
}

/// Un nodo `Collapsed` queda oculto en todas las capas (LOD0, LOD1, interior). El LOD lo decide la
/// visibilidad de la raíz de capa ([`apply_layer_visibility`]).
pub fn apply_struct_mesh_visibility(mut q: Query<(&StructActive, &mut Visibility), (With<StructMesh>, Changed<StructActive>)>) {
    for (active, mut vis) in &mut q {
        let want = if active.0 { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

/// Capa de parcela (`.glb`) visible según la selección de LOD/interior. La de colisión nunca es visible.
pub fn apply_layer_visibility(
    mut q: Query<(&LayerShown, &mut Visibility), (With<ParcelLayerRoot>, Changed<LayerShown>)>,
) {
    for (shown, mut vis) in &mut q {
        let want = if shown.0 { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

/// Los volúmenes de habitación son datos de oclusión, no geometría visible (documento 04 §5).
pub fn hide_room_volumes(mut q: Query<&mut Visibility, Added<RoomVolume>>) {
    for mut vis in &mut q {
        *vis = Visibility::Hidden;
    }
}
