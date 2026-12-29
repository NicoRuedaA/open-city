//! Persecución sin ventana (decisiones 2.36 y 2.37), con el tráfico del juego (30 vehículos) y
//! alerta de nivel 1 en el piloto:
//! - a pie y a la vista: le detienen; alerta a 0, reaparece y la policía se va;
//! - en coche en marcha: le ven y le siguen, pero no le detienen y la alerta no baja; al pararse,
//!   le detienen y reaparece a pie;
//! - en coche, fuera de la vista: escapa tras la cuenta atrás.
//!
//! El coche del jugador no tiene física aquí: su velocidad es la de su `LinearVelocity`.

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::parcel::{build_catalog, CityRoot};
use city_app::pedestrian::{Pedestrian, PedestrianConfig, PedestrianPlugin};
use city_app::player::Driving;
use city_app::police::{Chase, Police, PoliceCar, PolicePlugin, RespawnPoint};
use city_app::traffic::{TrafficConfig, TrafficPlugin};
use city_app::witness::{Alert, WitnessConfig, WitnessPlugin};
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::Vehicle;
use city_sim::witness::{PerceptionRadii, ALERT_COOLDOWN_S};
use city_stream::LoadedParcels;

const CITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo");
/// Centro del forjado 100 del piloto (f3_pednav::line_of_sight_through_buildings).
const EVENT: [f32; 3] = [32.0, 3.35, 32.0];
/// Acera frente a la puerta del piloto (punto de conexión de la parcela, f3_pednav).
const PILOT_SIDEWALK: Vec3 = Vec3::new(32.0, 0.15, 14.5);
const RESPAWN: Vec3 = Vec3::new(120.0, 0.15, 14.5);
const DT: f32 = 0.1;

fn app() -> App {
    city_proto::city::open(&["ejemplo".into()], false);
    let root = std::path::PathBuf::from(CITY);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::mesh::MeshPlugin))
        .init_asset::<StandardMaterial>()
        .init_asset::<bevy::world_serialization::WorldAsset>()
        .init_asset::<Image>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(DT)))
        .insert_resource(build_catalog(&root))
        .insert_resource(CityRoot(root))
        .insert_resource(PedestrianConfig { count: 0, visual: false, seed: 1 })
        .insert_resource(TrafficConfig { count: Some(30), seed: 42 })
        .insert_resource(WitnessConfig(PerceptionRadii { sight_m: 60.0, hearing_m: 150.0 }))
        .insert_resource(RespawnPoint(RESPAWN))
        .init_resource::<LoadedParcels>()
        .init_resource::<Driving>()
        .add_plugins((PedestrianPlugin, WitnessPlugin, PolicePlugin, TrafficPlugin));
    app.update();
    app
}

/// Avanza un paso de simulación. El hilo de navegación responde en tiempo real y aquí el reloj
/// corre mucho más deprisa: mientras alguien espera su ruta, los pasos van despacio.
fn step(app: &mut App) {
    app.update();
    let w = app.world_mut();
    let waiting = w.query::<&Pedestrian>().iter(w).any(|p| p.pending);
    std::thread::sleep(std::time::Duration::from_millis(if waiting { 25 } else { 1 }));
}

fn police_count(app: &mut App) -> usize {
    let w = app.world_mut();
    w.query::<&Police>().iter(w).count() + w.query::<&PoliceCar>().iter(w).count()
}

