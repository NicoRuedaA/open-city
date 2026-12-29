//! Streaming y estados de vida de un edificio (documento 04 §1).
//! Solo `bevy_ecs`/`bevy_app` (documento 02 §3, regla 5): la visibilidad la aplica `city_render`
//! y el colisionador `city_physics`, ambos a partir de [`StructActive`].

pub mod contract;
pub mod districts;
pub mod lod;
pub mod navsource;
pub mod occlusion;
pub mod streaming;

use bevy_app::{App, Plugin, PostUpdate, PreUpdate};
use bevy_ecs::prelude::*;
use city_sim::ParcelSim;
use city_types::*;
use std::collections::{BTreeMap, BTreeSet};

/// Paños de fachada sueltos, para que `city_render` vista edificios que no son
/// parcela sin depender del generador.
pub use city_procgen::imported::{facade_module, pane_code, shell, FacadeModule, ShellDetail, FACADE_PARAPET_H, WINDOW_GLASS};
pub use city_procgen::mesh::Mesh as FacadeMesh;
pub use contract::*;
pub use districts::*;
pub use lod::*;
pub use occlusion::*;
pub use streaming::*;

/// Puertas que los peatones mantienen abiertas mientras las cruzan: número de peatones por
/// `(parcela, portal_uid)`. Es estado de presentación: no genera `DoorStateChanged`, no entra en el
/// `ChunkDeltaLog` ni en la caché de parcelas descargadas.
#[derive(Resource, Debug, Default, Clone)]
pub struct DoorHolds(pub BTreeMap<(ParcelId, u32), u32>);

impl DoorHolds {
    pub fn held(&self, parcel: ParcelId, uid: u32) -> bool {
        self.0.get(&(parcel, uid)).is_some_and(|&n| n > 0)
    }

    pub fn hold(&mut self, parcel: ParcelId, uid: u32) {
        *self.0.entry((parcel, uid)).or_default() += 1;
    }

    pub fn release(&mut self, parcel: ParcelId, uid: u32) {
        if let Some(n) = self.0.get_mut(&(parcel, uid)) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                self.0.remove(&(parcel, uid));
            }
        }
    }
}

/// Estado efectivo de una puerta: abierta en el estado guardado o sujeta por algún peatón.
pub fn door_open(sim: &ParcelSim, holds: Option<&DoorHolds>, uid: u32) -> bool {
    sim.doors.get(&uid).copied().unwrap_or(false) || holds.is_some_and(|h| h.held(sim.id, uid))
}

/// Capa de malla que puede contener un `struct_<id>_mesh`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MeshLayer {
    ExteriorLod0,
    ExteriorLod1,
    Interior,
}

/// Entidad visual de un nodo estructural (`struct_<id>_mesh`).
#[derive(Component, Debug, Clone, Copy)]
pub struct StructMesh {
    pub parcel: ParcelId,
    pub node: StructuralNodeId,
    pub layer: MeshLayer,
}

/// Entidad de colisión de un nodo estructural (`struct_<id>_col`).
#[derive(Component, Debug, Clone, Copy)]
pub struct StructCollider {
    pub parcel: ParcelId,
    pub node: StructuralNodeId,
}

/// `false` cuando el nodo está `Collapsed`: malla oculta y colisionador desactivado (documento 03 §5.3).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructActive(pub bool);

/// Resultado de la selección de LOD/interior para una capa de parcela ([`ParcelLayerRoot`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerShown(pub bool);

/// Fragmento de escombro: lo crea `city_physics` y lo dibuja `city_render` (documento 03 §5.3).
/// `size`: aristas aproximadas (m); `parcel`/`node`: nodo cuyo colapso lo generó;
/// `color`: color sRGB de la primitiva de la que salió el fragmento (fachada,
/// persiana, balcón…), para que el escombro se parezca al edificio roto;
/// `seed`: semilla de forma/variación y orden de nacimiento (para el techo total).
#[derive(Component, Debug, Clone, Copy)]
pub struct Debris {
    pub size: [f32; 3],
    pub parcel: ParcelId,
    pub node: StructuralNodeId,
    pub color: [f32; 3],
    pub seed: u32,
}

