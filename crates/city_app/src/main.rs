//! Open City — vertical slice de la Fase 1 (documento 06 §1).
//! Controles: clic captura el ratón (Esc lo libera); WASD/flechas andar, Mayús correr, Espacio saltar, rueda zoom,
//! E abrir/cerrar puerta cercana, F subir/bajar del coche (W/S, A/D, Espacio freno de mano, Mayús nitro, C cámara lenta, G cambia la conducción), ratón orbitar,
//! 1/2/3 cambiar de arma de prueba (lanzamisiles/rifle/pistola), clic derecho/R apuntar, clic izquierdo disparar, T recargar. V alterna la cámara libre de depuración
//! (WASD, Q/E bajar/subir). M silenciar, +/− volumen. Esc/P pausa con menú (continuar/guardar/cargar/salir), F5 guardar partida
//! (jugador en saves/partida.json + daño de edificios en el ChunkSave), F9 cargar. B romper forjado P1 del piloto.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::asset::AssetPlugin;
use city_app::parcel::{apply_streaming, build_catalog, load_parcel_sim, on_world_instance_ready, spawn_parcel_from, AssetsRoot, ParcelRoots};
use city_app::player::{CameraMode, MainCamera, Notice, PlayerPlugin, ToggleDoor};
use city_physics::character::{spawn_player, CharacterPlugin, CharacterSchemeConfig};
use city_proto::{decode_chunk_save, encode_chunk_save, Budgets, ChunkSave};
use city_sim::replay_chunk_log;
use city_stream::{CityStreamPlugin, LoadedParcels};
use city_types::*;
use std::path::PathBuf;


#[derive(Resource)]
struct SimConfig {
    damaged_hp_ratio: f32,
    max_collapses_per_tick: Option<u32>,
}

#[derive(Resource)]
struct PilotState {
    log: ChunkDeltaLog,
    tick: u64,
}

/// Brillo medio del cielo (cd/m²), acorde con el sol de `setup`: la sombra
/// recibe alrededor de un quinto de la luz que hay al sol.
const SKY_LUMINANCE: f32 = 720.0;

/// Arranque por defecto: Plaça d'Espanya importada (distrito 1), al sur del
/// monumento a Jaume I (388, 212) mirando al norte, con la plaza, les Avingudes
/// y los pabellones al fondo (docs/PLAN_IMPORTAR_MAPA.md). El antiguo punto de
/// Porta Pintada (312, 150) quedó dentro de la parcela del frente sur tras la
/// 2ª iteración de la planta: se abría contra una fachada.
const PLAYER_START: Vec3 = Vec3::new(376.0, 0.15, 240.0);

/// Arranque antiguo: acera frente a la puerta del piloto procedural (distrito 0).
/// Solo se usa si se pide expresamente (`OC_START="32,14"`) o en modo bench
/// (`OC_BENCH=1`), cuyo recorrido mide la entrada al piloto.
const PILOT_START: Vec3 = Vec3::new(32.0, 0.15, 14.0);

/// `OC_START="x,z"` mueve el arranque (p. ej. `OC_START="32,14"` vuelve a la
/// parcela piloto antigua). Sin variable se arranca en la plaza, salvo en bench.
fn player_start() -> Vec3 {
    if city_app::diag::prueba_activa() {
        return city_app::diag::INICIO_PRUEBA;
    }
    // El bench Rocketbox mide en la plaza: arranque de plaza, no del piloto.
    let bench = city_app::bench::bench_enabled() && city_app::rocketbox::bench_count().is_none();
    parse_start(std::env::var("OC_START").ok().as_deref(), bench)
}

fn parse_start(spec: Option<&str>, bench: bool) -> Vec3 {
    if let Some(spec) = spec {
        let v: Vec<f32> = spec.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if v.len() == 2 {
            return Vec3::new(v[0], 0.15, v[1]);
        }
    }
    if bench { PILOT_START } else { PLAYER_START }
}

#[cfg(test)]
mod start_tests {
    use super::*;

    #[test]
    fn default_start_is_the_plaza() {
        assert_eq!(parse_start(None, false), Vec3::new(376.0, 0.15, 240.0));
        assert_eq!(parse_start(Some("basura"), false), PLAYER_START);
        // Distrito 1: x entre 256 y 512.
        assert!((256.0..512.0).contains(&PLAYER_START.x));
    }

    #[test]
    fn oc_start_overrides_and_bench_keeps_the_pilot() {
        assert_eq!(parse_start(Some("32,14"), false), PILOT_START);
        assert_eq!(parse_start(None, true), PILOT_START);
        assert_eq!(parse_start(Some("376,240"), true), PLAYER_START);
    }
}

