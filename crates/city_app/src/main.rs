//! Open City — vertical slice de la Fase 1 (documento 06 §1).
//! Controles provisionales: WASD/QE mover cámara, flechas girar, Mayús acelerar,
//! B romper forjado P1 del piloto, O abrir/cerrar la puerta de acceso, F5 guardar ChunkDeltaLog,
//! F9 recargar parcela y reproducir log.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::asset::AssetPlugin;
use city_app::parcel::{on_world_instance_ready, spawn_parcel, PILOT_HEIGHT_M};
use city_proto::{decode_delta_log, encode_delta_log, Budgets, ParcelManifest};
use city_sim::{replay_chunk_log, ParcelSim};
use city_stream::{CityStreamPlugin, LoadedParcels, ViewerPos};
use city_types::*;
use std::path::PathBuf;

const PILOT_FOLDER: &str = "d0_0_m01_01";

#[derive(Resource)]
struct SimConfig {
    damaged_hp_ratio: f32,
    max_collapses_per_tick: Option<u32>,
}

#[derive(Resource)]
struct PilotState {
    root: Entity,
    log: ChunkDeltaLog,
    tick: u64,
}

#[derive(Component)]
struct FlyCam;

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin { primary_window: Some(Window { title: "Open City".into(), ..default() }), ..default() })
                .set(AssetPlugin { file_path: assets_dir().to_string_lossy().into_owned(), ..default() }),
        )
        .add_observer(on_world_instance_ready)
        .add_systems(Update, (report_contract, auto_screenshot))
        .add_plugins(PhysicsPlugins::default())
        .add_plugins((CityStreamPlugin, city_physics::CityPhysicsPlugin, city_render::CityRenderPlugin))
        .add_systems(Startup, setup)
        .add_systems(Update, (fly_cam, debug_actions))
        .add_systems(FixedUpdate, sim_tick)
        .run();
}

