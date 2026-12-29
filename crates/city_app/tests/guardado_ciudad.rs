//! Guardar y cargar los edificios de toda la ciudad, no solo los del chunk del piloto
//! (documento 03 §6, `city_app::save_city` y `city_app::save_files`).

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use city_app::city::CityFilesPlugin;
use city_app::config::{DestructionConfig, SimConfig};
use city_app::parcel::{apply_streaming, build_catalog, despawn_retired, load_parcel_sim, CityRoot, ParcelRoots};
use city_app::save_city::{capture, rebuild, City};
use city_app::save_files;
use city_proto::{encode_chunk_save, ChunkSave};
use city_sim::ParcelSim;
use city_stream::*;
use city_types::*;
use serde_json::json;
use std::path::{Path, PathBuf};

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
const CITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo");
const PILOT: &str = "d0_0_m01_01";
const PLAZA: &str = "d1_0_m04_06";
const CFG: SimConfig = SimConfig { damaged_hp_ratio: 0.5, max_collapses_per_tick: None };

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("open-city-guardado-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn sim(folder: &str) -> ParcelSim {
    let mut s = load_parcel_sim(Path::new(CITY), folder).unwrap();
    s.graph.set_stability(DestructionConfig::default().stability);
    s
}

/// Rompe `n` paños de la planta baja, a partir del `from`, y daña otro. Entre golpe y golpe el
/// derrumbe avanza por oleadas, como en el juego.
fn hit(p: &mut ParcelSim, from: usize, n: usize) {
    // El piloto no trae cajas: valen todas sus piezas.
    let low = |id| p.graph.boxes(id).is_empty() || p.graph.boxes(id).iter().any(|b| b[1] - b[4] / 2.0 < 0.5 && b[4] > 1.5);
    let nodes: Vec<StructuralNodeId> = p.graph.nodes().iter().filter(|x| !x.is_ground_anchor && low(x.id)).map(|x| x.id).collect();
    p.graph.set_wave_ticks(6);
    for &node_id in nodes.iter().skip(from).take(n) {
        p.apply(&WorldDelta::WallBreached { parcel_id: p.id, node_id, impulse: [0.0; 3] }, 0.5).unwrap();
        for _ in 0..10 {
            p.graph.resolve_cascades(None);
        }
    }
    for _ in 0..2000 {
        p.graph.resolve_cascades(None);
    }
    let worn = p.graph.nodes().iter().find(|x| x.state == NodeState::Intact && !x.is_ground_anchor).unwrap().id;
    p.apply(&WorldDelta::NodeDamaged { parcel_id: p.id, node_id: worn, hp: 123.0 }, 0.5).unwrap();
}

/// Lo que tiene que volver igual: piezas (estado y, en las que aguantan, vida) y puertas.
fn state(p: &ParcelSim) -> (Vec<(u32, NodeState, u32)>, Vec<(u32, bool)>) {
    let hp = |n: &StructuralNode| if n.state == NodeState::Collapsed { 0 } else { n.hp as u32 };
    (p.graph.nodes().iter().map(|n| (n.id.0, n.state, hp(n))).collect(), p.doors.iter().map(|(a, b)| (*a, *b)).collect())
}

fn debris(p: &ParcelSim) -> DebrisRecord {
    DebrisRecord { parcel_id: p.id, node_id: p.collapsed()[0], pos: [350.0, 0.2, 230.0], rot: [0.0, 0.0, 0.0, 1.0], size: [0.6, 0.4, 0.2], color: [0.5; 3] }
}

fn rebuilt(saves: &[ChunkSave]) -> std::collections::BTreeMap<ParcelId, city_app::save_city::SavedParcel> {
    rebuild(saves, &build_catalog(Path::new(CITY)), Path::new(CITY), CFG, &DestructionConfig::default())
}

