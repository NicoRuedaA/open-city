//! Policía sin ventana (Fase 3, decisiones 2.35 y 2.37): con alerta de nivel 1 aparece un coche de
//! policía en un carril fuera de la vista, circula entre el tráfico hasta la zona denunciada, aparca
//! y bajan sus 2 agentes; la alerta no baja hasta entonces y, al apagarse, los agentes vuelven al
//! coche y este se va y desaparece.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::parcel::{build_catalog, CityRoot};
use city_app::pedestrian::{foot, Pedestrian, PedestrianConfig, PedestrianPlugin};
use city_app::police::{CarState, Police, PoliceCar, PolicePlugin, AGENTS_PER_CAR};
use city_app::traffic::{Traffic, TrafficConfig, TrafficPlugin};
use city_app::witness::{Alert, WitnessConfig, WitnessPlugin};
use city_sim::witness::{PerceptionRadii, ALERT_COOLDOWN_S};
use city_stream::LoadedParcels;

const CITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo");
/// Centro del forjado 100 del piloto (f3_pednav::line_of_sight_through_buildings).
const EVENT: [f32; 3] = [32.0, 3.35, 32.0];
const DT: f32 = 0.1;

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn police_car_responds_deploys_and_withdraws() {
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
        .init_resource::<LoadedParcels>()
        .add_plugins((PedestrianPlugin, WitnessPlugin, PolicePlugin, TrafficPlugin));
    app.update();
    app.world_mut().resource_mut::<Alert>().0.report(1, EVENT);

    let cars = |app: &mut App| {
        let w = app.world_mut();
        w.query::<(&PoliceCar, &Transform)>().iter(w).map(|(c, t)| (c.vehicle, c.state, t.translation.to_array())).collect::<Vec<_>>()
    };
    let agents = |app: &mut App| {
        let w = app.world_mut();
        w.query::<(&Pedestrian, &Police, &Transform)>().iter(w).map(|(p, _, t)| (p.placed, foot(t))).collect::<Vec<_>>()
    };
    let (mut t, mut spawn_pos, mut deployed_at, mut cleared_at, mut vmax, mut max_agents, mut siren) = (0.0f32, None, None, None, 0.0f32, 0usize, true);
    let start = std::time::Instant::now();
    while start.elapsed().as_secs() < 120 {
        app.update();
        t += DT;
        // El hilo de navegación va en tiempo real: con una ruta pendiente, pasos más lentos.
        let w = app.world_mut();
        let waiting = w.query::<&Pedestrian>().iter(w).any(|p| p.pending);
        std::thread::sleep(std::time::Duration::from_millis(if waiting { 25 } else { 1 }));
        let now = cars(&mut app);
        let level = app.world().resource::<Alert>().0.level;
        if spawn_pos.is_none() {
            assert_eq!(now.len(), 1, "un coche por nivel");
            spawn_pos = Some(now[0].2);
        }
        if let Some((id, state, _)) = now.first() {
            let tr = app.world().resource::<Traffic>();
            if let Some(i) = tr.0[0].index_of(*id) {
                vmax = vmax.max(tr.0[0].vehicles[i].v);
                if *state == CarState::Responding {
                    siren &= tr.0[0].vehicles[i].emergency;
                }
            }
        }
        max_agents = max_agents.max(agents(&mut app).iter().filter(|(placed, _)| *placed).count());
        if deployed_at.is_none() {
            if now.iter().any(|(_, s, _)| *s == CarState::Deployed) {
                deployed_at = Some(t);
                println!("aparcado a {t:.1} s, a {:.1} m del evento", flat(now[0].2, EVENT));
                assert!(flat(now[0].2, EVENT) <= 40.0, "aparca en la zona");
            } else {
                assert_eq!(level, 1, "la alerta no baja hasta que llega la policía (t = {t:.1} s)");
            }
        }
        if cleared_at.is_none() && level == 0 {
            cleared_at = Some(t);
        }
        if cleared_at.is_some() && now.is_empty() && agents(&mut app).is_empty() {
            break;
        }
    }
    let s = spawn_pos.expect("aparece");
    println!("aparición a {:.1} m del evento; velocidad máxima {vmax:.2} m/s; agentes fuera {max_agents}", flat(s, EVENT));
    assert!(flat(s, EVENT) >= 60.0, "aparece fuera de la vista");
    assert_eq!(max_agents as u32, AGENTS_PER_CAR, "bajan {AGENTS_PER_CAR} agentes");
    let (d, c) = (deployed_at.expect("llega"), cleared_at.expect("la alerta se apaga"));
    println!("alerta apagada a {c:.1} s ({:.1} s tras aparcar); retirada completa a {t:.1} s", c - d);
    // La velocidad de los prioritarios la comprueba city_sim (ruta corta aquí, con giros).
    assert!(siren, "circula como prioritario mientras va en camino");
    // Margen de 2 pasos: orden de sistemas y sumas en f32.
    assert!(c - d >= ALERT_COOLDOWN_S - 2.0 * DT, "la cuenta atrás empieza al llegar");
    assert!(cars(&mut app).is_empty() && agents(&mut app).is_empty(), "suben al coche y se van");
    assert!(app.world().resource::<Traffic>().0[0].vehicles.iter().all(|v| !v.emergency), "el coche sale de la simulación");
}
