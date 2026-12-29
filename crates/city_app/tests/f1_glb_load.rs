//! Carga real de los `.glb` del piloto sin ventana: instanciación, etiquetado del contrato,
//! selección de LOD y colisionadores Avian creados desde `collision.glb` (documento 04 §3 y §5).

use avian3d::prelude::*;
use bevy::asset::AssetPlugin;
use bevy::camera::visibility::InheritedVisibility;
use bevy::prelude::*;
use city_app::city::CityFilesPlugin;
use city_app::parcel::{spawn_parcel, PILOT_HEIGHT_M};
use city_proto::ParcelManifest;
use city_sim::ParcelSim;
use city_stream::*;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
const CITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo");

fn app_at(viewer: [f64; 3]) -> App {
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
    .insert_resource(ViewerPos(viewer));
    let m = std::fs::read_to_string(format!("{CITY}/parcels/d0_0_m01_01/manifest.toml")).unwrap();
    let sim = ParcelSim::from_manifest(&ParcelManifest::from_toml(&m).unwrap(), "d0_0_m01_01").unwrap();
    app.add_systems(Startup, move |mut commands: Commands, assets: Res<AssetServer>, mut parcels: ResMut<LoadedParcels>| {
        spawn_parcel(&mut commands, &assets, &sim, PILOT_HEIGHT_M);
        parcels.0.insert(sim.id, sim.clone());
    });
    app.finish();
    app.cleanup();
    app
}

