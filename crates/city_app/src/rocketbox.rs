//! Peatones Rocketbox (Microsoft, MIT) en la Plaça d'Espanya: fase 1 de
//! personajes realistas. 12 identidades (10 adultos + 2 policías) caminando
//! por el anillo peatonal del monumento con el clip `walk` compartido, tinte leve
//! y escala de huesos por instancia. Conviven con los peatones MakeHuman del
//! distrito 0, que no se retiran hasta el OK de Nico a las capturas.
//!
//! Assets en `assets/rocketbox/<Id>/lod{0,1,2}.glb` + `tex/*.ktx2` (BC7),
//! generados por `cargo run -p city_tools -- rocketbox` (ver su README).
//! LOD por distancia a cámara: LOD0 < 18 m, LOD1 < 45 m, LOD2 resto.
//!
//! Variables: `OC_ROCKETBOX=0` apaga la multitud; `OC_ROCKETBOX_POSE=1`
//! congela posiciones y fase (capturas deterministas);
//! `OC_ROCKETBOX_BENCH=40|100` rejilla en la plaza a 1080p sin vsync con
//! LOD0 forzado, mide 10 s tras calentamiento y sale.

use bevy::gltf::Gltf;
use bevy::prelude::*;
use crate::player::MainCamera;

/// Identidades de la plaza: (id, velocidad del clip walk en m/s).
/// Velocidades del índice de animaciones Rocketbox (female 1,214; male 1,012).
pub const IDENTITIES: [(&str, f32); 12] = [
    ("Female_Adult_03", 1.214),
    ("Male_Adult_04", 1.012),
    ("Female_Adult_01", 1.214),
    ("Male_Adult_03", 1.012),
    ("Female_Adult_07", 1.214),
    ("Police_Male_05", 1.012),
    ("Police_Male_06", 1.012),
    ("Male_Adult_08", 1.012),
    ("Female_Adult_11", 1.214),
    ("Male_Adult_15", 1.012),
    ("Female_Adult_14", 1.214),
    ("Male_Adult_20", 1.012),
];

