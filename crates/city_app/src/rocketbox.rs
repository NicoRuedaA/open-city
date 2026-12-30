//! Personajes con esqueleto Rocketbox (Microsoft, MIT). Al protagonista, la
//! gente de la calle y la policía los inventa el generador de personas de Nico
//! (`npcs/fabrica`, assets en `assets/npcs/`) y se mueven con el esqueleto y
//! las animaciones de Rocketbox. Salen en la multitud de cada ciudad (36
//! peatones por rutas de aceras, parque, pabellones, estación y anillo del
//! monumento, con pausas en marquesinas), los peatones del distrito generado
//! y la policía del sistema de testigos/alerta. Cuántas personas distintas hay
//! lo dice `assets/npcs/manifiesto.json`, dentro del presupuesto de ~216 MB de
//! texturas KTX2/BC7. Variedad por tinte y escala leve por instancia; la
//! identidad se asigna por paso coprimo para no repetir cerca.
//!
//! Animación: mezcla `idle_breathe`/`walk` según la velocidad real del
//! dueño (desplazamiento por fotograma suavizado), con el ritmo del clip
//! sincronizado a esa velocidad. La gente de `npcs/fabrica` trae además `run`
//! (correr, huir, perseguir) y `crouch` (el susto). Los avatares originales de
//! Rocketbox (`assets/rocketbox/`, con `OC_PLAYER_IDENTITY`) no: corren con la marcha acelerada (ritmo ≤ 2,4×) e inclinación hacia
//! delante —a 5 m/s se nota patinaje, declarado—. El salto es marcha rápida
//! en el aire con inclinación, sin clip propio. Giros: el frente visual se suaviza
//! (jugador y peatones), sin corte seco.
//!
//! Assets en `assets/{npcs,rocketbox}/<Id>/lod{0,1,2}.glb` + `tex/*.ktx2`
//! (BC7), generados por `npcs/fabrica` y `city_tools rocketbox` (ver sus README).
//! LOD por distancia a cámara: LOD0 < 18 m, LOD1 < 45 m, LOD2 resto.
//!
//! Variables: `OC_ROCKETBOX=0` apaga solo la gente de paseo;
//! `OC_ROCKETBOX_POSE=1` congela fase (capturas deterministas);
//! `OC_ROCKETBOX_BENCH=40|100` rejilla en la plaza a 1080p sin vsync con
//! LOD0 forzado, mide 10 s tras calentamiento y sale;
//! `OC_PLAYER_IDENTITY=<Id>` identidad del jugador: cualquier carpeta de
//! `assets/rocketbox` o de `assets/npcs`, menos la del niño del combate de aura
//! (`crate::aura`), que solo sale ahí.

use bevy::gltf::Gltf;
use bevy::prelude::*;
use city_proto::city::WalkRoute;
use crate::player::MainCamera;
use city_physics::character::{on_ground, CharacterController};
use city_stream::{Districts, OfDistrict};

/// Alguien que puede salir en el juego.
#[derive(Debug, PartialEq)]
pub struct Identity {
    pub id: String,
    /// Carpeta de `assets` donde están sus archivos.
    folder: &'static str,
    /// Velocidad del clip walk (m/s).
    walk_speed: f32,
    /// Velocidad del clip run (m/s); los avatares de Rocketbox no lo traen.
    run_speed: Option<f32>,
    /// Lo que la barriga sobresale de la de un cuerpo corriente (m).
    pub paunch: f32,
    pub female: bool,
}

/// Todas las identidades que se cargan: vecinos, policías, quien solo sale en el
/// combate de aura (`crate::aura`), el protagonista y, si el jugador pide un avatar de Rocketbox, ese al final.
pub struct Cast {
    pub identities: Vec<Identity>,
    pub civilians: usize,
    pub police: usize,
    pub player: usize,
}

/// Identidad por defecto del jugador.
pub const DEFAULT_PLAYER_IDENTITY: &str = "Protagonista";
/// Velocidades de los avatares de Rocketbox, que también puede llevar el jugador.
const ROCKETBOX_WALK: [(&str, f32); 2] = [("Female", 1.214), ("", 1.012)];
/// Salto entre instancias seguidas; no puede dividir al número de vecinos.
const CIVILIAN_STEP: usize = 11;
/// Hasta dónde sale por delante un cuerpo corriente (m): las armas están
/// colocadas para él.
const USUAL_BELLY: f32 = 0.18;

impl Cast {
    /// `people` es `assets/npcs/manifiesto.json`, con los vecinos delante,
    /// después la policía, el niño del combate de aura y al final el protagonista.
    fn new(people: &str, player: &str) -> Self {
        let manifest: serde_json::Value = serde_json::from_str(people).expect("assets/npcs/manifiesto.json");
        let list = manifest["identities"].as_array().expect("identidades en el manifiesto");
        let mut identities: Vec<Identity> = list
            .iter()
            .map(|person| Identity {
                id: person["id"].as_str().expect("id").to_owned(),
                folder: "npcs",
                walk_speed: person["walk_speed"].as_f64().expect("walk_speed") as f32,
                run_speed: person["run_speed"].as_f64().map(|v| v as f32),
                female: person["sex"] == "female",
                paunch: (person["belly_m"].as_f64().unwrap_or(0.0) as f32 - USUAL_BELLY).max(0.0),
            })
            .collect();
        let police = list.iter().filter(|person| person["trade"] == "police").count();
        let civilians = list.iter().filter(|person| !["police", "player", "show"].iter().any(|trade| person["trade"] == *trade)).count();
        // El niño solo sale en el combate de aura.
        let show = list.iter().any(|person| person["trade"] == "show" && person["id"] == player);
        let player = if show { DEFAULT_PLAYER_IDENTITY } else { player };
        let player = identities.iter().position(|own| own.id == player).unwrap_or_else(|| {
            let walk_speed = ROCKETBOX_WALK.iter().find(|(start, _)| player.starts_with(start)).unwrap().1;
            identities.push(Identity { female: player.starts_with("Female"), id: player.to_owned(), folder: "rocketbox", walk_speed, run_speed: None, paunch: 0.0 });
            identities.len() - 1
        });
        Self { identities, civilians, police, player }
    }
}

pub fn cast() -> &'static Cast {
    static CAST: std::sync::LazyLock<Cast> = std::sync::LazyLock::new(|| {
        // Lo que venga de fuera es un nombre de carpeta y nada más.
        let player = std::env::var("OC_PLAYER_IDENTITY").ok();
        let player = player.filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        Cast::new(
            include_str!("../../../assets/npcs/manifiesto.json"),
            player.as_deref().unwrap_or(DEFAULT_PLAYER_IDENTITY),
        )
    });
    &CAST
}

/// Identidad civil para la instancia `i`: con un paso coprimo con el número de
/// vecinos, las instancias consecutivas nunca comparten identidad ni se repite
/// el ciclo hasta agotarlos.
pub fn civilian_identity(i: usize) -> usize {
    (i * CIVILIAN_STEP + 3) % cast().civilians
}

/// Identidad de policía para el agente `n`: van saliendo todos por turno.
pub fn police_identity(n: u64) -> usize {
    cast().civilians + (n % cast().police as u64) as usize
}

/// Si el nombre de alguien que pasea es el de un policía.
pub fn is_police(name: &str) -> bool {
    let cast = cast();
    cast.identities[cast.civilians..cast.civilians + cast.police].iter().any(|own| name.contains(&own.id))
}

/// Identidad de quien se llama `id`.
pub fn identity_of(id: &str) -> Option<usize> {
    cast().identities.iter().position(|own| own.id == id)
}

/// Identidad del jugador: `OC_PLAYER_IDENTITY` o la de siempre.
pub fn player_identity() -> usize {
    cast().player
}

mod passers;

