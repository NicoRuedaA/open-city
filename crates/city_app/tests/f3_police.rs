//! Policía sin ventana (Fase 3, decisión 2.35): con alerta de nivel 1 aparecen
//! `AGENTS_PER_LEVEL` agentes fuera de la vista, acuden a la zona denunciada, la alerta no baja
//! hasta que llega el primero y, al apagarse, se retiran y desaparecen.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::parcel::{build_catalog, AssetsRoot};
use city_app::pedestrian::{foot, Pedestrian, PedestrianConfig, PedestrianPlugin};
use city_app::police::{Police, PolicePlugin, AGENTS_PER_LEVEL};
use city_app::witness::{Alert, WitnessConfig, WitnessPlugin};
use city_sim::witness::{PerceptionRadii, ALERT_COOLDOWN_S};
use city_stream::LoadedParcels;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
/// Centro del forjado 100 del piloto (f3_pednav::line_of_sight_through_buildings).
const EVENT: [f32; 3] = [32.0, 3.35, 32.0];
const DT: f32 = 0.1;

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn police_respond_search_and_withdraw() {
    let root = std::path::PathBuf::from(ASSETS);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(DT)))
        .insert_resource(build_catalog(&root))
        .insert_resource(AssetsRoot(root))
        .insert_resource(PedestrianConfig { count: 0, visual: false, seed: 1 })
        .insert_resource(WitnessConfig(PerceptionRadii { sight_m: 60.0, hearing_m: 150.0 }))
        .init_resource::<LoadedParcels>()
        .add_plugins((PedestrianPlugin, WitnessPlugin, PolicePlugin));
    app.update();
    app.world_mut().resource_mut::<Alert>().0.report(1, EVENT);

    let police = |app: &mut App| {
        let w = app.world_mut();
        w.query::<(&Pedestrian, &Police, &Transform)>().iter(w).map(|(p, pol, t)| (p.placed, pol.arrived, foot(t))).collect::<Vec<_>>()
    };
    let (mut t, mut spawn_pos, mut arrived_at, mut cleared_at) = (0.0f32, Vec::new(), None, None);
    let start = std::time::Instant::now();
    while start.elapsed().as_secs() < 120 {
        app.update();
        t += DT;
        std::thread::sleep(std::time::Duration::from_millis(1));
        let now = police(&mut app);
        if spawn_pos.is_empty() && now.len() as u32 == AGENTS_PER_LEVEL && now.iter().all(|(placed, ..)| *placed) {
            spawn_pos = now.iter().map(|(.., p)| *p).collect();
        }
        let level = app.world().resource::<Alert>().0.level;
        if arrived_at.is_none() {
            if now.iter().any(|(_, arrived, _)| *arrived) {
                arrived_at = Some(t);
                let p = now.iter().find(|(_, a, _)| *a).unwrap().2;
                println!("llegada a {t:.1} s, a {:.1} m del evento", flat(p, EVENT));
                assert!(flat(p, EVENT) <= 60.0, "llega a la zona");
            } else {
                assert_eq!(level, 1, "la alerta no baja hasta que llega la policía (t = {t:.1} s)");
            }
        }
        if cleared_at.is_none() && level == 0 {
            cleared_at = Some(t);
        }
        if cleared_at.is_some() && now.is_empty() {
            break;
        }
    }
    println!("aparición a {:?} m del evento", spawn_pos.iter().map(|p| flat(*p, EVENT).round()).collect::<Vec<_>>());
    assert_eq!(spawn_pos.len() as u32, AGENTS_PER_LEVEL, "aparecen {AGENTS_PER_LEVEL} agentes");
    assert!(spawn_pos.iter().all(|p| flat(*p, EVENT) >= 60.0), "fuera de la vista");
    let (a, c) = (arrived_at.expect("llegan"), cleared_at.expect("la alerta se apaga"));
    println!("alerta apagada a {c:.1} s ({:.1} s tras la llegada); retirada completa a {t:.1} s", c - a);
    // Margen de 2 pasos: la cuenta atrás empieza en el fotograma de la llegada (orden de sistemas)
    // y los tiempos se suman en f32.
    assert!(c - a >= ALERT_COOLDOWN_S - 2.0 * DT, "la cuenta atrás empieza al llegar");
    assert!(police(&mut app).is_empty(), "se retiran y desaparecen");
}
