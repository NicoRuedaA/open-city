//! El cuerpo de la gente: sus modelos y cómo se mueven. Los usan el protagonista y cualquiera de la calle.
//!
//! El modelo se elige por la distancia a la cámara. La animación mezcla estar quieto, andar, correr y agacharse
//! según la velocidad de verdad de quien lo lleva, así que basta con mover a su dueño.

use crate::player::MainCamera;
use bevy::gltf::Gltf;
use bevy::prelude::*;
use city_physics::character::{on_ground, CharacterController};

/// Modelos y movimientos de todas las identidades, cuando han acabado de cargar.
#[derive(Resource, Default)]
pub struct Figures {
    /// Los tres modelos de cada identidad. Los de quien está en reserva no se cargan hasta que alguien los pide.
    gltfs: Vec<Option<[Handle<Gltf>; 3]>>,
    built: Vec<Option<Built>>,
    /// Están todos los que no van en reserva.
    pub ready: bool,
}

/// Lo que hace falta para poner a una identidad.
struct Built {
    scenes: [Handle<WorldAsset>; 3],
    graph: Handle<AnimationGraph>,
    moves: Moves,
}

impl Figures {
    /// El grafo de una identidad y su modelo de cerca, si ya está cargada.
    pub(crate) fn built(&self, identity: usize) -> Option<(&Handle<AnimationGraph>, &Handle<Gltf>)> {
        Some((&self.built[identity].as_ref()?.graph, &self.gltfs[identity].as_ref()?[0]))
    }
}

/// Los modelos están puestos y aún no se mueven. Quien mueva a alguien va entre [`FiguresPlaced`] y [`FiguresMoved`].
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FiguresPlaced;
/// La animación sigue a cada dueño.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FiguresMoved;
/// Todo lo que hacen las figuras en un fotograma.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FiguresSet;

/// Quien trae los bailes; el protagonista los toma prestados.
pub const KID: &str = "Chaval_67";

pub struct FiguresPlugin;

impl Plugin for FiguresPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::moves::plugin)
            .init_resource::<Figures>()
            .configure_sets(Update, FiguresSet.run_if(crate::game::not_paused))
            .add_systems(Startup, load_assets)
            .add_systems(Update, match_hair)
            .add_systems(
                Update,
                (build_assets, (ensure_scenes, configure_players).chain().in_set(FiguresPlaced), (crate::moves::prepare, drive_animation, crate::moves::move_faces, lod_swap).chain().in_set(FiguresMoved)).chain().in_set(FiguresSet),
            );
    }
}

/// Alguien que puede salir en el juego.
#[derive(Debug, PartialEq)]
pub struct Identity {
    pub id: String,
    /// Carpeta de `assets` donde están sus archivos.
    pub folder: &'static str,
    /// Velocidad del clip walk (m/s).
    pub walk_speed: f32,
    /// Velocidad del clip run (m/s); los avatares de Rocketbox no lo traen.
    pub run_speed: Option<f32>,
    /// Lo que la barriga sobresale de la de un cuerpo corriente (m).
    pub paunch: f32,
    pub female: bool,
    pub police: bool,
    /// Nombre del uniforme que lleva, si lleva alguno. Lo pone quien hace a la gente: aquí no hay lista.
    pub uniform: Option<String>,
    /// Está en `assets`, pero nadie la usa todavía: no sale por la calle ni se carga al empezar.
    pub reserve: bool,
}

/// Todas las identidades que se cargan: vecinos, policías, quien solo sale en el
/// combate de aura (`crate::aura`), el protagonista y, si el jugador pide un avatar de Rocketbox, ese al final.
pub struct Cast {
    pub identities: Vec<Identity>,
    pub civilians: usize,
    pub police: usize,
    pub player: usize,
}