/// Paseo cerrado de la ciudad (`crowd/`): puntos (x, z) y pausas opcionales por
/// punto (índice, segundos, yaw al parar). Los coches ceden el paso a estos
/// peatones como obstáculos (ver `traffic`).
struct Route {
    pts: Vec<(f32, f32)>,
    pauses: Vec<(usize, f32, f32)>,
    /// Lo que se anda por encima del suelo de la ciudad: en el territorio, la altura de la acera.
    lift: f32,
    /// Metros desde el principio entre los que pasa por debajo de un puente.
    under: Vec<[f32; 2]>,
}

/// Por dónde pasa un paseo cerrado bajo los puentes: los que cruza de lado. Por los que entra por un
/// extremo va por encima.
fn under(spans: &[city_proto::bridge::Span], pts: &[(f32, f32)]) -> Vec<[f32; 2]> {
    let path: Vec<[f32; 2]> = pts.iter().chain(pts.first()).map(|p| [p.0, p.1]).collect();
    spans.iter().flat_map(|s| s.runs(&path)).filter(|r| r.is_under() == Some(true)).map(|r| r.span).collect()
}

impl Route {
    fn seg_len(&self, seg: usize) -> f32 {
        let a = self.pts[seg];
        let b = self.pts[(seg + 1) % self.pts.len()];
        ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
    }
    fn total(&self) -> f32 {
        (0..self.pts.len()).map(|i| self.seg_len(i)).sum()
    }
    /// (segmento, distancia en el segmento) a `frac` del recorrido total.
    fn at(&self, frac: f32) -> (usize, f32) {
        let mut d = frac.rem_euclid(1.0) * self.total();
        for seg in 0..self.pts.len() {
            let l = self.seg_len(seg);
            if d <= l {
                return (seg, d);
            }
            d -= l;
        }
        (0, 0.0)
    }
    fn pos(&self, seg: usize, dist: f32) -> (Vec3, f32) {
        let a = self.pts[seg];
        let b = self.pts[(seg + 1) % self.pts.len()];
        let l = self.seg_len(seg).max(1e-6);
        let t = (dist / l).clamp(0.0, 1.0);
        let yaw = (b.0 - a.0).atan2(b.1 - a.1);
        let at = [a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t];
        let mut pos = crate::city::spot(at, GROUND_Y + self.lift);
        if !self.under.is_empty() {
            let done = (0..seg).map(|i| self.seg_len(i)).sum::<f32>() + dist;
            if self.under.iter().any(|[from, to]| (*from..=*to).contains(&done)) {
                pos.y = crate::city::current().ground_below(at[0], at[1]) + GROUND_Y;
            }
        }
        (pos, yaw)
    }
}

/// Puntos con los que se dibuja un paseo en óvalo.
const RING_POINTS: usize = 24;

/// Distrito de cada paseo, en el orden de [`walks`].
fn walk_zones() -> Vec<usize> {
    crate::city::current().zones.iter().enumerate().flat_map(|(i, z)| z.crowd.routes.iter().map(move |_| i)).collect()
}

/// Los paseos de todos los distritos, en orden.
fn walks() -> impl Iterator<Item = &'static WalkRoute> {
    crate::city::current().zones.iter().flat_map(|z| &z.crowd.routes)
}

fn city_routes() -> Vec<Route> {
    walks()
        .map(|w| {
            let pts: Vec<(f32, f32)> = match &w.ring {
                // En sentido horario visto desde arriba: al sur se camina hacia el este.
                Some(r) => (0..RING_POINTS)
                    .map(|i| {
                        let a = -(i as f32) * std::f32::consts::TAU / RING_POINTS as f32;
                        (r.center[0] + r.radii[0] * a.cos(), r.center[1] + r.radii[1] * a.sin())
                    })
                    .collect(),
                None => w.points.iter().map(|p| (p[0], p[1])).collect(),
            };
            let under = under(&crate::city::current().spans, &pts);
            Route { pts, pauses: w.pauses.iter().map(|p| (p.point, p.seconds, p.facing_deg.to_radians())).collect(), lift: 0.0, under }
        })
        .collect()
}

/// Quién pasea: paseo, parte del recorrido y persona concreta.
fn city_walkers() -> Vec<(usize, f32, Option<usize>)> {
    let mut out = Vec::new();
    for (route, w) in walks().enumerate() {
        out.extend((0..w.walkers).map(|k| (route, (k as f32 + 0.37 * route as f32) / w.walkers as f32, None)));
    }
    let mut officers = 0;
    for (route, w) in walks().enumerate() {
        for one in &w.placed {
            let own = match &one.who {
                _ if one.police => {
                    officers += 1;
                    Some(police_identity(officers - 1))
                }
                Some(id) => identity_of(id).or_else(|| {
                    warn!("en el paseo «{}» falta «{id}»: no está en assets/npcs", w.name);
                    None
                }),
                None => None,
            };
            out.push((route, one.at, own));
        }
    }
    out
}

#[derive(Resource, Default)]
struct CrowdRoutes {
    routes: Vec<Route>,
    /// Cuántos son de la ciudad a mano: esos no cambian.
    by_hand: usize,
}

const GROUND_Y: f32 = 0.01;
/// Ritmo máximo del clip walk, para quien corre sin tener clip de carrera.
const MAX_WALK_PLAYBACK: f32 = 2.4;
/// Velocidades (m/s) a las que rompe a correr y a las que vuelve a andar.
const RUN_FROM: f32 = 2.1;
const RUN_UNTIL: f32 = 1.7;

pub fn bench_count() -> Option<usize> {
    // Cacheado: se consulta cada fotograma (lod_swap, bench_drive) y el
    // entorno no cambia en caliente.
    static CACHED: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *CACHED.get_or_init(|| std::env::var("OC_ROCKETBOX_BENCH").ok()?.parse().ok())
}

fn pose_frozen() -> bool {
    static CACHED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHED.get_or_init(|| std::env::var("OC_ROCKETBOX_POSE").is_ok_and(|v| v == "1"))
}

fn crowd_enabled() -> bool {
    bench_count().is_some() || !std::env::var("OC_ROCKETBOX").is_ok_and(|v| v == "0")
}

/// Variación determinista por semilla: (escala xyz, tinte rgb, ritmo).
pub fn variation(seed: u64) -> (Vec3, [f32; 3], f32) {
    // SplitMix64 con semilla por instancia: sin depender del orden de spawn.
    let mut s = 0x9E37_79B9_7F4A_7C15u64 ^ seed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mut next = || {
        s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % 1000) as f32 / 1000.0
    };
    let scale = Vec3::new(0.96 + 0.09 * next(), 0.94 + 0.12 * next(), 0.96 + 0.09 * next());
    // Tinte leve cálido/frío sobre ropa y piel (multiplica base_color).
    let warm = 0.94 + 0.10 * next();
    let tint = [warm, 0.95 + 0.07 * next(), 1.04 - 0.10 * next()];
    let pace = 0.92 + 0.16 * next();
    (scale, tint, pace)
}

/// Bailes del combate de aura (`npcs/fabrica/aura.py`): solo los traen los dos que combaten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dance {
    SixSeven,
    Remo,
    Olas,
    Carga,
    Espera,
    Gana,
    Pierde,
}

impl Dance {
    pub const ALL: [Dance; 7] = [Dance::SixSeven, Dance::Remo, Dance::Olas, Dance::Carga, Dance::Espera, Dance::Gana, Dance::Pierde];

    /// Nombre del clip y lo que dura una vuelta (s).
    pub const fn clip(self) -> (&'static str, f32) {
        match self {
            Dance::SixSeven => ("sixseven", 1.0),
            Dance::Remo => ("remo", 4.0),
            Dance::Olas => ("olas", 4.0),
            Dance::Carga => ("carga", 0.5),
            Dance::Espera => ("espera", 2.0),
            Dance::Gana => ("gana", 1.0),
            Dance::Pierde => ("pierde", 2.0),
        }
    }
}

