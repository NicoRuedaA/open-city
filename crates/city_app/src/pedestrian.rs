//! Peatones (Fase 3, documento 03 §7): agentes que recorren rutas de la red peatonal del distrito
//! (aceras, portales, escaleras). Las rutas se calculan en un hilo propio, que posee la
//! [`DistrictNav`] y genera las NavMesh sin bloquear el fotograma (docs/PRUEBA_NAVMESH.md, obs. 6).
//!
//! Puertas: al llegar a un portal, el peatón lo abre, espera [`DOOR_OPEN_WAIT_S`] si estaba
//! cerrado, lo cruza y lo suelta al llegar al otro lado ([`DoorHolds`]). Estas aperturas no se
//! registran en el `ChunkDeltaLog`.
//!
//! Limitaciones de esta versión: los peatones no tienen colisión física; no hay evasión entre
//! peatones.

use bevy::prelude::*;
use city_sim::nav::{NavAgent, RecastPolyanya};
use city_sim::pednav::{DistrictNav, DistrictRoute, NavLink, NavPiece, ParcelNav};
use city_sim::witness::{classify, Perception, PerceptionRadii};
use city_stream::{door_open, DoorHolds, LoadedParcels};
use city_types::{DistrictCoord, NodeState, ParcelId, ParcelPlacement};
use rand_chacha::rand_core::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

/// Agente peatonal (m): radio 0,3, altura 1,7, escalón 0,2 (decisión 2.29).
pub const AGENT: NavAgent = NavAgent { radius: 0.3, height: 1.7, max_climb: 0.2 };
/// Velocidad de paseo (m/s). Valor provisional.
pub const WALK_SPEED: f32 = 1.3;
/// Espera ante una puerta cerrada mientras se abre (s). Valor provisional de presentación.
pub const DOOR_OPEN_WAIT_S: f32 = 0.5;

#[derive(Resource, Clone, Copy)]
pub struct PedestrianConfig {
    pub count: usize,
    /// Mallas visibles (falso en tests sin render).
    pub visual: bool,
    pub seed: u64,
}

impl Default for PedestrianConfig {
    fn default() -> Self {
        // OC_PEDESTRIANS=N: medición de rendimiento con N peatones animados
        // (p. ej. OC_BENCH=1 OC_PEDESTRIANS=100 cargo run --release -p city_app).
        let count = std::env::var("OC_PEDESTRIANS").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
        Self { count, visual: true, seed: 1 }
    }
}

pub enum NavRequest {
    /// Ruta desde `from` (o desde una acera al azar) hasta un destino al azar.
    Wander { ped: Entity, from: Option<[f32; 3]>, seed: u64 },
    /// Búsqueda alrededor de `center` (policía, `crate::police`): sin `from`, aparece en una de las 3
    /// aceras más cercanas a `center` que estén a `radius_m` o más (fuera de la vista); con `first`, va a la acera de la parcela de `center`; si no, a
    /// una acera o planta baja de una parcela cuyo centro está a `radius_m` o menos.
    Search { ped: Entity, from: Option<[f32; 3]>, center: [f32; 3], radius_m: f32, first: bool, seed: u64 },
    /// Ruta a una acera al azar (retirada).
    ToStreet { ped: Entity, from: [f32; 3], seed: u64 },
    /// Ruta de `from` a `to`.
    To { ped: Entity, from: [f32; 3], to: [f32; 3] },
    /// Qué agentes ven al jugador (`crate::police`): a `sight_m` o menos y con línea de visión.
    SeePlayer { target: [f32; 3], sight_m: f32, eyes: Vec<(Entity, [f32; 3])> },
    Collapse { parcel: ParcelId, node: u32 },
    /// Estado de la parcela reiniciado (recarga): se rehace su navegación.
    Reset { parcel: ParcelId },
    /// Evento que pueden presenciar testigos (decisión 2.34): posición del nodo (o centro de la
    /// parcela), percepción de cada posible testigo y línea de visión.
    Disturbance { event: u64, parcel: ParcelId, node: Option<u32>, loud: bool, radii: PerceptionRadii, eyes: Vec<(Entity, [f32; 3])> },
}

