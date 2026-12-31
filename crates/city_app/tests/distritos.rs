//! Los distritos se montan y se quitan, con el juego de verdad y sin ventana: ir y volver no deja nada
//! detrás, una partida guardada lejos aparece en su sitio con todo puesto, y el tráfico, la policía y los
//! encargos funcionan en el borde de lo montado. Con la misma partida se prueban las herramientas del
//! servidor MCP, de principio a fin.
//!
//! La ciudad es una tira de distritos inventada que se escribe aquí mismo. `OC_CIUDAD=<otra>` hace las dos
//! primeras pruebas con una instalada (tarda más).

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::city::{self, assets_dir, CityFilesPlugin};
use city_app::hud::{Clock, Paused, PlayerHealth, Wallet};
use city_app::marker::{Blip, Marker};
use city_app::minigames::BestAura;
use city_app::missions::Mission;
use city_app::player::{CameraMode, Driving, MainCamera};
use city_app::police::PoliceCar;
use city_app::savegame::{LoadGameRequest, SaveGameRequest, SavePlugin};
use city_app::shop::Counter;
use city_app::traffic::{AiCar, Traffic};
use city_app::weapon::{Ammo, GripState};
use city_app::witness::Alert;
use city_physics::character::{spawn_player, CharacterSchemeConfig, PlayerCharacter};
use city_physics::vehicle::{spawn_vehicle, Vehicle, VehicleSpec};
use city_stream::{Districts, OfDistrict};
use city_types::DISTRICT_SIZE_M;
use serde_json::{json, Value};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

const HZ: f64 = 60.0;
/// Distritos de la tira, de oeste a este.
const LONG: usize = 8;

/// Una calle de lado a lado con su cruce y su semáforo, dos manzanas a cada lado, casas, árboles, farolas,
/// bancos, un parque y un modelo propio, en cuesta y con todo el suelo por debajo de 0.
fn write_strip(root: &Path) {
    for dir in ["streets", "scenery", "crowd", "models"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    let mut c = String::from(
        "format = 1\nname = \"Tira\"\ndescription = \"Prueba.\"\nauthors = [\"Prueba\"]\nlicense = \"CC0-1.0\"\nprovenance = \"Inventada\"\n\
         [start]\nat = [100.0, 137.0]\n[jobs]\ndelivery = [920.0, 137.0]\nsurvive = [930.0, 137.0]\n",
    );
    for i in 0..LONG {
        let x = i as f32 * DISTRICT_SIZE_M;
        write!(c, "[[district]]\nat = [{i}, 0]\nkind = \"free\"\ncars = 5\n").unwrap();
        if i > 0 {
            write!(c, "[[link]]\nfrom = {{ district = [{}, 0], node = \"este\" }}\nto = {{ district = [{i}, 0], node = \"oeste\" }}\n", i - 1).unwrap();
        }
        let mut s = String::new();
        for (id, at, more) in [("cruce", [128.0, 128.0], "lights = true"), ("oeste", [4.0, 128.0], ""), ("este", [252.0, 128.0], ""), ("norte", [128.0, 4.0], ""), ("sur", [128.0, 252.0], "")] {
            writeln!(s, "[[node]]\nid = \"{id}\"\nat = [{}, {}]\n{more}", at[0] + x, at[1]).unwrap();
        }
        for (name, a, b) in [("Mayor", "oeste", "este"), ("Traviesa", "norte", "sur")] {
            writeln!(s, "[[street]]\nname = \"{name}\"\nthrough = [\"{a}\", \"cruce\", \"{b}\"]\nstop_before = [0.0, 13.0, 0.0]\nlanes = [2.5]\nspeed = 11.0").unwrap();
        }
        for (x0, x1) in [(0.0, 123.0), (133.0, 256.0)] {
            for (z0, z1) in [(0.0, 123.0), (133.0, 256.0)] {
                writeln!(s, "[[block]]\nname = \"Manzana {x0}-{z0}\"\ncorners = [[{0}, {z0}, 0.0, 0.0], [{1}, {z0}, 0.0, 0.0], [{1}, {z1}, 0.0, 0.0], [{0}, {z1}, 0.0, 0.0]]", x0 + x, x1 + x).unwrap();
            }
        }
        std::fs::write(root.join(format!("streets/d{i}_0.toml")), s).unwrap();
        let at = |dx: f32, z: f32| format!("at = [{}, {z}]", x + dx);
        let mut s = format!("[grime]\narea = [{}, 2.0, {}, 254.0]\ndamp = 12\ngum = 12\ncracks = 12\nleaves = 12\n[[group]]\nname = \"Todo\"\npieces = [\n", x + 2.0, x + 254.0);
        writeln!(s, "{{ kind = \"building\", {}, size = [30.0, 20.0], height = 13.0, style = \"moderna\", tone = \"blanco\", detailed = [\"south\"] }},", at(60.0, 90.0)).unwrap();
        writeln!(s, "{{ kind = \"model\", file = \"caja_{i}.gltf\", {}, solid = [{{ center = [0.0, 4.0, 0.0], size = [8.0, 8.0, 8.0] }}] }},", at(60.0, 180.0)).unwrap();
        // Para medir: modelos de verdad, los mismos en cada distrito.
        for (k, file) in std::env::var("OC_MODELO").iter().flat_map(|v| v.split(',').enumerate().map(|(k, f)| (k, f.to_string())).collect::<Vec<_>>()) {
            std::fs::copy(file, root.join(format!("models/pesado_{i}_{k}.glb"))).unwrap();
            writeln!(s, "{{ kind = \"model\", file = \"pesado_{i}_{k}.glb\", {} }},", at(128.0, 128.0)).unwrap();
        }
        writeln!(s, "{{ kind = \"park\", ground = [{}, 170.0, {}, 230.0], lawns = [[{}, 175.0, {}, 225.0]] }},", x + 160.0, x + 230.0, x + 165.0, x + 225.0).unwrap();
        for dx in [30.0, 80.0, 180.0, 230.0] {
            writeln!(s, "{{ kind = \"plane_tree\", {}, height = 8.0 }},\n{{ kind = \"lamp\", {} }},\n{{ kind = \"bench\", {} }},", at(dx, 121.0), at(dx + 6.0, 121.0), at(dx + 12.0, 119.5)).unwrap();
        }
        writeln!(s, "{{ kind = \"bin\", {} }},\n]", at(100.0, 121.0)).unwrap();
        std::fs::write(root.join(format!("scenery/d{i}_0.toml")), s).unwrap();
        std::fs::write(root.join(format!("models/caja_{i}.gltf")), box_model(i)).unwrap();
        std::fs::write(root.join(format!("crowd/d{i}_0.toml")), format!("[[route]]\nname = \"Acera\"\nwalkers = 3\npoints = [[{}, 117.0], [{}, 117.0], [{}, 113.0], [{}, 113.0]]\n", x + 20.0, x + 110.0, x + 110.0, x + 20.0)).unwrap();
    }
    std::fs::write(root.join("city.toml"), c).unwrap();
    let mut r = String::from("at = [-16.0, -16.0]\ncell = 4.0\nheights = [\n");
    for j in 0..=(DISTRICT_SIZE_M as usize + 32) / 4 {
        let row: Vec<String> = (0..=(LONG * DISTRICT_SIZE_M as usize + 32) / 4).map(|i| format!("{:.3}", 4.0 * (i as f32 / 60.0).sin() - 6.0 + (j as f32 / 40.0).cos())).collect();
        writeln!(r, "[{}],", row.join(", ")).unwrap();
    }
    std::fs::write(root.join("relief.toml"), r + "]\n").unwrap();
}

/// Un muro en `.gltf`, con los datos dentro: los binarios del proyecto van con Git LFS y pueden no estar.
fn box_model(seed: usize) -> String {
    let mut bytes: Vec<u8> = Vec::new();
    for p in [[-4.0f32, 0.0, 4.0], [4.0, 0.0, 4.0], [4.0, 8.0, 4.0], [-4.0, 8.0, 4.0]].into_iter().chain([[0.0, 0.0, 1.0]; 4]) {
        p.iter().for_each(|v| bytes.extend(v.to_le_bytes()));
    }
    [0u16, 1, 2, 0, 2, 3].iter().for_each(|k| bytes.extend(k.to_le_bytes()));
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    // Son 108 bytes: grupos de tres justos.
    let text: String = bytes.chunks(3).flat_map(|c| { let n = u32::from_be_bytes([0, c[0], c[1], c[2]]); [18, 12, 6, 0].map(|k| ABC[(n >> k & 63) as usize] as char) }).collect();
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}},"indices":2,"material":0}}]}}],
"materials":[{{"name":"muro","pbrMetallicRoughness":{{"baseColorFactor":[0.{seed},0.5,0.5,1.0]}}}}],"buffers":[{{"byteLength":{},"uri":"data:application/octet-stream;base64,{text}"}}],
"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":48}},{{"buffer":0,"byteOffset":48,"byteLength":48}},{{"buffer":0,"byteOffset":96,"byteLength":12}}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-4,0,4],"max":[4,8,4]}},{{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},{{"bufferView":2,"componentType":5123,"count":6,"type":"SCALAR"}}]}}"#,
        bytes.len()
    )
}

