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

/// Marcha animada (`crate::pedestrian_anim`): huesos del peatón y fase del
/// ciclo, que avanza con la distancia recorrida para que el pie no patine.
#[derive(Component, Debug)]
pub struct PedestrianAnim {
    pub joints: Vec<Entity>,
    /// Posiciones de reposo de los huesos (espacio de la malla).
    pub bind: [Vec3; crate::pedestrian_anim::JOINTS],
    pub escala: f32,
    pub phase: f32,
    /// Amplitud suavizada: 0 parado, 1 a velocidad de paseo, 1,9 carrera.
    pub amp: f32,
    /// Desplazamiento vertical de la malla respecto al origen del padre
    /// (peatón: −HALF_HEIGHT; jugador: −FLOAT_HEIGHT_M de la cápsula).
    pub root_offset_y: f32,
    /// Mezcla de pose de salto suavizada (solo jugador; peatones no saltan).
    pub air: f32,
    /// Cota de suelo de referencia para detectar el salto (NaN sin fijar).
    pub ground_y: f32,
    pub prev: Vec3,
    pub placed_once: bool,
}

pub struct PedestrianPlugin;

impl Plugin for PedestrianPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PedestrianConfig>()
            .init_resource::<DoorHolds>()
            .add_systems(Startup, start_service)
            .add_systems(PostStartup, spawn_pedestrians)
            // `animate` lo registra PlayerPlugin: anima peatones y jugador.
            .add_systems(Update, (sync_world_state, receive_routes, walk).chain());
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
    root: Res<crate::parcel::AssetsRoot>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    images: Option<ResMut<Assets<Image>>>,
    bindposes: Option<ResMut<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>>,
) {
    // Aspecto generado (MakeHuman CC0, pedestrian_gen): una malla vestida por
    // peatón, hija con origen en el suelo; el padre va a HALF_HEIGHT. Si los
    // assets no cargan, cápsula de colores como hasta ahora.
    let mut visual = match (cfg.visual, meshes, materials, images, bindposes) {
        (true, Some(meshes), Some(mut materials), Some(mut images), Some(bindposes)) => {
            let library = match crate::pedestrian_gen::PedestrianLibrary::load(&root.0) {
                Ok(l) => Some(l),
                Err(e) => {
                    warn!("peatones generados no disponibles ({e}); se usan cápsulas");
                    None
                }
            };
            let atlas = library.as_ref().and_then(|l| {
                Image::from_buffer(
                    l.atlas_png(),
                    bevy::image::ImageType::Extension("png"),
                    bevy::image::CompressedImageFormats::NONE,
                    true,
                    bevy::image::ImageSampler::Default,
                    bevy::asset::RenderAssetUsages::default(),
                )
                .ok()
                .map(|img| images.add(img))
            });
            let material = materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: atlas,
                perceptual_roughness: 0.92,
                // Menos especular: con el defecto (0.5) ojos y piel brillaban
                // en sombra como puntos de luz.
                reflectance: 0.28,
                // Doble cara: el interior de mangas acampanadas, falda y pelo
                // desaparecía por culling y se veía el hueco.
                double_sided: true,
                cull_mode: None,
                ..default()
            });
            let palette = [(0.75, 0.3, 0.25), (0.25, 0.45, 0.7), (0.85, 0.7, 0.3), (0.35, 0.6, 0.35), (0.6, 0.4, 0.65), (0.9, 0.9, 0.85)];
            let capsule: Vec<_> = palette.iter().map(|&(r, g, b)| materials.add(Color::srgb(r, g, b))).collect();
            Some((meshes, library, material, capsule, bindposes))
        }
        _ => None,
    };
    for i in 0..cfg.count {
        let seed = cfg.seed ^ (i as u64) << 20;
        let mut ped = Pedestrian::new(seed, Task::Wander, WALK_SPEED);
        let ped_id = commands
            .spawn((Name::new(format!("peatón {i}")), Transform::default(), Visibility::Hidden))
            .id();
        if let Some((meshes, library, material, capsule, bindposes)) = &mut visual {
            match library {
                Some(library) => {
                    let params = library.params(seed);
                    let mesh = meshes.add(library.mesh(&params));
                    // Huesos de la marcha: jerarquía hija del peatón con el
                    // mismo desplazamiento que la malla; la pose la pone
                    // `animate` cada fotograma según la velocidad real.
                    let bind = crate::pedestrian_anim::skeleton(&params);
                    let mut joints: Vec<Entity> = Vec::with_capacity(bind.len());
                    for (i, pos) in bind.iter().enumerate() {
                        let local = match crate::pedestrian_anim::PARENTS[i] {
                            Some(parent) => *pos - bind[parent],
                            None => *pos + Vec3::new(0.0, -HALF_HEIGHT, 0.0),
                        };
                        let joint = commands
                            .spawn((Name::new(format!("hueso {i}")), Transform::from_translation(local)))
                            .id();
                        match crate::pedestrian_anim::PARENTS[i] {
                            Some(parent) => {
                                commands.entity(joints[parent]).add_child(joint);
                            }
                            None => {
                                commands.entity(ped_id).add_child(joint);
                            }
                        }
                        joints.push(joint);
                    }
                    let inverse = bindposes.add(
                        bevy::mesh::skinning::SkinnedMeshInverseBindposes::from(
                            crate::pedestrian_anim::inverse_bindposes(&params),
                        ),
                    );
                    commands.entity(ped_id).with_child((
                        Mesh3d(mesh),
                        MeshMaterial3d(material.clone()),
                        Transform::from_xyz(0.0, -HALF_HEIGHT, 0.0),
                        bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: inverse, joints: joints.clone() },
                        bevy::camera::visibility::NoFrustumCulling,
                    ));
                    commands.entity(ped_id).insert(PedestrianAnim {
                        joints,
                        bind,
                        escala: params.escala,
                        phase: (seed % 628) as f32 / 100.0,
                        amp: 0.0,
                        root_offset_y: -HALF_HEIGHT,
                        air: 0.0,
                        ground_y: f32::NAN,
                        prev: Vec3::ZERO,
                        placed_once: false,
                    });
                }
                None => {
                    let mesh = meshes.add(Capsule3d::new(0.25, 1.2));
                    commands.entity(ped_id).insert((Mesh3d(mesh), MeshMaterial3d(capsule[i % capsule.len()].clone())));
                }
            }
        }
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
    mut peds: Query<(Entity, &mut Pedestrian, &mut Transform)>,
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
                    t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, flat.normalize());
                }
                budget = 0.0;
            }
        }
    }
}