impl Cast {
    /// `people` es `assets/npcs/manifiesto.json`, con los vecinos delante,
    /// después la policía, el niño del combate de aura y el protagonista. Al final, los que llevan
    /// `"reserve": true`. A quien se le quita entra en su grupo, esté donde esté en la lista.
    pub fn new(people: &str, player: &str) -> Self {
        let manifest: serde_json::Value = serde_json::from_str(people).expect("assets/npcs/manifiesto.json");
        let list = manifest["identities"].as_array().expect("identidades en el manifiesto");
        let reserve = |person: &serde_json::Value| person["reserve"] == true;
        let mut list: Vec<&serde_json::Value> = list.iter().collect();
        list.sort_by_key(|person| match person["trade"].as_str() {
            _ if reserve(person) => 3,
            Some("police") => 1,
            Some("show" | "player") => 2,
            _ => 0,
        });
        let mut identities: Vec<Identity> = list
            .iter()
            .map(|person| Identity {
                id: person["id"].as_str().expect("id").to_owned(),
                folder: "npcs",
                walk_speed: person["walk_speed"].as_f64().expect("walk_speed") as f32,
                run_speed: person["run_speed"].as_f64().map(|v| v as f32),
                female: person["sex"] == "female",
                paunch: (person["belly_m"].as_f64().unwrap_or(0.0) as f32 - USUAL_BELLY).max(0.0),
                police: person["trade"] == "police",
                uniform: person["uniform"].as_str().map(str::to_owned),
                reserve: reserve(person),
            })
            .collect();
        let active = || list.iter().filter(|person| !reserve(person));
        let police = active().filter(|person| person["trade"] == "police").count();
        let civilians = active().filter(|person| !["police", "player", "show"].iter().any(|trade| person["trade"] == *trade)).count();
        // El niño solo sale en el combate de aura.
        let show = list.iter().any(|person| person["trade"] == "show" && person["id"] == player);
        let player = if show { DEFAULT_PLAYER_IDENTITY } else { player };
        let player = identities.iter().position(|own| own.id == player).unwrap_or_else(|| {
            let walk_speed = ROCKETBOX_WALK.iter().find(|(start, _)| player.starts_with(start)).unwrap().1;
            identities.push(Identity { female: player.starts_with("Female"), id: player.to_owned(), folder: "rocketbox", walk_speed, run_speed: None, paunch: 0.0, police: false, uniform: None, reserve: false });
            identities.len() - 1
        });
        Self { identities, civilians, police, player }
    }

    /// El policía al que le toca salir en el turno `n`, de los que llevan ese uniforme; también los que
    /// están en reserva. Si no se pide ninguno o no lo lleva nadie, de los que ya están en el juego.
    pub fn officer(&self, n: u64, uniform: Option<&str>) -> usize {
        let dressed = || (0..self.identities.len()).filter(|&k| self.identities[k].police && uniform.is_some() && self.identities[k].uniform.as_deref() == uniform);
        match dressed().count() as u64 {
            0 => self.civilians + (n % self.police as u64) as usize,
            count => dressed().nth((n % count) as usize).unwrap(),
        }
    }
}

/// Identidad por defecto del jugador.
pub const DEFAULT_PLAYER_IDENTITY: &str = "Protagonista";

/// Velocidades de los avatares de Rocketbox, que también puede llevar el jugador.
pub const ROCKETBOX_WALK: [(&str, f32); 2] = [("Female", 1.214), ("", 1.012)];

/// Salto entre instancias seguidas; no puede dividir al número de vecinos.
pub const CIVILIAN_STEP: usize = 11;

/// Hasta dónde sale por delante un cuerpo corriente (m): las armas están
/// colocadas para él.
pub const USUAL_BELLY: f32 = 0.18;

/// Quién hay en `assets/npcs`. Se lee al arrancar: cambiar de gente no pide compilar nada.
fn people() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/npcs/manifiesto.json");
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("falta la gente del juego, {path}: {e}"))
}

pub fn cast() -> &'static Cast {
    static CAST: std::sync::LazyLock<Cast> = std::sync::LazyLock::new(|| {
        // Lo que venga de fuera es un nombre de carpeta y nada más.
        let player = std::env::var("OC_PLAYER_IDENTITY").ok();
        let player = player.filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        Cast::new(&people(), player.as_deref().unwrap_or(DEFAULT_PLAYER_IDENTITY))
    });
    &CAST
}

