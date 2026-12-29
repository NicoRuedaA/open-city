//! Lo que queda en pie se ve roto (fase 5): borde dentado con ladrillo visto
//! junto a cada hueco, hierros doblados en suelos y pilares, y daño por
//! niveles en los paños que aguantan (grietas, desconchones, agujeros).

use crate::destruction::{FxAssets, MeshBuf, Rng};
use crate::rubble::Surface;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use city_sim::PieceBox;
use city_stream::{is_concrete, thin_axis, DamageMark, LayerPart, LoadedParcels, ParcelLayer, ParcelLayerRoot, Shard, ShardKind, BRICK, CONCRETE};
use city_types::{NodeState, StructuralNodeId};
use std::collections::{BTreeSet, HashMap};

/// Igual que `city_physics::fracture::panel_frame` (los dos crates no pueden
/// depender uno del otro, documento 02 §3).
pub(crate) fn panel_frame(size: Vec3) -> (Quat, Vec3) {
    let (x, z) = match thin_axis(size.to_array()) {
        0 => (Vec3::NEG_Z, Vec3::X),
        1 => (Vec3::X, Vec3::Y),
        _ => (Vec3::X, Vec3::Z),
    };
    let y = z.cross(x);
    (Quat::from_mat3(&Mat3::from_cols(x, y, z)), Vec3::new(size.dot(x.abs()), size.dot(y.abs()), size.dot(z.abs())))
}

/// Cada cuánto se miran los edificios (s).
const EVERY_S: f32 = 0.25;

struct Panel {
    node: StructuralNodeId,
    tf: Transform,
    /// Giro que lleva Z al lado fino, y medidas en ese plano.
    turn: Quat,
    dims: Vec3,
    size: Vec3,
}

fn panel(node: StructuralNodeId, b: &PieceBox) -> Panel {
    let size = Vec3::new(b[3], b[4], b[5]);
    let (turn, dims) = panel_frame(size);
    Panel { node, tf: Transform::from_xyz(b[0], b[1], b[2]).with_rotation(Quat::from_rotation_y(b[6])), turn, dims, size }
}

impl Panel {
    fn contains(&self, p: Vec3) -> bool {
        let l = self.tf.rotation.inverse() * (p - self.tf.translation);
        l.abs().cmple(self.size / 2.0 + 0.04).all()
    }
}

/// Bordes de un panel perdido que tocan algo en pie: por cada vecino, el
/// borde (0-3) y los tramos de ese borde.
fn torn_edges(lost: &Panel, standing: &[Panel], inside: impl Fn(Vec3) -> bool) -> Vec<(StructuralNodeId, u8, f32, f32)> {
    let (w, h) = (lost.dims.x, lost.dims.y);
    let reach = lost.size.length() / 2.0 + 0.3;
    let close: Vec<&Panel> = standing
        .iter()
        .filter(|s| s.tf.translation.distance(lost.tf.translation) < reach + s.size.length() / 2.0)
        .collect();
    let mut out: Vec<(StructuralNodeId, u8, f32, f32)> = Vec::new();
    for edge in 0..4u8 {
        let len = if edge < 2 { w } else { h };
        let n = ((len / 0.25).ceil() as usize).max(2);
        for k in 0..n {
            let s = -len / 2.0 + len * (k as f32 + 0.5) / n as f32;
            let local = edge_point(edge, s, -0.12, w, h).extend(0.0);
            let p = lost.tf.transform_point(lost.turn * local);
            let slab = is_concrete(lost.size.to_array());
            // Un suelo solo deja borde en otro suelo, y dentro del edificio:
            // en fachadas giradas su caja sobresale a la calle.
            let Some(hit) = close.iter().find(|c| c.contains(p) && (!slab || is_concrete(c.size.to_array()))) else { continue };
            if slab && !inside(p) {
                continue;
            }
            let step = len / n as f32;
            match out.last_mut() {
                Some(l) if l.0 == hit.node && l.1 == edge && (l.3 - (s - step / 2.0)).abs() < 0.01 => l.3 = s + step / 2.0,
                _ => out.push((hit.node, edge, s - step / 2.0, s + step / 2.0)),
            }
        }
    }
    out
}