fn main() {
    let rb_bench = city_app::rocketbox::bench_count().is_some();
    let bench = city_app::bench::bench_enabled() && !rb_bench;
    let screenshot = std::env::var("OC_SCREENSHOT").is_ok();
    let perf = city_app::bench::perf_enabled();
    let prueba = city_app::diag::prueba_activa();
    let window = if bench || rb_bench || screenshot || prueba {
        let (w, h) = city_app::bench::bench_resolution();
        Window {
            title: format!("Open City — medición {w} × {h}"),
            resolution: bevy::window::WindowResolution::new(w, h).with_scale_factor_override(1.0),
            resizable: false,
            // Capturas de fondo: nunca una ventana encima del escritorio.
            visible: !(screenshot || prueba),
            // Sin vsync solo midiendo; la captura conserva el modo normal.
            // `OC_NO_VSYNC=1`: bench de la demo de destrucción (weapon.rs).
            present_mode: if std::env::var_os("OC_NO_VSYNC").is_some() {
                bevy::window::PresentMode::AutoNoVsync
            } else if screenshot && !bench && !rb_bench {
                bevy::window::PresentMode::AutoVsync
            } else {
                bevy::window::PresentMode::AutoNoVsync
            },
            ..default()
        }
    } else {
        // Juego normal; `OC_NO_VSYNC=1` (tools/rendimiento.sh) quita el vsync
        // para ver el coste real jugando, sin cambiar resolución ni ventana.
        Window {
            title: "Open City".into(),
            present_mode: if std::env::var_os("OC_NO_VSYNC").is_some() {
                bevy::window::PresentMode::AutoNoVsync
            } else {
                bevy::window::PresentMode::AutoVsync
            },
            ..default()
        }
    };
    let mut app = App::new();
    // Anti-espiral de tirones: con el max_delta por defecto (250 ms), un
    // fotograma malo de ~144 ms se recupera ejecutando ~9 pasos fijos
    // (física Avian + Tnua + tráfico + sim) en el fotograma siguiente, que
    // sale aún peor. Con 50 ms son como mucho 3-4 pasos: bajo un tirón
    // mayor el juego va un instante a cámara lenta en vez de encadenar
    // fotogramas malos. A ritmo normal (<= 50 ms/fotograma) no cambia nada.
    app.insert_resource(Time::<Virtual>::from_max_delta(std::time::Duration::from_millis(50)));
    app
        .add_plugins((
            DefaultPlugins
                .set(WindowPlugin { primary_window: Some(window), ..default() })
                .set(log_plugin())
                .set(AssetPlugin { file_path: assets_dir().to_string_lossy().into_owned(), ..default() }),
            city_app::hud::spanish_font,
        ))
        .add_observer(on_world_instance_ready)
        .add_systems(Update, (report_contract, auto_screenshot))
        .add_plugins(PhysicsPlugins::default())
        .add_plugins((CityStreamPlugin, city_physics::CityPhysicsPlugin, city_render::CityRenderPlugin))
        .add_plugins((CharacterPlugin, city_physics::vehicle::VehiclePlugin, PlayerPlugin, city_app::weapon::WeaponPlugin, city_app::sound::SoundPlugin::default(), city_app::radio::RadioPlugin))
        .add_systems(Startup, setup)
        .insert_resource(AssetsRoot(assets_dir()))
        .insert_resource(build_catalog(&assets_dir()))
        .init_resource::<ParcelRoots>()
        .add_message::<city_app::witness::DeltaEvent>()
        .add_message::<city_app::hud::SaveGameRequest>()
        .add_message::<city_app::hud::LoadGameRequest>()
        // Crime también en bench Rocketbox, que salta WantedPlugin pero
        // conserva arma y jugador escribiendo delitos.
        .add_message::<city_app::wanted::Crime>()
        .add_systems(Update, (debug_actions, apply_door_requests, apply_explosions.after(city_app::weapon::ExplosionSet), apply_bullets.after(city_app::weapon::ExplosionSet), apply_streaming, city_app::parcel::despawn_retired))
        .add_systems(FixedUpdate, sim_tick);
    if perf {
        // Rendimiento jugable (tools/rendimiento.sh): overlay + log de la
        // sesión libre; el juego arranca normal, sin rutas ni demos.
        app.add_plugins(city_app::bench::PerfPlugin);
    }
    if bench {
        app.add_plugins(city_app::bench::BenchPlugin);
    } else if rb_bench {
        // Solo Rocketbox: la medición no mezcla peatones del distrito ni tráfico.
        app.add_plugins(city_app::rocketbox::RocketboxPlugin);
    } else {
        app.add_plugins((city_app::pedestrian::PedestrianPlugin, city_app::witness::WitnessPlugin, city_app::police::PolicePlugin, (city_app::traffic::TrafficPlugin, city_app::train::TrainPlugin, city_app::dents::DentsPlugin), city_app::rocketbox::RocketboxPlugin, (city_app::driving::DrivingPlugin, city_app::boost::BoostPlugin, city_app::crash::CrashPlugin, city_app::ragdoll::RagdollPlugin), city_app::blast::BlastPlugin, city_app::people::PeoplePlugin, city_app::furniture::FurniturePlugin, city_app::wanted::WantedPlugin, city_app::hud::HudPlugin, city_app::diag::DiagPlugin, city_app::shake::ShakePlugin, city_app::config::DestructionPlugin));
    }
    app.run();
}

/// Registro normal; con `--features perfil` añade el perfilador por sistema.
fn log_plugin() -> bevy::log::LogPlugin {
    bevy::log::LogPlugin {
        #[cfg(feature = "perfil")]
        custom_layer: |_| Some(Box::new(city_app::perfil::Perfilador)),
        ..default()
    }
}

fn assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}


fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
    mut char_configs: ResMut<Assets<CharacterSchemeConfig>>,
) {
    let budgets = Budgets::from_toml(include_str!("../../city_tools/budgets.toml")).expect("budgets.toml");
    commands.insert_resource(SimConfig {
        damaged_hp_ratio: budgets.simulation.damaged_hp_ratio,
        max_collapses_per_tick: budgets.simulation.max_collapses_per_tick,
    });
    // Testigos: solo si los dos radios están aprobados en budgets.toml (decisión 2.34).
    if let (Some(sight_m), Some(hearing_m)) = (budgets.simulation.witness_sight_radius_m, budgets.simulation.witness_hearing_radius_m) {
        commands.insert_resource(city_app::witness::WitnessConfig(city_sim::witness::PerceptionRadii { sight_m, hearing_m }));
    }
    // Distrito 0 (procedural) y distrito 1 (importado, Plaça d'Espanya: docs/PLAN_IMPORTAR_MAPA.md).
    let mut raised = city_render::roads::spawn_district_roads(&mut commands, &mut meshes, &mut materials, &assets, DistrictCoord::new(0, 0));
    raised.extend(city_render::roads::spawn_district_roads(&mut commands, &mut meshes, &mut materials, &assets, DistrictCoord::new(1, 0)));
    // Suelo a cota 0 y aceras elevadas como cuerpos estáticos.
    commands.spawn(city_physics::ground());
    for (c, size, rot) in raised {
        commands.spawn((RigidBody::Static, Collider::cuboid(size.x, size.y, size.z), Transform::from_translation(c).with_rotation(rot)));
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
        commands.entity(car).insert((
            Mesh3d(meshes.add(Cuboid::from_size(CHASSIS_SIZE_M))),
            MeshMaterial3d(body.clone()),
            city_app::driving::VehicleDamage::default(),
        ));
        // Cabina retrasada (capó delante, en −Z) y faros delanteros: indican el morro.
        let glass = materials.add(StandardMaterial { base_color: Color::srgb(0.15, 0.2, 0.25), ..default() });
        let light = materials.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(4.0, 4.0, 3.0), ..default() });
        commands.spawn((Mesh3d(meshes.add(Cuboid::new(1.6, 0.5, 2.0))), MeshMaterial3d(glass), Transform::from_xyz(0.0, 0.55, 0.4), ChildOf(car)));
        for x in [-0.6, 0.6] {
            commands.spawn((Mesh3d(meshes.add(Cuboid::new(0.35, 0.15, 0.05))), MeshMaterial3d(light.clone()), Transform::from_xyz(x, 0.1, -2.12), ChildOf(car)));
        }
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
    let start = player_start();
    info!("arranque: jugador en ({:.0}, {:.0}), distrito {}", start.x, start.z, (start.x / DISTRICT_SIZE_M).floor() as i32);
    let player = spawn_player(&mut commands, &mut char_configs, start);
    commands.insert_resource(city_app::police::RespawnPoint(start));
    // Representación provisional: cápsula de las mismas dimensiones que el colisionador.
    use city_physics::character::{CAPSULE_RADIUS_M, CAPSULE_SEGMENT_M};
    commands.entity(player).insert((
        Mesh3d(meshes.add(Capsule3d::new(CAPSULE_RADIUS_M, CAPSULE_SEGMENT_M))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.1, 0.55, 0.6), ..default() })),
    ));
    // Las parcelas las carga el streaming por chunks (city_stream::streaming). El ChunkDeltaLog de
    // esta vertical slice es el del chunk del piloto.
    let pilot_chunk = DistrictCoord::new(0, 0).chunk_of_module(ModuleCoord::new(1, 1).expect("módulo"));
    commands.insert_resource(PilotState { log: ChunkDeltaLog::new(pilot_chunk), tick: 0 });
    // Luz de mediodía mediterráneo (foto de Nico, 2026-12-20): sol alto
    // y cálido del sureste (~32°, sombras largas hacia el noroeste) en vez
    // del sol alto de mediodía (~48°) que aplanaba la plaza. El equilibrio
    // anti-«peli de terror» (Nico, 2026-12-19: sol bajo del este a 29° con
    // ambiente escaso dejaba la sombra ~10:1, casi negra) se mantiene por
    // el ambiente, no por la altura del sol: ambiente cálido-neutro a
    // 1_000 frente a sol 9_800 deja la sombra legible (~1/4 de la directa)
    // sin lavar el contraste ni teñirla de azul. Desde el sureste ninguna
    // fila de la plaza importada queda completamente en sombra.
    // Ojo: `AmbientLight` suelto es un componente de cámara y no hace nada;
    // el ambiente de la escena es este recurso (antes seguía al defecto 80
    // y por eso todo salía oscuro pese al «ambiente 900» anterior).
    // La luz del cielo la da ahora un mapa del propio cielo (abajo, en la
    // cámara): ilumina distinto por arriba que por los lados y se refleja.
    commands.insert_resource(bevy::light::GlobalAmbientLight { brightness: 0.0, ..default() });
    commands.insert_resource(ClearColor(Color::srgb(0.62, 0.74, 0.90)));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.93, 0.82),
            illuminance: 15_500.0,
            shadow_maps_enabled: true,
            ..default()
        },
        // Sol de mediodía desde el sur-suroeste (foto de Nico): la cara
        // sur del monumento queda iluminada y las sombras del arbolado
        // caen hacia el noreste, cruzando la explanada.
        Transform::from_xyz(285.0, 330.0, 520.0).looking_at(Vec3::new(380.0, 0.0, 210.0), Vec3::Y),
    ));
    // Cámara inicial: en la plaza mira al monumento (388, 212); en el piloto
    // o con OC_START, hacia +Z (yaw π) como hasta ahora.
    let (yaw, pitch) = if start == PLAYER_START {
        ((-(388.0 - start.x)).atan2(-(212.0 - start.z)), -0.08)
    } else {
        (std::f32::consts::PI, -0.2)
    };
    // Exposición: la que deja el muro claro al sol sin quemar con 15_500 lux.
    let camera = commands.spawn((
        MainCamera { yaw, pitch },
        Camera3d::default(),
        bevy::camera::Projection::Perspective(bevy::camera::PerspectiveProjection {
            fov: 1.02,
            // La sierra del horizonte está a 2,5 km.
            far: 6000.0,
            ..default()
        }),
        bevy::camera::Exposure { ev100: 9.75 },
        // El revelado de la imagen apaga un poco los colores: se compensa.
        bevy::render::view::ColorGrading {
            global: bevy::render::view::ColorGradingGlobal { post_saturation: 1.06, ..default() },
            ..default()
        },
        bevy::light::Skybox {
            image: Some(assets.load("materials/polyhaven/cielo_fondo.ktx2")),
            // El blanco del fondo vale 4 veces el brillo medio del cielo; un
            // poco más para que siga igual de claro con la exposición nueva.
            brightness: SKY_LUMINANCE * 5.0,
            ..default()
        },
        bevy::light::EnvironmentMapLight {
            diffuse_map: assets.load("materials/polyhaven/cielo_difusa.ktx2"),
            specular_map: assets.load("materials/polyhaven/cielo_reflejos.ktx2"),
            intensity: SKY_LUMINANCE,
            ..default()
        },
        // Bruma mediterránea ligera: profundidad entre la plaza y los
        // bloques del fondo sin lavar el primer plano (foto de Nico).
        bevy::pbr::DistanceFog {
            color: Color::srgba(0.66, 0.76, 0.90, 0.88),
            directional_light_color: Color::srgba(1.0, 0.90, 0.72, 0.35),
            directional_light_exponent: 24.0,
            falloff: bevy::pbr::FogFalloff::Exponential { density: 0.0008 },
        },
        Transform::default(),
    )).id();
    // Profundidad de la escena antes de pintar: la usa el humo para fundirse
    // con paredes y suelo (`puff.wesl`).
    if std::env::var_os("OC_SIN_PREPASO").is_none() {
        commands.entity(camera).insert(bevy::core_pipeline::prepass::DepthPrepass);
    }
    // Resplandor de lo que brilla de verdad: fuego, chispas, faros y sirenas.
    commands.entity(camera).insert((
        bevy::camera::Hdr,
        bevy::post_process::bloom::Bloom { intensity: 0.035, low_frequency_boost: 0.35, ..bevy::post_process::bloom::Bloom::NATURAL },
    ));
    // Sombra de contacto fina (SSAO): asienta los escombros en el suelo.
    // Obliga a cambiar el suavizado de bordes MSAA por FXAA. `OC_SSAO=0` la
    // quita (2,7 ms menos por fotograma en un M1 Pro).
    if std::env::var("OC_SSAO").map_or(true, |v| v != "0") {
        commands.entity(camera).insert((
            bevy::pbr::ScreenSpaceAmbientOcclusion { radius: 1.3, constant_object_thickness: 0.5, ..default() },
            bevy::render::view::Msaa::Off,
        ));
        // Suavizado que promedia varios fotogramas: quita el parpadeo de
        // rejas y ventanas lejanas. `OC_TAA=0` vuelve al de antes.
        if std::env::var("OC_TAA").map_or(true, |v| v != "0") {
            commands.entity(camera).insert((
                bevy::anti_alias::taa::TemporalAntiAliasing::default(),
                bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening { sharpening_strength: 0.35, ..default() },
            ));
        } else {
            commands.entity(camera).insert(bevy::anti_alias::fxaa::Fxaa::default());
        }
    }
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
    PathBuf::from("saves").join(format!("chunk_{}_{}.ocsv", chunk.x, chunk.z))
}