fn open() -> &'static city::City {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("open-city-tira-{}", std::process::id()));
        if std::env::var_os("OC_CIUDAD").is_none() {
            write_strip(&root);
            city_app::save_files::keep_in(root.join("partidas"));
            city_proto::city::open_at(&root).unwrap();
        }
        root
    });
    city::current()
}

/// Las partidas de este fichero van de una en una: comparten los hilos de Bevy y a la vez se atascan.
fn my_turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// El juego, con quien juega de pie en `at` y la cámara detrás.
fn game(at: Vec3) -> App {
    game_with(at, false)
}

/// `real_cars`: con los modelos de `coches/listos`, y no solo con los coches básicos.
fn game_with(at: Vec3, real_cars: bool) -> App {
    open();
    let mut app = App::new();
    if real_cars {
        app.insert_resource(city_app::parcel::AssetsRoot(assets_dir()));
    }
    app.add_plugins(CityFilesPlugin::default())
        .add_plugins((
            MinimalPlugins,
            AssetPlugin { file_path: assets_dir().to_string_lossy().into_owned(), ..default() },
            TransformPlugin,
            bevy::mesh::MeshPlugin,
            bevy::image::ImagePlugin::default(),
            bevy::camera::visibility::VisibilityPlugin,
            bevy::world_serialization::WorldSerializationPlugin,
            bevy::gltf::GltfPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<StandardMaterial>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Driving>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / HZ)))
        .insert_resource(city_app::parcel::CityRoot(city::current().root.clone()))
        .insert_resource(city_stream::ParcelCatalog::default())
        .insert_resource(city_app::police::RespawnPoint(at))
        .insert_resource(city_app::witness::WitnessConfig(city_sim::witness::PerceptionRadii { sight_m: 60.0, hearing_m: 150.0 }))
        .init_resource::<city_app::parcel::ParcelRoots>()
        .add_plugins((city_stream::CityStreamPlugin, city_physics::CityPhysicsPlugin, city_render::CityRenderPlugin, city_physics::character::CharacterPlugin, city_physics::vehicle::VehiclePlugin))
        .insert_resource(city_app::districts::plan(at))
        .init_resource::<CameraMode>()
        .init_resource::<city_app::respawn::RespawnGrace>()
        .init_resource::<PlayerHealth>()
        .init_resource::<Paused>()
        .init_resource::<Wallet>()
        .init_resource::<Clock>()
        .init_resource::<BestAura>()
        .init_resource::<Counter>()
        .init_resource::<Ammo>()
        .init_resource::<GripState>()
        .init_resource::<city_app::weapon::SparkAssets>()
        .insert_resource(city_app::config::SimConfig { damaged_hp_ratio: 0.5, max_collapses_per_tick: None })
        .add_plugins((city_app::missions::MissionsPlugin, city_app::pursuit::PursuitPlugin, city_app::roadblock::RoadblockPlugin, city_app::driving::DrivingPlugin, SavePlugin))
        .add_plugins((city_app::districts::DistrictsPlugin, city_app::traffic::TrafficPlugin, city_app::pedestrian::PedestrianPlugin, city_app::witness::WitnessPlugin, city_app::police::PolicePlugin, city_app::blast::BlastPlugin))
        .add_systems(Last, city_app::parcel::despawn_retired)
        .add_systems(Startup, move |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, assets: Res<AssetServer>, mut cfg: ResMut<Assets<CharacterSchemeConfig>>| {
            city_app::districts::lay_out(&mut commands, &mut meshes, &mut materials, &assets);
            spawn_player(&mut commands, &mut cfg, at);
            commands.spawn((MainCamera { yaw: 0.0, pitch: 0.0 }, Transform::from_translation(at + Vec3::new(-4.0, 2.0, 0.0)).looking_at(at, Vec3::Y)));
        });
    app.finish();
    app.cleanup();
    app.update();
    app
}

fn me(app: &mut App) -> Vec3 {
    let w = app.world_mut();
    w.query_filtered::<&Transform, With<PlayerCharacter>>().single(w).unwrap().translation
}

/// Aparece de un salto en `at`, como al cargar una partida, con la cámara detrás.
fn jump(app: &mut App, at: Vec3) {
    let w = app.world_mut();
    for (mut t, mut v) in w.query_filtered::<(&mut Transform, &mut LinearVelocity), With<PlayerCharacter>>().iter_mut(w) {
        (t.translation, v.0) = (at + Vec3::Y * 0.5, Vec3::ZERO);
    }
    look(app, at);
}

fn look(app: &mut App, at: Vec3) {
    let w = app.world_mut();
    for mut t in w.query_filtered::<&mut Transform, With<MainCamera>>().iter_mut(w) {
        *t = Transform::from_translation(at + Vec3::new(-4.0, 2.0, 0.0)).looking_at(at, Vec3::Y);
    }
}

/// Hasta que está montado lo que se tiene cerca, quitado lo demás y cargados los modelos.
fn settle(app: &mut App) {
    let start = std::time::Instant::now();
    let mut calm = 0;
    while calm < 20 {
        app.update();
        let d = app.world().resource::<Districts>();
        let at_rest = d.wanted().is_empty() && d.unwanted().is_none() && d.settled();
        calm = if at_rest { calm + 1 } else { 0 };
        // Montar y leer ficheros va con el reloj de verdad.
        std::thread::sleep(std::time::Duration::from_millis(1));
        assert!(start.elapsed().as_secs() < 120, "no termina de montarse");
    }
}