/// Avatar Rocketbox colgado de una entidad dueña que se mueve (peatón del
/// distrito, policía, gente de paseo o raíz visual del jugador).
/// El modelo mira a +Z con origen en los pies; `y_offset` baja la escena
/// hasta el suelo del dueño y `yaw_offset` la orienta (π cuando el dueño
/// mira a −Z, como los peatones de la navegación y el jugador).
#[derive(Component)]
pub struct RocketboxAvatar {
    identity: usize,
    tint: [f32; 3],
    scale: Vec3,
    pace: f32,
    phase: f32,
    y_offset: f32,
    yaw_offset: f32,
    /// Velocidad impuesta (bench: marcha en sitio); si no, la real.
    forced_speed: Option<f32>,
    /// Entidad cuya cápsula provisional se retira al configurar (jugador).
    capsule_entity: Option<Entity>,
    lod: usize,
    wrapper: Option<Entity>,
    player_entity: Option<Entity>,
    configured: bool,
    prev_pos: Option<Vec3>,
    speed_smooth: f32,
    ground_y: f32,
    air: f32,
    /// Cuánto está corriendo y cuánto agachado (0 a 1).
    run: f32,
    crouch: f32,
    /// Tiempo sin subir ni bajar (s).
    level_s: f32,
    /// Qué baila y por qué segundo va, si está en el combate de aura.
    pub dance: Option<(Dance, f32)>,
    /// Cuánto hay ya de cada baile en la postura (0 a 1).
    dancing: [f32; Dance::ALL.len()],
    /// Va sentado en un coche: no anda aunque se mueva (`crate::seat`).
    pub seated: bool,
}

impl RocketboxAvatar {
    /// Cuánto está corriendo (0 a 1).
    pub fn running(&self) -> f32 {
        self.run
    }

    /// Velocidad con la que se mueven las piernas (m/s) y cuánto está en el aire (0 a 1).
    pub fn gait(&self) -> (f32, f32) {
        (self.speed_smooth, self.air)
    }

    pub fn new(identity: usize, seed: u64, y_offset: f32, yaw_offset: f32) -> Self {
        let (scale, tint, pace) = variation(seed);
        Self {
            identity,
            tint,
            scale,
            pace,
            phase: (seed % 120) as f32 / 100.0,
            y_offset,
            yaw_offset,
            forced_speed: None,
            capsule_entity: None,
            lod: 0,
            wrapper: None,
            player_entity: None,
            configured: false,
            prev_pos: None,
            speed_smooth: 0.0,
            ground_y: f32::NAN,
            air: 0.0,
            run: 0.0,
            crouch: 0.0,
            level_s: 0.0,
            dance: None,
            dancing: [0.0; Dance::ALL.len()],
            seated: false,
        }
    }

    pub fn identity(&self) -> usize {
        self.identity
    }

    /// Altura de los pies y giro para que mire a −Z, vistos desde el dueño.
    pub fn base(&self) -> (f32, Quat) {
        (self.y_offset, Quat::from_rotation_y(std::f32::consts::PI - self.yaw_offset))
    }

    /// Barriga de más (m).
    pub fn paunch(&self) -> f32 {
        cast().identities[self.identity].paunch
    }

    pub fn with_forced_speed(mut self, speed: f32) -> Self {
        self.forced_speed = Some(speed);
        self
    }

    pub fn with_capsule_entity(mut self, e: Entity) -> Self {
        self.capsule_entity = Some(e);
        self
    }

    /// Sin tinte ni escala (jugador: identidad tal cual).
    pub fn plain(mut self) -> Self {
        self.scale = Vec3::ONE;
        self.tint = [1.0, 1.0, 1.0];
        self.pace = 1.0;
        self.phase = 0.0;
        self
    }
}

/// Peatón de la gente de paseo: recorre una ruta en bucle.
#[derive(Component)]
pub struct RocketboxPed {
    /// Desplazamiento de huida (susto/atropello) respecto a su ruta.
    pub flee: Vec3,
    /// Por dónde ha huido, para volver por el mismo sitio sin cruzar muros.
    trail: Vec<Vec3>,
    route: usize,
    seg: usize,
    dist: f32,
    speed: f32,
    bench: bool,
    pause_timer: f32,
    pause_yaw: f32,
    pauses: bool,
}

impl RocketboxPed {
    /// Quien se queda en el punto `seg` de la ruta mirando hacia `yaw`. Si algo lo asusta huye
    /// como todos, y al calmarse vuelve a su sitio.
    fn watching(route: usize, seg: usize, yaw: f32) -> Self {
        Self { flee: Vec3::ZERO, trail: Vec::new(), route, seg, dist: 0.0, speed: 1.2, bench: false, pause_timer: f32::INFINITY, pause_yaw: yaw, pauses: false }
    }

    /// Alguien sin ruta que recorrer.
    #[cfg(test)]
    pub(crate) fn standing() -> Self {
        Self { flee: Vec3::ZERO, trail: Vec::new(), route: 0, seg: 0, dist: 0.0, speed: 1.3, bench: false, pause_timer: 0.0, pause_yaw: 0.0, pauses: false }
    }

    /// Apunta por dónde pasa al huir, cada 3 m.
    pub(crate) fn leave_trail(&mut self) {
        if self.trail.last().copied().unwrap_or(Vec3::ZERO).distance(self.flee) > 3.0 {
            self.trail.push(self.flee);
        }
    }
}

/// Clips de una identidad dentro de su grafo.
#[derive(Clone, Copy)]
struct Moves {
    idle: AnimationNodeIndex,
    walk: AnimationNodeIndex,
    run: Option<AnimationNodeIndex>,
    crouch: Option<AnimationNodeIndex>,
    dances: [Option<AnimationNodeIndex>; Dance::ALL.len()],
    /// Lo que hay que subir el cuerpo al bailar, si los bailes son de alguien más bajo (m).
    lift: f32,
}

#[derive(Resource, Default)]
struct RocketboxAssets {
    gltfs: Vec<[Handle<Gltf>; 3]>,
    scenes: Vec<[Handle<WorldAsset>; 3]>,
    graphs: Vec<Handle<AnimationGraph>>,
    moves: Vec<Moves>,
    ready: bool,
    crowd_spawned: bool,
    /// Distritos cuya gente ya está en la calle.
    peopled: std::collections::BTreeSet<usize>,
}

pub struct RocketboxPlugin;

impl Plugin for RocketboxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RocketboxAssets>()
            .init_resource::<CrowdRoutes>()
            .add_systems(Startup, load_assets)
            .add_systems(Update, match_hair)
            .add_systems(
                Update,
                (build_assets, spawn_crowd, ensure_scenes, configure_players, crate::pedestrian::steer_crowd, walk_crowd, drive_animation, lod_swap, bench_drive).chain().run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida),
            )
            // Al final, para no quitar a alguien mientras otro sistema aún le pone algo.
            .add_systems(Last, passers::pass_by.run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida));
    }
}

