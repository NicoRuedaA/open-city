//! Muebles de los edificios como objetos sueltos (fase 4).
//!
//! El generador escribe cada mueble como `prop_<uid>` en `interior.glb`. Al
//! cargar se desprende del edificio y pasa a ser un [`Breakable`]: una
//! explosión lo mueve o lo rompe, y si pierde el suelo cae con él. Los que pone
//! el juego en plantas altas ([`Upstairs`]) siguen la misma regla.

use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::ecs::entity::EntityHashSet;
use bevy::prelude::*;
use city_render::breakable::{Breakable, PropBox, PropKind, Upstairs};
use city_sim::PieceBox;
use city_stream::{LayerShown, LoadedParcels, ParcelLayer, ParcelLayerRoot, PropPart};
use city_types::{NodeState, ParcelId, StructuralNodeId};

/// Mueble desprendido.
#[derive(Component, Debug)]
pub struct Loose {
    parcel: ParcelId,
    /// Capa de interior de la que salió: manda en su visibilidad y su vida.
    layer: Entity,
    /// Suelo que lo sostiene.
    floor: Option<StructuralNodeId>,
}

pub struct FurniturePlugin;

impl Plugin for FurniturePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (mute_colliders, detach, settle_upstairs, follow_floor, drop_hanging, follow_layer, settle_props).chain());
    }
}

/// La colisión del archivo solo sirve a la navegación: en el juego manda la
/// del propio mueble, que se mueve con él.
fn mute_colliders(mut commands: Commands, q: Query<(Entity, &PropPart), Added<PropPart>>) {
    for (e, p) in &q {
        if p.col {
            commands.entity(e).insert(ColliderDisabled);
        }
    }
}

/// Pieza cuya cara de arriba queda justo bajo `at` (coordenadas de parcela).
pub fn floor_under<'a>(
    at: Vec3,
    pieces: impl Iterator<Item = (StructuralNodeId, &'a [PieceBox])>,
) -> Option<StructuralNodeId> {
    let mut best: Option<(f32, StructuralNodeId)> = None;
    for (id, boxes) in pieces {
        for b in boxes {
            let drop = at.y - (b[1] + b[4] / 2.0);
            let local = Quat::from_rotation_y(-b[6]) * Vec3::new(at.x - b[0], 0.0, at.z - b[2]);
            let inside = local.x.abs() <= b[3] / 2.0 + 0.05 && local.z.abs() <= b[5] / 2.0 + 0.05;
            if inside && (-0.15..1.5).contains(&drop) && best.is_none_or(|x| drop < x.0) {
                best = Some((drop, id));
            }
        }
    }
    best.map(|b| b.1)
}

#[allow(clippy::type_complexity)]
fn detach(
    mut commands: Commands,
    parcels: Res<LoadedParcels>,
    waiting: Query<(Entity, &PropPart, &GlobalTransform, &Transform, &Children), Without<Loose>>,
    parents: Query<&ChildOf>,
    layers: Query<Entity, (With<ParcelLayerRoot>, With<LayerShown>)>,
    meshes: Query<&Aabb>,
) {
    for (e, part, gt, local, children) in &waiting {
        if part.col {
            continue;
        }
        let Some(p) = parcels.0.get(&part.parcel) else { continue };
        let Some(layer) = parents.iter_ancestors(e).find(|a| layers.contains(*a)) else { continue };
        // Las cajas de sus mallas y su sitio en el mundo tardan un fotograma.
        let boxes: Vec<&Aabb> = children.iter().filter_map(|c| meshes.get(c).ok()).collect();
        if boxes.is_empty() || boxes.len() < children.len() || *gt == GlobalTransform::IDENTITY {
            continue;
        }
        let lo = boxes.iter().map(|b| Vec3::from(b.min())).reduce(Vec3::min).unwrap();
        let hi = boxes.iter().map(|b| Vec3::from(b.max())).reduce(Vec3::max).unwrap();
        let g = &p.graph;
        let floor = floor_under(local.translation, g.nodes().iter().map(|n| (n.id, g.boxes(n.id))));
        // Partida cargada con ese suelo ya caído: el mueble cayó entonces.
        if floor.is_some_and(|f| g.node(f).is_some_and(|n| n.state == NodeState::Collapsed)) {
            commands.entity(e).despawn();
            continue;
        }
        let size = (hi - lo).max(Vec3::splat(0.04));
        commands.entity(e).remove::<ChildOf>().insert((
            Loose { parcel: part.parcel, layer, floor },
            gt.compute_transform(),
            Breakable::new(
                PropKind::Furniture,
                size.y,
                vec![PropBox { center: (lo + hi) / 2.0, size, rot: Quat::IDENTITY }],
            ),
        ));
    }
}