/// ¿Está `p` dentro del contorno de los paños de su planta? Cuenta cruces
/// hacia dos lados; si no coinciden (contorno abierto), se da por fuera.
fn inside_walls(p: Vec3, walls: &[PieceBox]) -> bool {
    let odd = |dir: Vec2| {
        walls
            .iter()
            .filter(|w| (w[1] - p.y).abs() <= w[4] / 2.0 + 0.05)
            .filter(|w| {
                let c = Vec2::new(w[0] - p.x, w[2] - p.z);
                let along = Vec2::new(w[6].cos(), -w[6].sin());
                let k = dir.perp_dot(along);
                if k.abs() < 1e-4 {
                    return false;
                }
                // c + along·u = dir·t
                let t = c.perp_dot(along) / k;
                let u = c.perp_dot(dir) / k;
                t > 0.0 && u.abs() <= w[3] / 2.0
            })
            .count()
            % 2
            == 1
    };
    odd(Vec2::new(0.83, 0.557)) && odd(Vec2::new(-0.61, 0.79))
}

/// Punto a lo largo del borde (`s`) y hacia dentro del hueco (`depth`).
fn edge_point(edge: u8, s: f32, depth: f32, w: f32, h: f32) -> Vec2 {
    match edge {
        0 => Vec2::new(s, -h / 2.0 + depth),
        1 => Vec2::new(s, h / 2.0 - depth),
        2 => Vec2::new(-w / 2.0 + depth, s),
        _ => Vec2::new(w / 2.0 - depth, s),
    }
}

fn teeth(buf: &mut MeshBuf, lost: &Panel, edge: u8, from: f32, to: f32, rng: &mut Rng) {
    let (w, h, thick) = (lost.dims.x, lost.dims.y, lost.dims.z);
    let concrete = is_concrete(lost.size.to_array());
    let base = if concrete { CONCRETE } else { BRICK };
    let deepest = (if edge < 2 { h } else { w }) * 0.3;
    let mut s = from;
    // El perfil sube y baja a saltos, como hiladas de ladrillo arrancadas, en
    // vez de volver a cero en cada diente (parecía una guirnalda).
    let mut level = rng.range(0.05, 0.3);
    while s < to - 0.02 {
        let step = rng.range(0.10, 0.46).min(to - s);
        level = (level + rng.range(-0.2, 0.2)).clamp(0.04, 0.5);
        if rng.f32() < 0.12 {
            level = rng.range(0.03, 0.6);
        }
        let depth = level.min(deepest);
        let mut outline = [
            edge_point(edge, s, -0.12, w, h),
            edge_point(edge, s + step, -0.12, w, h),
            edge_point(edge, s + step * rng.range(0.88, 1.06), depth * rng.range(0.72, 1.0), w, h),
            edge_point(edge, s + step * rng.range(-0.06, 0.12), depth, w, h),
        ];
        let c = outline.iter().sum::<Vec2>() / 4.0;
        // El contorno tiene que ir en sentido antihorario.
        if (outline[1] - outline[0]).perp_dot(outline[2] - outline[1]) < 0.0 {
            outline.reverse();
        }
        let shade = 0.80 + 0.30 * rng.f32();
        let color = base.map(|x| x * shade);
        let shard = Shard {
            outline: outline.iter().map(|p| (*p - c).to_array()).collect(),
            thick: thick * rng.range(0.55, 0.97),
            front: color,
            back: color,
            side: color, kind: ShardKind::Wall };
        let seed = (rng.f32() * 1.0e6) as u32;
        buf.add_shard(&shard, &Transform::from_translation(c.extend(0.0)), seed);
        s += step;
    }
    if concrete {
        let mut s = from + rng.range(0.05, 0.3);
        while s < to {
            let reach = rng.range(0.25, 0.7);
            let z = rng.range(-0.3, 0.3) * thick;
            let a = edge_point(edge, s, -0.03, w, h).extend(z);
            let b = edge_point(edge, s + rng.range(-0.06, 0.06), reach * 0.55, w, h).extend(z);
            // En un suelo, Z es la vertical: la punta se dobla hacia abajo.
            let c = edge_point(edge, s + rng.range(-0.2, 0.2), reach, w, h).extend(z - rng.range(0.05, 0.35));
            buf.add_rod(&Transform::IDENTITY, [a, b, c], 0.011);
            s += rng.range(0.25, 0.6);
        }
    }
}

/// Borde dentado junto a un hueco.
#[derive(Component)]
pub struct TornEdge;

/// Edificio vigilado: piezas ya tratadas y cuántas faltaban la última vez.
#[derive(Default)]
pub struct Seen {
    done: BTreeSet<StructuralNodeId>,
    count: usize,
}

