//! Peatones (Fase 3, documento 03 §7): agentes que recorren rutas de la red peatonal del distrito
//! (aceras, portales, escaleras). Las rutas se calculan en un hilo propio, que posee la
//! [`DistrictNav`] y genera las NavMesh sin bloquear el fotograma (docs/PRUEBA_NAVMESH.md, obs. 6).
//!
//! Limitaciones de esta versión: los peatones no tienen colisión física y atraviesan las puertas
//! cerradas (no las abren en el `ChunkDeltaLog`); no hay evasión entre peatones.

use bevy::prelude::*;
use city_sim::nav::{NavAgent, RecastPolyanya};
use city_sim::pednav::{DistrictNav, DistrictRoute, NavLink, NavPiece, ParcelNav};
use city_types::{DistrictCoord, ParcelId, ParcelPlacement};
use rand_chacha::rand_core::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

/// Agente peatonal (m): radio 0,3, altura 1,7, escalón 0,2 (decisión 2.29).
pub const AGENT: NavAgent = NavAgent { radius: 0.3, height: 1.7, max_climb: 0.2 };
/// Velocidad de paseo (m/s). Valor provisional.
pub const WALK_SPEED: f32 = 1.3;

#[derive(Resource, Clone, Copy)]
pub struct PedestrianConfig {
    pub count: usize,
    /// Mallas visibles (falso en tests sin render).
    pub visual: bool,
    pub seed: u64,
}

impl Default for PedestrianConfig {
    fn default() -> Self {
        Self { count: 40, visual: true, seed: 1 }
    }
}

pub enum NavRequest {
    /// Ruta desde `from` (o desde una acera al azar) hasta un destino al azar.
    Wander { ped: Entity, from: Option<[f32; 3]>, seed: u64 },
    Collapse { parcel: ParcelId, node: u32 },
    Door { parcel: ParcelId, uid: u32, open: bool },
    /// Estado de la parcela reiniciado (recarga): se rehace su navegación.
    Reset { parcel: ParcelId },
}

pub struct NavReply {
    pub ped: Entity,
    pub route: Option<DistrictRoute>,
}

/// Canal con el hilo de navegación.
#[derive(Resource)]
pub struct NavService {
    pub tx: Sender<NavRequest>,
    rx: Mutex<Receiver<NavReply>>,
}

/// Fuente de navegación de una parcela: colocación, piezas y enlaces (para rehacerla).
pub type NavSource = (ParcelPlacement, Vec<NavPiece>, Vec<NavLink>);

/// Lee la geometría de navegación de todas las parcelas del catálogo.
pub fn nav_sources(assets_root: &std::path::Path, catalog: &city_stream::ParcelCatalog) -> BTreeMap<ParcelId, NavSource> {
    let mut out = BTreeMap::new();
    for (id, e) in &catalog.0 {
        let dir = assets_root.join(&e.asset_dir);
        let manifest_path = assets_root.join("parcels").join(&e.folder).join("manifest.toml");
        let Ok(text) = std::fs::read_to_string(&manifest_path) else { continue };
        let Ok(m) = city_proto::ParcelManifest::from_toml(&text) else { continue };
        let m = match city_procgen::expand_manifest(&m) {
            Ok(Some((full, _))) => full,
            Ok(None) => m,
            Err(err) => {
                warn!("navegación de {}: {err}", e.folder);
                continue;
            }
        };
        let (Ok(col), Ok(int)) = (std::fs::read(dir.join("collision.glb")), std::fs::read(dir.join("interior.glb"))) else { continue };
        let portals: Vec<(u32, [[f32; 3]; 2])> = m.portals.iter().filter_map(|p| Some((p.uid, p.nav_offmesh_link?))).collect();
        match city_stream::navsource::parcel_nav_source(&col, &int, &portals, e.placement.size.meters() / 2.0) {
            Ok((pieces, links)) => {
                out.insert(*id, (e.placement, pieces, links));
            }
            Err(err) => warn!("navegación de {}: {err}", e.folder),
        }
    }
    out
}