fn assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn load_pilot() -> ParcelSim {
    let path = assets_dir().join("parcels").join(PILOT_FOLDER).join("manifest.toml");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let m = ParcelManifest::from_toml(&text).expect("manifest.toml");
    ParcelSim::from_manifest(&m, PILOT_FOLDER).expect("edificio piloto válido")
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parcels: ResMut<LoadedParcels>,
) {
    let budgets = Budgets::from_toml(include_str!("../../city_tools/budgets.toml")).expect("budgets.toml");
    commands.insert_resource(SimConfig {
        damaged_hp_ratio: budgets.simulation.damaged_hp_ratio,
        max_collapses_per_tick: budgets.simulation.max_collapses_per_tick,
    });
    city_render::roads::spawn_district_roads(&mut commands, &mut meshes, &mut materials, DistrictCoord::new(0, 0));
    let pilot = load_pilot();
    let root = spawn_parcel(&mut commands, &assets, &pilot, PILOT_HEIGHT_M);
    let log = ChunkDeltaLog::new(pilot.placement.owner_chunk());
    parcels.0.insert(pilot.id, pilot);
    commands.insert_resource(PilotState { root, log, tick: 0 });
    commands.spawn((
        DirectionalLight { illuminance: 10_000.0, shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(50.0, 120.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((FlyCam, Camera3d::default(), Transform::from_xyz(32.0, 8.0, -40.0).looking_at(Vec3::new(32.0, 4.0, 32.0), Vec3::Y)));
}

fn fly_cam(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut viewer: ResMut<ViewerPos>,
    mut q: Query<&mut Transform, With<FlyCam>>,
) {
    let Ok(mut t) = q.single_mut() else { return };
    let dt = time.delta_secs();
    let speed = if keys.pressed(KeyCode::ShiftLeft) { 40.0 } else { 10.0 };
    let mut yaw = 0.0;
    let mut pitch = 0.0;
    if keys.pressed(KeyCode::ArrowLeft) { yaw += 1.5 * dt; }
    if keys.pressed(KeyCode::ArrowRight) { yaw -= 1.5 * dt; }
    if keys.pressed(KeyCode::ArrowUp) { pitch += 1.0 * dt; }
    if keys.pressed(KeyCode::ArrowDown) { pitch -= 1.0 * dt; }
    t.rotate_y(yaw);
    t.rotate_local_x(pitch);
    let fwd = t.forward().as_vec3();
    let right = t.right().as_vec3();
    let mut v = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) { v += fwd; }
    if keys.pressed(KeyCode::KeyS) { v -= fwd; }
    if keys.pressed(KeyCode::KeyD) { v += right; }
    if keys.pressed(KeyCode::KeyA) { v -= right; }
    if keys.pressed(KeyCode::KeyE) { v += Vec3::Y; }
    if keys.pressed(KeyCode::KeyQ) { v -= Vec3::Y; }
    t.translation += v.normalize_or_zero() * speed * dt;
    viewer.0 = [t.translation.x as f64, t.translation.y as f64, t.translation.z as f64];
}

fn sim_tick(cfg: Res<SimConfig>, mut parcels: ResMut<LoadedParcels>, mut st: ResMut<PilotState>) {
    st.tick += 1;
    for p in parcels.0.values_mut() {
        p.graph.resolve_cascades(cfg.max_collapses_per_tick);
    }
}

fn save_path(chunk: ChunkCoord) -> PathBuf {
    PathBuf::from("saves").join(format!("chunk_{}_{}.ocdl", chunk.x, chunk.z))
}

fn debug_actions(
    keys: Res<ButtonInput<KeyCode>>,
    cfg: Res<SimConfig>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut parcels: ResMut<LoadedParcels>,
    mut st: ResMut<PilotState>,
) {
    if keys.just_pressed(KeyCode::KeyB) {
        let Some(p) = parcels.0.values_mut().next() else { return };
        let delta = WorldDelta::WallBreached { parcel_id: p.id, node_id: StructuralNodeId(100), impulse: [0.0, -1.0, 0.0] };
        if p.apply(&delta, cfg.damaged_hp_ratio).is_ok() {
            let (tick, hash) = (st.tick, p.structural_hash);
            st.log.push(tick, DeltaOrigin::Local, delta, hash).expect("huella coherente");
            info!("WallBreached nodo 100 registrado (tick {tick})");
        }
    }
    if keys.just_pressed(KeyCode::KeyO) {
        let Some(p) = parcels.0.values_mut().next() else { return };
        let open = !p.doors.get(&1).copied().unwrap_or(false);
        let delta = WorldDelta::DoorStateChanged { parcel_id: p.id, portal_uid: 1, is_open: open };
        if p.apply(&delta, cfg.damaged_hp_ratio).is_ok() {
            let (tick, hash) = (st.tick, p.structural_hash);
            st.log.push(tick, DeltaOrigin::Local, delta, hash).expect("huella coherente");
            info!("DoorStateChanged portal 1 → {}", if open { "abierta" } else { "cerrada" });
        }
    }
    if keys.just_pressed(KeyCode::F5) {
        st.log.revision += 1;
        let path = save_path(st.log.chunk);
        std::fs::create_dir_all(path.parent().unwrap()).ok();
        match encode_delta_log(&st.log).map(|b| std::fs::write(&path, b)) {
            Ok(Ok(())) => info!("ChunkDeltaLog guardado en {}", path.display()),
            e => error!("no se pudo guardar {}: {e:?}", path.display()),
        }
    }
    if keys.just_pressed(KeyCode::F9) {
        let path = save_path(st.log.chunk);
        let log = match std::fs::read(&path).map(|b| decode_delta_log(&b)) {
            Ok(Ok(l)) => l,
            e => return error!("no se pudo cargar {}: {e:?}", path.display()),
        };
        commands.entity(st.root).despawn();
        let fresh = load_pilot();
        parcels.0.clear();
        parcels.0.insert(fresh.id, fresh);
        let report = replay_chunk_log(&log, &mut parcels.0, cfg.damaged_hp_ratio);
        for (p, reason, n) in &report.discarded {
            warn!("ChunkDeltaLog: {n} registros descartados de la parcela {p:?}: {reason:?}");
        }
        info!("recarga: {} deltas aplicados, {} colapsos en cascada", report.applied, report.cascade_collapses.len());
        let p = parcels.0.values().next().unwrap();
        st.root = spawn_parcel(&mut commands, &assets, p, PILOT_HEIGHT_M);
        st.log = log;
    }
}

/// Registro único del etiquetado del contrato (comprobación de arranque).
fn report_contract(
    mut done: Local<bool>,
    tagged: Query<(), With<city_stream::LayerTagged>>,
    meshes: Query<&city_stream::StructMesh>,
    cols: Query<(), (With<city_stream::StructCollider>, With<avian3d::prelude::Collider>)>,
    rooms: Query<(), With<city_stream::RoomVolume>>,
) {
    if *done || tagged.iter().count() < city_stream::ParcelLayer::ALL.len() {
        return;
    }
    if cols.is_empty() {
        return; // Avian crea los colisionadores un frame después
    }
    *done = true;
    info!(
        "contrato: {} mallas struct, {} colisionadores Avian struct, {} volúmenes de habitación",
        meshes.iter().count(),
        cols.iter().count(),
        rooms.iter().count()
    );
}

/// Captura de comprobación: `OC_SCREENSHOT=<ruta.png>` guarda la imagen de la ventana tras 240 frames
/// y cierra. `OC_CAM="x,y,z;tx,ty,tz"` fija la cámara antes de capturar.
fn auto_screenshot(
    mut frame: Local<u32>,
    mut commands: Commands,
    mut cam: Query<&mut Transform, With<FlyCam>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(path) = std::env::var("OC_SCREENSHOT") else { return };
    *frame += 1;
    if *frame == 1
        && let Ok(spec) = std::env::var("OC_CAM")
        && let Some((p, t)) = spec.split_once(';')
    {
        let v = |s: &str| {
            let n: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (n.len() == 3).then(|| Vec3::new(n[0], n[1], n[2]))
        };
        if let (Some(p), Some(t), Ok(mut tf)) = (v(p), v(t), cam.single_mut()) {
            *tf = Transform::from_translation(p).looking_at(t, Vec3::Y);
        }
    }
    if *frame == 240 {
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if *frame == 300 {
        exit.write(AppExit::Success);
    }
}
