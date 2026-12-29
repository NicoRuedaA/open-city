//! Peatones (Fase 3, documento 03 §7): agentes que recorren rutas de la red peatonal del distrito
//! (aceras, portales, escaleras). Las rutas se calculan en un hilo propio, que posee la
//! [`DistrictNav`] y genera las NavMesh sin bloquear el fotograma (docs/PRUEBA_NAVMESH.md, obs. 6).
//!
//! Puertas: al llegar a un portal, el peatón lo abre, espera [`DOOR_OPEN_WAIT_S`] si estaba
//! cerrado, lo cruza y lo suelta al llegar al otro lado ([`DoorHolds`]). Estas aperturas no se
//! registran en el `ChunkDeltaLog`.
//!
//! **Reacciones (MVP GTA punto 4).** Ante disparos, explosiones, atropellos y
//! choques cercanos ([`Crime`]/[`Explosion`] existentes) y ante un sospechoso
//! buscado con 3+ estrellas a la vista, los civiles se agachan si están muy
//! cerca y huyen alejándose de la amenaza: en el distrito por rutas de la red
//! peatonal ([`NavRequest::Flee`], sin atravesar paredes) y la multitud de la
//! plaza con su desplazamiento `flee`. Al cabo de unos segundos sin peligro
//! se calman y vuelven a pasear. La policía no entra en pánico (tarea
//! distinta de `Wander`; la pareja ambiental de la plaza se reconoce por el
//! nombre). Al caminar, todo agente evita las cápsulas de los vehículos
//! conocidos (tráfico, patrullas y coches conducibles/aparcados): nadie
//! cruza por dentro de un coche.
//!
//! Limitaciones de esta versión: los peatones no tienen colisión física; no hay evasión entre
//! peatones. Agacharse es un aplastado vertical del avatar (no hay clip de
//! agachado en Rocketbox).

use crate::driving::KnockedDown;
use crate::player::Driving;
use crate::rocketbox::RocketboxPed;
use crate::traffic::AiCar;
use crate::wanted::{Crime, CrimeKind};
use crate::weapon::Explosion;
use crate::witness::Alert;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use avian3d::prelude::{Collider, ShapeCastConfig};
use city_physics::vehicle::Vehicle;
use city_sim::nav::{NavAgent, RecastPolyanya};
use city_sim::pednav::{DistrictNav, DistrictRoute, NavLink, NavPiece, ParcelNav};
use city_sim::traffic::{VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};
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
/// Velocidad de huida de un civil en pánico (m/s). Provisional.
pub const PANIC_RUN_SPEED: f32 = 3.6;
/// Radios de reacción (m) y agachado inicial (s). Provisionales: un disparo
/// se oye y asusta a media manzana; una explosión, más lejos.
const SHOT_PANIC_RADIUS_M: f32 = 45.0;
const EXPLOSION_PANIC_RADIUS_M: f32 = 70.0;
const RUNOVER_PANIC_RADIUS_M: f32 = 28.0;
const CROUCH_S: f32 = 1.4;
/// Alto que queda agachado, frente a de pie: es lo que se puede tocar o acertar.
const CROUCH_HEIGHT: f32 = 0.6;
/// Tiempo en pánico tras la última amenaza (s); luego se calma.
const PANIC_S: f32 = 12.0;
/// Lo más lejos de su recorrido que huye la multitud, y a qué distancia del
/// peligro se para (m).
const CROWD_FLEE_M: f32 = 60.0;
const SAFE_M: f32 = 50.0;
/// Margen lateral al rodear un vehículo (m) sobre su semiancho.
pub const VEHICLE_CLEARANCE_M: f32 = 0.35;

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
    /// Ruta a `to` o, si no es alcanzable (calzada, interior sin acceso), al
    /// punto navegable más cercano; nunca `None` (quedarse donde está antes
    /// que desaparecer). Policía rodeando al sospechoso (`crate::police`).
    ToNearest { ped: Entity, from: [f32; 3], to: [f32; 3] },
    /// Huida civil: ruta por la red peatonal a un punto claramente más lejos
    /// de `threat` que `from` (acera o salida de edificio), sin atravesar
    /// paredes. Nunca `None`.
    Flee { ped: Entity, from: [f32; 3], threat: [f32; 3], seed: u64 },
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

/// Servicio de navegación de mentira para tests: devuelve también el
/// receptor para comprobar las peticiones enviadas.
#[cfg(test)]
pub(crate) fn test_nav_service() -> (NavService, Receiver<NavRequest>) {
    let (tx, req_rx) = channel();
    let (_tx_rep, rx) = channel();
    let (_tx_sight, sight_rx) = channel();
    let (_tx_seen, seen_rx) = channel();
    (NavService { tx, rx: Mutex::new(rx), sight_rx: Mutex::new(sight_rx), seen_rx: Mutex::new(seen_rx) }, req_rx)
}

/// Fuente de navegación de una parcela: colocación, piezas y enlaces (para rehacerla).
pub type NavSource = (ParcelPlacement, Vec<NavPiece>, Vec<NavLink>);

