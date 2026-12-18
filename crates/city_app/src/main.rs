//! Open City — vertical slice de la Fase 1 (documento 06 §1).
//! Controles: clic captura el ratón (Esc lo libera); WASD andar, Mayús correr, Espacio saltar,
//! E abrir/cerrar puerta cercana, F subir/bajar del coche (W/S, A/D, Espacio freno), ratón orbitar. V alterna la cámara libre de depuración
//! (WASD, Q/E bajar/subir). B romper forjado P1 del piloto, F5 guardar ChunkDeltaLog, F9 recargar.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::asset::AssetPlugin;
use city_app::parcel::{on_world_instance_ready, spawn_parcel, PILOT_HEIGHT_M};
use city_app::player::{CameraMode, MainCamera, Notice, PlayerPlugin, ToggleDoor};
use city_physics::character::{spawn_player, CharacterPlugin, CharacterSchemeConfig};
use city_proto::{decode_delta_log, encode_delta_log, Budgets, ParcelManifest};
use city_sim::{replay_chunk_log, ParcelSim};
use city_stream::{CityStreamPlugin, LoadedParcels};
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

/// Pies del jugador al empezar: acera frente a la puerta del piloto (portal 1 en z = 20).
const PLAYER_START: Vec3 = Vec3::new(32.0, 0.15, 14.0);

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
        .add_plugins((CharacterPlugin, city_physics::vehicle::VehiclePlugin, PlayerPlugin))
        .add_systems(Startup, setup)
        .add_systems(Update, (debug_actions, apply_door_requests))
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
    mut char_configs: ResMut<Assets<CharacterSchemeConfig>>,
) {
    let budgets = Budgets::from_toml(include_str!("../../city_tools/budgets.toml")).expect("budgets.toml");
    commands.insert_resource(SimConfig {
        damaged_hp_ratio: budgets.simulation.damaged_hp_ratio,
        max_collapses_per_tick: budgets.simulation.max_collapses_per_tick,
    });
    let raised = city_render::roads::spawn_district_roads(&mut commands, &mut meshes, &mut materials, DistrictCoord::new(0, 0));
    // Suelo a cota 0 y aceras elevadas como cuerpos estáticos.
    commands.spawn((Name::new("ground"), RigidBody::Static, Collider::half_space(Vec3::Y), Transform::default()));
    for (c, size) in raised {
        commands.spawn((RigidBody::Static, Collider::cuboid(size.x, size.y, size.z), Transform::from_translation(c)));
    }
    // Vehículo en la calzada de la calle norte (z 3..13), orientado hacia +X, junto a la acera.
    let car = city_physics::vehicle::spawn_vehicle(
        &mut commands,
        Transform::from_xyz(26.0, 1.0, 11.0).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
    );
    {
        use city_physics::vehicle::{CHASSIS_SIZE_M, WHEEL_ANCHORS, WHEEL_RADIUS_M};
        let body = materials.add(StandardMaterial { base_color: Color::srgb(0.7, 0.12, 0.1), ..default() });
        let tyre = materials.add(StandardMaterial { base_color: Color::srgb(0.05, 0.05, 0.05), ..default() });
        let wheel = meshes.add(Cylinder::new(WHEEL_RADIUS_M, 0.25));
        commands.entity(car).insert((Mesh3d(meshes.add(Cuboid::from_size(CHASSIS_SIZE_M))), MeshMaterial3d(body)));
        for a in WHEEL_ANCHORS {
            // Rueda dibujada en su posición de reposo (compresión estática 0,1 m); sin animación.
            commands.spawn((
                Mesh3d(wheel.clone()),
                MeshMaterial3d(tyre.clone()),
                Transform::from_translation(a + Vec3::new(0.0, -0.2, 0.0)).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                ChildOf(car),
            ));
        }
    }
    let player = spawn_player(&mut commands, &mut char_configs, PLAYER_START);
    // Representación provisional: cápsula de las mismas dimensiones que el colisionador.
    use city_physics::character::{CAPSULE_RADIUS_M, CAPSULE_SEGMENT_M};
    commands.entity(player).insert((
        Mesh3d(meshes.add(Capsule3d::new(CAPSULE_RADIUS_M, CAPSULE_SEGMENT_M))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.1, 0.55, 0.6), ..default() })),
    ));
    let pilot = load_pilot();
    let root = spawn_parcel(&mut commands, &assets, &pilot, PILOT_HEIGHT_M);
    let log = ChunkDeltaLog::new(pilot.placement.owner_chunk());
    parcels.0.insert(pilot.id, pilot);
    commands.insert_resource(PilotState { root, log, tick: 0 });
    commands.spawn((
        DirectionalLight { illuminance: 10_000.0, shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(50.0, 120.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // yaw = π: la cámara mira hacia +Z (la fachada del piloto).
    commands.spawn((MainCamera { yaw: std::f32::consts::PI, pitch: -0.2 }, Camera3d::default(), Transform::default()));
}

fn sim_tick(cfg: Res<SimConfig>, mut parcels: ResMut<LoadedParcels>, mut st: ResMut<PilotState>) {
    st.tick += 1;
    for p in parcels.0.values_mut() {
        p.graph.resolve_cascades(cfg.max_collapses_per_tick);
    }
}

/// `ToggleDoor` (tecla E) → `WorldDelta::DoorStateChanged` registrado en el `ChunkDeltaLog`.
fn apply_door_requests(
    mut reqs: MessageReader<ToggleDoor>,
    cfg: Res<SimConfig>,
    mut parcels: ResMut<LoadedParcels>,
    mut st: ResMut<PilotState>,
    mut notice: MessageWriter<Notice>,
) {
    for r in reqs.read() {
        let Some(p) = parcels.0.get_mut(&r.parcel) else { continue };
        let open = !p.doors.get(&r.uid).copied().unwrap_or(false);
        let delta = WorldDelta::DoorStateChanged { parcel_id: p.id, portal_uid: r.uid, is_open: open };
        if p.apply(&delta, cfg.damaged_hp_ratio).is_ok() {
            let (tick, hash) = (st.tick, p.structural_hash);
            st.log.push(tick, DeltaOrigin::Local, delta, hash).expect("huella coherente");
            notice.write(Notice(format!("Puerta {} {}", r.uid, if open { "abierta" } else { "cerrada" })));
        }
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
    mut notice: MessageWriter<Notice>,
) {
    if keys.just_pressed(KeyCode::KeyB) {
        let Some(p) = parcels.0.values_mut().next() else { return };
        let delta = WorldDelta::WallBreached { parcel_id: p.id, node_id: StructuralNodeId(100), impulse: [0.0, -1.0, 0.0] };
        if p.apply(&delta, cfg.damaged_hp_ratio).is_ok() {
            let (tick, hash) = (st.tick, p.structural_hash);
            st.log.push(tick, DeltaOrigin::Local, delta, hash).expect("huella coherente");
            notice.write(Notice(format!("Forjado de la planta 1 roto (tick {tick})")));
        }
    }
    if keys.just_pressed(KeyCode::F5) {
        st.log.revision += 1;
        let path = save_path(st.log.chunk);
        std::fs::create_dir_all(path.parent().unwrap()).ok();
        match encode_delta_log(&st.log).map(|b| std::fs::write(&path, b)) {
            Ok(Ok(())) => {
                notice.write(Notice(format!("Partida guardada: {} cambios en {}", st.log.records.len(), path.display())));
            }
            e => {
                notice.write(Notice(format!("No se pudo guardar {}: {e:?}", path.display())));
            }
        }
    }
    if keys.just_pressed(KeyCode::F9) {
        let path = save_path(st.log.chunk);
        let log = match std::fs::read(&path).map(|b| decode_delta_log(&b)) {
            Ok(Ok(l)) => l,
            e => {
                notice.write(Notice(format!("No se pudo cargar {}: {e:?}", path.display())));
                return;
            }
        };
        commands.entity(st.root).despawn();
        let fresh = load_pilot();
        parcels.0.clear();
        parcels.0.insert(fresh.id, fresh);
        let report = replay_chunk_log(&log, &mut parcels.0, cfg.damaged_hp_ratio);
        for (p, reason, n) in &report.discarded {
            warn!("ChunkDeltaLog: {n} registros descartados de la parcela {p:?}: {reason:?}");
        }
        notice.write(Notice(format!(
            "Partida cargada: {} cambios aplicados, {} colapsos en cascada",
            report.applied,
            report.cascade_collapses.len()
        )));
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
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    mut mode: ResMut<CameraMode>,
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
        if let (Some(p), Some(t), Ok((mut c, mut tf))) = (v(p), v(t), cam.single_mut()) {
            *mode = CameraMode::Fly;
            *tf = Transform::from_translation(p).looking_at(t, Vec3::Y);
            let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
            (c.yaw, c.pitch) = (yaw, pitch);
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
