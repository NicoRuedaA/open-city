//! Escombros físicos al colapsar un nodo (documento 03 §5.3): cuerpos dinámicos que Avian3D
//! pone en reposo (`Sleeping`) al detenerse.
//!
//! Solo se generan en un colapso en vivo (paso de `StructActive(true)` a `false`) y si la capa
//! del nodo está visible con detalle (LOD0 o interior). En la recarga de una partida los nodos
//! ya llegan colapsados y no se generan escombros (docs/DECISIONES_FASE1.md §2.13).

use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use city_stream::{Debris, LayerShown, MeshLayer, ParcelLayerRoot, StructActive, StructMesh};

/// Tamaño objetivo de un fragmento (m). Provisional.
pub const DEBRIS_TARGET_SIZE_M: f32 = 1.5;
/// Fragmentos máximos por eje y nodo. Con 4, un paño largo de fachada
/// importada salía en losas gigantes que tapaban el hueco (Nico,
/// 2026-12-19); con 12 la pieza mayor queda en ~1,5 m por eje.
pub const DEBRIS_MAX_PER_AXIS: u32 = 12;
/// Reducción de cada fragmento para que no se solapen al nacer.
const SHRINK: f32 = 0.92;

/// Divide una caja de tamaño `size` en fragmentos. Devuelve (centro local, tamaño) de cada uno.
pub fn split_box(size: Vec3) -> Vec<(Vec3, Vec3)> {
    let n = |s: f32| ((s / DEBRIS_TARGET_SIZE_M).ceil() as u32).clamp(1, DEBRIS_MAX_PER_AXIS);
    let (mut nx, mut ny, mut nz) = (n(size.x), n(size.y), n(size.z));
    // Techo total por primitiva: se recorta el eje más poblado.
    while nx * ny * nz > 64 {
        if nx >= ny && nx >= nz && nx > 1 {
            nx -= 1;
        } else if ny >= nz && ny > 1 {
            ny -= 1;
        } else if nz > 1 {
            nz -= 1;
        } else {
            break;
        }
    }
    let piece = size / Vec3::new(nx as f32, ny as f32, nz as f32);
    let mut out = Vec::with_capacity((nx * ny * nz) as usize);
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                let c = -size / 2.0 + piece * (Vec3::new(i as f32, j as f32, k as f32) + 0.5);
                out.push((c, piece * SHRINK));
            }
        }
    }
    out
}

pub fn spawn_debris_on_collapse(
    mut commands: Commands,
    nodes: Query<(Ref<StructActive>, &StructMesh, &Children)>,
    prims: Query<(&Aabb, &GlobalTransform)>,
    parents: Query<&ChildOf>,
    roots: Query<&LayerShown, With<ParcelLayerRoot>>,
) {
    for (active, mesh, children) in &nodes {
        if !active.is_changed() || active.is_added() || active.0 {
            continue;
        }
        if !matches!(mesh.layer, MeshLayer::ExteriorLod0 | MeshLayer::Interior) {
            continue;
        }
        let Some(&child) = children.first() else { continue };
        let shown = parents.iter_ancestors(child).find_map(|a| roots.get(a).ok()).is_some_and(|s| s.0);
        if !shown {
            continue;
        }
        for &prim in children {
            let Ok((aabb, gt)) = prims.get(prim) else { continue };
            let (scale, rot, _) = gt.to_scale_rotation_translation();
            let size = Vec3::from(aabb.half_extents) * 2.0 * scale;
            for (local, piece) in split_box(size) {
                let pos = gt.transform_point(Vec3::from(aabb.center)) + rot * local;
                commands.spawn((
                    Name::new("debris"),
                    Debris { size: piece.to_array(), parcel: mesh.parcel, node: mesh.node },
                    Transform::from_translation(pos).with_rotation(rot),
                    Visibility::default(),
                    RigidBody::Dynamic,
                    Collider::cuboid(piece.x, piece.y, piece.z),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_box_covers_and_caps() {
        let p = split_box(Vec3::new(24.0, 0.3, 24.0));
        assert_eq!(p.len(), 64);
        let p = split_box(Vec3::new(0.6, 3.2, 0.6));
        assert_eq!(p.len(), 3);
        let vol: f32 = split_box(Vec3::new(3.0, 3.0, 3.0)).iter().map(|(_, s)| s.x * s.y * s.z).sum();
        assert!((vol - 27.0 * SHRINK.powi(3)).abs() < 1e-3);
    }
}

/// Registro guardable de un fragmento (decisión 2.20).
pub fn debris_record(d: &Debris, t: &Transform) -> city_types::DebrisRecord {
    city_types::DebrisRecord {
        parcel_id: d.parcel,
        node_id: d.node,
        pos: t.translation.to_array(),
        rot: t.rotation.to_array(),
        size: d.size,
    }
}

/// Recrea un fragmento guardado en su posición y lo duerme con `SleepBody` (insertar `Sleeping`
/// al crearlo falla en Avian 0.8 porque el cuerpo aún no está en una isla). Despierto, una pieza
/// apilada se desplazaba hasta 0,17 m al reacomodarse (test `resting_debris_survives_save_and_reload`).
pub fn spawn_saved_debris(commands: &mut Commands, r: &city_types::DebrisRecord) -> Entity {
    let s = Vec3::from_array(r.size);
    commands
        .spawn((
            Name::new("debris"),
            Debris { size: r.size, parcel: r.parcel_id, node: r.node_id },
            Transform::from_translation(Vec3::from_array(r.pos)).with_rotation(Quat::from_array(r.rot)),
            Visibility::default(),
            RigidBody::Dynamic,
            Collider::cuboid(s.x, s.y, s.z),
            SleepOnRestore,
        ))
        .id()
}

/// Fragmento recreado pendiente de dormir.
#[derive(Component, Debug)]
pub struct SleepOnRestore;

/// Duerme los fragmentos recreados en cuanto Avian les ha asignado isla.
pub fn sleep_restored_debris(
    mut commands: Commands,
    q: Query<Entity, (With<SleepOnRestore>, With<avian3d::dynamics::solver::islands::BodyIslandNode>)>,
) {
    for e in &q {
        commands.queue_silenced(avian3d::dynamics::solver::islands::SleepBody(e));
        commands.entity(e).remove::<SleepOnRestore>();
    }
}