fn run_until_tagged(app: &mut App) {
    for _ in 0..2000 {
        app.update();
        let w = app.world_mut();
        let n = w.query_filtered::<(), (With<LayerTagged>, Without<LayerPart>)>().iter(w).count();
        let c = w.query_filtered::<(), (With<StructCollider>, With<Collider>)>().iter(w).count();
        if n == ParcelLayer::ALL.len() && c > 0 {
            app.update();
            app.update();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("los .glb no terminaron de cargarse");
}

fn shown_layers(app: &mut App) -> Vec<ParcelLayer> {
    let w = app.world_mut();
    let mut v: Vec<_> = w
        .query::<(&ParcelLayerRoot, &InheritedVisibility)>()
        .iter(w)
        .filter(|(_, iv)| iv.get())
        .map(|(r, _)| r.layer)
        .collect();
    v.sort_by_key(|l| l.file_name());
    v
}

#[test]
fn pilot_glb_near_shows_lod0_and_interior_with_29_colliders() {
    let mut app = app_at([32.0, 1.7, 10.0]); // en la acera, a 10 m de la fachada
    run_until_tagged(&mut app);
    assert_eq!(shown_layers(&mut app), vec![ParcelLayer::Lod0, ParcelLayer::Interior]);
    let w = app.world_mut();
    assert_eq!(w.query::<&StructMesh>().iter(w).count(), 40);
    assert_eq!(w.query_filtered::<(), (With<StructCollider>, With<Collider>)>().iter(w).count(), 29);
    assert_eq!(w.query::<&RoomVolume>().iter(w).count(), 3);
    let leaf_col = w.query::<(&PortalPart, Has<Collider>)>().iter(w).filter(|(p, c)| p.kind == PortalPartKind::Col && *c).count();
    assert_eq!(leaf_col, 1, "colisionador de la hoja de la puerta");
}

#[test]
fn pilot_glb_far_shows_only_lod2() {
    let mut app = app_at([32.0, 1.7, -400.0]);
    run_until_tagged(&mut app);
    assert_eq!(shown_layers(&mut app), vec![ParcelLayer::Lod2]);
}

/// Oclusión Etapa 1 (documento 04 §1): desde la acera con la puerta cerrada no se dibuja el
/// interior; al abrirla, el vestíbulo y, por la escalera, las plantas 1 y 2.
#[test]
fn stage1_occlusion_by_rooms_and_door_state() {
    let mut app = app_at([32.0, 1.7, 14.0]); // acera, a 6 m de la fachada: interior cargado
    run_until_tagged(&mut app);
    for _ in 0..5 {
        app.update();
    }
    let rooms = |app: &mut App| app.world().resource::<VisibleRooms>().0.values().next().cloned().unwrap_or_default();
    let stairs_visible = |app: &mut App| {
        let w = app.world_mut();
        w.query::<(&StructMesh, &InheritedVisibility)>()
            .iter(w)
            .filter(|(m, iv)| m.layer == MeshLayer::Interior && iv.get())
            .count()
    };
    assert!(shown_layers(&mut app).contains(&ParcelLayer::Interior), "interior cargado (< 30 m)");
    assert_eq!(rooms(&mut app), Default::default(), "puerta cerrada: ninguna habitación visible");
    assert_eq!(stairs_visible(&mut app), 0);
    let w = app.world_mut();
    assert_eq!(w.query::<&InRoom>().iter(w).count(), 2, "los 2 tramos de escalera asignados a su habitación");

    {
        let mut parcels = app.world_mut().resource_mut::<LoadedParcels>();
        let p = parcels.0.values_mut().next().unwrap();
        p.apply(&city_types::WorldDelta::DoorStateChanged { parcel_id: p.id, portal_uid: 1, is_open: true }, 0.5).unwrap();
    }
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(rooms(&mut app), [1, 2, 3].into(), "puerta abierta: vestíbulo y plantas por la escalera");
    assert_eq!(stairs_visible(&mut app), 2);
}

/// Parcela procedural (documento 03 §4) cargada en el motor por el mismo camino que el piloto:
/// los `.glb` generados se etiquetan según el contrato, hay un colisionador por nodo y, al romper
/// el forjado de la planta baja, los nodos que apoyan en él se ocultan y pierden la colisión.
#[test]
fn procedural_parcel_loads_tags_and_collapses() {
    use city_app::parcel::{build_catalog, load_parcel_sim, spawn_parcel_from};
    let cat = build_catalog(std::path::Path::new(CITY));
    let entry = cat.0.values().find(|e| e.folder == "d0_0_m03_01").expect("parcela procedural").clone();
    assert_eq!(entry.asset_dir, "generated/d0_0_m03_01");
    let sim = load_parcel_sim(std::path::Path::new(CITY), &entry.folder).unwrap();
    let n_nodes = sim.graph.nodes().len();
    let floors = (entry.height_m / city_procgen::building::STOREY_H) as usize;
    assert_eq!(floors, 5, "semilla 1011: 5 plantas");
    let c = entry.placement.center_m();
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
    .insert_resource(ViewerPos([c[0], 1.7, c[1] - 20.0]));
    let s2 = sim.clone();
    let (dir, h) = (entry.asset_dir.clone(), entry.height_m);
    app.add_systems(Startup, move |mut commands: Commands, assets: Res<AssetServer>, mut parcels: ResMut<LoadedParcels>| {
        spawn_parcel_from(&mut commands, &assets, &s2, &dir, h);
        parcels.0.insert(s2.id, s2.clone());
    });
    app.finish();
    app.cleanup();
    run_until_tagged(&mut app);
    assert_eq!(shown_layers(&mut app), vec![ParcelLayer::Lod0, ParcelLayer::Interior]);
    let w = app.world_mut();
    let stairs = floors - 1;
    assert_eq!(w.query::<&StructMesh>().iter(w).count(), 2 * (n_nodes - stairs) + stairs, "LOD0 + LOD1 + escaleras");
    let mut with_col: Vec<u32> = w.query::<&StructCollider>().iter(w).map(|c| c.node.0).collect();
    with_col.sort();
    with_col.dedup();
    assert_eq!(with_col.len(), n_nodes, "un colisionador (o grupo) por nodo");
    assert_eq!(w.query::<&RoomVolume>().iter(w).count(), floors);
    assert_eq!(w.query::<&NavLinkEnd>().iter(w).count(), 2 * stairs);

    {
        let mut parcels = app.world_mut().resource_mut::<LoadedParcels>();
        let p = parcels.0.values_mut().next().unwrap();
        p.apply(&city_types::WorldDelta::WallBreached { parcel_id: p.id, node_id: city_types::StructuralNodeId(1000), impulse: [0.0; 3] }, 0.5).unwrap();
        p.graph.resolve_cascades(None);
    }
    for _ in 0..4 {
        app.update();
    }
    let collapsed = app.world().resource::<LoadedParcels>().0.values().next().unwrap().collapsed().len();
    // Forjado 1000 y todo lo que apoya en él: plantas 1–4 y sus forjados (cubierta incluida).
    assert!(collapsed > n_nodes / 2, "colapsados {collapsed} de {n_nodes}");
    // Caen por partes: cada pieza cruje y se inclina antes de romperse. Al final no queda ninguna.
    let visible_collapsed = |app: &mut App| {
        let w = app.world_mut();
        w.query::<(&StructMesh, &StructActive, &InheritedVisibility)>().iter(w).filter(|(_, a, iv)| !a.0 && iv.get()).count()
    };
    assert!(visible_collapsed(&mut app) > 0, "no desaparece de golpe");
    let start = std::time::Instant::now();
    let mut left = usize::MAX;
    while left > 0 && start.elapsed().as_secs() < 30 {
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.update();
        left = visible_collapsed(&mut app);
    }
    println!("derrumbe completo en {:.1} s", start.elapsed().as_secs_f32());
    assert_eq!(left, 0, "nodos colapsados ocultos");
}

/// Streaming por chunks (documento 06 §1): lejos, la parcela se descarga; al volver, se carga
/// de nuevo conservando los colapsos (caché de estado).
#[test]
fn chunk_streaming_unloads_far_and_restores_state_on_return() {
    use city_app::parcel::{apply_streaming, build_catalog, CityRoot, ParcelRoots};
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
        // Este test usa solo el piloto.
        let mut cat = build_catalog(std::path::Path::new(CITY));
        assert_eq!(cat.0.len(), parcels_on_disk(), "catálogo: todas las parcelas");
        cat.0.retain(|_, e| e.folder == "d0_0_m01_01");
        cat
    })
    .init_resource::<ParcelRoots>()
    .add_systems(Update, (apply_streaming, city_app::parcel::despawn_retired))
    .insert_resource(ViewerPos([32.0, 1.7, 10.0]));
    app.finish();
    app.cleanup();
    assert_eq!(app.world().resource::<ParcelCatalog>().0.len(), 1, "catálogo: el piloto");
    let roots = |app: &mut App| {
        let w = app.world_mut();
        w.query::<&ParcelLayerRoot>().iter(w).count()
    };
    app.update();
    app.update();
    assert_eq!(app.world().resource::<LoadedParcels>().0.len(), 1, "cerca: cargada");
    assert_eq!(roots(&mut app), ParcelLayer::ALL.len());

    // Esperar a que el edificio esté cargado y sincronizado antes de romperlo.
    for _ in 0..2000 {
        app.update();
        let w = app.world_mut();
        if w.query_filtered::<(), (With<LayerTagged>, Without<LayerPart>)>().iter(w).count() == ParcelLayer::ALL.len()
            && w.query_filtered::<(), (With<StructMesh>, With<StructActive>)>().iter(w).count() > 0
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // Romper el forjado 100 y resolver la cascada.
    {
        let mut parcels = app.world_mut().resource_mut::<LoadedParcels>();
        let p = parcels.0.values_mut().next().unwrap();
        p.apply(&city_types::WorldDelta::WallBreached { parcel_id: p.id, node_id: city_types::StructuralNodeId(100), impulse: [0.0; 3] }, 0.5).unwrap();
        p.graph.resolve_cascades(None);
        assert_eq!(p.collapsed().len(), 14);
    }
    // Colapso progresivo: cada nodo cruje antes de romperse (hasta ~0,5 s
    // la cubierta); se espera a que aparezcan los primeros escombros.
    for _ in 0..600 {
        app.update();
        let w = app.world_mut();
        if w.query::<&Debris>().iter(w).count() > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // Y a que termine la cascada completa, para contar el total estable.
    for _ in 0..300 {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let debris_count = |app: &mut App| {
        let w = app.world_mut();
        w.query::<&Debris>().iter(w).count()
    };
    let n_debris = debris_count(&mut app);
    assert!(n_debris > 0, "el derrumbe en vivo genera escombros");
    // A 400 m del chunk: descargada (sin entidades) y en caché.
    app.world_mut().resource_mut::<ViewerPos>().0 = [32.0, 1.7, -400.0];
    for _ in 0..2000 {
        app.update();
        if roots(&mut app) == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.world().resource::<LoadedParcels>().0.is_empty(), "lejos: descargada");
    assert_eq!(roots(&mut app), 0, "sin entidades de la parcela");
    assert_eq!(app.world().resource::<ParcelStateCache>().0.len(), 1);
    assert_eq!(debris_count(&mut app), 0, "escombros descargados con la parcela");
    assert_eq!(app.world().resource::<DebrisCache>().0.values().map(Vec::len).sum::<usize>(), n_debris);
    // A 270 m (entre los radios de carga y descarga): sigue descargada (histéresis).
    app.world_mut().resource_mut::<ViewerPos>().0 = [32.0, 1.7, -270.0];
    app.update();
    assert!(app.world().resource::<LoadedParcels>().0.is_empty(), "histéresis: no recarga a 270 m");
    // De vuelta: se recarga con los 14 nodos colapsados.
    app.world_mut().resource_mut::<ViewerPos>().0 = [32.0, 1.7, 10.0];
    app.update();
    app.update();
    let loaded = app.world().resource::<LoadedParcels>();
    assert_eq!(loaded.0.values().next().map(|p| p.collapsed().len()), Some(14), "estado conservado");
    assert_eq!(debris_count(&mut app), n_debris, "escombros recuperados");
    assert_eq!(roots(&mut app), ParcelLayer::ALL.len());
}

/// Recarga con F9 (fallo informado por el usuario el 2026-12-18): sustituir la parcela por su
/// estado guardado con colapsos no debe generar escombros; el edificio aparece ya derrumbado.
#[test]
fn reload_with_saved_collapses_spawns_no_debris() {
    use city_app::parcel::{despawn_retired, retire_parcel, CityRoot, ParcelRoots};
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
    .init_resource::<ParcelRoots>()
    .add_systems(Update, despawn_retired)
    .insert_resource(ViewerPos([32.0, 1.7, 10.0]));
    app.finish();
    app.cleanup();
    let sim = load_pilot();
    let id = sim.id;
    let root = {
        let w = app.world_mut();
        let assets = w.resource::<AssetServer>().clone();
        let mut c = w.commands();
        spawn_parcel(&mut c, &assets, &sim, PILOT_HEIGHT_M)
    };
    app.world_mut().flush();
    app.world_mut().resource_mut::<LoadedParcels>().0.insert(id, sim);
    // Esperar a que el edificio intacto esté cargado y sincronizado.
    for _ in 0..2000 {
        app.update();
        let w = app.world_mut();
        if w.query_filtered::<(), (With<StructMesh>, With<StructActive>)>().iter(w).count() > 0
            && w.query_filtered::<(), (With<LayerTagged>, Without<LayerPart>)>().iter(w).count() == ParcelLayer::ALL.len()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // F9: retirar, aplicar el estado guardado (14 colapsos) y volver a instanciar.
    let mut saved = load_pilot();
    saved
        .apply(&city_types::WorldDelta::WallBreached { parcel_id: id, node_id: city_types::StructuralNodeId(100), impulse: [0.0; 3] }, 0.5)
        .unwrap();
    saved.graph.resolve_cascades(None);
    {
        let w = app.world_mut();
        let assets = w.resource::<AssetServer>().clone();
        let mut c = w.commands();
        retire_parcel(&mut c, root);
        spawn_parcel(&mut c, &assets, &saved, PILOT_HEIGHT_M);
    }
    app.world_mut().flush();
    app.world_mut().resource_mut::<LoadedParcels>().0.insert(id, saved);
    for _ in 0..300 {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let w = app.world_mut();
    assert_eq!(w.query_filtered::<(), With<Debris>>().iter(w).count(), 0, "sin escombros al recargar");
    let hidden = w.query::<(&StructMesh, &StructActive)>().iter(w).filter(|(m, a)| m.layer == MeshLayer::ExteriorLod0 && !a.0).count();
    assert!(hidden > 0, "el edificio recargado está derrumbado");
}

/// Parcelas que hay en el disco.
fn parcels_on_disk() -> usize {
    std::fs::read_dir(format!("{CITY}/parcels")).unwrap().flatten().filter(|e| e.path().join("manifest.toml").is_file()).count()
}

fn load_pilot() -> ParcelSim {
    let m = std::fs::read_to_string(format!("{CITY}/parcels/d0_0_m01_01/manifest.toml")).unwrap();
    ParcelSim::from_manifest(&ParcelManifest::from_toml(&m).unwrap(), "d0_0_m01_01").unwrap()
}

/// Distrito completo (todas las parcelas de `parcels/`) cargado por streaming como en el
/// juego: todas las capas etiquetadas y un colisionador por nodo estructural.
#[test]
fn full_district_loads_through_streaming() {
    use city_app::parcel::{apply_streaming, build_catalog, CityRoot, ParcelRoots};
    let t0 = std::time::Instant::now();
    let cat = build_catalog(std::path::Path::new(CITY));
    let t_catalog = t0.elapsed();
    let n_parcels = parcels_on_disk();
    assert!(n_parcels >= 51, "faltan parcelas: {n_parcels}");
    assert_eq!(cat.0.len(), n_parcels);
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
    .insert_resource(cat)
    .init_resource::<ParcelRoots>()
    .add_systems(Update, (apply_streaming, city_app::parcel::despawn_retired))
    .insert_resource(ViewerPos([256.0, 1.7, 136.0])); // entre el distrito y la plaza: todo a tiro de carga
    app.finish();
    app.cleanup();
    let t1 = std::time::Instant::now();
    let expected = n_parcels * ParcelLayer::ALL.len();
    let mut tagged = 0;
    for _ in 0..20_000 {
        app.update();
        let w = app.world_mut();
        tagged = w.query_filtered::<(), (With<LayerTagged>, Without<LayerPart>)>().iter(w).count();
        if tagged == expected {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(tagged, expected, "capas etiquetadas");
    for _ in 0..3 {
        app.update();
    }
    let loaded = app.world().resource::<LoadedParcels>();
    assert_eq!(loaded.0.len(), n_parcels);
    let n_nodes: usize = loaded.0.values().map(|p| p.graph.nodes().len()).sum();
    let w = app.world_mut();
    let mut with_col: Vec<(city_types::ParcelId, u32)> = w.query::<&StructCollider>().iter(w).map(|c| (c.parcel, c.node.0)).collect();
    with_col.sort();
    with_col.dedup();
    assert_eq!(with_col.len(), n_nodes, "un colisionador por nodo");
    println!("catálogo {:?}; carga {:?}; {n_nodes} nodos", t_catalog, t1.elapsed());
}