fn parcel_nav(pieces: &[NavPiece], links: &[NavLink]) -> ParcelNav<RecastPolyanya> {
    ParcelNav::new(RecastPolyanya::new(AGENT), pieces.to_vec(), links.to_vec())
}

/// Elige un destino al azar: 60 % interior de un edificio (planta al azar), 40 % acera.
fn random_target(nav: &DistrictNav<RecastPolyanya>, ids: &[ParcelId], rng: &mut ChaCha8Rng) -> Option<[f32; 3]> {
    let id = ids[(rng.next_u32() as usize) % ids.len()];
    if rng.next_u32() % 10 < 6 {
        let floors = nav.floors(id)?;
        let y = floors[(rng.next_u32() as usize) % floors.len()];
        let f = nav.frame(id)?;
        let u = |r: &mut ChaCha8Rng| (r.next_u32() as f32 / u32::MAX as f32 - 0.5) * f.half;
        Some(f.to_world([u(rng), y, u(rng)]))
    } else {
        nav.street_point(id)
    }
}

/// Bucle del hilo de navegación.
pub fn run_worker(sources: BTreeMap<ParcelId, NavSource>, district: DistrictCoord, rx: Receiver<NavRequest>, tx: Sender<NavReply>) {
    let mut nav = DistrictNav::new(district, RecastPolyanya { agent: AGENT, cell_size_fraction: 1.0 });
    for (p, pieces, links) in sources.values() {
        nav.add_parcel(p, parcel_nav(pieces, links));
    }
    let ids: Vec<ParcelId> = nav.parcel_ids().collect();
    let mut collapsed: BTreeMap<ParcelId, BTreeSet<u32>> = BTreeMap::new();
    while let Ok(req) = rx.recv() {
        match req {
            NavRequest::Wander { ped, from, seed } => {
                let mut rng = ChaCha8Rng::seed_from_u64(seed);
                let mut route = None;
                for _ in 0..6 {
                    let start = match from {
                        Some(p) => Some(p),
                        None => nav.street_point(ids[(rng.next_u32() as usize) % ids.len()]),
                    };
                    let (Some(start), Some(to)) = (start, random_target(&nav, &ids, &mut rng)) else { continue };
                    if let Some(r) = nav.route(start, to).filter(|r| r.points.len() > 1) {
                        route = Some(r);
                        break;
                    }
                }
                if tx.send(NavReply { ped, route }).is_err() {
                    return;
                }
            }
            NavRequest::Collapse { parcel, node } => {
                collapsed.entry(parcel).or_default().insert(node);
                nav.collapse(parcel, node);
            }
            NavRequest::Door { parcel, uid, open } => nav.set_door(parcel, uid, open),
            NavRequest::Reset { parcel } => {
                collapsed.remove(&parcel);
                if let Some((p, pieces, links)) = sources.get(&parcel) {
                    nav.replace_parcel(p, parcel_nav(pieces, links));
                }
            }
        }
    }
}

#[derive(Component, Debug)]
pub struct Pedestrian {
    pub route: Vec<[f32; 3]>,
    pub parcels: Vec<ParcelId>,
    pub next: usize,
    /// Esperando ruta del hilo de navegación.
    pub pending: bool,
    /// Aún no ha aparecido (sin posición).
    pub placed: bool,
    pub rest_s: f32,
    seed: u64,
}

impl Pedestrian {
    fn next_seed(&mut self) -> u64 {
        // SplitMix64 (Steele, Lea y Flood, 2014): semillas distintas por petición.
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

pub struct PedestrianPlugin;

impl Plugin for PedestrianPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PedestrianConfig>()
            .add_systems(Startup, start_service)
            .add_systems(PostStartup, spawn_pedestrians)
            .add_systems(Update, (sync_world_state, receive_routes, walk).chain());
    }
}