/// Golpe de un trozo (o de una pieza entera) contra el suelo o la pila.
/// Alimenta el polvo, el sonido y la sacudida.
#[derive(Message, Debug, Clone, Copy)]
pub struct RubbleHit {
    pub pos: [f32; 3],
    /// Velocidad de caída al chocar (m/s).
    pub speed: f32,
    pub mass_kg: f32,
    pub color: [f32; 3],
    /// Pieza entera del edificio (paño, forjado), no un trozo suelto.
    pub whole: bool,
}

/// Paños rotos directamente por una explosión en este fotograma, con los
/// segundos que esperan antes de romperse: 0 el impactado y un poco más
/// cada vecino, del más cercano al más lejano. Lo llena quien aplica la
/// explosión y lo vacía `city_physics` al marcar el colapso. Lo que cae
/// después por falta de apoyo no está aquí: sigue su retardo por altura.
#[derive(Resource, Default, Debug, Clone)]
pub struct BlastBreaks(pub BTreeMap<(ParcelId, StructuralNodeId), BlastHit>);

/// Impacto que rompe una pieza: de él salen despedidos los trozos.
#[derive(Debug, Clone, Copy, Default)]
pub struct BlastHit {
    pub delay: f32,
    pub pos: [f32; 3],
    /// Hacia dónde iba el misil.
    pub dir: [f32; 3],
}

/// Trozo irregular: contorno convexo en el plano XY, grosor en Z y un color
/// por cara. Lo crea `city_physics` y lo dibuja `city_render`.
#[derive(Component, Debug, Clone)]
pub struct Shard {
    pub outline: Vec<[f32; 2]>,
    pub thick: f32,
    pub front: [f32; 3],
    pub back: [f32; 3],
    /// Material interior: ladrillo u hormigón.
    pub side: [f32; 3],
    pub kind: ShardKind,
}

/// De qué pieza sale un trozo: decide lo que enseñan sus caras.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShardKind {
    /// Pared o suelo con enlucido.
    #[default]
    Wall,
    /// Tejado: teja por fuera y barro por dentro.
    Roof,
    /// Muro de sillares: piedra hasta el fondo.
    Masonry,
    /// Piedra maciza: se dibuja como un cascote, sin caras lisas.
    Rock,
    Glass,
    /// Perfil del marco de una luna.
    Metal,
}

/// Cascote diminuto: solo se ve, no choca. Cae con gravedad y se encoge.
#[derive(Component, Debug, Clone, Copy)]
pub struct Crumb {
    pub vel: [f32; 3],
    pub spin: [f32; 3],
    pub size: f32,
    pub color: [f32; 3],
    pub seed: u32,
    pub age: f32,
}

pub const BRICK: [f32; 3] = [0.58, 0.33, 0.24];
pub const CONCRETE: [f32; 3] = [0.50, 0.49, 0.46];

/// Eje fino de una caja (0 = X, 1 = Y, 2 = Z): perpendicular a su cara grande.
pub fn thin_axis([x, y, z]: [f32; 3]) -> usize {
    if y <= x && y <= z { 1 } else if x < z { 0 } else { 2 }
}

/// ¿Es de hormigón (suelo, cubierta o pilar)? Si no, de ladrillo.
pub fn is_concrete(size: [f32; 3]) -> bool {
    thin_axis(size) == 1 || (size[0] < 0.6 && size[2] < 0.6)
}

/// Nodo colapsado en la simulación pero aún en pie a la vista: cruje, se hunde
/// y se inclina durante `delay` segundos antes de romperse en escombros
/// (colapso progresivo, Nico 2026-12-20). Lo inserta `city_physics` al caer
/// `StructActive`, lo anima `city_render` y lo retira `city_physics` al
/// generar los fragmentos. `base_pos`/`base_rot`: transform original de la
/// entidad de malla, para aplicar el desplazamiento sin acumular error.
#[derive(Component, Debug, Clone, Copy)]
pub struct Collapsing {
    pub age: f32,
    pub delay: f32,
    /// Lo rompió la explosión, no la falta de apoyo: pasa delante en la cola.
    pub blast: bool,
    /// Posición y dirección del impacto, si lo hubo.
    pub impact: Option<([f32; 3], [f32; 3])>,
    pub seed: u32,
    pub base_pos: [f32; 3],
    pub base_rot: [f32; 4],
    /// Centroide del nodo en local (pivote de la inclinación) y en mundo
    /// (para el polvo de la base).
    pub pivot: [f32; 3],
    pub pivot_world: [f32; 3],
}