/// Agentes que ven al jugador en `target`.
pub struct PlayerSeen {
    pub target: [f32; 3],
    pub seen: Vec<Entity>,
}

/// Testigos de un evento.
pub struct Sighting {
    pub event: u64,
    pub pos: [f32; 3],
    pub witnesses: Vec<Entity>,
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
    pub sight_rx: Mutex<Receiver<Sighting>>,
    pub seen_rx: Mutex<Receiver<PlayerSeen>>,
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

/// Elige un destino al azar: 60 % un punto navegable de una planta al azar de un edificio, 40 % acera.
pub fn random_target(nav: &mut DistrictNav<RecastPolyanya>, ids: &[ParcelId], rng: &mut ChaCha8Rng) -> Option<[f32; 3]> {
    let id = ids[(rng.next_u32() as usize) % ids.len()];
    if rng.next_u32() % 10 < 6 {
        let n = nav.floors(id)?.len();
        let region = (rng.next_u32() as usize) % n;
        let mut u = || (rng.next_u32() >> 8) as f32 / (1u32 << 24) as f32;
        let u = [u(), u(), u()];
        nav.random_point(id, region, u)
    } else {
        nav.street_point(id)
    }
}

/// Bucle del hilo de navegación.
pub fn run_worker(
    sources: BTreeMap<ParcelId, NavSource>,
    district: DistrictCoord,
    rx: Receiver<NavRequest>,
    tx: Sender<NavReply>,
    sight_tx: Sender<Sighting>,
    seen_tx: Sender<PlayerSeen>,
) {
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
                    let (Some(start), Some(to)) = (start, random_target(&mut nav, &ids, &mut rng)) else { continue };
                    if let Some(r) = nav.route(start, to).filter(|r| r.points.len() > 1) {
                        route = Some(r);
                        break;
                    }
                }
                if tx.send(NavReply { ped, route }).is_err() {
                    return;
                }
            }
            NavRequest::Search { ped, from, center, radius_m, first, seed } => {
                let mut rng = ChaCha8Rng::seed_from_u64(seed);
                let flat = |p: [f32; 3]| ((p[0] - center[0]).powi(2) + (p[2] - center[2]).powi(2)).sqrt();
                let mut far: Vec<[f32; 3]> = ids.iter().filter_map(|id| nav.street_point(*id)).filter(|p| flat(*p) >= radius_m).collect();
                far.sort_by(|a, b| flat(*a).total_cmp(&flat(*b)));
                far.truncate(3);
                let near: Vec<ParcelId> = ids.iter().copied().filter(|id| nav.frame(*id).is_some_and(|f| flat([f.center[0], 0.0, f.center[1]]) <= radius_m)).collect();
                let mut route = None;
                for _ in 0..6 {
                    let start = match from {
                        Some(p) => Some(p),
                        None if !far.is_empty() => Some(far[(rng.next_u32() as usize) % far.len()]),
                        None => None,
                    };
                    let to = if first || near.is_empty() {
                        nav.locate(center).and_then(|id| nav.street_point(id)).or(Some(center))
                    } else {
                        let id = near[(rng.next_u32() as usize) % near.len()];
                        if rng.next_u32() % 10 < 6 {
                            nav.street_point(id)
                        } else {
                            let mut u = || (rng.next_u32() >> 8) as f32 / (1u32 << 24) as f32;
                            let u = [u(), u(), u()];
                            nav.random_point(id, 0, u)
                        }
                    };
                    let (Some(start), Some(to)) = (start, to) else { continue };
                    // Ya está en el destino: se queda (una ruta vacía haría que reapareciera lejos).
                    let d = ((start[0] - to[0]).powi(2) + (start[1] - to[1]).powi(2) + (start[2] - to[2]).powi(2)).sqrt();
                    if d < 0.5 {
                        route = Some(DistrictRoute { points: vec![start, start], length: 0.0, parcels: Vec::new(), links: Vec::new(), doors: Vec::new() });
                        break;
                    }
                    if let Some(r) = nav.route(start, to).filter(|r| r.points.len() > 1) {
                        route = Some(r);
                        break;
                    }
                }
                if tx.send(NavReply { ped, route }).is_err() {
                    return;
                }
            }
            NavRequest::SeePlayer { target, sight_m, eyes } => {
                let d = |a: [f32; 3]| ((a[0] - target[0]).powi(2) + (a[1] - target[1]).powi(2) + (a[2] - target[2]).powi(2)).sqrt();
                let seen = eyes.into_iter().filter(|(_, eye)| d(*eye) <= sight_m && nav.line_of_sight(*eye, target, None)).map(|(e, _)| e).collect();
                if seen_tx.send(PlayerSeen { target, seen }).is_err() {
                    return;
                }
            }
            NavRequest::To { ped, from, to } => {
                let d = ((from[0] - to[0]).powi(2) + (from[1] - to[1]).powi(2) + (from[2] - to[2]).powi(2)).sqrt();
                let route = if d < 0.5 {
                    Some(DistrictRoute { points: vec![from, from], length: 0.0, parcels: Vec::new(), links: Vec::new(), doors: Vec::new() })
                } else {
                    nav.route(from, to).filter(|r| r.points.len() > 1)
                };
                if tx.send(NavReply { ped, route }).is_err() {
                    return;
                }
            }
            NavRequest::ToStreet { ped, from, seed } => {
                let mut rng = ChaCha8Rng::seed_from_u64(seed);
                let mut route = None;
                for _ in 0..6 {
                    let Some(to) = nav.street_point(ids[(rng.next_u32() as usize) % ids.len()]) else { continue };
                    if let Some(r) = nav.route(from, to).filter(|r| r.points.len() > 1) {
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
            NavRequest::Reset { parcel } => {
                collapsed.remove(&parcel);
                if let Some((p, pieces, links)) = sources.get(&parcel) {
                    nav.replace_parcel(p, parcel_nav(pieces, links));
                }
            }
            NavRequest::Disturbance { event, parcel, node, loud, radii, eyes } => {
                let center = || nav.frame(parcel).map(|f| f.to_world([0.0, 1.0, 0.0]));
                let Some(pos) = node.and_then(|n| nav.node_center(parcel, n)).or_else(center) else { continue };
                let ignore = node.map(|n| (parcel, n));
                let witnesses = eyes
                    .into_iter()
                    .filter(|(_, eye)| match classify(*eye, pos, loud, radii) {
                        Perception::Hears => true,
                        Perception::NeedsSight => nav.line_of_sight(*eye, pos, ignore),
                        Perception::None => false,
                    })
                    .map(|(e, _)| e)
                    .collect();
                if sight_tx.send(Sighting { event, pos, witnesses }).is_err() {
                    return;
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Witnessing {
    pub event: u64,
    pub pos: [f32; 3],
    pub report_in_s: f32,
}

/// Qué hace el agente al terminar cada ruta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Task {
    /// Pasea: destino al azar (peatones).
    Wander,
    /// Busca alrededor de `center` (policía). `first`: la próxima ruta va directa a la zona.
    Search { center: [f32; 3], radius_m: f32, first: bool },
    /// Se retira a una acera (una sola ruta); al llegar queda inactivo (`done`) para que lo retiren.
    Leave { sent: bool },
    /// Vuelve a `to` (una sola ruta; agentes que suben a su coche); al llegar queda inactivo.
    Return { to: [f32; 3], sent: bool },
}

#[derive(Component, Debug)]
pub struct Pedestrian {
    pub route: Vec<[f32; 3]>,
    pub parcels: Vec<ParcelId>,
    /// Cruces de puerta de la ruta (`DistrictRoute::doors`).
    pub doors: Vec<(usize, ParcelId, u32)>,
    /// Puerta que sujeta abierta y punto de la ruta en el que la suelta.
    pub holding: Option<(ParcelId, u32, usize)>,
    /// Espera ante una puerta que se está abriendo (s).
    pub door_wait_s: f32,
    /// Testigo de un evento: parado mirándolo hasta que avisa (`crate::witness`).
    pub witness: Option<Witnessing>,
    pub task: Task,
    /// Velocidad (m/s).
    pub speed: f32,
    /// Retirada terminada (`Task::Leave`).
    pub done: bool,
    pub next: usize,
    /// Esperando ruta del hilo de navegación.
    pub pending: bool,
    /// Aún no ha aparecido (sin posición).
    pub placed: bool,
    pub rest_s: f32,
    seed: u64,
}

impl Pedestrian {
    /// Agente sin colocar, a la espera de su primera ruta.
    pub fn new(seed: u64, task: Task, speed: f32) -> Self {
        Self {
            route: Vec::new(),
            parcels: Vec::new(),
            doors: Vec::new(),
            holding: None,
            door_wait_s: 0.0,
            witness: None,
            task,
            speed,
            done: false,
            next: 0,
            pending: true,
            placed: false,
            rest_s: 0.0,
            seed,
        }
    }

    /// Petición de ruta según la tarea, desde `from` (o sin colocar). `None`: retirada terminada.
    pub fn request(&mut self, ped: Entity, from: Option<[f32; 3]>) -> Option<NavRequest> {
        let seed = self.next_seed();
        match &mut self.task {
            Task::Wander => Some(NavRequest::Wander { ped, from, seed }),
            Task::Search { center, radius_m, first } => {
                let r = NavRequest::Search { ped, from, center: *center, radius_m: *radius_m, first: *first, seed };
                *first = false;
                Some(r)
            }
            Task::Leave { sent: true } => None,
            Task::Leave { sent } => {
                *sent = true;
                from.map(|from| NavRequest::ToStreet { ped, from, seed })
            }
            Task::Return { sent: true, .. } => None,
            Task::Return { to, sent } => {
                *sent = true;
                from.map(|from| NavRequest::To { ped, from, to: *to })
            }
        }
    }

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
            .init_resource::<DoorHolds>()
            .add_systems(Startup, start_service)
            .add_systems(PostStartup, spawn_pedestrians)
            // La animación la pone rocketbox::drive_animation según la velocidad real.
            .add_systems(Update, (sync_world_state, receive_routes, walk).chain().run_if(crate::hud::not_paused));
    }
}

fn start_service(mut commands: Commands, root: Res<crate::parcel::AssetsRoot>, catalog: Res<city_stream::ParcelCatalog>) {
    let sources = nav_sources(&root.0, &catalog);
    let (req_tx, req_rx) = channel();
    let (rep_tx, rep_rx) = channel();
    let (sight_tx, sight_rx) = channel();
    let (seen_tx, seen_rx) = channel();
    std::thread::Builder::new()
        .name("pednav".into())
        .spawn(move || run_worker(sources, DistrictCoord::new(0, 0), req_rx, rep_tx, sight_tx, seen_tx))
        .expect("hilo de navegación");
    commands.insert_resource(NavService { tx: req_tx, rx: Mutex::new(rep_rx), sight_rx: Mutex::new(sight_rx), seen_rx: Mutex::new(seen_rx) });
}

fn spawn_pedestrians(
    mut commands: Commands,
    cfg: Res<PedestrianConfig>,
    service: Res<NavService>,
) {
    for i in 0..cfg.count {
        let seed = cfg.seed ^ (i as u64) << 20;
        let mut ped = Pedestrian::new(seed, Task::Wander, WALK_SPEED);
        let mut e = commands.spawn((Name::new(format!("peatón {i}")), Transform::default(), Visibility::Hidden));
        if cfg.visual {
            // Avatar Rocketbox (fase 2): identidad civil por paso coprimo
            // (sin repetir cerca), tinte/escala por semilla. El dueño mira
            // a -Z al caminar y va a HALF_HEIGHT sobre los pies.
            e.insert(crate::rocketbox::RocketboxAvatar::new(
                crate::rocketbox::civilian_identity(i),
                seed,
                -HALF_HEIGHT,
                std::f32::consts::PI,
            ));
        }
        let ped_id = e.id();
        if let Some(req) = ped.request(ped_id, None) {
            let _ = service.tx.send(req);
        }
        commands.entity(ped_id).insert(ped);
    }
}

/// Envía al hilo de navegación los colapsos de las parcelas cargadas; los peatones cuya ruta cruza
/// una parcela con colapsos nuevos piden ruta otra vez. Las puertas no afectan a la NavMesh
/// (`city_sim::pednav`, «Puertas»).
fn sync_world_state(
    service: Res<NavService>,
    loaded: Option<Res<LoadedParcels>>,
    mut sent: Local<BTreeMap<ParcelId, BTreeSet<u32>>>,
    mut peds: Query<(Entity, &mut Pedestrian, &Transform)>,
) {
    let Some(loaded) = loaded else { return };
    let mut changed: BTreeSet<ParcelId> = BTreeSet::new();
    for (id, sim) in &loaded.0 {
        // Comparación sin asignar: antes se construía un BTreeSet por
        // parcela cargada en cada fotograma aunque no hubiera colapsos.
        {
            let entry = sent.entry(*id).or_default();
            let mut count = 0usize;
            let mut subset = true;
            for n in sim.graph.nodes() {
                if n.state == NodeState::Collapsed {
                    count += 1;
                    subset &= entry.contains(&n.id.0);
                }
            }
            if subset && count == entry.len() {
                continue;
            }
        }
        let now: BTreeSet<u32> = sim.collapsed().iter().map(|n| n.0).collect();
        let entry = sent.entry(*id).or_default();
        if !entry.is_subset(&now) {
            // Nodos que vuelven a estar en pie (recarga): se rehace la parcela.
            let _ = service.tx.send(NavRequest::Reset { parcel: *id });
            entry.clear();
            changed.insert(*id);
        }
        for n in now.difference(entry) {
            let _ = service.tx.send(NavRequest::Collapse { parcel: *id, node: *n });
            changed.insert(*id);
        }
        *entry = now;
    }
    if changed.is_empty() {
        return;
    }
    for (e, mut p, t) in &mut peds {
        if p.placed && !p.pending && p.next < p.route.len() && p.parcels.iter().any(|id| changed.contains(id)) {
            if let Some(req) = p.request(e, Some(foot(t))) {
                p.pending = true;
                let _ = service.tx.send(req);
            }
        }
    }
}

pub const HALF_HEIGHT: f32 = 0.85;

pub fn foot(t: &Transform) -> [f32; 3] {
    [t.translation.x, t.translation.y - HALF_HEIGHT, t.translation.z]
}

/// Suelta la puerta que sujeta el peatón, si sujeta alguna.
pub fn release_door(p: &mut Pedestrian, holds: &mut DoorHolds) {
    if let Some((parcel, uid, _)) = p.holding.take() {
        holds.release(parcel, uid);
    }
    p.door_wait_s = 0.0;
}

fn receive_routes(service: Res<NavService>, mut holds: ResMut<DoorHolds>, mut peds: Query<(&mut Pedestrian, &mut Transform, &mut Visibility)>) {
    let Ok(rx) = service.rx.lock() else { return };
    while let Ok(reply) = rx.try_recv() {
        let Ok((mut p, mut t, mut vis)) = peds.get_mut(reply.ped) else { continue };
        p.pending = false;
        release_door(&mut p, &mut holds);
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
                p.doors = r.doors;
                p.next = 1;
            }
            None => {
                // Sin ruta (p. ej., su planta se ha derrumbado): reaparece en una acera.
                p.placed = false;
                p.route.clear();
                p.doors.clear();
                p.rest_s = 1.0;
                *vis = Visibility::Hidden;
            }
        }
    }
}

fn walk(
    time: Res<Time>,
    service: Res<NavService>,
    loaded: Option<Res<LoadedParcels>>,
    mut holds: ResMut<DoorHolds>,
    mut peds: Query<(Entity, &mut Pedestrian, &mut Transform), Without<crate::driving::KnockedDown>>,
) {
    let dt = time.delta_secs();
    for (e, mut p, mut t) in &mut peds {
        if p.pending || p.witness.is_some() {
            continue;
        }
        if p.door_wait_s > 0.0 {
            p.door_wait_s -= dt;
            continue;
        }
        if p.next >= p.route.len() {
            // Ruta terminada: ninguna puerta queda sujeta (seguridad ante cortes de ruta).
            release_door(&mut p, &mut holds);
            if p.done {
                continue;
            }
            p.rest_s -= dt;
            if p.rest_s <= 0.0 && t.translation.x >= 256.0 && p.placed {
                // Plaza (MVP GTA): sin red peatonal de parcelas; los agentes
                // buscan en línea recta alrededor del centro y vuelven al
                // coche igual. El hilo de navegación solo conoce el distrito 0
                // y les daría rutas imposibles (o les haría desaparecer).
                let from = foot(&t);
                match p.task {
                    Task::Search { center, radius_m, .. } => {
                        let seed = p.next_seed();
                        let ang = (seed % 628) as f32 / 100.0;
                        let r = radius_m * 0.45 * ((seed >> 10) % 100) as f32 / 100.0;
                        let to = [center[0] + ang.cos() * r, center[1], center[2] + ang.sin() * r];
                        p.route = vec![from, to];
                        p.next = 1;
                        p.rest_s = 0.5;
                    }
                    Task::Return { to, .. } => {
                        if (Vec3::from_array(from) - Vec3::from_array(to)).with_y(0.0).length() < 1.2 {
                            p.done = true;
                        } else {
                            p.route = vec![from, to];
                            p.next = 1;
                            p.rest_s = 0.5;
                        }
                    }
                    Task::Leave { .. } => p.done = true,
                    Task::Wander => p.rest_s = 2.0,
                }
                continue;
            }
            if p.rest_s <= 0.0 {
                p.rest_s = 2.0 + (p.next_seed() % 4000) as f32 / 1000.0;
                let from = if p.placed { Some(foot(&t)) } else { None };
                match p.request(e, from) {
                    Some(req) => {
                        p.pending = true;
                        let _ = service.tx.send(req);
                    }
                    None => p.done = true,
                }
            }
            continue;
        }
        let mut budget = p.speed * dt;
        while budget > 0.0 && p.next < p.route.len() {
            // Inicio de un cruce de puerta: la abre (y espera si estaba cerrada).
            if p.holding.is_none() && p.next > 0 {
                let from = p.next - 1;
                if let Some(&(_, parcel, uid)) = p.doors.iter().find(|d| d.0 == from) {
                    // Parcela no cargada: no hay hoja ni colisionador que mover, y no se espera.
                    let was_open = loaded.as_ref().and_then(|l| l.0.get(&parcel)).is_none_or(|sim| door_open(sim, Some(&holds), uid));
                    holds.hold(parcel, uid);
                    p.holding = Some((parcel, uid, p.next));
                    if !was_open {
                        p.door_wait_s = DOOR_OPEN_WAIT_S;
                        break;
                    }
                }
            }
            let target = p.route[p.next];
            let goal = Vec3::new(target[0], target[1] + HALF_HEIGHT, target[2]);
            let d = goal - t.translation;
            let len = d.length();
            if len <= budget {
                t.translation = goal;
                budget -= len;
                // Al otro lado de la puerta: la suelta.
                if p.holding.is_some_and(|h| h.2 == p.next) {
                    release_door(&mut p, &mut holds);
                }
                p.next += 1;
            } else {
                t.translation += d / len * budget;
                let flat = Vec3::new(d.x, 0.0, d.z);
                if flat.length_squared() > 1e-6 {
                    // Giro suavizado: sin corte seco al cambiar de tramo.
                    let target = Quat::from_rotation_arc(Vec3::NEG_Z, flat.normalize());
                    t.rotation = t.rotation.slerp(target, (dt * 8.0).min(1.0));
                }
                budget = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cruce de puerta: el peatón la abre sin tocar el estado guardado, espera mientras se abre,
    /// la cruza y la suelta al llegar al otro lado.
    #[test]
    fn pedestrian_opens_holds_and_releases_door() {
        use bevy::time::TimeUpdateStrategy;
        let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        let pilot = crate::parcel::load_parcel_sim(&root, "d0_0_m01_01").unwrap();
        let pid = pilot.id;
        assert_eq!(pilot.doors.get(&1), Some(&false), "puerta cerrada al empezar");
        let (tx, _rx_req) = channel();
        let (_tx_rep, rx) = channel();
        let (_tx_sight, sight_rx) = channel();
        let (_tx_seen, seen_rx) = channel();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)))
            .insert_resource(NavService { tx, rx: Mutex::new(rx), sight_rx: Mutex::new(sight_rx), seen_rx: Mutex::new(seen_rx) })
            .init_resource::<DoorHolds>()
            .init_resource::<LoadedParcels>()
            .add_systems(Update, walk);
        app.world_mut().resource_mut::<LoadedParcels>().0.insert(pid, pilot);
        // Ruta recta de 3 m; el tramo 1 → 2 cruza el portal 1.
        let route = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]];
        let ped = Pedestrian { route, doors: vec![(1, pid, 1)], next: 1, pending: false, placed: true, rest_s: 10.0, ..Pedestrian::new(1, Task::Wander, WALK_SPEED) };
        let e = app.world_mut().spawn((ped, Transform::from_xyz(0.0, HALF_HEIGHT, 0.0))).id();
        let x = |app: &App| app.world().get::<Transform>(e).unwrap().translation.x;
        let held = |app: &App| app.world().resource::<DoorHolds>().held(pid, 1);
        app.update(); // primer fotograma: dt = 0
        // 1 m a 1,3 m/s: llega a la puerta en < 1 s.
        for _ in 0..8 {
            app.update();
        }
        assert!(held(&app), "abre la puerta al llegar");
        let at_door = x(&app);
        assert!((at_door - 1.0).abs() < 1e-4, "espera ante la puerta: x = {at_door}");
        app.update();
        assert!((x(&app) - 1.0).abs() < 1e-4, "sigue esperando mientras se abre");
        {
            let loaded = app.world().resource::<LoadedParcels>();
            let sim = &loaded.0[&pid];
            assert_eq!(sim.doors.get(&1), Some(&false), "estado guardado sin cambios");
            assert!(door_open(sim, Some(app.world().resource::<DoorHolds>()), 1), "abierta mientras la cruza");
        }
        // Resto de la espera (≤ 0,5 s) y 1 m más a 1,3 m/s: < 1,4 s.
        for _ in 0..20 {
            app.update();
        }
        assert!(x(&app) > 2.0, "ha cruzado: x = {}", x(&app));
        assert!(!held(&app), "la suelta al otro lado");
        assert!(app.world().get::<Pedestrian>(e).unwrap().holding.is_none());
    }

    /// El hilo de navegación responde a `Wander` con rutas válidas del distrito.
    #[test]
    fn worker_answers_wander_requests() {
        let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        let catalog = crate::parcel::build_catalog(&root);
        let sources = nav_sources(&root, &catalog);
        assert_eq!(sources.len(), 48);
        let (req_tx, req_rx) = channel();
        let (rep_tx, rep_rx) = channel();
        let (sight_tx, _sight_rx) = channel();
        let (seen_tx, _seen_rx) = channel();
        std::thread::spawn(move || run_worker(sources, DistrictCoord::new(0, 0), req_rx, rep_tx, sight_tx, seen_tx));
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
