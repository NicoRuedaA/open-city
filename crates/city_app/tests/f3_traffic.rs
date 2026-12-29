//! Tráfico en el juego sin ventana: los vehículos IA avanzan en `FixedUpdate`, sin colisiones
//! entre ellos, y se detienen ante el jugador en la calzada.

use bevy::prelude::*;
use city_app::traffic::{AiCar, Traffic, TrafficConfig, TrafficPlugin};
use city_physics::character::PlayerCharacter;

#[test]
fn ai_cars_move_without_collisions_and_stop_for_player() {
    city_proto::city::open(&["ejemplo".into()], false);
    let free = city_proto::city::current().zones[1].cars;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::mesh::MeshPlugin))
        .init_asset::<StandardMaterial>()
        .init_asset::<bevy::world_serialization::WorldAsset>()
        .init_asset::<Image>()
        .insert_resource(TrafficConfig { count: Some(30), seed: 42 })
        .insert_resource(Time::<Fixed>::from_hz(64.0))
        .add_plugins(TrafficPlugin);
    app.update();
    let start: std::collections::BTreeMap<(usize, usize), Vec3> = {
        let w = app.world_mut();
        w.query::<(&AiCar, &Transform)>().iter(w).map(|(c, t)| ((c.sim, c.id), t.translation)).collect()
    };
    let total = 30 + free + 2;
    assert_eq!(start.len(), total, "30 de la cuadrícula, los de las calles a mano, el taxi y el bus");
    // Jugador de pie delante del vehículo 0, sobre su carril.
    let (front, lane0, player_s) = {
        let t = app.world().resource::<Traffic>();
        let v = t.0[0].vehicles[0];
        let l = t.0[0].graph.lane(v.lane);
        let s = (v.s + 20.0).min(l.length - 1.0);
        (l.pose_at(s).0, v.lane, s)
    };
    app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(front[0], 1.0, front[1]), GlobalTransform::from_xyz(front[0], 1.0, front[1])));
    let mut ticks = 0;
    // ≈ 15 s de simulación (≥ 900 ticks): el vehículo 0 tiene tiempo de alcanzar al jugador.
    let t0 = std::time::Instant::now();
    while t0.elapsed().as_secs_f32() < 15.0 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.update();
        let t = app.world().resource::<Traffic>();
        assert!(t.0.iter().all(|sim| sim.collisions().is_empty()), "colisiones en el tick {}", t.0[0].tick);
        ticks = t.0[0].tick;
    }
    let t = app.world().resource::<Traffic>();
    assert!(ticks > 900, "ticks simulados: {ticks}");
    // El primer vehículo detrás del jugador en su carril se detiene antes de alcanzarlo.
    let player_s = player_s;
    let behind: Vec<_> = t.0[0].vehicles.iter().filter(|o| o.lane == lane0 && o.s < player_s).collect();
    assert!(behind.iter().any(|o| o.id == 0), "el vehículo 0 no pasa al jugador");
    let first = behind.iter().max_by(|a, b| a.s.total_cmp(&b.s)).unwrap();
    let d = player_s - first.s;
    assert!(d > 1.2 && d < 6.0 && first.v < 0.05, "vehículo {} detenido a {d:.2} m (v = {})", first.id, first.v);
    let w = app.world_mut();
    let moved = w.query::<(&AiCar, &Transform)>().iter(w).filter(|(c, tr)| tr.translation.distance(start[&(c.sim, c.id)]) > 1.0).count();
    println!("ticks {ticks}; vehículos que se han movido: {moved}");
    assert!(moved * 3 >= total * 2);
}