/// Pausa y peticiones del menú (punto 7), agrupadas: `debug_actions`
/// ya va al límite de parámetros de un sistema.
#[derive(bevy::ecs::system::SystemParam)]
struct HudRequests<'w, 's> {
    paused: Option<Res<'w, city_app::hud::Paused>>,
    save_req: MessageReader<'w, 's, city_app::hud::SaveGameRequest>,
    load_req: MessageReader<'w, 's, city_app::hud::LoadGameRequest>,
    tuning: Res<'w, city_app::config::DestructionConfig>,
}

fn debug_actions(
    keys: Res<ButtonInput<KeyCode>>,
    mut hud: HudRequests,
    cfg: Res<SimConfig>,
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut parcels: ResMut<LoadedParcels>,
    mut st: ResMut<PilotState>,
    mut notice: MessageWriter<Notice>,
    mut deltas: MessageWriter<city_app::witness::DeltaEvent>,
    catalog: Res<city_stream::ParcelCatalog>,
    mut cache: ResMut<city_stream::ParcelStateCache>,
    mut roots: ResMut<ParcelRoots>,
    root_dir: Res<AssetsRoot>,
    debris: Query<(Entity, &city_stream::Debris, &Transform)>,
    mut debris_cache: ResMut<city_stream::DebrisCache>,
) {
    // El menú de pausa guarda/carga también el ChunkSave (punto 7): las
    // peticiones del menú valen como F5/F9. La B no actúa en pausa.
    let save_pressed = keys.just_pressed(KeyCode::F5) || hud.save_req.read().count() > 0;
    let load_pressed = keys.just_pressed(KeyCode::F9) || hud.load_req.read().count() > 0;
    if keys.just_pressed(KeyCode::KeyB) && !city_app::hud::is_paused(&hud.paused) {
        let Some(p) = parcels.0.values_mut().next() else { return };
        let delta = WorldDelta::WallBreached { parcel_id: p.id, node_id: StructuralNodeId(100), impulse: [0.0, -1.0, 0.0] };
        if p.apply(&delta, cfg.damaged_hp_ratio).is_ok() {
            let (tick, hash) = (st.tick, p.structural_hash);
            st.log.push(tick, DeltaOrigin::Local, delta.clone(), hash).expect("huella coherente");
            deltas.write(city_app::witness::DeltaEvent(delta));
            notice.write(Notice(format!("Forjado de la planta 1 roto (tick {tick})")));
        }
    }
    if save_pressed {
        st.log.revision += 1;
        let path = save_path(st.log.chunk);
        std::fs::create_dir_all(path.parent().unwrap()).ok();
        // Escombros del chunk: los instanciados y los de parcelas descargadas (decisión 2.20).
        let in_chunk = |id: &ParcelId| catalog.0.get(id).is_some_and(|e| e.placement.owner_chunk() == st.log.chunk);
        let mut saved: Vec<city_types::DebrisRecord> =
            debris.iter().filter(|(_, d, _)| in_chunk(&d.parcel)).map(|(_, d, t)| city_physics::debris::debris_record(d, t)).collect();
        saved.extend(debris_cache.0.iter().filter(|(id, _)| in_chunk(id)).flat_map(|(_, v)| v.iter().copied()));
        let n_debris = saved.len();
        match encode_chunk_save(&ChunkSave { log: st.log.clone(), debris: saved }).map(|b| std::fs::write(&path, b)) {
            Ok(Ok(())) => {
                notice.write(Notice(format!(
                    "Partida guardada: {} cambios y {n_debris} escombros en {}",
                    st.log.records.len(),
                    path.display()
                )));
            }
            e => {
                notice.write(Notice(format!("No se pudo guardar {}: {e:?}", path.display())));
            }
        }
    }
    if load_pressed {
        let path = save_path(st.log.chunk);
        let ChunkSave { log, debris: saved_debris } = match std::fs::read(&path).map(|b| decode_chunk_save(&b)) {
            Ok(Ok(s)) => s,
            e => {
                notice.write(Notice(format!("No se pudo cargar {}: {e:?}", path.display())));
                return;
            }
        };
        // Recarga: se descartan las parcelas del chunk del log (cargadas y en caché) y se rehacen
        // desde su manifiesto aplicando el log.
        let ids: Vec<ParcelId> =
            catalog.0.iter().filter(|(_, e)| e.placement.owner_chunk() == log.chunk).map(|(id, _)| *id).collect();
        for id in &ids {
            if let Some(e) = roots.0.remove(id) {
                city_app::parcel::retire_parcel(&mut commands, e);
            }
            parcels.0.remove(id);
            cache.0.remove(id);
            match load_parcel_sim(&root_dir.0, &catalog.0[id].folder) {
                Ok(s) => {
                    // Las oleadas se activan tras reproducir el registro: al
                    // recargar, el derrumbe guardado se resuelve de una vez.
                    parcels.0.insert(*id, s);
                }
                Err(e) => error!("{e}"),
            }
        }
        let report = replay_chunk_log(&log, &mut parcels.0, cfg.damaged_hp_ratio);
        for (p, reason, n) in &report.discarded {
            warn!("ChunkDeltaLog: {n} registros descartados de la parcela {p:?}: {reason:?}");
        }
        notice.write(Notice(format!(
            "Partida cargada: {} cambios aplicados, {} colapsos en cascada, {} escombros",
            report.applied,
            report.cascade_collapses.len(),
            saved_debris.len()
        )));
        for id in &ids {
            if let Some(p) = parcels.0.get_mut(id) {
                p.graph.set_wave_ticks(hud.tuning.wave_ticks);
                p.graph.set_stability(hud.tuning.stability);
                let entry = &catalog.0[id];
                roots.0.insert(*id, spawn_parcel_from(&mut commands, &assets, p, &entry.asset_dir, entry.height_m));
            }
        }
        // Escombros: se sustituyen los actuales del chunk por los guardados, en reposo.
        for (e, d, _) in &debris {
            if ids.contains(&d.parcel) {
                commands.entity(e).despawn();
            }
        }
        for id in &ids {
            debris_cache.0.remove(id);
        }
        for r in saved_debris.iter().filter(|r| ids.contains(&r.parcel_id)) {
            city_physics::debris::spawn_saved_debris(&mut commands, r);
        }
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

/// Vista que toca en el segundo `now`: pasa a la siguiente 0,5 s después de
/// cada captura.
fn shot_view(times: &[f32], now: f32, views: usize) -> usize {
    times.iter().filter(|t| now > **t + 0.5).count().min(views - 1)
}

#[cfg(test)]
mod shot_tests {
    #[test]
    fn each_shot_gets_its_own_view() {
        let times = [10.0, 13.0, 16.0];
        assert_eq!(super::shot_view(&times, 0.0, 3), 0);
        assert_eq!(super::shot_view(&times, 10.2, 3), 0);
        assert_eq!(super::shot_view(&times, 12.9, 3), 1);
        assert_eq!(super::shot_view(&times, 16.0, 3), 2);
        // Una sola vista sirve para todas las capturas.
        assert_eq!(super::shot_view(&times, 16.0, 1), 0);
        assert_eq!(super::shot_view(&[], 5.0, 1), 0);
    }
}

/// Captura de comprobación: `OC_SCREENSHOT=<ruta.png>` guarda la imagen de la
/// ventana tras 240 frames (o `OC_SHOT_FRAME`) y cierra. `OC_CAM="x,y,z;tx,ty,tz"`
/// fija la cámara en cada fotograma (el ratón real no la gira durante
/// la captura); `OC_CAM="follow:dx,dy,dz"` la pega al jugador con ese
/// desplazamiento, mirándolo (para capturas en movimiento), y
/// `OC_CAM="mio:dx,dy,dz"`, al coche que se conduce, en sus ejes, y
/// `OC_CAM="a:<nombre>;dx,dy,dz"`, a un vehículo o a alguien de la plaza.
#[allow(clippy::too_many_arguments)]
fn auto_screenshot(
    named: Query<(&Name, &GlobalTransform, Has<city_app::rocketbox::RocketboxPed>), Or<(With<Collider>, With<city_app::rocketbox::RocketboxPed>)>>,
    driving: Res<city_app::player::Driving>,
    time: Res<Time>,
    mut frame: Local<u32>,
    mut shot_done: Local<Vec<bool>>,
    mut commands: Commands,
    mut cam: Query<(&mut MainCamera, &mut Transform), Without<city_physics::character::PlayerCharacter>>,
    player: Query<&Transform, With<city_physics::character::PlayerCharacter>>,
    mut mode: ResMut<CameraMode>,
    mut exit: MessageWriter<AppExit>,
    mut cached_path: Local<Option<Option<String>>>,
) {
    // El entorno no cambia en caliente: leerlo cada fotograma (con su
    // asignación) es trabajo inútil en el camino caliente.
    let path = cached_path.get_or_insert_with(|| std::env::var("OC_SCREENSHOT").ok());
    let Some(path) = path.clone() else { return };
    *frame += 1;
    // Un fotograma o una lista "270,330,420,900" para secuencias (antes /
    // impacto / colapso / después en la misma partida): cada captura lleva
    // el fotograma como sufijo antes de la extensión.
    let shot_frames: Vec<u32> = std::env::var("OC_SHOT_FRAME")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect())
        .filter(|v: &Vec<u32>| !v.is_empty())
        .unwrap_or_else(|| vec![240]);
    let v = |s: &str| {
        let n: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        (n.len() == 3).then(|| Vec3::new(n[0], n[1], n[2]))
    };
    // Secuencia por tiempo (OC_SHOT_TIME, segundos): el fps varia con el
    // vsync, el reloj no. Sufijo -t<ms> antes de la extension.
    let shot_times: Vec<f32> = std::env::var("OC_SHOT_TIME")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect())
        .unwrap_or_default();
    // Varias vistas separadas por `|`: una por instante de `OC_SHOT_TIME`.
    let views = std::env::var("OC_CAM").ok().map(|spec| {
        let views: Vec<&str> = spec.split('|').collect();
        let turn = shot_view(&shot_times, time.elapsed_secs(), views.len());
        views[turn].to_string()
    });
    if let Some(spec) = views {
        if let Some(off) = spec.strip_prefix("follow:").and_then(v) {
            if let (Ok(pt), Ok((mut c, mut tf))) = (player.single(), cam.single_mut()) {
                *mode = CameraMode::Fly;
                *tf = Transform::from_translation(pt.translation + off)
                    .looking_at(pt.translation + Vec3::new(0.0, -0.1, 0.0), Vec3::Y);
                let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
                (c.yaw, c.pitch) = (yaw, pitch);
            }
        } else if let Some(off) = spec.strip_prefix("mio:").and_then(v) {
            // Pegada al coche que se conduce, en sus propios ejes.
            if let (Some(Ok((_, at, _))), Ok((mut c, mut tf))) = (driving.0.map(|e| named.get(e)), cam.single_mut()) {
                *mode = CameraMode::Fly;
                *tf = Transform::from_translation(at.transform_point(off)).looking_at(at.translation(), Vec3::Y);
                let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
                (c.yaw, c.pitch) = (yaw, pitch);
            }
        } else if let Some((name, off)) = spec.strip_prefix("a:").and_then(|s| s.split_once(';')) {
            // Pegada por su nombre a un vehículo o a alguien de la plaza (que
            // tiene el origen en los pies: se le mira al pecho).
            if let (Some(off), Some((_, at, person)), Ok((mut c, mut tf))) = (v(off), named.iter().find(|(n, ..)| n.as_str() == name), cam.single_mut()) {
                *mode = CameraMode::Fly;
                let target = at.translation() + if person { Vec3::Y * 1.25 } else { Vec3::ZERO };
                *tf = Transform::from_translation(at.translation() + off).looking_at(target, Vec3::Y);
                let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
                (c.yaw, c.pitch) = (yaw, pitch);
            }
        } else if let Some((p, t)) = spec.split_once(';')
            && let (Some(p), Some(t), Ok((mut c, mut tf))) = (v(p), v(t), cam.single_mut())
        {
            *mode = CameraMode::Fly;
            *tf = Transform::from_translation(p).looking_at(t, Vec3::Y);
            let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
            (c.yaw, c.pitch) = (yaw, pitch);
        }
    }
    if shot_done.len() != shot_times.len() {
        *shot_done = vec![false; shot_times.len()];
    }
    for (i, t) in shot_times.iter().enumerate() {
        if !shot_done[i] && time.elapsed_secs() >= *t {
            shot_done[i] = true;
            use bevy::render::view::screenshot::{save_to_disk, Screenshot};
            let out = match path.rsplit_once('.') {
                Some((stem, ext)) => format!("{stem}-t{}.{ext}", (*t * 1000.0) as u32),
                None => format!("{path}-t{}", (*t * 1000.0) as u32),
            };
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(out));
        }
    }
    if !shot_times.is_empty() {
        if shot_done.iter().all(|d| *d)
            && time.elapsed_secs() > shot_times.iter().copied().fold(0.0, f32::max) + 1.5
        {
            exit.write(AppExit::Success);
        }
        return;
    }
    if shot_frames.contains(&frame) {
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        let out = if shot_frames.len() > 1 {
            match path.rsplit_once('.') {
                Some((stem, ext)) => format!("{stem}-{}.{ext}", *frame),
                None => format!("{path}-{}", *frame),
            }
        } else {
            path.clone()
        };
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(out));
    }
    if *frame == shot_frames.iter().max().copied().unwrap_or(240) + 60 {
        exit.write(AppExit::Success);
    }
}

