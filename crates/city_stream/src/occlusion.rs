//! Oclusión interior, Etapa 1 (documento 04 §1): visibilidad por habitación a partir de los
//! volúmenes AABB `room_vol_<planta>_<id>`, el estado abierto/cerrado de los `PortalDef` y los
//! enlaces de escalera `nav_link_<id>_a/_b` (huecos abiertos entre plantas).
//!
//! Regla: si el observador está dentro de una habitación, son visibles las habitaciones
//! alcanzables desde ella por conexiones abiertas. Si está fuera, las alcanzables desde el
//! exterior. El resto del contenido interior se oculta.

use crate::{LoadedParcels, NavLinkEnd, ParcelLayer, ParcelLayerRoot, RoomVolume, ViewerPos};
use bevy_ecs::prelude::*;
use city_types::ParcelId;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Caja envolvente en coordenadas de mundo (m).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct WorldAabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl WorldAabb {
    pub fn contains(&self, p: [f32; 3]) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] && p[i] <= self.max[i])
    }
    /// Dentro de la caja o a menos de `m` metros de cada cara.
    fn near(&self, p: [f32; 3], m: f32) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] - m && p[i] <= self.max[i] + m)
    }
    /// Caja que abarca las dos.
    fn joined(&self, other: &Self) -> Self {
        Self {
            min: [0, 1, 2].map(|i| self.min[i].min(other.min[i])),
            max: [0, 1, 2].map(|i| self.max[i].max(other.max[i])),
        }
    }
    pub fn center(&self) -> [f32; 3] {
        [0, 1, 2].map(|i| (self.min[i] + self.max[i]) / 2.0)
    }
}

/// Posición en mundo de un punto sin malla (extremos `nav_link_*`), calculada por `city_render`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct WorldPoint(pub [f32; 3]);

/// Contenido interior asignado a una habitación (por el centro de su caja).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct InRoom {
    pub parcel: ParcelId,
    pub room: u32,
}

/// Resultado de la oclusión de Etapa 1 para un contenido interior.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomVisible(pub bool);

/// Habitaciones visibles por parcela (para diagnóstico y tests).
#[derive(Resource, Debug, Default, Clone)]
pub struct VisibleRooms(pub BTreeMap<ParcelId, BTreeSet<u32>>);

/// Conexión entre habitaciones (`None` = exterior).
pub type RoomEdge = (Option<u32>, Option<u32>);

