//! Criterio F1 (documento 06 §1): el personaje entra en el piloto por la puerta y sube por la
//! escalera, con física real (Avian3D + Tnua) sobre los `.glb` del piloto, sin ventana.

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::city::CityFilesPlugin;
use city_app::parcel::{spawn_parcel, PILOT_HEIGHT_M};
use city_physics::character::{spawn_player, CharacterPlugin, CharacterSchemeConfig, MoveIntent, PlayerCharacter};
use city_proto::ParcelManifest;
use city_sim::ParcelSim;
use city_stream::*;
use city_types::WorldDelta;
use std::time::Duration;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
const CITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo");
const HZ: f64 = 60.0;

fn app_with_player(feet: Vec3) -> App {
    let mut app = App::new();
    app.add_plugins(CityFilesPlugin(CITY.into())).add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: ASSETS.into(), ..default() },
        TransformPlugin,
        bevy::mesh::MeshPlugin,
        bevy::image::ImagePlugin::default(),
        bevy::camera::visibility::VisibilityPlugin,
        bevy::world_serialization::WorldSerializationPlugin,
        bevy::gltf::GltfPlugin::default(),
        PhysicsPlugins::default(),
    ))
    .add_plugins((CityStreamPlugin, city_physics::CityPhysicsPlugin, city_render::CityRenderPlugin, CharacterPlugin))
    .add_plugins(city_app::layers::LayersPlugin)
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / HZ)))
    .insert_resource(ViewerPos([32.0, 1.7, 10.0]));
    let m = std::fs::read_to_string(format!("{CITY}/parcels/d0_0_m01_01/manifest.toml")).unwrap();
    let sim = ParcelSim::from_manifest(&ParcelManifest::from_toml(&m).unwrap(), "d0_0_m01_01").unwrap();
    app.add_systems(
        Startup,
        move |mut commands: Commands,
              assets: Res<AssetServer>,
              mut parcels: ResMut<LoadedParcels>,
              mut cfg: ResMut<Assets<CharacterSchemeConfig>>| {
            spawn_parcel(&mut commands, &assets, &sim, PILOT_HEIGHT_M);
            parcels.0.insert(sim.id, sim.clone());
            commands.spawn(city_physics::ground());
            // Acera norte de la manzana (módulo vial mz = 0): z 13..16, 0,15 m.
            commands.spawn((RigidBody::Static, Collider::cuboid(64.0, 0.15, 3.0), Transform::from_xyz(32.0, 0.075, 14.5)));
            spawn_player(&mut commands, &mut cfg, feet);
        },
    );
    app.finish();
    app.cleanup();
    // Esperar a que los .glb estén instanciados y los colisionadores creados.
    for _ in 0..3000 {
        app.update();
        let w = app.world_mut();
        let tagged = w.query_filtered::<(), (With<LayerTagged>, Without<LayerPart>)>().iter(w).count();
        let cols = w.query_filtered::<(), (With<StructCollider>, With<Collider>)>().iter(w).count();
        if tagged == ParcelLayer::ALL.len() && cols == 29 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    app
}

fn walk(app: &mut App, dir: Vec3, seconds: f64) -> Vec3 {
    for _ in 0..(seconds * HZ) as u32 {
        let w = app.world_mut();
        for mut i in w.query_filtered::<&mut MoveIntent, With<PlayerCharacter>>().iter_mut(w) {
            *i = MoveIntent { direction: dir, run: false, jump: false, crouch: false };
        }
        app.update();
    }
    let w = app.world_mut();
    w.query_filtered::<&Transform, With<PlayerCharacter>>().single(w).unwrap().translation
}

fn set_door(app: &mut App, open: bool) {
    let mut parcels = app.world_mut().resource_mut::<LoadedParcels>();
    let p = parcels.0.values_mut().next().unwrap();
    let d = WorldDelta::DoorStateChanged { parcel_id: p.id, portal_uid: 1, is_open: open };
    p.apply(&d, 0.5).unwrap();
}