/// Lee la geometría de navegación de todas las parcelas del catálogo.
pub fn nav_sources(city_root: &std::path::Path, catalog: &city_stream::ParcelCatalog) -> BTreeMap<ParcelId, NavSource> {
    let mut out = BTreeMap::new();
    for (id, e) in &catalog.0 {
        let dir = city_root.join(&e.asset_dir);
        let manifest_path = city_root.join("parcels").join(&e.folder).join("manifest.toml");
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
                for _ in 0..if ids.is_empty() { 0 } else { 6 } {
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
            NavRequest::ToNearest { ped, from, to } => {
                let ok = |r: &DistrictRoute| r.points.len() > 1;
                let route = nav
                    .route(from, to)
                    .filter(ok)
                    .or_else(|| {
                        city_sim::pednav::nearest_walkway(district, to, AGENT.radius + 0.2)
                            .and_then(|w| nav.route(from, w))
                            .filter(ok)
                    })
                    .or_else(|| nav.locate(to).and_then(|id| nav.street_point(id)).and_then(|s| nav.route(from, s)).filter(ok))
                    // Sin ruta: quedarse (una ruta vacía haría desaparecer al agente).
                    .or_else(|| Some(DistrictRoute { points: vec![from, from], length: 0.0, parcels: Vec::new(), links: Vec::new(), doors: Vec::new() }));
                if tx.send(NavReply { ped, route }).is_err() {
                    return;
                }
            }
            NavRequest::Flee { ped, from, threat, seed } => {
                let flat = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
                let d0 = flat(from, threat);
                // Candidatos: aceras de todas las parcelas. Se prefiere lejos
                // de la amenaza sin correr media ciudad; el jitter por
                // semilla evita que toda la multitud elija el mismo punto.
                let mut cands: Vec<(f32, [f32; 3])> = ids
                    .iter()
                    .enumerate()
                    .filter_map(|(i, id)| nav.street_point(*id).map(|p| (i, p)))
                    .map(|(i, p)| {
                        let jitter = ((seed ^ (i as u64).wrapping_mul(0x9E37_79B9)) % 100) as f32 / 50.0;
                        (flat(p, threat).min(55.0) - 0.35 * flat(p, from) + jitter, p)
                    })
                    .collect();
                cands.sort_by(|a, b| b.0.total_cmp(&a.0));
                let mut route = None;
                for (_, to) in cands.into_iter().take(10) {
                    // Debe alejarse de verdad, salvo que ya esté lejos.
                    if flat(to, threat) < d0 + 6.0 && flat(to, threat) < 32.0 {
                        continue;
                    }
                    if let Some(r) = nav.route(from, to).filter(|r| r.points.len() > 1 && r.length < 90.0) {
                        route = Some(r);
                        break;
                    }
                }
                let route = route.or_else(|| Some(DistrictRoute { points: vec![from, from], length: 0.0, parcels: Vec::new(), links: Vec::new(), doors: Vec::new() }));
                if tx.send(NavReply { ped, route }).is_err() {
                    return;
                }
            }
            NavRequest::ToStreet { ped, from, seed } => {
                let mut rng = ChaCha8Rng::seed_from_u64(seed);
                let mut route = None;
                for _ in 0..if ids.is_empty() { 0 } else { 6 } {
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
    /// Tiene camino por delante.
    pub fn moving(&self) -> bool {
        !self.pending && self.next < self.route.len()
    }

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

/// Civil en pánico: se agacha si la amenaza está muy cerca y huye
/// alejándose de ella; al agotarse `t` sin nuevas amenazas se calma.
/// Vale para peatones del distrito ([`Pedestrian`] `Wander`) y para la
/// multitud de la plaza ([`RocketboxPed`]).
#[derive(Component, Debug)]
pub struct Panic {
    /// Posición de la amenaza de la que huye.
    pub threat: Vec3,
    /// Tiempo que queda en pánico (s).
    pub t: f32,
    /// Tiempo que queda agachado (s).
    pub crouch_s: f32,
    /// Velocidad a restaurar al calmarse (distrito).
    orig_speed: f32,
    /// Aplastado vertical actual (1 = de pie).
    squash: f32,
    /// Amenaza para la que ya se pidió ruta de huida (distrito).
    flee_sent_for: Option<Vec3>,
    repath_in: f32,
    /// Rumbo para rodear un muro (multitud de la plaza).
    steer: Option<Vec3>,
    steer_in: f32,
    /// No tiene por dónde huir (multitud de la plaza).
    cornered: bool,
}

impl Panic {
    /// Encogido en el sitio: con el primer susto o acorralado.
    pub fn crouching(&self) -> bool {
        self.t > 0.0 && (self.crouch_s > 0.0 || self.cornered)
    }

    /// Lo vuelve a poner de pie, por si estaba encogido.
    pub fn stand(&self, t: &mut Transform, feet_origin: bool) {
        t.scale.y = 1.0;
        if !feet_origin {
            t.translation.y += HALF_HEIGHT * (1.0 - self.squash);
        }
    }

    pub(crate) fn new(threat: Vec3, crouch: bool, orig_speed: f32) -> Self {
        Self {
            threat,
            t: PANIC_S,
            crouch_s: if crouch { CROUCH_S } else { 0.0 },
            orig_speed: if orig_speed > 2.0 { WALK_SPEED } else { orig_speed },
            squash: 1.0,
            flee_sent_for: None,
            repath_in: 0.0,
            steer: None,
            steer_in: 0.0,
            cornered: false,
        }
    }
}

/// Dirección horizontal de huida: de la amenaza hacia `from`, con una
/// desviación lateral por semilla para que la multitud no huya en fila.
pub fn away_dir(from: Vec3, threat: Vec3, seed: u64) -> Vec3 {
    let away = (from - threat).with_y(0.0);
    let away = if away.length_squared() < 0.01 {
        let ang = (seed % 628) as f32 / 100.0;
        Vec3::new(ang.cos(), 0.0, ang.sin())
    } else {
        away.normalize()
    };
    let spread = ((seed % 7) as f32 - 3.0) * 0.11;
    Quat::from_rotation_y(spread) * away
}

/// Cápsula en planta de un vehículo (eje `a`–`b`, radio = semiancho +
/// margen), para que nadie lo atraviese caminando.
#[derive(Debug, Clone, Copy)]
pub struct VehicleCapsule {
    a: Vec2,
    b: Vec2,
    radius: f32,
    y: f32,
}

pub fn vehicle_capsule(t: &Transform, length: f32, width: f32) -> VehicleCapsule {
    let f = t.rotation * Vec3::NEG_Z;
    let f = Vec2::new(f.x, f.z).normalize_or_zero() * ((length - width) / 2.0).max(0.0);
    let c = Vec2::new(t.translation.x, t.translation.z);
    VehicleCapsule { a: c - f, b: c + f, radius: width / 2.0 + VEHICLE_CLEARANCE_M, y: t.translation.y }
}

/// Saca `pos` de dentro de cualquier cápsula de vehículo (solo en planta;
/// otro piso no cuenta). Deslizarse alrededor sale de combinar esto con la
/// ruta, que sigue tirando hacia el destino.
pub fn capsule_push(pos: Vec3, capsules: &[VehicleCapsule]) -> Vec3 {
    let mut p = Vec2::new(pos.x, pos.z);
    for cap in capsules {
        if (pos.y - cap.y).abs() > 1.8 {
            continue;
        }
        let ab = cap.b - cap.a;
        let t = if ab.length_squared() > 0.0 { ((p - cap.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
        let closest = cap.a + ab * t;
        let d = p - closest;
        let len = d.length();
        if len < cap.radius {
            let dir = if len > 1e-4 { d / len } else { Vec2::new(-ab.y, ab.x).normalize_or_zero() };
            // Empuje fuera más un deslizamiento lateral: de frente al morro,
            // sin tangente se quedaría clavado contra el coche.
            let side = if ab.perp_dot(d) >= 0.0 { 1.0 } else { -1.0 };
            let tangent = Vec2::new(-dir.y, dir.x) * side;
            p = closest + dir * cap.radius + tangent * (cap.radius - len) * 0.7;
        }
    }
    Vec3::new(p.x, pos.y, p.y)
}

/// Cápsulas de todos los vehículos conocidos: tráfico y patrullas
/// (`AiCar`) y coches conducibles/aparcados (`Vehicle`).
fn collect_capsules(
    ai_cars: &Query<(&Transform, Option<&Collider>), (With<AiCar>, Without<Pedestrian>, Without<RocketboxPed>, Without<Panic>)>,
    vehicles: &Query<(&Transform, Option<&Collider>), (With<Vehicle>, Without<Pedestrian>, Without<RocketboxPed>, Without<Panic>)>,
) -> Vec<VehicleCapsule> {
    // Con su tamaño real: el autobús mide 12 m.
    ai_cars
        .iter()
        .chain(vehicles)
        .map(|(t, col)| {
            let half = col.and_then(|c| c.shape_scaled().as_cuboid().map(|c| c.half_extents));
            let (l, w) = half.map_or((VEHICLE_LENGTH_M, VEHICLE_WIDTH_M), |h| (h.z * 2.0, h.x * 2.0));
            vehicle_capsule(t, l, w)
        })
        .collect()
}

pub struct PedestrianPlugin;

impl Plugin for PedestrianPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PedestrianConfig>()
            .init_resource::<DoorHolds>()
            // Delitos y explosiones ya existentes (los registra también
            // quien los emite; `add_message` es idempotente).
            .add_message::<Crime>()
            .add_message::<Explosion>()
            .add_message::<crate::weapon::ShotFired>()
            .add_systems(Startup, start_service)
            .add_systems(PostStartup, spawn_pedestrians)
            // La animación la pone rocketbox::drive_animation según la velocidad real.
            .add_systems(Update, (sync_world_state, receive_routes, react_to_threats.after(crate::weapon::ExplosionSet), panic_tick, walk).chain().run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida));
    }
}

fn start_service(mut commands: Commands, root: Res<crate::parcel::CityRoot>, catalog: Res<city_stream::ParcelCatalog>) {
    let sources = nav_sources(&root.0, &catalog);
    let (req_tx, req_rx) = channel();
    let (rep_tx, rep_rx) = channel();
    let (sight_tx, sight_rx) = channel();
    let (seen_tx, seen_rx) = channel();
    std::thread::Builder::new()
        .name("pednav".into())
        .spawn(move || run_worker(sources, crate::city::walk_district(), req_rx, rep_tx, sight_tx, seen_tx))
        .expect("hilo de navegación");
    commands.insert_resource(NavService { tx: req_tx, rx: Mutex::new(rep_rx), sight_rx: Mutex::new(sight_rx), seen_rx: Mutex::new(seen_rx) });
}

fn spawn_pedestrians(
    mut commands: Commands,
    cfg: Res<PedestrianConfig>,
    service: Res<NavService>,
) {
    // Entran y salen de las casas de la cuadrícula: sin ella no hay por dónde.
    let count = if crate::city::current().grid().is_some() { cfg.count } else { 0 };
    for i in 0..count {
        let seed = cfg.seed ^ (i as u64) << 20;
        let mut ped = Pedestrian::new(seed, Task::Wander, WALK_SPEED);
        let mut e = commands.spawn((Name::new(format!("peatón {i}")), Transform::default(), Visibility::Hidden));
        if cfg.visual {
            // Uno de los vecinos de `assets/npcs`, por paso coprimo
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
            // En un distrito libre no hay red de rutas: sigue donde está, a la vista.
            None if p.placed && crate::city::is_free(t.translation) => {
                p.next = p.route.len();
                p.rest_s = 0.5;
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

/// Amenaza que asusta a los civiles: posición, radio de reacción, radio de
/// agachado y cuánto refresca el pánico.
struct Threat {
    pos: Vec3,
    radius_m: f32,
    crouch_m: f32,
    refresh_s: f32,
}

/// Disparos, explosiones, atropellos y choques cercanos ponen en pánico a
/// los civiles; también un sospechoso con 3+ estrellas cerca (con 5
/// estrellas nadie pasea tranquilo junto a él aunque no haya disparado
/// ahora). La policía no entra en pánico.
#[allow(clippy::too_many_arguments)]
fn react_to_threats(
    mut commands: Commands,
    time: Res<Time>,
    mut crimes: MessageReader<Crime>,
    mut explosions: MessageReader<Explosion>,
    mut shots: MessageReader<crate::weapon::ShotFired>,
    alert: Option<Res<Alert>>,
    driving: Option<Res<Driving>>,
    mut alert_throttle: Local<f32>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Pedestrian>, Without<RocketboxPed>)>,
    vehicles: Query<&Transform, (With<Vehicle>, Without<Pedestrian>, Without<RocketboxPed>)>,
    mut peds: Query<(Entity, &Pedestrian, &Transform, Option<&mut Panic>), (Without<RocketboxPed>, Without<Busy>)>,
    mut crowd: Query<(Entity, &Transform, Option<&Name>, Option<&mut Panic>), (With<RocketboxPed>, Without<Pedestrian>, Without<Fearless>, Without<Busy>)>,
) {
    let mut threats: Vec<Threat> = Vec::new();
    for crime in crimes.read() {
        let (radius_m, crouch_m) = match crime.kind {
            CrimeKind::Shot => (SHOT_PANIC_RADIUS_M, 14.0),
            CrimeKind::Destruction => (EXPLOSION_PANIC_RADIUS_M, 22.0),
            CrimeKind::RunOver | CrimeKind::RunOverPolice | CrimeKind::Assault | CrimeKind::AssaultPolice => (RUNOVER_PANIC_RADIUS_M, 10.0),
            CrimeKind::Mugging | CrimeKind::Robbery => (22.0, 0.0),
            CrimeKind::Collision | CrimeKind::Theft => (18.0, 0.0),
            CrimeKind::Brawl => (9.0, 0.0),
        };
        threats.push(Threat { pos: crime.pos, radius_m, crouch_m, refresh_s: PANIC_S });
    }
    for ex in explosions.read() {
        threats.push(Threat {
            pos: ex.pos,
            radius_m: (ex.radius_m * 10.0).clamp(40.0, EXPLOSION_PANIC_RADIUS_M),
            crouch_m: (ex.radius_m * 3.0).clamp(14.0, 26.0),
            refresh_s: PANIC_S,
        });
    }
    // Los tiros de la policía asustan igual que los del jugador.
    for pos in shots.read().filter_map(|s| s.from) {
        threats.push(Threat { pos, radius_m: SHOT_PANIC_RADIUS_M, crouch_m: 14.0, refresh_s: PANIC_S });
    }
    // Sospechoso buscado cerca: refresco periódico, sin agachado.
    *alert_throttle -= time.delta_secs();
    if *alert_throttle <= 0.0 {
        *alert_throttle = 1.0;
        if alert.is_some_and(|a| a.0.level >= 3) {
            let suspect = driving
                .as_ref()
                .and_then(|d| d.0)
                .and_then(|v| vehicles.get(v).ok())
                .map(|t| t.translation)
                .or_else(|| player.single().ok().map(|t| t.translation));
            if let Some(pos) = suspect {
                threats.push(Threat { pos, radius_m: 32.0, crouch_m: 0.0, refresh_s: 3.0 });
            }
        }
    }
    if threats.is_empty() {
        return;
    }
    let nearest = |pos: Vec3| {
        threats
            .iter()
            .filter(|th| pos.with_y(0.0).distance(th.pos.with_y(0.0)) <= th.radius_m)
            .min_by(|a, b| pos.distance_squared(a.pos).total_cmp(&pos.distance_squared(b.pos)))
    };
    for (e, p, t, panic) in &mut peds {
        // Solo civiles paseando: la policía (Search/Return/Leave) actúa.
        if !p.placed || !matches!(p.task, Task::Wander) {
            continue;
        }
        let Some(th) = nearest(t.translation) else { continue };
        let crouch = t.translation.with_y(0.0).distance(th.pos.with_y(0.0)) <= th.crouch_m;
        match panic {
            Some(mut panic) => {
                panic.threat = th.pos;
                // Solo se agacha con el primer susto: con cada tiro seguido no
                // llegaría a correr.
                panic.t = panic.t.max(th.refresh_s);
            }
            None => {
                commands.entity(e).insert(Panic::new(th.pos, crouch, p.speed));
            }
        }
    }
    for (e, t, name, panic) in &mut crowd {
        // Pareja ambiental de policía de la plaza: no huye (sin marcador
        // propio en rocketbox; se reconoce por el nombre de la identidad).
        if name.is_some_and(|n| crate::rocketbox::is_police(n)) {
            continue;
        }
        let Some(th) = nearest(t.translation) else { continue };
        let crouch = t.translation.with_y(0.0).distance(th.pos.with_y(0.0)) <= th.crouch_m;
        match panic {
            Some(mut panic) => {
                panic.threat = th.pos;
                panic.t = panic.t.max(th.refresh_s);
            }
            None => {
                commands.entity(e).insert(Panic::new(th.pos, crouch, WALK_SPEED));
            }
        }
    }
}

/// Otro sistema lleva a esta persona (`crate::grudge`, `crate::stickup`): ni pasea ni huye por su cuenta.
#[derive(Component, Debug)]
pub struct Busy;

/// No se asusta de nada. Solo al rodar (`OC_AURA=impasible`): los del combate de aura.
#[derive(Component, Debug)]
pub struct Fearless;

/// Al primer estallido sale volando a esta velocidad (m/s) y dando vueltas, le llegue como le llegue la onda. Solo al
/// rodar (`OC_AURA=voladores`).
#[derive(Component, Debug)]
pub struct Launched {
    pub vel: Vec3,
    /// Volteretas (rad/s).
    pub spin: Vec3,
}

/// No le pasa nada. Solo al rodar (`OC_AURA=impasible`): los del combate de aura y su corro.
#[derive(Component, Debug)]
pub struct Stunt;

/// Paso de huida de la multitud de la plaza sobre su desplazamiento
/// `flee`: agachado no se mueve; corriendo, compensa el decaimiento
/// que `walk_crowd` aplica para volver a la ruta (exp(-0,55·dt)), con tope
/// para no salir de la plaza. Al calmarse, ese decaimiento lo devuelve.
fn crowd_flee_step(flee: Vec3, away: Vec3, dt: f32, crouching: bool) -> Vec3 {
    if crouching {
        return flee;
    }
    (flee + away * PANIC_RUN_SPEED * dt).clamp_length_max(CROWD_FLEE_M)
}

/// Pánico en curso: agachado inicial, huida alejándose de la amenaza y
/// calma al agotarse el tiempo. Distrito: ruta de huida por la red peatonal
/// a la carrera. Plaza: desplazamiento `flee` de la multitud (decae solo
/// al calmarse y vuelve a su ruta), esquivando vehículos.
#[allow(clippy::too_many_arguments)]
fn panic_tick(
    mut commands: Commands,
    time: Res<Time>,
    service: Option<Res<NavService>>,
    mut peds: Query<
        (Entity, &mut Pedestrian, &mut Transform, &mut Panic),
        (Without<RocketboxPed>, Without<Vehicle>, Without<AiCar>, Without<KnockedDown>, Without<Busy>),
    >,
    mut crowd: Query<
        (Entity, &mut RocketboxPed, &mut Transform, &mut Panic),
        (Without<Pedestrian>, Without<Vehicle>, Without<AiCar>, Without<KnockedDown>, Without<Busy>),
    >,
    ai_cars: Query<(&Transform, Option<&Collider>), (With<AiCar>, Without<Pedestrian>, Without<RocketboxPed>, Without<Panic>)>,
    vehicles: Query<(&Transform, Option<&Collider>), (With<Vehicle>, Without<Pedestrian>, Without<RocketboxPed>, Without<Panic>)>,
) {
    let dt = time.delta_secs().min(0.05);
    let capsules = collect_capsules(&ai_cars, &vehicles);
    for (e, mut p, mut t, mut panic) in &mut peds {
        panic.t -= dt;
        panic.crouch_s = (panic.crouch_s - dt).max(0.0);
        panic.repath_in -= dt;
        // Agachado: más bajo, con los pies en el suelo (`rocketbox` pone la
        // postura).
        let target_squash = if panic.crouching() { CROUCH_HEIGHT } else { 1.0 };
        let prev = panic.squash;
        panic.squash += (target_squash - panic.squash) * (dt * 7.0).min(1.0);
        t.scale.y = panic.squash;
        t.translation.y += HALF_HEIGHT * (panic.squash - prev);
        if panic.t <= 0.0 && panic.squash > 0.98 {
            // Calmado: velocidad normal y a pasear (la ruta de huida se
            // termina andando y `walk` pedirá un destino nuevo).
            p.speed = panic.orig_speed;
            t.scale.y = 1.0;
            commands.entity(e).remove::<Panic>();
            continue;
        }
        let away = away_dir(t.translation, panic.threat, e.to_bits());
        if panic.crouch_s > 0.0 {
            // Agachado mirando hacia donde va a huir.
            t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, away);
            continue;
        }
        let dist_threat = t.translation.with_y(0.0).distance(panic.threat.with_y(0.0));
        p.speed = if dist_threat > 38.0 { panic.orig_speed } else { PANIC_RUN_SPEED };
        let route_done = p.next >= p.route.len();
        let threat_moved = panic.flee_sent_for.is_none_or(|sent| sent.with_y(0.0).distance(panic.threat.with_y(0.0)) > 8.0);
        if dist_threat < 34.0 && (threat_moved || (route_done && panic.repath_in <= 0.0)) && !p.pending {
            panic.flee_sent_for = Some(panic.threat);
            panic.repath_in = 2.5;
            p.rest_s = 0.0;
            if crate::city::is_free(t.translation) {
                // Distrito libre (sin red de aceras): recta alejándose.
                let from = foot(&t);
                let to = t.translation + away * 20.0;
                p.route = vec![from, [to.x, from[1], to.z]];
                p.doors.clear();
                p.parcels.clear();
                p.next = 1;
            } else if let Some(service) = &service {
                p.pending = true;
                let _ = service.tx.send(NavRequest::Flee {
                    ped: e,
                    from: foot(&t),
                    threat: panic.threat.to_array(),
                    seed: p.next_seed(),
                });
            }
        }
    }
    for (e, mut ped, mut t, mut panic) in &mut crowd {
        panic.t -= dt;
        panic.crouch_s = (panic.crouch_s - dt).max(0.0);
        let target_squash = if panic.crouching() { CROUCH_HEIGHT } else { 1.0 };
        panic.squash += (target_squash - panic.squash) * (dt * 7.0).min(1.0);
        // La multitud lleva el origen en los pies: aplastar no la hunde.
        t.scale.y = panic.squash;
        if panic.t <= 0.0 && panic.squash > 0.98 {
            t.scale.y = 1.0;
            commands.entity(e).remove::<Panic>();
            continue;
        }
        if panic.crouch_s <= 0.0 && t.translation.with_y(0.0).distance(panic.threat.with_y(0.0)) > SAFE_M {
            continue;
        }
        let away = panic.steer.unwrap_or_else(|| away_dir(t.translation, panic.threat, e.to_bits()));
        ped.leave_trail();
        // La multitud mira a +Z (yaw_offset 0 en rocketbox).
        if away != Vec3::ZERO {
            let target = Quat::from_rotation_y(away.x.atan2(away.z));
            t.rotation = t.rotation.slerp(target, (dt * 10.0).min(1.0));
        }
        let flee = crowd_flee_step(ped.flee, away, dt, panic.crouching());
        // Ni por encima de la barandilla de un puente.
        if crate::city::pushed(t.translation, t.translation + flee - ped.flee) != t.translation || flee == ped.flee {
            ped.flee = flee;
        }
        // No huir por dentro de un coche (tráfico, patrullas, aparcados).
        let corrected = capsule_push(t.translation, &capsules);
        ped.flee += (corrected - t.translation).with_y(0.0);
    }
}

/// La multitud de la plaza no tiene red de caminos: cada poco mira si tiene
/// delante algo fijo (muro, seto, jardinera, banco) y elige el rumbo libre más
/// parecido al de huida. Sin ninguno, se encoge donde está.
pub(crate) fn steer_crowd(
    time: Res<Time>,
    spatial: avian3d::prelude::SpatialQuery,
    bodies: Query<&avian3d::prelude::RigidBody>,
    mut crowd: Query<(Entity, &Transform, &mut Panic), With<RocketboxPed>>,
) {
    let wall = |e: Entity| bodies.get(e).is_ok_and(|b| b.is_static());
    // A la altura de las piernas, que es lo que levanta un parterre.
    let legs = Collider::sphere(0.25);
    for (e, t, mut panic) in &mut crowd {
        panic.steer_in -= time.delta_secs();
        if panic.steer_in > 0.0 {
            continue;
        }
        panic.steer_in = 0.25;
        let away = away_dir(t.translation, panic.threat, e.to_bits());
        let free = |deg: f32, reach: f32| {
            let dir = Quat::from_rotation_y(deg.to_radians()) * away;
            let way = Dir3::new(dir).ok()?;
            // Si ya está tocando algo, que pueda salir.
            let config = ShapeCastConfig { ignore_origin_penetration: true, ..ShapeCastConfig::from_max_distance(reach) };
            let low = spatial.cast_shape_predicate(&legs, t.translation + Vec3::Y * 0.42, Quat::IDENTITY, way, &config, &default(), &wall);
            let high = spatial.cast_ray_predicate(t.translation + Vec3::Y, way, reach, true, &default(), &wall);
            (low.is_none() && high.is_none()).then_some(dir)
        };
        // Cada cual rodea por su lado.
        let side = if e.to_bits() % 2 == 0 { 1.0 } else { -1.0 };
        let way = [3.0, 1.2]
            .into_iter()
            .find_map(|reach| [0.0, 35.0, -35.0, 70.0, -70.0, 105.0, -105.0].into_iter().find_map(|d| free(d * side, reach)));
        panic.cornered = way.is_none();
        panic.steer = Some(way.unwrap_or(Vec3::ZERO));
    }
}

fn walk(
    time: Res<Time>,
    service: Res<NavService>,
    loaded: Option<Res<LoadedParcels>>,
    mut holds: ResMut<DoorHolds>,
    mut peds: Query<
        (Entity, &mut Pedestrian, &mut Transform, Option<&Panic>),
        (Without<KnockedDown>, Without<Vehicle>, Without<AiCar>, Without<RocketboxPed>, Without<Busy>),
    >,
    ai_cars: Query<(&Transform, Option<&Collider>), (With<AiCar>, Without<Pedestrian>, Without<RocketboxPed>, Without<Panic>)>,
    vehicles: Query<(&Transform, Option<&Collider>), (With<Vehicle>, Without<Pedestrian>, Without<RocketboxPed>, Without<Panic>)>,
) {
    let dt = time.delta_secs();
    let hilly = crate::city::current().relief.is_some();
    let capsules = collect_capsules(&ai_cars, &vehicles);
    for (e, mut p, mut t, panic) in &mut peds {
        // Nadie dentro de un coche, ni parado ni esperando ruta.
        if p.placed {
            t.translation = crate::city::pushed(t.translation, capsule_push(t.translation, &capsules));
        }
        // Testigo parado mirando, salvo en pánico: huye mientras avisa.
        // Agachado en pánico: no se mueve hasta levantarse.
        if p.pending || (p.witness.is_some() && panic.is_none()) || panic.is_some_and(|panic| panic.crouch_s > 0.0) {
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
            if p.rest_s <= 0.0 && p.placed && crate::city::is_free(t.translation) {
                // Distrito libre: sin red peatonal de parcelas; los agentes
                // buscan en línea recta alrededor del centro y vuelven al
                // coche igual. El hilo de navegación solo conoce la cuadrícula
                // y les daría rutas imposibles (o les haría desaparecer).
                let from = foot(&t);
                match p.task {
                    Task::Search { center, radius_m, .. } => {
                        let seed = p.next_seed();
                        let ang = (seed % 628) as f32 / 100.0;
                        let r = radius_m * 0.45 * ((seed >> 10) % 100) as f32 / 100.0;
                        // Si se le vio por última vez dentro de una casa, casi todos entran a mirar.
                        let to = match crate::city::current().room_at(center[0], center[2]) {
                            Some(room) if seed % 3 != 0 => room.spot(((seed >> 4) % 100) as f32 / 100.0, ((seed >> 12) % 100) as f32 / 100.0, center[1]),
                            _ => crate::city::current().open_spot([center[0] + ang.cos() * r, center[1], center[2] + ang.sin() * r]),
                        };
                        p.route = crate::city::way(from, to);
                        p.next = 1;
                        p.rest_s = 0.5;
                    }
                    Task::Return { to, .. } => {
                        if (Vec3::from_array(from) - Vec3::from_array(to)).with_y(0.0).length() < 1.2 {
                            p.done = true;
                        } else {
                            p.route = crate::city::way(from, to);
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
                // Buscando (policía): pausa breve y a seguir, no quedarse
                // parado segundos mientras el sospechoso se aleja.
                p.rest_s = if matches!(p.task, Task::Search { .. }) {
                    0.4 + (p.next_seed() % 600) as f32 / 1000.0
                } else {
                    2.0 + (p.next_seed() % 4000) as f32 / 1000.0
                };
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
        let street = p.placed && hilly && crate::city::is_free(t.translation);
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
            // Con el aplastado de agachado, el centro baja lo mismo.
            let goal = Vec3::new(target[0], target[1] + HALF_HEIGHT * t.scale.y, target[2]);
            // Por la calle, el camino recto no sabe de cuestas: se anda sobre el suelo.
            let goal = if street { crate::city::on_ground(goal, HALF_HEIGHT * t.scale.y) } else { goal };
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
        // La ruta puede cruzar donde hay un coche aparcado o una patrulla:
        // se rodea deslizándose por su cápsula, no se atraviesa.
        if p.placed {
            t.translation = crate::city::pushed(t.translation, capsule_push(t.translation, &capsules));
        }
        if street {
            t.translation = crate::city::on_ground(t.translation, HALF_HEIGHT * t.scale.y);
        }
    }
}

/// Los sistemas de miedo, para probar otros módulos.
#[cfg(test)]
pub(crate) fn panic_for_tests(app: &mut App) {
    app.add_systems(Update, (react_to_threats, panic_tick).chain());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cruce de puerta: el peatón la abre sin tocar el estado guardado, espera mientras se abre,
    /// la cruza y la suelta al llegar al otro lado.
    #[test]
    fn pedestrian_opens_holds_and_releases_door() {
        use bevy::time::TimeUpdateStrategy;
        let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo"));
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
        let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo"));
        let catalog = crate::parcel::build_catalog(&root);
        let sources = nav_sources(&root, &catalog);
        assert!(sources.len() >= 51 && sources.len() == catalog.0.len(), "parcelas con navegación: {}", sources.len());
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

    #[test]
    fn away_dir_and_capsule_push() {
        // Huida alejándose de la amenaza, con desviación lateral acotada.
        let away = away_dir(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, 3);
        assert!(away.x > 0.9 && away.y == 0.0, "away = {away}");
        // Dentro de un coche: sale fuera de su cápsula; en otro piso, no.
        let car = vehicle_capsule(&Transform::from_xyz(0.0, 0.75, 0.0), VEHICLE_LENGTH_M, VEHICLE_WIDTH_M);
        let out = capsule_push(Vec3::new(0.0, HALF_HEIGHT, 0.0), &[car]);
        assert!(out.x.abs() >= VEHICLE_WIDTH_M / 2.0 || out.z.abs() >= VEHICLE_LENGTH_M / 2.0, "out = {out}");
        let upstairs = capsule_push(Vec3::new(0.0, 4.0, 0.0), &[car]);
        assert_eq!(upstairs, Vec3::new(0.0, 4.0, 0.0));
        // Huida de la multitud: crece alejándose y tiene tope.
        let mut flee = Vec3::ZERO;
        for _ in 0..200 {
            flee = crowd_flee_step(flee, Vec3::X, 0.05, false);
        }
        assert!(flee.x > 15.0 && flee.length() <= CROWD_FLEE_M, "flee = {flee}");
        assert!(crowd_flee_step(Vec3::ZERO, Vec3::X, 0.05, true).length() < 0.1);
    }

    /// La multitud no se mete en un seto bajo: lo rodea. Entre setos por todos
    /// lados se encoge donde está.
    #[test]
    fn crowd_goes_around_low_hedges_and_cowers_when_boxed_in() {
        use avian3d::prelude::{PhysicsPlugins, RigidBody};
        let steer = |hedges: &[(Vec3, Vec3)]| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), PhysicsPlugins::default()))
                .init_asset::<Mesh>()
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(50)))
                .add_systems(Update, steer_crowd);
            for &(at, size) in hedges {
                app.world_mut().spawn((RigidBody::Static, Collider::cuboid(size.x, size.y, size.z), Transform::from_translation(at)));
            }
            let panic = Panic::new(Vec3::new(-10.0, 0.0, 0.0), false, WALK_SPEED);
            let e = app.world_mut().spawn((RocketboxPed::standing(), Transform::default(), panic)).id();
            app.finish();
            app.cleanup();
            for _ in 0..20 {
                app.update();
            }
            let panic = app.world().get::<Panic>(e).unwrap();
            (panic.steer.unwrap(), panic.crouching())
        };
        let (free, _) = steer(&[]);
        assert!(free.x > 0.9, "sin nada delante, recto: {free}");
        // Un seto de 60 cm cruzado delante, que un rayo a 1 m no ve.
        let ahead = (Vec3::new(2.0, 0.3, 0.0), Vec3::new(0.8, 0.6, 5.0));
        let (around, crouching) = steer(&[ahead]);
        assert!(around.x < 0.8 && around.length() > 0.9 && !crouching, "lo rodea: {around}");
        let wall = |x: f32, z: f32| (Vec3::new(x, 0.3, z), Vec3::new(if x == 0.0 { 4.0 } else { 0.4 }, 0.6, if x == 0.0 { 0.4 } else { 4.0 }));
        let (stuck, crouching) = steer(&[wall(0.9, 0.0), wall(-0.9, 0.0), wall(0.0, 0.9), wall(0.0, -0.9)]);
        assert!(stuck == Vec3::ZERO && crouching, "acorralado: {stuck}");
    }

    fn panic_app() -> (App, std::sync::mpsc::Receiver<NavRequest>) {
        use bevy::time::TimeUpdateStrategy;
        let (service, req_rx) = test_nav_service();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)))
            .insert_resource(service)
            .init_resource::<DoorHolds>()
            .add_message::<Crime>()
            .add_message::<Explosion>()
            .add_message::<crate::weapon::ShotFired>()
            .add_systems(Update, (react_to_threats, panic_tick, walk).chain());
        (app, req_rx)
    }

    /// Disparo cercano: se agacha, pide ruta de huida por la red peatonal,
    /// corre y al cabo de unos segundos se calma. Lejos: ni se inmuta.
    #[test]
    fn shot_makes_civilian_crouch_flee_and_calm_down() {
        let (mut app, req_rx) = panic_app();
        let ped = Pedestrian { placed: true, pending: false, rest_s: 10.0, ..Pedestrian::new(7, Task::Wander, WALK_SPEED) };
        let e = app.world_mut().spawn((ped, Transform::from_xyz(10.0, HALF_HEIGHT, 0.0))).id();
        let far = Pedestrian { placed: true, pending: false, rest_s: 10.0, ..Pedestrian::new(8, Task::Wander, WALK_SPEED) };
        let far_e = app.world_mut().spawn((far, Transform::from_xyz(200.0, HALF_HEIGHT, 0.0))).id();
        app.world_mut().write_message(Crime { kind: CrimeKind::Shot, pos: Vec3::new(0.0, 1.0, 0.0) });
        app.update(); // primer fotograma: dt = 0, entra en pánico
        assert!(app.world().get::<Panic>(e).is_some(), "pánico al oír el disparo");
        assert!(app.world().get::<Panic>(far_e).is_none(), "a 200 m no reacciona");
        for _ in 0..5 {
            app.update();
        }
        let scale_y = app.world().get::<Transform>(e).unwrap().scale.y;
        assert!(scale_y < 0.85, "agachado: scale.y = {scale_y}");
        // Tras el agachado (1,4 s, a 0,05 s por paso) pide huida y corre.
        for _ in 0..30 {
            app.update();
        }
        let req = req_rx.try_recv().expect("petición de huida");
        assert!(matches!(req, NavRequest::Flee { threat, .. } if threat[0] == 0.0), "huida de la amenaza");
        assert_eq!(app.world().get::<Pedestrian>(e).unwrap().speed, PANIC_RUN_SPEED);
        // Sin más peligro se calma: velocidad normal y sin pánico.
        for _ in 0..220 {
            app.update();
        }
        assert!(app.world().get::<Panic>(e).is_none(), "calmado");
        assert_eq!(app.world().get::<Pedestrian>(e).unwrap().speed, WALK_SPEED);
        assert!((app.world().get::<Transform>(e).unwrap().scale.y - 1.0).abs() < 0.02);
    }

    /// La ruta cruza un coche aparcado: lo rodea sin meterse dentro.
    #[test]
    fn walk_goes_around_parked_car_not_through_it() {
        let (mut app, _req_rx) = panic_app();
        // Coche orientado a -Z en el origen; ruta recta de -8 a +8 en x.
        app.world_mut().spawn((AiCar { sim: 0, id: 0, y: 0.75, stealable: false }, Transform::from_xyz(0.0, 0.75, 0.0)));
        let route = vec![[-8.0, 0.0, 0.0], [8.0, 0.0, 0.0]];
        let ped = Pedestrian { route, next: 1, placed: true, pending: false, rest_s: 10.0, ..Pedestrian::new(9, Task::Wander, WALK_SPEED) };
        let e = app.world_mut().spawn((ped, Transform::from_xyz(-8.0, HALF_HEIGHT, 0.0))).id();
        let car = vehicle_capsule(&Transform::from_xyz(0.0, 0.75, 0.0), VEHICLE_LENGTH_M, VEHICLE_WIDTH_M);
        app.update();
        let mut max_penetration = 0.0f32;
        for _ in 0..220 {
            app.update();
            let pos = app.world().get::<Transform>(e).unwrap().translation;
            // Penetración en la cápsula del coche (0 = fuera).
            let d = capsule_push(pos, &[car]).with_y(0.0).distance(pos.with_y(0.0));
            max_penetration = max_penetration.max(d);
        }
        let pos = app.world().get::<Transform>(e).unwrap().translation;
        assert!(pos.x > 4.0, "ha pasado al otro lado: {pos}");
        assert_eq!(max_penetration, 0.0, "nunca dentro de la cápsula del coche");
    }
}