/// Las tiras de pelo se ven por las dos caras, pero con la misma luz que el
/// casco: sin esto, la cara de atrás invierte la normal y sale negra.
fn match_hair(
    parts: Query<(&bevy::gltf::GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<bevy::gltf::GltfMaterialName>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (name, handle) in &parts {
        if name.0.ends_with("_opacity") && materials.get(&handle.0).is_some_and(|m| m.double_sided)
            && let Some(mut m) = materials.get_mut(&handle.0)
        {
            m.double_sided = false;
            m.cull_mode = None;
            m.perceptual_roughness = 0.82;
            // A contraluz el cielo se refleja casi entero y aclara el pelo.
            m.reflectance = 0.15;
        }
    }
}

fn load_assets(mut commands: Commands, assets: Res<AssetServer>) {
    let mut state = RocketboxAssets::default();
    for Identity { id, folder, .. } in &cast().identities {
        let mut row = [Handle::default(), Handle::default(), Handle::default()];
        for (lod, h) in row.iter_mut().enumerate() {
            *h = assets.load(format!("{folder}/{id}/lod{lod}.glb"));
        }
        state.gltfs.push(row);
    }
    commands.insert_resource(state);
}

/// Altura de la cadera de un modelo (m), en su propia escala.
fn hip(model: &Gltf, nodes: &Assets<bevy::gltf::GltfNode>) -> f32 {
    model.named_nodes.get("Bip01 Pelvis").and_then(|n| nodes.get(n)).map_or(0.0, |n| n.transform.translation.y)
}

/// Cuando todos los GLB (3 LOD por identidad) están cargados, prepara escenas y grafos.
fn build_assets(
    mut state: ResMut<RocketboxAssets>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    nodes: Res<Assets<bevy::gltf::GltfNode>>,
) {
    if state.ready {
        return;
    }
    for row in &state.gltfs {
        for h in row {
            if gltfs.get(h).is_none() {
                return;
            }
        }
    }
    for ri in 0..state.gltfs.len() {
        let row = &state.gltfs[ri].clone();
        let mut scenes = [Handle::default(), Handle::default(), Handle::default()];
        for (lod, h) in row.iter().enumerate() {
            scenes[lod] = gltfs.get(h).unwrap().scenes[0].clone();
        }
        // Grafo compartido por identidad desde los clips del LOD0; los
        // AnimationTargetId casan por nombre de hueso en los tres LOD.
        let named = &gltfs.get(&row[0]).unwrap().named_animations;
        let mut graph = AnimationGraph::new();
        let root = graph.root;
        let mut add = |name: &str| named.get(name).map(|clip| graph.add_clip(clip.clone(), 1.0, root));
        let mut moves = Moves {
            idle: add("idle_breathe").expect("clip idle_breathe"),
            walk: add("walk").expect("clip walk"),
            run: add("run"),
            crouch: add("crouch"),
            dances: Dance::ALL.map(|dance| add(dance.clip().0)),
            lift: 0.0,
        };
        // El protagonista baila en el minijuego de aura con los bailes del chaval: los dos salen
        // del mismo generador y tienen los mismos huesos. Solo cambia la altura de la cadera.
        if ri == player_identity()
            && let Some(kid) = identity_of(crate::aura::KID).filter(|kid| *kid != ri && cast().identities[ri].folder == cast().identities[*kid].folder)
            && moves.dances.iter().all(Option::is_none)
        {
            let kid = gltfs.get(&state.gltfs[kid][0]).unwrap();
            moves.dances = Dance::ALL.map(|dance| kid.named_animations.get(dance.clip().0).map(|clip| graph.add_clip(clip.clone(), 1.0, root)));
            moves.lift = hip(gltfs.get(&row[0]).unwrap(), &nodes) - hip(kid, &nodes);
        }
        state.scenes.push(scenes);
        state.graphs.push(graphs.add(graph));
        state.moves.push(moves);
    }
    state.ready = true;
    info!("rocketbox: {} identidades listas", cast().identities.len());
}

/// La gente de paseo de cada distrito hecho a mano, según se monta. La que se duerme con el suyo vuelve a empezar su paseo al despertar.
fn spawn_crowd(mut commands: Commands, mut state: ResMut<RocketboxAssets>, mut routes: ResMut<CrowdRoutes>, districts: Option<Res<Districts>>) {
    let bench = bench_count();
    let parts = districts.filter(|_| bench.is_none());
    if !state.ready || !crowd_enabled() || (state.crowd_spawned && parts.is_none()) {
        return;
    }
    let mut new = std::collections::BTreeSet::new();
    if let Some(d) = &parts {
        state.peopled.retain(|z| d.is_awake(*z));
        new.extend(d.awake().filter(|z| !state.peopled.contains(z)));
        // La primera vez hay más que hacer, aunque se empiece lejos de todos.
        if new.is_empty() && state.crowd_spawned {
            return;
        }
        state.peopled.extend(&new);
    }
    let first = !std::mem::replace(&mut state.crowd_spawned, true);
    if first {
        routes.routes = city_routes();
        routes.by_hand = routes.routes.len();
    }
    let zones = if parts.is_some() { walk_zones() } else { Vec::new() };
    // Identidades civiles reutilizadas con tinte por instancia.
    let crowd = if bench.is_none() { city_walkers() } else { Vec::new() };
    let count = bench.unwrap_or(crowd.len());
    for i in 0..count {
        let (mut identity, route_idx, frac) = match bench {
            Some(_) => (civilian_identity(i), 0, 0.0),
            None => {
                let (r, f, id) = crowd[i];
                (id.unwrap_or_else(|| civilian_identity(i)), r, f)
            }
        };
        if parts.is_some() && !new.contains(&zones[route_idx]) {
            continue;
        }
        // El que combate en el centro no pasea además.
        if bench.is_none() && cast().identities[identity].id == crate::aura::FURRY {
            identity = civilian_identity(count + i);
        }
        let seed = 0x5000 + i as u64;
        let (scale, _, pace) = variation(seed);
        let clip_speed = cast().identities[identity].walk_speed;
        let (pos, yaw, is_bench, seg, dist) = match bench {
            Some(n) => {
                // Rejilla centrada en el paseo (388, 229), mirando al sur
                // (a cámara), marcha en sitio: coste de skinning/animación/
                // dibujo/sombras con LOD0 forzado.
                let cols = (n as f32).sqrt().ceil() as usize;
                let (cx, cz) = (i % cols, i / cols);
                let x = 375.0 + (cx as f32 - (cols - 1) as f32 / 2.0) * 1.5;
                let z = 163.0 + (cz as f32 - (cols - 1) as f32 / 2.0) * 1.7;
                (Vec3::new(x, GROUND_Y, z), 0.0, true, 0, 0.0)
            }
            None => {
                let route = &routes.routes[route_idx];
                let (seg, dist) = route.at(frac);
                let (pos, yaw) = route.pos(seg, dist);
                (pos, yaw, false, seg, dist)
            }
        };
        let mut avatar = RocketboxAvatar::new(identity, seed, 0.0, 0.0);
        if is_bench {
            avatar = avatar.with_forced_speed(clip_speed * scale.y * pace);
        }
        let mut one = commands.spawn((
            Name::new(format!("rocketbox {} #{i}", cast().identities[identity].id)),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            RocketboxPed {
                flee: Vec3::ZERO,
                trail: Vec::new(),
                route: route_idx,
                seg,
                dist,
                speed: clip_speed * scale.y * pace,
                bench: is_bench,
                pause_timer: 0.0,
                pause_yaw: yaw,
                // Pausas solo para parte de la multitud: no se apelotonan
                // todos en la misma marquesina.
                pauses: i % 2 == 0,
            },
            avatar,
        ));
        if parts.is_some() {
            one.insert(OfDistrict(zones[route_idx]));
        }
    }
    if !first {
        return;
    }
    // Los dos del combate de aura y su corro: gente como la demás, que se queda en su sitio.
    if bench.is_none() && crate::aura::enabled() {
        let places = crate::aura::audience();
        let fighters = crate::aura::Fighter::BOTH;
        routes.routes.push(Route { pts: places.iter().copied().chain(fighters.map(|who| who.place())).map(|at| (at.x, at.z)).collect(), pauses: vec![], lift: 0.0, under: vec![] });
        routes.by_hand += 1;
        let route = routes.by_hand - 1;
        for (k, who) in fighters.into_iter().enumerate() {
            let Some(identity) = identity_of(who.id()) else { continue };
            commands.spawn((
                Name::new(format!("combate de aura: {}", who.id())),
                who,
                Transform::from_translation(who.place()).with_rotation(Quat::from_rotation_y(who.yaw())),
                Visibility::default(),
                RocketboxPed::watching(route, places.len() + k, who.yaw()),
                RocketboxAvatar::new(identity, 0, 0.0, 0.0).plain(),
            ))
            .insert_if(crate::pedestrian::Fearless, crate::aura::unmoved)
            .insert_if(crate::pedestrian::Stunt, || crate::aura::unmoved() && !crate::aura::flying())
            .insert_if(who.flight(), crate::aura::flying);
        }
        let faces = (count..).map(civilian_identity).filter(|&own| cast().identities[own].id != crate::aura::FURRY);
        for (seg, (at, identity)) in places.into_iter().zip(faces).enumerate() {
            let to = crate::aura::center() - at;
            let yaw = to.x.atan2(to.z);
            commands.spawn((
                Name::new(format!("público {} #{seg}", cast().identities[identity].id)),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
                RocketboxPed::watching(route, seg, yaw),
                RocketboxAvatar::new(identity, 0x6700 + seg as u64, 0.0, 0.0),
            )).insert_if(crate::pedestrian::Stunt, crate::aura::unmoved);
        }
    }
    info!("rocketbox: {count} personas de paseo{}", if bench.is_some() { " (bench)" } else { "" });
}

/// Crea la escena hija de cada avatar que aún no la tiene (recién creado o
/// tras un cambio de LOD), con su escala/tinte/orientación de instancia.
fn ensure_scenes(
    mut commands: Commands,
    state: Res<RocketboxAssets>,
    mut avatars: Query<(Entity, &mut RocketboxAvatar)>,
) {
    if !state.ready {
        return;
    }
    // Presupuesto por fotograma: instanciar una escena esquelética de golpe
    // (y todas a la vez al arrancar o tras un cambio de LOD en grupo) es un
    // tirón; el resto entra en los fotogramas siguientes.
    let mut spawned = 0;
    for (entity, mut avatar) in &mut avatars {
        if avatar.wrapper.is_some() {
            continue;
        }
        if spawned >= 6 {
            break;
        }
        spawned += 1;
        let wrapper = commands
            .spawn((
                Name::new(format!("avatar {}", cast().identities[avatar.identity].id)),
                Transform::from_xyz(0.0, avatar.y_offset, 0.0)
                    .with_rotation(Quat::from_rotation_y(avatar.yaw_offset))
                    .with_scale(avatar.scale),
                Visibility::default(),
                WorldAssetRoot(state.scenes[avatar.identity][avatar.lod].clone()),
                ChildOf(entity),
            ))
            .id();
        avatar.wrapper = Some(wrapper);
    }
}

/// Al aparecer el AnimationPlayer de la escena (hueso raíz), arranca idle
/// y walk en bucle (los pesos los pone `drive_animation`) y aplica el
/// tinte clonando los materiales de sus mallas.
#[allow(clippy::too_many_arguments)]
fn configure_players(
    mut commands: Commands,
    state: Res<RocketboxAssets>,
    mut players: Query<(Entity, &mut AnimationPlayer), Without<RocketboxConfigured>>,
    parents: Query<&ChildOf>,
    mut avatars: Query<&mut RocketboxAvatar>,
    children: Query<&Children>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut mesh_mats: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    if !state.ready {
        return;
    }
    // Presupuesto por fotograma: configurar clona los materiales de tinte
    // de cada avatar; en grupo (arranque) eso es un tirón.
    let mut configured = 0;
    for (entity, mut player) in &mut players {
        if configured >= 4 {
            break;
        }
        // Sube por la jerarquía hasta el dueño del avatar.
        let mut cur = entity;
        let owner = loop {
            if avatars.contains(cur) {
                break Some(cur);
            }
            match parents.get(cur) {
                Ok(p) => cur = p.parent(),
                Err(_) => break None,
            }
        };
        let Some(owner) = owner else { continue };
        let Ok(mut avatar) = avatars.get_mut(owner) else { continue };
        if avatar.configured {
            commands.entity(entity).insert(RocketboxConfigured);
            continue;
        }
        avatar.configured = true;
        configured += 1;
        avatar.player_entity = Some(entity);
        let (identity, phase, tint, capsule) = (avatar.identity, avatar.phase, avatar.tint, avatar.capsule_entity);
        commands
            .entity(entity)
            .insert(AnimationGraphHandle(state.graphs[identity].clone()))
            .insert(RocketboxConfigured);
        let moves = state.moves[identity];
        player.play(moves.idle).repeat().set_weight(1.0);
        for node in [Some(moves.walk), moves.run, moves.crouch].into_iter().flatten() {
            player.play(node).repeat().seek_to(phase).set_weight(0.0);
        }
        if let Some(capsule) = capsule {
            commands.entity(capsule).remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>();
        }
        // Tinte: clona cada material de las mallas descendientes.
        if tint != [1.0, 1.0, 1.0] {
            let mut stack = vec![owner];
            while let Some(e) = stack.pop() {
                if let Ok(mut mm) = mesh_mats.get_mut(e)
                    && let Some(mat) = materials.get(&mm.0).cloned()
                {
                    let mut mat = mat;
                    let c = mat.base_color.to_linear();
                    mat.base_color = Color::linear_rgba(c.red * tint[0], c.green * tint[1], c.blue * tint[2], c.alpha);
                    mm.0 = materials.add(mat);
                }
                if let Ok(kids) = children.get(e) {
                    stack.extend(kids.iter());
                }
            }
        }
    }
}

#[derive(Component)]
struct RocketboxConfigured;

fn walk_crowd(time: Res<Time>, routes: Res<CrowdRoutes>, mut peds: Query<(&mut RocketboxPed, &mut Transform, Has<crate::pedestrian::Panic>), (Without<crate::driving::KnockedDown>, Without<crate::pedestrian::Busy>)>) {
    if pose_frozen() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for (mut ped, mut tf, panicked) in &mut peds {
        if ped.bench {
            continue;
        }
        let Some(route) = routes.routes.get(ped.route) else { continue };
        // Con miedo no sigue su ruta (lo llevaría otra vez hacia el peligro);
        // al calmarse vuelve andando por donde se fue.
        if panicked || ped.flee != Vec3::ZERO {
            let (pos, _) = route.pos(ped.seg, ped.dist);
            if !panicked {
                let to = ped.trail.last().copied().unwrap_or(Vec3::ZERO) - ped.flee;
                let step = ped.speed * dt;
                if to.length() <= step {
                    ped.flee += to;
                    ped.trail.pop();
                } else {
                    ped.flee += to.normalize() * step;
                    let target = Quat::from_rotation_y(to.x.atan2(to.z));
                    tf.rotation = tf.rotation.slerp(target, (dt * 6.0).min(1.0));
                }
            }
            tf.translation = pos + ped.flee;
            tf.translation.y += crate::city::ground(tf.translation) - crate::city::ground(pos);
            continue;
        }
        if ped.pause_timer > 0.0 {
            ped.pause_timer -= dt;
            let target = Quat::from_rotation_y(ped.pause_yaw);
            tf.rotation = tf.rotation.slerp(target, (dt * 6.0).min(1.0));
            continue;
        }
        ped.dist += ped.speed * dt;
        loop {
            let l = route.seg_len(ped.seg);
            if ped.dist < l {
                break;
            }
            ped.dist -= l;
            ped.seg = (ped.seg + 1) % route.pts.len();
            // Pausa breve al llegar a marquesina/banco/frente marcado.
            if ped.pauses
                && let Some(&(_, secs, yaw)) = route.pauses.iter().find(|(idx, _, _)| *idx == ped.seg)
            {
                ped.dist = 0.0;
                ped.pause_timer = secs;
                ped.pause_yaw = yaw;
                break;
            }
        }
        let (pos, yaw) = route.pos(ped.seg, ped.dist);
        tf.translation = pos;
        let target = Quat::from_rotation_y(yaw);
        tf.rotation = tf.rotation.slerp(target, (dt * 6.0).min(1.0));
    }
}

/// Mezcla idle/marcha/carrera según la velocidad real del dueño: peso de
/// marcha con smoothstep 0,05–0,55 m/s (parada suave a idle) y ritmo del clip
/// sincronizado a la velocidad (sin patinaje). Sin clip de carrera, marcha a
/// ritmo capado a 2,4× e inclinación. Quien tiene miedo y no huye se agacha:
/// su dueño ya está aplastado para los choques, y aquí se deshace en el
/// modelo, que se encoge doblando las piernas. En el aire (salto del jugador)
/// congela la zancada. La inclinación va en la escena hija.
fn drive_animation(
    time: Res<Time>,
    state: Res<RocketboxAssets>,
    crouch: Option<Res<crate::player::Crouching>>,
    mut avatars: Query<(&GlobalTransform, &mut RocketboxAvatar, Option<&crate::pedestrian::Panic>, Option<&ChildOf>)>,
    feet: Query<&CharacterController>,
    mut players: Query<&mut AnimationPlayer>,
    mut wrappers: Query<&mut Transform>,
) {
    if !state.ready {
        return;
    }
    let dt = time.delta_secs().clamp(0.0001, 0.05);
    for (gt, mut avatar, panic, owner) in &mut avatars {
        // La altura, contada desde el suelo de la calle: subir una cuesta no es saltar.
        let pos = gt.translation() - Vec3::Y * crate::city::ground(gt.translation());
        let (mut speed, mut vy) = (0.0, 0.0);
        if let Some(prev) = avatar.prev_pos {
            let flat = Vec3::new(pos.x - prev.x, 0.0, pos.z - prev.z).length();
            // Teletransporte (reaparición): no contar como velocidad.
            if flat <= 1.0 {
                speed = flat / dt;
                vy = (pos.y - prev.y) / dt;
            }
        }
        avatar.prev_pos = Some(pos);
        if let Some(forced) = avatar.forced_speed {
            speed = forced;
        }
        if avatar.seated {
            (speed, vy, avatar.speed_smooth, avatar.air) = (0.0, 0.0, 0.0, 0.0);
        }
        let k = 1.0 - (-dt * 7.0).exp();
        avatar.speed_smooth += (speed - avatar.speed_smooth) * k;
        // En el aire si sube/cae rápido o está claramente sobre su cota de
        // suelo (en el ápice vy ≈ 0 pero sigue en el aire). Las escaleras
        // de los peatones suben despacio y no disparan esto.
        // Quien lleva un rato sin subir ni bajar está en el suelo, a la cota que
        // sea: recién creado, la primera cota leída es la del origen del mundo.
        avatar.level_s = if vy.abs() < 0.05 { avatar.level_s + dt } else { 0.0 };
        // Del protagonista lo dice la física, que sabe si pisa un peldaño.
        let stands = if avatar.seated { Some(true) } else { owner.and_then(|o| feet.get(o.parent()).ok()).map(on_ground) };
        if avatar.ground_y.is_nan() || stands == Some(true) || avatar.level_s > 0.3 || (vy.abs() < 0.5 && pos.y <= avatar.ground_y + 0.05) {
            avatar.ground_y = pos.y;
        }
        let air_target = f32::from(match stands {
            Some(stands) => !stands && (pos.y - avatar.ground_y).abs() > 0.2,
            None => pos.y > avatar.ground_y + 0.12 && (vy.abs() > 0.8 || pos.y > avatar.ground_y + 0.2),
        });
        avatar.air += (air_target - avatar.air) * (1.0 - (-dt * 10.0).exp());
        // Tumbado o dando vueltas por un golpe: el cuerpo no camina.
        if gt.up().y < 0.6 {
            avatar.air = 0.0;
            avatar.speed_smooth = 0.0;
        }
        let in_air = avatar.air > 0.5;

        let own = &cast().identities[avatar.identity];
        let clip_speed = own.walk_speed * avatar.scale.y;
        let run_speed = own.run_speed.map(|v| v * avatar.scale.y);
        let moves = state.moves[avatar.identity];
        let s = avatar.speed_smooth;
        let running = run_speed.is_some() && !in_air && s > if avatar.run > 0.5 { RUN_UNTIL } else { RUN_FROM };
        let crouching = moves.crouch.is_some()
            && (panic.is_some_and(|panic| panic.crouching())
                || (avatar.player_entity.is_some() && crouch.as_ref().is_some_and(|c| c.on)));
        let soon = 1.0 - (-dt * 9.0).exp();
        avatar.run += (f32::from(running) - avatar.run) * soon;
        avatar.crouch += (f32::from(crouching) - avatar.crouch) * soon;
        let mut walk_w = smoothstep(0.05, 0.55, s);
        if in_air {
            walk_w = 1.0;
        }
        if pose_frozen() {
            walk_w = 1.0;
        }
        let playback = if pose_frozen() {
            0.0
        } else if in_air {
            // Sin clip de salto: piernas en marcha rápida en el aire.
            1.6
        } else {
            (s / clip_speed * avatar.pace).clamp(0.35, MAX_WALK_PLAYBACK)
        };
        if let Some(pe) = avatar.player_entity
            && let Ok(mut player) = players.get_mut(pe)
        {
            // El que baila deja de estar de pie sin más, y entra y sale sin tirones.
            let mut danced = 0.0;
            for (k, dance) in Dance::ALL.into_iter().enumerate() {
                let on = avatar.dance.filter(|(now, _)| *now == dance && moves.dances[k].is_some());
                let goal = f32::from(on.is_some());
                avatar.dancing[k] += (goal - avatar.dancing[k]) * (1.0 - (-dt * 11.0).exp());
                if avatar.dancing[k] < 0.002 {
                    avatar.dancing[k] = 0.0;
                }
                danced += avatar.dancing[k];
                let Some(node) = moves.dances[k] else { continue };
                if avatar.dancing[k] > 0.0 && player.animation_mut(node).is_none() {
                    player.play(node).repeat();
                }
                if let Some(clip) = player.animation_mut(node) {
                    clip.set_weight(avatar.dancing[k]).set_speed(0.0);
                    if let Some((_, at)) = on {
                        // El compás lo lleva el combate: los dos y la música van a una.
                        clip.seek_to(at.rem_euclid(dance.clip().1));
                    }
                }
            }
            let up = (1.0 - avatar.crouch) * (1.0 - danced).max(0.0);
            let run_playback = run_speed.map_or(1.0, |v| (s / v).clamp(0.7, 1.7));
            for (node, weight, speed) in [
                (Some(moves.idle), (1.0 - walk_w) * up, 1.0),
                (Some(moves.walk), walk_w * (1.0 - avatar.run) * up, playback),
                (moves.run, walk_w * avatar.run * up, run_playback),
                (moves.crouch, avatar.crouch, 1.0),
            ] {
                if let Some(clip) = node.and_then(|node| player.animation_mut(node)) {
                    clip.set_weight(weight).set_speed(speed);
                }
            }
        }
        // Inclinación hacia delante en el aire y al correr sin clip propio.
        let hurry = if run_speed.is_some() { 0.0 } else { ((s - 1.6) / 3.4).clamp(0.0, 1.0) };
        let lean = hurry * 0.18 + avatar.air * 0.12;
        let squash = if moves.crouch.is_some() && panic.is_some() && avatar.player_entity.is_none() {
            gt.scale().y.clamp(0.4, 1.0)
        } else {
            1.0
        };
        if let Some(w) = avatar.wrapper
            && let Ok(mut tf) = wrappers.get_mut(w)
        {
            tf.rotation = Quat::from_rotation_y(avatar.yaw_offset) * Quat::from_rotation_x(lean);
            tf.scale.y = avatar.scale.y / squash;
            if moves.lift != 0.0 {
                tf.translation.y = avatar.y_offset + avatar.dancing.iter().sum::<f32>().min(1.0) * moves.lift * avatar.scale.y;
            }
        }
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Intercambia la escena LOD según distancia a cámara (histéresis 2 m).
fn lod_swap(
    mut commands: Commands,
    state: Res<RocketboxAssets>,
    cam: Query<&Transform, With<MainCamera>>,
    mut avatars: Query<(&GlobalTransform, &mut RocketboxAvatar)>,
) {
    if !state.ready || bench_count().is_some() {
        return;
    }
    let Ok(cam_tf) = cam.single() else { return };
    // Presupuesto por fotograma: cada intercambio elimina la escena y
    // reinstancia otra (con sus materiales de tinte); si la cámara cruza
    // un umbral con mucha gente a la vez, se reparte entre fotogramas.
    let mut swapped = 0;
    for (gt, mut avatar) in &mut avatars {
        let d = cam_tf.translation.distance(gt.translation());
        let want = city_proto::data::detail().people.pick(d, Some(avatar.lod as usize)) as _;
        if want != avatar.lod {
            if swapped >= 2 {
                continue;
            }
            swapped += 1;
            if let Some(wrapper) = avatar.wrapper.take() {
                commands.entity(wrapper).despawn();
            }
            avatar.lod = want;
            avatar.configured = false;
            avatar.player_entity = None;
        }
    }
}

#[derive(Default)]
enum BenchPhase {
    #[default]
    Waiting,
    Warmup(u32),
    Measuring { start: f64, samples: Vec<f64> },
    Done,
}

/// Bench OC_ROCKETBOX_BENCH=N: cámara fija al sur de la rejilla, espera a que
/// todos animen, calienta 120 fotogramas, mide 10 s y sale con estadísticas.
#[allow(clippy::too_many_arguments)]
fn bench_drive(
    mut phase: Local<BenchPhase>,
    time: Res<Time<Real>>,
    peds: Query<&RocketboxAvatar, With<RocketboxPed>>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    mut mode: ResMut<crate::player::CameraMode>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    windows: Query<&Window>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(count) = bench_count() else { return };
    if let Ok((mut c, mut tf)) = cam.single_mut() {
        *mode = crate::player::CameraMode::Fly;
        *tf = Transform::from_xyz(375.0, 2.4, 178.0).looking_at(Vec3::new(375.0, 1.1, 163.0), Vec3::Y);
        let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
        (c.yaw, c.pitch) = (yaw, pitch);
    }
    match &mut *phase {
        BenchPhase::Waiting => {
            if peds.iter().count() == count && peds.iter().all(|p| p.configured) {
                *phase = BenchPhase::Warmup(0);
            }
        }
        BenchPhase::Warmup(n) => {
            *n += 1;
            if *n >= 120 {
                *phase = BenchPhase::Measuring { start: time.elapsed_secs_f64(), samples: Vec::with_capacity(4096) };
            }
        }
        BenchPhase::Measuring { start, samples } => {
            samples.push(time.delta_secs_f64() * 1000.0);
            if time.elapsed_secs_f64() - *start >= 10.0 {
                let (w, h) = windows.single().map(|win| (win.physical_width(), win.physical_height())).unwrap_or((0, 0));
                let gpu = adapter.as_ref().map(|a| format!("{} ({:?})", a.name, a.backend)).unwrap_or_else(|| "desconocida".into());
                report_bench(count, samples, w, h, &gpu);
                *phase = BenchPhase::Done;
                exit.write(AppExit::Success);
            }
        }
        BenchPhase::Done => {}
    }
}

fn report_bench(count: usize, samples: &[f64], w: u32, h: u32, gpu: &str) {
    let Some(s) = crate::bench::FrameStats::from_ms(samples) else { return };
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dir = std::path::PathBuf::from("bench");
    let _ = std::fs::create_dir_all(&dir);
    let base = dir.join(format!("rocketbox_{count}_{w}x{h}_{ts}"));
    let csv: String = std::iter::once("frame,ms\n".to_string()).chain(samples.iter().enumerate().map(|(i, ms)| format!("{i},{ms:.4}\n"))).collect();
    let fps = 1000.0 / s.mean_ms;
    let txt = format!(
        "Bench Rocketbox fase 2: {count} peatones LOD0 caminando en rejilla en la plaza (marcha en sitio, mezcla idle/walk, sombras activas, sin vsync)\n\
         GPU: {gpu}\nResolución: {w} × {h}\nIdentidades residentes: {} (texturas KTX2/BC7 compartidas por instancia)\n\
         Fotogramas: {} en 10 s\nMedia: {:.2} ms ({fps:.1} FPS)\np50: {:.2} ms\np99: {:.2} ms\nMáximo: {:.2} ms\nFotogramas > 33.3 ms: {}\n",
        cast().identities.len(), s.frames, s.mean_ms, s.p50_ms, s.p99_ms, s.max_ms, s.over_max
    );
    let _ = std::fs::write(base.with_extension("csv"), csv);
    let _ = std::fs::write(base.with_extension("txt"), &txt);
    println!("{txt}Archivos: {}.csv / .txt", base.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En la ciudad de los puentes, solo el paseo que los cruza de lado va por debajo, y dos veces.
    #[test]
    fn walks_go_over_and_under_the_bridges() {
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/ciudades/prueba_puentes"));
        let city = city_proto::city::City::load(root).unwrap();
        let below: Vec<_> = city.zones[0].crowd.routes.iter().map(|r| under(&city.spans, &r.points.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>())).collect();
        assert_eq!(below.iter().map(Vec::len).collect::<Vec<_>>(), [0, 0, 2]);
        // De (67, 90) hacia el sur, el tablero va de z = 186 a z = 198.
        assert!((below[2][0][0] - 96.0).abs() < 0.05 && (below[2][0][1] - 108.0).abs() < 0.05, "{below:?}");
    }

    #[test]
    fn panicked_crowd_never_walks_past_the_shooter() {
        use crate::pedestrian::{panic_for_tests, Panic};
        let routes = city_routes();
        let (pos, _) = routes[0].pos(0, 0.0);
        // El que dispara está justo en su camino, unos metros más adelante.
        let (threat, _) = routes[0].pos(0, 6.0);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(50)))
            .insert_resource(CrowdRoutes { by_hand: routes.len(), routes })
            .add_message::<crate::wanted::Crime>()
            .add_message::<crate::weapon::Explosion>()
            .add_message::<crate::weapon::ShotFired>();
        panic_for_tests(&mut app);
        app.add_systems(Update, walk_crowd);
        let e = app.world_mut().spawn((RocketboxPed::standing(), Transform::from_translation(pos))).id();
        let far = |app: &App| app.world().get::<Transform>(e).unwrap().translation.distance(threat);
        let mut last = far(&app);
        for i in 0..300 {
            if i % 10 == 0 {
                app.world_mut().write_message(crate::wanted::Crime { kind: crate::wanted::CrimeKind::Shot, pos: threat });
            }
            app.update();
            assert!(far(&app) >= last - 0.02, "se acerca al tiroteo: {last} -> {}", far(&app));
            last = far(&app);
        }
        assert!(last > 35.0, "a {last} m");
        // Calmado, vuelve a su ruta y no se queda perdido.
        for _ in 0..2400 {
            app.update();
        }
        assert!(app.world().get::<Panic>(e).is_none());
        assert_eq!(app.world().get::<RocketboxPed>(e).unwrap().flee, Vec3::ZERO);
    }

    #[test]
    fn walking_officers_are_recognised_by_name() {
        let name = |identity: usize| format!("rocketbox {} #3", cast().identities[identity].id);
        assert!(is_police(&name(police_identity(0))) && is_police(&name(police_identity(1))));
        assert!(!is_police(&name(civilian_identity(0))));
    }

    #[test]
    fn everyone_starts_on_a_walk_that_exists() {
        let routes = city_routes();
        let walkers = city_walkers();
        assert!(!walkers.is_empty());
        for (route, at, _) in walkers {
            let (seg, dist) = routes[route].at(at);
            assert!(routes[route].pos(seg, dist).0.is_finite());
        }
    }

    #[test]
    fn cast_has_neighbours_police_and_player() {
        let cast = cast();
        assert!(cast.civilians >= 20 && cast.police >= 2);
        let mut ids: Vec<&str> = cast.identities.iter().map(|own| own.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), cast.identities.len(), "sin identidades repetidas");
        // Quien anda, anda: ni parado ni corriendo.
        assert!(cast.identities.iter().all(|own| (0.8..1.6).contains(&own.walk_speed)));
        let assets = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        for own in &cast.identities {
            for lod in 0..3 {
                let path = assets.join(own.folder).join(&own.id).join(format!("lod{lod}.glb"));
                assert!(path.exists(), "falta {}", path.display());
            }
        }
    }

    #[test]
    fn player_can_be_anyone() {
        let people = r#"{"identities": [
            {"id": "Vecino_01", "walk_speed": 1.1, "run_speed": 3.0, "trade": null},
            {"id": "Policia_01", "walk_speed": 1.0, "trade": "police"},
            {"id": "Protagonista", "walk_speed": 1.0, "run_speed": 3.1, "belly_m": 0.28, "trade": "player"}
        ]}"#;
        let usual = Cast::new(people, DEFAULT_PLAYER_IDENTITY);
        assert_eq!((usual.civilians, usual.police, usual.player, usual.identities.len()), (1, 1, 2, 3));
        assert_eq!(usual.identities[2].run_speed, Some(3.1));
        assert!((usual.identities[2].paunch - 0.1).abs() < 1e-6 && usual.identities[0].paunch == 0.0);
        let rocketbox = Cast::new(people, "Male_Adult_04");
        assert_eq!((rocketbox.civilians, rocketbox.police, rocketbox.player), (1, 1, 3));
        assert_eq!(rocketbox.identities[3], Identity { id: "Male_Adult_04".into(), folder: "rocketbox", female: false, walk_speed: 1.012, run_speed: None, paunch: 0.0 });
        assert_eq!(Cast::new(people, "Female_Adult_03").identities[3].walk_speed, 1.214);
        assert_eq!(Cast::new(people, "Vecino_01").player, 0);
    }

    #[test]
    fn the_kid_is_nobody_else() {
        // Solo sale en el combate de aura.
        let kid = identity_of(crate::aura::KID).expect("el niño del combate");
        let all = cast();
        assert!(kid >= all.civilians + all.police && kid != all.player);
        assert!((0..500).all(|i| civilian_identity(i) != kid && police_identity(i as u64) != kid));
        let people = include_str!("../../../assets/npcs/manifiesto.json");
        let asked = Cast::new(people, crate::aura::KID);
        assert_eq!(asked.identities[asked.player].id, DEFAULT_PLAYER_IDENTITY);
        assert_eq!(asked.identities.len(), all.identities.len());
        // Y es el único menor del reparto.
        let manifest: serde_json::Value = serde_json::from_str(people).unwrap();
        let minors: Vec<&str> = manifest["identities"].as_array().unwrap().iter().filter(|own| own["age"].as_u64().is_some_and(|age| age < 18)).map(|own| own["id"].as_str().unwrap()).collect();
        assert_eq!(minors, [crate::aura::KID]);
    }

    #[test]
    fn both_fighters_know_every_dance() {
        let manifest: serde_json::Value = serde_json::from_str(include_str!("../../../assets/npcs/manifiesto.json")).unwrap();
        for id in [crate::aura::KID, crate::aura::FURRY] {
            let own = manifest["identities"].as_array().unwrap().iter().find(|own| own["id"] == id).unwrap();
            for dance in Dance::ALL {
                assert!(own["clips"].as_array().unwrap().iter().any(|clip| clip == dance.clip().0), "a {id} le falta {dance:?}");
            }
        }
    }

    #[test]
    fn civilian_assignment_never_repeats_nearby() {
        let count = cast().civilians;
        for i in 0..200 {
            assert!(civilian_identity(i) < count);
            assert_ne!(civilian_identity(i), civilian_identity(i + 1));
            assert_ne!(civilian_identity(i), civilian_identity(i + 2));
        }
        // Ciclo completo: salen todos los vecinos antes de repetir.
        let mut seen: Vec<usize> = (0..count).map(civilian_identity).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..count).collect::<Vec<_>>());
        assert_ne!(police_identity(0), police_identity(1));
        assert!((0..9).all(|n| (count..count + cast().police).contains(&police_identity(n))));
    }

    #[test]
    fn variation_is_subtle_and_deterministic() {
        for i in 0..100u64 {
            let (scale, tint, pace) = variation(i);
            assert!((0.94..=1.06).contains(&scale.y));
            assert!(tint.iter().all(|t| (0.9..=1.06).contains(t)));
            assert!((0.92..=1.08).contains(&pace));
            assert_eq!(variation(i), (scale, tint, pace));
        }
    }
}

