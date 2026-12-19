//! Personajes Rocketbox (Microsoft, MIT): fase 2 de personajes realistas.
//! Sustituye a los peatones MakeHuman en todo el juego: multitud de la
//! Plaça d'Espanya, peatones del distrito generado, policía del sistema de
//! testigos/alerta y jugador. 22 identidades residentes (20 civiles +
//! `Police_Male_01/07`; `Police_Male_05/06` fuera por la gorra de capitán
//! blanco), dentro del presupuesto de 24 identidades /
//! ~216 MB de texturas KTX2/BC7. Variedad por tinte y escala leve por
//! instancia; la identidad se asigna por paso coprimo para no repetir
//! cerca.
//!
//! Animación: mezcla `idle_breathe`/`walk` según la velocidad real del
//! dueño (desplazamiento por fotograma suavizado), con el ritmo del clip
//! sincronizado a esa velocidad. La conversión Rocketbox disponible trae
//! 25 clips y ninguno de correr ni saltar: correr es la marcha acelerada
//! (ritmo ≤ 2,4×) con inclinación hacia delante —a 5 m/s del jugador se
//! nota patinaje, declarado— y el salto marcha rápida en el aire con
//! inclinación, sin clip propio. Giros: el frente visual se suaviza
//! (jugador y peatones), sin corte seco.
//!
//! Assets en `assets/rocketbox/<Id>/lod{0,1,2}.glb` + `tex/*.ktx2` (BC7),
//! generados por `cargo run -p city_tools -- rocketbox` (ver su README).
//! LOD por distancia a cámara: LOD0 < 18 m, LOD1 < 45 m, LOD2 resto.
//!
//! Variables: `OC_ROCKETBOX=0` apaga solo la multitud de la plaza;
//! `OC_ROCKETBOX_POSE=1` congela fase (capturas deterministas);
//! `OC_ROCKETBOX_BENCH=40|100` rejilla en la plaza a 1080p sin vsync con
//! LOD0 forzado, mide 10 s tras calentamiento y sale;
//! `OC_PLAYER_IDENTITY=<Id|índice>` identidad del jugador.

use bevy::gltf::Gltf;
use bevy::prelude::*;
use crate::player::MainCamera;

/// Identidades residentes: (id, velocidad del clip walk en m/s).
/// Velocidades del índice de animaciones Rocketbox (female 1,214; male 1,012).
/// Las 20 primeras son civiles; las 2 últimas, policía.
pub const IDENTITIES: [(&str, f32); 22] = [
    ("Female_Adult_03", 1.214),
    ("Male_Adult_04", 1.012),
    ("Female_Adult_01", 1.214),
    ("Male_Adult_03", 1.012),
    ("Female_Adult_07", 1.214),
    ("Male_Adult_08", 1.012),
    ("Female_Adult_11", 1.214),
    ("Male_Adult_15", 1.012),
    ("Female_Adult_14", 1.214),
    ("Male_Adult_20", 1.012),
    ("Female_Adult_02", 1.214),
    ("Male_Adult_01", 1.012),
    ("Female_Adult_05", 1.214),
    ("Male_Adult_06", 1.012),
    ("Female_Adult_09", 1.214),
    ("Male_Adult_09", 1.012),
    ("Female_Adult_13", 1.214),
    ("Male_Adult_13", 1.012),
    ("Female_Adult_17", 1.214),
    ("Male_Adult_17", 1.012),
    ("Police_Male_01", 1.012),
    ("Police_Male_07", 1.012),
];
pub const CIVILIAN_COUNT: usize = 20;
/// Índices de las identidades de policía en [`IDENTITIES`].
pub const POLICE_IDENTITIES: [usize; 2] = [20, 21];
/// Identidad por defecto del jugador.
pub const DEFAULT_PLAYER_IDENTITY: usize = 1; // Male_Adult_04

/// Identidad civil para la instancia `i`: paso 7 coprimo con 20, así
/// instancias consecutivas nunca comparten identidad ni se repite el
/// ciclo hasta agotar las 20.
pub fn civilian_identity(i: usize) -> usize {
    (i * 7 + 3) % CIVILIAN_COUNT
}

/// Identidad de policía para el agente `n`: alterna las dos variantes.
pub fn police_identity(n: u64) -> usize {
    POLICE_IDENTITIES[(n % 2) as usize]
}

/// Identidad del jugador: `OC_PLAYER_IDENTITY` por nombre exacto o índice.
pub fn player_identity() -> usize {
    match std::env::var("OC_PLAYER_IDENTITY") {
        Ok(v) => IDENTITIES
            .iter()
            .position(|(id, _)| *id == v)
            .or_else(|| v.parse::<usize>().ok().filter(|i| *i < IDENTITIES.len()))
            .unwrap_or(DEFAULT_PLAYER_IDENTITY),
        Err(_) => DEFAULT_PLAYER_IDENTITY,
    }
}

