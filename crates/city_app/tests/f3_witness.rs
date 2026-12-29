//! Testigos y alerta policial sin ventana (Fase 3, decisión 2.34): un `WallBreached` del piloto
//! lo oyen los peatones dentro del radio de oído; cada testigo se para, avisa tras
//! `REPORT_DELAY_S` y la alerta sube un nivel por evento. Un daño silencioso fuera de la vista no
//! tiene testigos.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::parcel::{build_catalog, load_parcel_sim, CityRoot};
use city_app::pedestrian::{Pedestrian, PedestrianConfig, PedestrianPlugin};
use city_app::witness::{Alert, DeltaEvent, WitnessConfig, WitnessPlugin};
use city_sim::witness::{PerceptionRadii, ALERT_COOLDOWN_S, REPORT_DELAY_S};
use city_stream::LoadedParcels;
use city_types::{StructuralNodeId, WorldDelta};

const CITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo");

fn app(radii: PerceptionRadii) -> (App, city_types::ParcelId) {
    city_proto::city::open(&["ejemplo".into()], false);
    let root = std::path::PathBuf::from(CITY);
    let catalog = build_catalog(&root);
    let pilot = load_parcel_sim(&root, "d0_0_m01_01").unwrap();
    let id = pilot.id;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)))
        .insert_resource(CityRoot(root))
        .insert_resource(catalog)
        .insert_resource(PedestrianConfig { count: 12, visual: false, seed: 7 })
        .insert_resource(WitnessConfig(radii))
        .init_resource::<LoadedParcels>()
        .add_plugins((PedestrianPlugin, WitnessPlugin));
    app.world_mut().resource_mut::<LoadedParcels>().0.insert(id, pilot);
    // Espera a que el hilo de navegación coloque a los peatones.
    let t0 = std::time::Instant::now();
    while placed(&mut app) < 10 && t0.elapsed().as_secs() < 60 {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(placed(&mut app) >= 10);
    (app, id)
}

fn placed(app: &mut App) -> usize {
    let w = app.world_mut();
    w.query::<&Pedestrian>().iter(w).filter(|p| p.placed).count()
}

fn witnesses(app: &mut App) -> usize {
    let w = app.world_mut();
    w.query::<&Pedestrian>().iter(w).filter(|p| p.witness.is_some()).count()
}

/// Actualiza hasta que llega la respuesta del hilo (tiempo real) o pasa `max` s.
fn wait_for(app: &mut App, max: f32, cond: impl Fn(&mut App) -> bool) -> bool {
    let t0 = std::time::Instant::now();
    while t0.elapsed().as_secs_f32() < max {
        if cond(app) {
            return true;
        }
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    cond(app)
}

#[test]
fn loud_breach_is_heard_reported_and_cools_down() {
    // Radio de oído que cubre todo el distrito: todos los peatones colocados son testigos.
    let (mut app, pilot) = app(PerceptionRadii { sight_m: 0.0, hearing_m: 1000.0 });
    let n = placed(&mut app);
    app.world_mut().write_message(DeltaEvent(WorldDelta::WallBreached { parcel_id: pilot, node_id: StructuralNodeId(100), impulse: [0.0; 3] }));
    assert!(wait_for(&mut app, 30.0, |a| witnesses(a) > 0), "llegan los testigos");
    let k = witnesses(&mut app);
    println!("peatones colocados: {n}; testigos: {k}");
    assert!(k >= 10, "testigos: {k}");
    assert_eq!(app.world().resource::<Alert>().0.level, 0, "aún no han avisado");
    // Paso de 0,1 s: REPORT_DELAY_S + 2 pasos de margen.
    for _ in 0..((REPORT_DELAY_S / 0.1) as usize + 2) {
        app.update();
    }
    let alert = &app.world().resource::<Alert>().0;
    assert_eq!(alert.level, 1, "un evento: un nivel");
    assert_eq!(alert.reports as usize, k, "avisa cada testigo");
    assert_eq!(witnesses(&mut app), 0, "siguen su camino");
    for _ in 0..((ALERT_COOLDOWN_S / 0.1) as usize + 2) {
        app.update();
    }
    assert_eq!(app.world().resource::<Alert>().0.level, 0, "la alerta se apaga sin denuncias nuevas");
}

#[test]
fn silent_damage_out_of_sight_has_no_witnesses() {
    // Daño no ruidoso y radio de vista nulo: nadie lo percibe.
    let (mut app, pilot) = app(PerceptionRadii { sight_m: 0.0, hearing_m: 1000.0 });
    app.world_mut().write_message(DeltaEvent(WorldDelta::NodeDamaged { parcel_id: pilot, node_id: StructuralNodeId(100), hp: 1.0 }));
    // La respuesta del hilo llega en milisegundos; 2 s de margen.
    wait_for(&mut app, 2.0, |_| false);
    assert_eq!(witnesses(&mut app), 0);
    assert_eq!(app.world().resource::<Alert>().0.level, 0);
}
