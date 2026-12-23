//! Las piezas quietas no se repasan. Avian recorre en cada paso los 14.000
//! colisionadores de la ciudad para recalcular su sitio dentro del cuerpo al
//! que pertenecen, aunque ninguno haya cambiado (1,2 ms por paso). Aquí se
//! recalculan solo los nuevos y los que se mueven. El resultado es el mismo.

use avian3d::physics_transform::{PhysicsTransformConfig, PhysicsTransformSystems};
use avian3d::prelude::*;
use bevy::ecs::schedule::ScheduleCleanupPolicy;
use bevy::prelude::*;
use bevy::transform::systems::{mark_dirty_trees, propagate_parent_transforms, sync_simple_transforms};

/// Antepasado de algún colisionador, con la última escala vista.
#[derive(Component)]
pub(crate) struct HoldsColliders(Vec3);

/// Sustituye el recorrido completo de Avian. Sin Avian montado no hace nada.
pub(crate) fn replace_collider_propagation(app: &mut App) {
    let removed = app.remove_systems_in_set(FixedPostUpdate, PhysicsTransformSystems::Propagate, ScheduleCleanupPolicy::RemoveSystemsOnly);
    if !removed.is_ok_and(|n| n > 0) {
        return;
    }
    app.add_systems(
        FixedPostUpdate,
        (
            // Las tres primeras son las que Avian tenía en el mismo grupo.
            (mark_dirty_trees, propagate_parent_transforms, sync_simple_transforms)
                .chain()
                .run_if(|config: Res<PhysicsTransformConfig>| config.propagate_before_physics),
            place_changed_colliders,
        )
            .in_set(PhysicsTransformSystems::Propagate),
    );
}

/// Sitio de un colisionador respecto a su cuerpo; la escala es la acumulada
/// desde la raíz. Mismo cálculo que `propagate_collider_transforms` de Avian.
fn place_in_body(e: Entity, nodes: &Query<(&Transform, Option<&ChildOf>, Has<RigidBody>)>) -> Option<ColliderTransform> {
    let mut chain = Vec::new();
    let mut at = Some(e);
    while let Some(node) = at {
        let (t, parent, body) = nodes.get(node).ok()?;
        chain.push((*t, body));
        at = parent.map(|p| p.parent());
    }
    let (root, _) = chain.pop()?;
    let mut acc = ColliderTransform { scale: root.scale, ..default() };
    for (t, body) in chain.into_iter().rev() {
        let scale = acc.scale * t.scale;
        acc = if body {
            ColliderTransform { scale, ..default() }
        } else {
            ColliderTransform { translation: acc.transform_point(t.translation), rotation: acc.rotation * t.rotation, scale }
        };
    }
    Some(acc)
}

#[allow(clippy::type_complexity)]
pub(crate) fn place_changed_colliders(
    mut commands: Commands,
    mut places: ParamSet<(
        Query<(Entity, Ref<ColliderTransform>, Ref<ChildOf>), Or<(Added<ColliderTransform>, Changed<Transform>, Changed<ChildOf>)>>,
        Query<&mut ColliderTransform>,
    )>,
    mut holders: Query<(Entity, Ref<Transform>, Has<ChildOf>, &mut HoldsColliders), Or<(Changed<Transform>, Changed<ChildOf>)>>,
    held: Query<(), With<HoldsColliders>>,
    nodes: Query<(&Transform, Option<&ChildOf>, Has<RigidBody>)>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
) {
    let mut todo: Vec<Entity> = Vec::new();
    for (e, place, parent) in &places.p0() {
        todo.push(e);
        if place.is_added() || parent.is_changed() {
            for a in parents.iter_ancestors(e).filter(|a| !held.contains(*a)) {
                let scale = nodes.get(a).map_or(Vec3::ONE, |n| n.0.scale);
                commands.entity(a).try_insert(HoldsColliders(scale));
            }
        }
    }
    for (e, t, child, mut holds) in &mut holders {
        // El sitio de una raíz no cuenta: solo su escala.
        let scaled = holds.0 != t.scale;
        if scaled {
            holds.0 = t.scale;
        }
        if scaled || child {
            todo.extend(children.iter_descendants(e));
        }
    }
    let mut places = places.p1();
    for e in todo {
        if let Ok(mut old) = places.get_mut(e)
            && let Some(new) = place_in_body(e, &nodes)
        {
            old.set_if_neq(new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(ours: bool) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 64.0)));
        app.finish();
        if ours {
            replace_collider_propagation(&mut app);
        }
        app
    }

    /// Mismos sitios que con el recorrido completo de Avian, al nacer y tras
    /// mover, escalar, cambiar de padre y añadir piezas.
    #[test]
    fn same_places_as_avian() {
        let run = |ours: bool| {
            let mut app = app(ours);
            let w = app.world_mut();
            let tf = |x: f32, s: f32| Transform::from_xyz(x, 1.0, -x).with_rotation(Quat::from_rotation_y(x)).with_scale(Vec3::splat(s));
            let collider = || Collider::cuboid(0.4, 0.2, 0.3);
            let root = w.spawn((RigidBody::Static, tf(3.0, 1.0))).id();
            let node = w.spawn((tf(1.5, 2.0), ChildOf(root))).id();
            let deep = w.spawn((tf(0.5, 1.0), ChildOf(node))).id();
            let mut all: Vec<Entity> = [root, node, deep, deep].iter().enumerate().map(|(i, p)| w.spawn((collider(), tf(0.3 * i as f32, 1.0), ChildOf(*p))).id()).collect();
            let body = w.spawn((RigidBody::Dynamic, collider(), tf(-9.0, 1.0))).id();
            all.push(w.spawn((collider(), tf(0.7, 1.0), ChildOf(body))).id());
            let nested = w.spawn((RigidBody::Kinematic, collider(), tf(0.9, 1.0), ChildOf(node))).id();
            all.push(nested);
            all.push(w.spawn((collider(), tf(0.2, 1.0), ChildOf(nested))).id());
            let mut seen = Vec::new();
            let mut step = |app: &mut App, all: &[Entity]| {
                for _ in 0..4 {
                    app.update();
                }
                for &e in all {
                    let w = app.world();
                    let (c, p) = (*w.get::<ColliderTransform>(e).unwrap(), w.get::<Position>(e).unwrap().0);
                    seen.push([c.translation, c.scale, c.rotation.mul_vec3(Vec3::X), p]);
                }
            };
            step(&mut app, &all);
            app.world_mut().get_mut::<Transform>(node).unwrap().translation.x += 2.0;
            step(&mut app, &all);
            app.world_mut().get_mut::<Transform>(all[2]).unwrap().rotate_x(0.6);
            step(&mut app, &all);
            app.world_mut().get_mut::<Transform>(root).unwrap().scale = Vec3::splat(1.5);
            step(&mut app, &all);
            app.world_mut().entity_mut(deep).insert(ChildOf(root));
            step(&mut app, &all);
            let late = app.world_mut().spawn((collider(), tf(0.8, 1.0), ChildOf(deep))).id();
            all.push(late);
            step(&mut app, &all);
            app.world_mut().get_mut::<Transform>(deep).unwrap().translation.y += 1.0;
            step(&mut app, &all);
            seen
        };
        let (avian, ours) = (run(false), run(true));
        assert_eq!(avian.len(), ours.len());
        for (i, (a, b)) in avian.iter().zip(&ours).enumerate() {
            for (x, y) in a.iter().zip(b) {
                assert!(x.distance(*y) < 1e-4, "medida {i}: {a:?} frente a {b:?}");
            }
        }
    }
}