/// Ángulo inicial (grados), sentido e identidad en el anillo peatonal
/// interior del monumento: elipse (388, 212) rx 23,9 / rz 15,9, entre la
/// barandilla de la lámina (23,2/15,2) y el anillo de setos (27,5/18,5).
/// Sentido −1 en el sur camina hacia el este. La pareja de policía va
/// junta al oeste. Female_Adult_03 queda al sur (391, 228) para la
/// captura de cerca.
const LAYOUT: [(usize, f32, f32); 12] = [
    (0, 82.0, -1.0),   // Female_Adult_03
    (1, 35.0, 1.0),    // Male_Adult_04
    (2, 130.0, -1.0),  // Female_Adult_01
    (3, 10.0, 1.0),    // Male_Adult_03
    (4, 160.0, -1.0),  // Female_Adult_07
    (20, 185.0, 1.0),  // Police_Male_01
    (21, 192.0, 1.0),  // Police_Male_07
    (5, 300.0, -1.0),  // Male_Adult_08
    (6, 55.0, 1.0),    // Female_Adult_11
    (7, 230.0, -1.0),  // Male_Adult_15
    (8, 340.0, 1.0),   // Female_Adult_14
    (9, 265.0, -1.0),  // Male_Adult_20
];
const RING_CENTER: (f32, f32) = (388.0, 212.0);
const RING_RADII: (f32, f32) = (23.9, 15.9);

fn ring_pos(angle: f32) -> Vec3 {
    Vec3::new(
        RING_CENTER.0 + RING_RADII.0 * angle.cos(),
        GROUND_Y,
        RING_CENTER.1 + RING_RADII.1 * angle.sin(),
    )
}

fn ring_yaw(angle: f32, dir: f32) -> f32 {
    // Tangente de la elipse; el modelo mira a +Z.
    let d = Vec2::new(-RING_RADII.0 * angle.sin(), RING_RADII.1 * angle.cos()) * dir;
    d.x.atan2(d.y)
}
const GROUND_Y: f32 = 0.01;
const LOD_DIST: [f32; 2] = [18.0, 45.0];
/// Ritmo máximo del clip walk al correr (sin clip de carrera en la fuente).
const MAX_WALK_PLAYBACK: f32 = 2.4;

pub fn bench_count() -> Option<usize> {
    std::env::var("OC_ROCKETBOX_BENCH").ok()?.parse().ok()
}

fn pose_frozen() -> bool {
    std::env::var("OC_ROCKETBOX_POSE").is_ok_and(|v| v == "1")
}

fn plaza_enabled() -> bool {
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

/// Avatar Rocketbox colgado de una entidad dueña que se mueve (peatón del
/// distrito, policía, multitud de la plaza o raíz visual del jugador).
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
}

impl RocketboxAvatar {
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
        }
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

/// Peatón de la multitud de la plaza: recorre el anillo del monumento.
#[derive(Component)]
pub struct RocketboxPed {
    angle: f32,
    dir: f32,
    speed: f32,
    bench: bool,
}

#[derive(Resource, Default)]
struct RocketboxAssets {
    gltfs: Vec<[Handle<Gltf>; 3]>,
    scenes: Vec<[Handle<WorldAsset>; 3]>,
    graphs: Vec<Handle<AnimationGraph>>,
    /// Nodos (idle_breathe, walk) por identidad.
    nodes: Vec<(AnimationNodeIndex, AnimationNodeIndex)>,
    ready: bool,
    plaza_spawned: bool,
}

pub struct RocketboxPlugin;

impl Plugin for RocketboxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RocketboxAssets>()
            .add_systems(Startup, load_assets)
            .add_systems(
                Update,
                (build_assets, spawn_plaza, ensure_scenes, configure_players, walk_crowd, drive_animation, lod_swap, bench_drive).chain(),
            );
    }
}

fn load_assets(mut commands: Commands, assets: Res<AssetServer>) {
    let mut state = RocketboxAssets::default();
    for (id, _) in IDENTITIES {
        let mut row = [Handle::default(), Handle::default(), Handle::default()];
        for (lod, h) in row.iter_mut().enumerate() {
            *h = assets.load(format!("rocketbox/{id}/lod{lod}.glb"));
        }
        state.gltfs.push(row);
    }
    commands.insert_resource(state);
}

/// Cuando los 66 GLB (22 × 3 LOD) están cargados, prepara escenas y grafos.
fn build_assets(
    mut state: ResMut<RocketboxAssets>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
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
        let (graph, nodes) = AnimationGraph::from_clips([named["idle_breathe"].clone(), named["walk"].clone()]);
        state.scenes.push(scenes);
        state.graphs.push(graphs.add(graph));
        state.nodes.push((nodes[0], nodes[1]));
    }
    state.ready = true;
    info!("rocketbox: {} identidades listas", IDENTITIES.len());
}