/// La plaza es del distrito 1: antes solo se rehacían los edificios del chunk (0, 0).
#[test]
fn plaza_damage_survives_the_disk_in_its_own_chunk() {
    let (mut plaza, mut pilot) = (sim(PLAZA), sim(PILOT));
    hit(&mut plaza, 3, 6);
    pilot.apply(&WorldDelta::DoorStateChanged { parcel_id: pilot.id, portal_uid: 1, is_open: true }, 0.5).unwrap();
    assert!(plaza.collapsed().len() > 6, "se cae más de lo que se rompe");
    let untouched = sim("d1_0_m10_06");
    let dir = temp("plaza");
    let saves = capture([&plaza, &pilot, &untouched].into_iter(), [debris(&plaza)].into_iter());
    save_files::write(&dir, json!({ "version": 1 }), saves).unwrap();

    let chunk = plaza.placement.owner_chunk();
    assert_ne!(chunk, ChunkCoord::new(0, 0));
    assert!(dir.join(format!("chunk_{}_{}.ocsv", chunk.x, chunk.z)).exists());
    let back = rebuilt(&save_files::read(&dir).unwrap().chunks);
    assert_eq!(back.len(), 2, "el edificio sin tocar no se guarda");
    assert_eq!(state(&back[&plaza.id].sim), state(&plaza));
    assert_eq!(state(&back[&pilot.id].sim), state(&pilot));
    assert_eq!((back[&plaza.id].debris.len(), back[&pilot.id].debris.len()), (1, 0));
}

/// Un `chunk_0_0.ocsv` de antes lleva los cambios de toda la ciudad. Y si un edificio ha cambiado
/// de estructura desde entonces, se pierde solo lo suyo.
#[test]
fn old_files_with_plaza_records_load_and_a_changed_building_is_skipped_alone() {
    let (mut plaza, mut other) = (sim(PLAZA), sim("d1_0_m10_06"));
    let mut log = ChunkDeltaLog::new(ChunkCoord::new(0, 0));
    for (p, hash) in [(&mut plaza, None), (&mut other, Some(1234))] {
        let node_id = p.graph.nodes().iter().find(|n| !n.is_ground_anchor).unwrap().id;
        let delta = WorldDelta::WallBreached { parcel_id: p.id, node_id, impulse: [0.0; 3] };
        p.apply(&delta, 0.5).unwrap();
        p.graph.resolve_cascades(None);
        log.push(7, DeltaOrigin::Local, delta, hash.unwrap_or(p.structural_hash)).unwrap();
    }
    let dir = temp("vieja");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("partida.json"), r#"{"version":1}"#).unwrap();
    std::fs::write(dir.join("chunk_0_0.ocsv"), encode_chunk_save(&ChunkSave { log, debris: vec![debris(&plaza), debris(&other)] }).unwrap()).unwrap();
    let back = rebuilt(&save_files::read(&dir).unwrap().chunks);
    assert_eq!(back.keys().copied().collect::<Vec<_>>(), [plaza.id]);
    assert_eq!(state(&back[&plaza.id].sim), state(&plaza));
    assert_eq!(back[&plaza.id].debris.len(), 1);
}

fn city_app(viewer: [f64; 3]) -> App {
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
    .add_plugins((CityStreamPlugin, city_physics::CityPhysicsPlugin, city_render::CityRenderPlugin))
    .add_plugins(city_app::layers::LayersPlugin)
    .insert_resource(CityRoot(CITY.into()))
    .insert_resource({
        let mut cat = build_catalog(Path::new(CITY));
        cat.0.retain(|_, e| e.folder == PILOT || e.folder == PLAZA);
        cat
    })
    .init_resource::<ParcelRoots>()
    .init_resource::<DestructionConfig>()
    .insert_resource(CFG)
    .insert_resource(ViewerPos(viewer))
    .add_systems(Last, (apply_streaming, despawn_retired).chain());
    app.finish();
    app.cleanup();
    app
}

fn save(app: &mut App) -> Vec<ChunkSave> {
    app.world_mut().run_system_once(|city: City| city.capture()).unwrap()
}

fn load(app: &mut App, saves: Vec<ChunkSave>) {
    app.world_mut().run_system_once(move |mut c: Commands, mut city: City| city.restore(&mut c, &saves)).unwrap();
}

