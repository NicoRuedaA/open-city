//! Integración con Avian3D 0.8.0 (documento 02 §4).

pub mod character;
pub mod debris;
pub mod fracture;
mod still;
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
        app.add_systems(Update, (debris::shrink_retired, debris::finish_unhooking));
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

    fn finish(&self, app: &mut App) {
        still::replace_collider_propagation(app);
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

/// Suelo a cota 0: una losa maciza de 60 m de grueso, que nada atraviesa.
///
/// No es un plano infinito (`Collider::half_space`) a propósito: su caja sin
/// límites estropeaba el índice de colisionadores fijos y, en un derrumbe,
/// buscar qué toca a qué costaba ocho veces más (1,1 ms por paso en vez de 0,14).
pub fn ground() -> impl Bundle {
    (Name::new("ground"), RigidBody::Static, Collider::cuboid(4000.0, 60.0, 4000.0), Transform::from_xyz(0.0, -30.0, 0.0))
}

/// Fondo de la losa de [`ground`].
const GROUND_BOTTOM_M: f32 = -60.0;

/// El mismo suelo, con huecos (contorno y altura del fondo): cuatro losas alrededor y, en medio,
/// un prisma por trozo.
pub fn spawn_ground(commands: &mut Commands, hollows: &[(Vec<Vec2>, f32)]) {
    use city_sim::hollow::{bounds, cut, frame, triangles};
    if hollows.is_empty() {
        commands.spawn(ground());
        return;
    }
    let outlines: Vec<Vec<Vec2>> = hollows.iter().map(|h| h.0.clone()).collect();
    let (lo, hi) = bounds(&outlines);
    for (a, c) in frame(lo, hi, 2000.0) {
        let (size, mid) = (c - a, (a + c) / 2.0);
        commands.spawn((Name::new("ground"), RigidBody::Static, Collider::cuboid(size.x, -GROUND_BOTTOM_M, size.y), Transform::from_xyz(mid.x, GROUND_BOTTOM_M / 2.0, mid.y)));
    }
    let mut prism = |p: &[Vec2], top: f32| {
        let points: Vec<Vec3> = p.iter().flat_map(|q| [Vec3::new(q.x, top, q.y), Vec3::new(q.x, GROUND_BOTTOM_M, q.y)]).collect();
        if let Some(hull) = Collider::convex_hull(&points) {
            commands.spawn((Name::new("ground"), RigidBody::Static, hull, Transform::default()));
        }
    };
    for p in cut(&[lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)], &outlines) {
        prism(&p, 0.0);
    }
    for (outline, floor) in hollows {
        triangles(outline).iter().for_each(|t| prism(t, *floor));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Los trozos se posan en la cota 0 sin hundirse ni temblar, también lejos
    /// del origen, y el suelo tiene una caja finita.
    #[test]
    fn debris_rests_on_the_ground() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 64.0)));
        app.finish();
        let ground = app.world_mut().spawn(ground()).id();
        let boxes: Vec<Entity> = (0..40)
            .map(|i| {
                let tf = Transform::from_xyz(20.0 * i as f32, 1.0 + i as f32 * 0.4, 13.0 * i as f32).with_rotation(Quat::from_rotation_x(i as f32));
                app.world_mut().spawn((RigidBody::Dynamic, Collider::cuboid(0.6, 0.2, 0.4), Friction::new(0.95), Restitution::new(0.04), debris::DEBRIS_CCD, tf)).id()
            })
            .collect();
        for _ in 0..64 * 8 {
            app.update();
        }
        let aabb = app.world().get::<ColliderAabb>(ground).unwrap();
        assert!(aabb.max.max_element() < 1.0e4 && aabb.max.y.abs() < 0.1, "{aabb:?}");
        for b in boxes {
            let (y, v) = (app.world().get::<Position>(b).unwrap().y, app.world().get::<LinearVelocity>(b).unwrap().length());
            assert!((0.08..0.32).contains(&y) && v < 0.05, "altura {y}, velocidad {v}");
        }
    }
}