/// Montículo de escombros asentado bajo un nodo colapsado: lo crea
/// `city_physics` al romperse el nodo y lo dibuja/anima `city_render`
/// (crece con el polvo y queda como resto permanente del derrumbe).
/// `extent`: huella aproximada (m) en X/Z de mundo.
#[derive(Component, Debug, Clone, Copy)]
pub struct RubbleMound {
    pub parcel: ParcelId,
    pub extent: [f32; 2],
    pub height_m: f32,
    pub color: [f32; 3],
    pub seed: u32,
}

/// Marca de daño visible sobre un nodo que sigue en pie (grietas y quemado):
/// la crea la aplicación al dañar el nodo y `city_render` la retira si el
/// nodo acaba colapsando, para que nunca quede flotando en el aire.
#[derive(Component, Debug, Clone, Copy)]
pub struct DamageMark {
    pub parcel: ParcelId,
    pub node: StructuralNodeId,
}

/// Ordenación: `city_physics` marca los nodos que empiezan a colapsar antes
/// de que `city_render` decida la visibilidad, para que no haya un fotograma
/// de hueco antes del crujido.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CollapseFxSet;

/// Escombros de las parcelas descargadas por el streaming (decisión 2.20).
#[derive(Resource, Debug, Default, Clone)]
pub struct DebrisCache(pub std::collections::BTreeMap<ParcelId, Vec<city_types::DebrisRecord>>);

/// Posición global del observador (cámara), en metros. La fija la aplicación.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct ViewerPos(pub [f64; 3]);

/// Parcela con su altura envolvente (para la distancia a la caja, documento 04 §1).
#[derive(Component, Debug, Clone, Copy)]
pub struct ParcelBounds {
    pub parcel: ParcelId,
    pub height_m: f32,
}

/// Estado autoritativo de las parcelas cargadas.
#[derive(Resource, Default)]
pub struct LoadedParcels(pub BTreeMap<ParcelId, ParcelSim>);

/// Chunks activos (rejilla de streaming).
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct ActiveChunks(pub BTreeSet<ChunkCoord>);

/// Sistema de ordenación: actualiza [`StructActive`] antes de que render y física lo consuman.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructSyncSet;

pub struct CityStreamPlugin;

impl Plugin for CityStreamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadedParcels>()
            .init_resource::<BlastBreaks>()
            .init_resource::<ActiveChunks>()
            .init_resource::<ViewerPos>()
            .init_resource::<VisibleRooms>()
            .init_resource::<ParcelCatalog>()
            .init_resource::<ParcelStateCache>()
            .init_resource::<DebrisCache>()
            .add_message::<DistrictAwake>()
            .add_message::<DistrictAsleep>()
            .add_message::<LoadParcel>()
            .add_message::<UnloadParcel>()
            .add_message::<RubbleHit>()
            .add_systems(PreUpdate, update_streaming)
            .add_systems(
                PostUpdate,
                (
                    tag_ready_layers,
                    tag_interior_content,
                    (select_parcel_layers, sync_struct_active_meshes, sync_struct_active_colliders, update_room_visibility),
                )
                    .chain()
                    .in_set(StructSyncSet),
            );
    }
}

fn node_active(parcels: &LoadedParcels, parcel: ParcelId, node: StructuralNodeId) -> bool {
    parcels
        .0
        .get(&parcel)
        .and_then(|p| p.graph.node(node))
        .is_none_or(|n| n.state != NodeState::Collapsed)
}