/// Las balas desgastan el paño que tocan, pero no lo derriban solas: le
/// dejan siempre un resto de vida, así que el siguiente misil sí lo rompe.
fn apply_bullets(
    mut bullets: MessageReader<city_app::weapon::BulletHit>,
    cfg: Res<SimConfig>,
    mut parcels: ResMut<LoadedParcels>,
    mut st: ResMut<PilotState>,
    walls: Query<&city_stream::StructCollider>,
) {
    const MIN_HP: f32 = 60.0;
    for hit in bullets.read() {
        let Some(w) = hit.target.and_then(|e| walls.get(e).ok()) else { continue };
        let (parcel_id, node_id) = (w.parcel, w.node);
        let Some(p) = parcels.0.get_mut(&parcel_id) else { continue };
        let Some(node) = p.graph.node(node_id) else { continue };
        if node.state == NodeState::Collapsed || node.hp <= MIN_HP {
            continue;
        }
        let delta = WorldDelta::NodeDamaged { parcel_id, node_id, hp: (node.hp - hit.damage).max(MIN_HP) };
        if p.apply(&delta, cfg.damaged_hp_ratio).is_ok() {
            let (tick, hash) = (st.tick, p.structural_hash);
            let _ = st.log.push(tick, DeltaOrigin::Local, delta, hash);
        }
    }
}

