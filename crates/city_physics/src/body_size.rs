//! El tamaño de cada cuerpo se calcula una vez por paso. Avian lo recalcula
//! entero por **cada** colisionador que cambia: al cargar una casa, que es un
//! solo cuerpo con cientos de piezas, eran cientos de veces lo mismo (hasta
//! 96 ms en un fotograma). El resultado es el mismo.

use avian3d::collision::collider::{AnyCollider, ColliderContext};
use avian3d::dynamics::rigid_body::body_size_metrics::{BodySizeMetrics, BodySizeMetricsPlugin};
use avian3d::prelude::*;
use bevy::app::PluginGroupBuilder;
use bevy::ecs::entity::EntityHashSet;
use bevy::prelude::*;

/// Los de Avian, con el cálculo del tamaño cambiado por el de aquí.
pub fn physics_plugins() -> PluginGroupBuilder {
    PhysicsPlugins::default().build().disable::<BodySizeMetricsPlugin<Collider>>().add(BodySizePlugin)
}

struct BodySizePlugin;

impl Plugin for BodySizePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PhysicsSchedule, measure_bodies.before(PhysicsStepSystems::Solver).ambiguous_with_all());
    }
}

#[allow(clippy::type_complexity)]
fn measure_bodies(
    moved: Query<Entity, (With<BodySizeMetrics>, Changed<ComputedCenterOfMass>)>,
    changed: Query<&ColliderOf, Or<(Changed<Collider>, Changed<ColliderTransform>)>>,
    mut bodies: Query<(&mut BodySizeMetrics, &RigidBodyColliders, &ComputedCenterOfMass)>,
    colliders: Query<(Entity, &Collider, &ColliderTransform)>,
    mut todo: Local<EntityHashSet>,
) {
    todo.extend(&moved);
    todo.extend(changed.iter().map(|c| c.body));
    for body in todo.drain() {
        let Ok((mut size, parts, com)) = bodies.get_mut(body) else { continue };
        let mut new = BodySizeMetrics::default();
        for (e, collider, at) in colliders.iter_many(parts).matched() {
            new.ccd_thickness = new.ccd_thickness.min(collider.ccd_thickness_with_context(ColliderContext::new(e, &())));
            let reach = collider.max_distance_to_point_with_context(com.0 - at.translation, ColliderContext::new(e, &()));
            new.sweep_radius = new.sweep_radius.max(reach);
        }
        *size = new;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tamaños de tres cuerpos: una bola, una casa de varias piezas y la misma casa tras cambiar una.
    fn sizes(plugins: PluginGroupBuilder) -> Vec<BodySizeMetrics> {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, plugins));
        app.insert_resource(Time::<Fixed>::from_hz(60.0));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(1.0 / 60.0)));
        app.finish();
        let ball = app.world_mut().spawn((RigidBody::Dynamic, Collider::sphere(0.4), Transform::from_xyz(0.0, 50.0, 0.0))).id();
        let house = app.world_mut().spawn((RigidBody::Static, Transform::from_xyz(9.0, 0.0, 0.0))).id();
        let parts: Vec<Entity> = (0..20).map(|i| app.world_mut().spawn((Collider::cuboid(3.0, 0.3, 1.0 + i as f32 * 0.1), Transform::from_xyz(i as f32, 1.0, 0.0), ChildOf(house))).id()).collect();
        let mut out = Vec::new();
        for round in 0..2 {
            if round == 1 {
                app.world_mut().entity_mut(parts[3]).insert(Collider::cuboid(0.1, 40.0, 0.1));
            }
            for _ in 0..4 {
                app.update();
            }
            out.extend([ball, house].map(|e| *app.world().get::<BodySizeMetrics>(e).unwrap()));
        }
        out
    }

    #[test]
    fn bodies_measure_the_same_as_in_avian() {
        let ours = sizes(physics_plugins());
        assert_eq!(ours, sizes(PhysicsPlugins::default().build()));
        assert!(ours[1].sweep_radius > 10.0 && ours[3] != ours[1], "{ours:?}");
    }
}