/// Habitaciones alcanzables desde `start` (`None` = exterior) por las aristas abiertas.
pub fn reachable_rooms(start: Option<u32>, open_edges: &[RoomEdge]) -> BTreeSet<u32> {
    let mut seen: BTreeSet<Option<u32>> = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(r) = queue.pop_front() {
        for &(a, b) in open_edges {
            let next = if a == r { b } else if b == r { a } else { continue };
            if seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    seen.into_iter().flatten().collect()
}

/// Los volúmenes de dos habitaciones vecinas no se tocan: los separa el forjado (10 cm) o el
/// tabique (hasta 47 cm). Hueco máximo que se considera entre dos habitaciones (m).
const BETWEEN_ROOMS_M: f32 = 0.5;

/// Habitación desde la que mira el observador. Al subir una escalera o cruzar una puerta pasa
/// por el grosor del forjado o del tabique, que no es de ninguna: si queda entre dos, vale
/// cualquiera de ellas. Si no, está al otro lado de la fachada: en la calle.
fn viewer_room(rooms: impl Iterator<Item = (u32, WorldAabb)> + Clone, p: [f32; 3]) -> Option<u32> {
    if let Some((id, _)) = rooms.clone().find(|(_, b)| b.contains(p)) {
        return Some(id);
    }
    let close = rooms.filter(|(_, b)| b.near(p, BETWEEN_ROOMS_M));
    close
        .clone()
        .enumerate()
        .find(|(i, (_, a))| close.clone().skip(i + 1).any(|(_, b)| a.joined(&b).contains(p)))
        .map(|(_, (id, _))| id)
}

/// Firma de todo lo que decide la visibilidad por habitación: habitación
/// de la cámara, puertas (guardadas y sujetas) y brecha por parcela, más
/// el censo de volúmenes/enlaces/contenido. Si no cambia, el resultado es
/// el mismo y se salta el BFS y el barrido de contenido de cada fotograma.
type RoomSignature = (Vec<(ParcelId, Option<u32>, u64, bool)>, u64, usize, usize, usize);

/// Calcula las habitaciones visibles y marca [`RoomVisible`] en el contenido interior.
/// Necesita [`WorldAabb`] en los volúmenes de habitación y en el contenido interior (los calcula
/// `city_render` a partir de las mallas cargadas).

#[allow(clippy::too_many_arguments)]
pub fn update_room_visibility(
    viewer: Res<ViewerPos>,
    parcels: Res<LoadedParcels>,
    holds: Option<Res<crate::DoorHolds>>,
    mut visible: ResMut<VisibleRooms>,
    mut commands: Commands,
    rooms: Query<(&RoomVolume, &WorldAabb)>,
    links: Query<(&NavLinkEnd, &WorldPoint)>,
    unassigned: Query<(Entity, &WorldAabb, &ParcelOf), (Without<InRoom>, Without<RoomVolume>)>,
    content: Query<(Entity, &InRoom, Option<&RoomVisible>)>,
    mut last: Local<Option<RoomSignature>>,
) {
    let cam = viewer.0.map(|v| v as f32);
    let room_of = |parcel: ParcelId, p: [f32; 3]| {
        rooms.iter().find(|(r, b)| r.parcel == parcel && b.contains(p)).map(|(r, _)| r.id)
    };
    let cam_room = |parcel: ParcelId| {
        viewer_room(rooms.iter().filter(|(r, _)| r.parcel == parcel).map(|(r, b)| (r.id, *b)), cam)
    };
    // Asignar contenido nuevo a su habitación.
    let mut assigned_any = false;
    for (e, b, of) in &unassigned {
        if let Some(room) = room_of(of.0, b.center()) {
            commands.entity(e).insert(InRoom { parcel: of.0, room });
            assigned_any = true;
        }
    }
    let fnv = |mut h: u64, v: u64| {
        h ^= v;
        h.wrapping_mul(0x0000_0100_0000_01b3)
    };
    let mut holds_hash: u64 = 0xcbf2_9ce4_8422_2325;
    if let Some(holds) = holds.as_deref() {
        for ((parcel, uid), n) in &holds.0 {
            holds_hash = fnv(fnv(fnv(holds_hash, parcel.0), *uid as u64), *n as u64);
        }
    }
    let signature: RoomSignature = (
        parcels
            .0
            .iter()
            .map(|(id, sim)| {
                let mut doors_hash: u64 = 0xcbf2_9ce4_8422_2325;
                for (uid, open) in &sim.doors {
                    doors_hash = fnv(doors_hash, (*uid as u64) << 1 | *open as u64);
                }
                let breached = sim
                    .graph
                    .nodes()
                    .iter()
                    .any(|n| n.state == city_types::NodeState::Collapsed && !n.is_ground_anchor);
                (*id, cam_room(*id), doors_hash, breached)
            })
            .collect(),
        holds_hash,
        rooms.iter().count(),
        links.iter().count(),
        content.iter().count(),
    );
    if !assigned_any && last.as_ref() == Some(&signature) {
        return;
    }
    *last = Some(signature);
    // Aristas abiertas por parcela: portales abiertos y escaleras (siempre abiertas).
    visible.0.clear();
    for (id, sim) in &parcels.0 {
        let mut edges: Vec<RoomEdge> = sim
            .portal_rooms
            .iter()
            .filter(|(uid, _)| crate::door_open(sim, holds.as_deref(), **uid))
            .map(|(_, r)| (r[0], r[1]))
            .collect();
        let mut ends: BTreeMap<u32, [Option<u32>; 2]> = BTreeMap::new();
        for (l, WorldPoint(t)) in &links {
            if l.parcel == *id {
                // El punto del enlace está en el suelo: se eleva 0,5 m para caer dentro del volumen.
                ends.entry(l.id).or_default()[l.is_b as usize] = room_of(*id, [t[0], t[1] + 0.5, t[2]]);
            }
        }
        edges.extend(ends.values().filter_map(|[a, b]| Some((Some((*a)?), Some((*b)?)))));
        let mut rooms_visible = reachable_rooms(cam_room(*id), &edges);
        // Brecha en la envolvente (destrucción): el interior se ve desde
        // fuera por el hueco, así que todas las habitaciones de la parcela
        // cuentan como alcanzables. Sin esto, tras el hueco solo se veía
        // la cara trasera lisa del muro del fondo (Nico, 2026-12-20).
        let breached = sim
            .graph
            .nodes()
            .iter()
            .any(|n| n.state == city_types::NodeState::Collapsed && !n.is_ground_anchor);
        if breached {
            rooms_visible.extend(
                rooms
                    .iter()
                    .filter(|(r, _)| r.parcel == *id)
                    .map(|(r, _)| r.id),
            );
        }
        visible.0.insert(*id, rooms_visible);
    }
    for (e, r, cur) in &content {
        let want = RoomVisible(visible.0.get(&r.parcel).is_some_and(|s| s.contains(&r.room)));
        if cur != Some(&want) {
            commands.entity(e).insert(want);
        }
    }
}

/// Parcela a la que pertenece un contenido interior (lo inserta [`tag_interior_content`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParcelOf(pub ParcelId);

/// Marca con [`ParcelOf`] los nodos con malla de `interior.glb` (hijos directos de la escena).
pub fn tag_interior_content(
    mut commands: Commands,
    roots: Query<(Entity, &ParcelLayerRoot), Added<crate::LayerTagged>>,
    children: Query<&bevy_ecs::hierarchy::Children>,
    skip: Query<(), Or<(With<RoomVolume>, With<NavLinkEnd>)>>,
    has_name: Query<(), With<bevy_ecs::name::Name>>,
) {
    for (root, r) in &roots {
        if r.layer != ParcelLayer::Interior {
            continue;
        }
        for e in children.iter_descendants(root) {
            // Nodos glTF con nombre (no las entidades de primitiva), salvo volúmenes y enlaces.
            // La raíz de la escena también tiene nombre e hijos, pero sus hijos son nodos: si se
            // marca, un derrumbe en el centro del edificio la retira con todo el interior dentro.
            let Ok(parts) = children.get(e) else { continue };
            let holds_nodes = parts.iter().any(|c| children.contains(c));
            if has_name.contains(e) && !skip.contains(e) && !holds_nodes {
                commands.entity(e).insert(ParcelOf(r.parcel));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn climbing_the_stairs_never_leaves_the_house() {
        // Medidas del edificio del tráiler: la planta baja acaba a 3,20 m y la primera empieza a 3,30.
        let rooms = [
            (1, WorldAabb { min: [339.4, 0.0, 240.0], max: [363.2, 3.2, 252.7] }),
            (2, WorldAabb { min: [339.4, 3.3, 240.0], max: [363.2, 6.5, 252.7] }),
            (3, WorldAabb { min: [343.1, 0.0, 229.8], max: [347.7, 3.2, 239.5] }),
        ];
        let at = |p| viewer_room(rooms.into_iter(), p);
        for cm in 0..=600 {
            assert!(at([348.0, cm as f32 / 100.0, 241.0]).is_some(), "a {cm} cm de altura se queda sin sala");
        }
        // El grosor del tabique, al cruzar la puerta.
        for cm in 23_900..=24_050 {
            assert!(at([345.0, 1.7, cm as f32 / 100.0]).is_some(), "en z = {cm} cm se queda sin sala");
        }
        assert_eq!(at([348.0, 3.0, 241.0]), Some(1));
        assert_eq!(at([348.0, 3.4, 241.0]), Some(2));
        // En la calle, pegado a la fachada o lejos, sigue siendo la calle.
        assert_eq!(at([339.2, 1.7, 246.0]), None);
        assert_eq!(at([339.2, 3.25, 246.0]), None);
        assert_eq!(at([330.0, 3.25, 246.0]), None);
    }
    #[test]
    fn reachability() {
        let stairs = [(Some(1), Some(2)), (Some(2), Some(3))];
        assert_eq!(reachable_rooms(None, &stairs), BTreeSet::new(), "puerta cerrada: nada visible desde fuera");
        let mut open = stairs.to_vec();
        open.push((None, Some(1)));
        assert_eq!(reachable_rooms(None, &open), BTreeSet::from([1, 2, 3]));
        assert_eq!(reachable_rooms(Some(3), &stairs), BTreeSet::from([1, 2, 3]));
        assert_eq!(reachable_rooms(Some(4), &stairs), BTreeSet::from([4]), "habitación aislada");
    }

    /// La raíz de la escena no es contenido: marcada, un derrumbe en el centro del edificio la
    /// retiraba con todas las habitaciones dentro.
    #[test]
    fn only_pieces_are_content_not_the_scene_that_holds_them() {
        use bevy_ecs::{hierarchy::ChildOf, name::Name, system::RunSystemOnce, world::World};
        let mut w = World::new();
        let parcel = ParcelId(7);
        let root = w.spawn((ParcelLayerRoot { parcel, layer: ParcelLayer::Interior }, crate::LayerTagged)).id();
        let scene = w.spawn((Name::new("Scene0"), ChildOf(root))).id();
        let piece = w.spawn((Name::new("struct_10000_mesh"), ChildOf(scene))).id();
        w.spawn((Name::new("primitiva"), ChildOf(piece)));
        w.run_system_once(tag_interior_content).unwrap();
        assert_eq!(w.get::<ParcelOf>(piece), Some(&ParcelOf(parcel)));
        assert!(w.get::<ParcelOf>(scene).is_none(), "la escena no se retira");
    }
}