/// Caja de la pieza más cercana a `at`: plano de su cara grande en el mundo,
/// medidas en él y el punto en esas coordenadas.
fn nearest_box(p: &city_sim::ParcelSim, node: StructuralNodeId, at: Vec3) -> Option<(Transform, Vec3, Vec3)> {
    let root = city_app::parcel::parcel_transform(&p.placement);
    p.graph
        .boxes(node)
        .iter()
        .map(|b| {
            let (turn, dims) = city_physics::fracture::panel_frame(Vec3::new(b[3], b[4], b[5]));
            let mut t = root * Transform::from_xyz(b[0], b[1], b[2]).with_rotation(Quat::from_rotation_y(b[6]));
            t.rotation *= turn;
            let local = t.compute_affine().inverse().transform_point3(at);
            (t, dims, local)
        })
        .min_by(|a, b| {
            let d = |x: &(Transform, Vec3, Vec3)| (x.2.abs() - x.1 / 2.0).max(Vec3::ZERO).length();
            d(a).total_cmp(&d(b))
        })
}

fn dims_to_size(p: &city_sim::ParcelSim, node: StructuralNodeId) -> Vec3 {
    p.graph.boxes(node).first().map_or(Vec3::ONE, |b| Vec3::new(b[3], b[4], b[5]))
}


