//! Integración con Avian3D 0.8.0 (documento 02 §4).

pub mod character;
pub mod debris;
pub mod fracture;
pub mod vehicle;

use avian3d::prelude::*;
use bevy::prelude::*;
use city_stream::{door_open, CollapseFxSet, DoorHolds, LoadedParcels, PortalPart, PortalPartKind, StructActive, StructCollider, StructSyncSet};

/// Desactiva en Avian3D el colisionador de los nodos `Collapsed` (documento 03 §5.3).
pub struct CityPhysicsPlugin;

impl Plugin for CityPhysicsPlugin {
    fn build(&self, app: &mut App) {
        let cfg = debris::DebrisConfig::default();
        app.init_resource::<debris::Born>().insert_resource(cfg).insert_resource(TimeToSleep(cfg.sleep_after_s));
        app.add_systems(bevy::app::FixedLast, debris::hold_down);
        app.add_systems(Update, debris::shrink_retired);
        app.add_systems(PreUpdate, debris::ease_solver.run_if(resource_exists::<SubstepCount>));
        app.add_systems(
            PostUpdate,
            (
                apply_struct_collider_state,
                apply_door_state,
                // Marcar el crujido antes de que render decida visibilidad
                // (CollapseFxSet), y romper en escombros al vencer el retardo.
                (debris::mark_collapsing, debris::step_collapsing, debris::step_falling, debris::trim_debris).chain().in_set(CollapseFxSet),
                debris::sleep_restored_debris,
            )
                .after(StructSyncSet)
                // Los trozos nacen ya colocados en su sitio este fotograma.
                .before(TransformSystems::Propagate),
        );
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

/// Componentes de la raíz de `collision.glb`: cuerpo estático y una envolvente convexa por malla
/// (las piezas ya son convexas: documento 04 §3).
pub fn collision_layer_components() -> impl Bundle {
    (RigidBody::Static, ColliderConstructorHierarchy::new(ColliderConstructor::ConvexHullFromMesh))
}

/// Ángulo de apertura de la hoja (rad). Valor provisional de presentación.
pub const DOOR_OPEN_ANGLE: f32 = std::f32::consts::FRAC_PI_2;

/// Puerta: la hoja gira sobre su pivote (bisagra) y el colisionador `portal_<uid>_col` se desactiva
/// cuando `is_open` (documento 04 §5, `DoorStateChanged`) o mientras un peatón la cruza ([`DoorHolds`]).
pub fn apply_door_state(
    parcels: Res<LoadedParcels>,
    holds: Option<Res<DoorHolds>>,
    mut commands: Commands,
    mut q: Query<(Entity, &PortalPart, Option<&mut Transform>, Has<ColliderDisabled>)>,
) {
    for (e, part, tf, disabled) in &mut q {
        let Some(open) = parcels.0.get(&part.parcel).filter(|p| p.doors.contains_key(&part.uid)).map(|p| door_open(p, holds.as_deref(), part.uid)) else { continue };
        match part.kind {
            PortalPartKind::Leaf => {
                if let Some(mut tf) = tf {
                    let want = Quat::from_rotation_y(if open { DOOR_OPEN_ANGLE } else { 0.0 });
                    if tf.rotation != want {
                        tf.rotation = want;
                    }
                }
            }
            PortalPartKind::Col => match (open, disabled) {
                (true, false) => {
                    commands.entity(e).insert(ColliderDisabled);
                }
                (false, true) => {
                    commands.entity(e).remove::<ColliderDisabled>();
                }
                _ => {}
            },
            PortalPartKind::Frame => {}
        }
    }
}
