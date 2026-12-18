//! Persecución sin ventana (decisión 2.36). Con alerta de nivel 1 en el piloto:
//! - a pie y a la vista de la policía, le detienen: alerta a 0, reaparece y los agentes se van;
//! - en el coche le ven pero no le detienen; mientras le ven la alerta no baja, y al perderle de
//!   vista empieza la cuenta atrás.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::parcel::{build_catalog, AssetsRoot};
use city_app::pedestrian::{PedestrianConfig, PedestrianPlugin};
use city_app::player::Driving;
use city_app::police::{Chase, Police, PolicePlugin, RespawnPoint};
use city_app::witness::{Alert, WitnessConfig, WitnessPlugin};
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::Vehicle;
use city_sim::witness::{PerceptionRadii, ALERT_COOLDOWN_S};
use city_stream::LoadedParcels;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
/// Centro del forjado 100 del piloto (f3_pednav::line_of_sight_through_buildings).
const EVENT: [f32; 3] = [32.0, 3.35, 32.0];
/// Acera frente a la puerta del piloto (punto de conexión de la parcela, f3_pednav).
const PILOT_SIDEWALK: Vec3 = Vec3::new(32.0, 0.15, 14.5);
const RESPAWN: Vec3 = Vec3::new(120.0, 0.15, 14.5);
const DT: f32 = 0.1;

fn app() -> App {
    let root = std::path::PathBuf::from(ASSETS);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(DT)))
        .insert_resource(build_catalog(&root))
        .insert_resource(AssetsRoot(root))
        .insert_resource(PedestrianConfig { count: 0, visual: false, seed: 1 })
        .insert_resource(WitnessConfig(PerceptionRadii { sight_m: 60.0, hearing_m: 150.0 }))
        .insert_resource(RespawnPoint(RESPAWN))
        .init_resource::<LoadedParcels>()
        .init_resource::<Driving>()
        .add_plugins((PedestrianPlugin, WitnessPlugin, PolicePlugin));
    app.update();
    app
}

/// Avanza un paso de simulación (el hilo de navegación responde en tiempo real).
fn step(app: &mut App) {
    app.update();
    std::thread::sleep(std::time::Duration::from_millis(1));
}

fn police_count(app: &mut App) -> usize {
    let w = app.world_mut();
    w.query::<&Police>().iter(w).count()
}

#[test]
fn on_foot_in_sight_is_arrested_and_respawned() {
    let mut app = app();
    let player = app.world_mut().spawn((PlayerCharacter, Transform::from_translation(PILOT_SIDEWALK + Vec3::Y * FLOAT_HEIGHT_M))).id();
    app.world_mut().resource_mut::<Alert>().0.report(1, EVENT);
    let (mut t, start) = (0.0f32, std::time::Instant::now());
    while app.world().resource::<Chase>().arrests == 0 && start.elapsed().as_secs() < 60 {
        step(&mut app);
        t += DT;
        let level = app.world().resource::<Alert>().0.level;
        assert!(level == 1 || app.world().resource::<Chase>().arrests > 0, "la alerta se mantiene hasta la detención (t = {t:.1} s)");
    }
    println!("detenido a los {t:.1} s");
    assert_eq!(app.world().resource::<Chase>().arrests, 1, "le detienen");
    // Aparición a ≤ 100 m y 3 m/s: ~33 s más la colocación; 90 s detecta agentes que se pierden.
    assert!(t < 90.0, "detención a tiempo: {t:.1} s");
    assert_eq!(app.world().resource::<Alert>().0.level, 0, "alerta a 0");
    let pos = app.world().get::<Transform>(player).unwrap().translation;
    assert!(pos.distance(RESPAWN + Vec3::Y * FLOAT_HEIGHT_M) < 1e-4, "reaparece: {pos}");
    let start = std::time::Instant::now();
    while police_count(&mut app) > 0 && start.elapsed().as_secs() < 60 {
        step(&mut app);
    }
    assert_eq!(police_count(&mut app), 0, "los agentes se retiran");
}

#[test]
fn in_car_is_not_arrested_and_escapes_out_of_sight() {
    let mut app = app();
    app.world_mut().spawn((PlayerCharacter, Transform::from_translation(Vec3::new(0.0, -50.0, 0.0))));
    let car = app.world_mut().spawn((Vehicle::default(), Transform::from_translation(PILOT_SIDEWALK + Vec3::Y * FLOAT_HEIGHT_M))).id();
    app.world_mut().resource_mut::<Driving>().0 = Some(car);
    app.world_mut().resource_mut::<Alert>().0.report(1, EVENT);
    // Hasta que le ven, y 40 s más (más que la cuenta atrás): ni detención ni bajada de alerta.
    let start = std::time::Instant::now();
    while !app.world().resource::<Chase>().seen && start.elapsed().as_secs() < 60 {
        step(&mut app);
    }
    assert!(app.world().resource::<Chase>().seen, "la policía ve el coche");
    for _ in 0..((40.0 / DT) as usize) {
        step(&mut app);
    }
    assert_eq!(app.world().resource::<Chase>().arrests, 0, "en el coche no le detienen");
    assert_eq!(app.world().resource::<Alert>().0.level, 1, "mientras le ven, la alerta no baja");
    // Huye fuera de la vista: al otro lado del distrito.
    app.world_mut().get_mut::<Transform>(car).unwrap().translation = Vec3::new(250.0, 1.0, 250.0);
    let (mut t, start) = (0.0f32, std::time::Instant::now());
    while app.world().resource::<Alert>().0.level > 0 && start.elapsed().as_secs() < 60 {
        step(&mut app);
        t += DT;
    }
    println!("alerta apagada {t:.1} s después de huir");
    assert_eq!(app.world().resource::<Alert>().0.level, 0, "escapa");
    assert!(t >= ALERT_COOLDOWN_S - 2.0 * DT, "tras la cuenta atrás: {t:.1} s");
}