fn start_service(mut commands: Commands, root: Res<crate::parcel::AssetsRoot>, catalog: Res<city_stream::ParcelCatalog>) {
    let sources = nav_sources(&root.0, &catalog);
    let (req_tx, req_rx) = channel();
    let (rep_tx, rep_rx) = channel();
    std::thread::Builder::new()
        .name("pednav".into())
        .spawn(move || run_worker(sources, DistrictCoord::new(0, 0), req_rx, rep_tx))
        .expect("hilo de navegación");
    commands.insert_resource(NavService { tx: req_tx, rx: Mutex::new(rep_rx) });
}

fn spawn_pedestrians(
    mut commands: Commands,
    cfg: Res<PedestrianConfig>,
    service: Res<NavService>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let visual = match (cfg.visual, meshes, materials) {
        (true, Some(mut meshes), Some(mut materials)) => {
            let mesh = meshes.add(Capsule3d::new(0.25, 1.2));
            let palette = [(0.75, 0.3, 0.25), (0.25, 0.45, 0.7), (0.85, 0.7, 0.3), (0.35, 0.6, 0.35), (0.6, 0.4, 0.65), (0.9, 0.9, 0.85)];
            let mats: Vec<_> = palette.iter().map(|&(r, g, b)| materials.add(Color::srgb(r, g, b))).collect();
            Some((mesh, mats))
        }
        _ => None,
    };
    for i in 0..cfg.count {
        let mut ped = Pedestrian { route: Vec::new(), parcels: Vec::new(), next: 0, pending: true, placed: false, rest_s: 0.0, seed: cfg.seed ^ (i as u64) << 20 };
        let seed = ped.next_seed();
        let mut e = commands.spawn((Name::new(format!("peatón {i}")), Transform::default(), Visibility::Hidden));
        if let Some((mesh, mats)) = &visual {
            e.insert((Mesh3d(mesh.clone()), MeshMaterial3d(mats[i % mats.len()].clone())));
        }
        let id = e.insert(ped).id();
        let _ = service.tx.send(NavRequest::Wander { ped: id, from: None, seed });
    }
}

/// Envía al hilo de navegación los colapsos y puertas de las parcelas cargadas; los peatones cuya
/// ruta cruza una parcela con colapsos nuevos piden ruta otra vez.
fn sync_world_state(
    service: Res<NavService>,
    loaded: Option<Res<city_stream::LoadedParcels>>,
    mut sent: Local<BTreeMap<ParcelId, (BTreeSet<u32>, BTreeMap<u32, bool>)>>,
    mut peds: Query<(Entity, &mut Pedestrian, &Transform)>,
) {
    let Some(loaded) = loaded else { return };
    let mut changed: BTreeSet<ParcelId> = BTreeSet::new();
    for (id, sim) in &loaded.0 {
        let now: BTreeSet<u32> = sim.collapsed().iter().map(|n| n.0).collect();
        let entry = sent.entry(*id).or_default();
        if !entry.0.is_subset(&now) {
            // Nodos que vuelven a estar en pie (recarga): se rehace la parcela.
            let _ = service.tx.send(NavRequest::Reset { parcel: *id });
            entry.0.clear();
            entry.1.clear();
            changed.insert(*id);
        }
        for n in now.difference(&entry.0) {
            let _ = service.tx.send(NavRequest::Collapse { parcel: *id, node: *n });
            changed.insert(*id);
        }
        entry.0 = now;
        for (uid, open) in &sim.doors {
            if entry.1.get(uid) != Some(open) {
                let _ = service.tx.send(NavRequest::Door { parcel: *id, uid: *uid, open: *open });
                entry.1.insert(*uid, *open);
            }
        }
    }
    if changed.is_empty() {
        return;
    }
    for (e, mut p, t) in &mut peds {
        if p.placed && !p.pending && p.next < p.route.len() && p.parcels.iter().any(|id| changed.contains(id)) {
            p.pending = true;
            let seed = p.next_seed();
            let _ = service.tx.send(NavRequest::Wander { ped: e, from: Some(foot(t)), seed });
        }
    }
}