/// Busca el edificio y el suelo de los muebles puestos a mano cuando carga su
/// interior. Se tumba el que estaba sobre un suelo que ya no existe.
#[allow(clippy::type_complexity)]
fn settle_upstairs(
    mut commands: Commands,
    parcels: Res<LoadedParcels>,
    waiting: Query<(Entity, &Transform, &Breakable), (With<Upstairs>, Without<Loose>)>,
    layers: Query<(Entity, &ParcelLayerRoot, &GlobalTransform), With<LayerShown>>,
    // Muebles y capas ya comparados entre sí: ninguno de los dos se mueve.
    mut seen: Local<[EntityHashSet; 2]>,
) {
    let [seen_props, seen_layers] = &mut *seen;
    seen_props.retain(|e| waiting.contains(*e));
    seen_layers.retain(|e| layers.contains(*e));
    let all_seen = waiting.iter().all(|w| seen_props.contains(&w.0));
    for (layer, root, gt) in &layers {
        // Recién creada, la capa aún no está en su sitio.
        if root.layer != ParcelLayer::Interior || *gt == GlobalTransform::IDENTITY {
            continue;
        }
        let Some(p) = parcels.0.get(&root.parcel) else { continue };
        let new_layer = seen_layers.insert(layer);
        if !new_layer && all_seen {
            continue;
        }
        let (g, inv) = (&p.graph, gt.affine().inverse());
        for (e, t, b) in &waiting {
            if !new_layer && seen_props.contains(&e) {
                continue;
            }
            // Una lámpara cuelga del forjado que tiene encima.
            let feet = inv.transform_point3(t.translation + Vec3::Y * if hangs(b) { 0.3 } else { 0.02 });
            let Some(floor) = floor_under(feet, g.nodes().iter().map(|n| (n.id, g.boxes(n.id)))) else { continue };
            if g.node(floor).is_some_and(|n| n.state == NodeState::Collapsed) {
                commands.entity(e).despawn();
            } else {
                commands.entity(e).insert(Loose { parcel: root.parcel, layer, floor: Some(floor) });
            }
        }
    }
    seen_props.extend(waiting.iter().map(|w| w.0));
}

/// Está sujeto por arriba, no apoyado.
fn hangs(b: &Breakable) -> bool {
    b.boxes.iter().all(|x| x.center.y < 0.0)
}

/// Sin suelo, el mueble cae.
fn follow_floor(
    mut commands: Commands,
    parcels: Res<LoadedParcels>,
    mut q: Query<(Entity, &mut Loose, &Breakable, Option<&RigidBody>)>,
) {
    if !parcels.is_changed() {
        return;
    }
    for (e, mut l, b, body) in &mut q {
        let Some(floor) = l.floor else { continue };
        let Some(p) = parcels.0.get(&l.parcel) else { continue };
        if p.graph.node(floor).is_none_or(|n| n.state != NodeState::Collapsed) {
            continue;
        }
        l.floor = None;
        drop_prop(&mut commands, e, b, body);
    }
}