/// Identidad civil para la instancia `i`: con un paso coprimo con el número de
/// vecinos, las instancias consecutivas nunca comparten identidad ni se repite
/// el ciclo hasta agotarlos.
pub fn civilian_identity(i: usize) -> usize {
    (i * CIVILIAN_STEP + 3) % cast().civilians
}

/// Identidad de policía para el agente `n` ([`Cast::officer`]): van saliendo todos por turno.
pub fn police_identity(n: u64, uniform: Option<&str>) -> usize {
    cast().officer(n, uniform)
}

/// Si el nombre de alguien que pasea es el de un policía.
pub fn is_police(name: &str) -> bool {
    cast().identities.iter().any(|own| own.police && name.contains(&own.id))
}

/// Identidad de quien se llama `id`.
pub fn identity_of(id: &str) -> Option<usize> {
    cast().identities.iter().position(|own| own.id == id)
}

/// Identidad del jugador: `OC_PLAYER_IDENTITY` o la de siempre.
pub fn player_identity() -> usize {
    cast().player
}

/// Ritmo máximo del clip walk, para quien corre sin tener clip de carrera.
pub const MAX_WALK_PLAYBACK: f32 = 2.4;

/// Velocidades (m/s) a las que rompe a correr y a las que vuelve a andar.
pub const RUN_FROM: f32 = 2.1;

pub const RUN_UNTIL: f32 = 1.7;

pub fn bench_count() -> Option<usize> {
    // Cacheado: se consulta cada fotograma (lod_swap, bench_drive) y el
    // entorno no cambia en caliente.
    static CACHED: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *CACHED.get_or_init(|| std::env::var("OC_ROCKETBOX_BENCH").ok()?.parse().ok())
}