/// Explosión del lanzamisiles de prueba → daño a los nodos estructurales
/// cuyo volumen cae dentro del radio, con caída por distancia. Cada daño
/// es un `WorldDelta` registrado y enviado a los testigos; el colapso por
/// DAG lo resuelve `sim_tick`, los escombros `city_physics` y la NavMesh
/// se regenera por el hueco (`city_sim::pednav`).
#[allow(clippy::too_many_arguments)]
fn apply_explosions(
    mut commands: Commands,
    mut explosions: MessageReader<city_app::weapon::Explosion>,
    cfg: Res<SimConfig>,
    mut parcels: ResMut<LoadedParcels>,
    mut st: ResMut<PilotState>,
    mut notice: MessageWriter<Notice>,
    mut deltas: MessageWriter<city_app::witness::DeltaEvent>,
    meshes: Query<(&city_stream::StructMesh, &Children)>,
    prims: Query<(&bevy::camera::primitives::Aabb, &GlobalTransform)>,
    marks: Query<&city_stream::DamageMark>,
    worn: Query<(Entity, &city_stream::DamageMark), With<city_render::jagged::WallDamage>>,
    mut blast: ResMut<city_stream::BlastBreaks>,
    tuning: Res<city_app::config::DestructionConfig>,
    debug: Option<Res<city_app::diag::PanelAbierto>>,
) {
    let debug = debug.as_deref().copied();
    if explosions.is_empty() {
        return; // sin explosión no hay nada que barrer (antes: HashSet por fotograma)
    }
    use std::collections::{BTreeMap, HashSet};
    let mut marked: HashSet<(ParcelId, StructuralNodeId)> =
        marks.iter().map(|m| (m.parcel, m.node)).collect();
    // Piezas que solo se ven por dentro (la escalera de planta baja): sin
    // esto ningún misil las dañaba.
    let outside: HashSet<(ParcelId, StructuralNodeId)> = meshes
        .iter()
        .filter(|(m, _)| m.layer == city_stream::MeshLayer::ExteriorLod0)
        .map(|(m, _)| (m.parcel, m.node))
        .collect();
    for ex in explosions.read() {
        // Distancia del impacto al volumen de cada nodo (capa LOD0), con su
        // caja de mundo para colocar grietas si queda en pie.
        let mut nearest: BTreeMap<(ParcelId, StructuralNodeId), (f32, Vec3, Vec3)> =
            BTreeMap::new();
        // Distancia a la caja sin enderezar: en fachadas giradas las cajas de
        // mundo se solapan y no dicen cuál es el paño impactado.
        let mut exact: BTreeMap<(ParcelId, StructuralNodeId), f32> = BTreeMap::new();
        let mut broken: Vec<(f32, (ParcelId, StructuralNodeId))> = Vec::new();
        for (m, children) in &meshes {
            let counts = match m.layer {
                city_stream::MeshLayer::ExteriorLod0 => true,
                city_stream::MeshLayer::Interior => !outside.contains(&(m.parcel, m.node)),
                _ => false,
            };
            if !counts || m.node.0 == 1 {
                continue; // la cimentación no se destruye en la prueba
            }
            for &child in children {
                let Ok((aabb, gt)) = prims.get(child) else { continue };
                let (c, h) = (Vec3::from(aabb.center), Vec3::from(aabb.half_extents));
                let mut lo = Vec3::splat(f32::INFINITY);
                let mut hi = Vec3::splat(f32::NEG_INFINITY);
                for sx in [-1.0, 1.0] {
                    for sy in [-1.0, 1.0] {
                        for sz in [-1.0, 1.0] {
                            let corner = gt.transform_point(c + h * Vec3::new(sx, sy, sz));
                            lo = lo.min(corner);
                            hi = hi.max(corner);
                        }
                    }
                }
                let d = (lo - ex.pos).max(ex.pos - hi).max(Vec3::ZERO).length();
                if d <= ex.radius_m {
                    let local = gt.affine().inverse().transform_point3(ex.pos);
                    let near = gt.transform_point(local.clamp(c - h, c + h));
                    let x = exact.entry((m.parcel, m.node)).or_insert(f32::INFINITY);
                    *x = x.min(near.distance(ex.pos));
                    let e = nearest
                        .entry((m.parcel, m.node))
                        .or_insert((f32::INFINITY, lo, hi));
                    if d < e.0 {
                        *e = (d, e.1.min(lo), e.2.max(hi));
                    } else {
                        e.1 = e.1.min(lo);
                        e.2 = e.2.max(hi);
                    }
                }
            }
        }
        let mut damaged = 0u32;
        let mut collapsed = 0u32;
        for ((parcel_id, node_id), (d, lo, hi)) in nearest {
            let Some(p) = parcels.0.get_mut(&parcel_id) else { continue };
            let Some(node) = p.graph.node(node_id) else { continue };
            if node.state == NodeState::Collapsed {
                continue;
            }
            // Daño con caída cuadrática: en el centro rompe un paño (400 hp)
            // y su forjado; en el borde solo lo daña.
            let falloff = city_app::blast::falloff(d, ex.radius_m);
            let hp = node.hp - city_app::blast::damage_at(ex.damage, d, ex.radius_m, 1.0);
            let delta = if hp <= 0.0 {
                WorldDelta::WallBreached { parcel_id, node_id, impulse: [0.0, 0.0, 0.0] }
            } else {
                WorldDelta::NodeDamaged { parcel_id, node_id, hp }
            };
            if p.apply(&delta, cfg.damaged_hp_ratio).is_ok() {
                let (tick, hash) = (st.tick, p.structural_hash);
                let _ = st.log.push(tick, DeltaOrigin::Local, delta.clone(), hash);
                deltas.write(city_app::witness::DeltaEvent(delta));
                damaged += 1;
                if hp <= 0.0 {
                    collapsed += 1;
                    broken.push((exact.get(&(parcel_id, node_id)).copied().unwrap_or(d), (parcel_id, node_id)));
                } else if let Some(b) = nearest_box(p, node_id, ex.pos) {
                    // Queda en pie: grietas, desconchones o agujeros según
                    // la vida que le queda, en la cara que mira al impacto.
                    for (e, m) in &worn {
                        if m.parcel == parcel_id && m.node == node_id {
                            commands.entity(e).despawn();
                        }
                    }
                    let (frame, dims, local) = b;
                    let max = p.graph.node(node_id).map_or(400.0, |n| n.max_hp);
                    let out = if local.z >= 0.0 { 1.0 } else { -1.0 };
                    let face = frame * Transform::from_xyz(0.0, 0.0, out * dims.z / 2.0)
                        .with_rotation(if out > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::PI) });
                    commands.spawn((
                        Name::new("daño"),
                        city_render::jagged::WallDamage {
                            size: dims.truncate(),
                            at: Vec2::new(local.x * out, local.y),
                            health: hp / max,
                            seed: node_id.0.wrapping_mul(0x9e37_79b9),
                            concrete: city_stream::is_concrete(dims_to_size(p, node_id).to_array()),
                        },
                        city_stream::DamageMark { parcel: parcel_id, node: node_id },
                        face,
                        Visibility::default(),
                    ));
                } else if marked.insert((parcel_id, node_id)) {
                    // Queda en pie pero dañado: grietas y hollín visibles en
                    // la cara que mira a la explosión. Si luego colapsa, la
                    // marca desaparece con el nodo (DamageMark).
                    let center = (lo + hi) * 0.5;
                    let closest = ex.pos.clamp(lo, hi);
                    let mut normal = (ex.pos - center).with_y(0.0);
                    if normal.length_squared() < 0.01 {
                        normal = (closest - center).with_y(0.0);
                    }
                    let normal = normal.normalize_or_zero();
                    // Solo cerca del impacto y a su altura: nada de marcas
                    // en nodos altos cuya caja flota sobre la brecha.
                    if normal != Vec3::ZERO && closest.y < ex.pos.y + 2.2 && d < 3.2 {
                        let at = closest + normal * 0.07;
                        commands.spawn((
                            Name::new("grietas"),
                            city_render::destruction::Cracks {
                                radius_m: (1.3 * falloff).clamp(0.6, 1.3),
                                seed: node_id.0.wrapping_mul(0x9e37_79b9),
                            },
                            city_stream::DamageMark { parcel: parcel_id, node: node_id },
                            // +Z local hacia fuera de la fachada.
                            Transform::from_translation(at).looking_at(at - normal, Vec3::Y),
                            Visibility::default(),
                        ));
                    }
                }
            }
        }
        // El impactado rompe ya; los demás, del más cercano al más lejano.
        broken.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (i, (_, key)) in broken.into_iter().enumerate() {
            blast.0.insert(
                key,
                city_stream::BlastHit { delay: (i as f32 * tuning.blast_step_s).min(0.4), pos: ex.pos.to_array(), dir: ex.dir.to_array() },
            );
        }
        // Solo con el panel de depuración (F4) abierto.
        if debug.is_some_and(|d| d.0) {
            notice.write(Notice(format!("Explosión: {collapsed} paños rotos, {} dañados", damaged - collapsed)));
        }
        info!("explosión en {:?}: {collapsed} rotos, {} dañados", ex.pos, damaged - collapsed);
    }
}