/// Huella de los nodos colapsados por parcela cargada. `structural_hash`
/// no sirve de clave: es la huella del manifiesto y no se actualiza al
/// colapsar. Barrer los nodos (cientos por parcela) es mucho más barato
/// que barrer todas las entidades de malla/colisión (miles) cada fotograma.
fn collapsed_fingerprints(parcels: &LoadedParcels, out: &mut BTreeMap<ParcelId, u64>) {
    out.clear();
    for (id, p) in &parcels.0 {
        // FNV-1a sobre los id colapsados en orden de grafo.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for n in p.graph.nodes() {
            if n.state == NodeState::Collapsed {
                h ^= n.id.0 as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        out.insert(*id, h);
    }
}

/// Estado de barrido de un `sync_struct_active_*`: huellas del último
/// barrido completo. Sin cambios de colapso ni entidades nuevas, el
/// resultado sería el mismo y se salta el barrido entero.
#[derive(Default)]
pub struct SyncCache {
    last: Option<BTreeMap<ParcelId, u64>>,
    current: BTreeMap<ParcelId, u64>,
}

impl SyncCache {
    fn needs_sweep(&mut self, parcels: &LoadedParcels, any_added: bool) -> bool {
        collapsed_fingerprints(parcels, &mut self.current);
        if !any_added && self.last.as_ref() == Some(&self.current) {
            return false;
        }
        self.last = Some(std::mem::take(&mut self.current));
        true
    }
}

pub fn sync_struct_active_meshes(
    parcels: Res<LoadedParcels>,
    mut commands: Commands,
    mut cache: Local<SyncCache>,
    added: Query<(), Added<StructMesh>>,
    q: Query<(Entity, &StructMesh, Option<&StructActive>)>,
) {
    if !cache.needs_sweep(&parcels, !added.is_empty()) {
        return;
    }
    for (e, m, cur) in &q {
        let want = StructActive(node_active(&parcels, m.parcel, m.node));
        if cur != Some(&want) {
            commands.entity(e).insert(want);
        }
    }
}

pub fn sync_struct_active_colliders(
    parcels: Res<LoadedParcels>,
    mut commands: Commands,
    mut cache: Local<SyncCache>,
    added: Query<(), Added<StructCollider>>,
    q: Query<(Entity, &StructCollider, Option<&StructActive>)>,
) {
    if !cache.needs_sweep(&parcels, !added.is_empty()) {
        return;
    }
    for (e, c, cur) in &q {
        let want = StructActive(node_active(&parcels, c.parcel, c.node));
        if cur != Some(&want) {
            commands.entity(e).insert(want);
        }
    }
}

/// Selección de capa por parcela (documento 04 §1): LOD0/LOD1/LOD2 exterior e interior.
pub fn select_parcel_layers(
    viewer: Res<ViewerPos>,
    parcels: Res<LoadedParcels>,
    holds: Option<Res<DoorHolds>>,
    bounds: Query<&ParcelBounds>,
    mut commands: Commands,
    roots: Query<(Entity, &ParcelLayerRoot, Option<&LayerShown>)>,
    mut prev: Local<BTreeMap<ParcelId, ParcelStreamState>>,
    mut states: Local<BTreeMap<ParcelId, ParcelStreamState>>,
) {
    // Mapas reutilizados entre fotogramas (antes: un BTreeMap nuevo por
    // fotograma) e histéresis de LOD para no alternar capas en el umbral.
    states.clear();
    for b in &bounds {
        let Some(p) = parcels.0.get(&b.parcel) else { continue };
        let d = distance_to_parcel(&p.placement, viewer.0, b.height_m as f64);
        // Excepción de LOD2 → LOD1 si hay algún nodo colapsado (documento 04 §1).
        let exterior_collapsed = p.graph.nodes().iter().any(|n| n.state == NodeState::Collapsed);
        let portal_open = p.doors.keys().any(|&uid| door_open(p, holds.as_deref(), uid));
        let st = parcel_stream_state_hysteresis(prev.get(&b.parcel).copied(), d, false, portal_open, exterior_collapsed);
        states.insert(b.parcel, st);
    }
    for (e, r, cur) in &roots {
        let Some(st) = states.get(&r.parcel) else { continue };
        let want = LayerShown(match r.layer {
            ParcelLayer::Lod0 => st.lod == Lod::Lod0,
            ParcelLayer::Lod1 => st.lod == Lod::Lod1,
            ParcelLayer::Lod2 => st.lod == Lod::Lod2,
            ParcelLayer::Interior => st.interior,
            ParcelLayer::Collision => false, // nunca visible; su carga la decide `collision`
        });
        if cur != Some(&want) {
            commands.entity(e).insert(want);
        }
    }
    std::mem::swap(&mut *prev, &mut *states);
}
