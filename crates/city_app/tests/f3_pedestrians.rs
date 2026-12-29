//! Peatones en el juego sin ventana (Fase 3): aparecen en las aceras, reciben ruta del hilo de
//! navegación y caminan; al derrumbarse un edificio por el que pasa su ruta, piden otra.

use bevy::prelude::*;
use city_app::parcel::{build_catalog, load_parcel_sim, CityRoot};
use city_app::pedestrian::{Pedestrian, PedestrianConfig, PedestrianPlugin};
use city_stream::LoadedParcels;

const CITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo");

#[test]
fn pedestrians_appear_walk_and_reroute_on_collapse() {
    city_proto::city::open(&["ejemplo".into()], false);
    let root = std::path::PathBuf::from(CITY);
    let catalog = build_catalog(&root);
    let pilot_entry = catalog.0.values().find(|e| e.folder == "d0_0_m01_01").unwrap().clone();
    let pilot = load_parcel_sim(&root, &pilot_entry.folder).unwrap();
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(CityRoot(root))
        .insert_resource(catalog)
        .insert_resource(PedestrianConfig { count: 12, visual: false, seed: 7 })
        .init_resource::<LoadedParcels>()
        .add_plugins(PedestrianPlugin);
    app.world_mut().resource_mut::<LoadedParcels>().0.insert(pilot.id, pilot.clone());

    let placed = |app: &mut App| {
        let w = app.world_mut();
        w.query::<&Pedestrian>().iter(w).filter(|p| p.placed).count()
    };
    let t0 = std::time::Instant::now();
    while placed(&mut app) < 10 && t0.elapsed().as_secs() < 60 {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(placed(&mut app) >= 10, "peatones colocados: {}", placed(&mut app));
    let positions = |app: &mut App| {
        let w = app.world_mut();
        w.query::<(Entity, &Transform, &Pedestrian)>().iter(w).filter(|(_, _, p)| p.placed).map(|(e, t, _)| (e, t.translation)).collect::<Vec<_>>()
    };
    let before = positions(&mut app);
    let t1 = std::time::Instant::now();
    while t1.elapsed().as_millis() < 1500 {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let after: std::collections::BTreeMap<Entity, Vec3> = positions(&mut app).into_iter().collect();
    let moved = before.iter().filter(|(e, p)| after.get(e).is_some_and(|q| q.distance(*p) > 0.5)).count();
    assert!(moved >= 5, "peatones que caminan: {moved}");

    // Derrumbe del forjado 100 del piloto: los peatones cuya ruta pasa por el piloto piden otra.
    let through_pilot: Vec<Entity> = {
        let w = app.world_mut();
        w.query::<(Entity, &Pedestrian)>().iter(w).filter(|(_, p)| p.placed && p.next < p.route.len() && p.parcels.contains(&pilot.id)).map(|(e, _)| e).collect()
    };
    {
        let mut loaded = app.world_mut().resource_mut::<LoadedParcels>();
        let p = loaded.0.get_mut(&pilot.id).unwrap();
        p.apply(&city_types::WorldDelta::WallBreached { parcel_id: p.id, node_id: city_types::StructuralNodeId(100), impulse: [0.0; 3] }, 0.5).unwrap();
        p.graph.resolve_cascades(None);
    }
    app.update();
    let w = app.world_mut();
    for e in &through_pilot {
        let p = w.get::<Pedestrian>(*e).unwrap();
        assert!(p.pending, "el peatón {e:?} pide ruta nueva tras el derrumbe");
    }
    println!("peatones con ruta por el piloto en el derrumbe: {}", through_pilot.len());
}