/// Jugador conduciendo un coche parado frente al piloto, con velocidad `v` (m/s).
fn driving(app: &mut App, v: f32) -> (Entity, Entity) {
    let player = app.world_mut().spawn((PlayerCharacter, Transform::from_translation(Vec3::new(0.0, -50.0, 0.0)), Visibility::Hidden)).id();
    let car = app.world_mut().spawn((Vehicle::default(), Transform::from_translation(PILOT_SIDEWALK + Vec3::Y * FLOAT_HEIGHT_M), LinearVelocity(Vec3::X * v))).id();
    app.world_mut().resource_mut::<Driving>().0 = Some(car);
    (player, car)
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
    println!("a pie: detenido a los {t:.1} s");
    assert_eq!(app.world().resource::<Chase>().arrests, 1, "le detienen");
    assert!(t < 90.0, "detención a tiempo: {t:.1} s");
    assert_eq!(app.world().resource::<Alert>().0.level, 0, "alerta a 0");
    let pos = app.world().get::<Transform>(player).unwrap().translation;
    assert!(pos.distance(RESPAWN + Vec3::Y * FLOAT_HEIGHT_M) < 1e-4, "reaparece: {pos}");
    let start = std::time::Instant::now();
    while police_count(&mut app) > 0 && start.elapsed().as_secs() < 60 {
        step(&mut app);
    }
    assert_eq!(police_count(&mut app), 0, "la policía se va");
}

#[test]
fn in_moving_car_is_followed_and_arrested_when_stopped() {
    let mut app = app();
    let (player, car) = driving(&mut app, 10.0);
    app.world_mut().resource_mut::<Alert>().0.report(1, EVENT);
    let (mut t, start) = (0.0f32, std::time::Instant::now());
    while !app.world().resource::<Chase>().seen && start.elapsed().as_secs() < 60 {
        step(&mut app);
        t += DT;
    }
    assert!(app.world().resource::<Chase>().seen, "la policía ve el coche");
    println!("en coche: visto a los {t:.1} s");
    // En marcha, 40 s a la vista (más que la cuenta atrás): ni detención ni bajada de alerta.
    for _ in 0..((40.0 / DT) as usize) {
        step(&mut app);
    }
    assert_eq!(app.world().resource::<Chase>().arrests, 0, "en marcha no le detienen");
    assert_eq!(app.world().resource::<Alert>().0.level, 1, "mientras le ven, la alerta no baja");
    let nearest = {
        let w = app.world_mut();
        w.query::<(&PoliceCar, &Transform)>().iter(w).map(|(_, tr)| tr.translation.with_y(0.0).distance(PILOT_SIDEWALK.with_y(0.0))).fold(f32::INFINITY, f32::min)
    };
    println!("coche de policía más cercano a {nearest:.1} m");
    assert!(nearest < 10.0, "le siguen: {nearest:.1} m");
    // Se para: detención.
    app.world_mut().get_mut::<LinearVelocity>(car).unwrap().0 = Vec3::ZERO;
    let (mut t, start) = (0.0f32, std::time::Instant::now());
    while app.world().resource::<Chase>().arrests == 0 && start.elapsed().as_secs() < 30 {
        step(&mut app);
        t += DT;
    }
    println!("detenido {t:.1} s después de pararse");
    assert_eq!(app.world().resource::<Chase>().arrests, 1, "parado, le detienen");
    assert!(t < 10.0, "detención a tiempo: {t:.1} s");
    assert_eq!(app.world().resource::<Driving>().0, None, "sale del coche");
    let pos = app.world().get::<Transform>(player).unwrap().translation;
    assert!(pos.distance(RESPAWN + Vec3::Y * FLOAT_HEIGHT_M) < 1e-4, "reaparece a pie: {pos}");
    assert_eq!(app.world().resource::<Alert>().0.level, 0, "alerta a 0");
}

#[test]
fn in_car_out_of_sight_escapes() {
    let mut app = app();
    let (_, car) = driving(&mut app, 10.0);
    app.world_mut().resource_mut::<Alert>().0.report(1, EVENT);
    let start = std::time::Instant::now();
    while !app.world().resource::<Chase>().seen && start.elapsed().as_secs() < 60 {
        step(&mut app);
    }
    assert!(app.world().resource::<Chase>().seen, "la policía ve el coche");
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
    assert_eq!(app.world().resource::<Chase>().arrests, 0);
}