#[test]
fn closed_door_blocks_and_open_door_lets_player_in() {
    let mut app = app_with_player(Vec3::new(32.0, 0.15, 14.0));
    let p = walk(&mut app, Vec3::Z, 1.0);
    assert!((p.y - 1.15).abs() < 0.15, "de pie sobre la acera: centro a {p}");
    let p = walk(&mut app, Vec3::Z, 6.0);
    assert!(p.z < 20.0, "la puerta cerrada debe bloquear: {p}");
    set_door(&mut app, true);
    let p = walk(&mut app, Vec3::Z, 4.0);
    assert!(p.z > 22.0, "con la puerta abierta debe entrar: {p}");
}

#[test]
fn player_climbs_stairs_to_level_2() {
    // Pie del tramo 1 (nav_link_1_a, local (-8.5, 0, 5.5) → mundo (23.5, 0, 37.5)).
    let mut app = app_with_player(Vec3::new(23.5, 0.0, 37.5));
    let p = walk(&mut app, Vec3::X, 7.0);
    assert!((p.y - 4.5).abs() < 0.2, "planta 1 (3,5 m): centro a {p}");
    // Rodear el hueco de escalera por el forjado de la planta 1 hasta el pie del tramo 2.
    walk(&mut app, Vec3::Z, 1.0);
    let p = walk(&mut app, -Vec3::X, 7.5);
    assert!((p.y - 4.5).abs() < 0.2 && p.x < 24.0, "rodeo por la planta 1: {p}");
    walk(&mut app, -Vec3::Z, 1.0);
    let p = walk(&mut app, Vec3::X, 8.0);
    assert!((p.y - 8.0).abs() < 0.2, "planta 2 (7,0 m): centro a {p}");
}

/// Corriendo escaleras arriba pisa los peldaños: si pareciera que va por el aire, el muñeco subiría
/// con las piernas de saltar.
#[test]
fn running_upstairs_keeps_the_feet_on_the_steps() {
    use city_physics::character::{on_ground, CharacterController};
    let mut app = app_with_player(Vec3::new(23.5, 0.0, 37.5));
    walk(&mut app, Vec3::ZERO, 0.5);
    let (mut now, mut longest, mut top) = (0, 0, 0.0_f32);
    for _ in 0..(2.5 * HZ) as u32 {
        let w = app.world_mut();
        for mut i in w.query_filtered::<&mut MoveIntent, With<PlayerCharacter>>().iter_mut(w) {
            *i = MoveIntent { direction: Vec3::X, run: true, jump: false, crouch: false };
        }
        app.update();
        let w = app.world_mut();
        let (at, ctrl) = w.query::<(&Transform, &CharacterController)>().single(w).unwrap();
        now = if on_ground(ctrl) { 0 } else { now + 1 };
        (longest, top) = (longest.max(now), top.max(at.translation.y));
    }
    assert!(top > 4.2, "no ha llegado arriba: {top}");
    assert!(longest as f64 / HZ < 0.1, "{longest} pasos seguidos sin pisar");
}

#[test]
fn live_collapse_spawns_debris_that_falls_asleep() {
    let mut app = app_with_player(Vec3::new(32.0, 0.15, 14.0));
    {
        let mut parcels = app.world_mut().resource_mut::<LoadedParcels>();
        let p = parcels.0.values_mut().next().unwrap();
        let d = WorldDelta::WallBreached { parcel_id: p.id, node_id: city_types::StructuralNodeId(100), impulse: [0.0; 3] };
        p.apply(&d, 0.5).unwrap();
    }
    // El colapso es progresivo: el forjado cruje ~0,13 s antes de romperse.
    walk(&mut app, Vec3::ZERO, 0.5);
    let w = app.world_mut();
    let n = w.query::<&Debris>().iter(w).count();
    // Sin tick de simulación no se resuelve la cascada: solo colapsa el forjado 100.
    // Los fragmentos se muestrean sobre su superficie con techo por nodo
    // (city_physics::debris::DEBRIS_MAX_PER_NODE), no rellenan su caja.
    assert!(
        (40..=city_physics::debris::DEBRIS_MAX_PER_NODE).contains(&n),
        "escombros creados: {n}"
    );
    walk(&mut app, Vec3::ZERO, 15.0);
    let w = app.world_mut();
    let (total, asleep, below) = w.query::<(&Debris, &Transform, Has<Sleeping>)>().iter(w).fold((0, 0, 0), |(t, s, b), (_, tf, sl)| {
        (t + 1, s + sl as usize, b + (tf.translation.y < -0.5) as usize)
    });
    eprintln!("escombros: {total}, en reposo: {asleep}");
    assert_eq!(below, 0, "ningún escombro atraviesa el suelo");
    assert!(asleep * 10 >= total * 9, "≥ 90 % en reposo tras 15 s: {asleep}/{total}");
}