pub fn pose_frozen() -> bool {
    static CACHED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHED.get_or_init(|| std::env::var("OC_ROCKETBOX_POSE").is_ok_and(|v| v == "1"))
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
    pub identity: usize,
    pub tint: [f32; 3],
    pub scale: Vec3,
    pub pace: f32,
    pub phase: f32,
    pub y_offset: f32,
    pub yaw_offset: f32,
    /// Velocidad impuesta (bench: marcha en sitio); si no, la real.
    pub forced_speed: Option<f32>,
    /// Entidad cuya cápsula provisional se retira al configurar (jugador).
    pub capsule_entity: Option<Entity>,
    pub lod: usize,
    pub wrapper: Option<Entity>,
    pub player_entity: Option<Entity>,
    pub configured: bool,
    pub prev_pos: Option<Vec3>,
    pub speed_smooth: f32,
    pub ground_y: f32,
    pub air: f32,
    /// Cuánto está corriendo y cuánto agachado (0 a 1).
    pub run: f32,
    pub crouch: f32,
    /// Tiempo sin subir ni bajar (s).
    pub level_s: f32,
    /// Qué baila y por qué segundo va, si está en el combate de aura.
    pub dance: Option<(Dance, f32)>,
    /// Cuánto hay ya de cada baile en la postura (0 a 1).
    pub dancing: [f32; Dance::ALL.len()],
    /// Va sentado en un coche: no anda aunque se mueva (`crate::seat`).
    pub seated: bool,
    /// Lo que hace de la biblioteca de movimientos, si hace algo (`crate::moves`).
    pub action: Option<crate::moves::Action>,
    /// Cuánto hay en la postura de cada movimiento que entra o sale (0 a 1).
    pub(crate) acting: Vec<(AnimationNodeIndex, f32)>,
    /// Los gestos de la cara.
    pub face: crate::moves::Face,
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
            action: None,
            acting: Vec::new(),
            face: crate::moves::Face::default(),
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

/// Clips de una identidad dentro de su grafo.
#[derive(Clone, Copy)]
pub struct Moves {
    pub idle: AnimationNodeIndex,
    pub walk: AnimationNodeIndex,
    pub run: Option<AnimationNodeIndex>,
    pub crouch: Option<AnimationNodeIndex>,
    pub dances: [Option<AnimationNodeIndex>; Dance::ALL.len()],
    /// Lo que hay que subir el cuerpo al bailar, si los bailes son de alguien más bajo (m).
    pub lift: f32,
}

/// Las tiras de pelo se ven por las dos caras, pero con la misma luz que el
/// casco: sin esto, la cara de atrás invierte la normal y sale negra.
pub fn match_hair(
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

pub fn load_assets(mut commands: Commands, assets: Res<AssetServer>) {
    let cast = cast();
    let load = |(k, own): (usize, &Identity)| (!own.reserve || k == cast.player).then(|| models(&assets, own));
    commands.insert_resource(Figures {
        gltfs: cast.identities.iter().enumerate().map(load).collect(),
        built: cast.identities.iter().map(|_| None).collect(),
        ready: false,
    });
}

fn models(assets: &AssetServer, own: &Identity) -> [Handle<Gltf>; 3] {
    [0, 1, 2].map(|lod| assets.load(format!("{}/{}/lod{lod}.glb", own.folder, own.id)))
}

/// Altura de la cadera de un modelo (m), en su propia escala.
pub fn hip(model: &Gltf, nodes: &Assets<bevy::gltf::GltfNode>) -> f32 {
    model.named_nodes.get("Bip01 Pelvis").and_then(|n| nodes.get(n)).map_or(0.0, |n| n.transform.translation.y)
}

/// Prepara escenas y grafos según van estando los modelos (3 LOD por identidad): primero, todos los de siempre a
/// la vez; después, los de reserva que alguien haya pedido.
pub fn build_assets(
    mut state: ResMut<Figures>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    nodes: Res<Assets<bevy::gltf::GltfNode>>,
) {
    let waiting = |state: &Figures, k: usize| state.built[k].is_none() && state.gltfs[k].is_some();
    if !(0..state.gltfs.len()).any(|k| waiting(&state, k)) {
        return;
    }
    let loaded = |row: &[Handle<Gltf>; 3]| row.iter().all(|h| gltfs.contains(h));
    if !state.ready && !state.gltfs.iter().flatten().all(loaded) {
        return;
    }
    for ri in 0..state.gltfs.len() {
        if !waiting(&state, ri) {
            continue;
        }
        let row = state.gltfs[ri].clone().unwrap();
        if !loaded(&row) {
            continue;
        }
        let scenes = row.each_ref().map(|h| gltfs.get(h).unwrap().scenes[0].clone());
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
            && let Some(kid) = identity_of(KID).filter(|kid| *kid != ri && cast().identities[ri].folder == cast().identities[*kid].folder)
            && let Some(kid) = state.gltfs[kid].as_ref().and_then(|row| gltfs.get(&row[0]))
            && moves.dances.iter().all(Option::is_none)
        {
            moves.dances = Dance::ALL.map(|dance| kid.named_animations.get(dance.clip().0).map(|clip| graph.add_clip(clip.clone(), 1.0, root)));
            moves.lift = hip(gltfs.get(&row[0]).unwrap(), &nodes) - hip(kid, &nodes);
        }
        state.built[ri] = Some(Built { scenes, graph: graphs.add(graph), moves });
        if state.ready {
            info!("gente: {} deja la reserva", cast().identities[ri].id);
        }
    }
    if !state.ready {
        state.ready = true;
        info!("gente: {} identidades listas", state.built.iter().flatten().count());
    }
}

/// Crea la escena hija de cada avatar que aún no la tiene (recién creado o
/// tras un cambio de LOD), con su escala/tinte/orientación de instancia.
pub fn ensure_scenes(
    mut commands: Commands,
    mut state: ResMut<Figures>,
    assets: Res<AssetServer>,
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
        let identity = avatar.identity;
        let Some(body) = &state.built[identity] else {
            // Estaba en reserva: se pide ahora y aparece en cuanto llegue.
            if state.gltfs[identity].is_none() {
                state.gltfs[identity] = Some(models(&assets, &cast().identities[identity]));
            }
            continue;
        };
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
                WorldAssetRoot(body.scenes[avatar.lod].clone()),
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
pub fn configure_players(
    mut commands: Commands,
    state: Res<Figures>,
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
        let Some(body) = &state.built[avatar.identity] else { continue };
        avatar.configured = true;
        crate::moves::forget_face(&mut avatar);
        configured += 1;
        avatar.player_entity = Some(entity);
        let (phase, tint, capsule) = (avatar.phase, avatar.tint, avatar.capsule_entity);
        commands
            .entity(entity)
            .insert(AnimationGraphHandle(body.graph.clone()))
            .insert(RocketboxConfigured);
        let moves = body.moves;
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
pub struct RocketboxConfigured;

/// Mezcla idle/marcha/carrera según la velocidad real del dueño: peso de
/// marcha con smoothstep 0,05–0,55 m/s (parada suave a idle) y ritmo del clip
/// sincronizado a la velocidad (sin patinaje). Sin clip de carrera, marcha a
/// ritmo capado a 2,4× e inclinación. Quien tiene miedo y no huye se agacha:
/// su dueño ya está aplastado para los choques, y aquí se deshace en el
/// modelo, que se encoge doblando las piernas. En el aire (salto del jugador)
/// congela la zancada. La inclinación va en la escena hija.
pub fn drive_animation(
    time: Res<Time>,
    (state, library): (Res<Figures>, Res<crate::moves::MoveLibrary>),
    crouch: Option<Res<crate::player::Crouching>>,
    mut avatars: Query<(&GlobalTransform, &mut RocketboxAvatar, Option<&crate::persons::Panic>, Option<&ChildOf>)>,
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
        let pos = gt.translation() - Vec3::Y * crate::ground::ground(gt.translation());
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
        let Some(moves) = state.built[avatar.identity].as_ref().map(|body| body.moves) else { continue };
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
            // Y quien hace algo de la biblioteca deja lo demás.
            let free = crate::moves::act(&mut avatar, &mut player, &library, dt);
            let up = (1.0 - avatar.crouch) * (1.0 - danced).max(0.0) * free;
            let run_playback = run_speed.map_or(1.0, |v| (s / v).clamp(0.7, 1.7));
            for (node, weight, speed) in [
                (Some(moves.idle), (1.0 - walk_w) * up, 1.0),
                (Some(moves.walk), walk_w * (1.0 - avatar.run) * up, playback),
                (moves.run, walk_w * avatar.run * up, run_playback),
                (moves.crouch, avatar.crouch * free, 1.0),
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

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Intercambia la escena LOD según distancia a cámara (histéresis 2 m).
pub fn lod_swap(
    mut commands: Commands,
    state: Res<Figures>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_officers_are_recognised_by_name() {
        let name = |identity: usize| format!("rocketbox {} #3", cast().identities[identity].id);
        assert!(is_police(&name(police_identity(0, None))) && is_police(&name(police_identity(1, None))));
        assert!(!is_police(&name(civilian_identity(0))));
    }

    #[test]
    fn cast_has_neighbours_police_and_player() {
        let cast = cast();
        assert!(cast.civilians > 0 && cast.police > 0);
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
        assert_eq!(rocketbox.identities[3], Identity { id: "Male_Adult_04".into(), folder: "rocketbox", female: false, walk_speed: 1.012, run_speed: None, paunch: 0.0, police: false, uniform: None, reserve: false });
        assert_eq!(Cast::new(people, "Female_Adult_03").identities[3].walk_speed, 1.214);
        assert_eq!(Cast::new(people, "Vecino_01").player, 0);
    }

    #[test]
    fn reserves_stay_out_until_someone_asks() {
        let people = r#"{"identities": [
            {"id": "Policia_01", "walk_speed": 1.0, "trade": "police"},
            {"id": "GEO_Cosme", "walk_speed": 1.0, "trade": "police", "reserve": true},
            {"id": "Protagonista", "walk_speed": 1.0, "trade": "player"},
            {"id": "Vecina_Maribel", "walk_speed": 1.1, "trade": null, "reserve": true},
            {"id": "Vecino_01", "walk_speed": 1.1, "trade": null}
        ]}"#;
        let ids = |cast: &Cast| cast.identities.iter().map(|own| own.id.clone()).collect::<Vec<_>>();
        let cast = Cast::new(people, DEFAULT_PLAYER_IDENTITY);
        assert_eq!((cast.civilians, cast.police, cast.player), (1, 1, 2));
        assert_eq!(ids(&cast), ["Vecino_01", "Policia_01", "Protagonista", "GEO_Cosme", "Vecina_Maribel"]);
        // Sin la marca, entra en su grupo.
        let cast = Cast::new(&people.replace(r#""police", "reserve": true"#, r#""police""#), DEFAULT_PLAYER_IDENTITY);
        assert_eq!((cast.civilians, cast.police, cast.player), (1, 2, 3));
        assert_eq!(ids(&cast)[2], "GEO_Cosme");
    }

    #[test]
    fn officers_come_out_in_the_uniform_that_is_asked_for() {
        let people = r#"{"identities": [
            {"id": "Vecino_01", "walk_speed": 1.1, "trade": null},
            {"id": "Policia_01", "walk_speed": 1.0, "trade": "police", "uniform": "azul"},
            {"id": "Policia_02", "walk_speed": 1.0, "trade": "police"},
            {"id": "Protagonista", "walk_speed": 1.0, "trade": "player"},
            {"id": "Vera", "walk_speed": 1.0, "trade": "police", "uniform": "verde", "reserve": true},
            {"id": "Bruno", "walk_speed": 1.0, "trade": "police", "uniform": "verde", "reserve": true},
            {"id": "Pilar", "walk_speed": 1.0, "trade": "military", "uniform": "caqui", "reserve": true}
        ]}"#;
        let cast = Cast::new(people, DEFAULT_PLAYER_IDENTITY);
        let out = |uniform| (0..3).map(|n| cast.identities[cast.officer(n, uniform)].id.as_str()).collect::<Vec<_>>();
        let usual = ["Policia_01", "Policia_02", "Policia_01"];
        assert_eq!(out(None), usual);
        assert_eq!(out(Some("azul")), ["Policia_01"; 3]);
        assert_eq!(out(Some("verde")), ["Vera", "Bruno", "Vera"], "se traen de la reserva");
        // Con gente de otra versión puede faltar: siguen saliendo policías. Y un militar no lo es.
        assert_eq!(out(Some("morado")), usual);
        assert_eq!(out(Some("caqui")), usual);
    }

    #[test]
    fn faces_name_every_gesture_alike() {
        let assets = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        let keys: Vec<&str> = crate::moves::Gesture::ALL.iter().map(|own| own.key()).collect();
        for own in cast().identities.iter().filter(|own| own.folder == "npcs") {
            let bytes = std::fs::read(assets.join("npcs").join(&own.id).join("lod0.glb")).unwrap();
            if !bytes.starts_with(b"glTF") {
                return; // Sin descargar de Git LFS.
            }
            let end = 20 + u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            let json: serde_json::Value = serde_json::from_slice(&bytes[20..end]).unwrap();
            // Quien no la tiene, no gesticula.
            let Some(face) = json["meshes"].as_array().unwrap().iter().find(|mesh| mesh["name"] == "cara") else { continue };
            assert_eq!(face["extras"]["targetNames"], serde_json::json!(keys), "{}", own.id);
        }
    }

    #[test]
    fn the_kid_is_nobody_else() {
        // Solo sale en el combate de aura.
        let kid = identity_of(KID).expect("el niño del combate");
        let all = cast();
        assert!(kid >= all.civilians + all.police && kid != all.player);
        assert!((0..500).all(|i| civilian_identity(i) != kid && police_identity(i as u64, None) != kid));
        let people = people();
        let asked = Cast::new(&people, KID);
        assert_eq!(asked.identities[asked.player].id, DEFAULT_PLAYER_IDENTITY);
        assert_eq!(asked.identities.len(), all.identities.len());
        // Y es el único menor del reparto.
        let manifest: serde_json::Value = serde_json::from_str(&people).unwrap();
        let minors: Vec<&str> = manifest["identities"].as_array().unwrap().iter().filter(|own| own["age"].as_u64().is_some_and(|age| age < 18)).map(|own| own["id"].as_str().unwrap()).collect();
        assert_eq!(minors, [KID]);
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
        assert_ne!(police_identity(0, None), police_identity(1, None));
        assert!((0..9).all(|n| (count..count + cast().police).contains(&police_identity(n, None))));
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