/// Lo que ocupa la partida: entidades, mallas, materiales e imágenes.
fn size(app: &mut App) -> [usize; 4] {
    let w = app.world_mut();
    [w.query::<()>().iter(w).count(), w.resource::<Assets<Mesh>>().len(), w.resource::<Assets<StandardMaterial>>().len(), w.resource::<Assets<Image>>().len()]
}

/// Dos sitios donde estar de pie, en los distritos más separados. En la tira, los dos en una acera.
fn ends() -> [Vec3; 2] {
    let c = open();
    let mid = |i: usize| { let r = c.zones[i].rect(); Vec2::new((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0) };
    let farthest = |from: Vec2| (0..c.zones.len()).max_by(|a, b| mid(*a).distance(from).total_cmp(&mid(*b).distance(from))).unwrap();
    let there = farthest(c.file.start.at.into());
    let at = if std::env::var_os("OC_CIUDAD").is_none() { [c.file.start.at, [mid(there).x - 28.0, 137.0]] } else {
        // En mitad de una calle, donde no hay casas.
        [farthest(mid(there)), there].map(|i| c.zones[i].streets.as_ref().and_then(|s| s.nodes.first()).map_or(mid(i).into(), |n| n.at))
    };
    assert_ne!(c.nearest_zone(at[0]), c.nearest_zone(at[1]));
    at.map(|p| city::spot(p, 0.15))
}

#[test]
fn going_back_and_forth_leaves_nothing_behind() {
    let _turn = my_turn();
    let [here, there] = ends();
    let mut app = game(here);
    settle(&mut app);
    assert!(!is_awake(&app, city::zone(there)), "las dos puntas están demasiado cerca");
    if std::env::var_os("OC_CIUDAD").is_none() {
        let w = app.world_mut();
        assert!(w.query::<&bevy::gltf::GltfMaterialName>().iter(w).count() > 0, "los modelos propios no se cargan");
    }
    let mut sizes = [Vec::new(), Vec::new()];
    for trip in 0..11 {
        for (k, at) in [there, here].into_iter().enumerate() {
            jump(&mut app, at);
            settle(&mut app);
            let now = size(&mut app);
            println!("ida {trip}, extremo {k}: {now:?}");
            sizes[k].push(now);
        }
    }
    for of_one in sizes {
        // La primera vez se quedan cargados los recursos comunes.
        let (first, last) = (of_one[1], of_one[10]);
        assert!(last.iter().zip(first).all(|(b, a)| *b <= a), "crece: {of_one:?}");
    }
}

/// Cajas fijas del distrito `i`: aceras, muros y lo demás con lo que se choca.
fn solids(app: &mut App, i: usize) -> usize {
    let w = app.world_mut();
    w.query_filtered::<&OfDistrict, With<Collider>>().iter(w).filter(|o| o.0 == i).count()
}

fn is_awake(app: &App, i: usize) -> bool {
    app.world().resource::<Districts>().is_awake(i)
}

/// Quien guardó lejos aparece allí con el distrito entero puesto en ese mismo fotograma, también si lo
/// estaban quitando, y no se hunde.
#[test]
fn a_game_saved_far_away_loads_on_firm_ground() {
    let _turn = my_turn();
    let [here, there] = ends();
    let (near, far) = (city::zone(here), city::zone(there));
    let mut app = game(there);
    settle(&mut app);
    let full = solids(&mut app, far);
    assert!(full > 20, "{full}");
    app.world_mut().write_message(SaveGameRequest);
    app.update();
    for half_gone in [false, true] {
        jump(&mut app, here);
        if half_gone {
            while is_awake(&app, far) || solids(&mut app, far) == full {
                app.update();
            }
            let left = solids(&mut app, far);
            assert!(left > 0 && left < full, "a medio quitar: {left} de {full}");
        } else {
            settle(&mut app);
            assert_eq!(solids(&mut app, far), 0);
            assert!(is_awake(&app, near) && !is_awake(&app, far));
        }
        app.world_mut().write_message(LoadGameRequest);
        app.update();
        assert!(me(&mut app).xz().distance(there.xz()) < 1.0, "{} no es {there}", me(&mut app));
        assert!(is_awake(&app, far), "el distrito se monta en el fotograma en que se aparece");
        // Lo fijo, ya; lo que se rompe (farolas, árboles) toma su choque en el siguiente.
        app.update();
        assert_eq!(solids(&mut app, far), full);
        for _ in 0..(3.0 * HZ) as u32 {
            app.update();
            let p = me(&mut app);
            assert!((0.3..2.0).contains(&(p.y - city::ground(p))), "a {} del suelo", p.y - city::ground(p));
        }
    }
}

/// Un coche con quien juega dentro, en el carril de la calle Mayor.
fn drive(app: &mut App, x: f32) -> Entity {
    let car = {
        let mut commands = app.world_mut().commands();
        spawn_vehicle(&mut commands, on_street(x))
    };
    app.world_mut().resource_mut::<Driving>().0 = Some(car);
    app.update();
    car
}

fn on_street(x: f32) -> Transform {
    city::parked(Vec3::new(x, 0.0, 130.5), Vec3::X, 0.8, city::AXLE_M)
}

/// Coches del tráfico que se ven rodar a menos de `reach` m de `p`.
fn cars_near(app: &mut App, p: Vec3, reach: f32) -> usize {
    let w = app.world_mut();
    w.query_filtered::<(&Transform, &Visibility), (With<AiCar>, Without<PoliceCar>)>().iter(w).filter(|(t, v)| **v != Visibility::Hidden && t.translation.distance(p) < reach).count()
}

/// A 100 km/h de una punta a otra: siempre hay ciudad debajo y tráfico alrededor, lo que queda atrás se
/// duerme aunque el cuerpo de quien conduce se quede donde subió, y ningún coche choca al ir y venir.
#[test]
fn driving_across_keeps_the_city_around_the_car() {
    let _turn = my_turn();
    if std::env::var_os("OC_CIUDAD").is_some() {
        return;
    }
    let [here, _] = ends();
    let mut app = game(here);
    settle(&mut app);
    let car = drive(&mut app, 60.0);
    let length = LONG as f32 * DISTRICT_SIZE_M;
    let (mut x, mut seen, mut samples) = (60.0, 0, 0);
    let start = std::time::Instant::now();
    while x < length - 40.0 {
        x += 27.8 / HZ as f32;
        *app.world_mut().get_mut::<Transform>(car).unwrap() = on_street(x);
        look(&mut app, on_street(x).translation);
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(1));
        assert!(is_awake(&app, city::zone(Vec3::new(x, 0.0, 128.0))), "en x = {x} no está puesto");
        for sim in &app.world().resource::<Traffic>().0 {
            assert_eq!(sim.collisions(), vec![], "en x = {x}");
        }
        samples += 1;
        seen += cars_near(&mut app, on_street(x).translation, 250.0);
    }
    println!("{samples} pasos en {:.1} s; de media, {:.1} coches a menos de 250 m", start.elapsed().as_secs_f32(), seen as f32 / samples as f32);
    settle(&mut app);
    assert!(seen > samples * 3, "la calle va vacía");
    assert!(!is_awake(&app, 0), "el distrito donde se subió al coche sigue puesto");
    // Ni un coche a la vista en lo dormido: los que no hacen falta esperan apartados.
    let w = app.world_mut();
    let lost: Vec<Vec3> = w.query_filtered::<(&Transform, &Visibility, &AiCar), Without<PoliceCar>>().iter(w).filter(|(_, v, _)| **v != Visibility::Hidden).map(|(t, ..)| t.translation).filter(|p| p.x < 2.0 * DISTRICT_SIZE_M).collect();
    assert!(lost.is_empty(), "{lost:?}");
}