#[cfg(test)]
mod route_tests {
    use super::*;

    /// En Palma las rutas no atraviesan lámina/setos del monumento, pabellones,
    /// estación ni boca del Intermodal, y la calzada de la avenida solo se
    /// cruza por los pasos señalizados. Lo que vale para cualquier ciudad lo
    /// mira `city_sim::layout`.
    #[test]
    fn palma_routes_stay_on_pedestrian_ground() {
        if crate::city::current().id != "palma" {
            return;
        }
        let axis = |x: f32| {
            if x < 430.0 {
                166.0 + (x - 256.0) * 20.0 / 174.0
            } else {
                186.0 + (x - 430.0) * 10.0 / 82.0
            }
        };
        for route in city_routes() {
            for seg in 0..route.pts.len() {
                let l = route.seg_len(seg);
                let steps = (l / 0.5).ceil() as usize;
                for k in 0..=steps {
                    let (p, _) = route.pos(seg, l * k as f32 / steps.max(1) as f32);
                    let e = ((p.x - 388.0) / 23.2).powi(2) + ((p.z - 212.0) / 15.2).powi(2);
                    assert!(e > 1.0, "ruta sobre la lámina en ({:.1}, {:.1})", p.x, p.z);
                    if (p.z - axis(p.x)).abs() < 11.0 {
                        assert!(
                            [352.0, 406.0, 462.0].iter().any(|cx| (p.x - cx).abs() < 4.5),
                            "cruce de avenida fuera de paso en ({:.1}, {:.1})",
                            p.x,
                            p.z
                        );
                    }
                    if (p.x - 429.5).abs() < 4.0 && p.z < axis(p.x) {
                        assert!((170.4..174.0).contains(&p.z), "cruce de la calle del parque fuera de paso en ({:.1}, {:.1})", p.x, p.z);
                    }
                    for px in [379.0f32, 399.0, 419.0] {
                        assert!(
                            !((p.x - px).abs() < 5.5 && (p.z - 140.0).abs() < 9.5),
                            "ruta dentro de pabellón en ({:.1}, {:.1})",
                            p.x,
                            p.z
                        );
                    }
                    assert!(
                        !((p.x - 352.0).abs() < 7.0 && (p.z - 64.0).abs() < 36.0),
                        "ruta dentro de la estación en ({:.1}, {:.1})",
                        p.x,
                        p.z
                    );
                    assert!(
                        !((p.x - 402.5).abs() < 13.0 && (p.z - 108.0).abs() < 6.0),
                        "ruta dentro de la boca del Intermodal en ({:.1}, {:.1})",
                        p.x,
                        p.z
                    );
                }
            }
        }
    }
}