/// Pone bordes rotos junto a los huecos cuando el derrumbe se detiene.
#[allow(clippy::too_many_arguments)]
pub fn add_torn_edges(
    time: Res<Time>,
    mut commands: Commands,
    parcels: Res<LoadedParcels>,
    roots: Query<(Entity, &ParcelLayerRoot), Without<LayerPart>>,
    mut seen: Local<HashMap<Entity, Seen>>,
    mut wait: Local<f32>,
    fx: Res<FxAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    edges: Query<(Entity, &DamageMark), With<TornEdge>>,
) {
    // Un borde cae con la pieza que lo sujeta. Se mira en el grafo: tabiques
    // y forjados interiores no siempre tienen malla propia que avise.
    for (e, m) in &edges {
        let gone = parcels.0.get(&m.parcel).and_then(|p| p.graph.node(m.node)).is_none_or(|n| n.state == NodeState::Collapsed);
        if gone {
            commands.entity(e).despawn();
        }
    }
    *wait += time.delta_secs();
    if *wait < EVERY_S {
        return;
    }
    *wait = 0.0;
    seen.retain(|e, _| roots.contains(*e));
    for (root, r) in &roots {
        if r.layer != ParcelLayer::Lod0 {
            continue;
        }
        let Some(p) = parcels.0.get(&r.parcel) else { continue };
        let g = &p.graph;
        let count = g.nodes().iter().filter(|n| n.state == NodeState::Collapsed).count();
        let s = seen.entry(root).or_default();
        if count == s.done.len() {
            continue;
        }
        if std::mem::replace(&mut s.count, count) != count {
            continue; // sigue cayendo
        }
        let panels = |down: bool| {
            g.nodes()
                .iter()
                .filter(move |n| (n.state == NodeState::Collapsed) == down)
                .flat_map(|n| g.boxes(n.id).iter().map(|b| panel(n.id, b)))
        };
        let standing: Vec<Panel> = panels(false).collect();
        let walls: Vec<PieceBox> = g.nodes().iter().filter(|n| (2..900_000).contains(&n.id.0)).flat_map(|n| g.boxes(n.id)).copied().collect();
        for lost in panels(true).filter(|l| !s.done.contains(&l.node)) {
            let mut rng = Rng(lost.node.0.wrapping_mul(0x9e37_79b9) ^ 0x7e37);
            let mut by_node: HashMap<StructuralNodeId, MeshBuf> = HashMap::new();
            for (node, edge, from, to) in torn_edges(&lost, &standing, |p| inside_walls(p, &walls)) {
                teeth(by_node.entry(node).or_default(), &lost, edge, from, to, &mut rng);
            }
            for (node, buf) in by_node {
                if buf.is_empty() {
                    continue;
                }
                commands.spawn((
                    Name::new("borde roto"),
                    TornEdge,
                    DamageMark { parcel: r.parcel, node },
                    Mesh3d(meshes.add(buf.into_mesh(RenderAssetUsages::RENDER_WORLD))),
                    MeshMaterial3d(fx.chunk_material.clone()),
                    lost.tf * Transform::from_rotation(lost.turn),
                    ChildOf(root),
                ));
            }
        }
        s.done = g.nodes().iter().filter(|n| n.state == NodeState::Collapsed).map(|n| n.id).collect();
    }
}

/// Daño visible de un paño que aguanta. El transform fija el centro de la
/// cara dañada (+Z hacia fuera); se rehace cada vez que pierde vida.
#[derive(Component, Debug, Clone, Copy)]
pub struct WallDamage {
    pub size: Vec2,
    /// Punto más dañado, en el plano de la cara.
    pub at: Vec2,
    /// Vida que queda, de 0 a 1.
    pub health: f32,
    pub seed: u32,
    pub concrete: bool,
}

impl WallDamage {
    /// Cuántos desconchones y agujeros se ven con esta vida.
    pub fn marks(&self) -> (usize, usize) {
        let lost = 1.0 - self.health.clamp(0.0, 1.0);
        let spalls = if lost > 0.2 { 2 + (lost * 9.0) as usize } else { 0 };
        let holes = if lost > 0.55 { 1 + ((lost - 0.55) * 8.0) as usize } else { 0 };
        (spalls, holes)
    }
}

/// Mancha irregular pegada a la cara.
fn blotch(buf: &mut MeshBuf, of: Surface, at: Vec2, radius: f32, z: f32, color: [f32; 3], rng: &mut Rng) {
    buf.of = of;
    let n = 9;
    let ring: Vec<Vec3> = (0..n)
        .map(|k| {
            let a = k as f32 * std::f32::consts::TAU / n as f32;
            (at + Vec2::from_angle(a) * radius * rng.range(0.6, 1.15)).extend(z)
        })
        .collect();
    for k in 0..n {
        let shade = rng.range(0.86, 1.08);
        buf.tri(&Transform::IDENTITY, [at.extend(z), ring[k], ring[(k + 1) % n]], color.map(|x| x * shade));
    }
}

