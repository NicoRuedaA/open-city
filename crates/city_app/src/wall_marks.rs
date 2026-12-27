//! Grietas y desconchones de los paños que aguantan un golpe.

use bevy::prelude::*;
use city_render::jagged::WallDamage;
use city_sim::ParcelSim;
use city_stream::DamageMark;
use city_types::{NodeState, StructuralNodeId};

/// Caja de la pieza más cercana a `at`: plano de su cara grande en el mundo,
/// medidas en él y el punto en esas coordenadas.
fn nearest_box(p: &ParcelSim, node: StructuralNodeId, at: Vec3) -> Option<(Transform, Vec3, Vec3)> {
    let root = crate::parcel::parcel_transform(&p.placement);
    p.graph
        .boxes(node)
        .iter()
        .map(|b| {
            let (turn, dims) = city_physics::fracture::panel_frame(Vec3::new(b[3], b[4], b[5]));
            let mut t = root * Transform::from_xyz(b[0], b[1], b[2]).with_rotation(Quat::from_rotation_y(b[6]));
            t.rotation *= turn;
            let local = t.compute_affine().inverse().transform_point3(at);
            (t, dims, local)
        })
        .min_by(|a, b| {
            let d = |x: &(Transform, Vec3, Vec3)| (x.2.abs() - x.1 / 2.0).max(Vec3::ZERO).length();
            d(a).total_cmp(&d(b))
        })
}

/// Pinta el daño de la pieza `node`, a la que le queda `hp`, en la cara que mira a `at`.
/// `false` si la pieza no tiene cajas y no se sabe dónde ponerlo.
pub fn mark(commands: &mut Commands, p: &ParcelSim, node: StructuralNodeId, at: Vec3, hp: f32) -> bool {
    let Some((frame, dims, local)) = nearest_box(p, node, at) else { return false };
    let max = p.graph.node(node).map_or(400.0, |n| n.max_hp);
    let size = p.graph.boxes(node).first().map_or([1.0; 3], |b| [b[3], b[4], b[5]]);
    let out = if local.z >= 0.0 { 1.0 } else { -1.0 };
    let face = frame
        * Transform::from_xyz(0.0, 0.0, out * dims.z / 2.0)
            .with_rotation(if out > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::PI) });
    commands.spawn((
        Name::new("daño"),
        WallDamage {
            size: dims.truncate(),
            at: Vec2::new(local.x * out, local.y),
            health: hp / max,
            seed: node.0.wrapping_mul(0x9e37_79b9),
            concrete: city_stream::is_concrete(size),
        },
        DamageMark { parcel: p.id, node },
        face,
        Visibility::default(),
    ));
    true
}

/// Vuelve a pintar el daño de un edificio cargado de una partida. No se guarda dónde dio cada
/// golpe: va al centro de la cara de fuera.
pub fn mark_loaded(commands: &mut Commands, p: &ParcelSim) {
    let root = crate::parcel::parcel_transform(&p.placement);
    for n in p.graph.nodes().iter().filter(|n| n.state != NodeState::Collapsed && n.hp < n.max_hp) {
        let Some(b) = p.graph.boxes(n.id).first() else { continue };
        // Un punto de la misma altura, alejado del centro del edificio.
        let center = Vec3::new(b[0], b[1], b[2]);
        let away = center + center.with_y(0.0).normalize_or(Vec3::Z) * (b[3].max(b[5]) + 0.5);
        let at = nearest_box(p, n.id, root.transform_point(away)).map(|(frame, _, local)| frame.transform_point(local.with_x(0.0).with_y(0.0)));
        if let Some(at) = at {
            mark(commands, p, n.id, at, n.hp);
        }
    }
}