/// Ángulo inicial (grados) y sentido en el anillo peatonal interior del
/// monumento: elipse (388, 212) rx 23,9 / rz 15,9, entre la barandilla de la
/// lámina (23,2/15,2) y el anillo de setos (27,5/18,5). Sentido −1 en el sur
/// camina hacia el este. La pareja de policía va junta al oeste.
/// Female_Adult_03 queda al sur (391, 228) para la captura de cerca.
const LAYOUT: [(f32, f32); 12] = [
    (82.0, -1.0),
    (35.0, 1.0),
    (130.0, -1.0),
    (10.0, 1.0),
    (160.0, -1.0),
    (185.0, 1.0),
    (192.0, 1.0),
    (300.0, -1.0),
    (55.0, 1.0),
    (230.0, -1.0),
    (340.0, 1.0),
    (265.0, -1.0),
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

pub fn bench_count() -> Option<usize> {
    std::env::var("OC_ROCKETBOX_BENCH").ok()?.parse().ok()
}

fn pose_frozen() -> bool {
    std::env::var("OC_ROCKETBOX_POSE").is_ok_and(|v| v == "1")
}

/// Variación determinista por instancia: (escala xyz, tinte rgb, ritmo).
fn variation(i: usize) -> (Vec3, [f32; 3], f32) {
    // SplitMix64 con semilla por índice: sin depender del orden de spawn.
    let mut s = 0x9E37_79B9_7F4A_7C15u64 ^ (i as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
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

#[derive(Component)]
pub struct RocketboxPed {
    identity: usize,
    angle: f32,
    dir: f32,
    speed: f32,
    pace: f32,
    phase: f32,
    tint: [f32; 3],
    lod: usize,
    scene_child: Option<Entity>,
    configured: bool,
    bench: bool,
}

#[derive(Resource, Default)]
struct RocketboxAssets {
    gltfs: Vec<[Handle<Gltf>; 3]>,
    scenes: Vec<[Handle<WorldAsset>; 3]>,
    graphs: Vec<Handle<AnimationGraph>>,
    walk_nodes: Vec<AnimationNodeIndex>,
    ready: bool,
    spawned: bool,
}

pub struct RocketboxPlugin;

impl Plugin for RocketboxPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("OC_ROCKETBOX").is_ok_and(|v| v == "0") && bench_count().is_none() {
            return;
        }
        app.init_resource::<RocketboxAssets>()
            .add_systems(Startup, load_assets)
            .add_systems(Update, (build_assets, spawn_crowd, configure_players, walk_crowd, lod_swap, bench_drive).chain());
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

/// Cuando los 36 GLB (12 × 3 LOD) están cargados, prepara escenas y grafos.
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
        // Grafo compartido por identidad desde el clip walk del LOD0; los
        // AnimationTargetId casan por nombre de hueso en los tres LOD.
        let clip = gltfs.get(&row[0]).unwrap().named_animations["walk"].clone();
        let (graph, node) = AnimationGraph::from_clip(clip);
        state.scenes.push(scenes);
        state.graphs.push(graphs.add(graph));
        state.walk_nodes.push(node);
    }
    state.ready = true;
    info!("rocketbox: {} identidades listas", IDENTITIES.len());
}

fn spawn_crowd(mut commands: Commands, mut state: ResMut<RocketboxAssets>) {
    if !state.ready || state.spawned {
        return;
    }
    state.spawned = true;
    let bench = bench_count();
    let count = bench.unwrap_or(IDENTITIES.len());
    for i in 0..count {
        let identity = i % IDENTITIES.len();
        let (scale, tint, pace) = variation(i);
        let clip_speed = IDENTITIES[identity].1;
        let (pos, dir, is_bench) = match bench {
            Some(n) => {
                // Rejilla centrada en el paseo (388, 229), mirando al sur
                // (a cámara), marcha en sitio: coste de skinning/animación/
                // dibujo/sombras con LOD0 forzado.
                let cols = (n as f32).sqrt().ceil() as usize;
                let (cx, cz) = (i % cols, i / cols);
                let x = 375.0 + (cx as f32 - (cols - 1) as f32 / 2.0) * 1.5;
                let z = 163.0 + (cz as f32 - (cols - 1) as f32 / 2.0) * 1.7;
                (Vec3::new(x, GROUND_Y, z), 1.0, true)
            }
            None => {
                let (deg, dir) = LAYOUT[i];
                (ring_pos(deg.to_radians()), dir, false)
            }
        };
        let yaw = if is_bench { 0.0 } else { ring_yaw(LAYOUT[i].0.to_radians(), dir) };
        let child = commands.spawn_empty().id();
        let ped = commands
            .spawn((
                Name::new(format!("rocketbox {} #{i}", IDENTITIES[identity].0)),
                Transform::from_translation(pos)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(scale),
                Visibility::default(),
                RocketboxPed {
                    identity,
                    angle: if is_bench { 0.0 } else { LAYOUT[i].0.to_radians() },
                    dir,
                    speed: clip_speed * scale.y * pace,
                    pace,
                    phase: (i as f32 * 0.37) % 1.2,
                    tint,
                    lod: 0,
                    scene_child: Some(child),
                    configured: false,
                    bench: is_bench,
                },
            ))
            .id();
        commands
            .entity(child)
            .insert((WorldAssetRoot(state.scenes[identity][0].clone()), ChildOf(ped)));
    }
    info!("rocketbox: {count} peatones en la plaza{}", if bench.is_some() { " (bench)" } else { "" });
}

/// Al aparecer el AnimationPlayer de la escena (hueso raíz), arranca el clip
/// walk en bucle con fase/ritmo de la instancia y aplica el tinte clonando
/// los materiales de sus mallas.
#[allow(clippy::too_many_arguments)]
fn configure_players(
    mut commands: Commands,
    state: Res<RocketboxAssets>,
    mut players: Query<(Entity, &mut AnimationPlayer), Without<RocketboxConfigured>>,
    parents: Query<&ChildOf>,
    mut peds: Query<&mut RocketboxPed>,
    children: Query<&Children>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut mesh_mats: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    if !state.ready {
        return;
    }
    for (entity, mut player) in &mut players {
        // Sube por la jerarquía hasta el peatón dueño de la escena.
        let mut cur = entity;
        let ped_entity = loop {
            if peds.contains(cur) {
                break Some(cur);
            }
            match parents.get(cur) {
                Ok(p) => cur = p.parent(),
                Err(_) => break None,
            }
        };
        let Some(ped_entity) = ped_entity else { continue };
        let Ok(mut ped) = peds.get_mut(ped_entity) else { continue };
        if ped.configured {
            commands.entity(entity).insert(RocketboxConfigured);
            continue;
        }
        ped.configured = true;
        let (identity, phase, pace, tint) = (ped.identity, ped.phase, ped.pace, ped.tint);
        commands
            .entity(entity)
            .insert(AnimationGraphHandle(state.graphs[identity].clone()))
            .insert(RocketboxConfigured);
        let active = player.play(state.walk_nodes[identity]);
        active.repeat().seek_to(phase).set_speed(if pose_frozen() { 0.0 } else { pace });
        // Tinte: clona cada material de las mallas descendientes.
        let mut stack = vec![ped_entity];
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

/// Intercambia la escena LOD según distancia a cámara (histéresis 2 m).
fn lod_swap(
    mut commands: Commands,
    state: Res<RocketboxAssets>,
    cam: Query<&Transform, With<MainCamera>>,
    mut peds: Query<(Entity, &mut RocketboxPed, &Transform)>,
) {
    if !state.ready || bench_count().is_some() {
        return;
    }
    let Ok(cam_tf) = cam.single() else { return };
    for (entity, mut ped, tf) in &mut peds {
        let d = cam_tf.translation.distance(tf.translation);
        let want = if d < LOD_DIST[0] - 2.0 {
            0
        } else if d > LOD_DIST[1] + 2.0 {
            2
        } else if d > LOD_DIST[0] + 2.0 && d < LOD_DIST[1] - 2.0 {
            1
        } else {
            ped.lod
        };
        if want != ped.lod {
            if let Some(child) = ped.scene_child.take() {
                commands.entity(child).despawn();
            }
            let child = commands
                .spawn((WorldAssetRoot(state.scenes[ped.identity][want].clone()), ChildOf(entity)))
                .id();
            ped.scene_child = Some(child);
            ped.lod = want;
            ped.configured = false;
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
    peds: Query<&RocketboxPed>,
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
        "Bench Rocketbox fase 1: {count} peatones LOD0 caminando en rejilla en la plaza (marcha en sitio, sombras activas, sin vsync)\n\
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
        assert_eq!(IDENTITIES.len(), 12);
        assert_eq!(LAYOUT.len(), 12);
        for (deg, dir) in LAYOUT {
            let p = ring_pos(deg.to_radians());
            // Dentro del anillo de setos y fuera de la lámina.
            assert!((360.0..=416.0).contains(&p.x));
            assert!((194.0..=230.0).contains(&p.z));
            assert!(dir == 1.0 || dir == -1.0);
        }
        // Pareja de policía junta y en el mismo sentido.
        assert_eq!(LAYOUT[5].1, LAYOUT[6].1);
        assert!((LAYOUT[6].0 - LAYOUT[5].0 - 7.0).abs() < 0.01);
        // Female_Adult_03 al sur, caminando al este.
        let p = ring_pos(LAYOUT[0].0.to_radians());
        assert!(p.z > 226.0 && ring_yaw(LAYOUT[0].0.to_radians(), LAYOUT[0].1) > 1.0);
    }

    #[test]
    fn variation_is_subtle_and_deterministic() {
        for i in 0..100 {
            let (scale, tint, pace) = variation(i);
            assert!((0.94..=1.06).contains(&scale.y));
            assert!(tint.iter().all(|t| (0.9..=1.06).contains(t)));
            assert!((0.92..=1.08).contains(&pace));
            assert_eq!(variation(i), (scale, tint, pace));
        }
    }
}