fn patrols(app: &mut App) -> Vec<Vec3> {
    let w = app.world_mut();
    w.query_filtered::<&Transform, With<PoliceCar>>().iter(w).map(|t| t.translation).collect()
}

/// La policía llega por calles montadas aunque se la llame junto a lo dormido; si se huye lejos, el
/// distrito donde se quedó buscando se duerme y ella se retira.
#[test]
fn the_police_come_to_the_edge_and_leave_when_it_sleeps() {
    let _turn = my_turn();
    if std::env::var_os("OC_CIUDAD").is_some() {
        return;
    }
    let here = city::spot([100.0, 137.0], 0.15);
    open();
    let mut app = game(here);
    settle(&mut app);
    let edge = app.world().resource::<Districts>().awake().max().unwrap() as f32 * DISTRICT_SIZE_M + 200.0;
    let crime = city::spot([edge, 137.0], 0.0);
    app.world_mut().resource_mut::<Alert>().0.report(1, crime.to_array());
    let mut nearest = f32::INFINITY;
    for _ in 0..(60.0 * HZ) as u32 {
        app.update();
        for p in patrols(&mut app) {
            assert!(is_awake(&app, city::zone(p)) || p.distance(crime) < 300.0, "sale en lo dormido: {p}");
            assert!((p.y - city::ground(p)).abs() < 2.0, "a {} del suelo", p.y - city::ground(p));
            nearest = nearest.min(p.distance(crime));
        }
        if nearest < 40.0 {
            break;
        }
    }
    assert!(nearest < 40.0, "no llega: {nearest}");
    let [_, there] = ends();
    jump(&mut app, there);
    settle(&mut app);
    assert!(!is_awake(&app, city::zone(crime)));
    app.world_mut().resource_mut::<Alert>().0.clear();
    let mut left = usize::MAX;
    for _ in 0..(90.0 * HZ) as u32 {
        app.update();
        left = patrols(&mut app).len();
        if left == 0 {
            break;
        }
    }
    assert_eq!(left, 0, "no se retira");
}

/// Aro al que manda el encargo.
fn goal(app: &mut App, letter: char) -> Option<Vec3> {
    let w = app.world_mut();
    w.query_filtered::<(&Transform, &Blip), With<Marker>>().iter(w).find(|(_, b)| b.letter == letter).map(|(t, _)| t.translation)
}

/// Reparto entero, desde que se acepta hasta que se cobra: el coche espera sobre su calle y la entrega,
/// que puede caer en un distrito aún dormido, está puesta al llegar.
#[test]
fn a_delivery_works_across_districts() {
    let _turn = my_turn();
    if std::env::var_os("OC_CIUDAD").is_some() {
        return;
    }
    open();
    let job = city::spot(city::current().file.jobs.delivery.unwrap(), 0.15);
    let mut app = game(job);
    settle(&mut app);
    let money = app.world().resource::<Wallet>().0;
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyE);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    assert!(app.world().resource::<Mission>().0.is_some(), "no empieza");
    (0..60).for_each(|_| app.update());
    let pickup = goal(&mut app, 'C').expect("el coche tiene su aro");
    let w = app.world_mut();
    let (car, at) = w.query_filtered::<(Entity, &Transform), With<Vehicle>>().iter(w).map(|(e, t)| (e, t.translation)).min_by(|a, b| a.1.distance(pickup).total_cmp(&b.1.distance(pickup))).unwrap();
    assert!(at.distance(pickup) < 2.0 && at.y > city::ground(at), "el coche no está en su aro: {at}, {pickup}");
    app.world_mut().resource_mut::<Driving>().0 = Some(car);
    app.update();
    app.update();
    let to = goal(&mut app, 'E').expect("la entrega tiene su aro");
    app.world_mut().get_mut::<Transform>(car).unwrap().translation = to + Vec3::Y * 0.8;
    look(&mut app, to);
    for _ in 0..120 {
        app.update();
        if app.world().resource::<Mission>().0.is_none() {
            break;
        }
    }
    assert!(is_awake(&app, city::zone(to)));
    assert!(app.world().resource::<Wallet>().0 > money, "no se cobra");
}

/// Lo que cuesta un distrito montado.
#[derive(Default, Clone)]
struct Cost {
    entities: usize,
    /// Mallas puestas, y cuántas parejas distintas de malla y material: lo que no se puede juntar.
    draws: usize,
    kinds: std::collections::HashSet<(AssetId<Mesh>, Option<AssetId<StandardMaterial>>)>,
    /// De cerca, y de las versiones que solo se ven de lejos.
    triangles: usize,
    far: usize,
    /// Choques fijos y luces.
    solids: usize,
    lights: usize,
}

