//! Integración con Avian3D 0.8.0 (documento 02 §4).

use avian3d::prelude::ColliderDisabled;
use bevy::prelude::*;
use city_stream::{StructActive, StructCollider, StructSyncSet};

/// Desactiva en Avian3D el colisionador de los nodos `Collapsed` (documento 03 §5.3).
pub struct CityPhysicsPlugin;

impl Plugin for CityPhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, apply_struct_collider_state.after(StructSyncSet));
    }
}

pub fn apply_struct_collider_state(
    mut commands: Commands,
    q: Query<(Entity, &StructActive, Has<ColliderDisabled>), (With<StructCollider>, Changed<StructActive>)>,
) {
    for (e, active, disabled) in &q {
        match (active.0, disabled) {
            (false, false) => {
                commands.entity(e).insert(ColliderDisabled);
            }
            (true, true) => {
                commands.entity(e).remove::<ColliderDisabled>();
            }
            _ => {}
        }
    }
}