fn spawn_plaza(mut commands: Commands, mut state: ResMut<RocketboxAssets>) {
    if !state.ready || state.plaza_spawned || !plaza_enabled() {
        return;
    }
    state.plaza_spawned = true;
    let bench = bench_count();
    let count = bench.unwrap_or(LAYOUT.len());
    for i in 0..count {
        let (identity, deg, dir) = match bench {
            Some(_) => (civilian_identity(i), 0.0, 1.0),
            None => LAYOUT[i],
        };
        let seed = 0x5000 + i as u64;
        let (scale, _, pace) = variation(seed);
        let clip_speed = IDENTITIES[identity].1;
        let (pos, yaw, is_bench) = match bench {
            Some(n) => {
                // Rejilla centrada en el paseo (388, 229), mirando al sur
                // (a cámara), marcha en sitio: coste de skinning/animación/
                // dibujo/sombras con LOD0 forzado.
                let cols = (n as f32).sqrt().ceil() as usize;
                let (cx, cz) = (i % cols, i / cols);
                let x = 375.0 + (cx as f32 - (cols - 1) as f32 / 2.0) * 1.5;
                let z = 163.0 + (cz as f32 - (cols - 1) as f32 / 2.0) * 1.7;
                (Vec3::new(x, GROUND_Y, z), 0.0, true)
            }
            None => (ring_pos(deg.to_radians()), ring_yaw(deg.to_radians(), dir), false),
        };
        let mut avatar = RocketboxAvatar::new(identity, seed, 0.0, 0.0);
        if is_bench {
            avatar = avatar.with_forced_speed(clip_speed * scale.y * pace);
        }
        commands.spawn((
            Name::new(format!("rocketbox {} #{i}", IDENTITIES[identity].0)),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            RocketboxPed {
                angle: deg.to_radians(),
                dir,
                speed: clip_speed * scale.y * pace,
                bench: is_bench,
            },
            avatar,
        ));
    }
    info!("rocketbox: {count} peatones en la plaza{}", if bench.is_some() { " (bench)" } else { "" });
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
    for (entity, mut avatar) in &mut avatars {
        if avatar.wrapper.is_some() {
            continue;
        }
        let wrapper = commands
            .spawn((
                Name::new(format!("avatar {}", IDENTITIES[avatar.identity].0)),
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
    for (entity, mut player) in &mut players {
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
        avatar.player_entity = Some(entity);
        let (identity, phase, tint, capsule) = (avatar.identity, avatar.phase, avatar.tint, avatar.capsule_entity);
        commands
            .entity(entity)
            .insert(AnimationGraphHandle(state.graphs[identity].clone()))
            .insert(RocketboxConfigured);
        let (idle_node, walk_node) = state.nodes[identity];
        player.play(idle_node).repeat().set_weight(1.0);
        let walk = player.play(walk_node);
        walk.repeat().seek_to(phase).set_weight(0.0);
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

fn walk_crowd(time: Res<Time>, mut peds: Query<(&mut RocketboxPed, &mut Transform)>) {
    if pose_frozen() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for (mut ped, mut tf) in &mut peds {
        if ped.bench {
            continue;
        }
        // Avance angular según velocidad lineal y radio local de la elipse.
        let local_r = (RING_RADII.0 * ped.angle.sin()).hypot(RING_RADII.1 * ped.angle.cos());
        ped.angle += ped.dir * ped.speed * dt / local_r;
        tf.translation = ring_pos(ped.angle);
        let target = Quat::from_rotation_y(ring_yaw(ped.angle, ped.dir));
        tf.rotation = tf.rotation.slerp(target, (dt * 6.0).min(1.0));
    }
}

/// Mezcla idle/marcha según la velocidad real del dueño: peso de marcha
/// con smoothstep 0,05–0,55 m/s (parada suave a idle) y ritmo del clip
/// sincronizado a la velocidad (sin patinaje a paso normal; al correr,
/// ritmo capado a 2,4× e inclinación). En el aire (salto del jugador)
/// congela la zancada. La inclinación va en la escena hija.
fn drive_animation(
    time: Res<Time>,
    state: Res<RocketboxAssets>,
    mut avatars: Query<(&GlobalTransform, &mut RocketboxAvatar)>,
    mut players: Query<&mut AnimationPlayer>,
    mut wrappers: Query<&mut Transform>,
) {
    if !state.ready {
        return;
    }
    let dt = time.delta_secs().clamp(0.0001, 0.05);
    for (gt, mut avatar) in &mut avatars {
        let pos = gt.translation();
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
        let k = 1.0 - (-dt * 7.0).exp();
        avatar.speed_smooth += (speed - avatar.speed_smooth) * k;
        // En el aire si sube/cae rápido o está claramente sobre su cota de
        // suelo (en el ápice vy ≈ 0 pero sigue en el aire). Las escaleras
        // de los peatones suben despacio y no disparan esto.
        if avatar.ground_y.is_nan() || (vy.abs() < 0.5 && pos.y <= avatar.ground_y + 0.05) {
            avatar.ground_y = pos.y;
        }
        let air_target = if pos.y > avatar.ground_y + 0.12 && (vy.abs() > 0.8 || pos.y > avatar.ground_y + 0.2) { 1.0 } else { 0.0 };
        avatar.air += (air_target - avatar.air) * (1.0 - (-dt * 10.0).exp());
        let in_air = avatar.air > 0.5;

        let clip_speed = IDENTITIES[avatar.identity].1 * avatar.scale.y;
        let s = avatar.speed_smooth;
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
            let (idle_node, walk_node) = state.nodes[avatar.identity];
            if let Some(idle) = player.animation_mut(idle_node) {
                idle.set_weight(1.0 - walk_w);
            }
            if let Some(walk) = player.animation_mut(walk_node) {
                walk.set_weight(walk_w).set_speed(playback);
            }
        }
        // Inclinación hacia delante al correr y en el aire.
        let lean = ((s - 1.6) / 3.4).clamp(0.0, 1.0) * 0.18 + avatar.air * 0.12;
        if let Some(w) = avatar.wrapper
            && let Ok(mut tf) = wrappers.get_mut(w)
        {
            tf.rotation = Quat::from_rotation_y(avatar.yaw_offset) * Quat::from_rotation_x(lean);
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
    for (gt, mut avatar) in &mut avatars {
        let d = cam_tf.translation.distance(gt.translation());
        let want = if d < LOD_DIST[0] - 2.0 {
            0
        } else if d > LOD_DIST[1] + 2.0 {
            2
        } else if d > LOD_DIST[0] + 2.0 && d < LOD_DIST[1] - 2.0 {
            1
        } else {
            avatar.lod
        };
        if want != avatar.lod {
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
        IDENTITIES.len(), s.frames, s.mean_ms, s.p50_ms, s.p99_ms, s.max_ms, s.over_max
    );
    let _ = std::fs::write(base.with_extension("csv"), csv);
    let _ = std::fs::write(base.with_extension("txt"), &txt);
    println!("{txt}Archivos: {}.csv / .txt", base.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_twelve_on_ring() {
        assert_eq!(LAYOUT.len(), 12);
        for (_, deg, dir) in LAYOUT {
            let p = ring_pos(deg.to_radians());
            // Dentro del anillo de setos y fuera de la lámina.
            assert!((360.0..=416.0).contains(&p.x));
            assert!((194.0..=230.0).contains(&p.z));
            assert!(dir == 1.0 || dir == -1.0);
        }
        // Pareja de policía junta, mismo sentido y sin la gorra blanca (06).
        assert_eq!(LAYOUT[5].0, POLICE_IDENTITIES[0]);
        assert_eq!(LAYOUT[6].0, POLICE_IDENTITIES[1]);
        assert_eq!(LAYOUT[5].2, LAYOUT[6].2);
        assert!((LAYOUT[6].1 - LAYOUT[5].1 - 7.0).abs() < 0.01);
        assert!(!IDENTITIES.iter().any(|(id, _)| *id == "Police_Male_05" || *id == "Police_Male_06"));
        // Female_Adult_03 al sur, caminando al este.
        let p = ring_pos(LAYOUT[0].1.to_radians());
        assert!(p.z > 226.0 && ring_yaw(LAYOUT[0].1.to_radians(), LAYOUT[0].2) > 1.0);
    }

    #[test]
    fn resident_selection_within_budget() {
        assert!(IDENTITIES.len() <= 24);
        assert_eq!(CIVILIAN_COUNT + POLICE_IDENTITIES.len(), IDENTITIES.len());
        let mut ids: Vec<&str> = IDENTITIES.iter().map(|(id, _)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), IDENTITIES.len(), "sin identidades repetidas");
    }

    #[test]
    fn civilian_assignment_never_repeats_nearby() {
        for i in 0..200 {
            assert!(civilian_identity(i) < CIVILIAN_COUNT);
            assert_ne!(civilian_identity(i), civilian_identity(i + 1));
            assert_ne!(civilian_identity(i), civilian_identity(i + 2));
        }
        // Ciclo completo: las 20 civiles aparecen en 20 instancias.
        let mut seen: Vec<usize> = (0..CIVILIAN_COUNT).map(civilian_identity).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..CIVILIAN_COUNT).collect::<Vec<_>>());
        assert_ne!(police_identity(0), police_identity(1));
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