/// Lista lo que cuesta cada distrito de una ciudad instalada y los diez peores, sin gráfica:
/// `OC_CIUDAD=palma cargo test --release -p city_app --test distritos -- --ignored --nocapture what_each`.
#[test]
#[ignore = "no comprueba nada: es para medir"]
fn what_each_district_costs() {
    open();
    let c = city::current();
    let mut app = game(city::spot(c.file.start.at, 0.15));
    let mut all: Vec<Option<Cost>> = vec![None; c.zones.len()];
    let mut always = Cost::default();
    while let Some(next) = all.iter().position(Option::is_none) {
        let r = c.zones[next].rect();
        jump(&mut app, city::spot([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], 0.15));
        app.update();
        settle(&mut app);
        // Los modelos se leen aparte: hasta que dejan de llegar.
        let (mut last, mut calm) = (0, 0);
        while calm < 60 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(5));
            let now = app.world_mut().query::<&Mesh3d>().iter(app.world()).count();
            calm = if now == last { calm + 1 } else { 0 };
            last = now;
        }
        let awake: Vec<usize> = app.world().resource::<Districts>().awake().collect();
        assert!(awake.contains(&next));
        let w = app.world_mut();
        let mut now = vec![Cost::default(); all.len()];
        let mut common = Cost::default();
        let things: Vec<Entity> = w.query_filtered::<Entity, With<GlobalTransform>>().iter(w).collect();
        for e in things {
            let mut root = e;
            while let Some(up) = w.get::<ChildOf>(root) {
                root = up.parent();
            }
            let own = w.get::<OfDistrict>(root).map(|d| d.0);
            let cost = own.map_or(&mut common, |i| &mut now[i]);
            cost.entities += 1;
            cost.solids += usize::from(w.get::<Collider>(e).is_some() && w.get::<RigidBody>(root).is_none_or(|b| *b == RigidBody::Static));
            cost.lights += usize::from(w.get::<PointLight>(e).is_some() || w.get::<SpotLight>(e).is_some());
            let Some(mesh) = w.get::<Mesh3d>(e) else { continue };
            let triangles = w.resource::<Assets<Mesh>>().get(&mesh.0).map_or(0, |m| m.indices().map_or(m.count_vertices(), |i| i.len()) / 3);
            if w.get::<bevy::camera::visibility::VisibilityRange>(e).is_some_and(|r| r.start_margin.start > 0.0) {
                cost.far += triangles;
            } else {
                cost.draws += 1;
                cost.triangles += triangles;
                cost.kinds.insert((mesh.0.id(), w.get::<MeshMaterial3d<StandardMaterial>>(e).map(|m| m.0.id())));
            }
        }
        for i in awake {
            all[i].get_or_insert_with(|| std::mem::take(&mut now[i]));
        }
        always = common;
    }
    let near = |i: usize| {
        let r = c.zones[i].rect();
        let mid = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
        (0..c.zones.len()).filter(|k| { let r = c.zones[*k].rect(); city_stream::gap([r[0], r[1]], mid) <= city_proto::data::loading().squares.mid.on }).collect::<Vec<_>>()
    };
    // Lo peor que se llega a tener montado a la vez, a la distancia de siempre.
    let worst = (0..all.len()).map(|i| {
        let own: Vec<&Cost> = near(i).into_iter().map(|k| all[k].as_ref().unwrap()).collect();
        (own.iter().map(|c| c.triangles).sum::<usize>(), own.iter().map(|c| c.draws).sum::<usize>(), own.iter().map(|c| c.entities).sum::<usize>(), own.len(), c.zones[i].coord)
    }).max_by_key(|w| (w.1, w.0)).unwrap();
    let row = |name: &str, c: &Cost| println!("| {name} | {} | {} | {} | {} | {} | {} | {} |", c.entities, c.draws, c.kinds.len(), c.triangles / 1000, c.far / 1000, c.solids, c.lights);
    println!("\n{}: {} distritos\n", c.id, all.len());
    println!("| Distrito | Entidades | Mallas puestas | Distintas | Miles de triángulos | De lejos | Choques | Luces |\n| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    let mut all: Vec<(String, Cost)> = c.zones.iter().zip(all).map(|(z, c)| (format!("{}, {}", z.coord.x, z.coord.z), c.unwrap())).collect();
    all.sort_by_key(|(_, c)| std::cmp::Reverse((c.kinds.len(), c.triangles)));
    all.iter().take(10).for_each(|(n, c)| row(n, c));
    let total = all.iter().fold(Cost::default(), |mut t, (_, c)| {
        (t.entities, t.draws, t.triangles, t.far, t.solids, t.lights) = (t.entities + c.entities, t.draws + c.draws, t.triangles + c.triangles, t.far + c.far, t.solids + c.solids, t.lights + c.lights);
        t.kinds.extend(&c.kinds);
        t
    });
    row("Todos", &total);
    row("Siempre", &always);
    println!("\nLo más que se tiene montado a la vez, desde el distrito {}, {}: {} distritos, {} entidades, {} mallas y {} mil triángulos.", worst.4.x, worst.4.z, worst.3, worst.2, worst.1, worst.0 / 1000);
}

/// Lo que tarda un fotograma de lógica y física, sin dibujar, y lo que se nota al cruzar la ciudad. Con
/// `OC_MODELO=<uno.glb,otro.glb>`, la tira lleva esos modelos en cada distrito.
#[test]
#[ignore = "no comprueba nada: es para medir"]
fn how_long_a_frame_takes() {
    open();
    let [here, there] = ends();
    let start = std::time::Instant::now();
    let mut app = game(here);
    settle(&mut app);
    println!("abrir: {:.2} s", start.elapsed().as_secs_f32());
    let frames = |app: &mut App, n: usize| {
        let mut ms: Vec<f32> = (0..n).map(|_| { let t = std::time::Instant::now(); app.update(); t.elapsed().as_secs_f32() * 1e3 }).collect();
        ms.sort_by(f32::total_cmp);
        (ms[n / 2], ms[n * 99 / 100], ms[n - 1])
    };
    (0..200).for_each(|_| app.update());
    println!("quieto (mediana, peor de cien y máximo, en ms): {:.2?}", frames(&mut app, 900));
    // De punta a punta a 100 km/h, sin tocar el suelo.
    let steps = (here.distance(there) / 28.0 * HZ as f32) as usize;
    let mut ms = Vec::new();
    for k in 0..steps {
        jump(&mut app, here.lerp(there, k as f32 / steps as f32) + Vec3::Y * 30.0);
        let t = std::time::Instant::now();
        app.update();
        ms.push(t.elapsed().as_secs_f32() * 1e3);
    }
    let whole: f32 = ms.iter().sum();
    let mut slow: Vec<usize> = (0..steps).collect();
    slow.sort_by(|a, b| ms[*b].total_cmp(&ms[*a]));
    println!("los peores: {}", slow[..12.min(steps)].iter().map(|k| format!("{:.1} ms en el {k}", ms[*k])).collect::<Vec<_>>().join(", "));
    ms.sort_by(f32::total_cmp);
    println!("cruzándola, {steps} fotogramas: mediana {:.2}, peor de cien {:.2}, máximo {:.2}, {} de más de 8 ms; {:.1} s en total", ms[steps / 2], ms[steps * 99 / 100], ms[steps - 1], ms.iter().filter(|m| **m > 8.0).count(), whole / 1e3);
    let w = app.world_mut();
    println!("choques: {}, entidades: {}", w.query::<&Collider>().iter(w).count(), w.query::<()>().iter(w).count());
}

// ------------------------------------------------------------------ el servidor MCP

/// Lo que pone el resto del juego y usan las herramientas.
fn game_for_an_agent(at: Vec3, real_cars: bool) -> App {
    let mut app = game_with(at, real_cars);
    app.init_resource::<city_app::settings::Settings>()
        .init_resource::<city_app::menu::Menu>()
        .init_resource::<city_app::wanted::PendingReports>()
        .insert_resource(city_app::weather::Front::new(false, false))
        .init_resource::<city_render::weather::Ambience>()
        .add_message::<city_app::wanted::Crime>()
        .add_message::<gameplay::people::PlayerHurt>()
        .add_message::<gameplay::health::PlayerDied>()
        .add_message::<gameplay::cars::Carjacked>()
        .init_resource::<gameplay::player::Crouching>()
        // Quien lee las teclas pone también el freno a los coches vacíos.
        .add_systems(Update, (gameplay::player::player_input, gameplay::health::health_system, city_app::boarding::enter_exit_vehicle));
    settle(&mut app);
    app
}