/// Hasta que `ids` están puestos y con sus piezas ya enlazadas.
fn settle(app: &mut App, ids: &[ParcelId]) {
    for _ in 0..4000 {
        app.update();
        let w = app.world_mut();
        let tagged = w.query_filtered::<&ParcelLayerRoot, (With<LayerTagged>, Without<LayerPart>)>().iter(w).filter(|r| ids.contains(&r.parcel)).count();
        if tagged == ids.len() * ParcelLayer::ALL.len() && w.query::<&StructCollider>().iter(w).count() > 0 {
            (0..5).for_each(|_| app.update());
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("los edificios no terminan de cargarse");
}

fn live(app: &App, id: ParcelId) -> &ParcelSim {
    &app.world().resource::<LoadedParcels>().0[&id]
}

/// Con el edificio delante: vuelve lo guardado, se deshace lo roto después (también en un edificio
/// que la partida no nombra) y lo que se ve y se toca concuerda.
#[test]
fn loading_puts_back_the_saved_city_and_undoes_later_damage() {
    let (plaza, pilot) = (sim(PLAZA).id, sim(PILOT).id);
    let mut app = city_app([200.0, 1.7, 120.0]); // los dos a tiro
    settle(&mut app, &[plaza, pilot]);
    hit(app.world_mut().resource_mut::<LoadedParcels>().0.get_mut(&plaza).unwrap(), 3, 4);
    // Lo que cae ahora se convierte en trozos poco a poco: aquí interesan solo los guardados.
    let piece = debris(live(&app, plaza));
    app.world_mut().run_system_once(move |mut c: Commands| { city_physics::debris::spawn_saved_debris(&mut c, &piece); }).unwrap();
    let saved = state(live(&app, plaza));
    let intact = state(&sim(PILOT));
    let saves = save(&mut app);

    {
        let mut parcels = app.world_mut().resource_mut::<LoadedParcels>();
        hit(parcels.0.get_mut(&plaza).unwrap(), 12, 6);
        hit(parcels.0.get_mut(&pilot).unwrap(), 0, 2);
    }
    (0..60).for_each(|_| app.update());
    assert_ne!(state(live(&app, plaza)), saved);
    assert_ne!(state(live(&app, pilot)), intact);

    load(&mut app, saves);
    settle(&mut app, &[plaza, pilot]);
    assert_eq!(state(live(&app, plaza)), saved);
    assert_eq!(state(live(&app, pilot)), intact);
    let down = live(&app, plaza).collapsed().len();
    let w = app.world_mut();
    assert_eq!(w.query::<&Debris>().iter(w).count(), 1, "solo el trozo guardado");
    let off = |w: &mut World, id| {
        let nodes: std::collections::BTreeSet<u32> = w.query::<(&StructCollider, Has<ColliderDisabled>)>().iter(w).filter(|(c, off)| c.parcel == id && *off).map(|(c, _)| c.node.0).collect();
        nodes.len()
    };
    assert_eq!((off(w, plaza), off(w, pilot)), (down, 0), "choques apagados");
}

/// Sin cargar: el estado espera en la caché, y sale así al acercarse.
#[test]
fn loading_also_reaches_buildings_that_are_not_there_yet() {
    let (mut plaza, pilot) = (sim(PLAZA), sim(PILOT).id);
    hit(&mut plaza, 3, 4);
    let saves = capture([&plaza].into_iter(), [debris(&plaza)].into_iter());
    let mut app = city_app([388.0, 1.7, 2000.0]); // lejos de todo
    // Como si el piloto se hubiera roto en esta partida y luego se hubiera descargado.
    let mut broken = sim(PILOT);
    hit(&mut broken, 0, 2);
    app.world_mut().resource_mut::<DebrisCache>().0.insert(pilot, vec![debris(&broken)]);
    app.world_mut().resource_mut::<ParcelStateCache>().0.insert(pilot, broken);
    app.update();
    load(&mut app, saves);
    app.update();
    assert!(app.world().resource::<LoadedParcels>().0.is_empty());
    assert!(!app.world().resource::<ParcelStateCache>().0.contains_key(&pilot), "vuelve a estar intacto");
    assert!(!app.world().resource::<DebrisCache>().0.contains_key(&pilot));
    // Guardar otra vez sin haberse acercado no pierde nada.
    assert_eq!(save(&mut app).iter().map(|s| (s.log.records.len(), s.debris.len())).collect::<Vec<_>>(), [(plaza.changes().len(), 1)]);

    app.world_mut().resource_mut::<ViewerPos>().0 = [388.0, 1.7, 200.0];
    settle(&mut app, &[plaza.id]);
    assert_eq!(state(live(&app, plaza.id)), state(&plaza));
    let w = app.world_mut();
    assert_eq!(w.query::<&Debris>().iter(w).count(), 1);
}