#[test]
fn interact_finds_door_only_within_range() {
    use bevy::camera::primitives::Aabb;
    use bevy::ecs::system::RunSystemOnce;
    let mut app = app_with_player(Vec3::new(32.0, 0.15, 14.0));
    walk(&mut app, Vec3::ZERO, 0.2);
    let find = |app: &mut App, pos: Vec3| {
        app.world_mut()
            .run_system_once(move |f: Query<(&PortalPart, &Children)>, p: Query<(&Aabb, &GlobalTransform)>| {
                city_app::player::nearest_door(pos, &f, &p).map(|d| d.uid)
            })
            .unwrap()
    };
    // Puerta en mundo (32, 0, 20): portal 1, local (0, 0, −12) con la parcela centrada en (32, 32).
    assert_eq!(find(&mut app, Vec3::new(32.0, 1.0, 19.0)), Some(1));
    assert_eq!(find(&mut app, Vec3::new(32.0, 1.0, 21.0)), Some(1), "también desde dentro");
    assert_eq!(find(&mut app, Vec3::new(32.0, 1.0, 14.0)), None, "a 6 m no alcanza");
}

/// Decisión 2.20: los escombros en reposo se guardan (archivo OCSV) y al recargar vuelven a su
/// sitio, en reposo y sin volver a caer.
#[test]
fn resting_debris_survives_save_and_reload() {
    use city_proto::{decode_chunk_save, encode_chunk_save, ChunkSave};
    let mut app = app_with_player(Vec3::new(32.0, 0.15, 14.0));
    {
        let mut parcels = app.world_mut().resource_mut::<LoadedParcels>();
        let p = parcels.0.values_mut().next().unwrap();
        let d = WorldDelta::WallBreached { parcel_id: p.id, node_id: city_types::StructuralNodeId(100), impulse: [0.0; 3] };
        p.apply(&d, 0.5).unwrap();
    }
    walk(&mut app, Vec3::ZERO, 15.0);
    // Guardar.
    let (records, entities): (Vec<_>, Vec<_>) = {
        let w = app.world_mut();
        w.query::<(Entity, &Debris, &Transform)>().iter(w).map(|(e, d, t)| (city_physics::debris::debris_record(d, t), e)).unzip()
    };
    let n = records.len();
    assert!(n >= 40, "fragmentos del forjado: {n}");
    let chunk = city_types::ChunkCoord::new(0, 0);
    let bytes = encode_chunk_save(&ChunkSave { log: city_types::ChunkDeltaLog::new(chunk), debris: records.clone() }).unwrap();
    // Recargar: se eliminan los actuales y se crean los guardados.
    for e in entities {
        app.world_mut().despawn(e);
    }
    let saved = decode_chunk_save(&bytes).unwrap().debris;
    {
        let w = app.world_mut();
        let mut c = w.commands();
        for r in &saved {
            city_physics::debris::spawn_saved_debris(&mut c, r);
        }
    }
    app.world_mut().flush();
    walk(&mut app, Vec3::ZERO, 3.0);
    let w = app.world_mut();
    let now: Vec<(Vec3, bool)> = w.query::<(&Transform, Has<Sleeping>, &Debris)>().iter(w).map(|(t, s, _)| (t.translation, s)).collect();
    assert_eq!(now.len(), n, "mismos escombros");
    let max_shift = saved
        .iter()
        .map(|r| now.iter().map(|(p, _)| p.distance(Vec3::from_array(r.pos))).fold(f32::MAX, f32::min))
        .fold(0.0_f32, f32::max);
    let asleep = now.iter().filter(|(_, s)| *s).count();
    eprintln!("desplazamiento máximo tras recargar: {max_shift:.4} m; en reposo: {asleep}/{n}");
    assert!(max_shift < 0.05, "vuelven a su sitio: {max_shift} m");
    assert!(asleep + 1 >= n, "en reposo: {asleep}/{n}");
}
