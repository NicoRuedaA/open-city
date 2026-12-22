//! Robar un coche parado del tráfico no lo lanza por los aires (vídeo del 2026-12-22, 02:50 y 03:05).

use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::driving::steal_car;
use city_app::traffic::{AiCar, Traffic, CAR_HEIGHT};
use city_physics::character::{spawn_player, CharacterPlugin, CharacterSchemeConfig, PlayerCharacter};
use city_physics::vehicle::*;
use city_sim::traffic::{LaneGraph, TrafficSim, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};
use std::time::Duration;

/// Deja quieto un coche del tráfico con el jugador al lado (o no), lo roba y devuelve la altura y
/// la velocidad máximas en el segundo siguiente, sin tocar los mandos.
fn steal(player: bool) -> (f32, f32) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin, bevy::input::InputPlugin))
        .add_plugins((PhysicsPlugins::default(), VehiclePlugin, CharacterPlugin))
        .init_asset::<CharacterSchemeConfig>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    let sim = TrafficSim::new(LaneGraph::plaza(), 1, 7);
    let (id, (c, d)) = (sim.vehicles[0].id, sim.pose(&sim.vehicles[0]));
    app.insert_resource(Traffic(vec![sim]));
    let at = Transform::from_xyz(c[0], CAR_HEIGHT / 2.0, c[1]).looking_to(Vec3::new(d[0], 0.0, d[1]), Vec3::Y);
    app.finish();
    app.cleanup();
    let w = app.world_mut();
    w.spawn(city_physics::ground());
    let car = w
        .spawn((
            AiCar { sim: 0, id: id as usize, y: CAR_HEIGHT / 2.0, stealable: true },
            RigidBody::Kinematic,
            Collider::cuboid(VEHICLE_WIDTH_M, CAR_HEIGHT, VEHICLE_LENGTH_M),
            at,
        ))
        .id();
    if player {
        w.run_system_once(move |mut commands: Commands, mut configs: ResMut<Assets<CharacterSchemeConfig>>| {
            spawn_player(&mut commands, &mut configs, at.translation.with_y(0.0) + at.rotation * Vec3::new(-1.22, 0.0, -0.6));
        })
        .unwrap();
    }
    for _ in 0..60 {
        app.update();
    }
    app.world_mut()
        .run_system_once(move |mut commands: Commands, mut traffic: ResMut<Traffic>, p: Query<Entity, With<PlayerCharacter>>| {
            traffic.0[0].vehicles[0].v = 0.0;
            steal_car(&mut commands, &mut traffic, car, 0, id as usize, &at, 7.0).expect("robable");
            for p in &p {
                commands.entity(p).insert((RigidBodyDisabled, ColliderDisabled));
            }
        })
        .unwrap();
    let (mut top, mut fast) = (0.0f32, 0.0f32);
    for _ in 0..60 {
        app.update();
        let w = app.world_mut();
        let (t, v) = w.query::<(&Transform, &LinearVelocity)>().get(w, car).unwrap();
        top = top.max(t.translation.y);
        fast = fast.max(v.length());
    }
    (top, fast)
}

#[test]
fn stealing_a_stopped_car_leaves_it_on_the_ground() {
    for player in [false, true] {
        let (top, fast) = steal(player);
        assert!(top < 1.0 && fast < 0.6, "jugador {player}: altura {top:.2} m, velocidad {fast:.2} m/s");
    }
}