const HALF_HEIGHT: f32 = 0.85;

fn foot(t: &Transform) -> [f32; 3] {
    [t.translation.x, t.translation.y - HALF_HEIGHT, t.translation.z]
}

fn receive_routes(service: Res<NavService>, mut peds: Query<(&mut Pedestrian, &mut Transform, &mut Visibility)>) {
    let Ok(rx) = service.rx.lock() else { return };
    while let Ok(reply) = rx.try_recv() {
        let Ok((mut p, mut t, mut vis)) = peds.get_mut(reply.ped) else { continue };
        p.pending = false;
        match reply.route {
            Some(r) => {
                if !p.placed {
                    let s = r.points[0];
                    t.translation = Vec3::new(s[0], s[1] + HALF_HEIGHT, s[2]);
                    p.placed = true;
                    *vis = Visibility::Inherited;
                }
                p.route = r.points;
                p.parcels = r.parcels;
                p.next = 1;
            }
            None => {
                // Sin ruta (p. ej., su planta se ha derrumbado): reaparece en una acera.
                p.placed = false;
                p.route.clear();
                p.rest_s = 1.0;
                *vis = Visibility::Hidden;
            }
        }
    }
}

fn walk(time: Res<Time>, service: Res<NavService>, mut peds: Query<(Entity, &mut Pedestrian, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut p, mut t) in &mut peds {
        if p.pending {
            continue;
        }
        if p.next >= p.route.len() {
            p.rest_s -= dt;
            if p.rest_s <= 0.0 {
                p.pending = true;
                p.rest_s = 2.0 + (p.next_seed() % 4000) as f32 / 1000.0;
                let seed = p.next_seed();
                let from = if p.placed { Some(foot(&t)) } else { None };
                let _ = service.tx.send(NavRequest::Wander { ped: e, from, seed });
            }
            continue;
        }
        let mut budget = WALK_SPEED * dt;
        while budget > 0.0 && p.next < p.route.len() {
            let target = p.route[p.next];
            let goal = Vec3::new(target[0], target[1] + HALF_HEIGHT, target[2]);
            let d = goal - t.translation;
            let len = d.length();
            if len <= budget {
                t.translation = goal;
                budget -= len;
                p.next += 1;
            } else {
                t.translation += d / len * budget;
                let flat = Vec3::new(d.x, 0.0, d.z);
                if flat.length_squared() > 1e-6 {
                    t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, flat.normalize());
                }
                budget = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El hilo de navegación responde a `Wander` con rutas válidas del distrito.
    #[test]
    fn worker_answers_wander_requests() {
        let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        let catalog = crate::parcel::build_catalog(&root);
        let sources = nav_sources(&root, &catalog);
        assert_eq!(sources.len(), 48);
        let (req_tx, req_rx) = channel();
        let (rep_tx, rep_rx) = channel();
        std::thread::spawn(move || run_worker(sources, DistrictCoord::new(0, 0), req_rx, rep_tx));
        let mut world = World::new();
        let ents: Vec<Entity> = (0..8).map(|_| world.spawn_empty().id()).collect();
        for (i, e) in ents.iter().enumerate() {
            req_tx.send(NavRequest::Wander { ped: *e, from: None, seed: i as u64 + 1 }).unwrap();
        }
        let mut ok = 0;
        for _ in 0..ents.len() {
            let r = rep_rx.recv_timeout(std::time::Duration::from_secs(60)).expect("respuesta");
            if let Some(route) = r.route {
                assert!(route.length > 0.0 && route.points.len() >= 2);
                ok += 1;
            }
        }
        assert!(ok >= 6, "rutas encontradas: {ok} de 8");
    }
}