/// Pone la pose de marcha según el desplazamiento real del peatón: la fase
/// avanza con la distancia (paso de `STEP_M` a amplitud plena) y la amplitud
/// sigue a la velocidad suavizada, así al pararse ante una puerta o como
/// testigo el ciclo se apaga hasta la pose neutra sin saltos.
pub(crate) fn animate(
    time: Res<Time>,
    mut peds: Query<(&Transform, &mut PedestrianAnim)>,
    mut joints: Query<&mut Transform, Without<PedestrianAnim>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (t, mut anim) in &mut peds {
        let pos = t.translation;
        let dist = if anim.placed_once {
            Vec3::new(pos.x - anim.prev.x, 0.0, pos.z - anim.prev.z).length()
        } else {
            anim.placed_once = true;
            0.0
        };
        let vy = if anim.placed_once && dist <= 1.0 { (pos.y - anim.prev.y) / dt } else { 0.0 };
        anim.prev = pos;
        // Teletransporte (reaparición): no contar como velocidad.
        let speed = if dist > 1.0 { 0.0 } else { dist / dt };
        // Hasta paseo lineal; por encima, carrera hasta amp 1,9 a 5 m/s.
        let target = if speed <= crate::pedestrian_anim::WALK_REF_SPEED {
            speed / crate::pedestrian_anim::WALK_REF_SPEED
        } else {
            1.0 + (speed - crate::pedestrian_anim::WALK_REF_SPEED) / 3.7 * 0.9
        }
        .clamp(0.0, 1.9);
        let k = 1.0 - (-dt * 6.0).exp();
        anim.amp += (target - anim.amp) * k;
        // En el aire si sube/cae rápido o está claramente sobre su cota de
        // suelo (en el ápice vy ≈ 0 pero sigue en el aire).
        if anim.ground_y.is_nan() || (vy.abs() < 0.5 && pos.y <= anim.ground_y + 0.05) {
            anim.ground_y = pos.y;
        }
        let air_target = if vy.abs() > 1.2 || pos.y > anim.ground_y + 0.15 { 1.0 } else { 0.0 };
        anim.air += (air_target - anim.air) * (1.0 - (-dt * 10.0).exp());
        if dist <= 1.0 {
            let paso = crate::pedestrian_anim::STEP_M * anim.escala * (0.55 + 0.45 * anim.amp.max(0.2));
            anim.phase = (anim.phase + dist / (2.0 * paso) * std::f32::consts::TAU)
                % std::f32::consts::TAU;
        }
        let pose = crate::pedestrian_anim::gait_pose(
            anim.phase,
            anim.amp,
            anim.escala,
            time.elapsed_secs(),
            anim.air,
        );
        for (i, joint) in anim.joints.iter().enumerate() {
            if let Ok(mut jt) = joints.get_mut(*joint) {
                let local = match crate::pedestrian_anim::PARENTS[i] {
                    Some(parent) => anim.bind[i] - anim.bind[parent],
                    None => anim.bind[i] + Vec3::new(0.0, anim.root_offset_y, 0.0),
                };
                jt.translation = local + pose[i].0;
                jt.rotation = pose[i].1;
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