fn drop_prop(commands: &mut Commands, e: Entity, b: &Breakable, body: Option<&RigidBody>) {
    if body == Some(&RigidBody::Dynamic) {
        commands.queue_silenced(avian3d::dynamics::solver::islands::WakeBody(e));
    } else {
        commands.entity(e).insert((RigidBody::Dynamic, Mass(b.kind.mass_kg()), Friction::new(0.8), city_physics::debris::DEBRIS_CCD));
    }
}

/// Lejos de la cámara no se mira: ahí las paredes pueden no tener choque.
const WATCH_M: f32 = 70.0;

/// Los suelos se recortan al contorno del edificio y algún mueble asoma, así
/// que no siempre se sabe de quién es: se quedaba colgado en el aire cuando
/// caía todo lo demás. En un edificio roto, cae el que no tiene nada debajo.
/// Se miran por turnos, cada uno unas dos veces por segundo.
fn drop_hanging(
    mut commands: Commands,
    mut turn: Local<u32>,
    parcels: Res<LoadedParcels>,
    viewer: Res<city_stream::ViewerPos>,
    spatial: SpatialQuery,
    mut q: Query<(Entity, &mut Loose, &Breakable, &ColliderAabb, &RigidBody)>,
) {
    *turn = (*turn + 1) % 32;
    let mut broken: std::collections::HashMap<ParcelId, bool> = default();
    let eye = Vec3::new(viewer.0[0] as f32, viewer.0[1] as f32, viewer.0[2] as f32);
    for (e, mut l, b, aabb, body) in &mut q {
        if e.index_u32() % 32 != *turn || *body == RigidBody::Dynamic || hangs(b) || aabb.center().distance(eye) > WATCH_M {
            continue;
        }
        let broken = *broken.entry(l.parcel).or_insert_with(|| {
            parcels.0.get(&l.parcel).is_some_and(|p| p.graph.nodes().iter().any(|n| n.state == NodeState::Collapsed))
        });
        if !broken {
            continue;
        }
        let (lo, size) = (aabb.min, aabb.max - aabb.min);
        let filter = SpatialQueryFilter::from_excluded_entities([e]);
        let held = [(0.5, 0.5), (0.2, 0.2), (0.8, 0.2), (0.2, 0.8), (0.8, 0.8)].into_iter().any(|(a, c)| {
            let p = lo + size * Vec3::new(a, 0.5, c);
            spatial.cast_ray(p, Dir3::NEG_Y, size.y / 2.0 + 0.6, true, &filter).is_some()
        });
        if !held {
            l.floor = None;
            drop_prop(&mut commands, e, b, Some(body));
        }
    }
}

/// Los objetos movidos se duermen con la misma regla que los escombros: Avian
/// duerme por grupos en contacto, y un solo mueble vibrando mantenía
/// despierta la pila entera.
fn settle_props(
    mut commands: Commands,
    time: Res<Time>,
    cfg: Res<city_physics::debris::DebrisConfig>,
    q: Query<(Entity, &Transform, &RigidBody, Has<Sleeping>), With<Breakable>>,
    mut rest: Local<std::collections::HashMap<Entity, (Vec3, f32)>>,
    mut wait: Local<f32>,
) {
    *wait += time.delta_secs();
    if *wait < 0.4 {
        return;
    }
    let dt = std::mem::take(&mut *wait);
    let normal = SleepThreshold { linear: cfg.sleep_linear, angular: cfg.sleep_angular };
    for (e, t, body, sleeping) in &q {
        if *body != RigidBody::Dynamic {
            continue;
        }
        let Some(r) = rest.get_mut(&e) else {
            rest.insert(e, (t.translation, 0.0));
            commands.entity(e).insert(normal);
            continue;
        };
        if r.0.distance(t.translation) > cfg.still_radius_m {
            if r.1 >= cfg.still_after_s {
                commands.entity(e).insert(normal);
            }
            *r = (t.translation, 0.0);
        } else if !sleeping && r.1 < cfg.still_after_s {
            r.1 += dt;
            if r.1 >= cfg.still_after_s {
                commands.entity(e).insert(SleepThreshold { linear: 2.0, angular: 12.0 });
            }
        }
    }
    rest.retain(|e, _| q.contains(*e));
}