pub fn add_wall_damage(
    mut commands: Commands,
    fx: Res<FxAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    q: Query<(Entity, &WallDamage), Added<WallDamage>>,
) {
    for (e, d) in &q {
        let (spalls, holes) = d.marks();
        let mut rng = Rng(d.seed ^ 0xd35c);
        let mut buf = MeshBuf::default();
        let half = d.size / 2.0 - 0.2;
        let inner = if d.concrete { CONCRETE } else { BRICK };
        let core = Surface::core(inner);
        for k in 0..spalls {
            // Nada sobre la ventana, que va en el centro del paño.
            let mut at = d.at;
            for _ in 0..12 {
                let spread = 0.35 + 0.22 * k as f32;
                at = (d.at + Vec2::new(rng.range(-spread, spread), rng.range(-spread, spread))).clamp(-half, half);
                if d.concrete || at.x.abs() > 0.95 || at.y.abs() > 1.05 {
                    break;
                }
            }
            if !d.concrete && at.x.abs() < 0.95 && at.y.abs() < 1.05 {
                continue;
            }
            let r = rng.range(0.12, 0.34);
            // Mortero claro alrededor y el ladrillo dentro.
            blotch(&mut buf, Surface::Concrete, at, r * 1.25, 0.012, [0.62, 0.58, 0.52], &mut rng);
            blotch(&mut buf, core, at, r, 0.018, inner, &mut rng);
            if k < holes {
                blotch(&mut buf, core, at, r * 0.62, 0.024, inner.map(|x| x * 0.55), &mut rng);
                blotch(&mut buf, Surface::Plain, at, r * 0.45, 0.030, [0.05, 0.045, 0.04], &mut rng);
            }
        }
        if !buf.is_empty() {
            commands.entity(e).insert((
                bevy::light::NotShadowCaster,
                Mesh3d(meshes.add(buf.into_mesh(RenderAssetUsages::RENDER_WORLD))),
                MeshMaterial3d(fx.chunk_material.clone()),
            ));
        }
        // Las grietas, por encima, crecen con el daño.
        commands.spawn((
            crate::destruction::Cracks { radius_m: 0.7 + 1.1 * (1.0 - d.health), seed: d.seed },
            Transform::from_translation(d.at.clamp(-half, half).extend(0.0)),
            Visibility::default(),
            ChildOf(e),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hole_between_two_walls_gets_teeth_on_both_sides() {
        let wall = |id: u32, x: f32| panel(StructuralNodeId(id), &[x, 1.5, 0.0, 3.0, 3.0, 0.3, 0.0]);
        let edges = torn_edges(&wall(2, 3.0), &[wall(1, 0.0), wall(3, 6.0)], |_| true);
        let nodes: BTreeSet<u32> = edges.iter().map(|e| e.0.0).collect();
        assert_eq!(nodes, BTreeSet::from([1, 3]));
        // Tramos seguidos: un borde completo por vecino.
        assert_eq!(edges.len(), 2);
        assert!(edges.iter().all(|e| (e.3 - e.2 - 3.0).abs() < 0.01));
    }

    #[test]
    fn inside_walls_follows_a_turned_outline() {
        let yaw = 0.4f32;
        let q = Quat::from_rotation_y(yaw);
        let side = |x: f32, z: f32, len: f32, turn: f32| {
            let c = q * Vec3::new(x, 0.0, z);
            [c.x, 1.5, c.z, len, 3.0, 0.3, yaw + turn]
        };
        let quarter = std::f32::consts::FRAC_PI_2;
        let walls = [side(0.0, -3.0, 8.0, 0.0), side(0.0, 3.0, 8.0, 0.0), side(-4.0, 0.0, 6.0, quarter), side(4.0, 0.0, 6.0, quarter)];
        assert!(inside_walls(q * Vec3::new(3.0, 1.0, 2.0), &walls));
        assert!(!inside_walls(q * Vec3::new(4.5, 1.0, 2.0), &walls));
        assert!(!inside_walls(q * Vec3::new(3.0, 1.0, -3.6), &walls));
    }

    #[test]
    fn damage_shows_more_as_health_drops() {
        let d = |health| WallDamage { size: Vec2::new(3.5, 3.0), at: Vec2::ZERO, health, seed: 1, concrete: false }.marks();
        assert_eq!(d(0.9), (0, 0));
        assert!(d(0.6).0 >= 2 && d(0.6).1 == 0);
        assert!(d(0.2).0 > d(0.6).0 && d(0.2).1 >= 1);
    }
}