/// Pide algo como un agente y espera lo que tarde. El error, con su código.
fn ask(app: &mut App, name: &str, args: Value) -> Result<Value, &'static str> {
    use city_app::mcp::{commands::Step, schema::Args, tools};
    let tool = tools::find(name).unwrap_or_else(|| panic!("no existe {name}"));
    let args = Args::check(tool.params, args).unwrap_or_else(|why| panic!("{name}: {why}"));
    let done = |app: &mut App| -> Result<Value, city_app::mcp::commands::ToolError> {
        let mut poll = match tool.start(app.world_mut(), &args)? {
            Step::Done(s) => return Ok(s.data),
            Step::Wait(poll) => poll,
        };
        let start = std::time::Instant::now();
        loop {
            app.update();
            if let Some(outcome) = poll(app.world_mut()) {
                return outcome.map(|s| s.data);
            }
            assert!(start.elapsed() < tool.patience, "{name} no contesta");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    done(app).map_err(|e| {
        println!("{name}: {e}");
        e.code.key()
    })
}

fn hp(app: &App) -> f32 {
    app.world().resource::<PlayerHealth>().hp
}

fn run(app: &mut App, frames: usize) {
    (0..frames).for_each(|_| app.update());
}

/// Va, viene y se cambia de vida, dinero, armas, hora y tiempo. Lo que no puede ser no cambia nada.
#[test]
fn an_agent_moves_and_changes_the_player() {
    let _turn = my_turn();
    if std::env::var_os("OC_CIUDAD").is_some() {
        return;
    }
    let [here, there] = ends();
    let mut app = game_for_an_agent(here, false);
    let s = ask(&mut app, "get_state", json!({})).unwrap();
    assert_eq!((&s["city"]["name"], &s["mode"], &s["player"]["on_foot"]), (&json!("Tira"), &json!("jugando"), &json!(true)));
    assert!((s["player"]["position"]["x"].as_f64().unwrap() - here.x as f64).abs() < 1.0);

    // Lejos, a un distrito que estaba dormido, mirando al este.
    let far = json!({ "x": there.x, "z": there.z, "yaw": 90, "pitch": 10 });
    assert!(ask(&mut app, "teleport_player", far.clone()).is_ok());
    settle(&mut app);
    run(&mut app, 60);
    let p = me(&mut app);
    assert!(p.xz().distance(there.xz()) < 1.0 && (0.3..2.0).contains(&(p.y - city::ground(p))), "{p}");
    let w = app.world_mut();
    let cam = w.query::<&MainCamera>().single(w).unwrap();
    assert!((cam.yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-3 && (cam.pitch - 10f32.to_radians()).abs() < 1e-3);
    assert_eq!(ask(&mut app, "teleport_player", json!({ "x": 50_000, "z": 0 })), Err("E_OUT_OF_BOUNDS"));
    assert_eq!(ask(&mut app, "teleport_player", json!({ "x": there.x, "z": there.z, "y": -80 })), Err("E_OUT_OF_BOUNDS"));
    assert!(me(&mut app).distance(p) < 0.5);
    // Dentro de una caja maciza no se queda: al hueco más cercano.
    let boxed = (LONG - 1) as f32 * DISTRICT_SIZE_M + 60.0;
    let s = ask(&mut app, "teleport_player", json!({ "x": boxed, "z": 180 })).unwrap();
    assert!((3.0..10.0).contains(&s["off_by"].as_f64().unwrap()), "{s}");
    // Subir y volver al suelo antes de caer no hace daño.
    *app.world_mut().resource_mut::<PlayerHealth>() = PlayerHealth::default();
    ask(&mut app, "teleport_player", json!({ "x": there.x, "z": there.z, "y": city::ground(there) + 60.0 })).unwrap();
    run(&mut app, 60);
    ask(&mut app, "teleport_player", far).unwrap();
    run(&mut app, 60);
    assert_eq!(hp(&app), 100.0);

    assert_eq!(ask(&mut app, "set_money", json!({ "mode": "set", "amount": 1000 })).unwrap()["money"], 1000);
    assert_eq!(ask(&mut app, "set_money", json!({ "mode": "add", "amount": -200 })).unwrap(), json!({ "money": 800, "before": 1000 }));
    for amount in [-801, u32::MAX as i64] {
        assert_eq!(ask(&mut app, "set_money", json!({ "mode": "add", "amount": amount })), Err("E_INVALID_PARAMS"));
    }
    assert_eq!(app.world().resource::<Wallet>().0, 800);

    assert_eq!(ask(&mut app, "set_player_health", json!({ "hp": 40, "armor": 5 })).unwrap(), json!({ "hp": 40.0, "armor": 5.0 }));
    assert_eq!(ask(&mut app, "set_player_health", json!({})), Err("E_INVALID_PARAMS"));
    assert_eq!(ask(&mut app, "damage_player", json!({ "amount": 15 })).unwrap(), json!({ "hp": 30.0, "armor": 0.0, "died": false }));
    let s = ask(&mut app, "respawn_player", json!({})).unwrap();
    assert_eq!(s["health"]["hp"], 100.0);
    settle(&mut app);
    assert!(me(&mut app).xz().distance(here.xz()) < 12.0, "vuelve al principio");

    let s = ask(&mut app, "give_weapon", json!({ "weapon": "rifle", "ammo": 10, "reserve": 50 })).unwrap();
    assert_eq!((&s["in_hand"]["weapon"], &s["in_hand"]["ammo"], &s["in_hand"]["reserve"]), (&json!("rifle"), &json!(10), &json!(50)));
    assert_eq!(ask(&mut app, "give_weapon", json!({ "weapon": "pistol", "ammo": 13 })), Err("E_INVALID_PARAMS"));

    ask(&mut app, "set_clock", json!({ "hour": 22, "minute": 30 })).unwrap();
    assert_eq!(app.world().resource::<Clock>().0, 22.5 * 3600.0);
    assert_eq!(ask(&mut app, "set_weather", json!({ "rain": true })).unwrap()["raining"], true);
    assert_eq!(ask(&mut app, "set_weather", json!({ "rain": false })).unwrap()["raining"], false);

    // En pausa se puede mirar y tocar lo sencillo; lo que hace la simulación, no.
    app.world_mut().resource_mut::<Paused>().active = true;
    assert_eq!(ask(&mut app, "get_state", json!({})).unwrap()["mode"], "pausa");
    assert!(ask(&mut app, "set_money", json!({ "mode": "set", "amount": 7 })).is_ok());
    assert_eq!(ask(&mut app, "start_job", json!({ "job": "survive" })), Err("E_PAUSED"));
    assert_eq!(ask(&mut app, "teleport_player", json!({ "x": there.x, "z": there.z })).unwrap()["loaded"], false);
    app.world_mut().resource_mut::<Paused>().active = false;
    assert_eq!(ask(&mut app, "take_screenshot", json!({})), Err("E_UNSUPPORTED"), "aquí no hay ventana");
    app.world_mut().resource_mut::<city_app::menu::Menu>().open(city_app::menu::Screen::Title);
    for (name, args) in [("get_state", json!({})), ("set_money", json!({ "mode": "set", "amount": 1 }))] {
        assert_eq!(ask(&mut app, name, args), Err("E_NO_GAME"));
    }
    assert_eq!(ask(&mut app, "get_capabilities", json!({})).unwrap()["mode"], "titulo");
}

#[test]
fn an_agent_uses_vehicles() {
    let _turn = my_turn();
    if std::env::var_os("OC_CIUDAD").is_some() {
        return;
    }
    let [here, there] = ends();
    let mut app = game_for_an_agent(here, false);
    // Al otro lado de la acera, donde no hay nada.
    let (x, z) = (here.x + 6.0, 145.0);
    let new = json!({ "x": x, "z": z, "yaw": 90, "model": "deportivo", "color": "rojo" });
    let car = ask(&mut app, "spawn_vehicle", new.clone()).unwrap();
    let id = car["id"].as_str().unwrap().to_owned();
    assert_eq!((&car["driven_by"], &car["spawned_by_mcp"]), (&json!("nobody"), &json!(true)));
    assert!((car["heading"].as_f64().unwrap() - 90.0).abs() < 1.0, "{car}");
    assert_eq!(car["paint"], "rojo");
    run(&mut app, 60);
    assert_eq!(ask(&mut app, "spawn_vehicle", new), Err("E_CONFLICT"), "ahí ya hay uno");
    assert_eq!(ask(&mut app, "spawn_vehicle", json!({ "x": there.x, "z": 145 })), Err("E_NOT_LOADED"));
    assert_eq!(ask(&mut app, "spawn_vehicle", json!({ "x": x, "z": 150, "model": "platillo" })), Err("E_NOT_FOUND"));
    let near = ask(&mut app, "find_entities", json!({ "category": "vehicle", "radius": 40 })).unwrap();
    let found = near["items"].as_array().unwrap().iter().find(|v| v["id"] == *id).expect("lo encuentra");
    let at = &found["position"];
    assert!((at["x"].as_f64().unwrap() - x as f64).abs() < 1.0 && (at["z"].as_f64().unwrap() - z as f64).abs() < 1.0, "se queda donde se pone: {found}");

    let s = ask(&mut app, "enter_vehicle", json!({ "id": id })).unwrap();
    assert_eq!(s["vehicle"]["driven_by"], "player");
    let driven = app.world().resource::<Driving>().0.unwrap();
    assert_eq!(ask(&mut app, "enter_vehicle", json!({})), Err("E_CONFLICT"));
    assert_eq!(ask(&mut app, "despawn_vehicle", json!({ "id": id })), Err("E_CONFLICT"), "se está conduciendo");
    // Conduciendo, el coche va con quien juega.
    let s = ask(&mut app, "teleport_player", json!({ "x": x + 25.0, "z": z, "yaw": 0 })).unwrap();
    assert_eq!(s["in_vehicle"], json!(id));
    let t = *app.world().get::<Transform>(driven).unwrap();
    assert!((t.translation.x - x - 25.0).abs() < 1.5 && (t.rotation * Vec3::NEG_Z).z < -0.98, "{t:?}");
    ask(&mut app, "exit_vehicle", json!({})).unwrap();
    assert!(app.world().resource::<Driving>().0.is_none() && me(&mut app).distance(t.translation) < 4.0);

    for (args, health) in [(json!({ "id": id, "health": 0.5 }), 0.5), (json!({ "id": id, "health": 0.8 }), 0.8), (json!({ "id": id, "repair": true }), 1.0)] {
        let s = ask(&mut app, "set_vehicle_damage", args).unwrap();
        assert!((s["health"].as_f64().unwrap() - health).abs() < 0.02, "{s}");
    }
    assert_eq!(ask(&mut app, "set_vehicle_damage", json!({ "id": id })), Err("E_INVALID_PARAMS"));
    let s = ask(&mut app, "teleport_vehicle", json!({ "id": id, "x": x, "z": z })).unwrap();
    assert!((s["position"]["x"].as_f64().unwrap() - x as f64).abs() < 0.5);
    // Los del tráfico no se tocan.
    let w = app.world_mut();
    let taken = w.query_filtered::<Entity, With<AiCar>>().iter(w).next().unwrap().to_bits().to_string();
    assert_eq!(ask(&mut app, "despawn_vehicle", json!({ "id": taken })), Err("E_UNSUPPORTED"));
    assert!(ask(&mut app, "despawn_vehicle", json!({ "id": id })).is_ok());
    assert_eq!(ask(&mut app, "get_vehicle", json!({ "id": id })), Err("E_NOT_FOUND"));
    run(&mut app, 5);
}

/// Los materiales de todo lo que cuelga de `e`.
fn coats(app: &mut App, e: Entity) -> std::collections::HashSet<AssetId<StandardMaterial>> {
    let w = app.world_mut();
    let mut kids = w.query::<&Children>();
    let (mut todo, mut found) = (vec![e], std::collections::HashSet::new());
    while let Some(e) = todo.pop() {
        found.extend(w.get::<MeshMaterial3d<StandardMaterial>>(e).map(|m| m.0.id()));
        todo.extend(kids.get(w, e).into_iter().flatten());
    }
    found
}

/// Color, mejoras del taller y velocidad, en un coche aparcado y en el que se conduce.
#[test]
fn an_agent_paints_tunes_and_pushes_a_vehicle() {
    let _turn = my_turn();
    if std::env::var_os("OC_CIUDAD").is_some() {
        return;
    }
    let [here, _] = ends();
    let mut app = game_for_an_agent(here, true);    let (x, z) = (here.x + 6.0, 145.0);
    let cars: Vec<Value> = ["utilitario", "berlina", "todoterreno", "deportivo"].into_iter().flat_map(|class| ask(&mut app, "list_vehicle_models", json!({ "class": class, "limit": 200 })).unwrap()["models"].as_array().unwrap().clone()).collect();
    let count = |m: &&Value| m["colors"].as_array().unwrap().len();
    let (many, single) = (cars.iter().find(|m| count(m) > 2).unwrap(), cars.iter().find(|m| count(m) == 1).unwrap());

    let car = ask(&mut app, "spawn_vehicle", json!({ "x": x, "z": z, "yaw": 90, "model": many["id"] })).unwrap();
    assert_eq!(car["colors"], many["colors"]);
    let id = car["id"].clone();
    let e = Entity::from_bits(id.as_str().unwrap().parse().unwrap());
    let names: Vec<&str> = many["colors"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    let mut seen = Vec::new();
    for name in &names {
        assert_eq!(ask(&mut app, "set_vehicle_color", json!({ "id": id, "color": name })).unwrap()["paint"], **name);
        seen.push(coats(&mut app, e));
    }
    // Solo cambia la chapa: un material se va y viene otro.
    assert_eq!(seen[0].symmetric_difference(&seen[1]).count(), 2);
    assert_eq!(ask(&mut app, "set_vehicle_color", json!({ "id": id, "color": "fucsia" })), Err("E_UNSUPPORTED"));
    assert_eq!(coats(&mut app, e), seen[names.len() - 1], "si no lo hay, se queda como estaba");

    // Las mejoras son las del taller, sin pagar, y no se suman al pedirlas dos veces.
    let spec = |app: &App| *app.world().get::<VehicleSpec>(e).unwrap();
    let (stock, money) = (spec(&app), app.world().resource::<Wallet>().0);
    for _ in 0..2 {
        let s = ask(&mut app, "tune_vehicle", json!({ "id": id, "engine": 3, "armour": 2 })).unwrap();
        assert_eq!(s["upgrades"], json!({ "engine": 3, "tyres": 0, "armour": 2, "nitro": 0 }));
        let whole = city_app::shop::Parts { engine: 3, armour: 2, ..default() }.fit(stock);
        assert!(whole.max_speed_ms > stock.max_speed_ms && spec(&app) == whole);
    }
    // Lo que no se dice se queda; con 0 se quita.
    assert_eq!(ask(&mut app, "tune_vehicle", json!({ "id": id, "engine": 0, "nitro": 1 })).unwrap()["upgrades"], json!({ "engine": 0, "tyres": 0, "armour": 2, "nitro": 1 }));
    ask(&mut app, "tune_vehicle", json!({ "id": id, "nitro": 0, "armour": 0 })).unwrap();
    assert_eq!((spec(&app), app.world().resource::<Wallet>().0), (stock, money));
    assert_eq!(ask(&mut app, "tune_vehicle", json!({ "id": id })), Err("E_INVALID_PARAMS"));

    // Un empujón: 36 km/h hacia donde mira. Aparcado lleva el freno puesto y se para solo.
    run(&mut app, 60);
    let at = |app: &App| app.world().get::<Transform>(e).unwrap().translation;
    let from = at(&app);
    let s = ask(&mut app, "set_vehicle_velocity", json!({ "id": id, "speed_kmh": 36 })).unwrap();
    assert!((20.0..40.0).contains(&s["speed_kmh"].as_f64().unwrap()), "{s}");
    run(&mut app, 180);
    let went = at(&app) - from;
    assert!(went.x > 1.5 && went.z.abs() < 1.0, "{went}");
    assert!(app.world().get::<LinearVelocity>(e).unwrap().length() < 0.5);

    // El que se conduce, sin decir cuál. Pararlo en seco no es un golpe.
    assert_eq!(ask(&mut app, "set_vehicle_velocity", json!({ "speed_kmh": 10 })), Err("E_NOT_FOUND"), "a pie");
    ask(&mut app, "enter_vehicle", json!({ "id": id })).unwrap();
    ask(&mut app, "set_vehicle_velocity", json!({ "speed_kmh": 60 })).unwrap();
    run(&mut app, 10);
    let s = ask(&mut app, "set_vehicle_velocity", json!({ "speed_kmh": 0 })).unwrap();
    assert!(s["speed_kmh"].as_f64().unwrap().abs() < 5.0 && s["health"] == 1.0, "{s}");
    run(&mut app, 30);
    assert_eq!(hp(&app), 100.0);
    ask(&mut app, "exit_vehicle", json!({})).unwrap();

    // Lo que no se puede: un solo color, sin nitro, calcinado, del tráfico o en pausa.
    let car = ask(&mut app, "spawn_vehicle", json!({ "x": x - 20.0, "z": z, "yaw": 90, "model": single["id"] })).unwrap();
    assert_eq!(ask(&mut app, "set_vehicle_color", json!({ "id": car["id"], "color": "fucsia" })), Err("E_UNSUPPORTED"));
    let slow = ask(&mut app, "spawn_vehicle", json!({ "x": x - 30.0, "z": z, "yaw": 90, "model": "patinete" })).unwrap();
    assert_eq!(ask(&mut app, "tune_vehicle", json!({ "id": slow["id"], "nitro": 1 })), Err("E_UNSUPPORTED"));
    app.world_mut().resource_mut::<Paused>().active = true;
    assert_eq!(ask(&mut app, "set_vehicle_velocity", json!({ "id": id, "speed_kmh": 10 })), Err("E_PAUSED"));
    app.world_mut().resource_mut::<Paused>().active = false;
    app.world_mut().entity_mut(e).insert(gameplay::blast::Wreck(0.0));
    let w = app.world_mut();
    let taken = w.query_filtered::<Entity, With<AiCar>>().iter(w).next().unwrap().to_bits().to_string();
    for (name, args) in [("set_vehicle_color", json!({ "color": names[0] })), ("tune_vehicle", json!({ "engine": 1 })), ("set_vehicle_velocity", json!({ "speed_kmh": 10 }))] {
        for (id, code) in [(id.clone(), "E_CONFLICT"), (json!(taken), "E_UNSUPPORTED")] {
            let mut args = args.clone();
            args["id"] = id;
            assert_eq!(ask(&mut app, name, args), Err(code), "{name}");
        }
    }
}

#[test]
fn an_agent_calls_the_police_takes_jobs_and_saves() {
    let _turn = my_turn();
    if std::env::var_os("OC_CIUDAD").is_some() {
        return;
    }
    let [here, there] = ends();
    let mut app = game_for_an_agent(here, false);
    assert_eq!(ask(&mut app, "set_wanted_level", json!({ "level": 3 })).unwrap()["level"], 3);
    assert_eq!(ask(&mut app, "start_job", json!({ "job": "delivery" })), Err("E_CONFLICT"), "con la policía detrás");
    ask(&mut app, "set_wanted_level", json!({ "level": 0 })).unwrap();
    run(&mut app, 30);
    assert_eq!(app.world().resource::<Alert>().0.level, 0);

    assert_eq!(ask(&mut app, "dispatch_police", json!({ "x": here.x + 60.0, "z": here.z, "level": 2 })).unwrap()["level"], 2);
    for _ in 0..(20.0 * HZ) as usize {
        if !patrols(&mut app).is_empty() {
            break;
        }
        app.update();
    }
    assert!(!patrols(&mut app).is_empty(), "no sale nadie");
    run(&mut app, 120);
    assert!(ask(&mut app, "clear_police", json!({})).unwrap()["patrol_cars_removed"].as_u64().unwrap() > 0);
    assert!(patrols(&mut app).is_empty());
    run(&mut app, 120);
    assert!(patrols(&mut app).is_empty() && app.world().resource::<Alert>().0.level == 0);

    let money = app.world().resource::<Wallet>().0;
    assert_eq!(ask(&mut app, "start_job", json!({ "job": "race" })), Err("E_UNSUPPORTED"), "en esta ciudad no hay");
    assert_eq!(ask(&mut app, "start_job", json!({ "job": "survive" })).unwrap()["job"], "survive");
    assert_eq!(app.world().resource::<Alert>().0.level, 5);
    assert_eq!(ask(&mut app, "set_wanted_level", json!({ "level": 0 })), Err("E_CONFLICT"), "las fija el encargo");
    assert_eq!(ask(&mut app, "start_job", json!({ "job": "delivery" })), Err("E_CONFLICT"));
    assert_eq!(ask(&mut app, "cancel_job", json!({})).unwrap(), json!({ "active": false }));
    assert_eq!((app.world().resource::<Wallet>().0, app.world().resource::<Alert>().0.level), (money, 0), "dejarlo no se cobra");
    assert_eq!(ask(&mut app, "cancel_job", json!({})), Err("E_NOT_FOUND"));

    ask(&mut app, "set_money", json!({ "mode": "set", "amount": 4321 })).unwrap();
    ask(&mut app, "save_game", json!({})).unwrap();
    assert_eq!(ask(&mut app, "get_save_info", json!({})).unwrap()["money"], 4321);
    ask(&mut app, "set_money", json!({ "mode": "set", "amount": 1 })).unwrap();
    ask(&mut app, "teleport_player", json!({ "x": there.x, "z": there.z })).unwrap();
    ask(&mut app, "load_game", json!({})).unwrap();
    assert_eq!(app.world().resource::<Wallet>().0, 4321);
    assert!(me(&mut app).xz().distance(here.xz()) < 12.0);
    settle(&mut app);

    let me = me(&mut app);
    assert_eq!(ask(&mut app, "explode_at", json!({ "x": me.x + 2.0, "z": me.z })), Err("E_CONFLICT"), "alcanzaría a quien juega");
    ask(&mut app, "explode_at", json!({ "x": me.x + 40.0, "z": me.z })).unwrap();
    run(&mut app, 30);
    assert_eq!(hp(&app), 100.0);
    app.insert_resource(city_app::tourist::Tourist::default());
    assert_eq!(ask(&mut app, "set_money", json!({ "mode": "set", "amount": 1 })), Err("E_CONFLICT"), "de turista no hay dinero");
}