/// Se ve cuando se ve el interior, salvo que ya se haya movido (puede estar
/// en la calle); se va con su edificio.
fn follow_layer(
    mut commands: Commands,
    layers: Query<&LayerShown, With<ParcelLayerRoot>>,
    mut q: Query<(Entity, &Loose, &mut Visibility, Option<&RigidBody>, Has<Upstairs>)>,
) {
    for (e, l, mut vis, body, upstairs) in &mut q {
        let Ok(shown) = layers.get(l.layer) else {
            if upstairs && body != Some(&RigidBody::Dynamic) {
                // Lo puso el juego: espera a que el edificio vuelva a cargar.
                *vis = Visibility::Hidden;
                commands.entity(e).remove::<Loose>();
            } else {
                commands.entity(e).despawn();
            }
            continue;
        };
        let want = if shown.0 || body == Some(&RigidBody::Dynamic) { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn furniture_finds_the_floor_it_stands_on() {
        let slab = |y: f32| [[0.0, y, 0.0, 5.0, 0.25, 5.0, 0.0]];
        let (a, b) = (slab(3.0), slab(6.0));
        let pieces = || [(StructuralNodeId(1), &a[..]), (StructuralNodeId(2), &b[..])].into_iter();
        assert_eq!(floor_under(Vec3::new(1.0, 3.13, 1.0), pieces()), Some(StructuralNodeId(1)));
        assert_eq!(floor_under(Vec3::new(1.0, 6.13, 1.0), pieces()), Some(StructuralNodeId(2)));
        assert_eq!(floor_under(Vec3::new(9.0, 3.13, 1.0), pieces()), None);
    }

    /// Un mueble del primer piso se apoya en su suelo y una lámpara, en el
    /// techo; si el edificio se descarga, esperan escondidos a que vuelva.
    #[test]
    fn upstairs_furniture_follows_its_building() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ciudades/palma");
        // Los muebles de prueba están en un piso de Palma, que puede no estar instalada.
        let Ok(sim) = crate::parcel::load_parcel_sim(&root, "d1_0_m05_14") else { return };
        let id = sim.id;
        let mut app = App::new();
        app.insert_resource(LoadedParcels([(id, sim)].into())).add_systems(Update, (settle_upstairs, follow_layer).chain());
        let at = Transform::from_xyz(352.0, 0.0, 240.0).with_rotation(Quat::from_rotation_y(std::f32::consts::PI));
        let layer = |app: &mut App| app.world_mut().spawn((ParcelLayerRoot { parcel: id, layer: ParcelLayer::Interior }, LayerShown(true), GlobalTransform::from(at))).id();
        let first = layer(&mut app);
        let mut put = |x: f32, y: f32, z: f32, up: f32| {
            let mut body = Breakable::furniture(Vec3::splat(0.4), true);
            body.boxes[0].center.y = 0.2 * up;
            app.world_mut().spawn((Transform::from_translation(at.transform_point(Vec3::new(x, y, z))), Visibility::Inherited, body, Upstairs)).id()
        };
        let (sofa, lamp) = (put(7.3, 3.30, -6.25, 1.0), put(7.3, 6.15, -4.6, -1.0));
        app.update();
        let floor = |app: &App, e| app.world().get::<Loose>(e).and_then(|l| l.floor);
        let (a, b) = (floor(&app, sofa).expect("el sofá no encuentra su suelo"), floor(&app, lamp).expect("la lámpara no encuentra su techo"));
        assert_ne!(a, b, "la lámpara cuelga de otra planta");
        app.world_mut().despawn(first);
        app.update();
        assert!(floor(&app, sofa).is_none() && *app.world().get::<Visibility>(sofa).unwrap() == Visibility::Hidden);
        layer(&mut app);
        app.update();
        app.update();
        assert_eq!((floor(&app, sofa), *app.world().get::<Visibility>(sofa).unwrap()), (Some(a), Visibility::Inherited));
    }
}
